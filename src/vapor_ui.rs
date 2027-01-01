//! What the desktop tells the smoke: where to be dense, when to move, how
//! loud the music is. The renderer knows nothing about tiles or profiles.
use super::*;
use material::{Ghost, Offscreen, Plate, Tip, Vapor};
use windows::Win32::Media::Audio::{Endpoints::*, *};
use windows::core::PCWSTR;

/// Seconds between a click on the dock and the icon at rest again.
pub(super) const HOP: f32 = 0.62;
/// Room around the digits for the vapour that leaves them.
const STEAM: i32 = 22;
/// Depth of the cold smoke that lies along the bottom of the screen.
pub(super) const FLOOR: f32 = 146.;
/// The same depth, by how much of the memory is in use, from 0 to 1000. Half full
/// is what the scenes were drawn for.
pub(super) fn depth(wet: u32) -> f32 {
    FLOOR * (0.70 + 0.60 * wet.min(1000) as f32 / 1000.)
}
/// How far the pool draws back when so much of the memory is given back at once.
pub(super) fn relief(fell: u32) -> f32 {
    if fell < 12 {
        0.
    } else {
        (fell as f32 / 1000. * 5.5).min(0.42)
    }
}
/// How strongly the smoke rises from the icon under the hand.
const BREATH: f32 = 36.;
/// The one corner of the shell, in layout units. Whatever lies inside a panel
/// is rounded less, see `boards.rs`.
pub(in super::super) const CURVE: f32 = 20.;

/// The optical sizes of the Windows 11 face, or the face every system has.
pub(in super::super) fn face() -> PCWSTR {
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let modern = *FOUND.get_or_init(|| installed(w!("Segoe UI Variable Text")));
    if modern {
        w!("Segoe UI Variable Text")
    } else {
        w!("Segoe UI")
    }
}
pub(in super::super) fn display_face() -> PCWSTR {
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *FOUND.get_or_init(|| installed(w!("Segoe UI Variable Display"))) {
        w!("Segoe UI Variable Display")
    } else {
        w!("Segoe UI")
    }
}
fn font(name: PCWSTR, pixels: i32, weight: i32) -> HFONT {
    unsafe { CreateFontW(-pixels, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, name) }
}
fn installed(name: PCWSTR) -> bool {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let font = font(name, 32, 400);
        let old = SelectObject(dc, font);
        let mut actual = [0u16; 64];
        let n = GetTextFaceW(dc, Some(&mut actual)).max(0) as usize;
        SelectObject(dc, old);
        let _ = DeleteObject(font);
        let _ = DeleteDC(dc);
        let actual = actual.split(|c| *c == 0).next().unwrap_or(&[]);
        n > 0 && actual == name.as_wide()
    }
}
/// The memory gauge wants a look every ten seconds, the clock at the minute.
pub(super) fn until_minute() -> u32 {
    let t = unsafe { GetLocalTime() };
    let left = 60_000 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32).min(59_999);
    (left + 15).min(10_000)
}

/// The clock as a density mask, and the one it replaces.
#[derive(Default)]
pub(super) struct Digits {
    text: String,
    area: RECT,
    mask: Vec<[u8; 2]>,
}
fn soften(mask: &mut [u8], w: usize, h: usize, radius: usize) {
    let mut line = vec![0u8; w.max(h)];
    let span = 2 * radius as u32 + 1;
    let mut pass = |start: usize, step: usize, n: usize| {
        for (i, v) in line[..n].iter_mut().enumerate() {
            *v = mask[start + i * step];
        }
        let mut sum: u32 = line[..=radius.min(n - 1)].iter().map(|v| *v as u32).sum();
        for i in 0..n {
            mask[start + i * step] = (sum / span) as u8;
            sum += line[..n].get(i + radius + 1).map_or(0, |v| *v as u32);
            if i >= radius {
                sum -= line[i - radius] as u32;
            }
        }
    };
    // Three box filters are a close and very cheap Gaussian.
    for _ in 0..3 {
        for y in 0..h {
            pass(y * w, 1, w);
        }
        for x in 0..w {
            pass(x, w, h);
        }
    }
}
fn engrave(text: &str, w: i32, h: i32, pixels: i32, spread: usize) -> Result<Vec<[u8; 2]>> {
    let mut dib = Layer::new(2 * w, 2 * h)?;
    dib.output().fill(0);
    unsafe {
        let _ = SetBkMode(dib.dc, TRANSPARENT);
        let _ = SetTextColor(dib.dc, COLORREF(0xffffff));
        let font = font(display_face(), pixels * 2, 600);
        let old = SelectObject(dib.dc, font);
        // Large digits stand closer together, or they fall apart.
        SetTextCharacterExtra(dib.dc, -(pixels * 2 * 26 / 1000));
        DrawTextW(
            dib.dc,
            &mut text.encode_utf16().collect::<Vec<_>>(),
            &mut RECT {
                left: 0,
                top: 0,
                right: 2 * w,
                bottom: 2 * h,
            },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dib.dc, old);
        let _ = DeleteObject(font);
        let _ = GdiFlush();
    }
    let (w, h) = (w as usize, h as usize);
    let src = dib.output();
    let green = |x: usize, y: usize| src[y * 2 * w + x] >> 8 & 255;
    let sharp: Vec<u8> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w * 2, i / w * 2);
            ((green(x, y) + green(x + 1, y) + green(x, y + 1) + green(x + 1, y + 1) + 2) / 4) as u8
        })
        .collect();
    let mut wide = sharp.clone();
    soften(&mut wide, w, h, spread.max(1));
    Ok(sharp.into_iter().zip(wide).map(|(a, b)| [a, b]).collect())
}
fn weave(old: &[[u8; 2]], new: &[[u8; 2]]) -> Vec<u32> {
    old.iter()
        .zip(new)
        .map(|(a, b)| u32::from_le_bytes([a[0], b[0], a[1], b[1]]))
        .collect()
}

