//! How much is left of the limits of AI tools, from files these tools keep on
//! this machine. Nothing is asked over the network and no key is used: Aether
//! reads percentages, times and the names of accounts, and skips the rest.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
    time::{Duration, Instant, SystemTime},
};

const DAY: i64 = 86_400;
/// One limit: how much is used, until when, and how long its window is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    pub used: f32,
    pub resets: i64,
    pub minutes: u32,
}
impl Limit {
    fn left(&self) -> u8 {
        (100. - self.used).clamp(0., 100.).floor() as u8
    }
    pub fn name(&self) -> String {
        match self.minutes {
            0 => "Hạn mức".into(),
            m if m < 1440 => format!("{} giờ", m.div_ceil(60)),
            m => format!("{} ngày", m.div_ceil(1440)),
        }
    }
}
/// What a tool said about its limits, and when. The short one comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub at: i64,
    pub limits: [Option<Limit>; 2],
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub plan: String,
    pub active: bool,
    pub reading: Option<Reading>,
}
impl Account {
    /// Codex writes down every answer it gets. A limit that has been renewed
    /// since the last one is full again.
    pub fn left(&self, i: usize, now: i64) -> Option<u8> {
        let limit = self.reading?.limits[i]?;
        Some(if limit.resets > now {
            limit.left()
        } else {
            100
        })
    }
    pub fn lowest(&self, now: i64) -> Option<u8> {
        (0..2).filter_map(|i| self.left(i, now)).min()
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// The one in use first, then those with the most left.
    pub codex: Vec<Account>,
    pub claude: Option<Reading>,
    /// Antigravity is installed. It keeps its numbers to itself.
    pub gravity: bool,
}
impl Usage {
    /// Claude Code keeps an answer only now and then, so that nothing is known
    /// about a window that has begun since.
    pub fn claude_left(&self, i: usize, now: i64) -> Option<u8> {
        let limit = self.claude?.limits[i]?;
        (limit.resets > now).then(|| limit.left())
    }
    /// The number that matters now: the smaller of the two.
    pub fn headline(&self, tool: usize, now: i64) -> Option<u8> {
        if tool == 0 {
            self.codex.iter().find(|a| a.active)?.lowest(now)
        } else {
            (0..2).filter_map(|i| self.claude_left(i, now)).min()
        }
    }
    /// Nothing is missing behind the headline. It is drawn paler otherwise.
    pub fn sure(&self, tool: usize, now: i64) -> bool {
        let lost = |i: usize| self.claude.is_some_and(|r| r.limits[i].is_some());
        tool == 0 || (0..2).all(|i| !lost(i) || self.claude_left(i, now).is_some())
    }
}
pub fn now() -> i64 {
    unix(SystemTime::now())
}
fn unix(t: SystemTime) -> i64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
/// "2026-12-28T09:58:48.328Z", with any fraction and an offset, as seconds.
fn stamp(s: &str) -> Option<i64> {
    let part = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (part(0..4)?, part(5..7)?, part(8..10)?);
    let time = part(11..13)? * 3600 + part(14..16)? * 60 + part(17..19)?;
    let zone = s
        .get(19..)?
        .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone.as_bytes() {
        [] | [b'Z'] => 0,
        [sign, ..] => {
            let hours: i64 = zone.get(1..3)?.parse().ok()?;
            let minutes: i64 = zone.get(4..6)?.parse().ok()?;
            (hours * 3600 + minutes * 60) * if *sign == b'-' { -1 } else { 1 }
        }
    };
    let y = if m <= 2 { y - 1 } else { y };
    let year = y.rem_euclid(400);
    let of_era = year * 365 + year / 4 - year / 100 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let day = y.div_euclid(400) * 146_097 + of_era - 719_468;
    Some(day * DAY + time - offset)
}
/// "2 giờ 10 phút" until then.
pub fn until(then: i64, now: i64) -> String {
    let m = ((then - now).max(0) + 59) / 60;
    match (m / 1440, m / 60 % 24, m % 60) {
        (0, 0, m) => format!("{m} phút"),
        (0, h, 0) => format!("{h} giờ"),
        (0, h, m) => format!("{h} giờ {m} phút"),
        (d, 0, _) => format!("{d} ngày"),
        (d, h, _) => format!("{d} ngày {h} giờ"),
    }
}

// ---------------------------------------------------------------- codex --
#[derive(Deserialize)]
struct Line {
    timestamp: String,
    payload: Payload,
}
#[derive(Deserialize)]
struct Payload {
    rate_limits: Option<Limits>,
}
#[derive(Deserialize)]
struct Limits {
    limit_id: Option<String>,
    primary: Option<Slot>,
    secondary: Option<Slot>,
    plan_type: Option<String>,
}
#[derive(Deserialize)]
struct Slot {
    used_percent: f32,
    window_minutes: Option<u32>,
    resets_at: Option<i64>,
}
/// The last limits in a log, and the plan they belong to. A log is long, and
/// they are repeated after every answer, so its end is enough.
fn last_limits(path: &Path) -> Option<(Reading, Option<String>)> {
    let mut file = fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(256 << 10)))
        .ok()?;
    let mut raw = vec![];
    file.take(256 << 10).read_to_end(&mut raw).ok()?;
    parse_log(&String::from_utf8_lossy(&raw))
}
fn parse_log(text: &str) -> Option<(Reading, Option<String>)> {
    text.lines().rev().find_map(|line| {
        if !line.contains("\"rate_limits\":{") {
            return None;
        }
        let line: Line = serde_json::from_str(line).ok()?;
        let all = line.payload.rate_limits?;
        // Single models may have limits of their own.
        if all.limit_id.is_some_and(|id| id != "codex") {
            return None;
        }
        let limit = |s: Slot| {
            Some(Limit {
                used: s.used_percent,
                resets: s.resets_at?,
                minutes: s.window_minutes.unwrap_or(0),
            })
        };
        let mut limits = [all.primary.and_then(limit), all.secondary.and_then(limit)];
        // Some plans have only a long window, and call it the primary one.
        if limits[1].is_none() && limits[0].is_some_and(|l| l.minutes >= 1440) {
            limits.swap(0, 1);
        }
        limits.iter().any(Option::is_some).then_some((
            Reading {
                at: stamp(&line.timestamp)?,
                limits,
            },
            all.plan_type,
        ))
    })
}
/// The accounts of Codex Switcher. The file also holds what signs them in.
/// Those fields are not in here, so they are passed over and never kept.
#[derive(Deserialize)]
struct Switcher {
    accounts: Vec<Known>,
    active_account_id: Option<String>,
}
#[derive(Deserialize)]
struct Known {
    id: String,
    name: String,
    plan_type: Option<String>,
    last_used_at: Option<String>,
}
fn switcher(home: &Path) -> Option<Switcher> {
    let mut raw = fs::read(home.join(".codex-switcher/accounts.json")).ok()?;
    let out = serde_json::from_slice(&raw).ok();
    raw.fill(0);
    std::hint::black_box(&raw);
    out
}
/// Whose reading it is: the account that was switched to last before it. The
/// logs do not say, but the switcher knows when each one was taken into use.
fn owner<'a>(known: &'a [Known], at: i64, plan: Option<&str>) -> Option<&'a Known> {
    let since = |k: &Known| k.last_used_at.as_deref().and_then(stamp);
    let one = known
        .iter()
        .filter(|k| since(k).is_some_and(|t| t <= at))
        .max_by_key(|k| since(k))?;
    let same = match (plan, one.plan_type.as_deref()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => true,
    };
    same.then_some(one)
}

