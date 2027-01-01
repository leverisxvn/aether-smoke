//! The pen of the apps. Everything is measured in units that are as large on every
//! screen. What it draws it also remembers as a spot when it can be pressed: a hand,
//! the keyboard and a screen reader all work from that one list.
use super::*;
use ink::{Ink, Words};
use std::collections::HashMap;
use windows::Win32::Graphics::DirectWrite::*;

pub type Id = u64;
pub type Area = [f32; 4];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Switch(bool),
    Choice(bool),
    Slider(u8),
    Field,
    Row,
    /// It cannot be pressed, only read.
    Text,
    /// Pressed with the mouse only: a list to scroll, a bar to pull.
    Ground,
}
#[derive(Clone, Debug)]
pub struct Spot {
    pub id: Id,
    pub at: Area,
    pub kind: Kind,
    pub name: String,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Text,
    Bold,
    Head,
    Glyph,
    Mono,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}
/// A picture that the pen can draw, kept as the plain dots it is made of.
pub struct Picture {
    pub size: [u32; 2],
    pub dots: Vec<u32>,
}
impl Picture {
    pub fn new(size: [u32; 2], dots: Vec<u32>) -> Self {
        Self { size, dots }
    }
}
struct Cut {
    words: std::rc::Rc<Words>,
    used: u32,
}
pub struct Pen {
    pub scale: f32,
    /// The window in units.
    pub size: [f32; 2],
    pub hand: Option<[f32; 2]>,
    /// The spot under the hand, the one that is held, and the one the keys are on.
    pub hot: Option<Id>,
    pub held: Option<Id>,
    pub focus: Option<Id>,
    pub spots: Vec<Spot>,
    pub write: IDWriteFactory,
    ink: Ink,
    formats: HashMap<(Face, u32), IDWriteTextFormat>,
    cuts: HashMap<u64, Cut>,
    turn: u32,
    names: [Vec<u16>; 3],
    clips: Vec<Area>,
}
pub fn inside([x, y, w, h]: Area, [px, py]: [f32; 2]) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// The strong and the quiet white of text. On this black both can be read.
pub const LOUD: f32 = 0.94;
pub const CALM: f32 = 0.66;
pub const FAINT: f32 = 0.42;
impl Pen {
    pub fn new(scale: f32) -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut all = None;
            write.GetSystemFontCollection(&mut all, false)?;
            let there = |name: &str| {
                let (mut i, mut yes) = (0, BOOL(0));
                let name = wide(name);
                all.as_ref().is_some_and(|c: &IDWriteFontCollection| {
                    c.FindFamilyName(PCWSTR(name.as_ptr()), &mut i, &mut yes)
                        .is_ok()
                        && yes.as_bool()
                })
            };
            let pick = |list: [&str; 2]| wide(if there(list[0]) { list[0] } else { list[1] });
            Ok(Self {
                scale,
                size: [0.; 2],
                hand: None,
                hot: None,
                held: None,
                focus: None,
                spots: vec![],
                ink: Ink::new(&write)?,
                formats: HashMap::new(),
                cuts: HashMap::new(),
                turn: 0,
                names: [
                    pick(["Segoe UI Variable", "Segoe UI"]),
                    pick(["Segoe Fluent Icons", "Segoe MDL2 Assets"]),
                    pick(["Cascadia Mono", "Consolas"]),
                ],
                clips: vec![],
                write,
            })
        }
    }
    /// From now on it draws on these dots, until they are taken back.
    pub fn onto(&mut self, dots: Vec<u32>, size: [usize; 2], scale: f32) {
        self.scale = scale;
        self.ink.onto(dots, size, scale);
    }
    #[cfg(test)]
    pub fn ink_now(&self) -> &Ink {
        &self.ink
    }
    pub fn begin(&mut self) {
        self.spots.clear();
        self.clips.clear();
        self.turn += 1;
    }
    pub fn end(&mut self) -> Vec<u32> {
        while !self.clips.is_empty() {
            self.unclip();
        }
        // Words that have not been seen for a while are set anew when they come again.
        if self.cuts.len() > 700 {
            let turn = self.turn;
            self.cuts.retain(|_, c| turn - c.used < 90);
        }
        std::mem::take(&mut self.ink.dots)
    }
    fn format(&mut self, face: Face, size: f32) -> Option<IDWriteTextFormat> {
        let key = (face, (size * 8.) as u32);
        if let Some(f) = self.formats.get(&key) {
            return Some(f.clone());
        }
        let (name, weight) = match face {
            Face::Text => (0, DWRITE_FONT_WEIGHT_NORMAL),
            Face::Bold => (0, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Face::Head => (0, DWRITE_FONT_WEIGHT_LIGHT),
            Face::Glyph => (1, DWRITE_FONT_WEIGHT_NORMAL),
            Face::Mono => (2, DWRITE_FONT_WEIGHT_NORMAL),
        };
        let f = unsafe {
            let f = self
                .write
                .CreateTextFormat(
                    PCWSTR(self.names[name].as_ptr()),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("vi-VN"),
                )
                .ok()?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        self.formats.insert(key, f.clone());
        Some(f)
    }
    /// Words set for a width, kept for the next time.
    fn cut(
        &mut self,
        s: &str,
        face: Face,
        size: f32,
        w: f32,
        wrap: bool,
    ) -> Option<std::rc::Rc<Words>> {
        use std::hash::{Hash, Hasher};
        let mut key = std::collections::hash_map::DefaultHasher::new();
        (s, face, (size * 8.) as u32, (w * 4.) as i32, wrap).hash(&mut key);
        let key = key.finish();
        let turn = self.turn;
        if let Some(c) = self.cuts.get_mut(&key) {
            c.used = turn;
            return Some(c.words.clone());
        }
        let format = self.format(face, size)?;
        let text: Vec<u16> = s.encode_utf16().collect();
        let layout = unsafe {
            let l = self
                .write
                .CreateTextLayout(&text, &format, w.max(1.), 4000.)
                .ok()?;
            if wrap {
                let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK);
            } else {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                if let Ok(sign) = self.write.CreateEllipsisTrimmingSign(&format) {
                    let _ = l.SetTrimming(&trim, &sign);
                }
            }
            l
        };
        let words = std::rc::Rc::new(self.ink.read(&layout));
        self.cuts.insert(
            key,
            Cut {
                words: words.clone(),
                used: turn,
            },
        );
        Some(words)
    }
    pub fn width(&mut self, s: &str, face: Face, size: f32) -> f32 {
        self.cut(s, face, size, 4000., false)
            .map_or(0., |l| l.size[0])
    }
    /// One line, in the middle of its height. What does not fit ends in dots.
    pub fn text(&mut self, s: &str, at: Area, face: Face, size: f32, a: f32, side: Side) {
        if s.is_empty() || !self.seen(at) {
            return;
        }
        let words = crate::words::say(s).into_owned();
        self.raw(&words, at, face, size, a, side);
    }
    /// The same for what people and other programs have named: it is never translated.
    pub fn raw(&mut self, s: &str, at: Area, face: Face, size: f32, a: f32, side: Side) {
        if s.is_empty() || !self.seen(at) {
            return;
        }
        let Some(l) = self.cut(s, face, size, at[2], false) else {
            return;
        };
        let [w, h] = l.size;
        let x = match side {
            Side::Left => at[0],
            Side::Middle => at[0] + (at[2] - w) * 0.5,
            Side::Right => at[0] + at[2] - w,
        };
        self.ink.write(&l, [x, at[1] + (at[3] - h) * 0.5], a);
    }
    /// Several lines. Tells how high they are.
    pub fn block(&mut self, s: &str, [x, y, w]: [f32; 3], face: Face, size: f32, a: f32) -> f32 {
        let words = crate::words::say(s).into_owned();
        let Some(l) = self.cut(&words, face, size, w, true) else {
            return 0.;
        };
        self.ink.write(&l, [x, y], a);
        l.size[1]
    }
    /// What stands in a layout, to be drawn with `lay`.
    pub fn read(&self, layout: &IDWriteTextLayout) -> Words {
        self.ink.read(layout)
    }
    pub fn lay(&mut self, words: &Words, at: [f32; 2], a: f32) {
        self.ink.write(words, at, a);
    }
    /// A layout that belongs to who asks: the lines of a paper.
    pub fn layout(
        &mut self,
        s: &[u16],
        face: Face,
        size: f32,
        w: Option<f32>,
    ) -> Option<IDWriteTextLayout> {
        let format = self.format(face, size)?;
        unsafe {
            let l = self
                .write
                .CreateTextLayout(s, &format, w.unwrap_or(100_000.), 100_000.)
                .ok()?;
            if w.is_some() {
                let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK);
            }
            let _ = l.SetIncrementalTabStop(size * 2.4);
            Some(l)
        }
    }
    pub fn icon(&mut self, glyph: &str, at: Area, size: f32, a: f32) {
        self.raw(glyph, at, Face::Glyph, size, a, Side::Middle);
    }
    fn seen(&self, at: Area) -> bool {
        let [x, y, w, h] =
            self.clips
                .last()
                .copied()
                .unwrap_or([0., 0., self.size[0], self.size[1]]);
        at[0] < x + w && at[1] < y + h && at[0] + at[2] > x && at[1] + at[3] > y
    }
    /// `v` is the grey, `a` how much of it.
    pub fn fill(&mut self, at: Area, r: f32, v: f32, a: f32) {
        self.ink.fill(at, r, v, a);
    }
    pub fn edge(&mut self, [x, y, w, h]: Area, r: f32, a: f32) {
        // On whole dots, and one of them thick: the thinnest line there is.
        let s = self.scale;
        let [l, t, r_, b] = [x, y, x + w, y + h].map(|v| (v * s).round() / s);
        let n = 0.5 / s;
        self.ink.line(
            [l + n, t + n, r_ - l - 2. * n, b - t - 2. * n],
            r - n,
            1.,
            |_, _| a,
        );
    }
    /// The light at an edge, only where the hand is near.
    pub fn rim(&mut self, [x, y, w, h]: Area, r: f32, a: f32) {
        const FAR: f32 = 170.;
        let Some([hx, hy]) = self.hand else { return };
        let far = (x - hx).max(hx - x - w).max(y - hy).max(hy - y - h);
        if far >= FAR {
            return;
        }
        let s = self.scale;
        let n = 0.6 / s;
        let (mx, my, reach) = (hx * s, hy * s, 1. / (FAR * s));
        self.ink.line(
            [x + n, y + n, w - 2. * n, h - 2. * n],
            r - n,
            1.2,
            |px, py| {
                let d = ((px - mx).powi(2) + (py - my).powi(2)).sqrt() * reach;
                // Bright near the hand, and a long quiet end.
                a * if d < 0.35 {
                    1. - d / 0.35 * 0.58
                } else {
                    (0.42 * (1. - d) / 0.65).max(0.)
                }
            },
        );
    }
    /// A plate of thin ice: what buttons, fields and cards are made of.
    pub fn plate(&mut self, at: Area, r: f32, a: f32) {
        if !self.seen(at) {
            return;
        }
        self.fill(at, r, 1., a);
        self.edge(at, r, a * 0.8 + 0.02);
        self.rim(at, r, 0.75);
    }
    pub fn dot(&mut self, [x, y]: [f32; 2], r: f32, v: f32, a: f32) {
        self.ink.fill([x - r, y - r, 2. * r, 2. * r], r, v, a);
    }
    /// The run of a value: 0 to 1 for each step, the newest at the right. It stays inside of
    /// the plate `on`, which has round corners.
    pub fn graph(
        &mut self,
        [x, y, w, h]: Area,
        values: &[f32],
        most: usize,
        a: f32,
        on: (Area, f32),
    ) {
        if values.len() < 2 {
            return;
        }
        let step = w / (most - 1) as f32;
        let left = x + w - (values.len() - 1) as f32 * step;
        let points: Vec<_> = (values.iter().enumerate())
            .map(|(i, v)| [left + i as f32 * step, y + h - v.clamp(0., 1.) * h])
            .collect();
        self.ink.run(&points, y + h, 1.3, a, on);
    }
    pub fn clip(&mut self, at: Area) {
        // Never more than what is open already.
        let at = self.clips.last().map_or(at, |[x, y, w, h]| {
            let (l, t) = (at[0].max(*x), at[1].max(*y));
            let (r, b) = ((at[0] + at[2]).min(x + w), (at[1] + at[3]).min(y + h));
            [l, t, (r - l).max(0.), (b - t).max(0.)]
        });
        self.clips.push(at);
        self.ink.clip(Some(at));
    }
    pub fn unclip(&mut self) {
        self.clips.pop();
        self.ink.clip(self.clips.last().copied());
    }
    /// A picture with round corners, filling its place without being bent.
    pub fn image(&mut self, p: &Picture, at: Area, r: f32, a: f32) {
        if self.seen(at) && !p.size.contains(&0) {
            self.ink.image(p.size, &p.dots, at, r, a);
        }
    }
    pub fn spot(&mut self, id: Id, at: Area, kind: Kind, name: &str) {
        // Only the part of it that is seen.
        let [x, y, w, h] =
            self.clips
                .last()
                .copied()
                .unwrap_or([0., 0., self.size[0], self.size[1]]);
        let (l, t) = (at[0].max(x), at[1].max(y));
        let (r, b) = ((at[0] + at[2]).min(x + w), (at[1] + at[3]).min(y + h));
        if r > l && b > t {
            self.spots.push(Spot {
                id,
                at: [l, t, r - l, b - t],
                kind,
                name: name.into(),
            });
        }
    }
    pub fn under(&self, at: [f32; 2]) -> Option<&Spot> {
        self.spots
            .iter()
            .rev()
            .find(|s| s.kind != Kind::Text && inside(s.at, at))
    }
    pub fn ring(&mut self, id: Id, at: Area, r: f32) {
        if self.focus == Some(id) {
            self.edge(
                [at[0] - 2., at[1] - 2., at[2] + 4., at[3] + 4.],
                r + 2.,
                0.85,
            );
        }
    }
    /// A button that is only a sign. Its name is said by a reader and shown as a tip.
    pub fn button(&mut self, id: Id, at: Area, glyph: &str, name: &str, on: bool) {
        let hot = self.hot == Some(id);
        let held = self.held == Some(id);
        let a = if held {
            0.16
        } else if on {
            0.13
        } else if hot {
            0.09
        } else {
            0.
        };
        if a > 0. {
            self.plate(at, 10., a);
        }
        let size = (at[3] * 0.44).min(17.);
        self.icon(glyph, at, size, if on || hot { LOUD } else { CALM });
        self.ring(id, at, 10.);
        self.spot(
            id,
            at,
            if on { Kind::Switch(true) } else { Kind::Button },
            name,
        );
    }
    /// As wide as a button with these words has to be, whatever the language.
    pub fn fits(&mut self, glyph: &str, words: &str) -> f32 {
        let words = crate::words::say(words).into_owned();
        let more = if glyph.is_empty() { 26. } else { 50. };
        self.width(&words, Face::Text, 13.).ceil() + more
    }
    /// A button with words.
    pub fn pill(&mut self, id: Id, at: Area, glyph: &str, words: &str, on: bool) {
        let hot = self.hot == Some(id);
        let a = if self.held == Some(id) {
            0.2
        } else if on {
            0.15
        } else if hot {
            0.11
        } else {
            0.06
        };
        self.plate(at, 10., a);
        let bright = if on || hot { LOUD } else { 0.8 };
        let mut x = at[0] + 12.;
        if !glyph.is_empty() {
            self.icon(glyph, [x, at[1], 16., at[3]], 14., bright);
            x += 24.;
        }
        let side = if glyph.is_empty() {
            Side::Middle
        } else {
            Side::Left
        };
        self.text(
            words,
            [x, at[1], at[0] + at[2] - x - 12., at[3]],
            Face::Text,
            13.,
            bright,
            side,
        );
        self.ring(id, at, 10.);
        self.spot(
            id,
            at,
            if on { Kind::Choice(true) } else { Kind::Button },
            words,
        );
    }
    /// A value from 0 to 1 on a bar that can be pulled.
    pub fn slider(&mut self, id: Id, at: Area, value: f32, name: &str) {
        let hot = self.hot == Some(id) || self.held == Some(id);
        let (mid, thick) = (at[1] + at[3] * 0.5, if hot { 5. } else { 3.5 });
        let bar = [at[0], mid - thick * 0.5, at[2], thick];
        self.fill(bar, thick * 0.5, 1., 0.16);
        let w = at[2] * value.clamp(0., 1.);
        self.fill([bar[0], bar[1], w.max(thick), thick], thick * 0.5, 1., 0.9);
        if hot {
            self.dot([at[0] + w, mid], 7., 1., 1.);
        }
        self.ring(id, at, 6.);
        self.spot(id, at, Kind::Slider((value * 100.) as u8), name);
    }
    /// A line one writes in.
    pub fn field(&mut self, id: Id, at: Area, glyph: &str, field: &Field, hint: &str, blink: bool) {
        let on = self.focus == Some(id);
        self.plate(at, 10., if on { 0.1 } else { 0.05 });
        let mut x = at[0] + 12.;
        if !glyph.is_empty() {
            self.icon(glyph, [x, at[1], 16., at[3]], 13., CALM);
            x += 24.;
        }
        let place = [x, at[1], at[0] + at[2] - x - 10., at[3]];
        if field.text.is_empty() {
            self.text(hint, place, Face::Text, 13., FAINT + 0.12, Side::Left);
        }
        let before = self.width(&field.text[..field.caret], Face::Text, 13.);
        let mark = self.width(&field.text[..field.anchor], Face::Text, 13.);
        // The caret is always in sight.
        let slip = (before - place[2] + 4.).max(0.);
        self.clip(place);
        if on && mark != before {
            let (l, r) = (mark.min(before), mark.max(before));
            self.fill([x - slip + l, at[1] + 7., r - l, at[3] - 14.], 3., 1., 0.24);
        }
        let all = field.text.clone();
        self.raw(
            &all,
            [x - slip, at[1], 4000., at[3]],
            Face::Text,
            13.,
            LOUD,
            Side::Left,
        );
        if on && blink {
            self.fill(
                [x - slip + before, at[1] + 8., 1.3, at[3] - 16.],
                0.,
                1.,
                0.95,
            );
        }
        self.unclip();
        self.spot(id, at, Kind::Field, hint);
    }
}
/// One line of writing with a caret, and the keys that work in it.
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub text: String,
    pub caret: usize,
    pub anchor: usize,
}
impl Field {
    pub fn with(text: &str) -> Self {
        Self {
            text: text.into(),
            caret: text.len(),
            anchor: 0,
        }
    }
    pub fn chosen(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
    pub fn put(&mut self, s: &str) {
        let clean: String = s.chars().filter(|c| !c.is_control()).collect();
        let r = self.chosen();
        self.text.replace_range(r.clone(), &clean);
        self.caret = r.start + clean.len();
        self.anchor = self.caret;
    }
    fn back(&self, whole: bool) -> usize {
        let mut it = self.text[..self.caret].char_indices().rev();
        if !whole {
            return it.next().map_or(0, |c| c.0);
        }
        let mut last = self.caret;
        let mut word = false;
        for (i, c) in it {
            if c.is_alphanumeric() {
                word = true;
            } else if word {
                break;
            }
            last = i;
        }
        last
    }
    fn next(&self, whole: bool) -> usize {
        let rest = &self.text[self.caret..];
        let mut word = false;
        for (i, c) in rest.char_indices().skip(usize::from(!whole)) {
            if !whole {
                return self.caret + i;
            }
            if c.is_alphanumeric() {
                word = true;
            } else if word {
                return self.caret + i;
            }
        }
        self.text.len()
    }
    /// True when the key was for it.
    pub fn key(&mut self, k: &Key) -> bool {
        let go = |s: &mut Self, to: usize| {
            s.caret = to;
            if !k.shift {
                s.anchor = to;
            }
        };
        match k.code {
            0x25 => go(self, self.back(k.ctrl)),
            0x27 => go(self, self.next(k.ctrl)),
            0x24 => go(self, 0),
            0x23 => go(self, self.text.len()),
            0x08 | 0x2e => {
                if self.chosen().is_empty() {
                    self.anchor = if k.code == 8 {
                        self.back(k.ctrl)
                    } else {
                        self.next(k.ctrl)
                    };
                }
                self.put("");
            }
            0x41 if k.ctrl => (self.anchor, self.caret) = (0, self.text.len()),
            0x43 | 0x58 if k.ctrl => {
                let r = self.chosen();
                if !r.is_empty() {
                    clip::put(&self.text[r]);
                    if k.code == 0x58 {
                        self.put("");
                    }
                }
            }
            0x56 if k.ctrl => self.put(&clip::text().unwrap_or_default()),
            _ => return false,
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(code: u16, ctrl: bool, shift: bool) -> Key {
        Key {
            code,
            ctrl,
            shift,
            alt: false,
        }
    }
    #[test]
    fn a_line_is_written_and_taken_back() {
        let mut f = Field::with("Bản thảo cuối.txt");
        f.anchor = f.caret;
        f.key(&key(0x25, true, false));
        assert_eq!(&f.text[f.caret..], "txt");
        f.key(&key(8, true, false));
        assert_eq!(f.text, "Bản thảo txt");
        f.key(&key(0x24, false, true));
        f.put("ơ");
        assert_eq!(f.text, "ơtxt");
        f.key(&key(0x24, false, false));
        f.key(&key(0x2e, false, false));
        assert_eq!(f.text, "txt");
        f.put("a\nb");
        assert_eq!(f.text, "abtxt", "a line stays one line");
    }
}
