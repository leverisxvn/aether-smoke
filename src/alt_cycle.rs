//! Only the opt-in replacement session handles Alt+Tab and the key of Windows.
//! Forward commands, never key data. Keep the shell message loop free of
//! enumeration or drawing.
use super::*;
use std::cell::Cell;
use windows::Win32::{System::LibraryLoader::GetModuleHandleW, UI::Input::KeyboardAndMouse::*};
thread_local! {
 static DEST:Cell<HWND>=const{Cell::new(HWND(0))};
 static STATE:Cell<Cycle>=const{Cell::new(Cycle(false))};
 static ALONE:Cell<bool>=const{Cell::new(false)};
 /// A key that was taken together with Win, until it comes up.
 static TAKEN:Cell<u32>=const{Cell::new(0)};
 /// There is no Explorer that would answer the other keys.
 static LONE:Cell<bool>=const{Cell::new(false)};
}
/// Start, as the button in the dock asks for it.
const START: usize = 17;
#[derive(Clone, Copy)]
struct Cycle(bool);
impl Cycle {
    fn key(&mut self, key: u16, up: bool, alt: bool, shift: bool) -> (usize, bool) {
        match key {
            9 if !up && alt => {
                self.0 = true;
                (if shift { 31 } else { 30 }, true)
            }
            9 if up && self.0 => (0, true),
            27 if !up && self.0 => {
                self.0 = false;
                (33, true)
            }
            18 | 164 | 165 if up && self.0 => {
                self.0 = false;
                (32, false)
            }
            _ => (0, false),
        }
    }
}
/// Whether the key of Windows is held with nothing else, and whether it has
/// been let go like that. `fresh` is false for the repeats of a key that is
/// held, `free` when no other key or button was down before.
fn alone(now: bool, key: u32, up: bool, fresh: bool, free: bool) -> (bool, bool) {
    match (key, up) {
        (0x5b | 0x5c, false) if fresh => (free, false),
        (0x5b | 0x5c, false) => (now, false),
        (0x5b | 0x5c, true) => (false, now && free),
        // Win with something else belongs to Windows.
        (_, false) => (false, false),
        (_, true) => (now, false),
    }
}
/// What Win together with another key opens in the shell. Everything else belongs to
/// Windows, and so do these when Ctrl or Alt are held as well.
fn page(key: u32, shift: bool, lone: bool) -> Option<usize> {
    let key = u8::try_from(key).ok()?;
    Some(match (key, shift) {
        (b'S', true) => 11,
        (_, true) => return None,
        (b'E', _) => 13,
        (b'A', _) => 18,
        (b'N', _) => 21,
        (b'S' | b'Q', _) => 1,
        (b'V', _) => 4,
        (b'D', _) => 15,
        // The strip, for the arrows.
        (b'T' | b'B', _) => 65,
        (9, _) => 19,
        (n @ b'1'..=b'5', _) => 50 + (n - b'1') as usize,
        // These work by themselves as long as Explorer is there.
        (b'R', _) if lone => 1,
        (b'M', _) if lone => 15,
        (b'X', _) if lone => 18,
        (b'I', _) if lone => 60,
        (b'P', _) if lone => 61,
        _ => return None,
    })
}
/// The keys for sound and music, which Explorer hears otherwise.
fn sound(key: u32) -> Option<usize> {
    Some(match key {
        0xad => 62,
        0xae => 63,
        0xaf => 64,
        0xb0 => 42,
        0xb1 => 43,
        0xb3 => 41,
        _ => return None,
    })
}
/// The key that was taken before, and whether this event is only the rest of it: the
/// repeats while it is held, and its release.
fn taken(before: u32, key: u32, up: bool, with: bool) -> (u32, bool) {
    match (before == key && key != 0, up) {
        (false, _) => (before, false),
        (true, true) => (0, true),
        (true, false) if with => (before, true),
        // Its release was never seen. This is a press of its own.
        (true, false) => (0, false),
    }
}
/// A key that means nothing, so that Windows does not take Win for a press of its own.
fn cover() {
    let press = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xe8),
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [press(KEYBD_EVENT_FLAGS(0)), press(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
}
fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}
/// Opens the Start of the shell instead of the one of Windows, which stays
/// closed when another key was pressed in between. That key means nothing.
fn start(h: HWND, key: u32) -> bool {
    let press = |key: u16, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(key),
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [
        press(0xe8, KEYBD_EVENT_FLAGS(0)),
        press(0xe8, KEYEVENTF_KEYUP),
        press(key as u16, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(h, Some(&mut id));
        let _ = AllowSetForegroundWindow(id);
        if PostMessageW(h, PAGE, WPARAM(START), LPARAM(0)).is_err() {
            return false;
        }
        // The key must come up in any case, by these or by itself.
        SendInput(&keys, size_of::<INPUT>() as i32) == keys.len() as u32
    }
}
unsafe extern "system" fn callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let event = &*(l.0 as *const KBDLLHOOKSTRUCT);
            let own = !event.flags.contains(LLKHF_INJECTED);
            let up = event.flags.contains(LLKHF_UP);
            let win = matches!(event.vkCode, 0x5b | 0x5c);
            if own && (win || ALONE.get()) {
                let others = [
                    VK_CONTROL, VK_SHIFT, VK_MENU, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON,
                ];
                let fresh = win && !held(VIRTUAL_KEY(event.vkCode as u16));
                let free = win && !others.into_iter().any(held);
                let (now, act) = alone(ALONE.get(), event.vkCode, up, fresh, free);
                ALONE.set(now);
                let h = DEST.get();
                if act
                    && h.0 != 0
                    && GetPropW(h, w!("Aether.Start")).0 != 0
                    && start(h, event.vkCode)
                {
                    return LRESULT(1);
                }
            }
            if own && !win {
                let with = held(VK_LWIN) || held(VK_RWIN);
                let (now, rest) = taken(TAKEN.get(), event.vkCode, up, with);
                TAKEN.set(now);
                if rest {
                    return LRESULT(1);
                }
                let h = DEST.get();
                let id = if up || h.0 == 0 {
                    None
                } else if with {
                    page(event.vkCode, held(VK_SHIFT), LONE.get())
                        .filter(|_| !held(VK_CONTROL) && !held(VK_MENU))
                        .filter(|_| GetPropW(h, w!("Aether.Start")).0 != 0)
                } else if LONE.get() {
                    sound(event.vkCode)
                } else {
                    None
                };
                if let Some(id) = id {
                    let mut pid = 0;
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    let _ = AllowSetForegroundWindow(pid);
                    if PostMessageW(h, PAGE, WPARAM(id), LPARAM(0)).is_ok() {
                        if with {
                            TAKEN.set(event.vkCode);
                            cover();
                        }
                        return LRESULT(1);
                    }
                }
            }
            if matches!(event.vkCode, 9 | 18 | 27 | 164 | 165) && own {
                let mut state = STATE.get();
                let tab = event.vkCode == 9;
                let alt = event.flags.contains(LLKHF_ALTDOWN) && (!tab || !held(VK_CONTROL));
                let shift = tab && held(VK_SHIFT);
                let (id, eat) = state.key(event.vkCode as u16, up, alt, shift);
                let h = DEST.get();
                if h.0 != 0 && (id == 0 || PostMessageW(h, PAGE, WPARAM(id), LPARAM(0)).is_ok()) {
                    STATE.set(state);
                    if eat {
                        return LRESULT(1);
                    }
                } else {
                    STATE.set(Cycle(false));
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
pub(super) struct Binding(HHOOK);
impl Binding {
    pub fn attach(h: HWND) -> Result<Self> {
        unsafe {
            let hook =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), GetModuleHandleW(None)?, 0)?;
            DEST.set(h);
            LONE.set(GetShellWindow().0 == 0);
            let _ = SetPropW(h, w!("Aether.AltTab"), HANDLE(1));
            Ok(Self(hook))
        }
    }
}
impl Drop for Binding {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.0);
        }
        DEST.set(HWND(0));
        STATE.set(Cycle(false));
        ALONE.set(false);
        TAKEN.set(0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forward_reverse_cancel_commit() {
        let mut keys = Cycle(false);
        assert_eq!(keys.key(9, false, false, false), (0, false));
        assert_eq!(keys.key(9, false, true, false), (30, true));
        assert_eq!(keys.key(9, false, true, true), (31, true));
        assert_eq!(keys.key(27, false, true, false), (33, true));
        assert_eq!(keys.key(164, true, true, false), (0, false));
        assert_eq!(keys.key(9, false, true, false), (30, true));
        assert_eq!(keys.key(165, true, false, false), (32, false));
    }
    #[test]
    fn win_with_another_key_opens_what_it_stands_for() {
        let at = |c: char, shift| page(c as u32, shift, false);
        assert_eq!(
            (at('E', false), at('S', false), at('S', true)),
            (Some(13), Some(1), Some(11))
        );
        assert_eq!(
            (at('1', false), at('5', false), at('6', false)),
            (Some(50), Some(54), None)
        );
        // Locking, snapping and what has no place in the shell stay with Windows.
        for key in [
            b'L' as u32,
            0x25,
            0x26,
            0x27,
            0x28,
            b'K' as u32,
            0xbe,
            0x20,
            0x100,
        ] {
            assert_eq!(
                (page(key, false, true), page(key, true, true)),
                (None, None)
            );
        }
        // Without Explorer nobody else would answer.
        assert_eq!(
            (at('R', false), page(b'R' as u32, false, true)),
            (None, Some(1))
        );
        assert_eq!((at('E', true), at('V', true)), (None, None));
    }
    #[test]
    fn a_taken_key_leaves_nothing_behind() {
        let e = b'E' as u32;
        assert_eq!(taken(0, e, false, true), (0, false));
        assert_eq!(taken(e, e, false, true), (e, true));
        // Win may come up first.
        assert_eq!(taken(e, e, true, false), (0, true));
        assert_eq!(taken(e, 0x41, true, true), (e, false));
        // The screen was locked in between: typed letters must not lose their release.
        assert_eq!(taken(e, e, false, false), (0, false));
        assert_eq!(taken(0, e, true, false), (0, false));
        assert_eq!(
            (sound(0xaf), sound(0xb3), sound(0x20)),
            (Some(64), Some(41), None)
        );
    }
    #[test]
    fn the_key_of_windows_counts_only_by_itself() {
        let run = |keys: &[(u32, bool, bool, bool)]| {
            let mut state = false;
            let mut out = vec![];
            for (key, up, fresh, free) in keys {
                let (now, act) = alone(state, *key, *up, *fresh, *free);
                state = now;
                out.push(act);
            }
            out
        };
        let down = (0x5b, false, true, true);
        let again = (0x5b, false, false, true);
        let up = (0x5b, true, false, true);
        assert_eq!(run(&[down, again, up]), [false, false, true]);
        // Win+E, whichever of them comes up first.
        let e = (0x45, false, true, true);
        let e_up = (0x45, true, false, true);
        assert_eq!(run(&[down, e, e_up, up]), [false; 4]);
        assert_eq!(run(&[down, e, again, up, e_up]), [false; 5]);
        // A letter that was still down when the key was pressed.
        assert_eq!(run(&[down, e_up, up]), [false, false, true]);
        // Ctrl+Win, and a click while it is held.
        assert_eq!(run(&[(0x5b, false, true, false), up]), [false; 2]);
        assert_eq!(run(&[down, (0x5b, true, false, false)]), [false; 2]);
        // Win+L takes the release away. The next press is a new one.
        assert!(run(&[down, (0x4c, false, true, true), down, up])[3]);
    }
}
