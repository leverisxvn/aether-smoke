//! Per-session controls. Keep no audio clients or COM handles while the panel is closed.
use super::*;
use windows::{Win32::Media::Audio::*, core::Interface};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct SessionLevel {
    pub(super) id: String,
    pub name: String,
    pub level: u8,
    pub muted: bool,
    pub active: bool,
}
#[derive(Default)]
pub(super) struct Controls {
    pub sessions: Vec<SessionLevel>,
    failed: bool,
}
pub(super) fn process_name(pid: u32) -> Option<String> {
    let path = crate::ledger::image(pid)?;
    let name = std::path::Path::new(&path).file_stem()?;
    Some(name.to_str()?.to_owned())
}
fn endpoint() -> windows::core::Result<IMMDevice> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eMultimedia)
    }
}
fn live() -> windows::core::Result<Vec<(String, IAudioSessionControl2, ISimpleAudioVolume)>> {
    unsafe {
        let manager: IAudioSessionManager2 = endpoint()?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(session) = list
                .GetSession(i)
                .and_then(|s| s.cast::<IAudioSessionControl2>())
            else {
                continue;
            };
            if session
                .GetState()
                .ok()
                .is_none_or(|s| s == AudioSessionStateExpired)
            {
                continue;
            }
            let Ok(vol) = session.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let Ok(p) = session.GetSessionInstanceIdentifier() else {
                continue;
            };
            if p.is_null() {
                continue;
            }
            let id = p.to_string();
            CoTaskMemFree(Some(p.0.cast()));
            if let Ok(id) = id
                && !id.is_empty()
            {
                out.push((id, session, vol));
            }
        }
        Ok(out)
    }
}
fn read() -> windows::core::Result<Vec<SessionLevel>> {
    let mut rows = Vec::new();
    for (id, s, v) in live()? {
        unsafe {
            let (Ok(level), Ok(muted), Ok(state)) =
                (v.GetMasterVolume(), v.GetMute(), s.GetState())
            else {
                continue;
            };
            let pid = s.GetProcessId().unwrap_or_default();
            let name = if s.IsSystemSoundsSession() == S_OK {
                "Windows".into()
            } else {
                process_name(pid).unwrap_or_else(|| format!("Ứng dụng {pid}"))
            };
            rows.push(SessionLevel {
                id,
                name,
                level: (level * 100.).round() as u8,
                muted: muted.as_bool(),
                active: state == AudioSessionStateActive,
            });
        }
    }
    rows.sort_by_key(|r| (!r.active, r.name.to_lowercase()));
    Ok(rows)
}
/// Programs that can be heard or are silent only for a moment. Nothing if Windows
/// does not say.
pub(super) fn audible() -> Option<Vec<u32>> {
    let rows = live().ok()?;
    let sounds =
        |s: &IAudioSessionControl2| unsafe { s.GetState().ok() == Some(AudioSessionStateActive) };
    let heard = rows.iter().filter(|r| sounds(&r.1));
    Some(
        heard
            .filter_map(|r| unsafe { r.1.GetProcessId() }.ok())
            .collect(),
    )
}
fn change(id: &str, value: Option<u8>) -> Option<()> {
    let (_, _, v) = live().ok()?.into_iter().find(|(key, _, _)| key == id)?;
    unsafe {
        match value {
            Some(n) => v
                .SetMasterVolume(n.min(100) as f32 / 100., std::ptr::null())
                .ok()?,
            None => v
                .SetMute(!v.GetMute().ok()?.as_bool(), std::ptr::null())
                .ok()?,
        }
    }
    Some(())
}
impl Controls {
    /// Another volume for one program, or silence and back.
    pub fn set(&mut self, i: usize, value: Option<u8>) {
        if let Some(row) = self.sessions.get_mut(i)
            && change(&row.id, value).is_some()
        {
            match value {
                Some(n) => row.level = n.min(100),
                None => row.muted = !row.muted,
            }
        }
    }
    #[cfg(test)]
    pub fn demo(&mut self) {
        self.sessions = [("Studio", 72), ("Trình duyệt", 46), ("Windows", 24)]
            .into_iter()
            .enumerate()
            .map(|(i, (name, level))| SessionLevel {
                id: format!("demo-{i}"),
                name: name.into(),
                level,
                muted: i == 2,
                active: i < 2,
            })
            .collect();
    }
    pub fn refresh(&mut self) -> bool {
        let data = read();
        let failed = data.is_err();
        self.merge(data.unwrap_or_default(), failed)
    }
    fn merge(&mut self, mut rows: Vec<SessionLevel>, failed: bool) -> bool {
        if !self.sessions.is_empty() {
            rows.sort_by_key(|r| {
                self.sessions
                    .iter()
                    .position(|p| p.id == r.id)
                    .unwrap_or(usize::MAX)
            });
        }
        if self.failed == failed && rows == self.sessions {
            return false;
        }
        self.failed = failed;
        self.sessions = rows;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_keep_their_place() {
        let mut m = Controls::default();
        m.demo();
        let mut rows = m.sessions.clone();
        rows.reverse();
        assert!(!m.merge(rows.clone(), false));
        rows.remove(0);
        assert!(m.merge(rows, false));
        let names: Vec<_> = m.sessions.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Studio", "Trình duyệt"]);
    }
    #[test]
    #[ignore = "requires a Windows multimedia render endpoint"]
    fn silent_session_round_trip() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        {
            let device = endpoint().unwrap();
            let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None).unwrap() };
            // Unique, nonpersistent WASAPI session. No Start, no audio samples,
            // no writes to the endpoint or another application's session.
            let (specific, initial) = unsafe {
                let format = client.GetMixFormat().unwrap();
                let guid = CoCreateGuid().unwrap();
                let result = client.Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_NOPERSIST,
                    1_000_000,
                    0,
                    format,
                    Some(&guid),
                );
                CoTaskMemFree(Some(format.cast()));
                result.unwrap();
                let control: IAudioSessionControl2 = client
                    .GetService::<IAudioSessionControl>()
                    .unwrap()
                    .cast()
                    .unwrap();
                assert_eq!(control.GetProcessId().unwrap(), std::process::id());
                let ptr = control.GetSessionInstanceIdentifier().unwrap();
                let id = ptr.to_string().unwrap();
                CoTaskMemFree(Some(ptr.0.cast()));
                let own: ISimpleAudioVolume = client.GetService().unwrap();
                (id, own)
            };
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    windows::core::w!("STATIC"),
                    None,
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    None,
                    None,
                    None,
                )
            };
            assert_ne!(window.0, 0);
            let watch = audio_watch::Watch::start(window).expect("endpoint callbacks");
            let mut m = Controls::default();
            m.refresh();
            let index = m
                .sessions
                .iter()
                .position(|r| r.id == specific)
                .expect("test session enumerated");
            let muted = unsafe { initial.GetMute().unwrap().as_bool() };
            m.set(index, Some(37));
            assert!((unsafe { initial.GetMasterVolume().unwrap() } - 0.37).abs() < 0.005);
            assert_eq!(unsafe { initial.GetMute().unwrap().as_bool() }, muted);
            m.set(index, None);
            assert_ne!(unsafe { initial.GetMute().unwrap().as_bool() }, muted);
            m.set(index, None);
            assert_eq!(unsafe { initial.GetMute().unwrap().as_bool() }, muted);
            assert!(change("nonexistent-aether-test-session", Some(90)).is_none());
            assert!((unsafe { initial.GetMasterVolume().unwrap() } - 0.37).abs() < 0.005);
            drop(watch);
            unsafe {
                DestroyWindow(window).unwrap();
            }
            println!(
                "PASS endpoint listener registration, session gain 37%, mute/unmute, stale ID rejected"
            );
        }
        unsafe {
            CoUninitialize();
        }
    }
}
