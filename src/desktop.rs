//! Scope actions to the active Windows virtual desktop. The COM object
//! belongs to the Bar STA. Desktop IDs never go into saved workspaces.
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::GUID,
};
thread_local! {
    static MANAGER: RefCell<Option<IVirtualDesktopManager>>=const{RefCell::new(None)};
}
fn manager() -> Option<IVirtualDesktopManager> {
    MANAGER.with(|v| v.borrow().clone())
}
fn create() -> Option<IVirtualDesktopManager> {
    unsafe {
        if GetShellWindow().0 == 0 {
            return None;
        }
        CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok()
    }
}
fn present(m: &IVirtualDesktopManager, h: HWND) -> Option<bool> {
    unsafe {
        m.IsWindowOnCurrentVirtualDesktop(h)
            .ok()
            .map(|v| v.as_bool())
    }
}
pub fn uncloaked(hwnd: HWND) -> bool {
    let mut flags = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut flags as *mut u32).cast(), 4);
    }
    flags == 0
}
pub fn allowed(hwnd: HWND) -> bool {
    // Explorer may be restarting or absent on a private desktop.
    uncloaked(hwnd) && manager().and_then(|m| present(&m, hwnd)) != Some(false)
}
#[derive(Clone, Copy)]
struct Anchor {
    hwnd: HWND,
    id: GUID,
}
fn anchor(m: &IVirtualDesktopManager, hwnd: HWND) -> Option<Anchor> {
    if hwnd.0 == 0 || present(m, hwnd) != Some(true) || !uncloaked(hwnd) {
        return None;
    }
    let id = unsafe { m.GetWindowDesktopId(hwnd).ok()? };
    (id != GUID::zeroed()).then_some(Anchor { hwnd, id })
}
fn switched(old: Option<Anchor>, next: Option<Anchor>, previous_visible: Option<bool>) -> bool {
    match (old, next) {
        (Some(a), Some(b)) => a.id != b.id && previous_visible != Some(true),
        (Some(_), None) => previous_visible == Some(false),
        _ => false,
    }
}
pub struct Watch {
    last: Option<Anchor>,
    shell: HWND,
    front: HWND,
}
impl Watch {
    pub fn start() -> Self {
        let shell = unsafe { GetShellWindow() };
        MANAGER.with(|v| v.replace(create()));
        let front = unsafe { GetForegroundWindow() };
        Self {
            shell,
            last: manager().and_then(|m| anchor(&m, front)),
            front,
        }
    }
    // Check when Explorer changes focus, and before a deferred layout commits.
    pub fn poll(&mut self, bar: HWND, force: bool) -> bool {
        let shell = unsafe { GetShellWindow() };
        let front = unsafe { GetForegroundWindow() };
        if shell != self.shell {
            self.shell = shell;
            MANAGER.with(|v| v.replace(create()));
            self.last = None;
            self.front = HWND(0);
            return true;
        }
        if front == self.front && !force {
            return false;
        }
        self.front = front;
        let Some(m) = manager() else { return false };
        let next = if front == bar {
            None
        } else {
            anchor(&m, front)
        };
        let previous = self
            .last
            .filter(|a| unsafe { IsWindow(a.hwnd).as_bool() })
            .and_then(|a| present(&m, a.hwnd));
        let changed = switched(self.last, next, previous);
        if next.is_some() || changed {
            self.last = next
        }
        changed
    }
    // Only a user-initiated hotkey / tray request may bring our own HWND here.
    pub fn summon(&self, bar: HWND) -> bool {
        let Some(m) = manager() else { return true };
        if present(&m, bar) != Some(false) || uncloaked(bar) {
            return true;
        }
        let Some(here) = anchor(&m, unsafe { GetForegroundWindow() })
            .or_else(|| self.last.and_then(|a| anchor(&m, a.hwnd)))
        else {
            return false;
        };
        unsafe { m.MoveWindowToDesktop(bar, &here.id).is_ok() }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        MANAGER.with(|v| v.take());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an interactive Explorer session"]
    fn foreground_scope() {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() }
        {
            let _watch = Watch::start();
            let m = manager().expect("Explorer virtual desktop manager");
            let front = unsafe { GetForegroundWindow() };
            anchor(&m, front).expect("foreground window must have a desktop");
            assert!(allowed(front));
            assert_eq!(present(&m, front), Some(true));
        }
        unsafe { CoUninitialize() }
    }
    #[test]
    fn pinned_switch_and_missing_target() {
        let a = Some(Anchor {
            hwnd: HWND(1),
            id: GUID::from_u128(1),
        });
        let b = Some(Anchor {
            hwnd: HWND(2),
            id: GUID::from_u128(2),
        });
        assert!(!switched(None, b, None));
        assert!(!switched(a, a, Some(false)));
        assert!(!switched(a, b, Some(true)));
        assert!(switched(a, b, Some(false)));
        assert!(switched(a, b, None));
        assert!(switched(a, None, Some(false)));
        assert!(!switched(a, None, None));
    }
}
