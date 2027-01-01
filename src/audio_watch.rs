//! Audio callbacks post only an invalidation to the window thread. Never
//! unregister or call the audio server from a callback.
use super::*;
use windows::{
    Win32::{
        Media::Audio::{Endpoints::*, *},
        UI::Shell::PropertiesSystem::PROPERTYKEY,
    },
    core::{PCWSTR, Result as WinResult, implement},
};

pub(super) const CHANGE: u32 = WM_APP + 44;
#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Signal(HWND);
impl Signal {
    fn send(&self, device: bool) {
        unsafe {
            let _ = PostMessageW(self.0, CHANGE, WPARAM(device as usize), LPARAM(0));
        }
    }
}
impl IAudioEndpointVolumeCallback_Impl for Signal {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> WinResult<()> {
        self.send(false);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Signal {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> WinResult<()> {
        if flow == eRender && role == eMultimedia {
            self.send(true);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> WinResult<()> {
        self.send(true);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> WinResult<()> {
        self.send(true);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> WinResult<()> {
        Ok(())
    }
}
pub(super) struct Watch {
    devices: IMMDeviceEnumerator,
    events: IMMNotificationClient,
    master: IAudioEndpointVolume,
    signal: IAudioEndpointVolumeCallback,
}
impl Watch {
    pub fn start(hwnd: HWND) -> Option<Self> {
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let events: IMMNotificationClient = Signal(hwnd).into();
            let signal: IAudioEndpointVolumeCallback = events.cast().ok()?;
            devices.RegisterEndpointNotificationCallback(&events).ok()?;
            let master = devices
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .and_then(|endpoint| endpoint.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None))
                .and_then(|master| {
                    master.RegisterControlChangeNotify(&signal)?;
                    Ok(master)
                });
            let Ok(master) = master else {
                let _ = devices.UnregisterEndpointNotificationCallback(&events);
                return None;
            };
            Some(Self {
                devices,
                events,
                master,
                signal,
            })
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = self.master.UnregisterControlChangeNotify(&self.signal);
            let _ = self
                .devices
                .UnregisterEndpointNotificationCallback(&self.events);
        }
    }
}
