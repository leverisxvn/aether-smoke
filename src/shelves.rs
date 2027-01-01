//! What is kept, and the places to work in. The first panel holds words, files and
//! pictures. The second shows every place as a small screen with its windows on it.
use super::*;

/// The lists of what is kept, by number of their tab.
pub(in super::super) const WORDS: u8 = 4;
pub(in super::super) const PAPERS: u8 = 5;
pub(in super::super) const PICTURES: u8 = 6;
/// Rows and pictures on one page, and windows below the places.
pub(in super::super) const KEPT: usize = 9;
pub(in super::super) const HUNG: usize = 9;
pub(in super::super) const LYING: usize = 8;
pub(in super::super) const KEEP_SIZE: [i32; 2] = [440, 560];
pub(in super::super) const DESKS_SIZE: [i32; 2] = [596, 580];

#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Kept {
    pub rows: Vec<Thing>,
    /// How many there are of each kind.
    pub counts: [usize; 3],
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Thing {
    pub name: String,
    pub note: String,
    pub glyph: &'static str,
    /// Stays when others make room.
    pub stuck: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Places {
    pub desks: Vec<Desk>,
    /// Every open window, and whether it is meant.
    pub rows: Vec<(String, bool)>,
    pub undo: bool,
    /// Which plans these windows can have on this screen.
    pub plans: Vec<usize>,
    /// The place whose name is being written, and whether the next letter replaces it.
    pub naming: Option<(usize, String, bool)>,
}
/// A place to work in: its windows as parts of a screen from 0 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Desk {
    pub name: String,
    pub windows: Vec<Pane>,
    /// Files, folders and pages that belong to it.
    pub items: usize,
    /// All of it is on the screen, and can be put away.
    pub here: bool,
    /// On its way, and how far it is.
    pub busy: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Pane {
    pub at: [f32; 4],
    /// The number of its icon in the list of the panel.
    pub icon: Option<usize>,
    pub live: bool,
}
impl Board {
    /// Lists behind one another. The open one is named, the others are an icon and
    /// a number.
    pub(super) fn tabs(&mut self, y: i32, list: &[(u8, &str, &str, usize)], open: u8) {
        self.pane([16, y, 408, 36], CARD);
        let wide = 402 - 80 * (list.len() as i32 - 1);
        let mut x = 19;
        for &(id, glyph, name, n) in list {
            let on = open == id;
            let at = [x, y + 3, if on { wide } else { 80 }, 30];
            x += at[2];
            if on {
                self.fill(at, CHIP, LIGHT, 0.19);
            }
            let ink = if on { WHITE } else { GREY };
            let count = n.min(99);
            let label = match (on, n) {
                (true, 0) => name.into(),
                (true, _) => format!("{name}  {count}"),
                (_, 0) => String::new(),
                _ => count.to_string(),
            };
            // Centred together, as far as that can be told without measuring.
            let half = 14 + label.chars().count() as i32 * 4;
            let from = at[0] + at[2] / 2 - half;
            self.text([from, at[1], 24, 30], pen(16, ink).glyph(), glyph);
            let rest = [from + 30, at[1], at[0] + at[2] - from - 30, 30];
            self.text(rest, pen(14, ink).bold(), label);
            self.spot(at, CHIP, Act::Tab(id));
            self.is(Is::Choice(on));
        }
    }
    /// Which page of how many, at the lower right.
    pub(super) fn pager(&mut self, y: i32, page: usize, pages: usize) {
        if pages < 2 {
            return;
        }
        let right = self.size[0];
        let label = format!("{} / {pages}", page + 1);
        self.text([right - 116, y, 60, 36], pen(14, GREY).mid(), label);
        for (x, glyph, act) in [
            (right - 150, "\u{e76b}", Act::Turn(-1)),
            (right - 54, "\u{e76c}", Act::Turn(1)),
        ] {
            self.text([x, y, 34, 36], pen(12, WHITE).glyph(), glyph);
            self.spot([x, y, 34, 36], CHIP, act);
        }
    }
    /// Name of a panel, with what the hand is on or what was typed under it.
    fn title(&mut self, name: &str, k: &Look) {
        let wide = self.size[0] - 160;
        self.text([22, 16, wide, 28], pen(20, WHITE).bold(), name);
        let (ink, line) = if k.query.is_empty() {
            (GREY, k.hint.clone())
        } else {
            (WHITE, format!("\u{201c}{}\u{201d}", k.query))
        };
        self.text([22, 43, wide, 20], pen(14, ink), line);
    }
}
pub(in super::super) fn keep(k: &Look) -> Board {
    let mut b = Board {
        size: KEEP_SIZE,
        ..Default::default()
    };
    b.title("Khay", k);
    let tool = |b: &mut Board, x: i32, glyph: &str, act| {
        b.fill([x, 21, 38, 38], CHIP, LIGHT, 0.10);
        b.text([x, 21, 38, 38], pen(16, WHITE).glyph(), glyph);
        b.spot([x, 21, 38, 38], CHIP, act);
    };
    match k.tab {
        WORDS => tool(&mut b, 384, "\u{e77f}", Act::Take),
        PAPERS if k.kept.counts[1] > 0 => tool(&mut b, 384, "\u{e8c8}", Act::Gather),
        PICTURES => tool(&mut b, 384, "\u{e722}", Act::Page(11)),
        _ => {}
    }
    let [words, papers, pictures] = k.kept.counts;
    let list = [
        (WORDS, "\u{e8c8}", "Chữ", words),
        (PAPERS, "\u{e7b8}", "Tệp", papers),
        (PICTURES, "\u{e91b}", "Ảnh", pictures),
    ];
    b.tabs(76, &list, k.tab);
    let size = if k.tab == PICTURES { HUNG } else { KEPT };
    let pages = k.kept.rows.len().div_ceil(size).max(1);
    let page = k.page.min(pages - 1);
    let rows = k.kept.rows.iter().enumerate();
    for (slot, (i, row)) in rows.skip(page * size).take(size).enumerate() {
        let slot = slot as i32;
        if k.tab == PICTURES {
            let at = [16 + slot % 3 * 138, 124 + slot / 3 * 122, 132, 88];
            b.fill(at, CHIP, LIGHT, 0.08);
            b.marks.push(Mark::Photo(i, at, CHIP));
            let line = [at[0], at[1] + 90, 132, 20];
            b.text(line, pen(12, GREY).mid(), &*row.name);
            b.spot(at, CHIP, Act::App(i));
            continue;
        }
        let y = 122 + slot * 42;
        if k.tab == PAPERS {
            b.marks.push(Mark::Icon(i, 27, y + 7, 28, k.lit == Some(i)));
        } else {
            b.fill([24, y + 4, 34, 34], CHIP, LIGHT, 0.11);
            b.text([24, y + 4, 34, 34], pen(16, WHITE).glyph(), row.glyph);
        }
        let name = row.name.lines().next().unwrap_or_default();
        b.text([70, y, 220, 42], pen(14, WHITE), own(name));
        b.text([290, y, 92, 42], pen(12, GREY).right(), &*row.note);
        b.spot([18, y + 1, 370, 40], CHIP, Act::App(i));
        let (glyph, ink) = match (k.tab, row.stuck) {
            (PAPERS, _) => ("\u{e711}", GREY),
            (_, true) => ("\u{e840}", WHITE),
            _ => ("\u{e718}", 0x878787),
        };
        b.text([390, y + 4, 34, 34], pen(14, ink).glyph(), glyph);
        let at = [390, y + 4, 34, 34];
        if k.tab == PAPERS {
            b.spot(at, CHIP, Act::Drop(i));
        } else {
            b.spot(at, CHIP, Act::Stick(i));
            b.is(Is::Switch(row.stuck));
        }
    }
    if k.kept.rows.is_empty() {
        let (glyph, line) = match (k.query.is_empty(), k.tab) {
            (false, _) => ("\u{e721}", "Không tìm thấy"),
            (_, WORDS) => ("\u{e8c8}", "Khay tạm đang trống"),
            (_, PAPERS) => ("\u{e7b8}", "Kéo tệp vào dải để giữ ở đây"),
            _ => ("\u{e91b}", "Chưa có ảnh chụp nào"),
        };
        b.text([16, 260, 408, 44], pen(26, 0x878787).glyph(), glyph);
        b.text([16, 308, 408, 26], pen(14, GREY).mid(), line);
    }
    b.pager(510, page, pages);
    b
}
pub(in super::super) fn desks(k: &Look) -> Board {
    let mut b = Board {
        size: DESKS_SIZE,
        ..Default::default()
    };
    b.title("Không gian", k);
    let meant = k.places.rows.iter().filter(|r| r.1).count();
    let back = [540, 21, 38, 38];
    b.fill(back, CHIP, LIGHT, 0.10);
    let ink = if k.places.undo { WHITE } else { 0x747474 };
    b.text(back, pen(16, ink).glyph(), "\u{e7a7}");
    b.spot(back, CHIP, Act::Tidy);
    for (i, desk) in k.places.desks.iter().enumerate() {
        let x = 18 + i as i32 * 190;
        let at = [x, 78, 180, 172];
        b.pane(at, CARD);
        if desk.here {
            b.fill(at, CARD, LIGHT, 0.07);
        }
        // A small screen, as wide as the ones people have.
        let screen = [x + 10, 88, 160, 100];
        b.fill(screen, CHIP, LIGHT, 0.06);
        for w in &desk.windows {
            let part = |v: f32, whole: i32| (v.clamp(0., 1.) * whole as f32).round() as i32;
            let [l, t, dx, dy] = w.at;
            let cell = [
                screen[0] + 3 + part(l, 154),
                screen[1] + 3 + part(t, 94),
                (part(dx, 154) - 2).max(14),
                (part(dy, 94) - 2).max(12),
            ];
            // One at the very edge is still on the screen.
            let cell = [
                cell[0].min(screen[0] + 157 - cell[2]),
                cell[1].min(screen[1] + 97 - cell[3]),
                cell[2],
                cell[3],
            ];
            b.fill(cell, 6, LIGHT, if w.live { 0.34 } else { 0.14 });
            if let Some(icon) = w.icon {
                let d = (cell[2].min(cell[3]) - 8).clamp(12, 28);
                let [cx, cy] = [cell[0] + cell[2] / 2, cell[1] + cell[3] / 2];
                b.marks
                    .push(Mark::Icon(icon, cx - d / 2, cy - d / 2, d, w.live));
            }
        }
        let empty = desk.windows.is_empty();
        if empty {
            b.text(screen, pen(20, GREY).glyph(), "\u{e710}");
        }
        let naming = k.places.naming.as_ref().filter(|n| n.0 == i);
        if let Some((_, name, whole)) = naming {
            b.fill(
                [x + 10, 194, 160, 26],
                8,
                LIGHT,
                if *whole { 0.30 } else { 0.96 },
            );
            let ink = if *whole { WHITE } else { DARK };
            b.text([x + 18, 194, 144, 26], pen(14, ink).bold(), &**name);
        } else {
            b.text(
                [x + 14, 194, 126, 26],
                pen(14, WHITE).bold(),
                own(&desk.name),
            );
        }
        let note = match (&desk.busy, empty) {
            (Some(word), _) => word.clone(),
            (_, true) => match meant {
                0 => "Giữ cửa sổ đang mở".into(),
                n => format!("Giữ {n} cửa sổ đã chọn"),
            },
            _ if desk.here => format!("{} cửa sổ đang mở", desk.windows.len()),
            _ if desk.items > 0 => {
                format!("{} cửa sổ, {} mục", desk.windows.len(), desk.items)
            }
            _ => format!("{} cửa sổ", desk.windows.len()),
        };
        b.text([x + 14, 220, 126, 20], pen(12, GREY), note);
        b.spot(at, CARD, Act::Desk(i as u8));
        if !empty && naming.is_none() {
            b.text([x + 138, 203, 34, 34], pen(16, GREY).glyph(), "\u{e712}");
            b.spot([x + 138, 203, 34, 34], CHIP, Act::More(i as u8));
        }
    }
    b.text([22, 262, 300, 26], pen(14, WHITE).bold(), "Cửa sổ đang mở");
    if k.places.rows.len() > 1 {
        let all = meant == k.places.rows.len().min(arrange::MOST);
        let at = [540, 258, 34, 34];
        let ink = if all { WHITE } else { GREY };
        b.text(at, pen(16, ink).glyph(), "\u{e8b3}");
        b.spot(at, CHIP, Act::All);
        b.is(Is::Switch(all));
    }
    let pages = k.places.rows.len().div_ceil(LYING).max(1);
    let page = k.page.min(pages - 1);
    let rows = k.places.rows.iter().enumerate();
    for (slot, (i, (name, on))) in rows.skip(page * LYING).take(LYING).enumerate() {
        let (x, y) = (18 + slot as i32 % 2 * 284, 294 + slot as i32 / 2 * 44);
        let at = [x, y, 276, 40];
        if *on {
            b.pane(at, CHIP);
        }
        b.marks
            .push(Mark::Icon(i, x + 10, y + 8, 24, *on || k.lit == Some(i)));
        b.text([x + 44, y, 192, 40], pen(14, WHITE), own(name));
        let (glyph, ink) = if *on {
            ("\u{e73d}", WHITE)
        } else {
            ("\u{e739}", GREY)
        };
        b.text([x + 238, y, 34, 40], pen(16, ink).glyph(), glyph);
        b.spot(at, CHIP, Act::Mark(i));
        b.is(Is::Switch(*on));
    }
    if k.places.rows.is_empty() {
        let line = "Chưa mở cửa sổ nào";
        b.text([18, 350, 560, 30], pen(14, GREY).mid(), line);
    }
    b.pager(474, page, pages);
    // Small screens, from one window to six. A press shares the real one like that.
    for i in 0..plans::COUNT {
        let (x, y) = (18 + i as i32 * 56 + i as i32 / 5 * 2, 520);
        let on = k.places.plans.contains(&i);
        for (n, [l, t, r, below]) in plans::sketch(i).into_iter().enumerate() {
            let at = |v: f32, whole: f32| (v * whole).round() as i32;
            let (left, top) = (at(l, 46.), at(t, 32.));
            let cell = [
                x + 2 + left,
                y + 3 + top,
                at(r, 46.) - left - 2,
                at(below, 32.) - top - 2,
            ];
            let light = match (on, n) {
                (false, _) => 0.10,
                (true, 0) => 0.72,
                _ => 0.34,
            };
            b.fill(cell, 3, LIGHT, light);
        }
        if on {
            b.spot([x - 1, y - 2, 52, 40], CHIP, Act::Shape(i as u8));
        }
    }
    b
}
