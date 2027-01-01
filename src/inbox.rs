//! A bounded in-memory inbox. Windows notification access is opt-in.
#[path = "windows_feed.rs"]
pub(super) mod windows_feed;
use super::*;
use arrange::Owner;
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
    time::SystemTime,
};
const LIMIT: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Clock,
    Signal,
    Attention(Owner),
    Windows(u32, i64),
    /// An AI tool that is done, or that asks something.
    Agent(crate::agents::Tool, bool),
    /// A program in the tray, by the number of its icon.
    Guest(u64),
}
pub struct Note {
    pub id: u64,
    pub text: String,
    pub at: String,
    pub source: Source,
    pub unread: bool,
    arrived: Instant,
    later: Option<Instant>,
}
enum Recover {
    Hidden(Note),
    Snoozed(u64),
}
#[derive(Default)]
pub struct Inbox {
    undo: Option<(Recover, Instant)>,
    pub feed: windows_feed::Feed,
    pub notes: Vec<Note>,
    next: u64,
    pub quiet: bool,
    stamp: Option<SystemTime>,
    ended: Option<Instant>,
    pub changed: bool,
    hidden: Option<SystemTime>,
}
impl Inbox {
    pub fn unread(&self) -> usize {
        self.notes
            .iter()
            .filter(|n| n.unread && n.later.is_none())
            .count()
    }
    pub fn note(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }
    /// Number of the newest note.
    pub fn latest(&self) -> u64 {
        self.next
    }
    /// Notes that came after another one, the oldest first.
    pub fn since(&self, id: u64) -> Vec<u64> {
        let mut list: Vec<_> = self
            .notes
            .iter()
            .map(|n| n.id)
            .filter(|n| *n > id)
            .collect();
        list.sort_unstable();
        list
    }
    /// The same news about a tool may come from its files and from a signal
    /// that the person has set up.
    fn told(&self, tool: &str, now: Instant) -> bool {
        self.notes.iter().any(|n| {
            matches!(n.source, Source::Signal | Source::Agent(..))
                && n.text.starts_with(tool)
                && now.saturating_duration_since(n.arrived) < Duration::from_secs(20)
        })
    }
    pub fn agent(&mut self, e: &crate::agents::Event, now: Instant) {
        let signal = |n: &Note| n.source == Source::Signal;
        if self.told(e.tool.name(), now) && self.notes.iter().take(3).any(signal) {
            return;
        }
        let text = match e.place.is_empty() {
            true => e.text(),
            false => format!("{}  ·  {}", e.text(), e.place),
        };
        self.push(&text, Source::Agent(e.tool, e.asks), now);
    }
    pub fn push(&mut self, text: &str, source: Source, now: Instant) {
        let text: String = text
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        if text.is_empty() {
            return;
        }
        if matches!(source, Source::Attention(_))
            && self.notes.iter().any(|n| {
                n.source == source
                    && now.saturating_duration_since(n.arrived) < Duration::from_secs(15)
            })
        {
            return;
        }
        self.next += 1;
        let t = unsafe { GetLocalTime() };
        self.notes.insert(
            0,
            Note {
                id: self.next,
                text,
                source,
                at: format!("{:02}:{:02}", t.wHour, t.wMinute),
                unread: true,
                arrived: now,
                later: None,
            },
        );
        self.notes.truncate(LIMIT);
        self.changed = true;
    }
    pub fn entries(&self) -> Vec<Entry> {
        self.notes
            .iter()
            .filter(|n| n.later.is_none())
            .map(|n| {
                Entry::new(
                    &n.text,
                    match n.source {
                        Source::Clock => "Hẹn giờ",
                        Source::Attention(_) => "Cửa sổ",
                        Source::Signal => "Tín hiệu",
                        Source::Windows(..) => "Windows",
                        Source::Agent(..) => "AI",
                        Source::Guest(_) => "Khay",
                    },
                    Action::Alert(n.id),
                )
            })
            .collect()
    }
    pub fn snooze(&mut self, id: u64, now: Instant) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            n.later = Some(now + Duration::from_secs(600));
            self.undo = Some((Recover::Snoozed(id), now + Duration::from_secs(30)));
            self.changed = true;
        }
    }
    fn wake_later(&mut self, now: Instant) {
        let mut wake = false;
        for n in &mut self.notes {
            if n.later.is_some_and(|t| now >= t) {
                n.later = None;
                n.unread = true;
                n.arrived = now;
                wake = true
            }
        }
        if wake {
            self.notes.sort_by_key(|n| std::cmp::Reverse(n.arrived));
            self.changed = true;
        }
    }
    pub fn provider(&self, id: u64) -> bool {
        self.note(id)
            .is_some_and(|n| n.text.starts_with("Codex ·") || n.text.starts_with("Claude ·"))
    }
    pub fn route(&mut self, id: u64) -> Option<Source> {
        let n = self.notes.iter_mut().find(|n| n.id == id)?;
        n.unread = false;
        self.changed = true;
        if n.source == Source::Signal {
            self.hidden = self.stamp;
        }
        Some(n.source)
    }
    pub fn dismiss(&mut self, id: u64) {
        if self.notes.first().is_some_and(|n| n.id == id) {
            self.hidden = self.stamp
        }
        if let Some(i) = self.notes.iter().position(|n| n.id == id) {
            self.undo = Some((
                Recover::Hidden(self.notes.remove(i)),
                Instant::now() + Duration::from_secs(30),
            ));
            self.changed = true;
        }
    }
    pub fn undo_recent(&mut self, now: Instant) -> bool {
        let Some((entry, until)) = self.undo.take() else {
            return false;
        };
        if now > until {
            return false;
        }
        match entry {
            Recover::Hidden(n) => {
                if let Source::Windows(..) = n.source
                    && self.feed.find(n.source).is_none()
                {
                    return false;
                }
                self.notes.insert(0, n);
                self.notes.truncate(LIMIT);
            }
            Recover::Snoozed(id) => {
                let Some(n) = self.notes.iter_mut().find(|n| n.id == id) else {
                    return false;
                };
                n.later = None;
            }
        }
        self.changed = true;
        true
    }
    pub fn read_all(&mut self) {
        self.changed = true;
        for entry in &mut self.notes {
            entry.unread = false
        }
        self.hidden = self.stamp;
    }
    fn signal(&mut self, text: &str, now: Instant) {
        let same = |n: &Note| {
            matches!(n.source, Source::Agent(t, _) if text.starts_with(t.name()))
                && now.saturating_duration_since(n.arrived) < Duration::from_secs(20)
        };
        if !self.notes.iter().any(same) {
            self.push(text, Source::Signal, now);
        }
    }
    fn receive(&mut self, root: &Path, info: &mut Signals, now: Instant) {
        // A sender publishes a unique completed file before updating the
        // legacy single-message badge. Drain a bounded batch in arrival order.
        let mut pending = Vec::new();
        if let Ok(dir) = fs::read_dir(root.join("inbox")) {
            for entry in dir.flatten().take(64) {
                let name = entry.file_name();
                let Some(n) = name.to_str().and_then(|s| s.strip_suffix(".signal")) else {
                    continue;
                };
                if n.len() != 32 || !n.bytes().all(|c| c.is_ascii_hexdigit()) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_file() || meta.len() > 512 {
                    continue;
                }
                if let Ok(stamp) = meta.modified() {
                    pending.push((stamp, entry.path()));
                }
            }
        }
        pending.sort_unstable();
        let mut latest = None;
        for (stamp, path) in pending {
            if let Ok(text) = fs::read_to_string(&path)
                && fs::remove_file(path).is_ok()
                && stamp.elapsed().is_ok_and(|e| e < Duration::from_secs(45))
            {
                self.signal(&text, now);
                latest = Some(stamp)
            }
        }
        if info.stamp.is_some() && info.stamp > self.stamp && info.stamp > latest {
            self.signal(&info.event.clone(), now);
        }
        self.stamp = latest.max(info.stamp).max(self.stamp);
        if self.quiet {
            self.hidden = self.stamp
        }
        if self.quiet || self.hidden == info.stamp || info.stamp < self.stamp {
            info.event.clear()
        }
    }
    pub fn tick(&mut self, info: &mut Signals, countdown: &Countdown, now: Instant) {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            self.receive(&Path::new(&dir).join("AetherSmoke"), info, now);
        }
        if self.undo.as_ref().is_some_and(|(_, until)| now > *until) {
            self.undo = None;
        }
        for c in crate::guests::calls() {
            let text = format!("{}  ·  {}", c.title, c.text);
            self.push(&text, Source::Guest(c.serial), now);
        }
        self.wake_later(now);
        self.check_timer(countdown, now);
    }
    fn check_timer(&mut self, countdown: &Countdown, now: Instant) {
        if let Some(end) = countdown.end
            && now >= end
            && self.ended != Some(end)
        {
            self.ended = Some(end);
            self.push("Đã hết giờ", Source::Clock, now);
        }
    }
}
impl State {
    /// Goes where a note came from. Says which panel shows more, when one does.
    pub fn open_note(&mut self, id: u64) -> Option<usize> {
        use portals::{TODAY, USAGE};
        let done = match self.inbox.route(id) {
            Some(Source::Clock) => return Some(TODAY),
            Some(source @ Source::Windows(..)) => {
                let app = self.inbox.feed.find(source).map(|t| t.app_id.clone());
                if !app.is_some_and(|id| activate_package(&id)) {
                    self.notice("Đã đọc · Không mở được");
                }
                return None;
            }
            Some(Source::Guest(n)) => {
                if !crate::guests::press(n, crate::guests::Press::Answer) {
                    self.notice("Ứng dụng đã đóng");
                }
                return None;
            }
            Some(Source::Agent(tool, _)) => {
                return (!portals::island::summon(tool)).then_some(USAGE);
            }
            Some(Source::Signal) => {
                self.info.event.clear();
                if self.inbox.provider(id) {
                    return Some(USAGE);
                }
                self.notice("Đã đọc");
                return None;
            }
            Some(Source::Attention(o)) => o.current() && activate(&Action::Window(o.hwnd)),
            None => false,
        };
        if !done {
            self.notice("Không còn khả dụng");
        }
        None
    }
    pub fn flash(&mut self, hwnd: HWND, now: Instant) {
        if let Some(owner) = Owner::inspect(hwnd) {
            let mut text = [0; 128];
            let n = unsafe { GetWindowTextW(hwnd, &mut text) };
            if n > 0 {
                self.inbox.push(
                    &String::from_utf16_lossy(&text[..n as usize]),
                    Source::Attention(owner),
                    now,
                );
            }
        }
    }
}
static MESSAGE: AtomicU32 = AtomicU32::new(0);
pub struct Listener(HWND);
impl Listener {
    pub fn new(hwnd: HWND) -> Option<Self> {
        unsafe {
            let id = RegisterWindowMessageW(w!("SHELLHOOK"));
            if id == 0 || !RegisterShellHookWindow(hwnd).as_bool() {
                return None;
            }
            MESSAGE.store(id, Ordering::Relaxed);
            if std::env::args().any(|a| a == "--login-fallback") {
                use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
                type Take = unsafe extern "system" fn(HWND) -> i32;
                let user = GetModuleHandleW(w!("user32.dll")).unwrap_or_default();
                if let Some(f) = GetProcAddress(user, windows::core::s!("SetTaskmanWindow")) {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, Take>(f)(hwnd);
                }
            }
            Some(Self(hwnd))
        }
    }
    pub fn windows_changed(msg: u32, wp: WPARAM) -> bool {
        msg >= 0xc000
            && msg == MESSAGE.load(Ordering::Relaxed)
            && matches!(
                (wp.0 & 0x7fff) as u32,
                HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWACTIVATED
            )
    }
    pub fn flash(msg: u32, wp: WPARAM) -> bool {
        msg >= 0xc000
            && msg == MESSAGE.load(Ordering::Relaxed)
            && wp.0 == (HSHELL_REDRAW | 0x8000) as usize
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        MESSAGE.store(0, Ordering::Relaxed);
        unsafe {
            let _ = DeregisterShellHookWindow(self.0);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_is_local_and_expires() {
        let mut box1 = Inbox::default();
        let now = Instant::now();
        box1.push("Tin", Source::Clock, now);
        let id = box1.notes[0].id;
        box1.dismiss(id);
        assert!(box1.undo_recent(Instant::now()));
        assert_eq!(box1.notes[0].id, id);
        box1.snooze(id, now);
        assert!(box1.undo_recent(now));
        assert_eq!(box1.unread(), 1);
        box1.dismiss(id);
        assert!(!box1.undo_recent(now + Duration::from_secs(31)));
        assert!(box1.notes.is_empty());
    }
    #[test]
    fn a_reminder_returns_once() {
        let mut inbox = Inbox::default();
        let now = Instant::now();
        inbox.push("Mẫu", Source::Clock, now);
        let id = inbox.notes[0].id;
        inbox.snooze(id, now);
        assert_eq!(inbox.unread(), 0);
        inbox.wake_later(now + Duration::from_secs(599));
        assert!(inbox.entries().is_empty());
        inbox.wake_later(now + Duration::from_secs(600));
        assert_eq!(inbox.unread(), 1);
        assert_eq!(inbox.entries().len(), 1);
        inbox.route(id);
        inbox.wake_later(now + Duration::from_secs(601));
        assert_eq!(inbox.unread(), 0);
    }
    #[test]
    fn inbox_receives_burst_once_and_honors_quiet() {
        let root = std::env::temp_dir().join(format!("AetherNotes-{}", std::process::id()));
        let dir = root.join("inbox");
        fs::create_dir_all(&dir).unwrap();
        let now = Instant::now();
        let mut box1 = Inbox {
            quiet: true,
            ..Default::default()
        };
        let mut info = Signals::default();
        for i in 0..8 {
            let path = dir.join(format!("{i:032x}.signal"));
            info.event = format!("event-{i}");
            fs::write(&path, &info.event).unwrap();
            info.stamp = fs::metadata(&path).unwrap().modified().ok();
        }
        box1.receive(&root, &mut info, now);
        assert!(info.event.is_empty());
        box1.receive(&root, &mut info, now);
        assert_eq!(box1.unread(), 8);
        box1.read_all();
        assert_eq!(box1.unread(), 0);
        box1.dismiss(4);
        assert_eq!(box1.notes.len(), 7);
        fs::remove_dir(dir).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn timer_and_attention_are_coalesced() {
        let now = Instant::now();
        let mut timer = Countdown::default();
        timer.start(now, 10);
        let mut b = Inbox::default();
        for t in 0..48 {
            b.check_timer(&timer, now + Duration::from_secs(t));
        }
        assert_eq!(b.unread(), 1);
        let owner = Owner::demo(0);
        for t in 0..16 {
            b.push(
                "Application",
                Source::Attention(owner),
                now + Duration::from_secs(t),
            )
        }
        assert_eq!(b.unread(), 3);
        assert!(matches!(b.route(3), Some(Source::Attention(_))));
        assert_eq!(b.unread(), 2);
    }
    #[test]
    fn a_flood_keeps_the_newest_and_the_clock_leads_to_its_list() {
        let mut s = State::default();
        let now = Instant::now();
        for n in 0..40 {
            s.inbox
                .push(&format!("Đã hoàn thành {n}"), Source::Signal, now);
        }
        assert_eq!(s.inbox.entries().len(), LIMIT);
        s.inbox.push("Đã hết giờ", Source::Clock, now);
        let id = s.inbox.notes[0].id;
        assert_eq!(s.open_note(id), Some(portals::TODAY));
        assert!(s.inbox.note(id).is_some_and(|n| !n.unread));
        assert_eq!(s.open_note(u64::MAX), None);
    }
}
