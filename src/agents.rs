//! Says when an AI tool has finished or waits for an answer. The tools write
//! down what they do in files of their own. Only the kind of the last entries
//! and the name of the folder are read, never what was said, and nothing in
//! the settings of the tools is changed for it.
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Codex,
    Claude,
    Gravity,
}
impl Tool {
    pub fn name(self) -> &'static str {
        ["Codex", "Claude", "Antigravity"][self as usize]
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub tool: Tool,
    /// It asks something, rather than being done.
    pub asks: bool,
    pub place: String,
}
impl Event {
    pub fn text(&self) -> String {
        let what = match (self.tool, self.asks) {
            (_, true) => "chờ bạn trả lời",
            // It keeps no list of its turns. That it stopped is all one can see.
            (Tool::Gravity, _) => "đã dừng",
            _ => "đã xong",
        };
        format!("{} {what}", self.tool.name())
    }
}

fn last(path: &str) -> String {
    let name = path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next();
    name.unwrap_or_default().chars().take(40).collect()
}
#[derive(Deserialize)]
struct Said {
    #[serde(rename = "isSidechain", default)]
    side: bool,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    cwd: String,
    message: Option<Message>,
}
#[derive(Deserialize)]
struct Message {
    stop_reason: Option<String>,
    #[serde(default)]
    content: Option<Content>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Parts(Vec<Part>),
    Other(serde::de::IgnoredAny),
}
#[derive(Deserialize)]
struct Part {
    #[serde(rename = "type")]
    kind: String,
    name: Option<String>,
}
/// What a line in a log of Claude Code means for the person at the machine.
fn claude(line: &str) -> Option<Event> {
    // Most lines are long and mean nothing here. They are not even parsed.
    let asks = line.contains("\"AskUserQuestion\"") || line.contains("\"ExitPlanMode\"");
    if !asks && !line.contains("\"end_turn\"") {
        return None;
    }
    let said: Said = serde_json::from_str(line).ok()?;
    let message = said
        .message
        .filter(|_| said.kind == "assistant" && !said.side)?;
    let question = match message.content {
        Some(Content::Parts(p)) => p.iter().any(|p| {
            p.kind == "tool_use"
                && matches!(p.name.as_deref(), Some("AskUserQuestion" | "ExitPlanMode"))
        }),
        Some(Content::Other(_)) | None => false,
    };
    let done = message.stop_reason.as_deref() == Some("end_turn");
    (question || done).then(|| Event {
        tool: Tool::Claude,
        asks: question,
        place: last(&said.cwd),
    })
}
#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    payload: Payload,
}
#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    name: Option<String>,
    #[serde(default)]
    cwd: String,
    source: Option<Source>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Source {
    /// Started by a person.
    Word(#[allow(dead_code)] String),
    /// Started by another agent, which hears of the end by itself.
    Other(serde::de::IgnoredAny),
}
/// Some(true) for a question, Some(false) for an end.
fn codex(line: &str) -> Option<bool> {
    const WORDS: [&str; 3] = ["task_complete", "approval_request", "request_user_input"];
    if !WORDS.iter().any(|w| line.contains(w)) {
        return None;
    }
    let e: Entry = serde_json::from_str(line).ok()?;
    let kind = e.payload.kind.unwrap_or_default();
    match e.kind.as_str() {
        "event_msg" if kind == "task_complete" => Some(false),
        "event_msg" if kind.ends_with("approval_request") => Some(true),
        "event_msg" if kind == "request_user_input" => Some(true),
        "response_item" if kind == "function_call" => {
            (e.payload.name.as_deref() == Some("request_user_input")).then_some(true)
        }
        _ => None,
    }
}
/// The folder of a session of Codex. None when another agent started it.
fn codex_place(path: &Path) -> Option<String> {
    use std::io::BufRead;
    let mut line = String::new();
    let file = fs::File::open(path).ok()?.take(2 << 20);
    std::io::BufReader::new(file).read_line(&mut line).ok()?;
    let e: Entry = serde_json::from_str(&line).ok()?;
    match e.payload.source {
        Some(Source::Other(_)) => None,
        _ => Some(last(&e.payload.cwd)),
    }
}

/// A log and how far it has been read.
struct Log {
    path: PathBuf,
    read: u64,
    /// The beginning of a line whose end is not there yet.
    rest: Vec<u8>,
}
impl Log {
    /// Whole lines that were added since the last time.
    fn fresh(&mut self) -> Vec<u8> {
        // More than this at once is a file somebody has copied.
        const MOST: u64 = 8 << 20;
        let size = fs::metadata(&self.path).map_or(self.read, |m| m.len());
        if size < self.read || size - self.read > MOST {
            self.read = size;
            self.rest.clear();
        }
        if size == self.read {
            return vec![];
        }
        let mut raw = std::mem::take(&mut self.rest);
        let more = fs::File::open(&self.path).and_then(|mut f| {
            f.seek(SeekFrom::Start(self.read))?;
            f.take(size - self.read).read_to_end(&mut raw)
        });
        self.read += more.unwrap_or(0) as u64;
        let end = raw.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.rest = raw.split_off(end);
        raw
    }
}
/// Logs that were written to lately, the youngest first.
fn young(root: &Path, depth: usize, out: &mut Vec<(SystemTime, PathBuf)>) {
    let Ok(list) = fs::read_dir(root) else { return };
    let mut inner: Vec<PathBuf> = vec![];
    for e in list.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() {
            inner.push(path);
        } else if path.extension().is_some_and(|x| x == "jsonl")
            && let Ok(t) = e.metadata().and_then(|m| m.modified())
        {
            out.push((t, path));
        }
    }
    if depth > 0 {
        // Years, months and days: only the last few can be alive.
        inner.sort();
        let skip = if depth < 9 {
            inner.len().saturating_sub(2)
        } else {
            0
        };
        for dir in inner.into_iter().skip(skip) {
            let next = if depth < 9 { depth - 1 } else { 0 };
            young(&dir, next, out);
        }
    }
}
struct Watch {
    home: PathBuf,
    logs: HashMap<PathBuf, (Tool, Log)>,
    listed: Option<Instant>,
    /// When Antigravity last wrote, since when it has been busy, and what of.
    gravity: Option<(Instant, Instant)>,
    stamp: Option<SystemTime>,
}
impl Watch {
    fn new(home: PathBuf) -> Self {
        Self {
            home,
            logs: HashMap::new(),
            listed: None,
            gravity: None,
            stamp: None,
        }
    }
    fn list(&mut self) {
        const KEEP: usize = 6;
        let first = self.logs.is_empty() && self.listed.is_none();
        self.listed = Some(Instant::now());
        for (tool, dir, depth) in [
            // One folder for each project, and no order among them.
            (Tool::Claude, ".claude/projects", 9),
            (Tool::Codex, ".codex/sessions", 3),
        ] {
            let mut found = vec![];
            young(&self.home.join(dir), depth, &mut found);
            found.sort_by(|a, b| b.cmp(a));
            found.truncate(KEEP);
            let alive = |p: &Path| found.iter().any(|f| f.1 == p);
            self.logs.retain(|p, (t, _)| *t != tool || alive(p));
            for (_, path) in found {
                self.logs.entry(path.clone()).or_insert_with(|| {
                    // A session that begins while we watch is read from its
                    // start, older ones only from here on.
                    let size = fs::metadata(&path).map_or(0, |m| m.len());
                    let log = Log {
                        read: if first || size > 4 << 20 { size } else { 0 },
                        path,
                        rest: vec![],
                    };
                    (tool, log)
                });
            }
        }
    }
    fn poll(&mut self) -> Vec<Event> {
        if self
            .listed
            .is_none_or(|t| t.elapsed() > Duration::from_secs(15))
        {
            self.list();
        }
        let mut out = vec![];
        for (tool, log) in self.logs.values_mut() {
            let raw = log.fresh();
            let text = String::from_utf8_lossy(&raw);
            // Only the last word of a log counts.
            let event = match tool {
                Tool::Claude => {
                    let mut end = None;
                    for line in text.lines() {
                        if let Some(e) = claude(line) {
                            end = Some(e);
                        } else if line.contains("\"type\":\"user\"") {
                            // Somebody has answered already.
                            end = None;
                        }
                    }
                    end
                }
                _ => {
                    let mut end = None;
                    for line in text.lines() {
                        end = match codex(line) {
                            Some(asks) => Some(asks),
                            None if line.contains("\"task_started\"") => None,
                            None => end,
                        };
                    }
                    end.and_then(|asks| {
                        Some(Event {
                            tool: *tool,
                            asks,
                            place: codex_place(&log.path)?,
                        })
                    })
                }
            };
            out.extend(event);
        }
        out.extend(self.gravity());
        out
    }
    /// Antigravity keeps its talks in databases nobody else can read while it
    /// works. That they change, and then no longer do, is enough.
    fn gravity(&mut self) -> Option<Event> {
        const REST: Duration = Duration::from_secs(14);
        let dir = self.home.join(".gemini/antigravity/conversations");
        let newest = fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter_map(|e| e.metadata().and_then(|m| m.modified()).ok())
            .max()?;
        let now = Instant::now();
        let old = self.stamp.replace(newest);
        if old.is_some_and(|o| newest > o) {
            let since = self.gravity.map_or(now, |g| g.1);
            self.gravity = Some((now, since));
            return None;
        }
        let (wrote, since) = self.gravity?;
        if now - wrote < REST {
            return None;
        }
        self.gravity = None;
        // Opening an old talk writes once. Work goes on for a while.
        (wrote - since > Duration::from_secs(8)).then(|| Event {
            tool: Tool::Gravity,
            asks: false,
            place: String::new(),
        })
    }
}

