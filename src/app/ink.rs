//! What the pen draws with. All that an app shows is made of a few things: round
//! plates, thin edges, letters and small pictures, in greys. Windows would set a whole
//! graphics card of software to work for it, with a thread for each processor. This
//! does it on one, straight into the picture, and in a fraction of the time.
use super::*;
use std::{cell::RefCell, collections::HashMap, ffi::c_void, rc::Rc};
use windows::{
    Win32::Graphics::DirectWrite::*,
    core::{IUnknown, implement},
};

/// A round plate, in dots of the screen.
#[derive(Clone, Copy)]
struct Shape {
    l: f32,
    t: f32,
    r: f32,
    b: f32,
    round: f32,
}
impl Shape {
    fn grown(self, n: f32) -> Self {
        Self {
            l: self.l - n,
            t: self.t - n,
            r: self.r + n,
            b: self.b + n,
            round: if self.round > 0. {
                (self.round + n).max(0.)
            } else {
                0.
            },
        }
    }
    /// How much of the dot around this point lies in it.
    #[inline]
    fn cover(&self, x: f32, y: f32) -> f32 {
        if self.round > 0. {
            let dx = (self.l + self.round - x).max(x - self.r + self.round);
            let dy = (self.t + self.round - y).max(y - self.b + self.round);
            if dx > 0. && dy > 0. {
                return (self.round + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.);
            }
        }
        self.part(x, self.l, self.r) * self.part(y, self.t, self.b)
    }
    #[inline]
    fn part(&self, at: f32, from: f32, to: f32) -> f32 {
        ((at + 0.5).min(to) - (at - 0.5).max(from)).clamp(0., 1.)
    }
}
/// Grey that is multiplied by how much of it there is.
#[inline]
fn tone(v: f32, a: f32) -> u32 {
    let a = a.clamp(0., 1.);
    let (c, a) = ((v * a * 255. + 0.5) as u32, (a * 255. + 0.5) as u32);
    (a << 24) | (c.min(a) * 0x0001_0101)
}
#[inline]
fn over(under: u32, dot: u32) -> u32 {
    // 255 parts become 256, so that nothing is lost to a shift.
    let k = 256 - ((dot >> 24) + (dot >> 31));
    let rb = (((under & 0x00ff_00ff) * k + 0x0080_0080) >> 8) & 0x00ff_00ff;
    let ag = (((under >> 8) & 0x00ff_00ff) * k + 0x0080_0080) & 0xff00_ff00;
    dot + (rb | ag)
}
#[derive(Clone)]
enum Mark {
    /// Which font, which letter of it, how large, and where its foot stands.
    Letter(u32, u16, f32, [f32; 2]),
    Bar(Area),
}
/// Words that are ready to be drawn.
#[derive(Clone, Default)]
pub struct Words {
    marks: Vec<Mark>,
    pub size: [f32; 2],
}
struct Letter {
    /// Where its dots begin on the sheet, and where they stand beside its foot.
    from: usize,
    left: i32,
    top: i32,
    wide: usize,
    high: usize,
}
type Faces = Rc<RefCell<Vec<IDWriteFontFace>>>;
/// Listens while Windows says which letters stand where.
#[implement(IDWriteTextRenderer)]
struct Ear {
    marks: Rc<RefCell<Vec<Mark>>>,
    faces: Faces,
}
impl IDWritePixelSnapping_Impl for Ear {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> windows::core::Result<BOOL> {
        Ok(TRUE)
    }
    fn GetCurrentTransform(
        &self,
        _: *const c_void,
        to: *mut DWRITE_MATRIX,
    ) -> windows::core::Result<()> {
        unsafe {
            *to = DWRITE_MATRIX {
                m11: 1.,
                m22: 1.,
                ..Default::default()
            }
        };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const c_void) -> windows::core::Result<f32> {
        Ok(1.)
    }
}
impl IDWriteTextRenderer_Impl for Ear {
    fn DrawGlyphRun(
        &self,
        _: *const c_void,
        x: f32,
        y: f32,
        _: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        unsafe {
            let run = &*run;
            let n = run.glyphCount as usize;
            let Some(face) = run
                .fontFace
                .as_ref()
                .filter(|_| n > 0 && !run.glyphIndices.is_null())
            else {
                return Ok(());
            };
            let mut faces = self.faces.borrow_mut();
            let which = faces.iter().position(|f| f == face).unwrap_or_else(|| {
                faces.push(face.clone());
                faces.len() - 1
            });
            let all = std::slice::from_raw_parts(run.glyphIndices, n);
            let wide = (!run.glyphAdvances.is_null())
                .then(|| std::slice::from_raw_parts(run.glyphAdvances, n));
            let moved = (!run.glyphOffsets.is_null())
                .then(|| std::slice::from_raw_parts(run.glyphOffsets, n));
            // Some languages go the other way.
            let back = run.bidiLevel % 2 == 1;
            let mut at = x;
            let mut marks = self.marks.borrow_mut();
            for (i, letter) in all.iter().enumerate() {
                let step = wide.map_or(0., |w| w[i]);
                let off = moved.map_or(Default::default(), |m| m[i]);
                if back {
                    at -= step;
                }
                let side = if back {
                    -off.advanceOffset
                } else {
                    off.advanceOffset
                };
                marks.push(Mark::Letter(
                    which as u32,
                    *letter,
                    run.fontEmSize,
                    [at + side, y - off.ascenderOffset],
                ));
                if !back {
                    at += step;
                }
            }
        }
        Ok(())
    }
    fn DrawUnderline(
        &self,
        _: *const c_void,
        x: f32,
        y: f32,
        how: *const DWRITE_UNDERLINE,
        _: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        let how = unsafe { &*how };
        self.marks
            .borrow_mut()
            .push(Mark::Bar([x, y + how.offset, how.width, how.thickness]));
        Ok(())
    }
    fn DrawStrikethrough(
        &self,
        _: *const c_void,
        x: f32,
        y: f32,
        how: *const DWRITE_STRIKETHROUGH,
        _: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        let how = unsafe { &*how };
        self.marks
            .borrow_mut()
            .push(Mark::Bar([x, y + how.offset, how.width, how.thickness]));
        Ok(())
    }
    fn DrawInlineObject(
        &self,
        with: *const c_void,
        x: f32,
        y: f32,
        what: Option<&IDWriteInlineObject>,
        sideways: BOOL,
        back: BOOL,
        effect: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        // The dots at the end of what does not fit.
        let me: IDWriteTextRenderer = unsafe { self.cast()? };
        match what {
            Some(o) => unsafe { o.Draw(Some(with), &me, x, y, sideways, back, effect) },
            None => Ok(()),
        }
    }
}
pub struct Ink {
    pub dots: Vec<u32>,
    pub size: [usize; 2],
    pub scale: f32,
    /// Nothing is drawn outside: left, top, right and bottom.
    clip: [i32; 4],
    write: IDWriteFactory2,
    ear: IDWriteTextRenderer,
    marks: Rc<RefCell<Vec<Mark>>>,
    faces: Faces,
    /// Letters that have been drawn before: font, letter, size and quarter of a dot.
    letters: HashMap<(u32, u16, u32, u8), Letter>,
    sheet: Vec<u8>,
    /// White letters on black look thinner than they are, so their edges are made stronger.
    curve: [u8; 256],
}
impl Ink {
    pub fn new(write: &IDWriteFactory) -> Result<Self> {
        let (marks, faces): (Rc<RefCell<Vec<Mark>>>, Faces) = Default::default();
        let ear = Ear {
            marks: marks.clone(),
            faces: faces.clone(),
        };
        Ok(Self {
            dots: vec![],
            size: [0; 2],
            scale: 1.,
            clip: [0; 4],
            write: write.cast()?,
            ear: ear.into(),
            marks,
            faces,
            letters: HashMap::new(),
            sheet: vec![],
            curve: std::array::from_fn(|i| {
                let c = i as f32 / 255.;
                ((c + 0.72 * c * (1. - c)) * 255. + 0.5) as u8
            }),
        })
    }
    pub fn onto(&mut self, dots: Vec<u32>, size: [usize; 2], scale: f32) {
        debug_assert_eq!(dots.len(), size[0] * size[1]);
        if self.scale != scale {
            self.letters.clear();
            self.sheet.clear();
        }
        (self.dots, self.size, self.scale) = (dots, size, scale);
        self.clip(None);
    }
    pub fn clip(&mut self, to: Option<Area>) {
        let [w, h] = self.size.map(|n| n as i32);
        self.clip = match to {
            None => [0, 0, w, h],
            Some([x, y, cw, ch]) => {
                let s = self.scale;
                let edge = |v: f32, most: i32| ((v * s).round() as i32).clamp(0, most);
                [edge(x, w), edge(y, h), edge(x + cw, w), edge(y + ch, h)]
            }
        };
    }
    fn shape(&self, [x, y, w, h]: Area, r: f32) -> Shape {
        let s = self.scale;
        Shape {
            l: x * s,
            t: y * s,
            r: (x + w) * s,
            b: (y + h) * s,
            round: (r * s).min(w * s * 0.5).min(h * s * 0.5).max(0.),
        }
    }
    /// The rows and columns of it that can be seen.
    fn reach(&self, s: &Shape) -> Option<[usize; 4]> {
        let [l, t, r, b] = self.clip;
        let at = [
            (s.l.floor() as i32).max(l),
            (s.t.floor() as i32).max(t),
            (s.r.ceil() as i32).min(r),
            (s.b.ceil() as i32).min(b),
        ];
        (at[0] < at[2] && at[1] < at[3]).then(|| at.map(|n| n as usize))
    }
    pub fn fill(&mut self, at: Area, r: f32, v: f32, a: f32) {
        let s = self.shape(at, r);
        let Some([l, t, r, b]) = self.reach(&s) else {
            return;
        };
        // Between these columns nothing changes along a row.
        let from = ((s.l + s.round).ceil() as usize).clamp(l, r);
        let to = ((s.r - s.round).floor().max(0.) as usize).clamp(from, r);
        let w = self.size[0];
        for y in t..b {
            let line = &mut self.dots[y * w..][..w];
            let cy = y as f32 + 0.5;
            for x in (l..from).chain(to..r) {
                let c = s.cover(x as f32 + 0.5, cy);
                if c > 0. {
                    line[x] = over(line[x], tone(v, a * c));
                }
            }
            let dot = tone(v, a * s.part(cy, s.t, s.b));
            for px in &mut line[from..to] {
                *px = over(*px, dot);
            }
        }
    }
    /// A line around it, this many dots thick. `lit` says how bright it is at a place.
    pub fn line(&mut self, at: Area, r: f32, thick: f32, lit: impl Fn(f32, f32) -> f32) {
        let mid = self.shape(at, r);
        let (out, inn) = (mid.grown(thick * 0.5), mid.grown(-thick * 0.5));
        let Some([l, t, r, b]) = self.reach(&out) else {
            return;
        };
        let side = (out.round + thick).ceil() as usize + 1;
        let (left, right) = (
            (out.l.floor().max(0.) as usize + side).clamp(l, r),
            ((out.r.ceil() as i32 - side as i32).max(0) as usize).clamp(l, r),
        );
        let w = self.size[0];
        for y in t..b {
            let cy = y as f32 + 0.5;
            let line = &mut self.dots[y * w..][..w];
            let mut dot = |x: usize| {
                let cx = x as f32 + 0.5;
                let hole = if inn.r > inn.l && inn.b > inn.t {
                    inn.cover(cx, cy)
                } else {
                    0.
                };
                let c = (out.cover(cx, cy) - hole) * lit(cx, cy);
                if c > 0.002 {
                    line[x] = over(line[x], tone(1., c));
                }
            };
            // Rows in the middle have only their two ends.
            let whole = cy < out.t + thick + 1. || cy > out.b - thick - 1. || left >= right;
            if whole {
                (l..r).for_each(dot);
            } else {
                (l..left).chain(right..r).for_each(&mut dot);
            }
        }
    }
    /// The run of a value from left to right, with a veil under it, inside of a round plate.
    pub fn run(
        &mut self,
        points: &[[f32; 2]],
        low: f32,
        thick: f32,
        a: f32,
        (on, round): (Area, f32),
    ) {
        let s = self.scale;
        let on = self.shape(on, round);
        let points: Vec<[f32; 2]> = points.iter().map(|p| p.map(|v| v * s)).collect();
        let (low, half) = (low * s, thick * s * 0.5);
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let [cl, ct, cr, cb] = self.clip;
        let (from, to) = (
            ((first[0] - half).floor() as i32).max(cl),
            ((last[0] + half).ceil() as i32).min(cr),
        );
        let w = self.size[0];
        let mut n = 0;
        for x in from..to {
            let cx = x as f32 + 0.5;
            while n + 2 < points.len() && points[n + 1][0] < cx {
                n += 1;
            }
            // The pieces near this column: the one it is in, and one at each side.
            let near = &points[n.saturating_sub(1)..(n + 3).min(points.len())];
            let (p, q) = (points[n], points[(n + 1).min(points.len() - 1)]);
            let t = if q[0] > p[0] {
                ((cx - p[0]) / (q[0] - p[0])).clamp(0., 1.)
            } else {
                0.
            };
            let y = p[1] + (q[1] - p[1]) * t;
            let steep = if q[0] > p[0] {
                ((q[1] - p[1]) / (q[0] - p[0])).abs()
            } else {
                0.
            };
            let far = (half + 1.) * (1. + steep) + steep;
            let inside = cx > first[0] && cx < last[0];
            let (top, end) = (
                ((y - far).floor() as i32).max(ct),
                (if inside { low.ceil() } else { (y + far).ceil() } as i32).min(cb),
            );
            for row in top..end {
                let cy = row as f32 + 0.5;
                let mut c = 0f32;
                if (cy - y).abs() <= far {
                    for two in near.windows(2) {
                        let ([ax, ay], [bx, by]) = (two[0], two[1]);
                        let (dx, dy) = (bx - ax, by - ay);
                        let k = (((cx - ax) * dx + (cy - ay) * dy) / (dx * dx + dy * dy).max(1e-6))
                            .clamp(0., 1.);
                        let d = ((cx - ax - dx * k).powi(2) + (cy - ay - dy * k).powi(2)).sqrt();
                        c = c.max((half + 0.5 - d).clamp(0., 1.));
                    }
                }
                let veil = if inside {
                    (cy + 0.5 - y).clamp(0., 1.) * (low - cy + 0.5).clamp(0., 1.) * 0.14
                } else {
                    0.
                };
                let all = a * (veil + c - veil * c) * on.cover(cx, cy);
                if all > 0.002 {
                    let px = &mut self.dots[row as usize * w + x as usize];
                    *px = over(*px, tone(1., all));
                }
            }
        }
    }
    /// A picture that fills its place without being bent.
    pub fn image(&mut self, size: [u32; 2], from: &[u32], at: Area, r: f32, a: f32) {
        let s = self.shape(at, r);
        let Some([l, t, r, b]) = self.reach(&s) else {
            return;
        };
        let [pw, ph] = size.map(|n| n as usize);
        let k = ((s.r - s.l) / pw as f32).max((s.b - s.t) / ph as f32);
        let (dx, dy) = (
            s.l + (s.r - s.l - pw as f32 * k) * 0.5,
            s.t + (s.b - s.t - ph as f32 * k) * 0.5,
        );
        let place = |v: f32, most: usize| {
            let v = (v.max(0.) * 256.) as usize;
            let i = (v >> 8).min(most - 1);
            (i, (i + 1).min(most - 1), (v & 255) as u32)
        };
        let across: Vec<_> = (l..r)
            .map(|x| place((x as f32 + 0.5 - dx) / k - 0.5, pw))
            .collect();
        let w = self.size[0];
        for y in t..b {
            let cy = y as f32 + 0.5;
            let (up, low, ty) = place((cy - dy) / k - 0.5, ph);
            let (up, low) = (&from[up * pw..][..pw], &from[low * pw..][..pw]);
            for (px, (i, &(p, q, tx))) in self.dots[y * w + l..y * w + r]
                .iter_mut()
                .zip(across.iter().enumerate())
            {
                let c = s.cover((l + i) as f32 + 0.5, cy) * a;
                if c <= 0. {
                    continue;
                }
                let dot = shot::mix(
                    shot::mix(up[p], up[q], tx),
                    shot::mix(low[p], low[q], tx),
                    ty,
                );
                *px = over(
                    *px,
                    if c < 1. {
                        shot::mix(0, dot, (c * 256.) as u32)
                    } else {
                        dot
                    },
                );
            }
        }
    }
    /// Asks Windows which letters a text is made of, and where they stand.
    pub fn read(&self, layout: &IDWriteTextLayout) -> Words {
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = layout.GetMetrics(&mut m);
            let _ = layout.Draw(None, &self.ear, 0., 0.);
        }
        Words {
            marks: std::mem::take(&mut *self.marks.borrow_mut()),
            size: [m.widthIncludingTrailingWhitespace, m.height],
        }
    }
    pub fn write(&mut self, words: &Words, [x, y]: [f32; 2], a: f32) {
        let s = self.scale;
        for m in &words.marks {
            match *m {
                Mark::Bar([bx, by, w, h]) => {
                    self.fill([x + bx, y + by, w, h.max(1. / s)], 0., 1., a)
                }
                Mark::Letter(face, n, size, [lx, ly]) => {
                    // Along the line a letter may stand at every quarter of a dot, but all
                    // of them stand on the same row.
                    let at = ((x + lx) * s * 4.).round() as i32;
                    let foot = ((y + ly) * s).round() as i32;
                    self.letter(
                        (face, n, (size * s * 16.) as u32, (at & 3) as u8),
                        size * s,
                        [at >> 2, foot],
                        a,
                    );
                }
            }
        }
    }
    fn letter(&mut self, key: (u32, u16, u32, u8), size: f32, [x, foot]: [i32; 2], a: f32) {
        if !self.letters.contains_key(&key) {
            // Sizes come and go when a picture is made larger. A full sheet begins anew.
            if self.sheet.len() > 3 << 20 {
                self.letters.clear();
                self.sheet.clear();
            }
            let new = self.cut(key, size).unwrap_or(Letter {
                from: 0,
                left: 0,
                top: 0,
                wide: 0,
                high: 0,
            });
            self.letters.insert(key, new);
        }
        let g = &self.letters[&key];
        let [cl, ct, cr, cb] = self.clip;
        let (l, t) = (x + g.left, foot + g.top);
        let (x0, x1) = (l.max(cl), (l + g.wide as i32).min(cr));
        let (y0, y1) = (t.max(ct), (t + g.high as i32).min(cb));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.size[0];
        let part = (a.clamp(0., 1.) * 256.) as u32;
        for y in y0..y1 {
            let from = &self.sheet[g.from + (y - t) as usize * g.wide..]
                [(x0 - l) as usize..(x1 - l) as usize];
            let line = &mut self.dots[y as usize * w..][x0 as usize..x1 as usize];
            for (px, c) in line.iter_mut().zip(from) {
                if *c > 0 {
                    let v = (*c as u32 * part) >> 8;
                    *px = over(*px, v * 0x0101_0101);
                }
            }
        }
    }
    /// Draws a letter for the first time.
    fn cut(&mut self, (face, n, _, quarter): (u32, u16, u32, u8), size: f32) -> Option<Letter> {
        let face = self.faces.borrow().get(face as usize)?.clone();
        let step = 0f32;
        let run = DWRITE_GLYPH_RUN {
            fontFace: std::mem::ManuallyDrop::new(Some(face)),
            fontEmSize: size,
            glyphCount: 1,
            glyphIndices: &n,
            glyphAdvances: &step,
            glyphOffsets: std::ptr::null(),
            isSideways: FALSE,
            bidiLevel: 0,
        };
        let done = (|| unsafe {
            let how = self
                .write
                .CreateGlyphRunAnalysis2(
                    &run,
                    None,
                    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                    DWRITE_MEASURING_MODE_NATURAL,
                    DWRITE_GRID_FIT_MODE_DEFAULT,
                    DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                    quarter as f32 * 0.25,
                    0.,
                )
                .ok()?;
            let r = how.GetAlphaTextureBounds(DWRITE_TEXTURE_ALIASED_1x1).ok()?;
            let (wide, high) = (
                (r.right - r.left).max(0) as usize,
                (r.bottom - r.top).max(0) as usize,
            );
            let from = self.sheet.len();
            self.sheet.resize(from + wide * high, 0);
            if wide * high > 0 {
                how.CreateAlphaTexture(DWRITE_TEXTURE_ALIASED_1x1, &r, &mut self.sheet[from..])
                    .ok()?;
            }
            for c in &mut self.sheet[from..] {
                *c = self.curve[*c as usize];
            }
            Some(Letter {
                from,
                left: r.left,
                top: r.top,
                wide,
                high,
            })
        })();
        drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
        done
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ink(w: usize, h: usize, scale: f32) -> Ink {
        let write: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap() };
        let mut i = Ink::new(&write).unwrap();
        i.onto(vec![0xff00_0000; w * h], [w, h], scale);
        i
    }
    fn sum(i: &Ink) -> f32 {
        i.dots.iter().map(|d| (d & 255) as f32 / 255.).sum()
    }
    #[test]
    fn a_plate_is_as_large_as_it_says() {
        for (at, r) in [
            ([3.3, 4.1, 20.4, 11.7], 0.),
            ([3.3, 4.1, 20.4, 11.7], 5.),
            ([2., 2., 30., 30.], 15.),
            ([5.2, 5.3, 1.3, 20.], 0.),
        ] {
            let mut i = ink(40, 40, 1.);
            i.fill(at, r, 1., 1.);
            let real = at[2] * at[3] - (4. - std::f32::consts::PI) * r * r;
            assert!(
                (sum(&i) - real).abs() < real * 0.02 + 0.3,
                "{at:?} {r}: {} for {real}",
                sum(&i)
            );
            // The line around it, one dot thick.
            let mut i = ink(40, 40, 1.);
            i.line(at, r, 1., |_, _| 1.);
            let round = 2. * (at[2] + at[3]) - (8. - 2. * std::f32::consts::PI) * r;
            assert!(
                (sum(&i) - round).abs() < round * 0.06 + 0.3,
                "{at:?} {r}: {} for {round}",
                sum(&i)
            );
        }
        // Half of it over half of it, and nothing outside the frame that is set.
        let mut i = ink(20, 20, 2.);
        i.clip(Some([2., 2., 4., 4.]));
        i.fill([0., 0., 10., 10.], 0., 1., 0.5);
        i.fill([0., 0., 10., 10.], 0., 0., 0.5);
        let [a, b] = [i.dots[4 * 20 + 4], i.dots[3 * 20 + 4]];
        assert!(
            (62..67).contains(&(a & 255)) && a >> 24 == 255 && b == 0xff00_0000,
            "{a:x} {b:x}"
        );
        assert_eq!(
            over(0, 0x8040_4040),
            0x8040_4040,
            "what is clear stays clear"
        );
        assert_eq!(over(0xff12_3456, 0xffab_cdef), 0xffab_cdef);
    }
    #[test]
    fn letters_and_lines_are_there() {
        let mut p = Pen::new(1.).unwrap();
        p.size = [300., 60.];
        p.onto(vec![0xff00_0000; 300 * 60], [300, 60], 1.);
        p.begin();
        p.raw(
            "Khói qua mặt hồ",
            [10., 10., 200., 40.],
            Face::Text,
            14.,
            1.,
            Side::Left,
        );
        let one = sum(p.ink_now());
        p.raw(
            "Một cái tên quá dài để đứng vừa ở đây",
            [210., 10., 60., 40.],
            Face::Text,
            14.,
            1.,
            Side::Left,
        );
        let two = sum(p.ink_now());
        assert!(one > 120. && two > one + 40., "{one} {two}");
        // Nothing of it goes over the end of its place.
        assert!((0..60).all(|y| (274..300).all(|x| p.ink_now().dots[y * 300 + x] == 0xff00_0000)));
        p.graph(
            [0., 0., 300., 60.],
            &[0., 1., 0.2, 0.9],
            4,
            1.,
            ([0., 0., 300., 60.], 0.),
        );
        assert!(sum(p.ink_now()) > two + 300.);
    }
}
