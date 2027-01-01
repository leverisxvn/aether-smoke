//! The output owns the cadence. Use the active path's rational rate (59.94
//! and 60 Hz are different) and keep animation time independent of input rate.
use std::time::{Duration, Instant};
use windows::Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*};
use windows::core::PCWSTR;

fn valid(hz: f64) -> bool {
    (20.0..=1000.0).contains(&hz)
}
fn path(device: &[u16; 32]) -> Option<DISPLAYCONFIG_PATH_INFO> {
    unsafe {
        let flags = QDC_ONLY_ACTIVE_PATHS;
        for _ in 0..2 {
            let (mut n, mut m) = (0, 0);
            GetDisplayConfigBufferSizes(flags, &mut n, &mut m)
                .ok()
                .ok()?;
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
            let result = QueryDisplayConfig(
                flags,
                &mut n,
                paths.as_mut_ptr(),
                &mut m,
                modes.as_mut_ptr(),
                None,
            );
            if result == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            result.ok().ok()?;
            for path in paths.iter().take(n as usize) {
                let source = path.sourceInfo;
                let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                    header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                        size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                        adapterId: source.adapterId,
                        id: source.id,
                    },
                    ..Default::default()
                };
                if DisplayConfigGetDeviceInfo(&mut name.header) == 0
                    && name.viewGdiDeviceName.split(|x| *x == 0).next()
                        == device.split(|x| *x == 0).next()
                {
                    return Some(*path);
                }
            }
            break;
        }
    }
    None
}
fn path_rate(device: &[u16; 32]) -> Option<f64> {
    let rate = path(device)?.targetInfo.refreshRate;
    Some(rate.Numerator as f64 / rate.Denominator as f64).filter(|hz| valid(*hz))
}
/// It is the panel of a laptop, not a screen on a cable.
pub fn inside(device: &[u16; 32]) -> bool {
    // Internal, LVDS, embedded DisplayPort and embedded UDI.
    path(device).is_none_or(|p| {
        matches!(
            p.targetInfo.outputTechnology.0 as u32,
            0x8000_0000 | 6 | 11 | 13
        )
    })
}
pub fn rate(device: &[u16; 32]) -> f64 {
    if let Some(hz) = path_rate(device) {
        return hz;
    }
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    if unsafe { EnumDisplaySettingsW(PCWSTR(device.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) }
        .as_bool()
        && valid(mode.dmDisplayFrequency as f64)
    {
        mode.dmDisplayFrequency as f64
    } else {
        60.
    }
}
pub fn window(hwnd: HWND) -> f64 {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            return 60.;
        }
    }
    rate(&info.szDevice)
}
/// Low power and idle rates use whole refresh intervals to avoid a beat.
pub fn interval(hz: f64, limit: Option<f64>) -> Duration {
    let stride = limit.map_or(1., |cap| (hz / cap).round().max(1.));
    Duration::from_secs_f64(stride / hz)
}
/// Keep the phase through normal timer jitter. Drop old work on a stall.
/// Never pay off missed frames with a burst of near-identical submissions.
pub fn advance(target: Instant, now: Instant, period: Duration) -> Instant {
    if now.saturating_duration_since(target) > period / 2 {
        now + period
    } else {
        target + period
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_silent_halving_on_fast_monitors() {
        for hz in [
            24.,
            60_000. / 1001.,
            60.,
            90.,
            120.,
            144.,
            165.,
            240.,
            360.,
            500.,
            600.,
        ] {
            let p = interval(hz, None);
            assert!((p.as_secs_f64() * hz - 1.).abs() < 0.000001);
            for limit in [6., 18., 30.] {
                let cycles = interval(hz, Some(limit)).as_secs_f64() * hz;
                assert!((cycles - cycles.round()).abs() < 0.000001 && cycles > 0.99);
            }
        }
        assert!(!valid(f64::INFINITY) && !valid(f64::NAN) && !valid(1.));
    }
    #[test]
    fn timer_jitter_does_not_accumulate_and_stalls_do_not_burst() {
        let anchor = Instant::now();
        for hz in [60000. / 1001., 60., 120., 144., 165., 240.] {
            let p = interval(hz, None);
            let mut target = anchor;
            for k in 0..10000 {
                let now = target + Duration::from_micros(k % 700);
                target = advance(target, now, p);
            }
            assert_eq!(target, anchor + 10000 * p);
            let late = target + Duration::from_secs(2);
            assert_eq!(advance(target, late, p), late + p);
        }
    }
}
