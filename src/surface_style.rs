// Layout and hit regions use the same physical rectangles, even at fractional DPI.
type InkText<'a> = dyn Fn(RECT, i32, &str, bool, bool, u32) + 'a;
/// Top of the one row at the bottom of the screen. It lies where Windows keeps
/// room for a taskbar, so that a maximised window ends above it.
const fn row_top(height: i32) -> i32 {
    height - 52
}
/// Room between two pills, and between a pill and the dock.
const GAP: i32 = 12;
/// Width of the pills beside the dock, and of the ones at the ends at most.
const INNER: i32 = 140;
const OUTER: i32 = 150;
/// One thing in a pill: a glyph, a product mark or a word.
enum Bit<'a> {
    Glyph(&'a str, u32),
    Brand(usize, u8),
    Word(&'a str, u32),
}
/// Tiles that share a pill: media, limits of AI, state of the machine, today.
const PILLS: [&[usize]; 4] = [&[15, 17], &[18], &[14], &[11]];
/// Width of a word in the ink of the strip, `pixels` being its height.
pub(in super::super) fn measure(dc: HDC, pixels: i32, value: &str) -> i32 {
    let mut size = SIZE::default();
    unsafe {
        let old = SelectObject(dc, ink_font(pixels, false, true));
        track(dc, pixels, false);
        let words: Vec<_> = crate::words::say(value).encode_utf16().collect();
        if !words.is_empty() {
            let _ = GetTextExtentPoint32W(dc, &words, &mut size);
        }
        SelectObject(dc, old);
    }
    size.cx
}
impl Scene {
    fn layout(w: i32, h: i32, scale: f32, p: Profile, count: usize, idle: bool) -> Vec<Tile> {
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let cw = (w as f32 / scale).round() as i32;
        let ch = (h as f32 / scale).round() as i32;
        let mut out = Vec::with_capacity(FIRST + count);
        let mut add = |x, y, w, h, id, icon, name| {
            out.push(Tile {
                r: if w == 0 {
                    RECT::default()
                } else {
                    RECT {
                        left: px(x),
                        top: px(y),
                        right: px(x + w),
                        bottom: px(y + h),
                    }
                },
                id,
                icon,
                name,
            })
        };
        let x = match p.preset {
            2 => cw - 304,
            1 => (cw - 264) / 2,
            _ => 40,
        };
        let y = match p.preset {
            1 => 119,
            // Low and to the left, under the light of the horizon.
            3 => ch - 376,
            _ => 96,
        };
        add(x, y, 264, 118, 6, "", "Hôm nay");
        add(0, 0, 0, 0, 10, "", "");
        let pitch = match (p.dock_style, p.compact) {
            (1, false) => 46,
            (1, true) => 38,
            (_, true) => 35,
            _ => 41,
        };
        // Everything that is always there stands in one row: what plays and what
        // runs to the left of the programs, the state of the machine to the right.
        let span = (8 + count as i32) * pitch + if count > 0 { 20 } else { 0 };
        let start = (cw - span) / 2;
        for (i, (id, icon, n)) in [
            (17, "\u{e71d}", "Aether"),
            (13, "\u{e8b7}", "Aether Files"),
            (50, "\u{e8a5}", "Notepad"),
            (51, "\u{e8ef}", "Calculator"),
            (52, "\u{e9d9}", "Ứng dụng"),
            (53, "\u{e756}", "Ứng dụng"),
            (54, "\u{e774}", "Ứng dụng"),
            (1, "\u{e721}", "Tìm kiếm"),
            (10, "\u{e713}", "Điều khiển"),
        ]
        .into_iter()
        .enumerate()
        {
            // Controls open from the state of the machine, not from a second icon.
            let w = if id == 10 { 0 } else { pitch };
            add(start + i as i32 * pitch, row_top(ch), w, 44, id, icon, n);
        }
        // The two sides mirror each other, and one gap parts everything.
        let (left, right) = (start - 8 - GAP, start + span + 8 + GAP);
        let limits = if p.widgets { INNER } else { 0 };
        let outer = (cw - right - INNER - 2 * GAP).min(OUTER);
        let from = left - if p.widgets { limits + GAP } else { 0 } - outer;
        add(right + INNER + GAP, row_top(ch), outer, 44, 20, "\u{ea8f}", "Hôm nay");
        add(0, 0, 0, 0, 16, "\u{e8bb}", "Thoát");
        add(0, 0, 0, 0, 17, "\u{e71d}", "Aether");
        add(right, row_top(ch), INNER, 44, 18, "", "Điều khiển");
        // Without a song the pill shows how busy the machine is.
        let play = if idle { 0 } else { 40 };
        let (id, name) = if idle { (23, "Hiệu năng") } else { (20, "Nhạc") };
        add(from, row_top(ch), outer - play, 44, id, "\u{e8d6}", name);
        add(0, 0, 0, 0, 43, "\u{e892}", "Trước");
        add(from + outer - play, row_top(ch), play, 44, 41, "\u{e768}", "Phát");
        add(left - limits, row_top(ch), limits, 44, 22, "", "Hạn mức AI");
        // The scenes live in the control panel. Their places stay reserved.
        for id in [130, 131, 132, 42, 143] {
            add(0, 0, 0, 0, id, "", "");
        }
        for i in 0..count {
            add(
                start + 20 + (i as i32 + 8) * pitch,
                row_top(ch),
                pitch,
                44,
                0,
                "\u{e8a7}",
                "",
            );
        }
        out
    }
    fn dock(i: usize) -> bool {
        (2..=9).contains(&i) || i >= FIRST
    }
    fn dock_area(&self) -> RECT {
        RECT {
            left: 0,
            right: self.width,
            top: self.height - (130. * self.scale).round() as i32,
            bottom: self.height,
        }
    }
    fn arrange(&mut self) {
        self.tiles = Self::layout(
            self.width,
            self.height,
            self.scale,
            self.profile,
            self.tasks.len(),
            self.song.is_empty() && !self.playing,
        );
        self.hot = None;
        self.lens = None;
        self.keyed = self.keyed.filter(|i| *i < self.tiles.len());
        self.down = None;
        self.carry = None;
        self.lift = None;
        self.raised.fill(Default::default());
        self.hover = Thumbnail::default();
        self.density.fill(Default::default());
        self.slide.fill(Default::default());
        self.grown.fill(GROWN);
        self.next_ink = None;
    }
    fn change(&mut self, h: HWND, id: usize) {
        let mut p = self.profile;
        match id {
            130..=132 => p.select((id - 130) as u8),
            143 => p.select(3),
            153 => p.select(4),
            133 => p.widgets = !p.widgets,
            134 => p.compact = !p.compact,
            135 => p.magnify = !p.magnify,
            136..=138 => p.motion = (id - 136) as u8,
            139 => p.dock_only = !p.dock_only,
            140..=142 => p.dock_style = (id - 140) as u8,
            144..=146 => p.wind = (id - 144) as u8,
            147 => p.clock = !p.clock,
            148 => p.rooms = !p.rooms,
            149 => p.key = !p.key,
            150 => p.yields = !p.yields,
            151 | 152 => {
                crate::words::keep(id == 152);
            }
            _ => return,
        }
        if p.save().is_err() {
            unsafe {
                let _ = PostMessageW(self.bar, taskbar::PAGE, WPARAM(45), LPARAM(0));
            }
            return;
        }
        let style_changed = self.profile.dock_style != p.dock_style;
        if style_changed {
            self.deck.bake(p.dock_style);
        }
        self.profile = p;
        self.air();
        if matches!(id, 147 | 150) {
            return;
        }
        if id == 149 {
            self.claim_key(p.key);
            return;
        }
        if id == 148 {
            self.unsettle();
            return;
        }
        if (144..=146).contains(&id) {
            // Seen at once: a gust, or the last of it.
            self.next_vapor = Some(Instant::now());
            return;
        }
        if style_changed {
            self.tint_tasks();
        }
        self.arrange();
        if (p.motion != 0) != self.gpu.is_some() {
            self.init_display(h);
        } else if style_changed {
            self.mount(h, true);
        } else if self.reposition().is_err() {
            self.fallback(h);
        }
        unsafe {
            let areas = self.ink_areas();
            let at = self.source();
            if let Some(g) = &mut self.gpu {
                if g.move_widgets(&areas).is_err() {
                    self.fallback(h);
                    return;
                }
                if !self.reduced {
                    g.change(p.preset, at);
                }
                self.next_vapor = Some(Instant::now());
            } else {
                self.bake(h);
            }
            self.settle_clock(true);
            let _ = InvalidateRect(h, None, false);
        }
    }
    fn show_preview(&mut self, h: HWND) {
        let Some(i) = self.hot.filter(|i| *i >= FIRST && !self.private) else {
            return;
        };
        let src = self.tasks[i - FIRST].0;
        if !src.current() || !crate::desktop::allowed(src.hwnd) {
            return;
        }
        unsafe {
            let Ok(id) = DwmRegisterThumbnail(h, src.hwnd) else {
                return;
            };
            let thumb = Thumbnail { id };
            let Ok(dim) = DwmQueryThumbnailSourceSize(id) else {
                return;
            };
            let k = (208. / dim.cx.max(1) as f32).min(116. / dim.cy.max(1) as f32) * self.scale;
            let r = self.tiles[i].r;
            let x = (r.left + r.right) / 2;
            let b = r.top - (62. * self.scale) as i32;
            let half = (dim.cx as f32 * k * 0.5) as i32;
            if DwmUpdateThumbnailProperties(
                id,
                &DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                    rcDestination: RECT {
                        left: x - half,
                        right: x + half,
                        bottom: b,
                        top: b - (dim.cy as f32 * k) as i32,
                    },
                    fVisible: TRUE,
                    opacity: 255,
                    ..Default::default()
                },
            )
            .is_ok()
            {
                self.hover = thumb;
            }
        }
    }
    /// The pills on both sides of the dock.
    #[allow(clippy::too_many_arguments)]
    fn draw_strip(
        &self,
        samples: i32,
        scaled: &dyn Fn(RECT) -> RECT,
        text: &InkText<'_>,
        card: &dyn Fn(RECT, u32, u32, i32),
        band: &dyn Fn(RECT, i32, i32, i32, i32) -> RECT,
        visible: &dyn Fn(&RECT) -> bool,
        white: u32,
        gray: u32,
        dc: HDC,
    ) {
        let r = |i: usize| scaled(self.tiles[i].r);
        let px = |n: i32| (n as f32 * self.scale * samples as f32).round() as i32;
        let wide = |r: RECT| ((r.right - r.left) as f32 / px(1000) as f32 * 1000.).round() as i32;
        let warm = |i: usize| if self.hot == Some(i) { white } else { 0xd8d8d8 };
        for list in PILLS {
            let whole = scaled(self.pill(list));
            if whole.right > whole.left && visible(&whole) && !self.misty {
                card(whole, 0x1b1b1b, 0x505050, 40);
                // Without smoke nothing would show where the keys are.
                if self.keyed.is_some_and(|k| list.contains(&k)) {
                    card(band(whole, 3, 3, wide(whole) - 6, 38), 0x1b1b1b, white, 34);
                }
            }
        }
        let m = r(15);
        if self.tiles[17].r.right > 0 && visible(&m) {
            text(band(m, 13, 0, 24, 44), 16, self.tiles[15].icon, true, true, warm(15));
            let song = match self.song.as_str() {
                "" => "",
                // The pill has room for the title. The artist is in Today.
                s => s.split("  ·  ").next().unwrap_or(s),
            };
            let w = wide(m) - 42;
            let up = if self.progress > 0 && !self.song.is_empty() { 38 } else { 44 };
            text(band(m, 42, 0, w, up), 14, song, false, false, white);
            if self.progress > 0 && !self.song.is_empty() {
                card(band(m, 42, 31, w - 4, 2), 0x545454, 0x545454, 2);
                let done = ((w - 4) * self.progress / 100).max(2);
                card(band(m, 42, 31, done, 2), white, white, 2);
            }
        }
        if r(17).right > 0 && visible(&r(17)) {
            let glyph = if self.playing { "\u{e769}" } else { "\u{e768}" };
            text(band(r(17), 0, 0, 34, 44), 16, glyph, true, true, warm(17));
        }
        // Everything in a pill stands in the middle of it, measured and not
        // guessed. The number before each bit is the room in front of it.
        let flow = |whole: RECT, bits: &[(i32, Bit)]| {
            let width = |bit: &Bit| match bit {
                Bit::Word(v, _) => measure(dc, px(14), v),
                _ => px(16),
            };
            let total: i32 = bits.iter().map(|(gap, b)| px(*gap) + width(b)).sum();
            let mut x = whole.left + ((whole.right - whole.left - total) / 2).max(px(8));
            for (gap, bit) in bits {
                x += px(*gap);
                let w = width(bit);
                let at = RECT {
                    left: x,
                    right: (x + w + px(8)).min(whole.right - px(4)),
                    ..whole
                };
                match bit {
                    // The glyphs fill their square, a little air keeps them whole.
                    Bit::Glyph(g, ink) => {
                        let at = RECT {
                            left: x - px(4),
                            right: x + w + px(4),
                            ..whole
                        };
                        text(at, 16, g, true, true, *ink)
                    }
                    Bit::Brand(tool, grey) => {
                        let top = (whole.top + whole.bottom - w) / 2;
                        let ink = match crate::contrast::on() {
                            true => (crate::contrast::colors().text >> 8 & 255) as u8,
                            false => *grey,
                        };
                        brand(dc, *tool, x, top, w, ink)
                    }
                    Bit::Word(v, ink) => text(at, 14, v, false, false, *ink),
                }
                x += w;
            }
        };
        if self.tiles[17].r.right == 0 && visible(&m) {
            let [cpu, ram] = self.load.map(|n| format!("{n}%"));
            let ink = warm(15);
            flow(
                m,
                &[
                    (0, Bit::Glyph("\u{e950}", ink)),
                    (6, Bit::Word(&cpu, white)),
                    (16, Bit::Glyph("\u{e964}", ink)),
                    (6, Bit::Word(&ram, white)),
                ],
            );
        }
        let f = r(18);
        if f.right > f.left && visible(&f) {
            let words = self
                .usage
                .map(|(left, _)| left.map_or("–".into(), |n| format!("{n}%")));
            let known = self.usage.map(|(left, sure)| left.is_some() && sure);
            let grey = known.map(|k| if k { 226 } else { 140 });
            let ink = known.map(|k| if k { white } else { gray });
            flow(
                f,
                &[
                    (0, Bit::Brand(0, grey[0])),
                    (6, Bit::Word(&words[0], ink[0])),
                    (14, Bit::Brand(1, grey[1])),
                    (6, Bit::Word(&words[1], ink[1])),
                ],
            );
        }
        let (level, battery, alerts) = self.status;
        let s = r(14);
        if visible(&s) {
            let sound = match level {
                Some(0) => "\u{e74f}",
                Some(1..=32) => "\u{e993}",
                Some(33..=66) => "\u{e994}",
                _ => "\u{e767}",
            };
            // Eleven glyphs from empty to full.
            let cell = battery.map_or("\u{e83e}".into(), |n| {
                char::from_u32(0xe850 + (n as u32 + 5) / 10)
                    .unwrap_or('\u{e83f}')
                    .to_string()
            });
            let value = battery.map_or_else(|| "AC".into(), |n| format!("{n}%"));
            let ink = warm(14);
            flow(
                s,
                &[
                    (0, Bit::Glyph(self.link, ink)),
                    (12, Bit::Glyph(sound, ink)),
                    (12, Bit::Glyph(&cell, ink)),
                    (6, Bit::Word(&value, white)),
                ],
            );
        }
        let t = r(11);
        if visible(&t) {
            let code = self.flash.as_ref().is_some_and(|f| f.2);
            let bell = match &self.flash {
                // A code is copied.
                Some((glyph, ..)) if code && self.hot == Some(11) && *glyph == "\u{e8d7}" => {
                    "\u{e8c8}"
                }
                Some((glyph, ..)) => glyph,
                None if self.focus.is_some() && self.paused => "\u{e769}",
                None if self.focus.is_some() => "\u{e916}",
                None if alerts > 0 => "\u{ea8f}",
                None if self.veiled => "\u{e917}",
                None => "\u{e787}",
            };
            let label = if let Some((_, words, _)) = &self.flash {
                words.clone()
            } else if let Some(t) = self.focus {
                format!("{:02}:{:02}", t / 60, t % 60)
            } else {
                // The day, as on the leaf of a calendar. Under a window that
                // hides the large clock, the time.
                let t = unsafe { GetLocalTime() };
                let t = if self.bar.0 == 0 { sample_day() } else { t };
                let day = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"][t.wDayOfWeek as usize % 7];
                let day = if self.veiled {
                    format!("{:02}:{:02}", t.wHour, t.wMinute)
                } else {
                    format!("{day}, {}", t.wDay)
                };
                if alerts > 0 {
                    format!("{}  ·  {day}", alerts.min(99))
                } else {
                    day
                }
            };
            flow(
                t,
                &[
                    (0, Bit::Glyph(bell, warm(11))),
                    (8, Bit::Word(&label, white)),
                ],
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn draw_shell(
        &self,
        dc: HDC,
        samples: i32,
        demo: bool,
        text: &InkText<'_>,
        card: &dyn Fn(RECT, u32, u32, i32),
        band: &dyn Fn(RECT, i32, i32, i32, i32) -> RECT,
        white: u32,
        gray: u32,
    ) {
        let scale = self.scale * samples as f32;
        let scaled = |r: RECT| RECT {
            left: r.left * samples,
            right: r.right * samples,
            top: r.top * samples,
            bottom: r.bottom * samples,
        };
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let r = |i: usize| scaled(self.tiles[i].r);
        let dark = 0x1b1b1b;
        let edge = 0x3c3c3c;
// On live smoke the renderer has already condensed these panels.
        let plate = |r: RECT, fill, edge, radius| {
            if !self.misty {
                card(r, fill, edge, radius);
            }
        };
        let visible = |rect: &RECT| unsafe { RectVisible(dc, rect).as_bool() };
        let colors = |i| if self.hot == Some(i) { white } else { 0xd8d8d8 };
        // This pass also handles partial dock damage. Avoid allocating time,
        // date and media strings on the hot path below the clock.
        if !self.profile.dock_only && visible(&scaled(self.ink_areas()[0])) {
            let clock = r(0);
            let local = unsafe { GetLocalTime() };
            let (time, date) = if demo {
                ("09:41".to_string(), "Thứ bảy, 26 tháng 12".to_string())
            } else {
                (
                    format!("{:02}:{:02}", local.wHour, local.wMinute),
                    format!(
                        "{}, {} tháng {}",
                        [
                            "Chủ nhật",
                            "Thứ hai",
                            "Thứ ba",
                            "Thứ tư",
                            "Thứ năm",
                            "Thứ sáu",
                            "Thứ bảy"
                        ][local.wDayOfWeek as usize],
                        local.wDay,
                        local.wMonth
                    ),
                )
            };
            if !self.misty {
                text(band(clock, 0, 1, 264, 86), 84, &time, false, true, white);
            }
            text(
                band(clock, 0, 91, 264, 25),
                14,
                &date,
                false,
                true,
                colors(0),
            );
        }
        if !self.profile.dock_only {
            self.draw_strip(samples, &scaled, text, card, band, &visible, white, gray, dc);
        }
        let dock = scaled(self.dock_rect());
        if !visible(&scaled(self.dock_area())) {
            return;
        }
        if demo && std::env::args().any(|a| a == "--without-dock") {
            return;
        }
        let plain = crate::contrast::on();
        if !self.misty && (plain || !dock::rail(dc, dock, self.profile.dock_style)) {
            card(dock, dark, 0x505050, 40);
        }
        if !self.tasks.is_empty() {
            card(band(r(FIRST), -11, 10, 1, 24), 0x545454, 0x545454, 2);
        }
        // The one in the hand is in front of the others.
        let held = self.carry.filter(|c| c.live).map(|c| c.tile);
        let row = (0..self.tiles.len()).filter(|i| Self::dock(*i) && Some(*i) != held);
        for i in row.chain(held) {
            let tile = &self.tiles[i];
            let [cx, cy, size, d] = self.item_position(i);
            let zoom = if self.profile.magnify && !self.reduced {
                d
            } else {
                0.
            };
            let x = (cx * samples as f32).round() as i32;
            let y = (cy * samples as f32).round() as i32;
            let side = (size * samples as f32).round() as i32;
            let b = (side as f32 * 0.67).ceil() as i32;
            let halo = RECT {
                left: x - b,
                top: y - b,
                right: x + b,
                bottom: y + b,
            };
            if !self.misty && self.keyed == Some(i) {
                let t = scaled(tile.r);
                let whole = RECT {
                    left: t.left + px(1),
                    top: t.top + px(3),
                    right: t.right - px(1),
                    bottom: t.bottom - px(3),
                };
                card(whole, dark, white, 20);
            }
            if !self.gpu.as_ref().is_some_and(|g| g.retained(Self::slot(i))) && visible(&halo) {
                let weight = self.weight[i].value;
                if d.max(weight) > 0.01 && !plain {
                    dock::haze(dc, x, y, side, (d, weight));
                }
                let left = x - side / 2;
                let top = y - side / 2;
                let icon_rect = RECT {
                    left,
                    top,
                    right: left + side,
                    bottom: top + side,
                };
                if i >= FIRST {
                    let j = i - FIRST;
                    if let Some(art) = self.task_art[j].as_ref() {
                        dock::draw_task(dc, art, icon_rect, d);
                    } else if let Some(ico) = &self.icons[j] {
                        ico.draw(dc, left, top, side);
                    } else {
                        let name = if !self.private {
                            self.tasks[j].1.trim().chars().next()
                        } else {
                            None
                        };
                        card(
                            RECT {
                                left: left + px(2),
                                top: top + px(2),
                                right: icon_rect.right - px(2),
                                bottom: icon_rect.bottom - px(2),
                            },
                            0x414141,
                            0x717171,
                            17,
                        );
                        if let Some(ch) = name.filter(|ch| ch.is_alphanumeric()) {
                            text(
                                icon_rect,
                                (16. + 6. * zoom) as i32,
                                &ch.to_string(),
                                false,
                                true,
                                white,
                            );
                        } else {
                            text(icon_rect, 16, tile.icon, true, true, white);
                        }
                    }
                } else if (plain && i == 9) || !self.deck.draw(dc, i - 2, icon_rect, d) {
                    text(icon_rect, 20, tile.icon, true, true, white);
                }
            }
            if i >= FIRST {
                let minimized = self.tasks[i - FIRST].2;
                let mark = if minimized { 0x8a8a8a } else { white };
                let half = px(if minimized { 2 } else { 4 });
                // The icon may still be on its way, its mark is there already.
                let home = scaled(tile.r);
                let x = (home.left + home.right) / 2;
                card(
                    RECT {
                        left: x - half,
                        right: x + half,
                        top: dock.bottom - px(6),
                        bottom: dock.bottom - px(3),
                    },
                    mark,
                    mark,
                    4,
                );
            }
        }
        // Over live smoke this is a small panel of its own, words and all.
        if let Some((tag, name)) = self.tip().filter(|_| !self.misty) {
            let tag = scaled(tag);
            plate(tag, dark, edge, 30);
            text(tag, 14, &name, false, true, white);
        }
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;
    #[test]
    fn icons_make_room_for_the_one_in_the_hand() {
        let seats = [10., 50., 90., 130., 170.];
        assert_eq!(berths(&seats, 1, 0.), (1, vec![0.; 5]));
        assert_eq!(berths(&seats, 1, 18.).0, 1);
        assert_eq!(berths(&seats, 1, 85.), (3, vec![0., 0., -40., -40., 0.]));
        assert_eq!(berths(&seats, 4, -400.), (0, vec![40., 40., 40., 40., 0.]));
    }
    /// The dock is put into another order by hand. What was only lent by Windows
    /// becomes a pin when it stands among them, and no pin gets lost.
    #[test]
    fn a_row_put_together_by_hand_is_kept() {
        let dir = std::env::temp_dir().join(format!("aether-row-{}", std::process::id()));
        let file = dir.join("shelf-v1.bin");
        let mut shelf = shelf::Shelf::default();
        shelf.load(file.clone());
        let root = std::env::var("SystemRoot").unwrap();
        let of = |n: &str| workspace::desk_store::Key::at(format!(r"{root}\System32\{n}.exe"));
        for name in ["charmap", "taskmgr"] {
            assert!(shelf.toggle(of(name)).is_ok());
        }
        let old: Vec<_> = shelf.faces().collect();
        let mut deck = dock::Deck::load(0, old.clone());
        assert_eq!(deck.len(), 5);
        let names = |d: &dock::Deck| (0..5).map(|i| d.name(i).to_owned()).collect::<Vec<_>>();
        let mut want = names(&deck);
        // One of those that Windows brings goes in between the two pins.
        let row = deck.shift(3, 1);
        let one = want.remove(3);
        want.insert(1, one);
        assert_eq!(names(&deck), want);
        assert_eq!(row.len(), 3);
        shelf.line_up(&row).unwrap();
        assert_eq!(shelf.faces().count(), 3);
        assert!(old.iter().all(|f| shelf.faces().any(|n| n == *f)));
        // The same row is found again, from the file as well.
        let mut again = shelf::Shelf::default();
        again.load(file);
        let faces: Vec<_> = again.faces().collect();
        assert_eq!(faces, shelf.faces().collect::<Vec<_>>());
        let after = dock::Deck::load(0, faces);
        assert_eq!(after.len(), 5);
        let kept = |i: usize| after.name(i).to_ascii_lowercase();
        for i in [0, 2, 3, 4] {
            assert_eq!(kept(i), want[i].to_ascii_lowercase(), "place {i}");
        }
        // A row without one of the pins is refused.
        assert!(shelf.line_up(&row[1..]).is_err());
        assert_eq!(shelf.faces().count(), 3);
        // A pin that goes to the end takes all in front of it along.
        let row = dock::Deck::load(0, shelf.faces().collect()).shift(0, 4);
        assert_eq!(row.len(), 5);
        shelf.line_up(&row).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn an_icon_let_go_stays_where_it_is_for_the_eye() {
        let mut s = Scene::new(HWND(0), 1920, 1080);
        let names = |s: &Scene| (0..5).map(|i| s.deck.name(i).to_owned()).collect::<Vec<_>>();
        let places = |s: &Scene| {
            let one = |i| (s.deck.name(i).to_owned(), s.item_position(LINKS + i)[0]);
            let mut all: Vec<_> = (0..5).map(one).collect();
            all.sort_by(|a, b| a.0.cmp(&b.0));
            all
        };
        let run = |s: &mut Scene, n: usize| {
            for _ in 0..n {
                let now = s.last + Duration::from_millis(8);
                s.advance_ink(HWND(0), now, now);
            }
        };
        let row = s.tiles[2].r.top as f32 + 20.;
        let first = names(&s);
        let x = s.berth()[1];
        let take = |s: &mut Scene| {
            s.down = Some(LINKS + 1);
            s.carry = Some(Carry {
                tile: LINKS + 1,
                from: x,
                way: 0.,
                to: LINKS + 1,
                live: false,
            });
        };
        // A hand that shakes only presses.
        take(&mut s);
        assert!(!s.carry(x + 3., row) && !s.drop_icon(HWND(0)));
        let far = s.berth()[3] - x + 4.;
        for (up, moved) in [(0., true), (-400., false)] {
            take(&mut s);
            for i in 1..=12 {
                assert!(s.carry(x + far * i as f32 / 12., row + up) || i < 3);
                run(&mut s, 2);
            }
            assert!((s.item_position(LINKS + 1)[0] - x - far).abs() < 0.5);
            let (before, order) = (places(&s), names(&s));
            assert!(s.drop_icon(HWND(0)));
            for (a, b) in before.iter().zip(&places(&s)) {
                assert!(a.0 == b.0 && (a.1 - b.1).abs() < 0.5, "{a:?} {b:?}");
            }
            assert_eq!(names(&s) != order, moved);
            assert_eq!(s.row.take().is_some(), moved);
            run(&mut s, 200);
            assert!(s.slide.iter().all(|d| d.value == 0.));
        }
        let mut want = first;
        let one = want.remove(1);
        want.insert(3, one);
        assert_eq!(names(&s), want);
    }
    #[test]
    fn minimal_mode_hides_the_whole_strip_and_releases_its_targets() -> Result<()> {
        let mut s = Scene::new(HWND(0), 1280, 720);
        let center =
            |r: RECT| LPARAM((((r.top + r.bottom) / 2) << 16 | ((r.left + r.right) / 2)) as isize);
        s.profile.dock_only = true;
        for (i, tile) in s.tiles.iter().enumerate() {
            assert_eq!(s.hit(center(tile.r)), Scene::dock(i).then_some(i));
        }
        for area in s.ink_areas().iter().take(2) {
            assert!(s.ink(*area, true)?.output().iter().all(|v| *v == 0));
        }
        s.profile.dock_only = false;
        assert_eq!(s.hit(center(s.tiles[0].r)), Some(0));
        Ok(())
    }
    #[test]
    fn the_two_sides_of_the_dock_mirror_each_other() {
        for (count, idle) in [(0, true), (3, false), (5, true)] {
            let p = Profile::default();
            let mut s = Scene::new(HWND(0), 1536, 960);
            s.tiles = Scene::layout(1536, 960, 1., p, count, idle);
            s.tasks = (0..count)
                .map(|i| (arrange::Owner::demo(i), String::new(), false))
                .collect();
            let [media, limits, state, today] = PILLS.map(|l| s.pill(l));
            let dock = s.dock_rect();
            let row = [media, limits, dock, state, today];
            for w in row.windows(2) {
                assert_eq!(w[1].left - w[0].right, GAP, "{count} {w:?}");
            }
            for (a, b) in [(media, today), (limits, state)] {
                assert_eq!(a.right - a.left, b.right - b.left);
                // One unit when the dock is of odd width.
                assert!((a.left + b.right - 1536).abs() <= 1);
            }
        }
    }
    #[test]
    fn screen_space_tracks_dpi_and_keeps_a_small_dock() {
        for dpi in [96, 120, 144, 168, 192] {
            assert_eq!(Scene::ui_scale(3840, 2160, dpi), dpi as f32 / 96.);
        }
        let scale = Scene::ui_scale(1920, 1200, 120);
        let t = Scene::layout(1920, 1200, scale, Profile::default(), 3, false);
        let width = t.last().unwrap().r.right - t[2].r.left + (16. * scale).round() as i32;
        assert!(width <= 736);
        assert!((54..=56).contains(&(t[2].r.bottom - t[2].r.top)));
    }
    #[test]
    fn damage_repaints_the_same_ink_as_a_whole_strip() -> Result<()> {
        let mut s = Scene::new(HWND(0), 1920, 1200);
        for dpi in [96, 120, 144] {
            s.scale = Scene::ui_scale(s.width, s.height, dpi);
            s.arrange();
            let r = s.tiles[4].r;
            let dirty = Scene::icon_damage(r, s.scale, false);
            let strip = s.ink_areas()[2];
            s.density[4].value = 0.87;
            let mut a = s.ink(strip, true)?;
            let mut b = s.ink(dirty, true)?;
            let step = (strip.right - strip.left) as usize * 2;
            let w = (dirty.right - dirty.left) as usize;
            for i in 0..(dirty.bottom - dirty.top) as usize {
                let x = (dirty.left - strip.left) as usize;
                let row = (dirty.top - strip.top) as usize + i;
                for j in 0..w {
                    let left = a.output()[row * step + x + j];
                    let right = b.output()[i * w * 2 + j];
                    assert_eq!(left, right, "dpi={dpi}, y={i}, x={j}");
                }
            }
        }
        Ok(())
    }
    #[test]
    fn profile_tiles_never_overlap_and_fit_every_viewport() {
        for (w, h) in [
            (1280, 720),
            (1366, 768),
            (1080, 1920),
            (1920, 1080),
            (3440, 1440),
            (3840, 2160),
        ] {
            for mode in 0..4 {
                let mut p = Profile::default();
                p.select(mode);
                let sc = Scene::ui_scale(w, h, 144);
                for count in 0..=5 {
                    let tiles = Scene::layout(w, h, sc, p, count, count % 2 == 0);
                    assert_eq!(tiles.len(), FIRST + count);
                    for (i, a) in tiles.iter().map(|t| t.r).enumerate() {
                        assert!(a.left >= 0 && a.top >= 0 && a.right <= w && a.bottom <= h);
                        for b in tiles[i + 1..].iter().map(|t| t.r) {
                            assert!(
                                a.left >= b.right
                                    || a.right <= b.left
                                    || a.bottom <= b.top
                                    || a.top >= b.bottom,
                                "{w}x{h} {mode} {i}"
                            );
                        }
                    }
                }
            }
        }
    }
}
/// The evening that all previews show.
fn sample_day() -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: 2026,
        wMonth: 12,
        wDay: 26,
        wDayOfWeek: 6,
        wHour: 9,
        wMinute: 41,
        ..Default::default()
    }
}
