//! Window rectangles use signed workspace coordinates, including monitors
//! left of or above the primary display. Work dimensions exclude app bars.
use super::{
    arrange::{History, Layout, Owner},
    *,
};

pub(super) fn work(m: HMONITOR) -> Option<[i32; 4]> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(m, &mut info) }.as_bool() {
        return None;
    }
    let r = info.rcWork;
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    (w > 0 && h > 0).then_some([info.rcMonitor.left, info.rcMonitor.top, w, h])
}
pub(super) fn remap(r: RECT, src: [i32; 4], dst: [i32; 4]) -> RECT {
    let axis = |lo: i32, hi: i32, source: i32, span: i32, origin: i32, size: i32| {
        let project =
            |p: i32| ((p as f64 * size as f64 / span as f64).round() as i32).clamp(0, size);
        // Project both edges, so adjacent tiles still share one seam on odd widths.
        let start = project(lo - source);
        let end = project(hi - source);
        let length = if lo >= source && hi <= source + span {
            end - start
        } else {
            project(hi - lo)
        };
        let length = length.clamp(96.min(size), size);
        let start = origin + start.min(size - length);
        (start, start + length)
    };
    let (left, right) = axis(r.left, r.right, src[0], src[2], dst[0], dst[2]);
    let (top, bottom) = axis(r.top, r.bottom, src[1], src[3], dst[1], dst[3]);
    RECT {
        left,
        top,
        right,
        bottom,
    }
}
#[derive(Clone, Copy)]
struct Screen {
    handle: HMONITOR,
    work: [i32; 4],
}
fn screens() -> Vec<Screen> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, arg: LPARAM) -> BOOL {
        if let Some(work) = work(m) {
            unsafe {
                (*(arg.0 as *mut Vec<Screen>)).push(Screen { handle: m, work });
            }
        }
        TRUE
    }
    let mut list: Vec<Screen> = vec![];
    unsafe {
        if !EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(std::ptr::from_mut(&mut list) as isize),
        )
        .as_bool()
        {
            list.clear()
        }
    }
    list.sort_by_key(|d| (d.work[0], d.work[1]));
    list
}
fn neighbor(list: &[Screen], current: HMONITOR, forward: bool) -> Option<(Screen, Screen)> {
    if list.len() < 2 {
        return None;
    }
    let i = list.iter().position(|m| m.handle == current)?;
    let j = (i + if forward { 1 } else { list.len() - 1 }) % list.len();
    Some((list[i], list[j]))
}
pub(super) fn multiple() -> bool {
    unsafe { GetSystemMetrics(SM_CMONITORS) > 1 }
}
pub(super) fn transfer(history: &mut History, owner: Owner, forward: bool) -> &'static str {
    let list = screens();
    if list.len() < 2 {
        return "Chỉ có một màn hình";
    }
    let Some(mut layout) = Layout::capture(&[owner]) else {
        return "Cửa sổ không còn khả dụng";
    };
    let current = unsafe { MonitorFromWindow(owner.hwnd, MONITOR_DEFAULTTONULL) };
    let Some((from, to)) = neighbor(&list, current, forward) else {
        return "Màn hình đã thay đổi";
    };
    let pos = &mut layout.0[0].1;
    let old = pos.rcNormalPosition;
    let mut next = remap(old, from.work, to.work);
    if unsafe { GetWindowLongW(owner.hwnd, GWL_STYLE) } as u32 & WS_THICKFRAME.0 == 0 {
        // Fixed-size dialogs keep their dimensions.
        let [left, top, w, h] = to.work;
        let (width, height) = (old.right - old.left, old.bottom - old.top);
        if width > w || height > h {
            return "Cửa sổ lớn hơn màn hình";
        }
        next.left = next.left.min(left + w - width);
        next.top = next.top.min(top + h - height);
        next.right = next.left + width;
        next.bottom = next.top + height;
    }
    pos.rcNormalPosition = next;
    pos.ptMaxPosition = POINT { x: -1, y: -1 };
    pos.ptMinPosition = POINT { x: -1, y: -1 };
    pos.flags &= WPF_RESTORETOMAXIMIZED;
    pos.showCmd = match pos.showCmd {
        2 | 6 | 7 | 11 => SW_SHOWMINNOACTIVE.0 as u32,
        3 => SW_SHOWMAXIMIZED.0 as u32,
        _ => SW_SHOWNOACTIVATE.0 as u32,
    };
    if work(to.handle) != Some(to.work)
        || work(from.handle) != Some(from.work)
        || unsafe { MonitorFromWindow(owner.hwnd, MONITOR_DEFAULTTONULL) } != current
    {
        return "Màn hình đã thay đổi";
    }
    if history.restore(&layout) == 1 {
        "Đã gửi · Ctrl Z để hoàn tác"
    } else {
        "Chưa thể chuyển màn hình"
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbors_wrap_and_refuse_unknown_displays() {
        let list = [-1920, 0, 1920].map(|x| Screen {
            handle: HMONITOR(x as isize + 2000),
            work: [x, 0, 1920, 1080],
        });
        assert_eq!(
            neighbor(&list, list[0].handle, false).unwrap().1.work,
            list[2].work
        );
        assert_eq!(
            neighbor(&list, list[2].handle, true).unwrap().1.work,
            list[0].work
        );
        assert!(neighbor(&list, HMONITOR(0), true).is_none());
        assert!(neighbor(&list[..1], list[0].handle, true).is_none());
    }
    #[test]
    fn odd_signed_seams_and_clamping() {
        let src = [-1921, -500, 1921, 1041];
        let dst = [220, 150, 1311, 707];
        let a = remap(
            RECT {
                left: -1921,
                top: -500,
                right: -961,
                bottom: 541,
            },
            src,
            dst,
        );
        let b = remap(
            RECT {
                left: -961,
                top: -500,
                right: 0,
                bottom: 541,
            },
            src,
            dst,
        );
        assert_eq!((a.left, a.top, a.bottom, b.right), (220, 150, 857, 1531));
        assert_eq!(a.right, b.left);
        for x in (-2500..400).step_by(21) {
            let q = remap(
                RECT {
                    left: x,
                    top: -300,
                    right: x + 475,
                    bottom: 71,
                },
                src,
                dst,
            );
            assert!(q.left >= 220 && q.right <= 1531 && q.top >= 150 && q.bottom <= 857);
            assert!(q.right - q.left >= 96 && q.bottom - q.top >= 96);
        }
    }
}