/// Puts light and smoke over a picture the way the compositor does it. GDI cannot:
/// where something glows more than it covers, its sums run over.
pub(in super::super) fn lay(dc: HDC, [x, y, w, h]: [i32; 4], picture: &[u32]) -> Result<()> {
    let mut under = Layer::new(w, h)?;
    unsafe {
        BitBlt(under.dc, 0, 0, w, h, dc, x, y, SRCCOPY)?;
        let _ = GdiFlush();
    }
    for (below, top) in under.output().iter_mut().zip(picture) {
        let rest = 255 - (top >> 24);
        *below = [0, 8, 16].iter().fold(0xff000000, |sum, at| {
            let old = (*below >> at & 255) * rest;
            sum | ((top >> at & 255) + (old + 127) / 255).min(255) << at
        });
    }
    unsafe { BitBlt(dc, x, y, w, h, under.dc, 0, 0, SRCCOPY)? };
    Ok(())
}
/// Words for the small panel, as they were said, white and premultiplied, as wide as they are.
/// Long ones end in dots instead of running out of it.
fn spell(words: &str, scale: f32) -> Result<(Vec<u32>, (u32, u32))> {
    let pixels = (14. * scale).round() as i32 * 2;
    let most = (Tip::MOST * scale) as i32;
    let probe = Layer::new(2, 2)?;
    // The last letter may lean out of its own width.
    let wide = super::measure(probe.dc, pixels, words);
    let w = ((wide + 1) / 2 + 6).clamp(2, most);
    let short = if w == most {
        DT_END_ELLIPSIS
    } else {
        DT_NOCLIP
    };
    let h = (24. * scale).round() as i32;
    let mut layer = Layer::new(2 * w, 2 * h)?;
    layer.output().fill(0);
    unsafe {
        let _ = SetBkMode(layer.dc, TRANSPARENT);
        let _ = SetTextColor(layer.dc, COLORREF(0xf6f6f6));
        let old = SelectObject(layer.dc, ink_font(pixels, false, true));
        track(layer.dc, pixels, false);
        DrawTextW(
            layer.dc,
            &mut words.encode_utf16().collect::<Vec<_>>(),
            // Windows would centre them as if they stood further apart than they do.
            &mut RECT {
                left: ((2 * w - wide) / 2).max(0),
                top: 0,
                right: 2 * w,
                bottom: 2 * h,
            },
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | short,
        );
        SelectObject(layer.dc, old);
    }
    layer.resolve_ink();
    let rows = layer.output().chunks_exact(2 * w as usize).take(h as usize);
    let out = rows.flat_map(|r| r[..w as usize].iter().copied()).collect();
    Ok((out, (w as u32, h as u32)))
}

