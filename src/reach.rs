//! The strip for those who have no pointer in their hand: the arrows walk along it, and
//! a screen reader hears what is on it. The light goes where the keys are, as it goes
//! where the hand is.
use super::*;
use crate::reader::{ASKED, Part, Role, State as Is, Wish, key};

impl Scene {
    /// Everything on the strip that can be pressed, from left to right.
    fn along(&self) -> Vec<usize> {
        let there = |&i: &usize| {
            let r = self.tiles[i].r;
            // A pin that was never given a program is only a place.
            let named = !(4..=8).contains(&i) || !self.label(i).1.is_empty();
            r.right > r.left && named && (Self::dock(i) || !self.profile.dock_only)
        };
        let mut all: Vec<usize> = (1..self.tiles.len()).filter(there).collect();
        all.sort_by_key(|&i| self.tiles[i].r.left);
        all
    }
    fn middle(&self, i: usize) -> LPARAM {
        let r = self.tiles[i].r;
        let [x, y] = [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
        LPARAM(((y as isize) << 16) | (x as isize & 0xffff))
    }
    /// The keys are on this one now. It rises and glows as if a hand were over it.
    fn aim_at(&mut self, i: Option<usize>) {
        self.keyed = i;
        self.hot = i;
        self.hover = Thumbnail::default();
        self.lens = None;
        if let Some(i) = i {
            let l = self.middle(i);
            let at = [l.0 as i16 as f32, (l.0 >> 16) as i16 as f32];
            self.lens = Self::dock(i).then_some(at[0] as i32);
            self.touch(self.uv(at[0], at[1]), false);
        } else if let Some(g) = &mut self.gpu {
            g.leave();
        }
        self.last = Instant::now();
        self.next_ink = Some(self.last);
        self.next_vapor = Some(self.last);
        unsafe {
            let _ = InvalidateRect(self.window, Some(&self.dock_area()), false);
        }
    }
    /// True when the key was for the strip.
    fn steer(&mut self, vk: usize, back: bool) -> bool {
        let list = self.along();
        let n = list.len();
        if n == 0 {
            return false;
        }
        let now = self.keyed.and_then(|k| list.iter().position(|i| *i == k));
        let to = match (vk, now) {
            (37..=40 | 9, None) => list.iter().position(|i| *i == 2).unwrap_or(0),
            (37 | 38, Some(i)) => (i + n - 1) % n,
            (9, Some(i)) if back => (i + n - 1) % n,
            (39 | 40 | 9, Some(i)) => (i + 1) % n,
            (36, Some(_)) => 0,
            (35, Some(_)) => n - 1,
            (13 | 32, Some(i)) => {
                self.push(list[i]);
                return true;
            }
            (27, Some(_)) => {
                self.aim_at(None);
                return true;
            }
            _ => return false,
        };
        self.aim_at(Some(list[to]));
        true
    }
    /// A press like that of a hand, once nothing is borrowed any more.
    fn push(&self, i: usize) {
        for m in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
            unsafe {
                let _ = PostMessageW(self.window, m, WPARAM(0), self.middle(i));
            }
        }
    }
    fn word(&self, i: usize) -> (String, String) {
        let say = |t: &str| crate::words::say(t).into_owned();
        let plain = |t: &str| (say(t), String::new());
        let (level, battery, alerts) = self.status;
        match i {
            2 => ("Aether".into(), say("Mở ứng dụng")),
            3 => plain("Tệp"),
            11 if self.flash.as_ref().is_some_and(|f| f.0 == "\u{e7a7}") => plain("Hoàn tác"),
            11 => {
                let t = unsafe { GetLocalTime() };
                let mut line = format!("{}, {}:{:02}", say("Hôm nay"), t.wHour, t.wMinute);
                if let Some((_, words, _)) = &self.flash {
                    line += &format!(", {}", say(words));
                } else if alerts > 0 {
                    line += &format!(", {}: {alerts}", say("Thông báo"));
                }
                (line, String::new())
            }
            14 => {
                let mut line = say("Điều khiển");
                if let Some(n) = level {
                    line += &format!(", {} {n}%", say("Âm lượng"));
                }
                if let Some(n) = battery {
                    line += &format!(", {} {n}%", say("Pin"));
                }
                (line, String::new())
            }
            15 if !self.song.is_empty() => {
                (format!("{}, {}", say("Nhạc"), self.song), String::new())
            }
            17 => plain("Phát hoặc tạm dừng"),
            i => (self.called(i).trim().to_owned(), String::new()),
        }
    }
    fn parts(&self) -> Vec<(Part, usize)> {
        let part = |i: usize| {
            let r = self.tiles[i].r;
            let (name, hint) = self.word(i);
            // A window keeps its place in the ear when the row moves.
            let id = match i.checked_sub(FIRST).and_then(|i| self.tasks.get(i)) {
                Some(t) => key(("window", t.0.hwnd.0)),
                None => key(("tile", i)),
            };
            let role = match i {
                17 => Is::Switch(self.playing),
                _ => Is::Plain,
            };
            let part = Part {
                key: id,
                name,
                hint,
                role: Role::Button(role),
                at: [r.left, r.top, r.right - r.left, r.bottom - r.top],
            };
            (part, i)
        };
        self.along().into_iter().map(part).collect()
    }
    /// What a screen reader asks for.
    fn grant(&mut self, id: u64, wish: Wish) {
        let Some((_, i)) = self.parts().into_iter().find(|p| p.0.key == id) else {
            return;
        };
        match wish {
            Wish::Press => self.push(i),
            Wish::Focus => self.aim_at(Some(i)),
            _ => {}
        }
    }
}
/// The name of the window for a screen reader.
pub(super) const NAME: &str = "Dải Aether";
impl Desktop {
    /// Tells whoever listens what is on the strip. Windows may call back into this
    /// thread meanwhile, so nothing is borrowed while it speaks.
    pub fn speak(&self) {
        if !self.2.heard() {
            return;
        }
        let known = CURRENT.with_borrow(|s| {
            let s = s.as_ref()?;
            let parts = s.parts();
            let on = s.keyed.and_then(|k| parts.iter().find(|p| p.1 == k));
            let on = on.map(|p| p.0.key);
            Some((parts.into_iter().map(|p| p.0).collect(), on))
        });
        if let Some((parts, on)) = known {
            self.2.tell(NAME, parts, on);
        }
    }
    /// Keys that walk along the strip, and what a screen reader asks for. Everything
    /// else goes its usual way.
    pub fn steer(&self, msg: &MSG) -> bool {
        if msg.hwnd != self.0 {
            return false;
        }
        if msg.message == ASKED {
            while let Some((id, wish)) = self.2.wish() {
                CURRENT.with_borrow_mut(|s| {
                    if let Some(s) = s {
                        s.grant(id, wish);
                    }
                });
            }
            self.speak();
            return true;
        }
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let other = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let done = !other
            && CURRENT.with_borrow_mut(|s| {
                s.as_mut().is_some_and(|s| {
                    s.carry.is_none() && s.lift.is_none() && s.steer(msg.wParam.0, back)
                })
            });
        if done {
            self.speak();
        }
        done
    }
    /// Takes the keyboard, with the light on the first button.
    pub fn listen(&self) {
        unsafe {
            let _ = SetForegroundWindow(self.0);
        }
        CURRENT.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.keyed = None;
                s.steer(9, false);
            }
        });
        self.speak();
    }
    /// Said once to whoever listens. Nothing on the screen changes.
    pub fn say(&self, words: &str) {
        self.2.say(words);
    }
}
