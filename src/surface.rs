//! Work-area desktop. Without a GPU it is one still picture, see `still.rs`.
use super::*;
use std::cell::RefCell;
use std::mem::size_of_val;
use windows::core::w;
#[path = "dock_art.rs"]
mod dock;
#[path = "scene_profile.rs"]
mod scene_profile;
pub(super) use dock::to_silver;
use scene_profile::Profile;
#[path = "doze.rs"]
mod doze;
#[path = "reach.rs"]
mod reach;
#[path = "rooms.rs"]
mod rooms;
#[path = "still.rs"]
mod still;
#[path = "vapor_ui.rs"]
mod vapor_ui;
pub(super) use vapor_ui::{
    CURVE, Style, anchor, attach, attached, corner, detach, dispersed, fly, ink as sheet_ink,
    landed, lay, margin, point, pull, scene, screens, shape, shroud, silver, smoky, style, take_in,
    tidy, turn,
};
const FIRST: usize = 24;
/// Tile of the first program that stands in the dock for good.
const LINKS: usize = 4;
/// Brightness of the still wallpaper, and the scene it shows.
type Picture = (u8, Vec<u8>);

fn noise(x: f32, y: f32) -> f32 {
    let sample = |i: i32, j: i32| {
        let mut n = (i as u32).wrapping_mul(0x9e3779b9) ^ (j as u32).wrapping_mul(0x85ebca6b);
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        (n ^ (n >> 15)) as f32 / u32::MAX as f32 - 0.5
    };
    let smooth = |a: f32| a * a * (3. - 2. * a);
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let u = smooth(x - i as f32);
    let v = smooth(y - j as f32);
    let row = |k| sample(i, k) * (1. - u) + sample(i + 1, k) * u;
    row(j) * (1. - v) + row(j + 1) * v
}
#[repr(C)]
struct Palette {
    header: BITMAPINFOHEADER,
    colors: [RGBQUAD; 256],
}

// A continuous twisted sheet of aerosol. z measures distance along the ray.
// Noise interpolates between independent depth planes.
fn turbulence(x: f32, y: f32, z: f32) -> f32 {
    let k = z.floor();
    let t = z - k;
    let a = noise(x + 13. * k, y - 7. * k);
    let b = noise(x + 13. * (k + 1.), y - 7. * (k + 1.));
    a + (b - a) * t * t * (3. - 2. * t)
}
/// An icon that has been here for a while.
/// An icon that is taken out of its place and carried along the dock.
#[derive(Clone, Copy)]
struct Carry {
    tile: usize,
    /// Where it was taken, and how far it is from there.
    from: f32,
    way: f32,
    /// The place where it would go now.
    to: usize,
    /// A hand that shakes a little still only presses.
    live: bool,
}
#[derive(Clone, Copy)]
struct Lift {
    tile: usize,
    from: [f32; 2],
    way: [f32; 2],
    live: bool,
}
/// Posted to the strip when it has lost the mouse in the middle of a pull.
const HOLD: u32 = WM_APP + 75;
/// A panel on its way out of the strip, in the hand.
#[derive(Clone, Copy)]
pub(super) struct Pull {
    from: f32,
    last: (f32, Instant),
    /// Upwards, in layout units each second.
    speed: f32,
    pub live: bool,
}
impl Pull {
    /// So far the hand goes from nothing to a whole panel.
    const WAY: f32 = 190.;
    pub fn new(y: f32) -> Self {
        Self {
            from: y,
            last: (y, Instant::now()),
            speed: 0.,
            live: false,
        }
    }
    /// How much of the way the hand has gone, from 0 to 1. Nothing before it is sure
    /// that this is no click.
    pub fn at(&mut self, y: f32, now: Instant, scale: f32) -> Option<f32> {
        let dt = (now - self.last.1).as_secs_f32();
        if dt > 0.004 {
            let v = (self.last.0 - y) / scale / dt;
            self.speed += (v - self.speed) * (dt / 0.05).min(1.);
            self.last = (y, now);
        }
        let way = (self.from - y) / scale;
        self.live |= way > 12.;
        self.live.then(|| ((way - 6.) / Self::WAY).clamp(0., 1.))
    }
    /// Where it goes when the hand lets go: a throw counts for more than the place.
    pub fn stays(&self, part: f32) -> bool {
        // A hand that has stopped does not throw.
        let still = self.last.1.elapsed().as_secs_f32() > 0.12;
        match if still { 0. } else { self.speed } {
            v if v > 420. => true,
            v if v < -420. => false,
            _ => part > 0.42,
        }
    }
}
/// So far above its place an icon is let go for the wind to take it.
const AWAY: f32 = 74.;
/// The place next to an icon that is `way` off its own, and how far the others
/// move to let it in.
fn berths(seats: &[f32], from: usize, way: f32) -> (usize, Vec<f32>) {
    let at = seats[from] + way;
    let far = |i: &usize| (seats[*i] - at).abs();
    let to = (0..seats.len())
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap_or(from);
    let make = (0..seats.len()).map(|i| {
        if i > from && i <= to {
            seats[i - 1] - seats[i]
        } else if i < from && i >= to {
            seats[i + 1] - seats[i]
        } else {
            0.
        }
    });
    (to, make.collect())
}
const GROWN: material::Drift = material::Drift {
    value: 1.,
    velocity: 0.,
};
struct Tile {
    r: RECT,
    id: usize,
    icon: &'static str,
    name: &'static str,
}
// From here up the narrow cut of the face reads better. Twice real pixels.
const TITLE: i32 = 34;
/// One voice for the whole shell: dense, a little tight, nothing in capitals.
/// Has to follow every change of font, `pixels` being its height.
pub(super) fn track(dc: HDC, pixels: i32, icon: bool) {
    let tight = if icon || pixels < 24 {
        0
    } else {
        (pixels * 16 + 500) / 1000
    };
    unsafe { SetTextCharacterExtra(dc, -tight) };
}
// Fonts are owned by the painting thread. Return the old font to the DC
// before another lookup. Dock magnification uses only a handful of sizes.
struct InkFont {
    key: (i32, bool, bool),
    handle: HFONT,
}
impl Drop for InkFont {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.handle);
        }
    }
}
pub(super) fn ink_font(pixels: i32, icon: bool, bold: bool) -> HFONT {
    thread_local! {static FONTS: RefCell<Vec<InkFont>> = const { RefCell::new(Vec::new()) };}
    FONTS.with_borrow_mut(|fonts| {
        let key = (pixels, icon, bold);
        if let Some(found) = fonts.iter().find(|f| f.key == key) {
            return found.handle;
        }
        let handle = unsafe {
            CreateFontW(
                -pixels,
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                if icon {
                    w!("Segoe Fluent Icons")
                } else if pixels >= TITLE {
                    vapor_ui::display_face()
                } else {
                    vapor_ui::face()
                },
            )
        };
        if handle.0 != 0 {
            if fonts.len() == 40 {
                fonts.remove(0);
            }
            fonts.push(InkFont { key, handle });
        }
        handle
    })
}

