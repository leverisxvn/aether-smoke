//! A drop of smoke at the top of the screen. It says what has just happened,
//! grows as far as that needs, and dissolves again. While a window covers the
//! desktop it stays as a small pill with the time, since the strip is hidden.
use super::*;
use boards::Shown;
use std::collections::VecDeque;

/// Room for the largest thing it says, in layout units.
pub(super) const CANVAS: [i32; 2] = [440, 72];
/// Air between the drop and the top of the screen.
const AIR: f32 = 8.;
const MOST: usize = 4;

struct Event {
    shown: Shown,
    /// How long it stays once somebody can see it.
    stay: Duration,
    since: Option<Instant>,
}
impl Event {
    fn over(&self, now: Instant) -> bool {
        self.since.is_some_and(|t| now >= t + self.stay)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Away,
    /// The smoke gathers here, or has done so.
    Here,
    /// The wind takes it along.
    Leaving,
}
pub(super) struct Island {
    pub(super) panel: Panel,
    /// Takes the hand where the drop is. What one sees lets it through.
    touch: Window,
    /// Where the hand is taken now, on the screen.
    held: RECT,
    origin: [i32; 2],
    phase: Phase,
    hover: bool,
    events: VecDeque<Event>,
    level: Option<(u8, Instant)>,
    /// What has been said already.
    seen: u64,
    song: Option<String>,
    volume: Option<Option<u8>>,
    looked: Option<Instant>,
    covered: bool,
    alone: bool,
}
impl Island {
    pub fn open(bar: HWND, desk: &surface::Desktop, s: &State) -> Result<Self> {
        unsafe {
            let m = surface::margin().ok_or_else(|| anyhow::anyhow!("no smoke"))?;
            let mut r = RECT::default();
            GetWindowRect(desk.window(), &mut r)?;
            let dpi = GetDpiForWindow(desk.window()).max(96);
            let k = panel_scale(dpi).min((r.right - r.left) as f32 / (CANVAS[0] + 40) as f32);
            let [w, h] = CANVAS.map(|v| (v as f32 * k).round() as i32);
            let (x, y) = ((r.left + r.right - w) / 2, r.top + (AIR * k).round() as i32);
            let module = GetModuleHandleW(None)?;
            let class = w!("AetherIsland");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: module.into(),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            let make = |style, name, at: [i32; 4]| {
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | style,
                    class,
                    name,
                    WS_POPUP,
                    at[0],
                    at[1],
                    at[2],
                    at[3],
                    None,
                    None,
                    module,
                    None,
                );
                ensure!(hwnd.0 != 0, "Aether island");
                Ok(Window(hwnd))
            };
            let through = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT;
            let whole = [x - m, y - m, w + 2 * m, h + 2 * m];
            let view = make(through, w!("Aether Island"), whole)?;
            SetLayeredWindowAttributes(view.0, COLORREF(0), 255, LWA_ALPHA)?;
            let touch = make(WINDOW_EX_STYLE(0), w!("Aether Island Touch"), [x, y, 1, 1])?;
            // Nothing to see, but enough for Windows to hand over the pointer.
            SetLayeredWindowAttributes(touch.0, COLORREF(0), 1, LWA_ALPHA)?;
            windows::Win32::UI::Shell::DragAcceptFiles(touch.0, true);
            surface::attach(view.0, desk.window())?;
            let mut panel = Panel::blank(view, ISLAND, bar, k, Some(m));
            panel.board = boards::island(&panel.look);
            Ok(Self {
                panel,
                touch,
                held: RECT::default(),
                origin: [x, y],
                phase: Phase::Away,
                hover: false,
                events: VecDeque::new(),
                level: None,
                seen: s.inbox.latest(),
                song: None,
                volume: None,
                looked: None,
                covered: false,
                alone: false,
            })
        }
    }
    pub fn owns(&self, h: HWND) -> bool {
        h == self.touch.0 || h == self.panel.window.0
    }
    pub fn alive(&self) -> bool {
        surface::attached(self.panel.window.0)
    }
    /// Something is written on it now.
    pub fn speaks(&self) -> bool {
        self.phase != Phase::Away && !matches!(self.panel.look.island.0, Shown::Rest { .. })
    }
    fn tell(&mut self, shown: Shown, seconds: f32) {
        // A burst of messages shows its newest ones.
        while self.events.len() >= MOST {
            self.events.remove(1);
        }
        self.events.push_back(Event {
            shown,
            stay: Duration::from_secs_f32(seconds),
            since: None,
        });
    }
    /// Looks at what the shell has learned since the last time.
    fn listen(&mut self, s: &State, now: Instant, muted: bool) {
        let seen = std::mem::replace(&mut self.seen, s.inbox.latest());
        for id in s.inbox.since(seen) {
            if let Some((shown, seconds)) = boards::arrival(s, id, now) {
                self.tell(shown, seconds);
            }
        }
        let before = self.volume.replace(s.level);
        if let (Some(Some(old)), Some(new)) = (before, s.level)
            && old != new
            && !muted
        {
            self.level = Some((new, now + Duration::from_millis(1500)));
        }
        if self.song.as_ref() != Some(&s.song) {
            let first = self.song.replace(s.song.clone()).is_none();
            // The strip names it as well, where it can be seen.
            if !first && self.covered && s.playing && !s.share && !s.inbox.quiet {
                self.events
                    .retain(|e| !matches!(e.shown, Shown::Song { .. }));
                if let Some(song) = boards::song(s) {
                    self.tell(song, 3.6);
                }
            }
        }
    }
    fn wanted(&mut self, s: &State, now: Instant) -> Option<Shown> {
        if self.alone {
            return None;
        }
        if let Some((n, until)) = self.level {
            if now < until {
                return Some(Shown::Level(n));
            }
            self.level = None;
        }
        while let Some(e) = self.events.front_mut() {
            // The hand on it keeps it there, and a little longer.
            if self.hover && e.since.is_some() {
                e.since = Some((now - e.stay + Duration::from_millis(900)).max(e.since.unwrap()));
            }
            if !e.over(now) {
                e.since.get_or_insert(now);
                return Some(match &e.shown {
                    Shown::Song { .. } => boards::song(s)?,
                    other => other.clone(),
                });
            }
            self.events.pop_front();
        }
        if !self.covered || !surface::style().clock {
            return None;
        }
        Some(if self.hover {
            boards::song(s).unwrap_or_else(|| boards::day(s))
        } else {
            boards::rest(s, now)
        })
    }
    pub fn update(&mut self, s: &State, desk: &surface::Desktop, now: Instant, muted: bool) {
        if self.looked.is_none_or(|t| now >= t) {
            self.looked = Some(now + Duration::from_millis(250));
            self.covered = desk.covered();
            self.alone = desk.outdone();
        }
        self.listen(s, now, muted);
        let wanted = self.wanted(s, now);
        match (&wanted, self.phase) {
            (Some(_), Phase::Away) => {
                self.phase = Phase::Here;
                unsafe {
                    let _ = ShowWindow(self.panel.window.0, SW_SHOWNOACTIVATE);
                }
            }
            (Some(_), Phase::Leaving) => self.phase = Phase::Here,
            (None, Phase::Here) => self.phase = Phase::Leaving,
            (None, Phase::Leaving) if surface::dispersed(self.panel.window.0) => {
                self.phase = Phase::Away;
                self.hover = false;
                unsafe {
                    let _ = ShowWindow(self.panel.window.0, SW_HIDE);
                }
            }
            _ => {}
        }
        if let Some(shown) = wanted
            && shown != self.panel.look.island.0
        {
            // The same thing with another number does not have to come in anew.
            let same = std::mem::discriminant(&shown)
                == std::mem::discriminant(&self.panel.look.island.0)
                && !matches!(shown, Shown::Note { .. });
            if !same || self.phase == Phase::Away {
                surface::turn(self.panel.window.0, 0.999);
            }
            self.panel.say(shown, self.panel.scale);
            if !same && !matches!(self.panel.look.island.0, Shown::Rest { .. }) {
                desk.say(&spoken::line(&self.panel.board));
            }
            self.panel.focus = None;
            self.panel.press = None;
            self.panel.paint(HDC(0));
        }
        let [w, h] = boards::island_size(&self.panel.look);
        let left = (CANVAS[0] - w) / 2;
        let body = [left, 0, left + w, h];
        let shown = self.phase == Phase::Here;
        self.panel.body = Some(body);
        if self.phase != Phase::Away {
            self.panel.mould(shown);
        }
        self.reach(if shown { body } else { [0; 4] });
    }
    /// Takes the hand where the drop is, and nowhere else.
    fn reach(&mut self, body: [i32; 4]) {
        let k = self.panel.scale;
        let [l, t, r, b] = body.map(|v| (v as f32 * k).round() as i32);
        let held = RECT {
            left: self.origin[0] + l,
            top: self.origin[1] + t,
            right: self.origin[0] + r,
            bottom: self.origin[1] + b,
        };
        if held == self.held {
            return;
        }
        self.held = held;
        unsafe {
            if r <= l {
                self.hover = false;
                self.panel.focus = None;
                let _ = ShowWindow(self.touch.0, SW_HIDE);
                return;
            }
            let _ = SetWindowPos(
                self.touch.0,
                HWND_TOPMOST,
                held.left,
                held.top,
                r - l,
                b - t,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    /// What the hand does on it. Some act when it presses something.
    pub fn message(&mut self, msg: &MSG, desk: Option<&surface::Desktop>) -> Option<Act> {
        let h = msg.hwnd;
        if h != self.touch.0 {
            unsafe {
                DispatchMessageW(msg);
            }
            return None;
        }
        let raw = POINT {
            x: msg.lParam.0 as i16 as i32,
            y: (msg.lParam.0 >> 16) as i16 as i32,
        };
        let k = self.panel.scale;
        let [left, ..] = self.panel.body.unwrap_or_default();
        let x = (raw.x as f32 / k).floor() as i32 + left;
        let y = (raw.y as f32 / k).floor() as i32;
        let mut act = None;
        unsafe {
            match msg.message {
                WM_MOUSEMOVE => {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        ..Default::default()
                    };
                    let _ = TrackMouseEvent(&mut track);
                    self.hover = true;
                    self.panel.focus = self.panel.hit(x, y);
                    self.panel.mould(true);
                    let mut at = raw;
                    if let Some(d) = desk
                        && ClientToScreen(h, &mut at).as_bool()
                    {
                        d.pulse(at);
                    }
                }
                // The pointer has left.
                0x02a3 => {
                    self.hover = false;
                    self.panel.focus = None;
                    self.panel.press = None;
                }
                WM_LBUTTONDOWN => {
                    self.panel.press = self.panel.hit(x, y);
                    self.panel.mould(true);
                }
                WM_LBUTTONUP => {
                    let down = self.panel.press.take();
                    let hit = self.panel.hit(x, y);
                    if down == hit {
                        act = Some(self.panel.at(hit).unwrap_or(Act::Page(START)));
                    }
                }
                // Away with it.
                WM_RBUTTONUP | WM_MBUTTONUP => {
                    self.level = None;
                    self.events.pop_front();
                }
                WM_DROPFILES => {
                    let _ = PostMessageW(self.panel.bar, msg.message, msg.wParam, msg.lParam);
                }
                _ => {
                    DispatchMessageW(msg);
                }
            }
        }
        // What has been answered does not have to be said any longer.
        if matches!(act, Some(Act::Note(_) | Act::Code(_))) {
            self.events.pop_front();
        }
        act
    }
}
impl Panel {
    /// Writes something on it, measured with the ink of this scale.
    pub(super) fn say(&mut self, shown: Shown, k: f32) {
        let lines = boards::words(&shown).into_iter();
        let most = lines.map(|(size, text)| wide(text, size, k)).max();
        self.look.island = (shown, most.unwrap_or(0));
        self.board = boards::island(&self.look);
    }
}
/// Something for a preview to say.
pub(super) fn sample(kind: &str, s: &State, now: Instant) -> Shown {
    let agent = |tool: usize, title: &str, under: &str| Shown::Note {
        glyph: "",
        brand: Some(tool),
        title: title.into(),
        under: under.into(),
        sign: "\u{e76c}",
        act: Act::Note(0),
    };
    let arrival = |id| boards::arrival(s, id, now).map(|a| a.0).unwrap_or_default();
    match kind {
        "level" => Shown::Level(s.level.unwrap_or(50)),
        "song" => boards::song(s).unwrap_or_default(),
        "day" => boards::day(s),
        "rest" => boards::rest(s, now),
        "claude" => agent(1, "Claude đã xong", "Aether Smoke"),
        "codex" => agent(0, "Codex chờ bạn trả lời", "Aether Smoke"),
        "gravity" => agent(2, "Antigravity đã dừng", ""),
        "mail" => arrival(2),
        _ => arrival(1),
    }
}
/// Width of a line of text in layout units.
fn wide(text: &str, size: i32, k: f32) -> i32 {
    // Windows forgets about the tighter tracking when it looks for room.
    span(text, size, k) + 2 + crate::words::say(text).chars().count() as i32 / 2
}
pub(super) fn span(text: &str, size: i32, k: f32) -> i32 {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let pixels = (size as f32 * k * 2.).round() as i32;
        let n = surface::measure(dc, pixels, text);
        let _ = DeleteDC(dc);
        (n as f32 / (2. * k)).ceil() as i32
    }
}

/// Brings the program of a tool to the front, wherever it runs.
pub(in super::super) fn summon(tool: crate::agents::Tool) -> bool {
    windows_now().into_iter().any(|e| {
        let Action::Window(h) = e.action else {
            return false;
        };
        belongs(h, tool) && activate(&Action::Window(h))
    })
}
/// Whether a window is one of the program of a tool.
pub(super) fn belongs(h: HWND, tool: crate::agents::Tool) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    controls::process_name(pid)
        .is_some_and(|n| n.to_lowercase().contains(&tool.name().to_lowercase()))
}
