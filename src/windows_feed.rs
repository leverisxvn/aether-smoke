//! Read only after explicit opt-in. Only a connection preference is persisted.
//! No toast payloads, launch strings or app-supplied URIs are executed.
use super::*;
use windows::{
    Foundation::{AsyncStatus, IAsyncOperation},
    UI::Notifications::{
        KnownNotificationBindings,
        Management::{
            UserNotificationListener as ListenerApi, UserNotificationListenerAccessStatus as Access,
        },
        NotificationKinds, UserNotification,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Toast {
    pub id: u32,
    pub time: i64,
    pub app: String,
    pub app_id: String,
    pub title: String,
    pub body: String,
}
impl Toast {
    fn read(n: &UserNotification) -> windows::core::Result<Self> {
        let info = n.AppInfo()?;
        let app = info
            .DisplayInfo()
            .and_then(|x| x.DisplayName())
            .map(|s| s.to_string())
            .unwrap_or_else(|_| "Windows".to_owned());
        let app_id = info
            .AppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let mut lines = Vec::new();
        if let Ok(items) = n
            .Notification()?
            .Visual()?
            .GetBinding(&KnownNotificationBindings::ToastGeneric()?)
            .and_then(|v| v.GetTextElements())
        {
            for value in items.into_iter().take(6) {
                if let Ok(text) = value.Text() {
                    let line = clean(&text.to_string(), 240);
                    if !line.is_empty() {
                        lines.push(line)
                    }
                }
            }
        }
        let title = lines
            .first()
            .cloned()
            .unwrap_or_else(|| "Thông báo".to_owned());
        let body = clean(
            &lines.into_iter().skip(1).collect::<Vec<_>>().join(" "),
            360,
        );
        Ok(Self {
            id: n.Id()?,
            time: n.CreationTime()?.UniversalTime,
            app: clean(&app, 64),
            app_id,
            title,
            body,
        })
    }
    pub fn code(&self) -> Option<String> {
        crate::codes::find(&format!("{} {}", self.title, self.body))
    }
    pub fn mail(&self) -> bool {
        crate::codes::mail(&self.app, &self.app_id, &self.body)
    }
    pub fn source(&self) -> Source {
        Source::Windows(self.id, self.time)
    }
    fn clock(&self) -> String {
        let raw = FILETIME {
            dwLowDateTime: self.time as u32,
            dwHighDateTime: (self.time >> 32) as u32,
        };
        let mut local = FILETIME::default();
        let mut t = SYSTEMTIME::default();
        unsafe {
            if windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime(&raw, &mut local)
                .is_err()
                || windows::Win32::System::Time::FileTimeToSystemTime(&local, &mut t).is_err()
            {
                return String::new();
            }
        }
        format!("{:02}:{:02}", t.wHour, t.wMinute)
    }
}
fn clean(text: &str, max: usize) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(max)
        .collect()
}
fn fetch() -> windows::core::Result<Option<Vec<Toast>>> {
    let api = ListenerApi::Current()?;
    if api.GetAccessStatus()? != Access::Allowed {
        return Ok(None);
    }
    let batch = api.GetNotificationsAsync(NotificationKinds::Toast)?.get()?;
    let mut newest: Vec<_> = batch
        .into_iter()
        .filter_map(|n| Some((n.CreationTime().ok()?.UniversalTime, n)))
        .collect();
    newest.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    let mut result = Vec::new();
    for (_, n) in newest.into_iter().take(32) {
        if let Ok(t) = Toast::read(&n) {
            result.push(t)
        }
    }
    Ok((api.GetAccessStatus()? == Access::Allowed).then_some(result))
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Link {
    #[default]
    Off,
    Asking,
    Connected,
    Denied,
    Unavailable,
    Retry,
}
type Job = std::thread::JoinHandle<windows::core::Result<Option<Vec<Toast>>>>;
#[derive(Default)]
pub(in super::super) struct Feed {
    link: Link,
    permission: Option<IAsyncOperation<Access>>,
    worker: Option<Job>,
    next: Option<Instant>,
    pref: Option<std::path::PathBuf>,
    previous: Vec<Toast>,
    synced: bool,
    pulse: Option<(Source, Instant)>,
    /// The last code that came, until it is used or too old to be good.
    code: Option<(String, Instant)>,
}
/// Most codes are good for two minutes or more.
const GOOD: Duration = Duration::from_secs(120);
impl Feed {
    pub fn connected(&self) -> bool {
        matches!(self.link, Link::Connected | Link::Retry)
    }
    pub fn pulse(&self, now: Instant) -> Option<&Toast> {
        let (source, end) = self.pulse?;
        if now >= end {
            return None;
        }
        self.find(source)
    }
    pub fn code(&self, now: Instant) -> Option<&str> {
        self.code
            .as_ref()
            .filter(|c| now < c.1)
            .map(|c| c.0.as_str())
    }
    pub fn take_code(&mut self, now: Instant) -> Option<String> {
        self.code.take().filter(|c| now < c.1).map(|c| c.0)
    }
    pub fn clear_pulse(&mut self) {
        self.pulse = None;
    }
    pub fn status(&self) -> &'static str {
        match self.link {
            Link::Off => "Kết nối Windows",
            Link::Asking => "Đang xin quyền…",
            Link::Connected => "Windows đã kết nối",
            Link::Denied => "Chưa cấp quyền",
            Link::Unavailable => "Cần bản có gói Windows",
            Link::Retry => "Đang kết nối lại",
        }
    }
    pub fn find(&self, source: Source) -> Option<&Toast> {
        self.previous.iter().find(|t| t.source() == source)
    }
    fn remember(&self, enabled: bool) {
        if let Some(path) = &self.pref {
            if enabled {
                if let Some(dir) = path.parent() {
                    let _ = fs::create_dir_all(dir);
                }
                let _ = fs::write(path, b"on");
            } else {
                let _ = fs::remove_file(path);
            }
        }
    }
}
impl Inbox {
    pub fn init_windows(&mut self, dir: &Path) {
        if self.feed.pref.is_some() {
            return;
        }
        let p = dir.join("windows-notifications-v1");
        let enabled = fs::read(&p).is_ok_and(|bytes| bytes == b"on");
        self.feed.pref = Some(p);
        if enabled {
            self.feed.link = Link::Connected;
            self.feed.next = Some(Instant::now());
        }
    }
    fn disconnect(&mut self, state: Link) {
        self.feed.remember(false);
        self.feed.worker = None;
        self.feed.next = None;
        self.feed.permission = None;
        self.feed.previous.clear();
        self.feed.synced = false;
        self.feed.clear_pulse();
        self.feed.code = None;
        self.undo = None;
        self.feed.link = state;
        self.notes
            .retain(|n| !matches!(n.source, Source::Windows(..)));
        self.changed = true;
    }
    pub fn toggle_windows(&mut self) {
        if self.feed.connected() {
            self.disconnect(Link::Off);
            return;
        }
        if self.feed.link == Link::Asking {
            return;
        }
        let Ok(listener) = ListenerApi::Current() else {
            self.disconnect(Link::Unavailable);
            return;
        };
        match listener.GetAccessStatus() {
            Ok(Access::Allowed) => self.allow(),
            Ok(Access::Denied) if self.feed.link == Link::Denied => {
                activate(&Action::Open("ms-settings:privacy-notifications".into()));
            }
            _ => match listener.RequestAccessAsync() {
                Ok(op) => {
                    self.feed.permission = Some(op);
                    self.feed.link = Link::Asking;
                }
                Err(_) => self.disconnect(Link::Unavailable),
            },
        }
    }
    fn allow(&mut self) {
        self.feed.link = Link::Connected;
        self.feed.remember(true);
        self.feed.next = Some(Instant::now());
        self.changed = true;
    }
    pub fn remove_native(&mut self, id: u64) -> bool {
        let Some(Source::Windows(key, time)) = self.note(id).map(|n| n.source) else {
            return false;
        };
        if !self.feed.connected() {
            return false;
        }
        let Ok(api) = ListenerApi::Current() else {
            return false;
        };
        if api.GetAccessStatus().ok() != Some(Access::Allowed)
            || api
                .GetNotification(key)
                .and_then(|n| n.CreationTime())
                .map(|t| t.UniversalTime)
                .ok()
                != Some(time)
            || api.RemoveNotification(key).is_err()
        {
            return false;
        }
        self.notes.retain(|n| n.id != id);
        self.undo = None;
        self.changed = true;
        true
    }
    pub fn poll_windows(&mut self, now: Instant) -> bool {
        if let Some(p) = &self.feed.permission {
            if matches!(p.Status(), Ok(AsyncStatus::Started)) {
                return false;
            }
            let result = p.GetResults();
            let _ = p.Close();
            self.feed.permission = None;
            match result {
                Ok(Access::Allowed) => self.allow(),
                Ok(Access::Denied) => self.disconnect(Link::Denied),
                Ok(_) => self.disconnect(Link::Off),
                Err(_) => self.disconnect(Link::Unavailable),
            }
            return true;
        }
        if !self.feed.connected() {
            return false;
        }
        if let Some(job) = &self.feed.worker {
            if !job.is_finished() {
                return false;
            }
            match self.feed.worker.take().unwrap().join() {
                Ok(Ok(Some(snapshot))) => {
                    let retry = self.feed.link == Link::Retry;
                    self.feed.link = Link::Connected;
                    self.feed.next = Some(now + Duration::from_secs(3));
                    self.accept(snapshot, now);
                    return retry || self.changed;
                }
                Ok(Ok(None)) => self.disconnect(Link::Denied),
                _ => {
                    // Discard stale private contents even on transient broker errors.
                    self.accept(Vec::new(), now);
                    self.feed.synced = false;
                    self.feed.clear_pulse();
                    self.feed.link = Link::Retry;
                    self.feed.next = Some(now + Duration::from_secs(10));
                }
            }
            return true;
        }
        if self.feed.next.is_some_and(|next| next <= now) {
            self.feed.next = Some(now + Duration::from_secs(10));
            self.feed.worker = std::thread::Builder::new()
                .name("Aether notifications".into())
                .spawn(|| unsafe {
                    RoInitialize(RO_INIT_MULTITHREADED)?;
                    let result = fetch();
                    RoUninitialize();
                    result
                })
                .ok()
        }
        false
    }
    pub(in super::super) fn demo_toast(&mut self, item: Toast, now: Instant) {
        self.feed.link = Link::Connected;
        self.feed.synced = true;
        let earlier = self.feed.previous.iter().cloned();
        self.accept([item].into_iter().chain(earlier).collect(), now);
    }
    fn accept(&mut self, snapshot: Vec<Toast>, now: Instant) {
        let live = self.feed.synced;
        let announce = live && !self.quiet;
        self.feed.synced = true;
        if self.feed.previous == snapshot {
            return;
        }
        if let Some((Recover::Hidden(n), _)) = &self.undo
            && matches!(n.source, Source::Windows(..))
            && !snapshot.iter().any(|t| t.source() == n.source)
        {
            self.undo = None;
        }
        self.notes.retain(|n| {
            !matches!(n.source, Source::Windows(..))
                || snapshot.iter().any(|t| t.source() == n.source)
        });
        for item in snapshot.iter().rev() {
            let src = item.source();
            let label = clean(
                &format!(
                    "{} · {}{}{}",
                    item.app,
                    item.title,
                    if item.body.is_empty() { "" } else { " · " },
                    item.body
                ),
                670,
            );
            if let Some(note) = self.notes.iter_mut().find(|n| n.source == src) {
                if label != note.text {
                    note.text = label;
                    note.unread = true;
                }
            } else if self.feed.find(src).is_none() {
                self.push(&label, src, now);
                // Somebody is waiting for a code, quiet or not.
                if live && let Some(code) = item.code() {
                    self.feed.code = Some((code, now + GOOD));
                }
                if announce {
                    self.feed.pulse = Some((src, now + Duration::from_secs(5)));
                }
                if let Some(n) = self.notes.first_mut() {
                    n.text = label;
                    n.at = item.clock();
                }
            }
        }
        self.feed.previous = snapshot;
        self.changed = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Only runs inside the temporary package created by Test-NotificationPackage.ps1"]
    fn own_windows_toast() {
        use windows::Win32::Storage::Packaging::Appx::GetCurrentApplicationUserModelId;
        let mut len = 256;
        let mut id = [0u16; 256];
        let result = unsafe { GetCurrentApplicationUserModelId(&mut len, PWSTR(id.as_mut_ptr())) };
        if result != ERROR_SUCCESS || len < 2 {
            return;
        }
        let id = String::from_utf16_lossy(&id[..len as usize - 1]);
        if !id.to_ascii_lowercase().starts_with("aethersmoke.check.") {
            return;
        }
        let report = std::env::current_exe()
            .unwrap()
            .with_file_name("windows-test.txt");
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() }
        let test = roundtrip(&id);
        unsafe { RoUninitialize() }
        let msg=match test{
            Ok(())=>"PASS silent Windows toast, application identity, title, body, inbox search and removal of test item only.".to_owned(),
            Err(e)=>format!("FAIL {e}")
        };
        fs::write(report, msg.clone()).unwrap();
        assert!(msg.starts_with("PASS"), "{msg}");
    }
    #[test]
    #[ignore = "Only reads the disposable package's own synthetic notification"]
    fn portable_windows_toast() {
        use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        let path = std::env::current_exe().unwrap();
        if path.file_name().unwrap() != "probe.exe" {
            return;
        }
        let id = fs::read_to_string(path.with_file_name("ready.txt")).unwrap();
        let name = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy();
        assert!(
            name.starts_with("AetherSmoke.Check.")
                && id.starts_with(&format!("{name}_"))
                && id.ends_with("!Bar")
        );
        let mut n = 0;
        assert!(
            unsafe { GetCurrentPackageFullName(&mut n, PWSTR::null()) }
                != ERROR_INSUFFICIENT_BUFFER
        );
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() }
        let probe = (|| -> anyhow::Result<()> {
            let api = ListenerApi::Current()?;
            ensure!(api.GetAccessStatus()? == Access::Allowed, "Unavailable");
            let all = api.GetNotificationsAsync(NotificationKinds::Toast)?.get()?;
            for n in all {
                if !n
                    .AppInfo()
                    .and_then(|a| a.AppUserModelId())
                    .is_ok_and(|m| m.to_string().eq_ignore_ascii_case(&id))
                {
                    continue;
                }
                let item = Toast::read(&n)?;
                ensure!(
                    item.body == "Studio 08" && item.title == "Aether Test",
                    "Unexpected toast"
                );
                ensure!(activate_package(&item.app_id), "Package activation failed");
                for _ in 0..35 {
                    if path.with_file_name("activated.txt").is_file() {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                anyhow::bail!("Activation timed out");
            }
            anyhow::bail!("Portable listener did not find own toast")
        })();
        unsafe { RoUninitialize() }
        fs::write(path.with_file_name("portable-read.txt"),match probe{
            Ok(())=>"PASS portable listener read the test toast and opened the matching packaged fixture.".to_owned(),
            Err(e)=>format!("FAIL {e}")
        }).unwrap()
    }
    fn roundtrip(id: &str) -> anyhow::Result<()> {
        use windows::{
            Data::Xml::Dom::XmlDocument,
            UI::Notifications::{ToastNotification, ToastNotificationManager},
        };
        let api = ListenerApi::Current()?;
        ensure!(
            api.GetAccessStatus()? == Access::Allowed,
            "Permission unavailable. No prompt requested."
        );
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(r#"<toast><visual><binding template="ToastGeneric"><text>Aether Test</text><text>Studio 08</text></binding></visual><audio silent="true"/></toast>"#))?;
        let sample = ToastNotification::CreateToastNotification(&xml)?;
        sample.SetSuppressPopup(true)?;
        sample.SetTag(&HSTRING::from("aether08"))?;
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id))?;
        notifier.Show(&sample)?;
        let check = (|| -> anyhow::Result<()> {
            for _ in 0..16 {
                std::thread::sleep(Duration::from_millis(340));
                let all = api.GetNotificationsAsync(NotificationKinds::Toast)?.get()?;
                for n in all {
                    // Check only the source identity before ever asking Windows
                    // for the visual or text of our own disposable notification.
                    if !n
                        .AppInfo()
                        .and_then(|i| i.AppUserModelId())
                        .is_ok_and(|s| s.to_string().eq_ignore_ascii_case(id))
                    {
                        continue;
                    }
                    let item = Toast::read(&n)?;
                    ensure!(
                        item.title == "Aether Test" && item.body == "Studio 08",
                        "Unexpected test toast"
                    );
                    let key = item.id;
                    let mut inbox = Inbox::default();
                    inbox.feed.link = Link::Connected;
                    inbox.accept(vec![item], Instant::now());
                    ensure!(
                        inbox.entries().len() == 1 && inbox.unread() == 1,
                        "No match"
                    );
                    let exe = std::env::current_exe()?;
                    fs::write(exe.with_file_name("ready.txt"), id)?;
                    for _ in 0..100 {
                        if exe.with_file_name("portable-read.txt").exists() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100))
                    }
                    ensure!(inbox.remove_native(inbox.notes[0].id), "Removal failed");
                    for _ in 0..12 {
                        if api.GetNotification(key).is_err() {
                            return Ok(());
                        }
                        std::thread::sleep(Duration::from_millis(125));
                    }
                    anyhow::bail!("Test toast still present")
                }
            }
            anyhow::bail!("Test package notification unavailable")
        })();
        let _ = notifier.Hide(&sample);
        check
    }
    #[test]
    fn the_first_sync_and_quiet_hours_say_nothing() {
        let mut s = State::default();
        let now = Instant::now();
        let mut sample = Toast {
            id: 1,
            time: 123_000_000,
            app: "Lịch".into(),
            app_id: String::new(),
            title: "Riêng tư".into(),
            body: "123456".into(),
        };
        s.inbox.accept(vec![sample.clone()], now);
        assert!(s.inbox.feed.pulse(now).is_none());
        sample.id = 2;
        s.inbox.accept(vec![sample.clone()], now);
        assert!(s.inbox.feed.pulse(now).is_some());
        assert!(s.inbox.feed.pulse(now + Duration::from_secs(6)).is_none());
        s.inbox.quiet = true;
        sample.id = 3;
        s.inbox.accept(vec![sample], now);
        assert!(s.inbox.feed.pulse(now).is_none());
    }
    #[test]
    fn native_sync_reconciles_local_dismiss_and_revocation() {
        let now = Instant::now();
        let mut inbox = Inbox::default();
        inbox.push("local", Source::Clock, now);
        let mut item = Toast {
            id: 44,
            time: 123_000_000,
            app: "Ứng dụng".into(),
            app_id: String::new(),
            title: "Xong".into(),
            body: "Tài liệu".into(),
        };
        inbox.accept(vec![item.clone()], now);
        let id = inbox.notes[0].id;
        inbox.read_all();
        inbox.accept(vec![item.clone()], now);
        assert_eq!(inbox.unread(), 0);
        item.title = "Mới".into();
        inbox.accept(vec![item.clone()], now);
        assert_eq!(inbox.unread(), 1);
        assert_eq!(inbox.notes[0].id, id);
        inbox.dismiss(id);
        inbox.accept(vec![item.clone()], now);
        assert_eq!(inbox.notes.len(), 1);
        item.time += 1;
        inbox.accept(vec![item], now);
        assert_eq!(inbox.notes.len(), 2);
        inbox.disconnect(Link::Denied);
        assert_eq!(inbox.notes.len(), 1);
        assert!(inbox.feed.previous.is_empty());
        assert_eq!(inbox.notes[0].text, "local");
    }
}
