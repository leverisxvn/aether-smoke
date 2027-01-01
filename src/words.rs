//! What Aether says, in the language of the person.
//!
//! The sources speak Vietnamese. A text is looked up in the one moment when it is drawn
//! or read aloud, so nothing else has to know that there are languages. What people and
//! other programs have named is marked with [`name`] and never touched.
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// It has no width and no glyph, and is taken off before anything is drawn.
const NAME: char = '\u{2060}';
static ENGLISH: AtomicBool = AtomicBool::new(false);
static TABLE: OnceLock<Table> = OnceLock::new();
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// What a number may be followed by without being a sentence.
const UNITS: [&str; 12] = [
    "B", "KB", "MB", "GB", "TB", "W", "Hz", "GHz", "ms", "KB/s", "MB/s", "GB/s",
];

pub fn choose(english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
}
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
/// The language of Windows itself. Whoever starts with Aether finds that one.
fn native() -> bool {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    unsafe { GetUserDefaultUILanguage() & 0x3ff != 0x2a }
}
fn file() -> Option<std::path::PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")?;
    Some(std::path::Path::new(&root).join("AetherSmoke/language.txt"))
}
/// The choice of the person. Who had a desktop before this could be chosen keeps the
/// language it had, and somebody new gets the one of Windows.
pub fn begin() {
    let Some(path) = file() else { return };
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    choose(match kept.trim() {
        "en" => true,
        "vi" => false,
        _ if path.with_file_name("desktop-v1.json").exists() => false,
        _ => {
            let english = native();
            keep(english);
            english
        }
    });
}
/// False when it could not be written. Then it holds until Aether ends.
pub fn keep(english: bool) -> bool {
    choose(english);
    let write = |p: std::path::PathBuf| {
        std::fs::create_dir_all(p.parent()?).ok()?;
        std::fs::write(p, if english { "en" } else { "vi" }).ok()
    };
    file().and_then(write).is_some()
}
/// A title, a file or a person. It stays as it is in every language.
pub fn name(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("{NAME}{text}")
}
/// The text as it is shown.
pub fn say(text: &str) -> Cow<'_, str> {
    if let Some(own) = text.strip_prefix(NAME) {
        return Cow::Borrowed(own);
    }
    if !english() || text.is_empty() {
        return if text.contains(NAME) {
            Cow::Owned(text.replace(NAME, ""))
        } else {
            Cow::Borrowed(text)
        };
    }
    translate(text)
}
fn hole_of(text: &str) -> Cow<'_, str> {
    match text.strip_prefix(NAME) {
        Some(own) => Cow::Borrowed(own),
        None => translate(text),
    }
}
/// In English, whatever the choice is. People type in both.
pub fn translate(text: &str) -> Cow<'_, str> {
    let table = TABLE.get_or_init(|| Table::read(include_str!("words.en.txt")));
    if let Some(&found) = table.exact.get(text) {
        return Cow::Borrowed(found);
    }
    if let Some(found) = table.shapes.iter().find_map(|s| s.fit(text)) {
        return Cow::Owned(found);
    }
    if figures(text) {
        return Cow::Owned(point(text));
    }
    if text.contains(NAME) {
        return Cow::Owned(text.replace(NAME, ""));
    }
    Cow::Borrowed(text)
}
/// Numbers and their units, nothing else.
fn figures(text: &str) -> bool {
    let number = |w: &str| {
        let w = w.trim_start_matches(['+', '-', '−']);
        w.starts_with(|c: char| c.is_ascii_digit())
    };
    text.contains(',')
        && text
            .split_whitespace()
            .all(|w| number(w) || UNITS.contains(&w))
}
/// A comma between two digits is a point in English.
fn point(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let digit = |i: usize| all.get(i).is_some_and(char::is_ascii_digit);
    let turn = |(i, &c): (usize, &char)| {
        let between = c == ',' && i > 0 && digit(i - 1) && digit(i + 1);
        if between { '.' } else { c }
    };
    all.iter().enumerate().map(turn).collect()
}
struct Table {
    exact: HashMap<&'static str, &'static str>,
    /// With holes. The one that says most by itself comes first.
    shapes: Vec<Shape>,
}
struct Shape {
    parts: Vec<&'static str>,
    out: &'static str,
}
impl Table {
    fn read(text: &'static str) -> Self {
        let mut table = Self {
            exact: HashMap::new(),
            shapes: vec![],
        };
        let lines = text.lines().filter(|l| !l.starts_with("//"));
        let open = |t: &'static str| match t.contains("\\n") {
            true => &*t.replace("\\n", "\n").leak(),
            false => t,
        };
        for (from, to) in lines.filter_map(|l| l.split_once('=')) {
            let (from, to) = (open(from), open(to));
            if from.contains("{}") {
                let parts = from.split("{}").collect();
                table.shapes.push(Shape { parts, out: to });
            } else {
                table.exact.insert(from, to);
            }
        }
        let own = |s: &Shape| s.parts.iter().map(|p| p.len()).sum::<usize>();
        table.shapes.sort_by_key(|s| std::cmp::Reverse(own(s)));
        table
    }
}
impl Shape {
    fn fit(&self, text: &str) -> Option<String> {
        let (first, rest) = self.parts.split_first()?;
        let mut left = text.strip_prefix(first)?;
        let mut holes = vec![];
        for (i, part) in rest.iter().enumerate() {
            let last = i + 1 == rest.len();
            let at = if last {
                left.ends_with(part).then(|| left.len() - part.len())?
            } else {
                left.find(part)?
            };
            if at == 0 {
                return None;
            }
            holes.push(&left[..at]);
            left = &left[at + part.len()..];
        }
        let mut out = String::with_capacity(text.len());
        let (mut holes, mut one) = (holes.into_iter(), false);
        let mut to = self.out;
        while let Some(at) = to.find(['{', '(']) {
            out.push_str(&to[..at]);
            to = &to[at..];
            if let Some(after) = to.strip_prefix("{}") {
                let hole = holes.next()?;
                one = hole == "1";
                out.push_str(&hole_of(hole));
                to = after;
            } else if let Some(after) = to.strip_prefix("{M}") {
                let month: usize = holes.next()?.parse().ok()?;
                out.push_str(MONTHS.get(month.checked_sub(1)?)?);
                to = after;
            } else if let Some(after) = to.strip_prefix("(s)") {
                out.push_str(if one { "" } else { "s" });
                to = after;
            } else {
                out.push_str(&to[..1]);
                to = &to[1..];
            }
        }
        out.push_str(to);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_text_is_found_whole_with_holes_and_as_a_number() {
        let en = |t: &str| translate(t).into_owned();
        assert_eq!(en("Tệp"), "Files");
        assert_eq!(en("6 mục"), "6 items");
        assert_eq!(en("1 mục"), "1 item");
        assert_eq!(en("Tháng 12, 2026"), "December 2026");
        assert_eq!(en("1,2 MB   19/12/2026"), "1.2 MB   19/12/2026");
        assert_eq!(en("-8,1 W"), "-8.1 W");
        assert_eq!(en("2  ·  T7, 26"), "2  ·  Sat 26");
        // Neither a name nor a number with a word is touched.
        assert_eq!(en("Dự án 1,2"), "Dự án 1,2");
        assert_eq!(say(&name("Nhạc")), "Nhạc");
        assert!(name("").is_empty());
    }
    #[test]
    fn a_hole_is_said_in_the_same_language() {
        assert_eq!(translate("5 phút trước"), "5 min ago");
        let one = format!("Tắt thì: {}", name("Nhạc"));
        assert_eq!(translate(&one), "If off: Nhạc");
        assert_eq!(say("5 phút trước"), "5 phút trước");
        assert_eq!(say(&one), "Tắt thì: Nhạc");
    }
    /// Texts between quotes, with holes filled in. No tests and no comments.
    fn texts(source: &str) -> Vec<String> {
        let source = source.split("\nmod tests {").next().unwrap();
        let mut found = vec![];
        for line in source.lines() {
            let mut rest = line.trim_start().replace("'\"'", "").replace("\\\"", "'");
            if rest.starts_with("//") {
                continue;
            }
            while let Some((_, after)) = rest.split_once('"') {
                let Some((text, after)) = after.split_once('"') else {
                    break;
                };
                let mut whole = String::new();
                let mut left = text;
                while let Some((a, b)) = left.split_once('{') {
                    whole.push_str(a);
                    whole.push('7');
                    left = b.split_once('}').map_or("", |(_, b)| b);
                }
                found.push(whole + left);
                rest = after.to_owned();
            }
        }
        found
    }
    /// Whoever adds a sentence and forgets the other language hears of it here.
    #[test]
    fn every_sentence_has_its_english() {
        // Accents that no English word has.
        let foreign = |t: &str| {
            t.chars().any(|c| {
                matches!(c, 'à'..='ỹ' | 'À'..='Ỹ') && !matches!(c, '×' | '÷') && c.is_alphabetic()
            })
        };
        // What people type is understood in Vietnamese in every language, and the
        // pictures for the documents have names in them.
        const TYPED: [&str; 8] = [
            "cửa sổ",
            "ứng dụng",
            "cài đặt",
            "đây",
            "này",
            "thông báo",
            "bàn",
            "mã ",
        ];
        // Names of the files and programs in the pictures of the apps.
        const SAMPLES: [&str; 27] = [
            "Kế hoạch 2027",
            "Cảnh 1.mp4",
            "Kịch bản lần 4",
            "Phim ngắn",
            "Núi buổi sớm",
            "Sương trên bến",
            "Trước đó chỉ có tiếng nước",
            "Mua thêm pin",
            "lịch quay",
            "Lịch quay",
            "Bản dựng",
            "Cảnh quay",
            "Hậu trường",
            "Poster dọc",
            "Nháp giới thiệu",
            "Nhạc nền",
            "Hợp đồng",
            "Phông chữ",
            "ghi chú.txt",
            "Cảnh 2 thử",
            "Cảnh 10 thử",
            "Dựng phim",
            "Nghe nhạc",
            "Máy in cũ",
            "Soạn mã",
            "Trò chuyện",
            "Đồng bộ",
        ];
        let shown = [
            ("agents", include_str!("agents.rs")),
            ("arrange", include_str!("arrange.rs")),
            ("boards", include_str!("boards.rs")),
            ("burden", include_str!("burden.rs")),
            ("controls", include_str!("controls.rs")),
            ("displays", include_str!("displays.rs")),
            ("filing", include_str!("filing.rs")),
            ("folders", include_str!("folders.rs")),
            ("guests", include_str!("guests.rs")),
            ("events", include_str!("events.rs")),
            ("host", include_str!("bin/aether-shell.rs")),
            ("keys", include_str!("host.rs")),
            ("keeping", include_str!("keeping.rs")),
            ("inbox", include_str!("inbox.rs")),
            ("island", include_str!("island.rs")),
            ("ledger", include_str!("ledger.rs")),
            ("menu", include_str!("menu.rs")),
            ("pins", include_str!("pins.rs")),
            ("portals", include_str!("portals.rs")),
            ("search", include_str!("search.rs")),
            ("seat", include_str!("seat.rs")),
            ("shelf", include_str!("shelf.rs")),
            ("shell", include_str!("shell.rs")),
            ("shelves", include_str!("shelves.rs")),
            ("shots", include_str!("shots.rs")),
            ("snip", include_str!("snip.rs")),
            ("startup", include_str!("startup.rs")),
            ("stash", include_str!("stash.rs")),
            ("strip", include_str!("surface_style.rs")),
            ("spoken", include_str!("spoken.rs")),
            ("usage", include_str!("usage.rs")),
            ("vapor_ui", include_str!("vapor_ui.rs")),
            ("windows_feed", include_str!("windows_feed.rs")),
            ("workspace", include_str!("workspace.rs")),
            ("suite", include_str!("suite.rs")),
            ("app/book", include_str!("app/book.rs")),
            ("app/clip", include_str!("app/clip.rs")),
            ("app/dir", include_str!("app/dir.rs")),
            ("app/files", include_str!("app/files.rs")),
            ("app/list", include_str!("app/list.rs")),
            ("app/look", include_str!("app/look.rs")),
            ("app/mod", include_str!("app/mod.rs")),
            ("app/notes", include_str!("app/notes.rs")),
            ("app/pen", include_str!("app/pen.rs")),
            ("app/play", include_str!("app/play.rs")),
            ("app/record", include_str!("app/record.rs")),
            ("app/reel", include_str!("app/reel.rs")),
            ("app/stage", include_str!("app/stage.rs")),
            ("app/serve", include_str!("app/serve.rs")),
            ("app/hold", include_str!("app/hold.rs")),
            ("app/tasks", include_str!("app/tasks.rs")),
            ("app/count", include_str!("app/count.rs")),
            ("app/sum", include_str!("app/sum.rs")),
            ("app/text", include_str!("app/text.rs")),
            ("app/zip", include_str!("app/zip.rs")),
            ("haul", include_str!("haul.rs")),
        ];
        let mut lost = vec![];
        for (file, source) in shown {
            // Samples stand at the end of the panels.
            let source = source.replace("\npub(super) fn sample_", "\nfn sample_");
            let source = source.split("\nfn sample_").next().unwrap();
            // Units and signs are typed: only whole sentences are shown there.
            let source = source.split("\n#[cfg(test)]").next().unwrap();
            let typed = |t: &str| {
                file == "app/sum" && !t.starts_with(|c: char| c.is_uppercase() || c == '“')
                    || matches!(t, "xʸ" | "π" | "phân số")
            };
            for text in texts(source).iter().filter(|t| foreign(t) && !typed(t)) {
                let sample = file.starts_with("app/") && SAMPLES.iter().any(|s| text.contains(s));
                if foreign(&translate(text)) && !sample && !TYPED.contains(&text.as_str()) {
                    lost.push(format!("{file}: {text}"));
                }
            }
        }
        assert!(lost.is_empty(), "{}", lost.join("\n"));
    }
}
