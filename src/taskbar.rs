//! The taskbar of Windows, which steps aside while Aether is there, and the message by
//! which the host asks for a panel.
use windows::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::w,
};
/// Asks for a panel, or for something to be done, by its number.
pub(super) const PAGE: u32 = WM_APP + 42;

// Capture only the visible primary taskbar. A restarted Explorer has a
// different owner and must not inherit this session's visibility state.
#[derive(Clone, Copy)]
pub(super) struct Taskbar(HWND, u32);
impl Taskbar {
    pub fn capture() -> Option<Self> {
        unsafe {
            let h = FindWindowW(w!("Shell_TrayWnd"), None);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            (pid != 0 && IsWindowVisible(h).as_bool()).then_some(Self(h, pid))
        }
    }
    pub fn set(self, visible: bool) {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(self.0, Some(&mut owner));
            if self.1 == owner && FindWindowW(w!("Shell_TrayWnd"), None) == self.0 {
                let _ = ShowWindowAsync(self.0, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }
    /// The ones that Windows puts on the other screens.
    pub fn aside(self, visible: bool) {
        unsafe {
            let mut h = HWND::default();
            loop {
                h = FindWindowExW(None, h, w!("Shell_SecondaryTrayWnd"), None);
                if h.0 == 0 {
                    return;
                }
                let mut owner = 0;
                GetWindowThreadProcessId(h, Some(&mut owner));
                if owner == self.1 && IsWindowVisible(h).as_bool() != visible {
                    let _ = ShowWindowAsync(h, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
        }
    }
    pub fn restore(self) {
        self.set(true);
        self.aside(true);
    }
}
