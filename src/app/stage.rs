//! The window of an app. It paints when something has changed and sleeps otherwise:
//! an app that nobody touches takes no part of the processor at all.
use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use windows::Win32::{
    Graphics::{Dwm::*, Gdi::*},
    System::{Com::*, LibraryLoader::GetModuleHandleW},
    UI::{
        Controls::MARGINS,
        HiDpi::*,
        Input::{Ime::*, KeyboardAndMouse::*},
        Shell::*,
        WindowsAndMessaging::*,
    },
};

/// How high the heading is. There the window can be taken and moved.
pub const HEAD: f32 = 46.;
const OPENS: f32 = 0.52;
const CLOSES: f32 = 0.30;
const LEAST: [i32; 2] = [460, 320];
/// It has no name in this version of the bindings.
const WM_MOUSELEAVE: u32 = 0x02a3;
/// Some work beside is done.
const WAKE: u32 = WM_APP + 9;
pub const SHUT: Id = u64::MAX - 1;
const LESS: Id = u64::MAX - 2;
const MORE: Id = u64::MAX - 3;
const ASIDE: Id = u64::MAX - 4;
const MENU: Id = u64::MAX - 1000;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub code: u16,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}
impl Key {
    fn now(code: u16) -> Self {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
        Self {
            code,
            ctrl: down(VK_CONTROL),
            shift: down(VK_SHIFT),
            alt: down(VK_MENU),
        }
    }
}
#[derive(Clone, Debug)]
pub enum Event {
    /// The hand went down on a spot. `again`: how often in a row.
    Press {
        id: Id,
        at: [f32; 2],
        again: u32,
        key: Key,
    },
    /// It went up where it went down, or a key did the same.
    Click {
        id: Id,
        at: [f32; 2],
        key: Key,
    },
    Right {
        id: Option<Id>,
        at: [f32; 2],
    },
    Pull {
        id: Id,
        at: [f32; 2],
    },
    Drop {
        id: Id,
    },
    Wheel {
        by: f32,
        at: [f32; 2],
        key: Key,
    },
    Key(Key),
    Type(char),
    /// One of a menu, or of a question.
    Chosen(Id),
    /// Something beside is done, or it is time.
    Wake,
    Paths {
        list: Vec<PathBuf>,
        copy: bool,
        at: [f32; 2],
    },
    /// The window is looked at, or not.
    Front(bool),
    Back(bool),
}
pub trait App {
    fn name(&self) -> String;
    fn start(&mut self, _: &mut Cue) {}
    fn draw(&mut self, p: &mut Pen, c: &mut Cue);
    /// True when it was meant for the app.
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool;
    /// Dots of its own, below what the pen draws.
    fn under(&mut self, _: &mut [u32], _: [usize; 2], _: &Pen) {}
    /// False when it is not done yet, because it has to ask.
    fn leave(&mut self, _: &mut Cue) -> bool {
        true
    }
    /// How dense its smoke is.
    fn thick(&self) -> f32 {
        1.
    }
    fn body(&self) -> Ground {
        Ground::Smoke { side: 0. }
    }
    /// The window is made of layers, and there is a film below what the pen draws.
    fn film(&self) -> bool {
        false
    }
    /// Where one sees through to the film, and how far the smoke before it has gone.
    fn hole(&self) -> Option<(Area, f32)> {
        None
    }
    /// It shows the picture by itself, with something of its own below.
    fn show(&mut self, _: &[u32], _: [usize; 2]) -> bool {
        false
    }
    fn size(&self) -> [i32; 2] {
        [1080, 700]
    }
    /// The heading and its buttons can go while nobody needs them.
    fn bare(&self) -> bool {
        false
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Ground {
    Smoke {
        side: f32,
    },
    /// Black that the app fills by itself.
    Dark,
}
pub struct Item {
    pub id: Id,
    pub glyph: &'static str,
    pub name: String,
    pub keys: &'static str,
    pub on: bool,
}
pub fn item(id: Id, glyph: &'static str, name: &str, keys: &'static str) -> Item {
    Item {
        id,
        glyph,
        name: name.into(),
        keys,
        on: true,
    }
}
struct Menu {
    at: [f32; 2],
    items: Vec<Item>,
    /// A question has words above its answers and stands in the middle.
    ask: Option<[String; 2]>,
    line: Option<usize>,
}
struct Veil {
    area: Area,
    since: Instant,
    long: f32,
}
/// What an app can ask of its window.
pub struct Cue {
    pub window: HWND,
    pub scale: f32,
    pub dt: f32,
    pub now: Instant,
    /// Another picture right after this one.
    pub moving: bool,
    pub dirty: bool,
    pub wake: Option<Instant>,
    pub shut: bool,
    pub full: bool,
    pub caret: Option<[f32; 2]>,
    /// Where the names of the signs stand, when they would cover something.
    pub tips: Option<f32>,
    veils: Vec<Veil>,
    menu: Option<Menu>,
    toast: Option<(String, Instant)>,
}
impl Cue {
    pub fn blank() -> Self {
        Self {
            window: HWND(0),
            scale: 1.,
            dt: 0.,
            now: Instant::now(),
            moving: false,
            dirty: true,
            wake: None,
            shut: false,
            full: false,
            caret: None,
            tips: None,
            veils: vec![],
            menu: None,
            toast: None,
        }
    }
    /// This part gathers anew from smoke.
    pub fn veil(&mut self, area: Area) {
        self.veils.retain(|v| v.area != area);
        if self.veils.len() < 4 {
            self.veils.push(Veil {
                area,
                since: Instant::now(),
                long: 0.34,
            });
        }
        self.dirty = true;
    }
    pub fn after(&mut self, t: Duration) {
        let at = Instant::now() + t;
        self.wake = Some(self.wake.map_or(at, |w| w.min(at)));
    }
    pub fn menu(&mut self, at: [f32; 2], items: Vec<Item>) {
        self.menu = Some(Menu {
            at,
            items,
            ask: None,
            line: None,
        });
        self.dirty = true;
    }
    pub fn ask(&mut self, title: &str, words: &str, answers: Vec<Item>) {
        self.menu = Some(Menu {
            at: [0.; 2],
            line: Some(answers.len().saturating_sub(1)),
            items: answers,
            ask: Some([title.into(), words.into()]),
        });
        self.dirty = true;
    }
    pub fn say(&mut self, words: &str) {
        self.toast = Some((words.into(), Instant::now()));
        self.dirty = true;
    }
    /// Half of every second, for the caret. It starts anew with each key, and after a while
    /// without one it stands still: then the window does nothing at all.
    pub fn blink(&mut self, since: Instant) -> bool {
        let ms = since.elapsed().as_millis() as u64;
        if ms > 5_300 {
            return true;
        }
        self.after(Duration::from_millis(530 - ms % 530 + 1));
        (ms / 530).is_multiple_of(2)
    }
}
struct Stage {
    app: Box<dyn App>,
    pen: Pen,
    cue: Cue,
    /// The picture, and how large it is.
    paper: Vec<u32>,
    dots: [usize; 2],
    fog: fog::Fog,
    scratch: Vec<u32>,
    /// It gathers, it is there, or it goes.
    born: Option<Instant>,
    gone: Option<Instant>,
    last: Instant,
    down: Option<(Id, [f32; 2], bool)>,
    clicks: (u32, Instant, [f32; 2]),
    since_hot: Instant,
    high: Option<u16>,
    front: bool,
    glide: f32,
    before: Option<(WINDOWPLACEMENT, WINDOW_STYLE)>,
    reader: Option<crate::reader::Reader>,
}
thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<(u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
}
static TINY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// An app whose window is meant to be narrow.
static SLIM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Lets a window be as small as a bar.
pub fn tiny(yes: bool) {
    TINY.store(yes, std::sync::atomic::Ordering::Relaxed);
}
pub fn wake(window: HWND) {
    unsafe {
        let _ = PostMessageW(window, WAKE, WPARAM(0), LPARAM(0));
    }
}
pub fn works() -> Result<IWICImagingFactory> {
    Ok(unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? })
}
impl Stage {
    fn new(app: Box<dyn App>, window: HWND, scale: f32) -> Result<Self> {
        let now = Instant::now();
        let mut cue = Cue::blank();
        (cue.window, cue.scale) = (window, scale);
        let seed = std::process::id() as f32 % 97.;
        Ok(Self {
            app,
            pen: Pen::new(scale)?,
            cue,
            paper: vec![],
            dots: [0; 2],
            fog: fog::Fog::new(seed),
            scratch: vec![],
            born: Some(now),
            gone: None,
            last: now,
            down: None,
            clicks: (0, now, [0.; 2]),
            since_hot: now,
            high: None,
            front: true,
            glide: 0.,
            before: None,
            reader: None,
        })
    }
    fn unit(&self, l: LPARAM) -> [f32; 2] {
        [(l.0 & 0xffff) as i16, (l.0 >> 16 & 0xffff) as i16].map(|v| v as f32 / self.pen.scale)
    }
    /// Draws all of it. The dots are handed to `out` at the end.
    fn paint(&mut self, size: [usize; 2]) -> Result<()> {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.05);
        self.last = now;
        if self.paper.len() != size[0] * size[1] {
            self.paper = vec![0; size[0] * size[1]];
        }
        self.dots = size;
        let mut paper = std::mem::take(&mut self.paper);
        let out = &mut paper[..];
        let [w, h] = size;
        let scale = self.cue.scale;
        self.pen.scale = scale;
        self.pen.size = [w as f32 / scale, h as f32 / scale];
        (self.cue.dt, self.cue.now, self.cue.moving) = (dt, now, false);
        self.cue.dirty = false;
        self.cue.wake = None;
        self.cue.caret = None;
        self.cue.tips = None;
        // A hand that moves stirs it, and it comes to rest by itself.
        self.glide *= (-3.2 * dt).exp();
        let busy = self.born.is_some() || self.gone.is_some() || !self.cue.veils.is_empty();
        let ground = self.app.body();
        if matches!(ground, Ground::Smoke { .. }) || busy {
            let force = self.glide.min(1.) * 1.6 + if busy { 2.4 } else { 0. };
            if force > 0.02 {
                self.fog.blow(dt * force);
            }
        }
        let thick = self.app.thick();
        match ground {
            Ground::Smoke { side } => {
                let how = fog::Body {
                    hand: self.pen.hand.map(|v| v.map(|n| n * scale)),
                    scale,
                    smoke: thick * if self.front { 1. } else { 0.55 },
                    side: side * scale,
                };
                fog::body(out, w, h, &self.fog, &how);
                self.app.under(out, size, &self.pen);
            }
            Ground::Dark => {
                out.fill(0xff08_0808);
                self.app.under(out, size, &self.pen);
            }
        }
        if let Some((area, open)) = self.app.hole() {
            let [x, y, hw, hh] = area.map(|n| (n * scale).round() as i32);
            let area = [
                x.max(0),
                y.max(0),
                (x + hw).min(w as i32),
                (y + hh).min(h as i32),
            ];
            if open >= 1. {
                for line in out
                    .chunks_mut(w)
                    .take(area[3].max(0) as usize)
                    .skip(area[1] as usize)
                {
                    line[area[0] as usize..area[2].max(area[0]) as usize].fill(0);
                }
            } else {
                self.scratch.resize(w * h, 0);
                self.fog.blow(dt * 2.);
                let (fog, scratch) = (&self.fog, &mut self.scratch);
                let how = fog::Waft {
                    area,
                    t: (1. - open).powi(2),
                    scale,
                    bare: true,
                    gone: true,
                };
                scratch.copy_from_slice(out);
                fog::waft(out, scratch, w, h, fog, how);
                self.cue.moving = true;
            }
        }
        self.pen.onto(paper, size, scale);
        self.pen.begin();
        self.app.draw(&mut self.pen, &mut self.cue);
        self.chrome();
        let mut paper = self.pen.end();
        let out = &mut paper[..];
        self.point();
        self.tell();
        // Smoke goes over the finished picture.
        let mut wafts = vec![];
        self.cue.veils.retain(|v| {
            let t = v.since.elapsed().as_secs_f32() / v.long;
            if t < 1. {
                let [x, y, vw, vh] = v.area.map(|n| (n * scale) as i32);
                wafts.push(fog::Waft {
                    area: [x, y, x + vw, y + vh],
                    t: 1. - (1. - t).powi(2),
                    scale,
                    bare: false,
                    gone: false,
                });
            }
            t < 1.
        });
        let whole = [0, 0, w as i32, h as i32];
        let bare = |t, gone| fog::Waft {
            area: whole,
            t,
            scale,
            bare: true,
            gone,
        };
        if let Some(t) = self.gone.map(|t| t.elapsed().as_secs_f32() / CLOSES) {
            wafts = vec![bare(1. - t.min(1.), true)];
        } else if let Some(t) = self.born.map(|t| t.elapsed().as_secs_f32() / OPENS) {
            if t < 1. {
                wafts = vec![bare(1. - (1. - t).powi(2), false)];
            } else {
                self.born = None;
                self.solid(true);
            }
        }
        let moving = !wafts.is_empty();
        if moving {
            self.scratch.resize(w * h, 0);
            let (fog, scratch) = (&self.fog, &mut self.scratch);
            for one in wafts {
                scratch.copy_from_slice(out);
                fog::waft(out, scratch, w, h, fog, one);
            }
        } else if !self.scratch.is_empty() {
            self.scratch = vec![];
        }
        self.cue.moving |= moving || self.glide > 0.03;
        let window = self.cue.window;
        if window.0 != 0 && !self.app.show(out, size) {
            present(window, out, size);
        }
        self.paper = paper;
        Ok(())
    }
    /// What every window has: its three buttons, the menu, the tip and the edge.
    fn chrome(&mut self) {
        let (p, c) = (&mut self.pen, &mut self.cue);
        let [w, h] = p.size;
        if !self.app.bare() && c.window.0 >= 0 {
            let most = unsafe { IsZoomed(c.window).as_bool() };
            for (i, (id, glyph, name)) in [
                (SHUT, "\u{e8bb}", "Đóng"),
                (MORE, if most { "\u{e923}" } else { "\u{e922}" }, "Phóng to"),
                (LESS, "\u{e921}", "Thu nhỏ"),
            ]
            .into_iter()
            .enumerate()
            {
                let at = [w - 42. - i as f32 * 36., 8., 32., 30.];
                let hot = p.hot == Some(id);
                if hot {
                    p.plate(at, 8., if p.held == Some(id) { 0.2 } else { 0.12 });
                }
                p.icon(glyph, at, 10., if hot { LOUD } else { CALM });
                p.spot(id, at, Kind::Button, name);
            }
        }
        if let Some((words, since)) = &c.toast {
            let t = since.elapsed().as_secs_f32();
            if t < 2.6 {
                let a = (t / 0.16).min(1.) * ((2.6 - t) / 0.3).min(1.);
                let words = words.clone();
                let shown = crate::words::say(&words).into_owned();
                let long = p.width(&shown, Face::Text, 13.) + 36.;
                let at = [(w - long) * 0.5, h - 62., long, 36.];
                p.fill(at, 18., 0.13, 0.96 * a);
                p.edge(at, 18., 0.16 * a);
                p.raw(&shown, at, Face::Text, 13., LOUD * a, Side::Middle);
                if !(0.2..2.3).contains(&t) {
                    c.moving = true;
                } else {
                    c.after(Duration::from_secs_f32(2.31 - t));
                }
            } else {
                c.toast = None;
            }
        }
        if let Some(m) = &c.menu {
            p.spot(ASIDE, [0., 0., w, h], Kind::Ground, "");
            match &m.ask {
                Some([title, words]) => {
                    p.fill([0., 0., w, h], 0., 0., 0.55);
                    let wide = 420f32.min(w - 40.);
                    let at = [(w - wide) * 0.5, (h - 176.) * 0.42, wide, 176.];
                    p.fill(at, 20., 0.085, 1.);
                    p.edge(at, 20., 0.14);
                    p.rim(at, 20., 0.9);
                    p.spot(ASIDE - 1, at, Kind::Ground, "");
                    p.text(
                        title,
                        [at[0] + 24., at[1] + 20., wide - 48., 28.],
                        Face::Bold,
                        16.,
                        LOUD,
                        Side::Left,
                    );
                    p.block(
                        words,
                        [at[0] + 24., at[1] + 56., wide - 48.],
                        Face::Text,
                        13.,
                        0.78,
                    );
                    let mut x = at[0] + wide - 20.;
                    for (i, it) in m.items.iter().enumerate().rev() {
                        let long = p.width(&crate::words::say(&it.name), Face::Text, 13.) + 34.;
                        x -= long;
                        p.pill(
                            MENU + i as u64,
                            [x, at[1] + 122., long, 36.],
                            "",
                            &it.name,
                            m.line == Some(i),
                        );
                        x -= 8.;
                    }
                }
                None => {
                    let line = 34.;
                    let mut wide: f32 = 190.;
                    for it in &m.items {
                        let keys = p.width(it.keys, Face::Text, 12.);
                        wide = wide.max(
                            p.width(&crate::words::say(&it.name), Face::Text, 13.) + keys + 84.,
                        );
                    }
                    let high = m.items.len() as f32 * line + 12.;
                    let x = m.at[0].min(w - wide - 8.).max(8.);
                    let y = if m.at[1] + high > h - 8. {
                        (m.at[1] - high).max(8.)
                    } else {
                        m.at[1]
                    };
                    let at = [x, y, wide, high];
                    p.fill(at, 14., 0.095, 0.985);
                    p.edge(at, 14., 0.14);
                    p.rim(at, 14., 0.9);
                    for (i, it) in m.items.iter().enumerate() {
                        let id = MENU + i as u64;
                        let row = [x + 6., y + 6. + i as f32 * line, wide - 12., line];
                        if it.on && (p.hot == Some(id) || m.line == Some(i)) {
                            p.plate(row, 9., 0.1);
                        }
                        let a = if it.on { 0.9 } else { 0.32 };
                        p.icon(it.glyph, [row[0] + 8., row[1], 20., line], 14., a * 0.9);
                        p.text(
                            &it.name,
                            [row[0] + 38., row[1], wide - 50., line],
                            Face::Text,
                            13.,
                            a,
                            Side::Left,
                        );
                        p.raw(
                            it.keys,
                            [row[0], row[1], row[2] - 12., line],
                            Face::Text,
                            12.,
                            a * 0.6,
                            Side::Right,
                        );
                        if it.on {
                            p.spot(id, row, Kind::Button, &it.name);
                        }
                    }
                }
            }
        } else if let Some(hot) = p.hot
            && p.held.is_none()
        {
            // The name of a sign, once the hand has waited there.
            let sign = p.spots.iter().find(|s| s.id == hot).cloned();
            let short = |s: &Spot| s.at[2] < 60. && !s.name.is_empty();
            // A bar that is only as high as its signs has no room for names.
            if let Some(s) = sign.filter(|s| {
                h > 120. && matches!(s.kind, Kind::Button | Kind::Switch(_)) && short(s)
            }) {
                let wait = 0.55 - self.since_hot.elapsed().as_secs_f32();
                if wait > 0. {
                    c.after(Duration::from_secs_f32(wait + 0.01));
                } else {
                    let words = crate::words::say(&s.name).into_owned();
                    let long = p.width(&words, Face::Text, 12.) + 20.;
                    let x = (s.at[0] + s.at[2] * 0.5 - long * 0.5)
                        .min(w - long - 8.)
                        .max(8.);
                    let below = s.at[1] + s.at[3] + 8.;
                    let y = c.tips.unwrap_or(if below + 28. > h {
                        s.at[1] - 36.
                    } else {
                        below
                    });
                    let y = if s.at[1] < HEAD { below } else { y };
                    p.fill([x, y, long, 26.], 8., 0.13, 0.97);
                    p.edge([x, y, long, 26.], 8., 0.16);
                    p.raw(
                        &words,
                        [x, y, long, 26.],
                        Face::Text,
                        12.,
                        0.92,
                        Side::Middle,
                    );
                }
            }
        }
        if !c.full {
            let r = if unsafe { c.window.0 > 0 && IsZoomed(c.window).as_bool() } {
                0.
            } else {
                8.
            };
            p.edge([0., 0., w, h], r, if self.front { 0.17 } else { 0.1 });
            p.rim([0., 0., w, h], r, 0.95);
        }
    }
    /// What the hand is on, now that everything has its place.
    fn point(&mut self) {
        let hot = self
            .pen
            .hand
            .and_then(|at| self.pen.under(at))
            .map(|s| s.id);
        if hot != self.pen.hot {
            self.pen.hot = hot;
            self.since_hot = Instant::now();
            self.cue.dirty = true;
        }
    }
    /// The same spots, told to a screen reader.
    fn tell(&mut self) {
        use crate::reader::{Part, Role, State, key};
        let Some(reader) = self.reader.as_ref().filter(|r| r.heard()) else {
            return;
        };
        let k = self.pen.scale;
        let parts: Vec<Part> = self
            .pen
            .spots
            .iter()
            .filter(|s| s.kind != Kind::Ground && !s.name.is_empty())
            .map(|s| Part {
                key: key(s.id),
                name: crate::words::say(&s.name).into_owned(),
                hint: String::new(),
                role: match s.kind {
                    Kind::Switch(on) => Role::Button(State::Switch(on)),
                    Kind::Choice(on) => Role::Button(State::Choice(on)),
                    Kind::Slider(v) => Role::Slider(v),
                    Kind::Field => Role::Edit(Some(String::new())),
                    Kind::Text => Role::Text,
                    _ => Role::Button(State::Plain),
                },
                at: s.at.map(|n| (n * k) as i32),
            })
            .collect();
        reader.tell(&self.app.name(), parts, self.pen.focus.map(key));
    }
    fn solid(&self, yes: bool) {
        if self.cue.window.0 != 0 {
            clear(self.cue.window, !yes);
        }
    }
    fn give(&mut self, e: Event) -> bool {
        self.cue.dirty = true;
        self.app.on(e, &mut self.pen, &mut self.cue)
    }
    fn close(&mut self) {
        if self.gone.is_none() && self.app.leave(&mut self.cue) {
            self.solid(false);
            self.gone = Some(Instant::now());
        }
        self.cue.dirty = true;
    }
    fn choose(&mut self, i: usize) {
        let Some(m) = self.cue.menu.take() else {
            return;
        };
        self.cue.dirty = true;
        if let Some(it) = m.items.into_iter().nth(i).filter(|i| i.on) {
            self.give(Event::Chosen(it.id));
        }
    }
    fn click(&mut self, id: Id, at: [f32; 2], key: Key) {
        let window = self.cue.window;
        unsafe {
            match id {
                SHUT => self.close(),
                LESS => {
                    ShowWindow(window, SW_MINIMIZE);
                }
                MORE => {
                    let how = if IsZoomed(window).as_bool() {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    };
                    ShowWindow(window, how);
                }
                ASIDE => {
                    // Beside a menu means no. A question wants an answer.
                    if self.cue.menu.as_ref().is_some_and(|m| m.ask.is_none()) {
                        self.cue.menu = None;
                    }
                }
                i if (MENU..MENU + 64).contains(&i) => self.choose((i - MENU) as usize),
                _ => {
                    self.give(Event::Click { id, at, key });
                }
            }
        }
        self.cue.dirty = true;
    }
    /// The next spot for the keyboard.
    fn walk(&mut self, back: bool) {
        let can: Vec<Id> = self
            .pen
            .spots
            .iter()
            .filter(|s| !matches!(s.kind, Kind::Ground | Kind::Text | Kind::Row))
            .map(|s| s.id)
            .collect();
        if can.is_empty() {
            return;
        }
        let here = self
            .pen
            .focus
            .and_then(|f| can.iter().position(|c| *c == f));
        let next = match (here, back) {
            (None, false) => 0,
            (None, true) => can.len() - 1,
            (Some(i), false) => (i + 1) % can.len(),
            (Some(i), true) => (i + can.len() - 1) % can.len(),
        };
        self.pen.focus = Some(can[next]);
        self.cue.dirty = true;
    }
    fn key(&mut self, k: Key) {
        self.cue.dirty = true;
        if let Some(m) = &mut self.cue.menu {
            let can: Vec<usize> = (0..m.items.len()).filter(|i| m.items[*i].on).collect();
            let here = m.line.and_then(|l| can.iter().position(|c| *c == l));
            let n = can.len().max(1);
            match k.code {
                0x1b => {
                    // No is the first answer of every question.
                    let asked = m.ask.is_some();
                    if asked {
                        self.choose(0);
                    } else {
                        self.cue.menu = None;
                    }
                }
                0x0d => {
                    if let Some(l) = m.line {
                        self.choose(l)
                    }
                }
                0x28 | 0x27 | 0x09 => m.line = can.get(here.map_or(0, |h| (h + 1) % n)).copied(),
                0x26 | 0x25 => m.line = can.get(here.map_or(n - 1, |h| (h + n - 1) % n)).copied(),
                _ => {}
            }
            return;
        }
        if self.give(Event::Key(k)) {
            return;
        }
        match k.code {
            0x09 => self.walk(k.shift),
            0x0d | 0x20 => {
                if let Some(id) = self.pen.focus {
                    let at = self.pen.spots.iter().find(|s| s.id == id).map(|s| s.at);
                    let [x, y, w, h] = at.unwrap_or_default();
                    self.click(id, [x + w * 0.5, y + h * 0.5], k);
                }
            }
            0x7a => self.whole(!self.cue.full),
            0x1b if self.cue.full => self.whole(false),
            0x57 if k.ctrl => self.close(),
            _ => {}
        }
    }
    /// All of the screen, and back to where it was.
    fn whole(&mut self, yes: bool) {
        let h = self.cue.window;
        self.cue.full = yes;
        self.cue.dirty = true;
        unsafe {
            if yes {
                let mut was = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let screen = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
                if GetWindowPlacement(h, &mut was).is_err()
                    || !GetMonitorInfoW(screen, &mut info).as_bool()
                {
                    self.cue.full = false;
                    return;
                }
                let style = WINDOW_STYLE(GetWindowLongPtrW(h, GWL_STYLE) as u32);
                self.before = Some((was, style));
                SetWindowLongPtrW(h, GWL_STYLE, (style.0 & !WS_OVERLAPPEDWINDOW.0) as isize);
                let r = info.rcMonitor;
                let _ = SetWindowPos(
                    h,
                    HWND_TOP,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            } else if let Some((was, style)) = self.before.take() {
                SetWindowLongPtrW(h, GWL_STYLE, style.0 as isize);
                let _ = SetWindowPlacement(h, &was);
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED;
                let _ = SetWindowPos(h, None, 0, 0, 0, 0, flags);
            }
        }
    }
    fn hand(&mut self, at: [f32; 2]) {
        if let Some([x, y]) = self.pen.hand {
            let far = ((at[0] - x).powi(2) + (at[1] - y).powi(2)).sqrt();
            self.glide = (self.glide + far * 0.012).min(1.2);
        }
        self.pen.hand = Some(at);
        self.cue.dirty = true;
        self.point();
    }
    fn take(&mut self, m: u32, wp: WPARAM, l: LPARAM) {
        match m {
            WM_MOUSEMOVE => {
                let at = self.unit(l);
                self.hand(at);
                if let Some((id, from, moved)) = &mut self.down {
                    let far = (at[0] - from[0]).abs() + (at[1] - from[1]).abs();
                    *moved |= far > 4.;
                    if *moved {
                        let id = *id;
                        self.give(Event::Pull { id, at });
                    }
                }
            }
            WM_MOUSELEAVE => {
                if self.down.is_none() {
                    (self.pen.hand, self.pen.hot) = (None, None);
                    self.cue.dirty = true;
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let at = self.unit(l);
                self.hand(at);
                let near = |a: [f32; 2]| (a[0] - at[0]).abs() + (a[1] - at[1]).abs() < 5.;
                let quick =
                    self.clicks.1.elapsed().as_millis() < unsafe { GetDoubleClickTime() } as u128;
                let again = if quick && near(self.clicks.2) {
                    self.clicks.0 + 1
                } else {
                    1
                };
                self.clicks = (again, Instant::now(), at);
                let on = self.pen.under(at).map(|s| (s.id, s.kind));
                if let Some((id, _)) = on {
                    self.down = Some((id, at, false));
                    self.pen.held = Some(id);
                    unsafe { SetCapture(self.cue.window) };
                    if id < MENU {
                        self.give(Event::Press {
                            id,
                            at,
                            again,
                            key: Key::now(0),
                        });
                    }
                }
                if !matches!(on, Some((_, Kind::Field))) {
                    self.pen.focus = None;
                }
                self.cue.dirty = true;
            }
            WM_LBUTTONUP => {
                let at = self.unit(l);
                self.hand(at);
                unsafe {
                    let _ = ReleaseCapture();
                }
                self.pen.held = None;
                self.cue.dirty = true;
                if let Some((id, _, _)) = self.down.take() {
                    let same = self.pen.under(at).is_some_and(|s| s.id == id);
                    if id < MENU {
                        self.give(Event::Drop { id });
                    }
                    if same {
                        self.click(id, at, Key::now(0));
                    }
                }
            }
            WM_CAPTURECHANGED => {
                if let Some((id, _, _)) = self.down.take() {
                    self.pen.held = None;
                    self.give(Event::Drop { id });
                }
            }
            WM_RBUTTONUP => {
                let at = self.unit(l);
                self.hand(at);
                self.cue.menu = None;
                let id = self.pen.under(at).map(|s| s.id).filter(|i| *i < MENU);
                self.give(Event::Right { id, at });
            }
            WM_XBUTTONUP => {
                self.give(Event::Back(wp.0 >> 16 & 1 == 1));
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let mut at = POINT {
                    x: (l.0 & 0xffff) as i16 as i32,
                    y: (l.0 >> 16 & 0xffff) as i16 as i32,
                };
                unsafe {
                    let _ = ScreenToClient(self.cue.window, &mut at);
                }
                let at = [at.x, at.y].map(|v| v as f32 / self.pen.scale);
                let by = (wp.0 >> 16 & 0xffff) as i16 as f32 / 120.;
                self.cue.menu = None;
                self.glide = (self.glide + 0.12).min(1.2);
                self.give(Event::Wheel {
                    by: if m == WM_MOUSEHWHEEL { 0. } else { by },
                    at,
                    key: Key::now(0),
                });
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(Key::now(wp.0 as u16)),
            WM_CHAR => {
                let unit = wp.0 as u16;
                let units = match self.high.take() {
                    Some(h) => vec![h, unit],
                    None if (0xd800..0xdc00).contains(&unit) => {
                        self.high = Some(unit);
                        return;
                    }
                    None => vec![unit],
                };
                if self.cue.menu.is_some() {
                    return;
                }
                for c in char::decode_utf16(units)
                    .flatten()
                    .filter(|c| !c.is_control())
                {
                    self.give(Event::Type(c));
                }
            }
            WM_ACTIVATE => {
                self.front = wp.0 & 0xffff != 0;
                let front = self.front;
                self.give(Event::Front(front));
            }
            WM_CLOSE => self.close(),
            // Keys that this window has asked for wherever one is.
            WM_HOTKEY => {
                self.give(Event::Chosen(wp.0 as u64));
            }
            WAKE => {
                self.give(Event::Wake);
            }
            crate::reader::ASKED => self.asked(),
            WM_DROPFILES => {
                let drop = HDROP(wp.0 as isize);
                let mut out = vec![];
                let mut at = POINT::default();
                unsafe {
                    DragQueryPoint(drop, &mut at);
                    for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                        let mut buffer = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                        let n = DragQueryFileW(drop, i, Some(&mut buffer)) as usize;
                        out.push(PathBuf::from(String::from_utf16_lossy(&buffer[..n])));
                    }
                    DragFinish(drop);
                }
                let at = [at.x, at.y].map(|v| v as f32 / self.pen.scale);
                self.hand(at);
                self.give(Event::Paths {
                    list: out,
                    copy: Key::now(0).ctrl,
                    at,
                });
            }
            _ => {}
        }
    }
    /// What a screen reader wants done.
    fn asked(&mut self) {
        use crate::reader::{Wish, key};
        let mut todo = vec![];
        if let Some(r) = &self.reader {
            while let Some(w) = r.wish() {
                todo.push(w);
            }
        }
        for (k, wish) in todo {
            let Some(s) = self.pen.spots.iter().find(|s| key(s.id) == k).cloned() else {
                continue;
            };
            let mid = [s.at[0] + s.at[2] * 0.5, s.at[1] + s.at[3] * 0.5];
            match wish {
                Wish::Press => self.click(s.id, mid, Key::now(0)),
                Wish::Focus => self.pen.focus = Some(s.id),
                Wish::Slide(v) => {
                    let at = [s.at[0] + s.at[2] * v as f32 / 100., mid[1]];
                    self.give(Event::Press {
                        id: s.id,
                        at,
                        again: 1,
                        key: Key::now(0),
                    });
                    self.give(Event::Drop { id: s.id });
                }
                Wish::Write(words) => {
                    self.pen.focus = Some(s.id);
                    self.give(Event::Press {
                        id: s.id,
                        at: mid,
                        again: 3,
                        key: Key::now(0),
                    });
                    for c in words.chars() {
                        self.give(Event::Type(c));
                    }
                }
            }
            self.cue.dirty = true;
        }
    }
}
pub fn present(window: HWND, dots: &[u32], [w, h]: [usize; 2]) {
    unsafe {
        let dc = GetDC(window);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let (w32, h32) = (w as u32, h as u32);
        SetDIBitsToDevice(
            dc,
            0,
            0,
            w32,
            h32,
            0,
            0,
            0,
            h32,
            dots.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(window, dc);
    }
}
/// Lets one see through the window where its picture is clear.
pub fn clear(window: HWND, yes: bool) {
    unsafe {
        let none = CreateRectRgn(0, 0, -1, -1);
        let how = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
            fEnable: yes.into(),
            hRgnBlur: none,
            fTransitionOnMaximized: FALSE,
        };
        let _ = DwmEnableBlurBehindWindow(window, &how);
        DeleteObject(none);
        // While it is smoke Windows must not fold it as well.
        let still = BOOL::from(yes);
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const still).cast(),
            4,
        );
    }
}
fn client(h: HWND) -> [usize; 2] {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(h, &mut r);
    }
    [r.right.max(0) as usize, r.bottom.max(0) as usize]
}
/// One picture. Nothing happens while the window is being worked with further out.
fn frame() -> bool {
    STAGE.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else {
            return false;
        };
        let Some(s) = s.as_mut() else { return false };
        let size = client(s.cue.window);
        if size.contains(&0) || unsafe { IsIconic(s.cue.window).as_bool() } {
            s.cue.dirty = false;
            return false;
        }
        if let Err(e) = s.paint(size) {
            crate::journal::once(&format!("app paint: {e:#}"));
        }
        true
    })
}
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let later = || QUEUE.with_borrow_mut(|q| q.push_back((m, wp, l)));
    unsafe {
        match m {
            WM_NCCALCSIZE if wp.0 != 0 => {
                // The picture is all of the window. Maximized, the frame lies outside.
                if IsZoomed(h).as_bool() {
                    let dpi = GetDpiForWindow(h);
                    let n = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                        + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let r = &mut *(l.0 as *mut RECT);
                    (r.left, r.top, r.right, r.bottom) =
                        (r.left + n, r.top + n, r.right - n, r.bottom - n);
                }
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let mut at = POINT {
                    x: (l.0 & 0xffff) as i16 as i32,
                    y: (l.0 >> 16 & 0xffff) as i16 as i32,
                };
                let _ = ScreenToClient(h, &mut at);
                let [w, high] = client(h).map(|n| n as i32);
                return LRESULT(STAGE.with(|s| {
                    let Ok(s) = s.try_borrow() else {
                        return HTCLIENT;
                    };
                    let Some(s) = s.as_ref() else { return HTCLIENT };
                    let k = s.pen.scale;
                    let n = (6. * k) as i32;
                    let on = |v: i32, most: i32| {
                        if v < n {
                            0
                        } else if v >= most - n {
                            2
                        } else {
                            1
                        }
                    };
                    if !IsZoomed(h).as_bool() && !s.cue.full {
                        let edge = [
                            [HTTOPLEFT, HTTOP, HTTOPRIGHT],
                            [HTLEFT, 0, HTRIGHT],
                            [HTBOTTOMLEFT, HTBOTTOM, HTBOTTOMRIGHT],
                        ][on(at.y, high)][on(at.x, w)];
                        if edge != 0 {
                            return edge;
                        }
                    }
                    let unit = [at.x as f32 / k, at.y as f32 / k];
                    match s.pen.under(unit) {
                        Some(spot) if spot.id == MORE && s.cue.menu.is_none() => HTMAXBUTTON,
                        Some(_) => HTCLIENT,
                        None if unit[1] < HEAD && !s.cue.full => HTCAPTION,
                        None => HTCLIENT,
                    }
                }) as isize);
            }
            // The large button belongs to Windows, which shows its layouts there.
            WM_NCMOUSEMOVE if wp.0 as u32 == HTMAXBUTTON => {
                later();
                let mut at = POINT {
                    x: (l.0 & 0xffff) as i16 as i32,
                    y: (l.0 >> 16 & 0xffff) as i16 as i32,
                };
                let _ = ScreenToClient(h, &mut at);
                let l = LPARAM((at.y as u16 as isize) << 16 | at.x as u16 as isize);
                QUEUE.with_borrow_mut(|q| *q.back_mut().unwrap() = (WM_MOUSEMOVE, WPARAM(0), l));
                return LRESULT(0);
            }
            WM_NCLBUTTONDOWN if wp.0 as u32 == HTMAXBUTTON => return LRESULT(0),
            WM_NCLBUTTONUP if wp.0 as u32 == HTMAXBUTTON => {
                ShowWindow(
                    h,
                    if IsZoomed(h).as_bool() {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
                return LRESULT(0);
            }
            WM_NCMOUSELEAVE => QUEUE.with_borrow_mut(|q| q.push_back((WM_MOUSELEAVE, wp, l))),
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(h).max(96) as f32 / 96.;
                let info = &mut *(l.0 as *mut MINMAXINFO);
                let least = if TINY.load(std::sync::atomic::Ordering::Relaxed) {
                    [120, 40]
                } else if SLIM.load(std::sync::atomic::Ordering::Relaxed) {
                    [330, 320]
                } else {
                    LEAST
                };
                info.ptMinTrackSize.x = (least[0] as f32 * k) as i32;
                info.ptMinTrackSize.y = (least[1] as f32 * k) as i32;
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
                later();
                return LRESULT(0);
            }
            WM_SYSKEYDOWN if matches!(wp.0 as u16, 0x25..=0x28 | 0x0d) => {
                later();
                return LRESULT(0);
            }
            WM_LBUTTONDOWN
            | WM_LBUTTONDBLCLK
            | WM_LBUTTONUP
            | WM_RBUTTONUP
            | WM_XBUTTONUP
            | WM_MOUSELEAVE
            | WM_MOUSEWHEEL
            | WM_MOUSEHWHEEL
            | WM_KEYDOWN
            | WM_CHAR
            | WM_CAPTURECHANGED
            | WM_CLOSE
            | WAKE
            | WM_HOTKEY
            | WM_DROPFILES
            | crate::reader::ASKED => {
                later();
                return LRESULT(0);
            }
            WM_ACTIVATE => later(),
            WM_IME_STARTCOMPOSITION => {
                // The letters that are being put together stand at the caret.
                let at = STAGE.with(|s| {
                    Some((
                        s.try_borrow().ok()?.as_ref()?.cue.caret?,
                        GetDpiForWindow(h),
                    ))
                });
                if let Some(([x, y], dpi)) = at {
                    let k = dpi as f32 / 96.;
                    let ime = ImmGetContext(h);
                    let how = COMPOSITIONFORM {
                        dwStyle: CFS_POINT,
                        ptCurrentPos: POINT {
                            x: (x * k) as i32,
                            y: (y * k) as i32,
                        },
                        ..Default::default()
                    };
                    let _ = ImmSetCompositionWindow(ime, &how);
                    let _ = ImmReleaseContext(h, ime);
                }
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let _ = ValidateRect(h, None);
                frame();
                return LRESULT(0);
            }
            WM_SIZE => {
                if wp.0 as u32 != SIZE_MINIMIZED {
                    frame();
                }
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                STAGE.with(|s| {
                    if let Ok(mut s) = s.try_borrow_mut()
                        && let Some(s) = s.as_mut()
                    {
                        s.cue.scale = (wp.0 & 0xffff) as f32 / 96.;
                        s.cue.dirty = true;
                    }
                });
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    flags,
                );
                return LRESULT(0);
            }
            WM_GETOBJECT => {
                if let Some(r) = crate::reader::object(h, wp, l) {
                    return r;
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, wp, l)
    }
}
/// Where this kind of app was the last time.
fn place(kind: &str) -> Option<[i32; 4]> {
    let text = std::fs::read_to_string(home()?.join(format!("{kind}.place"))).ok()?;
    let v: Vec<i32> = text
        .split_whitespace()
        .filter_map(|n| n.parse().ok())
        .collect();
    let r: [i32; 4] = v.try_into().ok()?;
    let at = RECT {
        left: r[0],
        top: r[1],
        right: r[0] + r[2],
        bottom: r[1] + r[3],
    };
    let seen = unsafe { MonitorFromRect(&at, MONITOR_DEFAULTTONULL) };
    (seen.0 != 0 && r[2] >= 200 && r[3] >= 150).then_some(r)
}
/// Opens the window and stays until it is closed.
pub fn run(kind: &str, app: Box<dyn App>) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        // The first icon of the program is that of Aether, then come those of the apps.
        let icon =
            crate::suite::which(&format!("{}{kind}", crate::suite::OWN)).map_or(1, |i| i + 2);
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(module, PCWSTR(icon as _)).unwrap_or_default(),
            lpszClassName: w!("AetherApp"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let mut hand = POINT::default();
        let _ = GetCursorPos(&mut hand);
        let screen = MonitorFromPoint(hand, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(screen, &mut info);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let k = dx as f32 / 96.;
        let area = info.rcWork;
        let [w, h] = app.size().map(|n| (n as f32 * k) as i32);
        let (w, h) = (
            w.min(area.right - area.left - 40),
            h.min(area.bottom - area.top - 40),
        );
        // A second window of the same kind stands a little beside the first.
        let shift = if FindWindowW(w!("AetherApp"), None).0 != 0 {
            (28. * k) as i32
        } else {
            0
        };
        let r = place(kind).unwrap_or([
            area.left + (area.right - area.left - w) / 2,
            area.top + (area.bottom - area.top - h) * 2 / 5,
            w,
            h,
        ]);
        let clear = app.film();
        SLIM.store(
            app.size()[0] < LEAST[0],
            std::sync::atomic::Ordering::Relaxed,
        );
        let title = HSTRING::from(crate::words::say(&app.name()).as_ref());
        let window = CreateWindowExW(
            if clear {
                WS_EX_NOREDIRECTIONBITMAP
            } else {
                WINDOW_EX_STYLE(0)
            },
            w!("AetherApp"),
            &title,
            WS_OVERLAPPEDWINDOW,
            r[0] + shift,
            r[1] + shift,
            r[2],
            r[3],
            None,
            None,
            module,
            None,
        );
        anyhow::ensure!(window.0 != 0, "no window");
        crate::suite::sign(window, kind);
        let set = |what: DWMWINDOWATTRIBUTE, v: i32| {
            let _ = DwmSetWindowAttribute(window, what, (&raw const v).cast(), 4);
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
        // Aether draws its own edge.
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE as i32);
        let thin = MARGINS {
            cyTopHeight: 1,
            ..Default::default()
        };
        let _ = DwmExtendFrameIntoClientArea(window, &thin);
        DragAcceptFiles(window, true);
        let scale = GetDpiForWindow(window).max(96) as f32 / 96.;
        let mut stage = Stage::new(app, window, scale)?;
        stage.reader = Some(crate::reader::Reader::new(window, &stage.app.name()));
        stage.solid(false);
        stage.app.start(&mut stage.cue);
        stage.born = Some(Instant::now());
        STAGE.set(Some(stage));
        let _ = SetWindowPos(
            window,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
        // The first picture is there before the window is.
        frame();
        ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
        circle(window, kind)?;
        STAGE.set(None);
    }
    Ok(())
}
unsafe fn circle(window: HWND, kind: &str) -> Result<()> {
    unsafe {
        let mut title = String::new();
        let mut m = MSG::default();
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            // Several moves of the hand in one picture are one move.
            loop {
                let next = QUEUE.with_borrow_mut(|q| {
                    let first = q.pop_front()?;
                    if first.0 == WM_MOUSEMOVE && q.front().is_some_and(|n| n.0 == WM_MOUSEMOVE) {
                        return Some(None);
                    }
                    Some(Some(first))
                });
                match next {
                    None => break,
                    Some(None) => continue,
                    Some(Some((m, wp, l))) => STAGE.with_borrow_mut(|s| {
                        if let Some(s) = s {
                            s.take(m, wp, l)
                        }
                    }),
                }
            }
            let (draw, end, wait) = STAGE.with_borrow_mut(|s| {
                let s = s.as_mut().unwrap();
                if s.cue.shut {
                    s.cue.shut = false;
                    s.close();
                }
                if s.cue.wake.is_some_and(|t| t <= Instant::now()) {
                    s.cue.wake = None;
                    s.give(Event::Wake);
                }
                if s.cue.full != s.before.is_some() {
                    s.whole(s.cue.full);
                }
                let name = s.app.name();
                if name != title {
                    let _ =
                        SetWindowTextW(window, &HSTRING::from(crate::words::say(&name).as_ref()));
                    title = name;
                }
                let end = s.gone.is_some_and(|t| t.elapsed().as_secs_f32() >= CLOSES);
                let wait = s
                    .cue
                    .wake
                    .map(|t| t.saturating_duration_since(Instant::now()));
                (s.cue.dirty || s.cue.moving, end, wait)
            });
            if end {
                let mut r = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let full = STAGE.with_borrow(|s| s.as_ref().is_some_and(|s| s.cue.full));
                if !full
                    && GetWindowPlacement(window, &mut r).is_ok()
                    && let Some(dir) = home()
                {
                    let r = r.rcNormalPosition;
                    let text = format!(
                        "{} {} {} {}",
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top
                    );
                    let _ = std::fs::write(dir.join(format!("{kind}.place")), text);
                }
                crate::suite::unsign(window);
                DestroyWindow(window)?;
                continue;
            }
            if draw && frame() {
                // One picture for each one of the screen.
                let _ = DwmFlush();
                continue;
            }
            let ms = wait.map_or(u32::MAX, |w| w.as_millis().min(60_000) as u32 + 1);
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}
/// What this program has cost all processors together, in ms.
fn cycles() -> f32 {
    use windows::Win32::System::Threading::*;
    let mut t = [FILETIME::default(); 4];
    let [a, b, kernel, user] = &mut t;
    unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), a, b, kernel, user);
    }
    [t[2], t[3]]
        .map(|t| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f32 / 1e4)
        .iter()
        .sum()
}
/// A picture of an app without a window, for looking at it.
pub fn portrait(
    app: Box<dyn App>,
    to: &Path,
    size: [usize; 2],
    scale: f32,
    then: &str,
) -> Result<()> {
    let mut s = Stage::new(app, HWND(0), scale)?;
    s.born = None;
    s.app.start(&mut s.cue);
    s.fog.blow(3.);
    let part = |name: &str| {
        then.split(',')
            .find_map(|w| w.strip_prefix(name)?.strip_prefix(':')?.parse::<f32>().ok())
    };
    if let (Some(x), Some(y)) = (part("x"), part("y")) {
        s.pen.hand = Some([x, y]);
    }
    let end = Instant::now() + Duration::from_secs_f32(part("wait").unwrap_or(0.5));
    let mut times = vec![];
    let mut spent = 0.;
    let mut m = MSG::default();
    while Instant::now() < end || times.len() < 3 {
        let (t, c) = (Instant::now(), cycles());
        s.paint(size)?;
        spent += cycles() - c;
        times.push(t.elapsed().as_secs_f32() * 1000.);
        s.give(Event::Wake);
        // Threads beside wake a window that is not there. The time does it as well.
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    for word in then.split(',') {
        if let Some((name, _)) = word.split_once("=right")
            && let Some(at) = s
                .pen
                .spots
                .iter()
                .find(|s| s.name == name || s.name == crate::words::name(name))
                .map(|s| s.at)
        {
            let id = s
                .pen
                .spots
                .iter()
                .find(|s| s.name == name || s.name == crate::words::name(name))
                .map(|s| s.id);
            s.give(Event::Right {
                id,
                at: [at[0] + 60., at[1] + 20.],
            });
        } else if let Some((name, _)) = word.split_once("=press")
            && let Some(spot) = s
                .pen
                .spots
                .iter()
                .find(|s| s.name == name || s.name == crate::words::name(name))
                .cloned()
        {
            let at = [spot.at[0] + 5., spot.at[1] + 5.];
            let key = Key::now(0);
            s.give(Event::Press {
                id: spot.id,
                at,
                again: 1,
                key,
            });
            s.click(spot.id, at, key);
        }
        s.paint(size)?;
        s.paint(size)?;
    }
    if let Some(t) = part("t") {
        let long = Duration::from_secs_f32(OPENS * t);
        s.born = Instant::now().checked_sub(long);
        s.paint(size)?;
    } else {
        s.cue.veils.clear();
        s.paint(size)?;
    }
    times.sort_by(f32::total_cmp);
    println!(
        "ms for a picture: middle {:.2}, most {:.2}, of all processors {:.2}, of {}",
        times[times.len() / 2],
        times[times.len() - 1],
        spent / times.len() as f32,
        times.len()
    );
    save(&s.paper, size, to)
}
/// Dots as a file.
pub fn save(dots: &[u32], size: [usize; 2], to: &Path) -> Result<()> {
    {
        // Seen on a grey desktop, so that what is clear can be told from what is dark.
        let rgb: Vec<u8> = dots
            .iter()
            .flat_map(|p| {
                let a = p >> 24;
                [16, 8, 0].map(|n| ((p >> n & 255) + 58 * (255 - a) / 255).min(255) as u8)
            })
            .collect();
        let mut e = png::Encoder::new(std::fs::File::create(to)?, size[0] as u32, size[1] as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header()?.write_image_data(&rgb)?;
        Ok(())
    }
}
