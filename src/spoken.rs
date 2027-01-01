//! A panel in words. Everything that can be pressed gets a name out of what is written on
//! it, and what is only written can be read as well.
use super::boards::{Act, Board, Cell, Look, Mark, Spot, caption};
use super::*;
use crate::reader::{Part, Role, key};

/// Product marks that stand for a name.
const BRANDS: [&str; 3] = ["Codex", "Claude", "Antigravity"];
/// Glyphs that say something by themselves.
fn sign(glyph: &str) -> &'static str {
    match glyph {
        "\u{e8fb}" => "đang dùng",
        "\u{e72e}" => "có khóa",
        _ => "",
    }
}
/// What cannot be told from one of its kind by what it does alone.
fn listed(act: Act) -> bool {
    matches!(
        act,
        Act::App(_)
            | Act::Clip(_)
            | Act::Task(_)
            | Act::Net(_)
            | Act::Gadget(_)
            | Act::Out(_)
            | Act::Voice(_)
            | Act::Hush(_)
            | Act::Place(_)
            | Act::Mark(_)
            | Act::Stick(_)
            | Act::Drop(_)
    )
}
fn inside([x, y, w, h]: Cell, c: Cell) -> bool {
    let (u, v) = (c[0] + c[2] / 2, c[1] + c[3] / 2);
    (x..x + w).contains(&u) && (y..y + h).contains(&v)
}
/// Where something is typed: its place, its name and what is in it by now.
fn field(kind: usize, k: &Look) -> Option<(Cell, &'static str, Option<String>)> {
    if k.about.is_some() {
        return None;
    }
    let query = || (!k.query.is_empty()).then(|| k.query.clone());
    match kind {
        START => Some(([18, 18, 580, 46], "Tìm", Some(query().unwrap_or_default()))),
        FILES => match &k.files.naming {
            Some(n) => Some(([212, 444, 456, 40], "Tên mới", Some(n.stem.clone()))),
            None => Some((
                [540, 16, 204, 36],
                "Tìm ở đây",
                Some(query().unwrap_or_default()),
            )),
        },
        KEEP => Some((
            [22, 43, 280, 20],
            "Tìm trong khay",
            Some(query().unwrap_or_default()),
        )),
        DESKS => k.places.naming.as_ref().map(|(i, name, _)| {
            let x = 28 + *i as i32 * 190;
            ([x, 194, 160, 26], "Tên mới", Some(name.clone()))
        }),
        // Nobody reads a password aloud.
        STATUS if k.secret.is_some() => Some(([48, 154, 272, 44], "Mật khẩu", None)),
        _ => None,
    }
}
pub(super) const FIELD: &str = "field";
/// The volume of a program is called after it, and a mode after itself.
fn meant(act: Act, k: &Look, s: &State) -> String {
    let name = |i: u8| {
        let hidden = format!("Ứng dụng {}", i + 1);
        let voice = k.voices.get(i as usize).filter(|_| !s.share);
        voice.map_or(hidden, |v| v.0.clone())
    };
    let say = |t: &str| crate::words::say(t).into_owned();
    match act {
        Act::Voice(i) => format!("{}, {}", say("Âm lượng"), name(i)),
        Act::Hush(i) => format!("{}, {}", say("Tắt tiếng"), name(i)),
        Act::Mode(i) => say(["Tiết kiệm", "Cân bằng", "Nhanh"][usize::from(i.min(2))]),
        Act::Wifi(_) => "Wi-Fi".into(),
        Act::Blue(_) => "Bluetooth".into(),
        Act::Turn(d) => say(if d < 0 { "Trang trước" } else { "Trang sau" }),
        Act::Home(i) => format!("{} {}", say(caption(act, s)), i + 1),
        // Under a picture there is only the day it was taken.
        Act::App(i) if k.tab == boards::PICTURES && i < k.kept.rows.len() => {
            format!("{} {}", say("Ảnh"), k.kept.rows[i].name)
        }
        Act::Place(_) | Act::App(_) | Act::Desk(_) => String::new(),
        Act::Stick(i) | Act::Drop(i) => {
            let row = k.kept.rows.get(i).map_or("", |r| &r.name);
            let row = row.lines().next().unwrap_or_default();
            format!("{} {row}", say(caption(act, s)))
        }
        Act::More(i) => {
            let desk = k.places.desks.get(usize::from(i));
            let name = desk.map_or("", |d| &d.name);
            format!("{}, {}", say(caption(act, s)), say(name))
        }
        Act::Guest(n) => {
            let guest = k.guests.iter().find(|g| g.0 == n);
            guest.map_or(String::new(), |g| g.1.clone())
        }
        Act::Mark(i) => {
            let file = k.files.rows.get(i).map(|r| &*r.name);
            let window = k.places.rows.get(i).map(|r| &*r.0);
            let row = file.or(window).unwrap_or_default();
            format!("{} {row}", say(caption(act, s)))
        }
        act => say(caption(act, s)),
    }
}
/// What a row of choices is about. Next to them on the panel there is only a glyph.
fn about(act: Act) -> &'static str {
    match act {
        Act::Style(136..=138) => "Chuyển động",
        Act::Style(140..=142) => "Kiểu dock",
        Act::Style(144..=146) => "Gió",
        Act::Style(151 | 152) => "Ngôn ngữ",
        Act::Mode(_) => "Nguồn điện",
        Act::Rate(_) => "Tần số quét",
        Act::Size(..) => "Độ phân giải",
        _ => "",
    }
}
/// The parts of a panel, and which spot each of them is. Places are in the units of
/// the board.
pub(super) fn parts(b: &Board, kind: usize, k: &Look, s: &State) -> Vec<(Part, Option<usize>)> {
    let field = field(kind, k);
    // A word belongs to the smallest spot it lies in.
    let owner = |c: Cell| {
        let spots = b.spots.iter().enumerate();
        let over = spots.filter(|(_, s)| inside(s.at, c));
        over.min_by_key(|(_, s)| s.at[2] * s.at[3]).map(|(i, _)| i)
    };
    let mut words: Vec<Vec<String>> = vec![vec![]; b.spots.len()];
    let mut out = vec![];
    if let Some((at, name, value)) = &field {
        out.push((
            Part {
                key: key(FIELD),
                name: crate::words::say(name).into_owned(),
                hint: String::new(),
                role: Role::Edit(value.clone()),
                at: *at,
            },
            None,
        ));
    }
    for mark in &b.marks {
        let at = mark.bounds();
        if field.as_ref().is_some_and(|f| inside(f.0, at)) {
            continue;
        }
        let word = match mark {
            Mark::Text(_, pen, t) if pen.glyph => crate::words::say(sign(t)).into_owned(),
            Mark::Text(_, _, t) => crate::words::say(t).trim().to_owned(),
            Mark::Brand(i, ..) => BRANDS[*i % 3].to_owned(),
            _ => continue,
        };
        // The line that names what the hand is on would say everything twice.
        let echo = matches!(mark, Mark::Text(_, _, t) if !k.hint.is_empty() && *t == k.hint);
        // The slider under it is called the same.
        let voice = kind == STATUS && k.sub == 3 && k.voices.iter().any(|v| v.0 == word);
        if word.is_empty() || echo || voice {
            continue;
        }
        match owner(at) {
            // A lock on a button that locks is not a state.
            Some(i) if matches!(mark, Mark::Text(_, pen, _) if pen.glyph) => {
                if listed(b.spots[i].act) {
                    words[i].push(word);
                }
            }
            Some(i) => words[i].push(word),
            // A dash or a glyph alone says nothing.
            None if matches!(mark, Mark::Text(_, pen, _) if pen.glyph) => {}
            None if !word.chars().any(char::is_alphanumeric) => {}
            None => out.push((
                Part {
                    key: key(("line", at[0], at[1])),
                    name: word,
                    hint: String::new(),
                    role: Role::Text,
                    at,
                },
                None,
            )),
        }
    }
    for (i, Spot { at, act, is, .. }) in b.spots.iter().enumerate() {
        let level = match act {
            Act::Level => k.level,
            Act::Light => k.machine.light,
            Act::Voice(i) => k.voices.get(*i as usize).map(|v| v.1),
            Act::Song => {
                let track = &s.track_info;
                let part = u64::from(track.position) * 100 / u64::from(track.length.max(1));
                Some(part.min(100) as u8)
            }
            _ => None,
        };
        let what = meant(*act, k, s);
        // Brands and their numbers are pairs. Everything else is a list.
        let mut line = String::new();
        for w in &words[i] {
            if !line.is_empty() {
                line += if BRANDS.iter().any(|b| line.ends_with(b)) {
                    " "
                } else {
                    ", "
                };
            }
            line += w;
        }
        // The glyph beside a value says what the value is of.
        let bare = !line.chars().any(char::is_alphabetic);
        let of = matches!(act, Act::Sub(1 | 4) | Act::Quiet)
            || matches!(act, Act::Open(uri) if uri.starts_with("ms-settings:network"));
        let own = matches!(
            act,
            Act::Voice(_) | Act::Hush(_) | Act::Mark(_) | Act::Stick(_) | Act::Drop(_)
        );
        let (name, hint) = match () {
            _ if level.is_some() || line.is_empty() || own => (what, String::new()),
            _ if what.is_empty() || what == line => (line, String::new()),
            _ if bare || of => (format!("{what}, {line}"), String::new()),
            _ => (line, what),
        };
        let hint = match hint.is_empty() {
            true => crate::words::say(about(*act)).into_owned(),
            false => hint,
        };
        let id = if listed(*act) {
            let debug = format!("{act:?}");
            key((debug.split('(').next().unwrap_or_default(), &name))
        } else {
            key(format!("{act:?}"))
        };
        let role = level.map_or(Role::Button(*is), Role::Slider);
        out.push((
            Part {
                key: id,
                name,
                hint,
                role,
                at: *at,
            },
            Some(i),
        ));
    }
    // From top to bottom, a line from left to right, as one would read it.
    out.sort_by_key(|(p, _)| (p.key != key(FIELD), (p.at[1] + p.at[3] / 2) / 24, p.at[0]));
    // Words on one line are one thing to hear.
    let row = |p: &Part| (p.at[1] + p.at[3] / 2) / 24;
    let mut lines: Vec<(Part, Option<usize>)> = vec![];
    for (p, spot) in out {
        match lines.last_mut() {
            Some((last, None))
                if p.role == Role::Text && last.role == Role::Text && row(last) == row(&p) =>
            {
                if last.name != p.name {
                    last.name = format!("{}, {}", last.name, p.name);
                }
                let right = (last.at[0] + last.at[2]).max(p.at[0] + p.at[2]);
                last.at[2] = right - last.at[0];
            }
            _ => lines.push((p, spot)),
        }
    }
    let out = lines;
    let mut only: Vec<Part> = out.iter().map(|p| p.0.clone()).collect();
    crate::reader::tell_apart(&mut only);
    only.into_iter()
        .zip(out)
        .map(|(p, (_, i))| (p, i))
        .collect()
}
/// Everything a board says, as one line.
pub(super) fn line(b: &Board) -> String {
    let words = b.marks.iter().filter_map(|m| match m {
        Mark::Text(_, pen, t) if !pen.glyph => Some(crate::words::say(t).trim().to_owned()),
        Mark::Brand(i, ..) => Some(BRANDS[*i % 3].to_owned()),
        _ => None,
    });
    let words: Vec<String> = words.filter(|w| !w.is_empty()).collect();
    words.join(", ")
}
/// What a panel is called, and the page of it that is open.
pub(super) fn title(kind: usize, k: &Look) -> &'static str {
    match (kind, k.sub) {
        (START, _) => "Mở ứng dụng",
        (STATUS, 1) => "Wi-Fi",
        (STATUS, 2) => "Bluetooth",
        (STATUS, 3) => "Âm thanh",
        (STATUS, 4) => "Màn hình và nguồn",
        (STATUS, 5) => "Diện mạo",
        (STATUS, 6) => "Phiên làm việc",
        (STATUS, 10) => "Khay hệ thống",
        (STATUS, 11) => "Chọn bầu trời",
        (STATUS, _) => "Điều khiển",
        (SWITCH, _) => "Các cửa sổ",
        (TODAY, _) => "Hôm nay",
        (USAGE, _) => "Hạn mức AI",
        (VITALS, 7) => "RAM theo ứng dụng",
        (VITALS, 8) => "Khởi động cùng máy",
        (VITALS, 9) => "Dịch vụ chạy ngầm",
        (VITALS, _) => "Hiệu năng",
        (FILES, _) => "Tệp",
        (KEEP, _) => "Khay",
        (DESKS, _) => "Không gian làm việc",
        _ => "Menu",
    }
}
