//! Local ranking only. No query text is ever used as a launch target.
use super::{Action, Entry, calculation, duration, timer};
pub(crate) fn fold(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut gap = false;
    for c in input.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            '\u{300}'..='\u{36f}' => continue,
            c if c.is_alphanumeric() => c,
            _ => {
                gap = true;
                continue;
            }
        };
        if gap && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
        gap = false;
    }
    out
}
// A single substitution, insertion, deletion or adjacent swap.
// Short tokens and numbers must match without edit distance.
fn near(a: &str, b: &str) -> bool {
    if !(4..=48).contains(&a.len())
        || a.len().abs_diff(b.len()) > 1
        || !a.bytes().chain(b.bytes()).all(|v| v.is_ascii_alphabetic())
    {
        return false;
    }
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if a.len() > b.len() {
        return a[i + 1..] == b[i..];
    }
    if b.len() > a.len() {
        return a[i..] == b[i + 1..];
    }
    i == a.len()
        || a[i + 1..] == b[i + 1..]
        || (i + 1 < a.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..])
}
pub(crate) fn rank(query: &str, name: &str) -> Option<u16> {
    if query.is_empty() || query == name {
        return Some(0);
    }
    if name.starts_with(query) {
        return Some(10);
    }
    if name.split_whitespace().any(|w| w == query) {
        return Some(12);
    }
    if name.contains(query) {
        return Some(25);
    }
    if query.len() >= 2
        && !query.contains(' ')
        && name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(query.chars().count())
            .eq(query.chars())
    {
        return Some(18);
    }
    let mut penalty = 0;
    for term in query.split_whitespace() {
        if name.split_whitespace().any(|w| w.starts_with(term)) {
            continue;
        }
        if name.contains(term) {
            penalty += 6;
            continue;
        }
        if name.split_whitespace().any(|w| near(term, w)) {
            penalty += 32;
            continue;
        }
        return None;
    }
    // A complete multi-word name beats a substring in a longer title,
    // including when the user's words are reversed.
    let base = if query.len() == name.len()
        && query.contains(' ')
        && query
            .split_whitespace()
            .all(|q| name.split_whitespace().any(|w| q == w))
    {
        6
    } else {
        16
    };
    Some(base + penalty)
}
pub fn filter_titles(query: &str, rows: &[Entry]) -> Vec<Entry> {
    let q = fold(query);
    if !query.trim().is_empty() && q.is_empty() {
        return rows
            .iter()
            .filter(|r| r.name.contains(query.trim()))
            .cloned()
            .collect();
    }
    let mut found = rows
        .iter()
        .filter_map(|e| Some((rank(&q, &fold(&e.name))?, e)))
        .collect::<Vec<_>>();
    found.sort_by_key(|p| p.0);
    found.into_iter().map(|p| p.1.clone()).collect()
}
const SETTINGS: [(&str, &str, &str); 7] = [
    ("Ngày và giờ", "time date clock", "ms-settings:dateandtime"),
    (
        "Âm thanh",
        "audio volume sound loa am luong",
        "ms-settings:sound",
    ),
    (
        "Màn hình",
        "display screen do sang do phan giai",
        "ms-settings:display",
    ),
    ("Bluetooth", "devices ket noi", "ms-settings:bluetooth"),
    ("Wi-Fi", "wifi network mang", "ms-settings:network-wifi"),
    ("Thông báo", "notifications", "ms-settings:notifications"),
    ("Bộ nhớ", "storage dung luong", "ms-settings:storagesense"),
];
#[cfg(test)]
pub fn search(query: &str, windows: &[Entry], apps: &[Entry]) -> Vec<Entry> {
    find(query, windows, apps, &[])
}
#[derive(PartialEq, Clone, Copy)]
enum Scope {
    All,
    Window,
    App,
    Setting,
    Desk,
    Notification,
    Related,
    Command,
}
#[cfg(test)]
pub fn find(
    query: &str,
    windows: &[Entry],
    apps: &[Entry],
    desks: &[(Entry, String)],
) -> Vec<Entry> {
    contextual(query, windows, apps, desks, Context::default())
}
#[derive(Default)]
pub struct Context<'a> {
    pub related: &'a [Action],
    pub unread: usize,
    pub timer_paused: Option<bool>,
    pub recent: &'a [Action],
    pub alerts: &'a [Entry],
}
pub fn contextual(
    query: &str,
    windows: &[Entry],
    apps: &[Entry],
    desks: &[(Entry, String)],
    ctx: Context<'_>,
) -> Vec<Entry> {
    use Scope::*;
    let lower = query.trim().to_lowercase();
    let (scope, raw) = match lower.split_once(':') {
        Some(("win" | "window" | "cửa sổ" | "cua so", r)) => (Window, r),
        Some(("app" | "ứng dụng" | "ung dung", r)) => (App, r),
        Some(("set" | "settings" | "cài đặt" | "cai dat", r)) => (Setting, r),
        Some(("here" | "day" | "đây" | "này" | "nay", r)) => (Related, r),
        Some(("n" | "tb" | "inbox" | "thông báo" | "thong bao", r)) => (Notification, r),
        Some(("ws" | "workspace" | "bàn" | "ban", r)) => (Desk, r),
        _ if lower.starts_with('>') => (Command, &lower[1..]),
        _ => (All, lower.as_str()),
    };
    let raw = raw.trim();
    let mut items = Vec::new();
    if matches!(scope, All | Command) {
        if let Some(seconds) = timer(raw) {
            return vec![Entry::new(
                format!("Bắt đầu  {}", duration(seconds)),
                "Hẹn giờ",
                Action::Timer(seconds),
            )];
        }
        if let Some(answer) = calculation(raw) {
            return vec![Entry::new(
                format!("=  {answer}"),
                "Sao chép",
                Action::Copy(answer),
            )];
        }
    }
    let q = fold(raw);
    let mut add = |kind: Scope, e: &Entry, aliases: &str, priority: u16| {
        let related = ctx.related.iter().position(|a| a == &e.action);
        let recent = ctx.recent.iter().position(|a| a == &e.action);
        if scope == Related && related.is_none() {
            return;
        }
        if scope != All && scope != Related && scope != kind {
            return;
        }
        if !raw.is_empty() && q.is_empty() && !e.name.contains(raw) {
            return;
        }
        let exact = rank(&q, &fold(&e.name));
        let alias = if aliases.is_empty() || q.is_empty() {
            None
        } else {
            rank(&q, aliases).map(|s| s + 2)
        };
        // What Aether has itself is found by its name in either language.
        let own = matches!(kind, Command | Setting) && !q.is_empty();
        let other = own
            .then(|| rank(&q, &fold(&crate::words::translate(&e.name))))
            .flatten();
        if let Some(score) = exact.into_iter().chain(alias).chain(other).min() {
            let mut row = e.clone();
            let key = if let Some(i) = related {
                row.kind = if matches!(e.action, Action::Workspace(_)) {
                    "Bàn hiện tại"
                } else {
                    "Cùng bàn"
                };
                4 + i.min(18) as u16
            } else if let Some(i) = recent {
                row.kind = "Vừa dùng";
                26 + i.min(6) as u16
            } else {
                40 + priority
            };
            // Context resolves ties. A literal match still beats an inferred prefix.
            items.push((score * 64 + key, row));
        }
    };
    if matches!(scope, Notification | Related) {
        for e in ctx.alerts {
            add(Notification, e, "", 0);
        }
    }
    for e in windows {
        add(Window, e, "", 0);
    }
    for (e, titles) in desks {
        if let Action::Workspace(i) = e.action {
            let n = i + 1;
            if scope == Desk
                && !q.is_empty()
                && q.bytes().all(|c| c.is_ascii_digit())
                && q != n.to_string()
            {
                continue;
            }
            let names = if matches!(scope, Desk | Related)
                || (scope == All && ctx.related.contains(&e.action))
            {
                fold(titles)
            } else {
                String::new()
            };
            add(
                Desk,
                e,
                &format!("ban {n} ws {n} workspace {n} khong gian {n} {names}"),
                1,
            );
        }
    }
    for e in apps {
        // Aether's own are found by what they are for as well.
        let words = match &e.action {
            Action::Open(face) => crate::suite::words(face),
            _ => None,
        };
        add(App, e, words.unwrap_or_default(), 3);
    }
    if scope == Setting || !q.is_empty() {
        for (name, aliases, uri) in SETTINGS {
            add(
                Setting,
                &Entry::new(name, "Cài đặt", Action::Open(uri.into())),
                aliases,
                1,
            );
        }
    }
    for (name, aliases, action) in [
        (
            "Sắp xếp cửa sổ",
            "windows workspace chia doi xep luoi",
            Action::Windows,
        ),
        ("Tập trung 25 phút", "timer focus", Action::Timer(1500)),
        ("Nghỉ 5 phút", "timer", Action::Timer(300)),
        (
            "Ảnh chụp đã lưu",
            "screenshots gallery history anh chup",
            Action::Shots,
        ),
        (
            "Chụp vùng màn hình",
            "screenshot capture snip chup anh man hinh",
            Action::Snip,
        ),
        ("Phát hoặc tạm dừng", "nhac music", Action::Media),
        ("Hôm nay", "today", Action::Home),
    ] {
        add(Command, &Entry::new(name, "Lệnh", action), aliases, 4);
    }
    if let Some(paused) = ctx.timer_paused {
        let (name, aliases) = if paused {
            ("Tiếp tục tập trung", "resume tiep tuc focus")
        } else {
            ("Tạm dừng tập trung", "pause tam dung focus")
        };
        add(
            Command,
            &Entry::new(name, "Hẹn giờ", Action::ToggleTimer(paused)),
            aliases,
            0,
        );
        add(
            Command,
            &Entry::new("Thêm 5 phút", "Hẹn giờ", Action::MoreTime),
            "extend them gio",
            0,
        );
    }
    let name = if ctx.unread == 0 {
        "Hộp thông báo".into()
    } else {
        format!("Thông báo  ·  {} chưa đọc", ctx.unread)
    };
    add(
        Command,
        &Entry::new(name, "Thông báo", Action::Inbox),
        "inbox notifications thong bao chua doc",
        0,
    );
    if q.is_empty() && matches!(scope, All | Command) {
        for (k, e) in &mut items {
            match e.action {
                Action::Inbox if ctx.unread > 0 => *k = 0,
                Action::ToggleTimer(_) => *k = 1,

                _ => {}
            }
        }
    }
    items.sort_by_key(|x| x.0);
    items.into_iter().map(|p| p.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::HWND;
    #[test]
    fn names_scopes_aliases_and_typos() {
        let w = [Entry::new(
            "Đề án mùa Hè — Visual Studio Code",
            "Cửa sổ",
            Action::Window(HWND(29)),
        )];
        let a = [Entry::new(
            "Visual Studio Code",
            "Ứng dụng",
            Action::Open("test.lnk".into()),
        )];
        let d = [(
            Entry::new("Bàn 2 · 3 cửa sổ", "Workspace", Action::Workspace(1)),
            "Tài liệu".to_string(),
        )];
        let run = |s| find(s, &w, &a, &d);
        for q in [
            "win: de an",
            "he mua",
            "đề án",
            "win: visula",
            "cua so: studio he",
        ] {
            assert_eq!(run(q)[0].action, w[0].action, "{q}");
        }
        for q in ["app: vsc", "vsc", "studio code visual", "app: visul"] {
            assert_eq!(run(q)[0].action, a[0].action, "{q}");
        }
        for q in ["ws: 2", "ban 2", "workspace 2", "ws: tai lieu"] {
            assert_eq!(run(q)[0].action, d[0].0.action);
        }
        for q in ["luong am", "set: loa", "âm thanh"] {
            assert_eq!(run(q)[0].action, Action::Open("ms-settings:sound".into()));
        }
        assert_eq!(run("> xep luoi")[0].action, Action::Windows);
        assert_eq!(run("set:").len(), 7);
        assert!(run("ws: 3").is_empty());
        assert!(run("app: hẹn 5 phút").is_empty());
        assert!(run("win: xyz").is_empty());
        assert!(run("cmd /c whoami").is_empty());
        assert!(!near("3", "2"));
    }

    #[test]
    fn what_is_ours_is_found_in_both_languages() {
        let first = |q: &str| search(q, &[], &[]).first().map(|e| e.name.clone());
        for (vi, en) in [
            ("am thanh", "Sound"),
            ("bo nho", "Storage"),
            ("ngay va gio", "Date and time"),
            ("chup vung", "Capture"),
        ] {
            assert!(first(vi).is_some());
            assert_eq!(first(vi), first(en), "{en}");
        }
        // A window keeps its own name.
        let w = [Entry::new("Âm thanh", "Cửa sổ", Action::Windows)];
        assert!(!search("sound", &w, &[]).iter().any(|e| e.kind == "Cửa sổ"));
    }
    #[test]
    #[ignore = "local performance diagnostic on synthetic titles"]
    fn search_latency() {
        let apps = (0..1024)
            .map(|i| {
                Entry::new(
                    format!("Công cụ thiết kế số {i}"),
                    "Ứng dụng",
                    Action::Open(format!("fixture-{i}.lnk")),
                )
            })
            .collect::<Vec<_>>();
        let windows = (0..48)
            .map(|i| {
                Entry::new(
                    format!("Tài liệu {i} — Notepad"),
                    "Cửa sổ",
                    Action::Window(HWND(700 + i)),
                )
            })
            .collect::<Vec<_>>();
        let mut micros = Vec::new();
        for _ in 0..20 {
            for q in [
                "",
                "t",
                "tai",
                "tai lieu",
                "ct",
                "app: thiet",
                "app: cong cu 33",
                "notepda",
                "win: note",
                "set: loa",
                "ws: 1",
                "> xep luoi",
            ] {
                let start = std::time::Instant::now();
                std::hint::black_box(search(q, &windows, &apps));
                micros.push(start.elapsed().as_micros());
            }
        }
        micros.sort_unstable();
        println!(
            "1024 synthetic apps + 48 windows, {} queries, microseconds p50={} p95={} max={}",
            micros.len(),
            micros[119],
            micros[227],
            micros.last().unwrap()
        );
    }
}
