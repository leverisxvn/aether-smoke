//! While a game or a film fills the whole screen nobody sees the smoke. It is drawn
//! into its lamp, and everything that made it goes back to the graphics chip. When
//! the screen is free again it breathes out of the lamp.
use super::*;

#[derive(Clone, Copy, Default)]
pub(super) enum Doze {
    #[default]
    Awake,
    /// Something fills the screen since then.
    Drowsy(Instant),
    /// The smoke goes into the lamp, which can be seen on another screen.
    Leaving(Instant),
    Asleep,
}
/// Many things fill the screen for a moment: a cut-out, the list of all windows.
const PATIENCE: Duration = Duration::from_millis(2500);

/// The window that has the keyboard. On a desktop that is not the one of the screen
/// Windows does not say which, so that a test names it.
pub(super) fn front(desk: HWND) -> HWND {
    static TEST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    unsafe {
        if *TEST.get_or_init(|| std::env::var_os("AETHER_REPLAY_POINTER").is_some()) {
            let named = GetPropW(desk, w!("Aether.Test.Front")).0;
            return if named != 0 { HWND(named) } else { desk };
        }
        GetForegroundWindow()
    }
}
/// A window in front that wants to be alone, and not a sheet of glass over all.
fn solid(front: HWND) -> bool {
    unsafe {
        let style = GetWindowLongW(front, GWL_EXSTYLE) as u32;
        let mut name = [0u16; 16];
        let n = GetClassNameW(front, &mut name).max(0) as usize;
        IsWindowVisible(front).as_bool()
            && !IsIconic(front).as_bool()
            && style & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0) == 0
            // The desktop of Windows, after all windows have been put away.
            && String::from_utf16_lossy(&name[..n]) != "WorkerW"
    }
}
impl Desktop {
    /// Nothing of the smoke is there.
    pub fn asleep(&self) -> bool {
        CURRENT.with_borrow(|s| s.as_ref().is_some_and(|s| s.asleep()))
    }
    pub(super) fn doze(&self, motion: bool) {
        let now = Instant::now();
        let due = CURRENT.with_borrow_mut(|s| {
            let s = s.as_mut()?;
            if s.nodded.is_some_and(|t| now < t) {
                return None;
            }
            // The last breath is short, and what follows it should not be late.
            let next = if matches!(s.doze, Doze::Leaving(_)) {
                60
            } else {
                300
            };
            s.nodded = Some(now + Duration::from_millis(next));
            (s.gpu.is_some() || s.asleep()).then_some(s.doze)
        });
        let Some(state) = due else { return };
        // For a moment nothing is in front, for example while Windows asks for leave.
        let front = front(self.0);
        let known = front.0 != 0;
        let away = self.outdone() && solid(front);
        let next = match state {
            Doze::Asleep if known && !away => {
                self.wake(motion);
                return;
            }
            Doze::Awake if away => Doze::Drowsy(now),
            Doze::Drowsy(_) | Doze::Leaving(_) if known && !away => Doze::Awake,
            Doze::Drowsy(since) if now >= since + PATIENCE => {
                let (busy, seen) = CURRENT.with_borrow(|s| {
                    let Some(s) = s else { return (true, false) };
                    let busy = s.gpu.as_ref().is_some_and(|g| g.has_sheet());
                    (busy, s.rooms.iter().any(|r| r.shows()))
                });
                match (busy, seen && motion) {
                    (true, _) => return,
                    (_, true) => Doze::Leaving(now),
                    _ => return self.sleep(),
                }
            }
            Doze::Leaving(since) => {
                let gone = CURRENT.with_borrow(|s| {
                    let g = s.as_ref().and_then(|s| s.gpu.as_ref());
                    g.is_none_or(|g| !g.breathes())
                });
                if gone || now >= since + Duration::from_millis(2500) {
                    return self.sleep();
                }
                return;
            }
            _ => return,
        };
        CURRENT.with_borrow_mut(|s| {
            let Some(s) = s else { return };
            s.doze = next;
            if let Some(g) = &mut s.gpu {
                g.breathe(!matches!(next, Doze::Leaving(_)));
                s.next_vapor = Some(now);
            }
        });
    }
    fn sleep(&self) {
        CURRENT.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.doze = Doze::Asleep;
            }
        });
        // Dark windows come first. Behind the others lies the picture of Windows.
        rooms::settle(self.0);
        CURRENT.with_borrow_mut(|s| {
            let Some(s) = s else { return };
            s.gpu = None;
            s.misty = false;
            s.next_vapor = None;
        });
        material::Vapor::discard_device();
        unsafe {
            let _ = RemovePropW(self.0, w!("Aether.Vapor.Frames"));
            let _ = SetPropW(self.0, w!("Aether.Desktop.Asleep"), HANDLE(1));
            let _ = InvalidateRect(self.0, None, false);
            // The driver takes a second to let go. Then the rest can be tidied.
            SetTimer(self.0, NIGHT, 2000, None);
        }
        vapor_ui::tidy();
    }
    /// Takes about a twentieth of a second. Does nothing when it is awake.
    pub fn wake(&self, motion: bool) {
        if !self.asleep() {
            return;
        }
        CURRENT.with_borrow_mut(|s| {
            let Some(s) = s else { return };
            s.doze = Doze::Awake;
            s.init_display(self.0);
            if motion && let Some(g) = &mut s.gpu {
                g.hold();
            }
        });
        unsafe {
            let _ = KillTimer(self.0, NIGHT);
            let _ = RemovePropW(self.0, w!("Aether.Desktop.Asleep"));
        }
    }
}
/// The timer that tidies up once the driver has let go.
pub(super) const NIGHT: usize = 9;
impl Scene {
    pub(super) fn asleep(&self) -> bool {
        matches!(self.doze, Doze::Asleep)
    }
}
