//! Fingers. A tap is a press, a long one the right button, and what glides turns pages.
//! Everything else in the shell knows only a hand with a pointer, so a finger is told to
//! it in those words. Pens and mice go their usual way through Windows.
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::ScreenToClient,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::{KeyboardAndMouse::GetCapture, Pointer::GetPointerType},
        WindowsAndMessaging::*,
    },
};

/// Posted to a panel when a finger has glided over it: 1 for what comes next, -1 for
/// what was before in `wParam`, and in `lParam` whether it went up or down.
pub const GLIDE: u32 = WM_APP + 72;
const LEAVE: u32 = 0x02a3;
/// A finger is never quite still.
const STILL: f32 = 12.;
/// So far it goes for one page.
const PAGE: f32 = 90.;
const LONG: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Say {
    /// Like a mouse, at the place of the finger.
    Move,
    Down,
    Up,
    Right,
    /// Which way, and whether that was up or down.
    Glide(i32, bool),
    Away,
}
#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u32,
    from: [i32; 2],
    since: Instant,
    /// Along which side it glides, and how many pages have been turned.
    way: Option<(bool, i32)>,
    /// It holds something that follows it: a slider, an icon, the light.
    holds: bool,
}
impl Finger {
    fn moved(&mut self, at: [i32; 2], scale: f32, holds: bool) -> Vec<Say> {
        self.holds |= holds && self.way.is_none();
        if self.holds {
            return vec![Say::Move];
        }
        let [dx, dy] = [0, 1].map(|i| (at[i] - self.from[i]) as f32 / scale);
        if self.way.is_none() && dx.hypot(dy) > STILL {
            self.way = Some((dy.abs() > dx.abs(), 0));
        }
        let Some((upright, done)) = &mut self.way else {
            return vec![];
        };
        // What lies to the right or below comes when the finger goes left or up.
        let far = -(if *upright { dy } else { dx });
        // The first page comes early, so that a short flick is enough.
        let pages = ((far.abs() + PAGE * 0.5) / PAGE) as i32 * far.signum() as i32;
        let step = (pages - *done).signum();
        *done = pages;
        if step == 0 {
            vec![]
        } else {
            vec![Say::Glide(step, *upright)]
        }
    }
    fn lifted(&self, now: Instant) -> Vec<Say> {
        match self.way {
            Some(_) => vec![Say::Away],
            None if !self.holds && now - self.since >= LONG => vec![Say::Right, Say::Away],
            None => vec![Say::Up, Say::Away],
        }
    }
}
thread_local! {static NOW: Cell<Option<Finger>> = const { Cell::new(None) };}

/// A test has no digitizer, and Windows lets nobody post the messages of one. It says
/// the same three things in words of its own: down, on its way, up.
const REPLAY: u32 = WM_APP + 74;
fn replay(m: u32) -> Option<u32> {
    static TEST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let said = [WM_POINTERDOWN, WM_POINTERUPDATE, WM_POINTERUP];
    let m = *said.get(m.checked_sub(REPLAY)? as usize)?;
    TEST.get_or_init(|| std::env::var_os("AETHER_REPLAY_POINTER").is_some())
        .then_some(m)
}
fn touch(id: u32) -> bool {
    let mut kind = POINTER_INPUT_TYPE::default();
    unsafe { GetPointerType(id, &mut kind) }.is_ok() && kind == PT_TOUCH
}
/// True when the message was a finger, and has been said in other words. `glides` is
/// for windows with pages. On the others a finger drags like a hand.
pub fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM, glides: bool) -> bool {
    let id = w.0 as u32 & 0xffff;
    let m = match (m, replay(m)) {
        (_, Some(m)) => m,
        (WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP, _) if touch(id) => m,
        _ => return false,
    };
    let screen = [l.0 as i16 as i32, (l.0 >> 16) as i16 as i32];
    let mut at = POINT {
        x: screen[0],
        y: screen[1],
    };
    let now = Instant::now();
    let said = match (m, NOW.get()) {
        // One finger at a time. The others wait until it is gone.
        (WM_POINTERDOWN, Some(f)) if f.id != id && f.since.elapsed() < LONG * 20 => vec![],
        (WM_POINTERDOWN, _) => {
            NOW.set(Some(Finger {
                id,
                from: screen,
                since: now,
                way: None,
                holds: !glides,
            }));
            vec![Say::Move, Say::Down]
        }
        (WM_POINTERUPDATE, Some(mut f)) if f.id == id => {
            let scale = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.;
            let said = f.moved(screen, scale, unsafe { GetCapture() } == h);
            NOW.set(Some(f));
            said
        }
        (WM_POINTERUP, Some(f)) if f.id == id => {
            NOW.set(None);
            let still = [0, 1].iter().all(|&i| (screen[i] - f.from[i]).abs() < 16);
            // On the strip a long press that did not move is the right button too.
            let f = Finger {
                holds: f.holds && !(still && !glides),
                ..f
            };
            f.lifted(now)
        }
        _ => vec![],
    };
    unsafe {
        let _ = ScreenToClient(h, &mut at);
        let place = LPARAM(((at.y as isize) << 16) | (at.x as isize & 0xffff));
        for s in said {
            let (m, w, l) = match s {
                Say::Move => (WM_MOUSEMOVE, WPARAM(1), place),
                Say::Down => (WM_LBUTTONDOWN, WPARAM(1), place),
                Say::Up => (WM_LBUTTONUP, WPARAM(0), place),
                Say::Right => (WM_RBUTTONUP, WPARAM(0), place),
                Say::Glide(d, upright) => (GLIDE, WPARAM(d as usize), LPARAM(upright as isize)),
                Say::Away => (LEAVE, WPARAM(0), LPARAM(0)),
            };
            let _ = PostMessageW(h, m, w, l);
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    fn finger(holds: bool) -> Finger {
        Finger {
            id: 1,
            from: [100, 100],
            since: Instant::now(),
            way: None,
            holds,
        }
    }
    #[test]
    fn a_tap_trembles_and_is_still_a_tap() {
        let mut f = finger(false);
        assert_eq!(f.moved([106, 96], 1., false), vec![]);
        assert_eq!(f.lifted(f.since), vec![Say::Up, Say::Away]);
        assert_eq!(f.lifted(f.since + LONG), vec![Say::Right, Say::Away]);
    }
    #[test]
    fn a_glide_turns_pages_and_presses_nothing() {
        let mut f = finger(false);
        let mut turned = 0;
        for x in (0..=200).step_by(5) {
            for s in f.moved([100 - x, 101], 1., false) {
                let Say::Glide(d, false) = s else {
                    panic!("{s:?}")
                };
                turned += d;
            }
        }
        assert_eq!(turned, 2);
        // Back again, without letting go.
        for x in (0..=200).rev().step_by(5) {
            for s in f.moved([100 - x, 101], 1., false) {
                turned += match s {
                    Say::Glide(d, _) => d,
                    _ => 0,
                };
            }
        }
        assert_eq!(turned, 0);
        assert_eq!(f.lifted(f.since + LONG), vec![Say::Away]);
    }
    #[test]
    fn a_slider_follows_the_finger() {
        let mut f = finger(false);
        assert_eq!(f.moved([104, 100], 1., true), vec![Say::Move]);
        assert_eq!(f.moved([300, 100], 1., false), vec![Say::Move]);
        assert_eq!(f.lifted(f.since + LONG), vec![Say::Up, Say::Away]);
    }
}