// --------------------------------------------------------------- claude --
#[derive(Deserialize)]
struct Claude {
    #[serde(rename = "cachedUsageUtilization")]
    cached: Option<Cached>,
}
#[derive(Deserialize)]
struct Cached {
    #[serde(rename = "fetchedAtMs")]
    at: i64,
    utilization: Windows,
}
#[derive(Deserialize)]
struct Windows {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}
#[derive(Deserialize)]
struct Window {
    utilization: Option<f32>,
    resets_at: Option<String>,
}
fn parse_claude(raw: &[u8]) -> Option<Reading> {
    let cached = serde_json::from_slice::<Claude>(raw).ok()?.cached?;
    let limit = |w: Option<Window>, minutes| {
        let w = w?;
        Some(Limit {
            used: w.utilization?,
            resets: stamp(&w.resets_at?)?,
            minutes,
        })
    };
    Some(Reading {
        at: cached.at / 1000,
        limits: [
            limit(cached.utilization.five_hour, 300),
            limit(cached.utilization.seven_day, 10_080),
        ],
    })
}

// ---------------------------------------------------------------- watch --
/// What is worth keeping from one look to the next.
#[derive(Default)]
struct Memory {
    loaded: bool,
    /// Last reading of every account, by number. No names.
    known: HashMap<String, Reading>,
    seen: HashMap<PathBuf, SystemTime>,
    claude: Option<(SystemTime, Option<Reading>)>,
}
fn store() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("AetherSmoke/usage-v1.json"))
}
/// Folders of the last days that hold logs, the newest first.
fn recent(root: &Path) -> Vec<PathBuf> {
    let below = |dir: &Path| {
        let mut list: Vec<_> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        list.sort_unstable_by(|a, b| b.cmp(a));
        list
    };
    let months = below(root).into_iter().take(2).flat_map(|y| below(&y));
    months.take(2).flat_map(|m| below(&m)).take(8).collect()
}
impl Memory {
    fn look(&mut self, home: &Path) -> Usage {
        if !std::mem::replace(&mut self.loaded, true) {
            let old = store().and_then(|p| fs::read(p).ok());
            self.known = old
                .and_then(|raw| serde_json::from_slice(&raw).ok())
                .unwrap_or_default();
        }
        let codex = std::env::var_os("CODEX_HOME").map_or_else(|| home.join(".codex"), Into::into);
        let list = switcher(home);
        let mut changed = false;
        let logs = recent(&codex.join("sessions"));
        self.seen
            .retain(|p, _| logs.iter().any(|d| p.starts_with(d)));
        for file in logs
            .iter()
            .filter_map(|d| fs::read_dir(d).ok())
            .flatten()
            .flatten()
        {
            let path = file.path();
            let Some(t) = file.metadata().ok().and_then(|m| m.modified().ok()) else {
                continue;
            };
            if path.extension().is_none_or(|e| e != "jsonl") || self.seen.get(&path) == Some(&t) {
                continue;
            }
            self.seen.insert(path.clone(), t);
            let Some((reading, plan)) = last_limits(&path) else {
                continue;
            };
            let id = match &list {
                Some(l) => owner(&l.accounts, reading.at, plan.as_deref()).map(|k| k.id.clone()),
                None => Some(String::new()),
            };
            if let Some(id) = id
                && self.known.get(&id).is_none_or(|r| r.at < reading.at)
            {
                self.known.insert(id, reading);
                changed = true;
            }
        }
        if changed && let (Some(path), Ok(raw)) = (store(), serde_json::to_vec(&self.known)) {
            // Losing it costs one look at the logs.
            let _ = path.parent().map(fs::create_dir_all);
            let _ = fs::write(path, raw);
        }
        let mut accounts: Vec<Account> = match list {
            Some(l) => l
                .accounts
                .into_iter()
                .map(|k| Account {
                    active: l.active_account_id.as_ref() == Some(&k.id),
                    reading: self.known.get(&k.id).copied(),
                    name: k.name.split('@').next().unwrap_or_default().to_owned(),
                    plan: k.plan_type.unwrap_or_default(),
                    id: k.id,
                })
                .collect(),
            None => self
                .known
                .get("")
                .map(|r| Account {
                    name: "Codex".into(),
                    active: true,
                    reading: Some(*r),
                    ..Default::default()
                })
                .into_iter()
                .collect(),
        };
        let t = now();
        accounts.sort_by_key(|a| (!a.active, std::cmp::Reverse(a.lowest(t))));
        let base = std::env::var_os("CLAUDE_CONFIG_DIR").map_or(home.to_owned(), PathBuf::from);
        let path = base.join(".claude.json");
        let stamp = fs::metadata(&path).and_then(|m| m.modified()).ok();
        if let Some(stamp) = stamp
            && self.claude.as_ref().is_none_or(|(t, _)| *t != stamp)
        {
            let reading = fs::read(&path).ok().and_then(|raw| parse_claude(&raw));
            // The file is replaced while it is in use. Keep what was there.
            let old = self.claude.take().and_then(|c| c.1);
            self.claude = Some((stamp, reading.or(old)));
        }
        Usage {
            codex: accounts,
            claude: self.claude.as_ref().and_then(|c| c.1),
            gravity: home.join(".gemini/antigravity").is_dir(),
        }
    }
}
/// Looks at the files now and then, away from the thread that draws.
#[derive(Default)]
pub struct Watch {
    memory: Option<Memory>,
    work: Option<Receiver<(Memory, Usage)>>,
    next: Option<Instant>,
}
impl Watch {
    pub fn poll(&mut self, now: Instant) -> Option<Usage> {
        if let Some(rx) = &self.work {
            let done = rx.try_recv();
            if matches!(done, Err(std::sync::mpsc::TryRecvError::Empty)) {
                return None;
            }
            self.work = None;
            let (memory, usage) = done.ok()?;
            self.memory = Some(memory);
            return Some(usage);
        }
        if self.next.is_some_and(|t| t > now) {
            return None;
        }
        self.next = Some(now + Duration::from_secs(20));
        let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
        let mut memory = self.memory.take().unwrap_or_default();
        let (tx, rx) = std::sync::mpsc::channel();
        let run = move || {
            let usage = memory.look(&home);
            let _ = tx.send((memory, usage));
        };
        std::thread::Builder::new()
            .name("Usage".into())
            .stack_size(256 << 10)
            .spawn(run)
            .ok()?;
        self.work = Some(rx);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn limit(used: f32, resets: i64) -> Option<Limit> {
        Some(Limit {
            used,
            resets,
            minutes: 300,
        })
    }
    /// Numbers of this machine without names: run by hand, with LOCALAPPDATA
    /// set to an empty folder.
    #[test]
    #[ignore]
    fn look_at_this_machine() {
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let mut memory = Memory::default();
        for _ in 0..2 {
            let start = Instant::now();
            let u = memory.look(&home);
            println!("{:?} in {:?}", u.gravity, start.elapsed());
            for a in &u.codex {
                let left = [0, 1].map(|i| a.left(i, now()));
                println!("{} active={} {left:?}", a.plan, a.active);
            }
            println!("claude {:?}", [0, 1].map(|i| u.claude_left(i, now())));
        }
    }
    #[test]
    fn times_are_read_with_fractions_and_offsets() {
        assert_eq!(stamp("1970-01-02T00:00:01Z"), Some(DAY + 1));
        assert_eq!(stamp("2026-12-28T14:39:46.459Z"), Some(1_798_468_786));
        assert_eq!(stamp("2026-12-28T21:39:46+07:00"), Some(1_798_468_786));
        assert_eq!(stamp("2024-02-29T00:00:00Z"), Some(1_709_164_800));
        assert_eq!(stamp("hôm qua"), None);
        assert_eq!(until(7800, 0), "2 giờ 10 phút");
        assert_eq!(until(3 * DAY + 3600, 0), "3 ngày 1 giờ");
        assert_eq!(until(-5, 0), "0 phút");
    }
    #[test]
    fn the_last_limits_of_a_log_count_and_those_of_single_models_do_not() {
        let line = |id: &str, used: u32| {
            format!(
                r#"{{"timestamp":"2026-12-28T14:39:46.459Z","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{{"limit_id":{id},"primary":{{"used_percent":{used}.0,"window_minutes":300,"resets_at":1798486514}},"secondary":{{"used_percent":8.0,"window_minutes":10080,"resets_at":1799029473}},"plan_type":"plus"}}}}}}"#
            )
        };
        let log = [
            "cut off\"}".into(),
            line("\"codex\"", 12),
            line("\"codex\"", 18),
            line("\"codex_other\"", 99),
            r#"{"timestamp":"x","payload":{"rate_limits":null}}"#.into(),
        ]
        .join("\n");
        let (r, plan) = parse_log(&log).unwrap();
        assert_eq!(plan.as_deref(), Some("plus"));
        let [a, b] = r.limits.map(Option::unwrap);
        assert_eq!((a.left(), b.left()), (82, 92));
        assert_eq!((a.name(), b.name()), ("5 giờ".into(), "7 ngày".into()));
        // A free plan has one window, and it is a long one.
        let free = log.replace("\"window_minutes\":300", "\"window_minutes\":43200");
        let free = free.replace(
            r#""secondary":{"used_percent":8.0,"window_minutes":10080,"resets_at":1799029473}"#,
            r#""secondary":null"#,
        );
        let r = parse_log(&free).unwrap().0;
        assert_eq!(r.limits[0], None);
        assert_eq!(r.limits[1].unwrap().name(), "30 ngày");
    }
    #[test]
    fn a_reading_goes_to_the_account_in_use_at_that_time() {
        let raw = r#"{"version":1,"active_account_id":"b","accounts":[
            {"id":"a","name":"one@x.y","plan_type":"team","last_used_at":"2026-12-28T07:00:00Z",
             "auth_data":{"access_token":"secret"}},
            {"id":"b","name":"two@x.y","plan_type":"plus","last_used_at":"2026-12-28T09:00:00Z"},
            {"id":"c","name":"three","plan_type":null,"last_used_at":null}]}"#;
        let s: Switcher = serde_json::from_str(raw).unwrap();
        let who = |t: &str, plan| owner(&s.accounts, stamp(t).unwrap(), plan).map(|k| &*k.id);
        assert_eq!(who("2026-12-28T08:00:00Z", Some("team")), Some("a"));
        assert_eq!(who("2026-12-28T10:00:00Z", Some("plus")), Some("b"));
        // Still the answer of the account before, or older than all we know.
        assert_eq!(who("2026-12-28T09:00:05Z", Some("team")), None);
        assert_eq!(who("2026-12-27T10:00:00Z", None), None);
    }
    #[test]
    fn nothing_is_claimed_about_a_window_that_claude_has_not_told_of() {
        let raw = br#"{"cachedUsageUtilization":{"fetchedAtMs":1000000,"utilization":{
            "five_hour":{"utilization":37,"resets_at":"1970-01-01T01:00:00+00:00"},
            "seven_day":{"utilization":20.5,"resets_at":"1970-01-03T00:00:00+00:00"}}},"other":[1]}"#;
        let u = Usage {
            claude: parse_claude(raw),
            codex: vec![Account {
                active: true,
                reading: Some(Reading {
                    at: 1000,
                    limits: [limit(70., 3600), limit(40., 90_000)],
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(u.claude.unwrap().at, 1000);
        assert_eq!(
            (u.headline(1, 2000), u.headline(0, 2000)),
            (Some(63), Some(30))
        );
        // Later both short windows are over. Codex would have written again.
        assert_eq!(
            (u.claude_left(0, 4000), u.headline(1, 4000)),
            (None, Some(79))
        );
        assert!(u.sure(1, 2000) && !u.sure(1, 4000) && u.sure(0, 4000));
        assert_eq!(u.headline(0, 4000), Some(60));
        assert_eq!(parse_claude(b"{}"), None);
    }
}