/// Hands over what happened, from a thread of its own.
pub struct Reader(mpsc::Receiver<Event>);
impl Reader {
    pub fn start() -> Option<Self> {
        let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
        let (send, out) = mpsc::channel();
        std::thread::Builder::new()
            .name("Agents".into())
            .spawn(move || {
                let mut watch = Watch::new(home);
                loop {
                    for e in watch.poll() {
                        if send.send(e).is_err() {
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(2500));
                }
            })
            .ok()?;
        Some(Self(out))
    }
    pub fn next(&self) -> Option<Event> {
        self.0.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn ends_and_questions_of_claude_are_told_apart() {
        let line = |side: bool, stop: &str, part: &str| {
            format!(
                r#"{{"type":"assistant","isSidechain":{side},"cwd":"C:\\work\\Khói","message":{{"stop_reason":{stop},"content":[{part}]}}}}"#
            )
        };
        let word = r#"{"type":"text","text":"\"end_turn\""}"#;
        let ask = r#"{"type":"tool_use","name":"AskUserQuestion","input":{}}"#;
        let e = claude(&line(false, "\"end_turn\"", word)).unwrap();
        assert_eq!((e.asks, &*e.place), (false, "Khói"));
        assert_eq!(e.text(), "Claude đã xong");
        assert!(claude(&line(false, "\"tool_use\"", ask)).unwrap().asks);
        // Helpers of Claude, and talk about these words, mean nothing.
        assert_eq!(claude(&line(true, "\"end_turn\"", word)), None);
        assert_eq!(claude(&line(false, "null", word)), None);
        assert_eq!(
            claude(r#"{"type":"user","message":{"content":"\"end_turn\""}}"#),
            None
        );
        assert_eq!(claude("\"end_turn\" and no json"), None);
    }
    #[test]
    fn ends_and_questions_of_codex_are_told_apart() {
        let line = |kind: &str, what: &str| {
            format!(r#"{{"timestamp":"","type":"{kind}","payload":{{"type":"{what}","x":1}}}}"#)
        };
        assert_eq!(codex(&line("event_msg", "task_complete")), Some(false));
        assert_eq!(
            codex(&line("event_msg", "exec_approval_request")),
            Some(true)
        );
        assert_eq!(codex(&line("event_msg", "token_count")), None);
        assert_eq!(codex(&line("response_item", "task_complete")), None);
    }
    #[test]
    fn a_log_is_read_once_and_only_in_whole_lines() {
        let dir = std::env::temp_dir().join(format!("aether-agents-{}", std::process::id()));
        let day = dir.join(".codex/sessions/2026/12/29");
        fs::create_dir_all(&day).unwrap();
        let mut watch = Watch::new(dir.clone());
        assert!(watch.poll().is_empty());
        let path = day.join("rollout-1.jsonl");
        let mut f = fs::File::create(&path).unwrap();
        writeln!(
            f,
            r#"{{"type":"session_meta","payload":{{"cwd":"C:\\a\\Dự án","source":"cli"}}}}"#
        )
        .unwrap();
        write!(f, r#"{{"type":"event_msg","payload":{{"type":"task_comp"#).unwrap();
        watch.listed = Some(Instant::now() - Duration::from_secs(20));
        assert!(watch.poll().is_empty());
        writeln!(f, r#"lete"}}}}"#).unwrap();
        let done = watch.poll();
        assert_eq!(done.len(), 1);
        assert_eq!((done[0].tool, &*done[0].place), (Tool::Codex, "Dự án"));
        assert!(watch.poll().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