/// Loudness of the default output. Exists only while music is playing.
#[derive(Default)]
pub(super) struct Meter {
    source: Option<IAudioMeterInformation>,
    retry: Option<Instant>,
}
impl Meter {
    fn level(&mut self, playing: bool, now: Instant) -> f32 {
        if !playing {
            self.source = None;
            self.retry = None;
            return 0.;
        }
        if self.source.is_none() && self.retry.is_none_or(|t| now >= t) {
            self.retry = Some(now + Duration::from_secs(4));
            self.source = unsafe {
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .and_then(|e| e.GetDefaultAudioEndpoint(eRender, eMultimedia))
                    .and_then(|d| d.Activate(CLSCTX_ALL, None))
                    .ok()
            };
        }
        let Some(source) = &self.source else {
            return 0.;
        };
        match unsafe { source.GetPeakValue() } {
            Ok(v) => v.clamp(0., 1.).powf(1.4),
            Err(_) => {
                self.source = None;
                0.
            }
        }
    }
}
fn row(r: RECT) -> [f32; 4] {
    [r.left, r.top, r.right, r.bottom].map(|v| v as f32)
}
/// Pixels, size and place on the screen of the engraved digits.
type Mask = (Vec<u32>, (u32, u32), [f32; 4]);
impl Scene {
    /// Hands the wind to the renderer. It costs power, so it calms down with it.
    pub(super) fn air(&mut self) {
        let eco = self.profile.motion == 2 || self.saver;
        let force = [0.3, 1., 1.9][self.profile.wind.min(2) as usize];
        if let Some(g) = &mut self.gpu {
            g.wind(if eco { force * 0.4 } else { force });
        }
    }
    fn px(&self, v: f32) -> f32 {
        v * self.scale
    }
    pub(super) fn uv(&self, x: f32, y: f32) -> [f32; 2] {
        [x / self.width as f32, y / self.height as f32]
    }
    /// The rail behind the dock, in desktop pixels.
    pub(super) fn dock_rect(&self) -> RECT {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let last = if self.tasks.is_empty() {
            9
        } else {
            self.tiles.len() - 1
        };
        let padding = match (self.profile.dock_style, self.profile.compact) {
            (1, false) => 3,
            (_, true) if self.profile.dock_style != 1 => -2,
            _ => 0,
        };
        let r = self.tiles[2].r;
        RECT {
            left: r.left - px(8),
            right: self.tiles[last].r.right + px(8),
            top: r.top - px(padding),
            bottom: r.bottom + px(padding),
        }
    }
    /// Name of a dock item and the place where it condenses.
    pub(super) fn label(&self, i: usize) -> (RECT, &str) {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let name = if (4..=8).contains(&i) {
            if self.private {
                "Ứng dụng"
            } else {
                self.deck.name(i - 4)
            }
        } else if i < FIRST {
            self.tiles[i].name
        } else {
            &self.tasks[i - FIRST].1
        };
        let r = self.tiles[i].r;
        // The still desktop has no smoke that would fit itself to the words.
        let half = px((name.chars().count() as i32 * 4 + 22).clamp(37, 130));
        (self.tag((r.left + r.right) / 2, half), name)
    }
    fn tag(&self, x: i32, half: i32) -> RECT {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let top = self.tiles[2].r.top;
        RECT {
            left: x - half,
            right: x + half,
            top: top - px(55),
            bottom: top - px(27),
        }
    }
    /// What condenses above the dock: a message, or else the name of the
    /// program under the hand.
    pub(super) fn tip(&self) -> Option<(RECT, String)> {
        if let Some(text) = self.notice {
            let half = ((text.chars().count() as f32 * 4. + 26.) * self.scale) as i32;
            let dock = self.dock_rect();
            return Some((self.tag((dock.left + dock.right) / 2, half), text.into()));
        }
        let i = self.hot.filter(|i| Self::dock(*i))?;
        Some((self.label(i).0, crate::words::name(&self.called(i))))
    }
    /// The same for the smoke: the words, and the middle of what they belong to,
    /// which may be on its way itself. A hand that slips off for a moment does not
    /// make it go and come again.
    fn aim(&mut self, now: Instant) -> Option<(String, f32)> {
        const GRACE: Duration = Duration::from_millis(140);
        if let Some(text) = self.notice {
            let dock = self.dock_rect();
            let text = crate::words::say(text).into_owned();
            return Some((text, (dock.left + dock.right) as f32 * 0.5));
        }
        match self.hot.filter(|i| Self::dock(*i)) {
            Some(i) => self.aimed = Some((i, now)),
            None if self.hot.is_some() => self.aimed = None,
            None => {}
        }
        let (i, _) = self
            .aimed
            .filter(|(i, t)| *i < self.tiles.len() && now.duration_since(*t) < GRACE)?;
        let name = self.called(i);
        let name = name.trim();
        (!name.is_empty()).then(|| (name.to_owned(), self.item_position(i)[0]))
    }
    /// What Aether calls its own things is said in the language of the person. A window
    /// and a pinned program have a name already.
    pub(super) fn called(&self, i: usize) -> std::borrow::Cow<'_, str> {
        let name = self.label(i).1;
        let theirs = i >= FIRST || (4..=8).contains(&i) && !self.private;
        if theirs {
            name.into()
        } else {
            crate::words::say(name)
        }
    }
    /// Shows it. The words are painted once and kept by the renderer.
    pub(super) fn name(&mut self, now: Instant) -> Option<Tip> {
        let (words, x) = self.aim(now)?;
        let RECT { top, bottom, .. } = self.tag(0, 0);
        let g = self.gpu.as_mut()?;
        if g.says(&words).is_none() {
            let (pixels, size) = spell(&words, self.scale).ok()?;
            g.word(&words, &pixels, size).ok()?;
        }
        let half = g.says(&words)? * 0.5;
        // An open panel says more than a name does.
        let [side, up] = [16., GAP as f32].map(|v| v * self.scale);
        if g.covers([x - half - side, x + half + side], top as f32 - up) {
            return None;
        }
        Some(Tip {
            words,
            at: [x, top as f32, half, (bottom - top) as f32],
        })
    }
    /// The dock is `DOCK` for the renderer, whose text fades with it.
    fn plates(&self) -> [Plate; 5] {
        let hot = |list: &[usize]| self.hot.is_some_and(|i| list.contains(&i));
        let plate = |area, radius, density, shown, hot| Plate {
            area: row(area),
            radius: self.px(radius),
            density,
            shown,
            hot,
            // A window more or less moves the whole strip a little.
            morph: true,
            // Who chose the solid dock wants it solid.
            airy: self.profile.dock_style != 1,
            pulled: None,
        };
        let pill = |n: usize| {
            let area = self.pill(PILLS[n]);
            let shown = !self.profile.dock_only && area.right > area.left;
            // A code that waits to be taken glows until it is.
            let lit = n == 3 && self.flash.as_ref().is_some_and(|f| f.2);
            plate(area, CURVE, 0.62, shown, lit || hot(PILLS[n]))
        };
        let dense = if self.profile.dock_style == 1 {
            0.92
        } else {
            0.62
        };
        [
            pill(0),
            pill(1),
            pill(2),
            pill(3),
            plate(self.dock_rect(), CURVE, dense, true, false),
        ]
    }
    fn clock_area(&self) -> RECT {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let r = self.tiles[0].r;
        RECT {
            left: r.left - px(STEAM),
            right: r.right + px(STEAM),
            top: r.top - px(12),
            bottom: r.top + px(100),
        }
    }
    fn clock_text() -> String {
        let t = unsafe { GetLocalTime() };
        format!("{:02}:{:02}", t.wHour, t.wMinute)
    }
    // Returns the texture for a new minute, or for a new place.
    fn engrave(&mut self, text: String) -> Option<Mask> {
        let area = self.clock_area();
        if self.digits.text == text && self.digits.area == area {
            return None;
        }
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let size = self.px(92.).round() as i32;
        let mask = engrave(&text, w, h, size, self.px(3.6).round() as usize).ok()?;
        let prior = if self.digits.mask.len() == mask.len() && self.digits.area == area {
            &self.digits.mask
        } else {
            &mask
        };
        let pixels = weave(prior, &mask);
        self.digits = Digits { text, area, mask };
        Some((pixels, (w as u32, h as u32), row(area)))
    }
    fn veil(&self) -> [f32; 4] {
        row(self.tiles[0].r)
    }
    pub(super) fn settle_clock(&mut self, moved: bool) {
        if !self.misty || self.gpu.is_none() {
            return;
        }
        let fresh = self.engrave(Self::clock_text());
        let veil = self.veil();
        let Some(g) = &mut self.gpu else { return };
        if moved {
            g.calm(veil);
        }
        if let Some((pixels, size, area)) = fresh {
            if g.digits(&pixels, size, area).is_err() {
                // Ask again next time rather than show a stale minute.
                self.digits = Digits::default();
            }
            self.next_vapor = Some(Instant::now());
        }
    }
    /// How high a freshly launched icon is, in layout units.
    pub(super) fn hop(&self, i: usize) -> f32 {
        let Some((_, t)) = self.hop.filter(|(j, _)| *j == i) else {
            return 0.;
        };
        leap(t.elapsed().as_secs_f32())
    }
    pub(super) fn launch(&mut self, i: usize) {
        if self.reduced {
            return;
        }
        let now = Instant::now();
        self.hop = Some((i, now));
        if self.next_ink.is_none() {
            self.last = now;
        }
        self.next_ink = Some(now);
        let [x, y, ..] = self.item_position(i);
        let at = self.uv(x, y);
        if let Some(g) = &mut self.gpu {
            g.burst(at, 1500., 1.);
            self.next_vapor = Some(now);
        }
    }
    /// A breath of smoke from a pill that has something new to say.
    pub(super) fn puff(&mut self, i: usize) {
        if self.reduced {
            return;
        }
        let r = self.tiles[i].r;
        let at = self.uv((r.left + r.right) as f32 * 0.5, r.top as f32);
        if let Some(g) = &mut self.gpu {
            g.burst(at, 1300., 1.);
            self.next_vapor = Some(Instant::now());
        }
    }
    /// A click pushes the smoke away from the finger.
    pub(super) fn ripple(&mut self, l: LPARAM) {
        if self.reduced {
            return;
        }
        self.press(self.uv(l.0 as i16 as f32, (l.0 >> 16) as i16 as f32));
    }
    pub(super) fn press(&mut self, at: [f32; 2]) {
        if let Some(g) = self.gpu.as_mut().filter(|_| !self.reduced) {
            g.burst(at, 2200., 0.);
            self.next_vapor = Some(Instant::now());
        }
    }
    pub(super) fn vapor_step(&mut self, h: HWND, now: Instant, at: Instant, motion: bool) {
        let beat = self
            .meter
            .level(motion && self.playing && !self.private, now);
        let source = self
            .hot
            .filter(|i| motion && Self::dock(*i) && self.density[*i].value > 0.5)
            .map(|i| {
                let [x, y, side, _] = self.item_position(i);
                (self.uv(x, y - side * 0.2), BREATH)
            });
        self.follow_window(now);
        let plates = self.plates();
        let full = !self.profile.dock_only;
        let eco = self.profile.motion == 2;
        let thrift = self.saver && !eco;
        let playing = self.playing && !self.private;
        let tip = self.name(now);
        let Some(g) = &mut self.gpu else { return };
        g.tip(tip);
        let visible = unsafe {
            let front = GetForegroundWindow();
            front.0 == 0
                || g.active() && motion
                || g.breathes()
                || motion && g.towed()
                || GetWindowThreadProcessId(front, None) == GetWindowThreadProcessId(h, None)
        };
        g.saver = eco;
        g.thrift = thrift;
        g.play(playing, beat);
        g.emit(source);
        // Over other windows only the panels are to be seen, not the room.
        let sheets = g.has_sheet();
        if (visible || sheets || !motion || g.awaited())
            && g.draw(motion, &plates, full, visible || !motion).is_err()
        {
            self.fallback(h);
            return;
        }
        // Decide after drawing: a panel that has just started to move is not idle.
        let cap = match (g.active(), g.lively(), eco) {
            _ if g.moving() && !g.tired() => eco.then_some(84.),
            (true, _, false) | (false, true, false) if g.tired() => Some(60.),
            _ if g.moving() => Some(60.),
            // The battery lasts longer and the hand is still followed smoothly.
            (true, _, false) | (false, true, false) if thrift => Some(60.),
            (false, false, false) if thrift => Some(12.),
            (true, _, false) => None,
            (false, true, false) => Some(90.),
            (false, false, false) => Some(24.),
            (true, _, true) | (_, true, true) => Some(30.),
            (false, false, true) => Some(6.),
        };
        let period = if visible || sheets && g.lively() {
            let period = crate::cadence::interval(self.hz, cap);
            g.beat = period.as_secs_f32();
            period
        } else {
            Duration::from_millis(500)
        };
        self.next_vapor = motion.then(|| crate::cadence::advance(at, now, period));
    }
    /// Same renderer, same plates and same clock as the live desktop, with
    /// time in equal steps so that two runs give the same picture.
    /// The plates of a preview, where `--without-dock` leaves the field bare.
    fn shown_plates(&self) -> Vec<Plate> {
        let mut plates = self.plates();
        if std::env::args().any(|a| a == "--without-dock") {
            plates[material::DOCK].shown = false;
        }
        plates.to_vec()
    }
    pub(super) fn offscreen(&mut self, panel: Option<[i32; 4]>) -> Result<Vec<u32>> {
        let number = |key: &str| {
            std::env::args()
                .find_map(|a| a.strip_prefix(key)?.strip_prefix('=')?.parse::<f32>().ok())
        };
        let flag = |key: &str| std::env::args().any(|a| a == key);
        const STEP: f32 = 1. / 60.;
        let mut g = Offscreen::new([self.width, self.height], self.scale, self.profile.preset)?;
        g.floor(number("--wet").map_or(FLOOR, |n| depth((n * 10.) as u32)));
        if let Some(area) = panel {
            g.sill(area.map(|v| v as f32));
        }
        let after = number("--after").unwrap_or(0.45);
        g.at(number("--time").unwrap_or(24.) as f64);
        if let Some((pixels, size, area)) = self.engrave("09:41".into()) {
            g.digits(&pixels, size, area)?;
        }
        let hot = self.hot.filter(|i| Self::dock(*i)).map(|i| {
            let [x, y, side, _] = self.item_position(i);
            (self.uv(x, y - side * 0.2), BREATH)
        });
        g.scene(self.shown_plates(), !self.profile.dock_only, self.veil());
        g.emit(hot);
        for _ in 0..90 {
            g.step(STEP)?;
        }
        if let Some(n) = number("--stir") {
            // Fast circles wind the smoke into thin sheets.
            for i in 0..n as usize {
                let (y, x) = (i as f32 * 0.16).sin_cos();
                let r = 0.10 + 0.09 * i as f32 / n;
                g.touch(0.58 + r * x, 0.50 + 1.5 * r * y);
                g.step(STEP)?;
            }
        }
        if let Some(n) = number("--wander") {
            // An idle hand over the whole plume.
            for i in 0..n as usize {
                let t = i as f32;
                g.touch(
                    0.55 + 0.24 * (t * 0.047).sin(),
                    0.52 + 0.26 * (t * 0.071 + 1.).sin(),
                );
                g.step(STEP)?;
            }
        }
        if flag("--touch") {
            for i in 0..100 {
                let t = i as f32 / 100.;
                g.touch(
                    0.40 + 0.34 * t,
                    0.60 - 0.22 * (t * std::f32::consts::TAU * 0.8).sin(),
                );
                g.step(STEP)?;
            }
        }
        // A hand that has come to rest, in layout units.
        if let Some((x, y)) = std::env::args()
            .find_map(|a| a.strip_prefix("--hand=").map(str::to_owned))
            .and_then(|a| {
                let (x, y) = a.split_once(':')?;
                Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))
            })
        {
            let at = [x, y].map(|v| v * self.scale);
            let at = self.uv(at[0], at[1]);
            for _ in 0..90 {
                g.touch(at[0], at[1]);
                g.step(STEP)?;
            }
        }
        let mut then = false;
        if let Some(n) = number("--change") {
            self.profile.select(n as u8);
            self.arrange();
            g.change(self.profile.preset, self.source());
            if let Some((pixels, size, area)) = self.engrave("09:41".into()) {
                g.digits(&pixels, size, area)?;
            }
            then = true;
        }
        if flag("--tick") {
            if let Some((pixels, size, area)) = self.engrave("09:42".into()) {
                g.digits(&pixels, size, area)?;
            }
            then = true;
        }
        if flag("--dissolve") {
            self.profile.dock_only = true;
            then = true;
        }
        if flag("--click") {
            g.burst([0.62, 0.45], 2200., 0.);
            then = true;
        }
        if then {
            g.scene(self.shown_plates(), !self.profile.dock_only, self.veil());
            for _ in 0..(after / STEP) as usize {
                g.step(STEP)?;
            }
        }
        if let Some(n) = number("--dawn") {
            g.ignite();
            for _ in 0..(n / STEP).round() as usize {
                g.step(STEP)?;
            }
        }
        // The light is carried by so much, in hundredths of the screen.
        if let (Some(x), Some(y)) = (number("--haul-x"), number("--haul-y")) {
            let at = [0.655, 0.415];
            ensure!(g.grab(at), "the light is not there");
            for i in 0..=110 {
                let k = (i as f32 / 70.).min(1.);
                let to = [at[0] + x * 0.01 * k, at[1] + y * 0.01 * k];
                g.touch(to[0], to[1]);
                g.haul(to);
                g.step(STEP)?;
            }
        }
        // A window goes across the screen, as wide as a third of it.
        if let Some(n) = number("--tow") {
            let [w, h] = [self.width as f32, self.height as f32];
            for i in 0..(n / STEP) as usize {
                let t = i as f32 * STEP;
                let [x, y] = [w * (0.02 + 0.34 * t), h * (0.44 + 0.07 * (t * 3.1).sin())];
                g.tow(Some([x, y, x + 0.30 * w, y + 0.36 * h]));
                g.step(STEP)?;
            }
        }
        if let Some(there) = number("--breath") {
            g.breath(there + STEP / 0.95);
            g.step(STEP)?;
        }
        let picture = g.picture()?;
        self.studio = Some(g);
        Ok(picture)
    }
    /// The small panel over a picture without a window.
    pub(super) fn tagged(&mut self, dc: HDC) -> Result<()> {
        let Some((words, x)) = self.aim(Instant::now()) else {
            return Ok(());
        };
        let Some(g) = &self.studio else { return Ok(()) };
        let RECT { top, bottom, .. } = self.tag(0, 0);
        let (pixels, size) = spell(&words, self.scale)?;
        let half = size.0 as f32 * 0.5;
        let at = [x, top as f32, half, (bottom - top) as f32];
        let (picture, [x, y, w, h]) = g.tag(&Tip { words, at }, (&pixels, size))?;
        lay(dc, [x, y, w, h], &picture)
    }
    /// Windows on their way, over a picture without a window: `--flight=0.4`, and
    /// `--gather` for the way back.
    pub(super) fn flown(&mut self, dc: HDC) -> Result<()> {
        let args: Vec<String> = std::env::args().collect();
        let time = args.iter().find_map(|a| a.strip_prefix("--flight="));
        let (Some(time), Some(g)) = (time.and_then(|t| t.parse().ok()), &self.studio) else {
            return Ok(());
        };
        let (w, h) = (self.width, self.height);
        let out = !args.iter().any(|a| a == "--gather");
        let icon = |i: usize| {
            self.icons
                .get(i % self.icons.len().max(1))?
                .as_ref()?
                .face(64)
        };
        let ghosts = ghosts::sample([w as f32, h as f32]).into_iter().enumerate();
        let ghosts = ghosts.map(|(i, (r, face))| Ghost {
            area: row(r),
            face: if out { face } else { icon(i) },
        });
        let (x, y) = self.anchor(35);
        let mouth = [x as f32, y as f32 + 22. * self.scale];
        let area = [0., 0., w as f32, h as f32];
        let (picture, size) = g.flight(area, ghosts.collect(), mouth, out, time)?;
        let (pw, ph) = (size.0 as usize, size.1 as usize);
        let whole: Vec<u32> = (0..(w * h) as usize)
            .map(|i| {
                let (x, y) = (i % w as usize, i / w as usize);
                picture[y * ph / h as usize * pw + x * pw / w as usize]
            })
            .collect();
        lay(dc, [0, 0, w, h], &whole)
    }
    /// Windows that change their places, over a picture without a window:
    /// `--weave=0.9,--plan=3,--cell=1`, and `--gone=0.3` after they were let go of.
    pub(super) fn woven(&mut self, dc: HDC) -> Result<()> {
        let args: Vec<String> = std::env::args().collect();
        let part = |name: &str| {
            let arg = args.iter().find_map(|a| a.strip_prefix(name));
            arg.and_then(|t| t.parse::<f32>().ok())
        };
        let (Some(time), Some(g)) = (part("--weave="), &self.studio) else {
            return Ok(());
        };
        let (w, h) = (self.width, self.height);
        let floor = h - (60. * self.scale) as i32;
        let field = plans::Field {
            area: RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: floor,
            },
            scale: self.scale,
        };
        let form = part("--plan=").unwrap_or(3.) as usize;
        let plan = plans::Plan::new(form.min(plans::COUNT - 1), field, &Default::default());
        let cells = plan.cells();
        let cell = (part("--cell=").unwrap_or(0.) as usize).min(cells.len() - 1);
        let icon = |i: usize| {
            let icons = self.icons.iter().flatten();
            icons.clone().nth(i % icons.count().max(1))?.face(64)
        };
        let ghosts = cells.iter().enumerate().map(|(i, r)| Ghost {
            area: row(*r),
            face: icon((i + cells.len() - cell) % cells.len()),
        });
        let c = &cells[cell];
        let hand = [
            (c.left + c.right) as f32 * 0.5,
            c.top as f32 * 0.72 + c.bottom as f32 * 0.28,
        ];
        let mouth = [w as f32 * 0.5, floor as f32 + 22. * self.scale];
        let gone = part("--gone=").unwrap_or(0.);
        // The window in the hand lies over all of that.
        let (r, face) = ghosts::sample([w as f32, h as f32]).remove(2);
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        let [x, y] = [
            hand[0] as i32 - wide / 2,
            hand[1] as i32 - (12. * self.scale) as i32,
        ];
        let held = Ghost {
            area: [x as f32, y as f32, (x + wide) as f32, (y + high) as f32],
            face: face.clone(),
        };
        let area = [0., 0., w as f32, h as f32];
        let from = ([mouth, hand], floor as f32);
        let list = ghosts.collect();
        let (picture, size) = g.shroud(area, list, from, cell, [time, gone], Some(held))?;
        let (pw, ph) = (size.0 as usize, size.1 as usize);
        let mut whole: Vec<u32> = (0..(w * h) as usize)
            .map(|i| {
                let (x, y) = (i % w as usize, i / w as usize);
                picture[y * ph / h as usize * pw + x * pw / w as usize]
            })
            .collect();
        if let Some((face, _)) = face.filter(|_| gone == 0. && args.iter().any(|a| a == "--held")) {
            for (i, p) in face.iter().enumerate() {
                let (x, y) = (x + i as i32 % wide, y + i as i32 / wide);
                if (0..w).contains(&x) && (0..h).contains(&y) && p >> 24 > 127 {
                    whole[(y * w + x) as usize] = *p;
                }
            }
        }
        lay(dc, [0, 0, w, h], &whole)
    }
    pub(super) fn studio(&self) -> Option<&Offscreen> {
        self.studio.as_ref()
    }
}
/// One tall leap and a small second one, both ballistic.
fn leap(t: f32) -> f32 {
    let arc = |t: f32, d: f32, h: f32| {
        let k = t / d;
        if (0. ..1.).contains(&k) {
            4. * h * k * (1. - k)
        } else {
            0.
        }
    };
    arc(t, HOP * 0.68, 15.) + arc(t - HOP * 0.68, HOP * 0.32, 3.4)
}