/// A product mark in one tone of grey, for `side` pixels.
pub(super) fn brand(dc: HDC, i: usize, x: i32, y: i32, side: i32, grey: u8) {
    type Drawn = Vec<((usize, i32, u8), Layer)>;
    thread_local! {static DRAWN: std::cell::RefCell<Drawn> = const { std::cell::RefCell::new(vec![]) }}
    DRAWN.with_borrow_mut(|list| {
        let key = (i, side, grey);
        let n = list.iter().position(|(k, _)| *k == key).or_else(|| {
            let mut layer = Layer::new(side, side).ok()?;
            let cover = super::marks::stencil(i, side as usize);
            for (c, a) in layer.output().iter_mut().zip(cover) {
                let v = (a as u32 * grey as u32 + 127) / 255;
                *c = (a as u32) << 24 | v << 16 | v << 8 | v;
            }
            if list.len() == 16 {
                list.remove(0);
            }
            list.push((key, layer));
            Some(list.len() - 1)
        });
        if let Some((_, layer)) = n.and_then(|n| list.get(n)) {
            let over = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            unsafe {
                let _ = GdiAlphaBlend(dc, x, y, side, side, layer.dc, 0, 0, side, side, over);
            }
        }
    })
}
/// A scene as a small picture, one byte for a pixel.
pub(super) fn view(scene: u8, [w, h]: [usize; 2]) -> Vec<u8> {
    // The large ones have enough points of their own.
    let fine = if w > 140 { 3 } else { 6 };
    let (wide, high) = (w * fine, h * fine);
    let raw = still::paint(wide, high, high as f32 / 800., scene, [0.; 2]);
    let step = still::pitch(wide);
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w * fine, i / w * fine);
            let sum: usize = (0..fine * fine)
                .map(|j| raw[(y + j / fine) * step + x + j % fine] as usize)
                .sum();
            (sum / (fine * fine)) as u8
        })
        .collect()
}
struct Scene {
    bar: HWND,
    width: i32,
    height: i32,
    scale: f32,
    tiles: Vec<Tile>,
    hot: Option<usize>,
    down: Option<usize>,
    tasks: Vec<(arrange::Owner, String, bool)>,
    gpu: Option<material::Vapor>,
    texture: Picture,
    volume: Option<std::thread::JoinHandle<Picture>>,
    density: [material::Drift; 29],
    /// How far an icon still is from its place, and how much of it there is.
    slide: [material::Drift; 29],
    grown: [material::Drift; 29],
    /// The icon in somebody's hand.
    carry: Option<Carry>,
    /// A window that is taken by its icon, to be blown away or put back.
    lift: Option<Lift>,
    /// How far above its place each icon is, and how dense the smoke behind it.
    raised: [material::Drift; 29],
    weight: [material::Drift; 29],
    heavy: [f32; 29],
    /// The programs of the dock in their new order, until they are kept.
    row: Option<Vec<String>>,
    // The renderer draws panels and digits. Text sits directly on smoke.
    misty: bool,
    digits: vapor_ui::Digits,
    meter: vapor_ui::Meter,
    hop: Option<(usize, Instant)>,
    // Keeps the preview renderer alive for panels drawn over it.
    studio: Option<material::Offscreen>,
    lens: Option<i32>,
    /// The icon that was named last, and when the hand was on it.
    aimed: Option<(usize, Instant)>,
    tracking: bool,
    replay_input: bool,
    deck: dock::Deck,
    profile: Profile,
    song: String,
    playing: bool,
    progress: i32,
    focus: Option<u32>,
    paused: bool,
    /// What is left for Codex and for Claude.
    usage: [(Option<u8>, bool); 2],
    private: bool,
    icons: Vec<Option<portals::Icon>>,
    task_art: Vec<Option<material::DockArt>>,
    hover: Thumbnail,
    last: Instant,
    next_ink: Option<Instant>,
    next_vapor: Option<Instant>,
    hz: f64,
    reduced: bool,
    saver: bool,
    parent: Option<u32>,
    status: (Option<u8>, Option<u8>, usize),
    bridge: Option<taskbar::Taskbar>,
    /// The one of Windows, which is away as long as this desktop is here.
    taskbar: Option<taskbar::Taskbar>,
    /// The other screens, and when to look at them again.
    rooms: Vec<rooms::Room>,
    toured: Option<Instant>,
    /// Whether the smoke is there, and when to look at that again.
    doze: doze::Doze,
    nodded: Option<Instant>,
    /// How many looks in a row have found windows over all of it.
    hidden: u8,
    watch: Option<rooms::Watch>,
    /// The window of some program that somebody drags, where it was and since when.
    towed: Option<HWND>,
    towed_at: Option<(RECT, Instant)>,
    /// Where the hand took hold of the light, and when it was let go of.
    gripped: Option<[f32; 2]>,
    dropped: Option<Instant>,
    /// All screens from left to right: whether the strip is there, and the number
    /// that chooses it.
    screens: Vec<(bool, u32)>,
    link: &'static str,
    /// Percent of the processor and of the memory in use, for a quiet strip.
    load: [u8; 2],
    pulse: crate::vitals::Pulse,
    /// A window lies over the large clock.
    veiled: bool,
    looked: Option<Instant>,
    /// Parts in a thousand of the memory that are in use, and when to ask again.
    wet: u32,
    soaked: Option<Instant>,
    /// Something the shell has to say, for a few seconds.
    notice: Option<&'static str>,
    /// What the last pill says instead of the number of messages: glyph, words,
    /// and whether it is a code to take.
    flash: Option<(&'static str, String, bool)>,
    window: HWND,
    /// The tile the keys are on.
    keyed: Option<usize>,
    /// A panel that is being pulled out of the strip.
    pull: Option<Pull>,
}
impl Scene {
    fn new(bar: HWND, width: i32, height: i32) -> Self {
        let scale = Self::ui_scale(width, height, 96);
        let mut profile = if bar.0 == 0 {
            Profile::default()
        } else {
            Profile::read()
        };
        if bar.0 == 0
            && let Some(n) =
                std::env::args().find_map(|a| a.strip_prefix("--preset=")?.parse().ok())
        {
            profile.select(n);
        }
        if bar.0 == 0 {
            profile.dock_style = std::env::args()
                .find_map(|a| a.strip_prefix("--dock-style=")?.parse::<u8>().ok())
                .unwrap_or(profile.dock_style)
                .min(2);
        }
        let tiles = Self::layout(width, height, scale, profile, 0, true);
        Self {
            bar,
            width,
            height,
            scale,
            tiles,
            hot: None,
            down: None,
            tasks: vec![],
            texture: Default::default(),
            volume: None,
            gpu: None,
            density: [Default::default(); 29],
            slide: [Default::default(); 29],
            grown: [GROWN; 29],
            carry: None,
            lift: None,
            pull: None,
            raised: [Default::default(); 29],
            weight: [Default::default(); 29],
            heavy: [0.; 29],
            row: None,
            misty: false,
            digits: Default::default(),
            meter: Default::default(),
            hop: None,
            studio: None,
            lens: None,
            aimed: None,
            tracking: false,
            replay_input: std::env::var_os("AETHER_REPLAY_POINTER").is_some(),
            deck: dock::Deck::load(profile.dock_style, vec![]),
            profile,
            song: String::new(),
            playing: false,
            progress: 0,
            focus: None,
            paused: false,
            usage: [(None, false); 2],
            private: false,
            icons: vec![],
            task_art: vec![],
            hover: Thumbnail::default(),
            last: Instant::now(),
            next_ink: None,
            next_vapor: None,
            hz: 60.,
            reduced: false,
            saver: false,
            parent: None,
            status: (None, None, 0),
            bridge: None,
            taskbar: None,
            rooms: vec![],
            toured: None,
            doze: Default::default(),
            nodded: None,
            hidden: 0,
            watch: None,
            towed: None,
            towed_at: None,
            gripped: None,
            dropped: None,
            screens: vec![],
            link: "\u{e701}",
            load: [0; 2],
            pulse: Default::default(),
            veiled: false,
            looked: None,
            wet: 0,
            soaked: None,
            notice: None,
            flash: None,
            window: HWND(0),
            keyed: None,
        }
    }
    fn forced_static() -> bool {
        let still = |a: String| matches!(a.as_str(), "--cpu" | "--safe-mode" | "--static-desktop");
        crate::contrast::on() || std::env::args().any(still)
    }
    fn ui_scale(w: i32, h: i32, dpi: u32) -> f32 {
        (dpi.max(96) as f32 / 96. * crate::contrast::text())
            .min(w as f32 / 1190.)
            .min(h as f32 / 700.)
            .min(2.5)
    }
    fn ink_areas(&self) -> Vec<RECT> {
        let px = |x: i32| (x as f32 * self.scale).round() as i32;
        let RECT { left, top, .. } = self.tiles[0].r;
        let strip = |y, z| RECT {
            left: 0,
            right: self.width,
            top: self.height - px(y),
            bottom: self.height - px(z),
        };
        vec![
            RECT {
                left: left - px(6),
                right: left + px(270),
                top: top - px(12),
                bottom: top + px(126),
            },
            strip(111, 79),
            strip(79, 0),
        ]
    }
    /// The tiles of one pill as a single rectangle.
    fn pill(&self, list: &[usize]) -> RECT {
        let right = list.iter().map(|i| self.tiles[*i].r.right).max();
        RECT {
            right: right.unwrap_or_default(),
            ..self.tiles[list[0]].r
        }
    }
    /// Where a change of scene starts: the pill that opens the controls.
    fn source(&self) -> [f32; 2] {
        let r = self.tiles[14].r;
        [
            (r.left + r.right) as f32 * 0.5 / self.width as f32,
            (r.top + r.bottom) as f32 * 0.5 / self.height as f32,
        ]
    }
    /// Tells the one who listens to the keyboard whether the key of Windows
    /// belongs to the shell. Without a desktop it never does.
    fn claim_key(&self, on: bool) {
        let name = w!("Aether.Start");
        unsafe {
            if on {
                let _ = SetPropW(self.bar, name, HANDLE(1));
            } else {
                let _ = RemovePropW(self.bar, name);
            }
        }
    }
    fn init_display(&mut self, h: HWND) {
        self.window = h;
        self.hz = crate::cadence::window(h);
        self.next_vapor = None;
        self.hidden = 0;
        self.gpu.take();
        unsafe {
            let _ = RemovePropW(h, w!("Aether.Vapor.Frames"));
            let _ = SetPropW(
                h,
                w!("Aether.Refresh.MilliHz"),
                HANDLE((self.hz * 1000.).round() as isize),
            );
        }
        let scale = Self::ui_scale(self.width, self.height, unsafe { GetDpiForWindow(h) });
        if self.scale != scale {
            self.scale = scale;
            self.arrange();
        }
        unsafe {
            let _ = SetPropW(
                h,
                w!("Aether.Desktop.ScaleMilli"),
                HANDLE((scale * 1000.).round() as isize),
            );
        }
        if self.asleep() {
            // Another size of the screen, which many games bring. It is for later.
            return self.unsettle();
        }
        let areas = self.ink_areas();
        if self.profile.motion != 0 && !Self::forced_static() {
            self.gpu = material::Vapor::new(
                h,
                [self.width, self.height],
                self.scale,
                self.profile.preset,
                &areas,
            )
            .map_err(|e| crate::journal::once(&format!("no live smoke: {e:#}")))
            .ok();
        }
        self.air();
        let spots = self.profile.spots();
        if let Some(g) = &mut self.gpu {
            g.carried(spots);
            let (used, all) = crate::vitals::memory();
            self.wet = (used * 1000 / all.max(1)) as u32;
            unsafe {
                let _ = SetPropW(h, w!("Aether.Desktop.Wet"), HANDLE(self.wet as isize));
            }
            g.floor(vapor_ui::depth(self.wet));
            g.play(self.playing && !self.private, 0.);
            self.misty = true;
            self.texture = Default::default();
            self.next_vapor = Some(Instant::now());
            self.mount(h, true);
            self.settle_clock(true);
        } else if self.profile.motion == 0 || Self::forced_static() {
            // Switching the presentation to CPU is not device loss.
            // Reuse the single device on the next live switch, as on reopen.
            self.static_volume(h)
        } else {
            self.fallback(h)
        }
        self.unsettle();
    }
    /// The other screens need another look, once nothing is borrowed any more.
    fn unsettle(&self) {
        if self.window.0 != 0 {
            unsafe {
                let _ = PostMessageW(self.window, rooms::SETTLE, WPARAM(0), LPARAM(0));
            }
        }
    }
    fn mount(&mut self, h: HWND, reset: bool) {
        if self.gpu.is_none() {
            return;
        }
        let Some(mut cloud) = dock::mist() else {
            self.fallback(h);
            return;
        };
        let Some(g) = self.gpu.as_mut() else {
            return;
        };
        let selected = reset.then_some(self.deck.art.as_mut_slice());
        if g.mount_dock(selected, &mut self.task_art, &mut cloud)
            .is_err()
            || self.reposition().is_err()
        {
            self.fallback(h);
        }
    }
    fn dock_size(&self) -> f32 {
        match (self.profile.dock_style, self.profile.compact) {
            (1, false) => 35.,
            (1, true) => 29.,
            (_, false) => 31.,
            (_, true) => 26.,
        }
    }
    fn item_position(&self, i: usize) -> [f32; 4] {
        let r = self.tiles[i].r;
        if r.right <= r.left {
            // A place without an icon.
            return [-400., -400., 1., 0.];
        }
        let d = self.density[i].value;
        let z = if self.profile.magnify && !self.reduced {
            d
        } else {
            0.
        };
        let press = if self.down == Some(i) && self.hot == Some(i) {
            1.
        } else {
            0.
        };
        let side =
            self.dock_size() + (if self.profile.compact { 9. } else { 12. }) * z - press * 2.5;
        // One line for all of them. The mark of a running program is below it.
        let side = side * (0.35 + 0.65 * self.grown[i].value);
        let mid = 21.;
        let x = (r.left + r.right) as f32 * 0.5 + self.slide[i].value;
        let y = r.top as f32 + (mid - 10.5 * z + press * 1.8 - self.hop(i)) * self.scale
            - self.raised[i].value;
        [x, y, side * self.scale, d]
    }
    /// Middles of the places for programs that somebody can move.
    fn berth(&self) -> Vec<f32> {
        let place = |i: usize| (self.tiles[i].r.left + self.tiles[i].r.right) as f32 * 0.5;
        (LINKS..LINKS + self.deck.len().min(5)).map(place).collect()
    }
    /// The hand moves with an icon in it. True as long as it is more than a press.
    fn carry(&mut self, x: f32, y: f32) -> bool {
        let seats = self.berth();
        let Some(c) = &mut self.carry else {
            return false;
        };
        let way = x - c.from;
        if !c.live && way.abs() <= 9. * self.scale {
            return false;
        }
        if !std::mem::replace(&mut c.live, true)
            && let Some(g) = &self.gpu
        {
            let _ = g.lift(Self::slot(c.tile));
        }
        let own = seats[c.tile - LINKS];
        // It stays in its row, with a little play at both ends.
        let play = 14. * self.scale;
        c.way = way.clamp(seats[0] - own - play, seats[seats.len() - 1] - own + play);
        // Far away from the dock it would go back to where it was.
        let near = y > self.tiles[2].r.top as f32 - 110. * self.scale;
        c.to = match near {
            true => LINKS + berths(&seats, c.tile - LINKS, c.way).0,
            false => c.tile,
        };
        self.lens = Some(x as i32);
        self.hot = None;
        if self.next_ink.is_none() {
            self.last = Instant::now();
            self.next_ink = Some(self.last);
        }
        true
    }
    /// The same for a window. That one can leave the dock.
    fn raise(&mut self, x: f32, y: f32) -> bool {
        let Some(c) = &mut self.lift else {
            return false;
        };
        let way = [x - c.from[0], (c.from[1] - y).max(0.)];
        if !c.live && way[1] <= 12. * self.scale {
            return false;
        }
        if !std::mem::replace(&mut c.live, true)
            && let Some(g) = &self.gpu
        {
            let _ = g.lift(Self::slot(c.tile));
        }
        c.way = way;
        self.lens = None;
        self.hot = None;
        if self.next_ink.is_none() {
            self.last = Instant::now();
            self.next_ink = Some(self.last);
        }
        true
    }
    /// The hand lets go of a panel. False when that goes back into the strip.
    fn let_up(&mut self, y: f32) -> bool {
        let Some(mut p) = self.pull.take() else {
            return true;
        };
        let part = p.at(y, Instant::now(), self.scale);
        if let Some(g) = &mut self.gpu {
            g.pull(HWND(0), None);
        }
        self.next_vapor = Some(Instant::now());
        p.stays(part.unwrap_or(0.))
    }
    /// Let go high above the dock the program goes with the wind, else back home.
    fn let_go(&mut self) -> bool {
        let Some(c) = self.lift.take().filter(|c| c.live) else {
            return false;
        };
        self.down = None;
        self.last = Instant::now();
        self.next_ink = Some(self.last);
        if c.way[1] < AWAY * self.scale {
            return true;
        }
        let [x, y, ..] = self.item_position(c.tile);
        let at = self.uv(x, y);
        if let Some(g) = self.gpu.as_mut().filter(|_| !self.reduced) {
            g.burst(at, 2600., 1.);
            self.next_vapor = Some(self.last);
        }
        if let Some((o, ..)) = self.tasks.get(c.tile - FIRST) {
            unsafe {
                let _ = PostMessageW(self.bar, taskbar::PAGE, WPARAM(49), LPARAM(o.hwnd.0));
            }
        }
        true
    }
    /// The memory is the depth of the smoke. No number says it: the room is clear
    /// when the machine is, and what has been sent away takes its smoke along.
    fn soak(&mut self, h: HWND, now: Instant) {
        if self.soaked.is_some_and(|t| now < t) {
            return;
        }
        self.soaked = Some(now + Duration::from_secs(2));
        let (used, all) = crate::vitals::memory();
        let wet = (used * 1000 / all.max(1)) as u32;
        if self.wet.abs_diff(wet) < 8 {
            return;
        }
        let fell = self.wet.saturating_sub(wet);
        self.wet = wet;
        if let Some(g) = &mut self.gpu {
            g.floor(vapor_ui::depth(wet));
            g.relieve(vapor_ui::relief(fell));
        }
        unsafe {
            let _ = SetPropW(h, w!("Aether.Desktop.Wet"), HANDLE(wet as isize));
        }
    }
    /// What each icon weighs, from 0 to 1, in steps: a program that breathes a
    /// little is no reason to draw.
    fn weigh(&mut self, heavy: [f32; 29]) {
        let heavy = heavy.map(|n| (n * 10.).round() / 10.);
        if heavy != self.heavy {
            self.heavy = heavy;
            if self.next_ink.is_none() {
                self.last = Instant::now();
                self.next_ink = Some(self.last);
            }
        }
    }
    /// The icon is let go. All of them stay where they are for the eye, and go on
    /// from there to the places they have from now on.
    fn drop_icon(&mut self, h: HWND) -> bool {
        let Some(c) = self.carry.take().filter(|c| c.live) else {
            return false;
        };
        self.down = None;
        self.last = Instant::now();
        self.next_ink = Some(self.last);
        if c.to == c.tile {
            return true;
        }
        let seats = self.berth();
        let n = seats.len();
        let mut now: Vec<_> = (0..n)
            .map(|i| (seats[i], self.slide[LINKS + i], self.density[LINKS + i]))
            .collect();
        let one = now.remove(c.tile - LINKS);
        now.insert(c.to - LINKS, one);
        for (i, (seat, slide, density)) in now.into_iter().enumerate() {
            self.slide[LINKS + i] = material::Drift {
                value: seat + slide.value - seats[i],
                velocity: slide.velocity,
            };
            self.density[LINKS + i] = density;
        }
        self.row = Some(self.deck.shift(c.tile - LINKS, c.to - LINKS));
        self.mount(h, true);
        unsafe {
            let _ = InvalidateRect(h, Some(&self.dock_area()), false);
            let _ = PostMessageW(self.bar, taskbar::PAGE, WPARAM(48), LPARAM(0));
        }
        true
    }
    fn slot(i: usize) -> usize {
        if i >= FIRST { i - FIRST + 9 } else { i - 2 }
    }
    fn reposition(&self) -> Result<()> {
        if let Some(g) = self.gpu.as_ref() {
            let mut changed = false;
            for i in (2..=10).chain(FIRST..self.tiles.len()) {
                changed |= g.place(Self::slot(i), self.item_position(i), self.weight[i].value)?;
            }
            if changed {
                g.flush_dock()?;
            }
        }
        Ok(())
    }
    fn fallback(&mut self, h: HWND) {
        if self.asleep() {
            return;
        }
        self.gpu = None;
        self.misty = false;
        material::Vapor::discard_device();
        self.static_volume(h);
        self.unsettle();
    }
    fn static_volume(&mut self, h: HWND) {
        self.misty = false;
        unsafe {
            self.next_vapor = None;
            let _ = RemovePropW(h, w!("Aether.Vapor.Frames"));
            let _ = InvalidateRect(h, None, false);
        }
        self.bake(h);
    }
    /// Draws the still wallpaper again when it is not the one of this scene.
    fn bake(&mut self, h: HWND) {
        let (w, high) = (self.width.max(1) as usize, self.height.max(1) as usize);
        let (scale, scene) = (self.scale, self.profile.preset);
        let off = self.profile.spots()[scene.min(4) as usize];
        let fresh = self.texture.0 == scene && self.texture.1.len() == still::pitch(w) * high;
        if fresh || self.volume.is_some() {
            return;
        }
        if h.0 == 0 {
            self.texture = (scene, still::paint(w, high, scale, scene, off));
            return;
        }
        self.volume = std::thread::Builder::new()
            .name("Still smoke".into())
            .spawn(move || (scene, still::paint(w, high, scale, scene, off)))
            .ok();
        unsafe {
            SetTimer(h, 4, 50, None);
        }
    }
    fn touch(&mut self, [x, y]: [f32; 2], aside: bool) {
        if !self.reduced
            && let Some(g) = &mut self.gpu
        {
            if !g.active() {
                self.next_vapor = Some(Instant::now());
            }
            g.touch(x, y, aside);
        }
    }
    fn icon_damage(r: RECT, scale: f32, label: bool) -> RECT {
        let x = (r.left + r.right) / 2;
        let px = |v: f32| (v * scale).ceil() as i32 + 2;
        let half = px(if label { 108. } else { 29. });
        RECT {
            left: x - half,
            right: x + half,
            top: r.top - px(if label { 58. } else { 21. }),
            bottom: r.bottom + px(4.),
        }
    }
    fn advance_ink(&mut self, h: HWND, now: Instant, at: Instant) {
        let dt = if self.reduced {
            1.
        } else {
            now.duration_since(self.last).as_secs_f32()
        };
        self.last = now;
        let mut changing = false;
        let mut damage: Option<RECT> = None;
        let carry = self.carry.filter(|c| c.live);
        // The others make room for the one in the hand.
        let room = carry.map_or(vec![], |c| {
            let seats = self.berth();
            let from = c.tile - LINKS;
            let to = seats[c.to - LINKS] - seats[from];
            berths(&seats, from, to).1
        });
        for (j, d) in self.density.iter_mut().enumerate() {
            if !Scene::dock(j) {
                continue;
            }
            let Some(station) = self.tiles.get(j) else {
                continue;
            };
            let up = self.lift.filter(|c| c.live && c.tile == j);
            if let Some(c) = up {
                self.raised[j] = material::Drift {
                    value: c.way[1],
                    velocity: 0.,
                };
            }
            for (d, to, pace, still) in [
                (&mut self.raised[j], 0., 11., 0.3),
                (&mut self.weight[j], self.heavy[j], 3., 0.004),
            ] {
                if (up.is_some() && still == 0.3) || (d.value == to && d.velocity == 0.) {
                    continue;
                }
                d.sample(to, dt, pace, self.reduced);
                if (d.value - to).abs() < still && d.velocity.abs() < still * 20. {
                    d.sample(to, 0., 1., true);
                }
                changing = true;
            }
            let held = carry.is_some_and(|c| c.tile == j) || up.is_some();
            let home = room.get(j.wrapping_sub(LINKS)).copied().unwrap_or(0.);
            let target = if held {
                1.
            } else if !self.profile.magnify || self.reduced {
                u8::from(self.hot == Some(j)) as f32
            } else {
                // The hand is over the place where it stands now.
                dock::influence(self.lens.map(|x| x - home as i32), station.r)
            };
            if let Some(way) = up
                .map(|c| c.way[0])
                .or(carry.filter(|_| held).map(|c| c.way))
            {
                self.slide[j] = material::Drift {
                    value: way,
                    velocity: 0.,
                };
            } else if self.slide[j].value != home || self.grown[j].value != 1. {
                for (d, to, still) in [
                    (&mut self.slide[j], home, 0.3),
                    (&mut self.grown[j], 1., 0.01),
                ] {
                    d.sample(to, dt, 19., self.reduced);
                    if (d.value - to).abs() < still && d.velocity.abs() < still * 20. {
                        d.sample(to, 0., 1., true);
                    }
                }
                changing = true;
            }
            if d.value != target || d.velocity != 0. {
                dock::advance(d, target, dt);
                changing |= d.value != target;
                if self.gpu.as_ref().is_some_and(|g| g.retained(Self::slot(j))) {
                    continue;
                }
                if let Some(tile) = self.tiles.get(j) {
                    let r = Self::icon_damage(tile.r, self.scale, false);
                    damage = Some(damage.map_or(r, |old| RECT {
                        left: r.left.min(old.left),
                        right: r.right.max(old.right),
                        ..r
                    }));
                }
            }
        }
        if self.reposition().is_err() {
            self.fallback(h);
        }
        if self
            .hop
            .is_some_and(|(_, t)| now.duration_since(t).as_secs_f32() > vapor_ui::HOP)
        {
            self.hop = None;
        }
        self.next_ink = (changing || self.hop.is_some())
            .then(|| crate::cadence::advance(at, now, crate::cadence::interval(self.hz, None)));
        if let Some(dirty) = damage {
            unsafe {
                let _ = InvalidateRect(h, Some(&dirty), false);
            }
        }
    }
    fn step(&mut self, h: HWND, motion: bool) -> Option<Instant> {
        let now = Instant::now();
        if self.reduced == motion {
            self.reduced = !motion;
            if self.gpu.is_some() {
                self.next_vapor = Some(now);
            }
        }
        if let Some(at) = self.next_ink
            && now >= at
        {
            self.advance_ink(h, now, at);
        }
        if let Some(at) = self.next_vapor
            && now >= at
            && self.gpu.is_some()
        {
            self.vapor_step(h, now, at, motion);
        }
        self.next_ink.into_iter().chain(self.next_vapor).min()
    }
    fn tint_tasks(&mut self) {
        self.task_art = self
            .icons
            .iter()
            .map(|v| dock::task(v.as_ref()?, self.profile.dock_style).ok())
            .collect();
    }
    /// Where the icons are now, with the program that owns them.
    fn seats(&self) -> Vec<(Option<HWND>, f32)> {
        (0..self.tiles.len())
            .map(|i| {
                let owner = i.checked_sub(FIRST).and_then(|j| self.tasks.get(j));
                (owner.map(|t| t.0.hwnd), self.item_position(i)[0])
            })
            .collect()
    }
    /// Lets the icons go from there to their new places. New ones grow.
    fn settle_in(&mut self, before: &[(Option<HWND>, f32)]) {
        if self.reduced || self.bar.0 == 0 {
            return;
        }
        let now = self.seats();
        for (i, (owner, x)) in now.iter().enumerate().filter(|(i, _)| Self::dock(*i)) {
            let old = if i < FIRST {
                before.get(i)
            } else {
                before.iter().find(|(o, _)| o.is_some() && o == owner)
            };
            (self.slide[i], self.grown[i]) = match old {
                Some((_, from)) if (from - x).abs() < 600. * self.scale => (
                    material::Drift {
                        value: from - x,
                        velocity: 0.,
                    },
                    GROWN,
                ),
                Some(_) => Default::default(),
                None => Default::default(),
            };
        }
        self.last = Instant::now();
        self.next_ink = Some(self.last);
        if let Some(g) = &mut self.gpu {
            g.rewrite(2);
        }
    }
    fn tasks(&mut self, tasks: Vec<(arrange::Owner, String, bool)>) {
        let before = self.seats();
        self.icons = tasks
            .iter()
            .map(|t| {
                if self.bar.0 == 0 {
                    None
                } else {
                    portals::task_icon(t.0)
                }
            })
            .collect();
        self.tint_tasks();
        let same = self.tasks.len() == tasks.len()
            && self.tasks.iter().zip(&tasks).all(|(a, b)| a.0 == b.0);
        self.tasks = tasks;
        // A new title or a minimised window moves nothing.
        if !same {
            self.arrange();
            self.settle_in(&before);
        }
    }
    fn over_light(&self, h: HWND) -> bool {
        let mut at = POINT::default();
        let known =
            unsafe { GetCursorPos(&mut at).is_ok() && ScreenToClient(h, &mut at).as_bool() };
        let l = LPARAM((at.y as u16 as isize) << 16 | at.x as u16 as isize);
        let free = || self.hit(l).is_none() && !self.reduced && !self.profile.dock_only;
        let to = self.uv(at.x as f32, at.y as f32);
        self.gripped.is_some() || known && free() && self.gpu.as_ref().is_some_and(|g| g.shines(to))
    }
    /// The hand takes hold of the light, if there is some.
    fn take_light(&mut self, l: LPARAM) -> bool {
        let at = [l.0 as i16 as f32, (l.0 >> 16) as i16 as f32];
        let to = self.uv(at[0], at[1]);
        let free = !self.reduced && !self.profile.dock_only;
        let on = free && self.gpu.as_mut().is_some_and(|g| g.grab(to));
        self.gripped = on.then_some(at);
        if on {
            self.next_vapor = Some(Instant::now());
        }
        on
    }
    /// Lets go of it where it is, or sends it home, and remembers the place.
    fn leave_light(&mut self, home: bool) {
        if self.gripped.take().is_none() {
            return;
        }
        if let Some(g) = &mut self.gpu {
            let spots = g.drop_light(home);
            if self.profile.put(spots) {
                // The still picture has the light at the old place.
                self.texture = Default::default();
                let _ = self.profile.save();
            }
        }
    }
    fn drop_light(&mut self, l: LPARAM) -> bool {
        let Some(from) = self.gripped else {
            return false;
        };
        let to = [l.0 as i16 as f32, (l.0 >> 16) as i16 as f32];
        let still = (to[0] - from[0]).hypot(to[1] - from[1]) < 4. * self.scale;
        let twice = Duration::from_millis(unsafe { GetDoubleClickTime() } as u64);
        let again = still && self.dropped.is_some_and(|t| t.elapsed() < twice);
        self.dropped = still.then(Instant::now);
        self.leave_light(again);
        // One that has not moved it was a click on the wallpaper, as always.
        if still {
            self.ripple(l);
        }
        true
    }
    fn hit(&self, l: LPARAM) -> Option<usize> {
        let x = l.0 as i16 as i32;
        let y = (l.0 >> 16) as i16 as i32;
        self.tiles
            .iter()
            .enumerate()
            .position(|(i, t)| {
                let extra = if Self::dock(i) && self.profile.magnify && !self.reduced {
                    ((19.5 * self.density[i].value - 3.).max(0.) * self.scale).ceil() as i32
                } else {
                    0
                };
                // The lowest row of the screen is the easiest one to reach.
                let bottom = if Self::dock(i) {
                    self.height
                } else {
                    t.r.bottom
                };
                x >= t.r.left && x < t.r.right && y >= t.r.top - extra && y < bottom
            })
            .filter(|&i| !self.profile.dock_only || Self::dock(i))
    }
    /// A part of the still picture. A width below zero turns it around.
    fn still(&self, dc: HDC, [x, y, w, h]: [i32; 4], [left, top, wide, high]: [i32; 4]) {
        let (_, light) = &self.texture;
        let pitch = still::pitch(self.width.max(0) as usize);
        unsafe {
            let plain = crate::contrast::on();
            if plain || light.is_empty() || light.len() != pitch * self.height.max(0) as usize {
                let ground = match plain {
                    true => crate::contrast::gdi(crate::contrast::colors().ground),
                    false => 0x17_1412,
                };
                let brush = CreateSolidBrush(COLORREF(ground));
                let whole = RECT {
                    left: x.min(x + w),
                    top: y,
                    right: x.max(x + w),
                    bottom: y + h,
                };
                FillRect(dc, &whole, brush);
                let _ = DeleteObject(brush);
                return;
            }
            let info = Palette {
                header: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pitch as i32,
                    biHeight: -self.height,
                    biPlanes: 1,
                    biBitCount: 8,
                    ..Default::default()
                },
                colors: still::palette(),
            };
            if (w, h) != (wide, high) {
                SetStretchBltMode(dc, HALFTONE);
            }
            StretchDIBits(
                dc,
                x,
                y,
                w,
                h,
                left,
                top,
                wide,
                high,
                Some(light.as_ptr().cast()),
                std::ptr::from_ref(&info).cast::<BITMAPINFO>(),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    fn paint(&self, dc: HDC, demo: bool, background: bool) {
        unsafe {
            if self.asleep() {
                let all = RECT {
                    right: self.width,
                    bottom: self.height,
                    ..Default::default()
                };
                FillRect(dc, &all, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                return;
            }
            if background {
                let whole = [0, 0, self.width, self.height];
                self.still(dc, whole, whole);
            }
            for r in self.ink_areas() {
                if !RectVisible(dc, &r).as_bool() {
                    continue;
                }
                let Ok(dib) = self.ink(r, demo) else {
                    let old = SaveDC(dc);
                    IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
                    self.paint_ink(dc, demo, 1);
                    let _ = RestoreDC(dc, old);
                    continue;
                };
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                let _ = GdiAlphaBlend(
                    dc,
                    r.left,
                    r.top,
                    w,
                    h,
                    dib.dc,
                    0,
                    0,
                    w,
                    h,
                    BLENDFUNCTION {
                        BlendOp: 0,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: 1,
                    },
                );
            }
        }
    }
    fn ink(&self, r: RECT, demo: bool) -> Result<Layer> {
        let mut dib = Layer::ink_buffer(2 * (r.right - r.left), 2 * (r.bottom - r.top))?;
        // In high contrast everything stands on one solid colour already.
        let plain = crate::contrast::on();
        let ground = if plain {
            crate::contrast::colors().ground
        } else {
            0
        };
        dib.output().fill(ground);
        unsafe {
            let _ = SetViewportOrgEx(dib.dc, -2 * r.left, -2 * r.top, None);
            self.paint_ink(dib.dc, demo, 2);
            let _ = SetViewportOrgEx(dib.dc, 0, 0, None);
        }
        if plain {
            unsafe {
                let _ = GdiFlush();
            }
            dib.output().iter_mut().for_each(|c| *c |= 0xff000000);
            dib.resolve_2x(false);
        } else if self.misty {
            dib.resolve_ink();
        } else {
            dib.resolve_2x(true);
        }
        Ok(dib)
    }
    fn paint_ink(&self, dc: HDC, demo: bool, samples: i32) {
        unsafe {
            let scale = self.scale * samples as f32;
            let px = |x: i32| (x as f32 * scale).round() as i32;
            let _ = SetBkMode(dc, TRANSPARENT);
            // Who asked Windows for high contrast gets its colours and no shades.
            let plain = crate::contrast::on().then(|| {
                let c = crate::contrast::colors();
                [c.ground, c.text].map(crate::contrast::gdi)
            });
            let text = |r: RECT, size: i32, value: &str, icon: bool, center: bool, color: u32| {
                let color = plain.map_or(color, |[_, text]| text);
                // An empty slice has no address that Windows could look at.
                if value.is_empty() || !RectVisible(dc, &r).as_bool() {
                    return;
                }
                let value = if icon {
                    value.into()
                } else {
                    crate::words::say(value)
                };
                let font = ink_font(px(size), icon, !icon && size <= 40);
                let old = SelectObject(dc, font);
                track(dc, px(size), icon);
                let _ = SetTextColor(dc, COLORREF(color));
                let mut rect = r;
                DrawTextW(
                    dc,
                    &mut value.encode_utf16().collect::<Vec<_>>(),
                    &mut rect,
                    DT_VCENTER
                        | DT_SINGLELINE
                        | DT_END_ELLIPSIS
                        | DT_NOPREFIX
                        | if center { DT_CENTER } else { DT_LEFT },
                );
                SelectObject(dc, old);
            };
            let card = |r: RECT, fill, edge, radius| {
                if !RectVisible(dc, &r).as_bool() {
                    return;
                }
                let (fill, edge) = match plain {
                    Some([_, text]) if fill == edge => (text, text),
                    Some([ground, text]) => (ground, text),
                    None => (fill, edge),
                };
                let brush = CreateSolidBrush(COLORREF(fill));
                let pen = CreatePen(PS_SOLID, samples, COLORREF(edge));
                let b = SelectObject(dc, brush);
                let p = SelectObject(dc, pen);
                let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, px(radius), px(radius));
                SelectObject(dc, p);
                SelectObject(dc, b);
                let _ = DeleteObject(brush);
                let _ = DeleteObject(pen);
            };
            let white = 0xf6f6f6;
            let gray = 0xbebebe;
            let band = |r: RECT, x, y, w, h| RECT {
                left: r.left + px(x),
                top: r.top + px(y),
                right: r.left + px(x + w),
                bottom: r.top + px(y + h),
            };
            self.draw_shell(dc, samples, demo, &text, &card, &band, white, gray);
        }
    }
}
include!("surface_style.rs");
thread_local! {static BESIDE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };}
unsafe extern "system" fn beside(_: HWND, _: u32, _: usize, _: u32) {
    CURRENT.with(|v| {
        if let Ok(mut v) = v.try_borrow_mut()
            && let Some(s) = v.as_mut()
        {
            let motion = !s.reduced;
            let _ = s.step(HWND(BESIDE.get()), motion);
        }
    });
}
thread_local! {static CURRENT:RefCell<Option<Scene>>=const{RefCell::new(None)};}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_GETOBJECT
        && let Some(answer) = crate::reader::object(h, w, l)
    {
        return answer;
    }
    if crate::finger::hear(h, m, w, l, false) {
        return LRESULT(0);
    }
    unsafe {
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_WINDOWPOSCHANGING => rooms::stay(l),
            rooms::STIR => {
                rooms::stir(w.0 as u32, HWND(l.0));
                return LRESULT(0);
            }
            rooms::SETTLE => {
                rooms::settle(h);
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                CURRENT.with_borrow_mut(|s| {
                    if let Some(s) = s {
                        if let Some(g) = &s.gpu {
                            if g.overlay(ps.rcPaint, |r| s.ink(r, false)).is_err() {
                                s.fallback(h);
                            }
                        } else {
                            s.paint(dc, false, true);
                        }
                    }
                });
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            // The light can be taken into the hand, and the pointer says so.
            WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => {
                // Windows may ask in the middle of something else. Then the arrow will do.
                let on = CURRENT.with(|s| {
                    let s = s.try_borrow();
                    s.is_ok_and(|s| s.as_ref().is_some_and(|s| s.over_light(h)))
                });
                if on && let Ok(hand) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(hand);
                    return LRESULT(1);
                }
            }
            HOLD => {
                let held = CURRENT.with_borrow_mut(|scene| {
                    let s = scene.as_mut()?;
                    let p = s.pull.filter(|p| p.live)?;
                    if s.replay_input || GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 {
                        return Some(true);
                    }
                    // Let go in between, while nobody was told.
                    if !s.let_up(p.last.0) {
                        let _ = PostMessageW(s.bar, taskbar::PAGE, WPARAM(66), LPARAM(0));
                    }
                    Some(false)
                });
                if held == Some(true) {
                    SetCapture(h);
                }
            }
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                CURRENT.with_borrow_mut(|scene| {
                    if let Some(s) = scene {
                        s.leave_light(false);
                        if s.pull.is_some_and(|p| p.live) {
                            // The panel that comes out of the strip takes the front, and
                            // with it the mouse. The hand still has hold of it.
                            let _ = PostMessageW(h, HOLD, WPARAM(0), LPARAM(0));
                        } else {
                            s.pull = None;
                        }
                    }
                    if let Some(s) = scene
                        && (s.carry.take().is_some_and(|c| c.live)
                            | s.lift.take().is_some_and(|c| c.live))
                    {
                        s.last = Instant::now();
                        s.next_ink = Some(s.last);
                    }
                    if let Some(s) = scene
                        && let Some(i) = s.down.take().filter(|&i| Scene::dock(i))
                    {
                        let _ = InvalidateRect(
                            h,
                            Some(&Scene::icon_damage(s.tiles[i].r, s.scale, false)),
                            false,
                        );
                        if s.reposition().is_err() {
                            s.fallback(h);
                        }
                    }
                });
                return DefWindowProcW(h, m, w, l);
            }
            WM_TIMER if w.0 == doze::NIGHT => {
                let _ = KillTimer(h, doze::NIGHT);
                vapor_ui::tidy();
                return LRESULT(0);
            }
            WM_TIMER | WM_MOUSEMOVE | 0x02a3 | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CLOSE
            | WM_KEYDOWN => {
                if m == WM_LBUTTONDOWN {
                    SetCapture(h);
                }
                let mut activate_owner = None;
                let mut application = None;
                CURRENT.with_borrow_mut(|scene| {
                    let Some(s) = scene else { return };
                    let hit = s.hit(l);
                    let bar = s.bar;
                    let send = |id| {
                        if id == 16 {
                            let _ = PostMessageW(bar, WM_CLOSE, WPARAM(0), LPARAM(0));
                        } else {
                            let _ = PostMessageW(bar, taskbar::PAGE, WPARAM(id), LPARAM(0));
                        }
                    };
                    match m {
                        WM_TIMER if w.0 == 7 => {
                            let _ = KillTimer(h, 7);
                            s.show_preview(h);
                        }
                        WM_TIMER if w.0 == 6 => {
                            if let Some(task) = s.bridge.take() {
                                task.set(false)
                            }
                            let _ = KillTimer(h, 6);
                        }
                        WM_TIMER if w.0 == 4 => {
                            if s.volume.as_ref().is_none_or(|worker| worker.is_finished()) {
                                let _ = KillTimer(h, 4);
                                if let Some(worker) = s.volume.take()
                                    && let Ok(volume) = worker.join()
                                {
                                    s.texture = volume;
                                    let _ = InvalidateRect(h, None, false);
                                    s.repaint_rooms();
                                    // The scene may have changed in the meantime.
                                    s.bake(h);
                                }
                            }
                        }
                        WM_TIMER if w.0 == 3 => {
                            let mut pid = 0;
                            GetWindowThreadProcessId(
                                FindWindowW(w!("AetherShellHost"), None),
                                Some(&mut pid),
                            );
                            if Some(pid) != s.parent {
                                if std::env::args().any(|s| s == "--login-fallback")
                                    && let Some(s) = crate::seat::Seat::here()
                                {
                                    // First its own windows, which stand where the desktop of
                                    // Windows belongs.
                                    let _ = ShowWindow(h, SW_HIDE);
                                    crate::guests::close();
                                    s.explorer();
                                }
                                let _ = PostMessageW(s.bar, WM_CLOSE, WPARAM(0), LPARAM(0));
                            }
                        }
                        WM_TIMER if w.0 == 1 => {
                            SetTimer(h, 1, vapor_ui::until_minute(), None);
                            s.settle_clock(false);
                            if !s.profile.dock_only {
                                let _ = InvalidateRect(h, Some(&s.tiles[0].r), false);
                                let _ = InvalidateRect(h, Some(&s.tiles[11].r), false);
                            }
                        }
                        WM_MOUSEMOVE | 0x02a3 => {
                            // The private desktop replay posts both move and leave.
                            // Windows tracks the physical pointer on the input desktop.
                            if m == 0x02a3 {
                                s.tracking = false;
                                if let Some(g) = &mut s.gpu {
                                    g.leave();
                                }
                            } else if !s.tracking && !s.replay_input {
                                let mut track = TRACKMOUSEEVENT {
                                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                                    dwFlags: TME_LEAVE,
                                    hwndTrack: h,
                                    ..Default::default()
                                };
                                s.tracking = TrackMouseEvent(&mut track).is_ok();
                            }
                            if m == WM_MOUSEMOVE {
                                s.keyed = None;
                                let at = [l.0 as i16 as f32, (l.0 >> 16) as i16 as f32];
                                s.touch(s.uv(at[0], at[1]), false);
                                if s.gripped.is_some() {
                                    let to = s.uv(at[0], at[1]);
                                    if let Some(g) = &mut s.gpu {
                                        g.haul(to);
                                    }
                                    return;
                                }
                                let was = s.pull.is_some_and(|p| p.live);
                                let now = Instant::now();
                                let scale = s.scale;
                                if let Some(k) =
                                    s.pull.as_mut().and_then(|p| p.at(at[1], now, scale))
                                {
                                    if !was && let Some(i) = s.down.take() {
                                        send(s.tiles[i].id);
                                    }
                                    if let Some(g) = &mut s.gpu {
                                        g.pull(HWND(0), Some(k));
                                    }
                                    s.next_vapor = Some(now);
                                    return;
                                }
                                if s.carry(at[0], at[1]) || s.raise(at[0], at[1]) {
                                    s.hover = Thumbnail::default();
                                    return;
                                }
                            }
                            let next = if m == WM_MOUSEMOVE { hit } else { None };
                            let lens = next.filter(|i| Scene::dock(*i)).map(|_| l.0 as i16 as i32);
                            if s.lens != lens {
                                s.lens = lens;
                                if s.next_ink.is_none() {
                                    s.last = Instant::now();
                                    s.next_ink = Some(s.last);
                                }
                            }
                            if s.hot != next {
                                for i in [s.hot, next].into_iter().flatten() {
                                    // The renderer keeps these and names them itself.
                                    let kept = |g: &material::Vapor| {
                                        Scene::dock(i) && g.retained(Scene::slot(i))
                                    };
                                    if s.gpu.as_ref().is_some_and(kept) {
                                        continue;
                                    }
                                    let r = s.tiles[i].r;
                                    let r = if Scene::dock(i) {
                                        Scene::icon_damage(r, s.scale, true)
                                    } else {
                                        r
                                    };
                                    let _ = InvalidateRect(h, Some(&r), false);
                                }
                                s.hot = next;
                                s.hover = Thumbnail::default();
                                let _ = KillTimer(h, 7);
                                if next.is_some_and(|n| n >= FIRST) && !s.private {
                                    SetTimer(h, 7, 330, None);
                                }
                            }
                        }
                        WM_LBUTTONDOWN => {
                            // What was only looked at makes room for what is done.
                            s.hover = Thumbnail::default();
                            let _ = KillTimer(h, 7);
                            s.down = hit;
                            // What opens a panel can be pulled up as well.
                            s.pull = hit
                                .filter(|i| matches!(i, 2 | 3 | 11 | 14 | 15 | 18))
                                .map(|_| Pull::new((l.0 >> 16) as i16 as f32));
                            s.carry = hit
                                .filter(|i| (LINKS..LINKS + s.deck.len().min(5)).contains(i))
                                .map(|tile| Carry {
                                    tile,
                                    from: l.0 as i16 as f32,
                                    way: 0.,
                                    to: tile,
                                    live: false,
                                });
                            s.lift = hit.filter(|i| *i >= FIRST).map(|tile| Lift {
                                tile,
                                from: [l.0 as i16 as f32, (l.0 >> 16) as i16 as f32],
                                way: [0.; 2],
                                live: false,
                            });
                            if hit.is_some() || !s.take_light(l) {
                                s.ripple(l);
                            }
                            if let Some(i) = s.down.filter(|i| Scene::dock(*i)) {
                                let _ = InvalidateRect(
                                    h,
                                    Some(&Scene::icon_damage(s.tiles[i].r, s.scale, false)),
                                    false,
                                );
                            }
                        }
                        WM_LBUTTONUP if s.pull.is_some_and(|p| p.live) => {
                            if !s.let_up((l.0 >> 16) as i16 as f32) {
                                send(66);
                            }
                        }
                        WM_LBUTTONUP if s.drop_light(l) => {}
                        WM_LBUTTONUP if s.drop_icon(h) || s.let_go() => {}
                        WM_LBUTTONUP => {
                            s.pull = None;
                            if let Some(i) = s.down.filter(|i| Scene::dock(*i)) {
                                let _ = InvalidateRect(
                                    h,
                                    Some(&Scene::icon_damage(s.tiles[i].r, s.scale, false)),
                                    false,
                                );
                            }
                            if let Some(i) = s.down.take()
                                && Some(i) == hit
                            {
                                if Scene::dock(i) {
                                    s.launch(i);
                                }
                                if i >= FIRST {
                                    activate_owner = Some(s.tasks[i - FIRST].0)
                                } else if (4..=8).contains(&i) {
                                    application = s.deck.click(i - 4);
                                    if application.is_none() {
                                        send(s.tiles[i].id);
                                    }
                                } else if i == 11 && s.flash.as_ref().is_some_and(|f| f.2) {
                                    send(47)
                                } else {
                                    send(s.tiles[i].id)
                                }
                            }
                        }
                        WM_CLOSE => send(16),
                        // The icon goes back. The session stays.
                        WM_KEYDOWN
                            if w.0 == 27
                                && (s.carry.is_some_and(|c| c.live)
                                    || s.lift.is_some_and(|c| c.live)) =>
                        {
                            (s.carry, s.lift, s.down) = (None, None, None);
                            s.last = Instant::now();
                            s.next_ink = Some(s.last);
                        }
                        WM_KEYDOWN if w.0 == 27 => send(16),
                        _ => {}
                    }
                });
                // ReleaseCapture can synchronously send WM_CAPTURECHANGED.
                // Never hold a mutable borrow of the scene across that callback.
                if matches!(m, WM_LBUTTONDOWN | WM_LBUTTONUP) {
                    CURRENT.with_borrow_mut(|scene| {
                        if let Some(s) = scene
                            && s.reposition().is_err()
                        {
                            s.fallback(h);
                        }
                    });
                }
                if m == WM_LBUTTONUP && GetCapture() == h {
                    let _ = ReleaseCapture();
                }
                if let Some(path) = application
                    && !dock::launch(path)
                {
                    CURRENT.with_borrow(|slot| {
                        if let Some(s) = slot {
                            let _ = PostMessageW(s.bar, taskbar::PAGE, WPARAM(46), LPARAM(0));
                        }
                    });
                }

                if let Some(owner) = activate_owner
                    && owner.current()
                {
                    activate(&Action::Window(owner.hwnd));
                }
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}
pub(super) struct Desktop(HWND, Option<taskbar::Taskbar>, crate::reader::Reader);
/// Whether a window belongs to Aether itself.
pub fn ours(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid == std::process::id()
}
/// The screen a window is on: all of it, and the part that belongs to windows.
fn screen_of(hwnd: HWND) -> [RECT; 2] {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut info);
    }
    [info.rcMonitor, info.rcWork]
}
pub fn room(hwnd: HWND) -> RECT {
    screen_of(hwnd)[1]
}
/// True while a presentation, a film or a game without a frame has the whole screen of
/// `hwnd` for itself. Nothing on another screen counts, and nothing of Aether.
pub fn filled(hwnd: HWND) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        let style = GetWindowLongW(front, GWL_STYLE) as u32;
        let aside = GetWindowLongW(front, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        if front.0 == 0
            || ours(front)
            || front == GetShellWindow()
            || front == GetDesktopWindow()
            || IsIconic(front).as_bool()
            || !IsWindowVisible(front).as_bool()
            || style & WS_CAPTION.0 == WS_CAPTION.0
            || aside
        {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(front, &mut r).is_ok() && covers(screen_of(hwnd)[0], r)
    }
}
fn covers(m: RECT, r: RECT) -> bool {
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}
impl Desktop {
    pub fn animate(&self, motion: bool, saver: bool) -> Option<Instant> {
        self.doze(motion);
        CURRENT.with_borrow_mut(|v| {
            let s = v.as_mut()?;
            if s.saver != saver {
                s.saver = saver;
                s.air();
                if s.gpu.is_some() {
                    s.next_vapor = Some(Instant::now());
                }
            }
            s.step(self.0, motion)
        })
    }
    /// Windows runs a loop of its own while something is dragged. The smoke goes on.
    pub fn meanwhile<T>(&self, work: impl FnOnce() -> T) -> T {
        BESIDE.set(self.0.0);
        let timer = unsafe { SetTimer(None, 0, 10, Some(beside)) };
        let out = work();
        unsafe {
            let _ = KillTimer(None, timer);
        }
        out
    }
    pub fn display_change(&self) {
        unsafe {
            let monitor = if self.1.is_some() {
                let choice = Profile::read().home;
                CURRENT.with_borrow_mut(|s| {
                    if let Some(s) = s {
                        s.profile.home = choice;
                    }
                });
                match rooms::home(choice) {
                    Some(s) => s.handle,
                    None => return,
                }
            } else {
                MonitorFromWindow(self.0, MONITOR_DEFAULTTONEAREST)
            };
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if !GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
                return;
            }
            let r = if self.1.is_some() {
                info.monitorInfo.rcMonitor
            } else {
                info.monitorInfo.rcWork
            };
            let (w, height) = (r.right - r.left, r.bottom - r.top);
            let mut prior = RECT::default();
            if w <= 0 || height <= 0 || GetWindowRect(self.0, &mut prior).is_err() {
                return;
            }
            if prior != r
                && SetWindowPos(
                    self.0,
                    None,
                    r.left,
                    r.top,
                    w,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
                .is_err()
            {
                return;
            }
            let hz = crate::cadence::rate(&info.szDevice);
            CURRENT.with_borrow_mut(|v| {
                let Some(s) = v else { return };
                if (w, height) != (s.width, s.height)
                    || s.scale != Scene::ui_scale(w, height, GetDpiForWindow(self.0))
                    || s.gpu.as_ref().is_some_and(|g| g.outdone())
                {
                    s.width = w;
                    s.height = height;
                    s.scale = Scene::ui_scale(w, height, GetDpiForWindow(self.0));
                    s.arrange();
                    s.init_display(self.0);
                    let _ = InvalidateRect(self.0, None, false);
                } else if s.hz != hz {
                    s.hz = hz;
                    let _ = SetPropW(
                        self.0,
                        w!("Aether.Refresh.MilliHz"),
                        HANDLE((hz * 1000.).round() as isize),
                    );
                    if s.gpu.is_some() {
                        s.next_vapor = Some(Instant::now());
                    }
                }
            });
            rooms::settle(self.0);
        }
    }
    // Follow a panel selection with the same short-lived current as a pointer.
    pub fn pulse(&self, mut pt: POINT) {
        unsafe {
            if !ScreenToClient(self.0, &mut pt).as_bool() {
                return;
            }
            CURRENT.with_borrow_mut(|slot| {
                if let Some(scene) = slot
                    && (0..scene.width).contains(&pt.x)
                    && (0..scene.height).contains(&pt.y)
                {
                    scene.touch(scene.uv(pt.x as f32, pt.y as f32), false);
                }
            })
        }
    }
    pub fn can_show_tray(&self) -> bool {
        self.1.is_some()
    }
    pub fn show_tray(&self) {
        if let Some(task) = self.1 {
            task.set(true);
            CURRENT.with_borrow_mut(|s| {
                if let Some(s) = s {
                    s.bridge = Some(task)
                }
            });
            unsafe {
                SetTimer(self.0, 6, 20000, None);
            }
        }
    }
    /// Looks twice a second at what changes by itself: whether the clock can be
    /// seen, and how busy the machine is.
    fn glance(&self, now: Instant) {
        rooms::look();
        let due = CURRENT.with_borrow_mut(|v| {
            let s = v.as_mut()?;
            if s.profile.dock_only || s.looked.is_some_and(|t| now < t) {
                return None;
            }
            s.looked = Some(now + Duration::from_millis(500));
            s.soak(self.0, now);
            let r = s.tiles[0].r;
            Some(POINT {
                x: (r.left + r.right) / 2,
                y: (r.top + r.bottom) / 2,
            })
        });
        let Some(mut at) = due else { return };
        // Asks other windows of this thread, so nothing may be borrowed here.
        let veiled = unsafe {
            let _ = ClientToScreen(self.0, &mut at);
            GetAncestor(WindowFromPoint(at), GA_ROOT) != self.0
        };
        CURRENT.with_borrow_mut(|v| {
            let Some(s) = v else { return };
            let again = |i: usize, s: &Scene| unsafe {
                let _ = InvalidateRect(self.0, Some(&s.tiles[i].r), false);
            };
            if veiled != s.veiled {
                s.veiled = veiled;
                again(11, s);
            }
            if s.tiles[17].r.right == 0
                && let Some(load) = s.pulse.read(now)
                && load != s.load
            {
                s.load = load;
                again(15, s);
            }
        });
    }
    /// With `told` something else says already what has just arrived.
    pub fn sync(&self, state: &State, told: bool) {
        self.glance(Instant::now());
        let link = state.links.now.glyph();
        let level = state.level;
        let battery = state.battery;
        let alerts = state.inbox.unread();
        let now = Instant::now();
        let feed = &state.inbox.feed;
        let flash = if told {
            None
        } else if let Some(code) = feed.code(now) {
            let words = if state.share {
                "Mã mới".into()
            } else {
                crate::codes::spaced(code)
            };
            Some(("\u{e8d7}", words, true))
        } else if state.shaping.fresh(now) {
            let words = crate::words::say("Hoàn tác").into_owned();
            Some(("\u{e7a7}", words, true))
        } else {
            feed.pulse(now).filter(|_| !state.share).map(|t| {
                let glyph = if t.mail() { "\u{e715}" } else { "\u{ea8f}" };
                (glyph, t.title.clone(), false)
            })
        };
        let mut word = None;
        CURRENT.with_borrow_mut(|v| {
            let Some(s) = v else { return };
            if flash != s.flash {
                word = flash.as_ref().map(|f| f.1.clone());
                let code = flash.as_ref().is_some_and(|f| f.2);
                s.flash = flash;
                if code {
                    s.puff(11);
                }
                if !s.profile.dock_only {
                    unsafe {
                        let _ = InvalidateRect(self.0, Some(&s.tiles[11].r), false);
                    }
                }
            }
            if !s.deck.matches(state.shelf.faces()) {
                s.deck = dock::Deck::load(s.profile.dock_style, state.shelf.faces().collect());
                // Icons on their way to a new place do not jump there.
                let way = (s.slide, s.density);
                s.arrange();
                (s.slide, s.density) = way;
                s.next_ink = Some(Instant::now());
                s.mount(self.0, true);
                unsafe {
                    let _ = InvalidateRect(self.0, Some(&s.dock_area()), false);
                }
            }
            let owners = s.tasks.iter().map(|t| t.0).enumerate();
            let open = owners.map(|(i, o)| (FIRST + i, Some(o)));
            let pins = (0..s.deck.len().min(5)).map(|i| (LINKS + i, state.shelf.windows(i).next()));
            let mut heavy = [0.; 29];
            for (i, o) in open.chain(pins) {
                if let (Some(n), Some(o)) = (heavy.get_mut(i), o) {
                    *n = state.heft(&o);
                }
            }
            s.weigh(heavy);
            let notice = state.toast.map(|t| t.0);
            if notice != s.notice {
                s.notice = notice;
                unsafe {
                    let _ = InvalidateRect(self.0, Some(&s.dock_area()), false);
                }
            }
            let song = if state.share { "" } else { state.song.as_str() };
            let t = &state.track_info;
            let progress = if state.share || t.length == 0 {
                0
            } else {
                ((t.position as u64 * 100) / t.length as u64).min(100) as i32
            };
            let left = state.countdown.left(Instant::now());
            let paused = state.countdown.held.is_some();
            let idle = song.is_empty() && !state.playing;
            if idle != (s.song.is_empty() && !s.playing) {
                // The pill of the player is short while there is nothing to name.
                s.song = song.into();
                s.playing = state.playing;
                s.arrange();
                if let Some(g) = &mut s.gpu {
                    g.play(s.playing && !state.share, 0.);
                }
                if s.reposition().is_err() {
                    s.fallback(self.0);
                }
                unsafe {
                    let _ = InvalidateRect(self.0, Some(&s.dock_area()), false);
                }
            }
            if s.song != song || s.playing != state.playing || s.progress != progress {
                s.song = song.into();
                s.playing = state.playing;
                s.progress = progress;
                if let Some(g) = &mut s.gpu {
                    g.play(s.playing && !state.share, 0.);
                }
                if !s.profile.dock_only {
                    unsafe {
                        let _ = InvalidateRect(self.0, Some(&s.pill(&[15, 17])), false);
                    }
                }
            }
            if left != s.focus || paused != s.paused {
                s.focus = left;
                s.paused = paused;
                if !s.profile.dock_only {
                    unsafe {
                        let _ = InvalidateRect(self.0, Some(&s.tiles[11].r), false);
                    }
                }
            }
            let t = crate::usage::now();
            let usage = [0, 1].map(|i| (state.usage.headline(i, t), state.usage.sure(i, t)));
            if usage != s.usage {
                s.usage = usage;
                if !s.profile.dock_only {
                    unsafe {
                        let _ = InvalidateRect(self.0, Some(&s.tiles[18].r), false);
                    }
                }
            }
        });
        CURRENT.with_borrow_mut(|s| {
            if let Some(s) = s
                && (s.status != (level, battery, alerts) || s.link != link)
            {
                s.link = link;
                s.status = (level, battery, alerts);
                if !s.profile.dock_only {
                    unsafe {
                        let _ = InvalidateRect(self.0, Some(&s.pill(&[14, 11])), false);
                    }
                }
            }
        });
        if let Some(word) = word {
            self.2.say(&word);
        }
        self.speak();
    }
    /// The same place, another look: high contrast or larger text came or went.
    pub fn restyle(&self) {
        CURRENT.with_borrow_mut(|v| {
            if let Some(s) = v {
                s.texture = Default::default();
                s.init_display(self.0);
            }
        });
        unsafe {
            let _ = InvalidateRect(self.0, None, false);
        }
    }
    /// One of the choices of the menu, by its number there.
    pub fn choose(&self, id: usize) {
        CURRENT.with_borrow_mut(|v| {
            if let Some(s) = v {
                s.change(self.0, id);
            }
        });
    }
    /// Takes the strip to another screen, by its number from the left.
    /// False when it is there already.
    pub fn move_to(&self, i: usize) -> bool {
        CURRENT.with_borrow_mut(|v| {
            let Some(s) = v else { return false };
            let choice = s.screens.get(i).filter(|s| !s.0).map(|s| s.1);
            let Some(choice) = choice else { return false };
            s.profile.home = choice;
            let saved = s.profile.save().is_ok();
            let id = if saved { WM_APP + 36 } else { taskbar::PAGE };
            unsafe {
                let _ = PostMessageW(s.bar, id, WPARAM(45), LPARAM(0));
            }
            saved
        })
    }
    /// Another scene for the smoke, by number.
    pub fn select(&self, n: u8) {
        CURRENT.with_borrow_mut(|v| {
            if let Some(s) = v
                && let Some(id) = [130, 131, 132, 143, 153].get(n as usize)
            {
                s.change(self.0, *id);
            }
        });
    }
    /// The programs of the dock as they were just put, once.
    pub fn row(&self) -> Option<Vec<String>> {
        CURRENT.with_borrow_mut(|s| s.as_mut()?.row.take())
    }
    pub fn window(&self) -> HWND {
        self.0
    }
    pub fn owns(&self, h: HWND) -> bool {
        self.0 == h || self.beside(h)
    }
    /// It is the smoke on another screen.
    fn beside(&self, h: HWND) -> bool {
        CURRENT.with_borrow(|s| s.as_ref().is_some_and(|s| s.rooms.iter().any(|r| r.is(h))))
    }
    /// True when a window lies over both ends of the strip. One that fills the
    /// whole screen wants to be alone there and does not count.
    pub fn covered(&self) -> bool {
        let Some(ends) = vapor_ui::ends() else {
            return false;
        };
        ends.into_iter().all(|p| unsafe {
            let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let (mut own, mut desk) = (RECT::default(), RECT::default());
            let full = GetWindowRect(h, &mut own).is_ok()
                && GetWindowRect(self.0, &mut desk).is_ok()
                && own.left <= desk.left
                && own.top <= desk.top
                && own.right >= desk.right
                && own.bottom >= desk.bottom
                && !IsZoomed(h).as_bool();
            h.0 != 0 && pid != std::process::id() && !full
        })
    }
    /// Something fills the whole screen, a film or a game.
    pub fn outdone(&self) -> bool {
        unsafe {
            let h = doze::front(self.0);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let (mut own, mut desk) = (RECT::default(), RECT::default());
            h.0 != 0
                && pid != std::process::id()
                && h != GetShellWindow()
                && GetWindowRect(h, &mut own).is_ok()
                && GetWindowRect(self.0, &mut desk).is_ok()
                && own.left <= desk.left
                && own.top <= desk.top
                && own.right >= desk.right
                && own.bottom >= desk.bottom
                && !IsZoomed(h).as_bool()
        }
    }
    pub fn reveal(&self) {
        rooms::reveal(self.0);
    }
    pub fn command(&self, msg: &MSG, state: &mut State) -> bool {
        if !matches!(msg.message, WM_KEYDOWN | WM_MBUTTONUP) || !self.owns(msg.hwnd) {
            return false;
        }
        unsafe {
            if msg.message == WM_KEYDOWN
                && msg.wParam.0 == 90
                && GetKeyState(VK_CONTROL.0 as i32) < 0
            {
                state.history.undo();
                return true;
            }
            if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_F8.0 as usize {
                if msg.lParam.0 & (1 << 30) == 0 {
                    CURRENT.with_borrow_mut(|scene| {
                        if let Some(s) = scene {
                            s.change(self.0, 140 + ((s.profile.dock_style as usize + 1) % 3));
                        }
                    });
                }
                return true;
            }
            if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_F7.0 as usize {
                if msg.lParam.0 & (1 << 30) == 0 {
                    CURRENT.with_borrow_mut(|scene| {
                        if let Some(s) = scene {
                            s.change(self.0, 139)
                        }
                    });
                }
                return true;
            }
            if msg.message == WM_KEYDOWN
                && msg.wParam.0 == VK_F6.0 as usize
                && msg.lParam.0 & (1 << 30) == 0
            {
                if !Scene::forced_static() {
                    CURRENT.with_borrow_mut(|scene| {
                        if let Some(s) = scene {
                            s.change(self.0, 136 + ((s.profile.motion as usize + 1) % 3));
                        }
                    });
                }
                return true;
            }
            if msg.message != WM_MBUTTONUP || msg.hwnd != self.0 {
                return false;
            }
            let owner = CURRENT.with_borrow(|scene| {
                let s = scene.as_ref()?;
                let i = s.hit(msg.lParam)?.checked_sub(FIRST)?;
                s.tasks.get(i).map(|t| t.0)
            });
            if let Some(o) = owner
                && o.current()
                && crate::desktop::allowed(o.hwnd)
            {
                state.history.apply(o, arrange::Command::Minimize);
            }
            true
        }
    }
    /// What the right button was pressed on, where on the screen, and whether
    /// that is an icon of the strip.
    pub fn asked(&self, msg: &MSG) -> Option<(portals::Subject, POINT, bool)> {
        use portals::Subject;
        let key = msg.message == WM_KEYDOWN && msg.wParam.0 == VK_APPS.0 as usize;
        if msg.message != WM_RBUTTONUP && !key || !self.owns(msg.hwnd) {
            return None;
        }
        let beside = msg.hwnd != self.0;
        let mut at = POINT {
            x: msg.lParam.0 as i16 as i32,
            y: (msg.lParam.0 >> 16) as i16 as i32,
        };
        let (mut subject, mut strip) = (Subject::Desktop, false);
        CURRENT.with_borrow_mut(|scene| {
            let Some(s) = scene else { return };
            // The menu lets light through, and the preview would shine behind its words.
            s.hover = Thumbnail::default();
            unsafe {
                let _ = KillTimer(self.0, 7);
            }
            let on = s.keyed.filter(|_| key);
            if key && on.is_none() {
                at = POINT {
                    x: s.width / 2,
                    y: s.height / 3,
                };
                return;
            }
            let on = on.or_else(|| s.hit(msg.lParam));
            let Some(i) = on.filter(|i| Scene::dock(*i) && !beside) else {
                return;
            };
            strip = true;
            at.x = s.item_position(i)[0] as i32;
            subject = match i {
                4..=8 => {
                    let i = i - 4;
                    match s.deck.click(i) {
                        Some(path) => Subject::Program(s.deck.name(i).into(), path),
                        None => Subject::Pin(i),
                    }
                }
                _ => match i.checked_sub(FIRST).and_then(|i| s.tasks.get(i)) {
                    Some(t) => Subject::Window(t.0, t.1.clone()),
                    None => Subject::Desktop,
                },
            };
        });
        unsafe {
            let _ = ClientToScreen(if key { self.0 } else { msg.hwnd }, &mut at);
        }
        Some((subject, at, strip))
    }
    pub fn refresh(&self, private: bool) {
        CURRENT.with_borrow_mut(|slot| {
            if let Some(s) = slot {
                s.private = private;
                if private {
                    s.hover = Thumbnail::default();
                }
            }
        });
        let tasks = windows_now()
            .into_iter()
            .filter_map(|e| {
                let Action::Window(h) = e.action else {
                    return None;
                };
                let owner = arrange::Owner::inspect(h)?;
                Some((
                    owner,
                    if private {
                        "Cửa sổ".to_owned()
                    } else {
                        cut(&e.name, 19)
                    },
                    unsafe { IsIconic(h).as_bool() },
                ))
            })
            .take(5)
            .collect::<Vec<_>>();
        CURRENT.with_borrow_mut(|scene| {
            if let Some(s) = scene
                && tasks != s.tasks
            {
                s.tasks(tasks);
                s.mount(self.0, false);
                let row = s.dock_area();
                unsafe {
                    let _ = SetPropW(
                        self.0,
                        w!("Aether.Desktop.TaskCount"),
                        HANDLE(s.tasks.len() as isize),
                    );
                    let _ = InvalidateRect(self.0, Some(&row), false);
                }
            }
        });
    }
    /// For as long as the host `pid` is there.
    pub fn open(bar: HWND, pid: u32) -> Result<Self> {
        unsafe {
            let mut actual = 0;
            GetWindowThreadProcessId(FindWindowW(w!("AetherShellHost"), None), Some(&mut actual));
            ensure!(actual != 0 && actual == pid, "Missing supervisor");
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = match rooms::home(Profile::read().home) {
                Some(s) => s.handle,
                None => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let r = info.rcMonitor;
            let width = r.right - r.left;
            let height = r.bottom - r.top;
            ensure!(width > 0 && height > 0);
            let class = w!("AetherDesktop");
            let instance = GetModuleHandleW(None)?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                w!("Aether Desktop"),
                WS_POPUP,
                r.left,
                r.top,
                width,
                height,
                None,
                None,
                instance,
                None,
            );
            ensure!(h.0 != 0);
            // Files that are let go here are kept in the tray.
            windows::Win32::UI::Shell::DragAcceptFiles(h, true);
            CURRENT.with(|s| s.replace(Some(Scene::new(bar, width, height))));
            if SetTimer(h, 3, 2000, None) == 0 {
                let _ = DestroyWindow(h);
                anyhow::bail!("Aether Recovery timer")
            }
            let task = taskbar::Taskbar::capture();
            CURRENT.with_borrow_mut(|s| {
                let s = s.as_mut().unwrap();
                (s.parent, s.taskbar) = (Some(pid), task);
                s.init_display(h);
                if let Some(g) = &mut s.gpu {
                    g.ignite();
                }
                s.claim_key(s.profile.key);
                s.watch = Some(rooms::Watch::start());
            });
            SetTimer(h, 1, vapor_ui::until_minute(), None);
            let _ = ShowWindow(h, SW_SHOW);
            rooms::reveal(h);
            if let Some(t) = task {
                t.set(false)
            }
            let reader = crate::reader::Reader::new(h, reach::NAME);
            Ok(Self(h, task, reader))
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        CURRENT.with_borrow_mut(|slot| {
            if let Some(scene) = slot {
                scene.claim_key(false);
                scene.gpu.take();
            }
        });
        unsafe {
            let _ = DestroyWindow(self.0);
        }
        if let Some(task) = self.1 {
            task.restore()
        }
        CURRENT.with(|s| s.replace(None));
    }
}
/// Whether nobody has seen this desktop yet.
pub(super) fn first() -> bool {
    Profile::first()
}
pub fn preview() -> Result<()> {
    use std::io::Write;
    // `--screen=3840x2160x192` is any other screen: its size and its dots per inch.
    let screen = std::env::args().find_map(|a| {
        let mut n = a.strip_prefix("--screen=")?.split('x');
        let mut next = || n.next()?.parse::<i32>().ok();
        Some((next()?, next()?, next()? as u32))
    });
    let usual = match std::env::args().any(|v| v == "--desktop-native-preview") {
        true => (1920, 1200, 120),
        false => (1280, 720, 96),
    };
    let (width, height, dpi) = screen.unwrap_or(usual);
    let mut layer = Layer::new(width, height)?;
    let mut scene = Scene::new(HWND(0), width, height);
    scene.scale = Scene::ui_scale(width, height, dpi);
    scene.profile.dock_only = std::env::args().any(|v| v == "--dock-only");
    scene.tasks(
        ["PowerShell", "Âm thanh", "Bản đồ ký tự"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| (arrange::Owner::demo(i), name.into(), i == 2))
            .collect(),
    );
    if let Some(root) = std::env::var_os("SystemRoot") {
        scene.icons = [
            r"System32\WindowsPowerShell\v1.0\powershell.exe",
            r"System32\sndvol.exe",
            r"System32\charmap.exe",
        ]
        .map(|p| portals::file_icon(&std::path::Path::new(&root).join(p)))
        .into();
    }
    scene.tint_tasks();
    if std::env::args().any(|v| v == "--weights") {
        // From light to heavy, over the pinned ones and the open windows.
        for (i, n) in [
            (4, 0.3),
            (5, 0.6),
            (8, 1.),
            (24, 0.45),
            (25, 0.75),
            (26, 1.),
        ] {
            scene.heavy[i] = n;
            scene.weight[i].value = n;
        }
    }
    scene.status = (Some(50), Some(82), 1);
    scene.load = [14, 47];
    scene.veiled = std::env::args().any(|v| v == "--veiled");
    if std::env::args().any(|v| v == "--code") {
        scene.flash = Some(("\u{e8d7}", "482 913".into(), true));
    }
    if std::env::args().any(|v| v.starts_with("--gone=")) {
        let words = crate::words::say("Hoàn tác").into_owned();
        scene.flash = Some(("\u{e7a7}", words, true));
    }
    scene.song = "Nocturne  ·  Studio".into();
    scene.progress = 57;
    scene.playing = true;
    scene.usage = [(Some(82), true), (Some(48), true)];
    if std::env::args().any(|v| v == "--running") {
        scene.focus = Some(1034);
    }
    if std::env::args().any(|v| v == "--empty") {
        scene.song.clear();
        scene.playing = false;
        scene.status.2 = 0;
    }
    scene.arrange();
    if !std::env::args().any(|v| v == "--rest") {
        let i = std::env::args()
            .find_map(|a| a.strip_prefix("--dock-slot=")?.parse::<usize>().ok())
            .filter(|&n| n < 9)
            .unwrap_or(1)
            + 2;
        scene.hot = Some(i);
        scene.lens = Some((scene.tiles[i].r.left + scene.tiles[i].r.right) / 2);
        for (j, tile) in scene
            .tiles
            .iter()
            .enumerate()
            .filter(|(n, _)| Scene::dock(*n))
        {
            scene.density[j].value = if scene.profile.magnify {
                dock::influence(scene.lens, tile.r)
            } else {
                u8::from(j == i) as f32
            };
        }
    }
    // An icon on its way to another place: which one, and how far it is.
    let carry = std::env::args().find_map(|a| {
        let (i, way) = a.strip_prefix("--carry=")?.split_once(':')?;
        Some((i.parse::<usize>().ok()?, way.parse::<f32>().ok()?))
    });
    if let Some((i, way)) = carry.filter(|c| c.0 < scene.deck.len().min(5)) {
        let from = scene.berth()[i];
        let (tile, to) = (LINKS + i, LINKS + i);
        scene.carry = Some(Carry {
            tile,
            from,
            way: 0.,
            to,
            live: false,
        });
        let y = scene.tiles[2].r.top as f32;
        scene.carry(from + way * scene.scale, y);
        for _ in 0..90 {
            let now = scene.last + Duration::from_millis(8);
            scene.advance_ink(HWND(0), now, now);
        }
    }
    // Panels over live smoke are part of the same picture.
    let live = !Scene::forced_static();
    let open = [
        ("--start-preview", 17),
        ("--tray-preview", 18),
        ("--today-preview", 20),
        ("--usage-preview", 22),
        ("--vitals-preview", 23),
        ("--island-preview", 24),
        ("--files-preview", 25),
        ("--menu-preview", 26),
        ("--keep-preview", 34),
        ("--desks-preview", 35),
    ]
    .into_iter()
    .find(|(flag, _)| std::env::args().any(|a| a == *flag))
    .map(|(_, kind)| (kind, portals::outline(kind, scene.anchor(kind), width, dpi)));
    if !live {
        scene.bake(HWND(0));
        scene.paint(layer.dc, true, true);
    } else {
        scene.misty = true;
        let volume = scene.offscreen(open.map(|(_, area)| area))?;
        unsafe {
            let _ = GdiFlush();
        }
        layer.output().copy_from_slice(&volume);
        if std::env::args().any(|a| a == "--beside") {
            // What the other screens show at the same moment.
            let picture = rooms::sample(&scene, [width, height])?;
            layer.output().copy_from_slice(&picture);
        } else {
            scene.paint(layer.dc, true, false);
            scene.tagged(layer.dc)?;
            scene.flown(layer.dc)?;
            scene.woven(layer.dc)?;
        }
    }
    if let Some((kind, area)) = open {
        portals::preview(
            layer.dc,
            kind,
            area,
            dpi,
            scene.profile.preset,
            live.then_some(&scene).and_then(Scene::studio),
        )
    }
    unsafe {
        let _ = GdiFlush();
    }
    for p in layer.output() {
        *p |= 0xff000000;
    }
    let pixels = layer.output();
    std::io::stdout().write_all(unsafe {
        std::slice::from_raw_parts(pixels.as_ptr().cast(), size_of_val(pixels))
    })?;
    Ok(())
}
