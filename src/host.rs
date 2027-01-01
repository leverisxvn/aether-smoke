//! The window of the host: one for each desktop of Windows. It has the keys that work
//! everywhere, and hears it when somebody starts Aether again.
use anyhow::{Result, ensure};
use windows::{
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, w},
};
pub(super) const RUN: u32 = WM_APP + 62;
pub(super) const EXIT: usize = 20;
/// Ctrl, Alt and one of these open a panel. The place in the row is its number, less one.
const KEYS: [u8; 19] = *b" W1HNTFAYQSOEDMGZBK";
/// Ctrl and Escape, as in Windows, and what it opens.
const ESCAPE: usize = 27;
const START: usize = 17;

unsafe extern "system" fn wnd(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_CLOSE || m == WM_ENDSESSION && w.0 != 0 {
            let _ = PostMessageW(h, RUN, WPARAM(EXIT), LPARAM(0));
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}
pub(super) struct Host(pub HWND);
/// One shell for each desktop of Windows. Others than the usual one are private.
fn lock_name(desktop: &str) -> String {
    match desktop {
        "" | "Default" => "Local\\AetherSmoke.Shell".into(),
        other => format!("Local\\AetherSmoke.Shell.{}", other.replace('\\', "_")),
    }
}
fn desktop_name() -> String {
    use windows::Win32::System::{StationsAndDesktops::*, Threading::GetCurrentThreadId};
    let mut name = [0u16; 128];
    unsafe {
        let Ok(desk) = GetThreadDesktop(GetCurrentThreadId()) else {
            return String::new();
        };
        if GetUserObjectInformationW(
            HANDLE(desk.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast()),
            size_of_val(&name) as u32,
            None,
        )
        .is_err()
        {
            return String::new();
        }
    }
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    String::from_utf16_lossy(&name[..end])
}
impl Host {
    /// None when Aether is there already. Then that one opens its search.
    pub(super) fn open() -> Result<Option<Self>> {
        unsafe {
            let name = HSTRING::from(lock_name(&desktop_name()));
            let _lock = CreateMutexW(None, false, &name)?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let owner = FindWindowW(w!("AetherShellHost"), None);
                if owner.0 != 0 {
                    let mut pid = 0;
                    GetWindowThreadProcessId(owner, Some(&mut pid));
                    let _ = AllowSetForegroundWindow(pid);
                    let _ = PostMessageW(owner, RUN, WPARAM(START), LPARAM(0));
                }
                return Ok(None);
            }
            let cls = WNDCLASSW {
                hInstance: GetModuleHandleW(None)?.into(),
                lpszClassName: w!("AetherShellHost"),
                lpfnWndProc: Some(wnd),
                ..Default::default()
            };
            ensure!(RegisterClassW(&cls) != 0, "Aether host");
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                cls.lpszClassName,
                w!("Aether Smoke Shell"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                cls.hInstance,
                None,
            );
            ensure!(h.0 != 0, "Aether HWND");
            Ok(Some(Self(h)))
        }
    }
    /// The keys. The one that leads out has to work, or else Aether does not start.
    pub(super) fn listen(&self, all: bool) -> Result<()> {
        let both = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        unsafe {
            RegisterHotKey(self.0, EXIT as i32, both, VK_F10.0.into())
                .map_err(|_| anyhow::anyhow!("Ctrl+Alt+F10 đang được sử dụng"))?;
            let one = MOD_CONTROL | MOD_NOREPEAT;
            let _ = RegisterHotKey(self.0, ESCAPE as i32, one, VK_ESCAPE.0.into());
            for (i, key) in KEYS.iter().enumerate().filter(|_| all) {
                let _ = RegisterHotKey(self.0, i as i32 + 1, both, (*key).into());
            }
        }
        Ok(())
    }
    /// What a message asks for: the number of a panel, or the end.
    pub(super) fn asked(&self, msg: &MSG) -> Option<usize> {
        match msg.message {
            WM_HOTKEY if msg.hwnd == self.0 && msg.wParam.0 == ESCAPE => Some(START),
            RUN | WM_HOTKEY if msg.hwnd == self.0 => Some(msg.wParam.0),
            WM_QUIT => Some(EXIT),
            _ => None,
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        // The keys go with it.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_private_desktop_has_a_lock_of_its_own() {
        // Other versions look for this very name.
        assert_eq!(lock_name("Default"), "Local\\AetherSmoke.Shell");
        assert_eq!(lock_name(""), lock_name("Default"));
        assert_ne!(lock_name("Test"), lock_name("Default"));
        assert!(!lock_name("a\\b")["Local\\".len()..].contains('\\'));
    }
    #[test]
    fn every_key_has_one_panel() {
        // Start, its files and the switcher are where they have always been.
        assert_eq!([KEYS[0], KEYS[12], KEYS[18]], *b" EK");
        for (i, key) in KEYS.iter().enumerate() {
            assert!(!KEYS[..i].contains(key));
        }
    }
}