// Panels with windows of their own. They belong to the desktop's renderer,
// but not to the desktop's window, so that they may cover other programs.
fn with<T>(run: impl FnOnce(&mut Scene, &mut Vapor) -> T) -> Option<T> {
    CURRENT.with_borrow_mut(|slot| {
        let s = slot.as_mut()?;
        let mut g = s.gpu.take()?;
        let value = run(s, &mut g);
        s.gpu = Some(g);
        Some(value)
    })
}
impl Scene {
    /// Middle of the pill that opens a panel, and the top of the strip.
    pub(super) fn anchor(&self, kind: usize) -> (i32, i32) {
        let r = match kind {
            18 => self.tiles[14].r,
            20 | 21 => self.tiles[11].r,
            // From the edge of its pill to the right, beside the clock.
            _ if kind == 22 && self.tiles[18].r.right > 0 => {
                let left = self.tiles[18].r.left;
                return (left + (190. * self.scale) as i32, self.dock_rect().top);
            }
            23 if self.tiles[17].r.right == 0 => {
                let left = self.tiles[15].r.left;
                return (left + (220. * self.scale) as i32, self.dock_rect().top);
            }
            // Above the dock as a whole. The launcher is the widest panel.
            _ => self.dock_rect(),
        };
        ((r.left + r.right) / 2, self.dock_rect().top)
    }
}
fn read<T>(run: impl FnOnce(&Scene) -> T) -> Option<T> {
    CURRENT.with_borrow(|slot| slot.as_ref().map(run))
}
/// Returns memory that nothing uses any more to Windows. The pages in use stay
/// where they are: this is not the trick that only makes a number small.
pub(in super::super) fn tidy() {
    use windows::Win32::System::Memory::*;
    read(|s| {
        if let Some(g) = &s.gpu {
            g.trim()
        }
    });
    unsafe {
        // Version one of the structure, no flags.
        let info = [1u32, 0];
        let _ = HeapSetInformation(
            None,
            HeapOptimizeResources,
            Some(std::ptr::from_ref(&info).cast()),
            size_of_val(&info),
        );
        if let Ok(heap) = GetProcessHeap() {
            HeapCompact(heap, HEAP_FLAGS(0));
        }
    }
}
/// The finish that keeps programs silver until the hand is on them.
pub(in super::super) fn silver() -> bool {
    read(|s| s.profile.dock_style == 2).unwrap_or(false)
}
/// What the person has chosen for the desktop, for the panel that changes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Style {
    pub motion: u8,
    pub wind: u8,
    pub dock: u8,
    pub compact: bool,
    pub magnify: bool,
    pub limits: bool,
    pub alone: bool,
    pub clock: bool,
    /// Smoke on the other screens as well.
    pub rooms: bool,
    /// The key of Windows opens Start here.
    pub key: bool,
    pub yields: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self::of(&Profile::default())
    }
}
impl Style {
    fn of(p: &Profile) -> Self {
        Self {
            motion: p.motion,
            wind: p.wind,
            dock: p.dock_style,
            compact: p.compact,
            magnify: p.magnify,
            limits: p.widgets,
            alone: p.dock_only,
            clock: p.clock,
            rooms: p.rooms,
            key: p.key,
            yields: p.yields,
        }
    }
}
pub(in super::super) fn style() -> Style {
    read(|s| Style::of(&s.profile)).unwrap_or_default()
}
/// From left to right, true for the one with the strip.
pub(in super::super) fn screens() -> Vec<bool> {
    read(|s| s.screens.iter().map(|s| s.0).collect()).unwrap_or_default()
}
/// The hand has hold of an open panel, and there is so much of it.
pub(in super::super) fn pull(window: HWND, part: Option<f32>) {
    with(|s, g| {
        g.pull(window, part);
        s.next_vapor = Some(Instant::now());
    });
}
/// The ink of a panel comes in from one side, for another page.
pub(in super::super) fn turn(window: HWND, way: f32) {
    with(|s, g| {
        if !s.reduced {
            g.turn(window, way);
            s.next_vapor = Some(Instant::now());
        }
    });
}
pub(in super::super) fn scene() -> u8 {
    read(|s| s.profile.preset).unwrap_or(0)
}
/// The same as `Scene::anchor`, on the screen.
pub(in super::super) fn anchor(kind: usize) -> Option<(i32, i32)> {
    let mut at = POINT::default();
    let (x, y) = read(|s| {
        let h = s.window;
        unsafe {
            let _ = ClientToScreen(h, &mut at);
        }
        s.anchor(kind)
    })?;
    Some((x + at.x, y + at.y))
}
/// The outer ends of the strip, on the screen.
pub(super) fn ends() -> Option<[POINT; 2]> {
    read(|s| {
        let (a, b) = (s.tiles[15].r, s.tiles[11].r);
        [a.left + s.height / 200, b.right - s.height / 200].map(|x| {
            let mut p = POINT {
                x,
                y: (a.top + a.bottom) / 2,
            };
            unsafe {
                let _ = ClientToScreen(s.window, &mut p);
            }
            p
        })
    })
}
/// Width of the loose vapour around a panel, when panels can be smoke.
pub(in super::super) fn margin() -> Option<i32> {
    with(|s, _| (!s.reduced && s.misty).then(|| Vapor::margin(s.scale))).flatten()
}
/// Where the corner of a panel window lies on the desktop.
pub(in super::super) fn corner(window: HWND) -> Option<[f32; 2]> {
    with(|_, g| g.corner(window)).flatten()
}
pub(in super::super) fn attach(window: HWND, desk: HWND) -> Result<()> {
    let (mut own, mut base) = (RECT::default(), POINT::default());
    unsafe {
        GetWindowRect(window, &mut own)?;
        let _ = ClientToScreen(desk, &mut base);
        // On another screen it lies in the smoke of the desktop at the same place.
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor != MonitorFromWindow(desk, MONITOR_DEFAULTTONEAREST)
            && GetMonitorInfoW(monitor, &mut info).as_bool()
        {
            let r = info.rcMonitor;
            base = POINT {
                x: r.left,
                y: r.top,
            };
        }
    }
    with(|s, g| {
        s.next_vapor = Some(Instant::now());
        g.attach(
            window,
            [own.right - own.left, own.bottom - own.top],
            [(own.left - base.x) as f32, (own.top - base.y) as f32],
        )
    })
    .unwrap_or_else(|| Err(anyhow::anyhow!("no smoke")))
}
pub(in super::super) fn detach(window: HWND) {
    with(|_, g| g.detach(window));
}
/// False when the renderer that owned the panel is gone.
pub(in super::super) fn shape(window: HWND, body: Plate, spot: Plate) -> bool {
    with(|s, g| {
        let alive = g.shape(window, [body, spot]);
        if alive && !g.active() {
            s.next_vapor = Some(Instant::now());
        }
        alive
    })
    .unwrap_or(false)
}
/// Whether there is live smoke that windows can go up in.
pub(in super::super) fn smoky() -> bool {
    with(|s, _| s.misty && !s.reduced).unwrap_or(false)
}
/// Windows go into the strip as smoke, or places for them gather out of it. `kind` is
/// the panel whose part of the strip that is. False where there is no smoke for it.
pub(in super::super) fn fly(list: Vec<ghosts::Ghost>, kind: usize, out: bool) -> bool {
    if list.is_empty() {
        return false;
    }
    with(|s, g| {
        if s.reduced || !s.misty {
            return false;
        }
        let mut base = POINT::default();
        unsafe {
            let _ = ClientToScreen(s.window, &mut base);
        }
        // The screens that it happens on, as one picture.
        let screen = |r: &RECT| unsafe {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info);
            info.rcMonitor
        };
        let home = RECT {
            left: base.x,
            top: base.y,
            right: base.x + s.width,
            bottom: base.y + s.height,
        };
        let on = list.iter().map(|(r, _)| screen(r)).fold(home, |a, b| RECT {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        });
        let (x, y) = s.anchor(kind);
        let there = |r: RECT| {
            [
                (r.left - base.x) as f32,
                (r.top - base.y) as f32,
                (r.right - base.x) as f32,
                (r.bottom - base.y) as f32,
            ]
        };
        let [l, t, r, b] = there(on);
        let ghosts = list.into_iter().map(|(r, face)| Ghost {
            area: there(r),
            face,
        });
        let mouth = [x as f32, y as f32 + 22. * s.scale];
        s.next_vapor = Some(Instant::now());
        let done = g.fly(on, [l, t, r - l, b - t], ghosts.collect(), mouth, out);
        // Nothing goes before the smoke of it can be seen.
        done.is_ok() && unsafe { DwmFlush() }.is_ok()
    })
    .unwrap_or(false)
}
/// A part of the desktop in the units of the scene, which begins at its corner.
fn there(s: &Scene, r: RECT) -> [f32; 4] {
    let mut base = POINT::default();
    unsafe {
        let _ = ClientToScreen(s.window, &mut base);
    }
    [
        (r.left - base.x) as f32,
        (r.top - base.y) as f32,
        (r.right - base.x) as f32,
        (r.bottom - base.y) as f32,
    ]
}
fn spot(s: &Scene, p: POINT) -> [f32; 2] {
    let r = RECT {
        left: p.x,
        top: p.y,
        ..Default::default()
    };
    let [x, y, _, _] = there(s, r);
    [x, y]
}
/// Cold smoke wells up over the screen `on`, down to `floor`, and places for windows
/// gather in it. Once it is there they only change. `below`: a window that somebody
/// holds stays above it. False where there is no smoke for that.
pub(in super::super) fn shroud(
    on: RECT,
    floor: i32,
    list: Vec<ghosts::Ghost>,
    hand: POINT,
    below: Option<HWND>,
) -> bool {
    if list.is_empty() {
        return false;
    }
    with(|s, g| {
        if s.reduced || !s.misty {
            return false;
        }
        let ghosts = |s: &Scene| {
            let one = |(r, face)| Ghost {
                area: there(s, r),
                face,
            };
            list.into_iter().map(one).collect::<Vec<_>>()
        };
        s.next_vapor = Some(Instant::now());
        if g.shrouds() {
            return g.reshape(ghosts(s));
        }
        let [l, t, r, b] = there(s, on);
        let hand = spot(s, hand);
        let floor = (floor - on.top) as f32 + t;
        // It comes from where the strip was touched.
        let mouth = [hand[0], floor + 22. * s.scale];
        let ghosts = ghosts(s);
        let area = [l, t, r - l, b - t];
        g.shroud(on, area, ghosts, ([mouth, hand], floor), below)
            .is_ok()
    })
    .unwrap_or(false)
}
/// Where the hand is, and which of the places it means.
pub(in super::super) fn point(hand: POINT, chosen: Option<usize>) {
    with(|s, g| g.point(spot(s, hand), chosen));
}
/// The window was let go of. What it shows goes up in smoke and into its place, and
/// the windows can change theirs under all of that.
pub(in super::super) fn take_in(ghost: Option<ghosts::Ghost>, to: RECT) -> bool {
    with(|s, g| {
        let [l, t, r, b] = there(s, to);
        let ghost = ghost.map(|(r, face)| Ghost {
            area: there(s, r),
            face,
        });
        s.next_vapor = Some(Instant::now());
        let done = g.take_in(ghost, [(l + r) * 0.5, (t + b) * 0.5]);
        done && unsafe { DwmFlush() }.is_ok()
    })
    .unwrap_or(false)
}
/// The window for this place is there, or none of the others will come.
pub(in super::super) fn landed(i: Option<usize>) {
    with(|s, g| {
        if g.flies() {
            g.land(i);
            s.next_vapor = Some(Instant::now());
        }
    });
}
pub(in super::super) fn attached(window: HWND) -> bool {
    with(|_, g| g.owns(window)).unwrap_or(false)
}
pub(in super::super) fn dispersed(window: HWND) -> bool {
    with(|_, g| g.dispersed(window)).unwrap_or(true)
}
pub(in super::super) fn ink(window: HWND, part: RECT, dib: Layer) -> Result<()> {
    with(|_, g| g.sheet_ink(window, part, dib)).unwrap_or(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_launched_icon_lands_where_it_started() {
        assert_eq!(leap(0.), 0.);
        assert_eq!(leap(HOP), 0.);
        assert_eq!(leap(9.), 0.);
        let mut top: f32 = 0.;
        for i in 0..=620 {
            let (a, b) = (leap(i as f32 / 1000.), leap((i + 1) as f32 / 1000.));
            assert!(a >= 0. && (a - b).abs() < 0.2, "{i}: {a} {b}");
            top = top.max(a);
        }
        // Stays inside the damage rectangle above an icon.
        assert!((14. ..16.).contains(&top));
    }
    #[test]
    fn every_pill_lies_inside_the_strip_that_carries_its_text() {
        let mut s = Scene::new(HWND(0), 1920, 1200);
        for preset in 0..4 {
            s.profile.select(preset);
            s.arrange();
            s.hot = Some(5);
            let p = s.plates();
            let strips = s.ink_areas();
            let inside = |p: &Plate, r: RECT| {
                p.area[0] >= r.left as f32
                    && p.area[1] >= r.top as f32
                    && p.area[2] <= r.right as f32
                    && p.area[3] <= r.bottom as f32
            };
            assert!(p[1].shown);
            for pill in p[..5].iter().filter(|p| p.shown) {
                assert!(inside(pill, strips[2]), "{preset}");
            }
            let (tag, _) = s.tip().unwrap();
            assert!(tag.top >= strips[1].top && tag.bottom <= strips[1].bottom);
            // The dock stays in the middle, and no two pills touch.
            let dock = p[material::DOCK].area;
            assert!((dock[0] + dock[2] - 1920.).abs() < 4.);
            let mut row: Vec<_> = p[..5].iter().filter(|p| p.shown).collect();
            row.sort_by(|a, b| a.area[0].total_cmp(&b.area[0]));
            assert!(row.windows(2).all(|w| w[1].area[0] - w[0].area[2] > 8.));
        }
        s.profile.dock_only = true;
        assert!(s.plates()[..4].iter().all(|p| !p.shown));
        assert!(s.plates()[4].shown);
    }
    #[test]
    fn the_clock_is_engraved_once_per_minute_and_place() {
        let mut s = Scene::new(HWND(0), 1920, 1200);
        let (pixels, (w, h), _) = s.engrave("09:41".into()).unwrap();
        assert_eq!(pixels.len(), (w * h) as usize);
        assert!(s.engrave("09:41".into()).is_none());
        let (next, ..) = s.engrave("09:42".into()).unwrap();
        // Red holds the outgoing minute, green the incoming one.
        assert!(
            pixels
                .iter()
                .zip(&next)
                .all(|(a, b)| a >> 8 & 255 == b & 255)
        );
        assert!(next.iter().any(|v| (v & 255) != (v >> 8 & 255)));
        // Neither the digits nor their blur may touch the border of the mask.
        for (i, v) in next.iter().enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                assert_eq!(*v, 0, "{x} {y}");
            }
        }
    }
}
