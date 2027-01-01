//! Local intentions. Only allow-listed actions or a shortcut discovered in Start can launch.
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, Memory::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Snip,
    Shots,
    Window(HWND),
    Windows,
    Workspace(usize),
    Open(String),
    Resource(String),
    Timer(u32),
    Copy(String),
    Media,
    Home,
    Inbox,
    Alert(u64),
    ToggleTimer(bool),
    MoreTime,
}
#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub kind: &'static str,
    pub action: Action,
}
impl Entry {
    pub fn new(name: impl Into<String>, kind: &'static str, action: Action) -> Self {
        Self {
            name: name.into(),
            kind,
            action,
        }
    }
}
pub fn timer(text: &str) -> Option<u32> {
    let (prefix, mut tail) = text.trim().split_once(' ')?;
    if !matches!(prefix, "timer" | "focus" | "hẹn" | "hen") {
        return None;
    }
    let mut total = 0u32;
    let mut last_unit = u32::MAX;
    while !tail.trim().is_empty() {
        tail = tail.trim_start();
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        let n = tail[..digits].parse::<u32>().ok()?;
        tail = tail[digits..].trim_start();
        let end = tail
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(tail.len());
        let scale = match &tail[..end] {
            "" if last_unit == u32::MAX && tail.is_empty() => 60,
            "h" | "hour" | "hours" | "giờ" | "gio" => 3600,
            "p" | "m" | "min" | "mins" | "minute" | "minutes" | "phút" | "phut" => 60,
            "s" | "sec" | "second" | "seconds" | "giây" | "giay" => 1,
            _ => return None,
        };
        if scale >= last_unit {
            return None;
        }
        total = total.checked_add(n.checked_mul(scale)?)?;
        last_unit = scale;
        tail = &tail[end..];
    }
    (1..=86400).contains(&total).then_some(total)
}
/// The sums of the app, for one line. What is copied has no gaps in it.
pub fn worked(q: &str) -> Option<crate::sum::Shown> {
    crate::sum::asked(q).map(|v| crate::sum::show(&v))
}
pub fn calculation(q: &str) -> Option<String> {
    worked(q).map(|s| s.plain())
}
pub fn duration(s: u32) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
#[derive(Default)]
pub struct Countdown {
    pub end: Option<Instant>,
    pub held: Option<u32>,
}
impl Countdown {
    pub fn start(&mut self, now: Instant, secs: u32) {
        self.end = Some(now + Duration::from_secs(secs as u64));
        self.held = None;
    }
    pub fn left(&self, now: Instant) -> Option<u32> {
        self.held.or_else(|| {
            self.end
                .map(|end| end.saturating_duration_since(now).as_secs_f64().ceil() as u32)
        })
    }
    pub fn toggle(&mut self, now: Instant) {
        if let Some(v) = self.held {
            self.start(now, v)
        } else if self.left(now) == Some(0) {
            *self = Self::default()
        } else {
            self.held = self.left(now);
            self.end = None;
        }
    }
}
unsafe extern "system" fn collect(hwnd: HWND, p: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd).as_bool()
            && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize == 0
        {
            let mut title = [0; 260];
            let n = GetWindowTextW(hwnd, &mut title);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != std::process::id() && n > 0 && crate::desktop::allowed(hwnd) {
                let name = String::from_utf16_lossy(&title[..n as usize]);
                if name != "Program Manager" {
                    (*(p.0 as *mut Vec<Entry>)).push(Entry::new(
                        name,
                        "Cửa sổ",
                        Action::Window(hwnd),
                    ));
                }
            }
        }
    }
    TRUE
}
pub fn windows_now() -> Vec<Entry> {
    let mut items = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(collect),
            LPARAM((&mut items as *mut Vec<Entry>) as isize),
        );
    }
    items
}
pub fn shortcuts() -> Vec<Entry> {
    let mut items = Vec::new();
    let mut stack: Vec<_> = ["APPDATA", "ProgramData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|x| {
            (
                PathBuf::from(x).join("Microsoft/Windows/Start Menu/Programs"),
                0,
            )
        })
        .collect();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(ft) = e.file_type() else {
                continue;
            };
            let path = e.path();
            if depth < 5 && ft.is_dir() {
                stack.push((path, depth + 1));
            } else if ft.is_file()
                && path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
            {
                let name = path.file_stem().unwrap().to_string_lossy().to_string();
                if !name.to_lowercase().contains("uninstall") {
                    items.push(Entry::new(
                        name,
                        "Ứng dụng",
                        Action::Open(path.to_string_lossy().to_string()),
                    ));
                }
            }
            if items.len() >= 1024 {
                return items;
            }
        }
    }
    // What the Store has installed has no shortcut in these folders.
    for app in packaged() {
        let known = |e: &Entry| e.name.eq_ignore_ascii_case(&app.name);
        if items.len() < 1024 && !items.iter().any(known) {
            items.push(app);
        }
    }
    // Aether's own, which are beside this program.
    if crate::suite::exe().is_some() {
        items.extend((crate::suite::ALL.iter().enumerate()).map(|(i, one)| {
            let name = crate::words::say(one.name).into_owned();
            Entry::new(name, "Ứng dụng", Action::Open(crate::suite::face(i)))
        }));
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items
}
/// Programs of the Store are named like this instead of having a file.
pub const STORE: &str = r"shell:AppsFolder\";
fn packaged() -> Vec<Entry> {
    use windows::Win32::System::Com::*;
    let text = |item: &IShellItem, form| unsafe {
        let name = item.GetDisplayName(form).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        text
    };
    let list = || -> Result<Vec<Entry>> {
        let mut out = vec![];
        unsafe {
            let root: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
            let each: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut one = [None];
                if each.Next(&mut one, None).is_err() {
                    break;
                }
                let [Some(item)] = one else { break };
                let id = text(&item, SIGDN_PARENTRELATIVEPARSING);
                let name = text(&item, SIGDN_NORMALDISPLAY);
                if let (Some(id), Some(name)) = (id, name)
                    && id.contains('!')
                    && !id.contains(['\\', '/', '"'])
                {
                    let open = Action::Open(format!("{STORE}{id}"));
                    out.push(Entry::new(name, "Ứng dụng", open));
                }
            }
        }
        Ok(out)
    };
    unsafe {
        // The caller is a thread of its own, or has done this already.
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let found = list().unwrap_or_default();
        if ready.is_ok() {
            CoUninitialize();
        }
        found
    }
}
#[path = "search.rs"]
pub(crate) mod ranking;
pub use ranking::{Context, contextual, filter_titles};
// Package identifiers originate from Windows, never from notification text.
pub fn activate_package(id: &str) -> bool {
    use windows::Win32::System::Com::*;
    if id.is_empty() || id.contains(['\0', '"', '\\', '/']) {
        return false;
    }
    unsafe {
        let mgr: Result<IApplicationActivationManager> = CoCreateInstance(
            &ApplicationActivationManager,
            None,
            CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
        );
        mgr.and_then(|m| m.ActivateApplication(&HSTRING::from(id), PCWSTR::null(), AO_NONE))
            .is_ok()
    }
}
pub fn activate(item: &Action) -> bool {
    unsafe {
        match item {
            Action::Window(h)
                if IsWindow(*h).as_bool()
                    && IsWindowVisible(*h).as_bool()
                    && crate::desktop::allowed(*h) =>
            {
                if IsIconic(*h).as_bool() {
                    let _ = ShowWindowAsync(*h, SW_RESTORE);
                }
                SetForegroundWindow(*h).as_bool()
            }
            Action::Open(path) if crate::suite::which(path).is_some() => {
                crate::suite::open(&path[crate::suite::OWN.len()..], None)
            }
            Action::Open(path) => {
                ShellExecuteW(
                    None,
                    w!("open"),
                    &HSTRING::from(path),
                    None,
                    None,
                    SW_SHOWNORMAL,
                )
                .0 > 32
            }
            _ => false,
        }
    }
}
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
const UNICODE: u32 = 13;
pub fn paste(hwnd: HWND) -> Result<String> {
    unsafe {
        OpenClipboard(hwnd)?;
        let _guard = Clipboard;
        if IsClipboardFormatAvailable(15).is_ok() {
            let handle = HDROP(GetClipboardData(15)?.0);
            let n = DragQueryFileW(handle, u32::MAX, None);
            if !(1..=32).contains(&n) {
                return Err(Error::from(E_BOUNDS));
            }
            let mut paths = Vec::new();
            for i in 0..n {
                let size = DragQueryFileW(handle, i, None);
                if size == 0 || size > 4096 {
                    return Err(Error::from(E_BOUNDS));
                }
                let mut buf = vec![0; size as usize + 1];
                if DragQueryFileW(handle, i, Some(&mut buf)) != size {
                    return Err(Error::from(E_FAIL));
                }
                paths.push(String::from_utf16_lossy(&buf[..size as usize]));
            }
            let text = paths.join("\n");
            if text.encode_utf16().count() > 4096 {
                return Err(Error::from(E_BOUNDS));
            }
            return Ok(text);
        }
        let mem = HGLOBAL(GetClipboardData(UNICODE)?.0 as *mut _);
        let len = (GlobalSize(mem) / 2).min(4097);
        let data = GlobalLock(mem).cast::<u16>();
        if data.is_null() {
            return Err(Error::from_win32());
        }
        let slice = std::slice::from_raw_parts(data, len);
        let text = slice
            .iter()
            .position(|&x| x == 0)
            .map(|n| String::from_utf16_lossy(&slice[..n]));
        let _ = GlobalUnlock(mem);
        text.ok_or_else(|| Error::from(E_BOUNDS))
    }
}
pub fn copy(hwnd: HWND, text: &str) -> Result<()> {
    put(hwnd, text, false)
}
/// A code is for one use. It stays out of the history of the clipboard and is
/// not sent to the other devices of the account.
pub fn copy_code(hwnd: HWND, text: &str) -> Result<()> {
    put(hwnd, text, true)
}
/// One zero, the way these formats say no.
unsafe fn deny(name: PCWSTR) -> Result<()> {
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4)?;
        if let Err(e) = SetClipboardData(RegisterClipboardFormatW(name), HANDLE(mem.0 as isize)) {
            let _ = GlobalFree(mem);
            return Err(e);
        }
        Ok(())
    }
}
fn put(hwnd: HWND, text: &str, secret: bool) -> Result<()> {
    unsafe {
        OpenClipboard(hwnd)?;
        let _guard = Clipboard;
        let units: Vec<_> = text.encode_utf16().chain([0]).collect();
        let mem = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
        let data = GlobalLock(mem).cast::<u16>();
        if data.is_null() {
            let _ = GlobalFree(mem);
            return Err(Error::from_win32());
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), data, units.len());
        let _ = GlobalUnlock(mem);
        if let Err(e) =
            EmptyClipboard().and_then(|_| SetClipboardData(UNICODE, HANDLE(mem.0 as isize)))
        {
            let _ = GlobalFree(mem);
            return Err(e);
        }
        if secret {
            deny(w!("ExcludeClipboardContentFromMonitorProcessing"))?;
            deny(w!("CanIncludeInClipboardHistory"))?;
            deny(w!("CanUploadToCloudClipboard"))?;
        }
        Ok(())
    }
}
#[derive(Default, Clone)]
pub struct Signals {
    pub quotas: [Option<u8>; 2],
    pub event: String,
    pub stamp: Option<std::time::SystemTime>,
}
pub fn signals() -> Signals {
    let mut out = Signals::default();
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        let root = PathBuf::from(dir).join("AetherSmoke");
        for (i, file) in ["codex.txt", "claude.txt", "event.txt"].iter().enumerate() {
            let path = root.join(file);
            let Ok(m) = fs::metadata(&path) else { continue };
            let Ok(age) = m
                .modified()
                .and_then(|v| v.elapsed().map_err(std::io::Error::other))
            else {
                continue;
            };
            if m.len() > 512 || age.as_secs() >= if i == 2 { 45 } else { 3600 } {
                continue;
            }
            let Ok(s) = fs::read_to_string(path) else {
                continue;
            };
            if i < 2 {
                out.quotas[i] = s.trim().parse().ok().filter(|&n| n <= 100);
            } else {
                out.stamp = m.modified().ok();
                out.event = s
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(80)
                    .collect();
            }
        }
    }
    out
}
#[derive(Default)]
pub struct Track {
    pub name: String,
    pub artist: String,
    pub shuffle: bool,
    /// Not at all, the whole list, or this one.
    pub repeat: u8,
    pub playing: bool,
    pub position: u32,
    pub length: u32,
    /// Another place of it can be played.
    pub seek: bool,
    pub rejected: bool,
}
pub struct Music {
    active: std::cell::Cell<bool>,
    tx: std::sync::mpsc::SyncSender<u8>,
    rx: std::sync::mpsc::Receiver<Track>,
}
impl Music {
    pub fn new() -> Self {
        let (tx, commands) = std::sync::mpsc::sync_channel(2);
        let (info, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use windows::{
                Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager,
                Win32::System::Com::*,
            };
            unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
            }
            // Delay the WinRT proxy until the first explicit request in Compact.
            // The hardware renderer retains automatic session discovery.
            let mut manager = None;
            let mut selected: Option<
                windows::Media::Control::GlobalSystemMediaTransportControlsSession,
            > = None;
            while let Ok(command) = commands.recv() {
                let mgr =
                    manager.get_or_insert_with(|| Manager::RequestAsync().and_then(|op| op.get()));
                let title = (|| -> Result<Track> {
                    use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
                    let manager = mgr.as_ref().map_err(|_| Error::from_win32())?;
                    let sessions=manager.GetSessions()?;
                    let list:Vec<_>=(0..sessions.Size()?).filter_map(|i|sessions.GetAt(i).ok()).collect();
                    if command==9{selected=None}
                    if selected.as_ref().is_some_and(|s|!list.contains(s)){
                        selected=None;
                        if matches!(command,1..=3|5..=8|10..=110){return Err(Error::from(E_FAIL))}
                    }
                    let mut session=match &selected{Some(s)=>s.clone(),None=>manager.GetCurrentSession()?};
                    if command==4&&!list.is_empty(){
                      let n=list.iter().position(|s|s==&session).map_or(0,|i|(i+1)%list.len());
                      session=list[n].clone();selected=Some(session.clone());
                    }
                    let info=session.GetPlaybackInfo()?;
                    let shuffle=info.IsShuffleActive().and_then(|v|v.Value()).unwrap_or(false);
                    let repeat=info.AutoRepeatMode().and_then(|v|v.Value()).unwrap_or(Repeat::None);
                    let accepted=(||->Result<bool>{
                    match command{
                        1=>session.TryTogglePlayPauseAsync()?.get(),
                        2=>session.TrySkipNextAsync()?.get(),
                        3=>session.TrySkipPreviousAsync()?.get(),
                        7=>session.TryChangeShuffleActiveAsync(!shuffle)?.get(),
                        8=>session.TryChangeAutoRepeatModeAsync(match repeat {Repeat::None=>Repeat::List,Repeat::List=>Repeat::Track,_=>Repeat::None})?.get(),
                        5|6|10..=110=>{
                            let timeline=session.GetTimelineProperties()?;
                            let start=timeline.StartTime()?.Duration;
                            let end=timeline.EndTime()?.Duration;
                            if end<=start||!info.Controls()?.IsPlaybackPositionEnabled()?{return Ok(false)}
                            let target=match command{
                              5|6=>timeline.Position()?.Duration.saturating_add(if command==5{-100_000_000}else{100_000_000}).clamp(start,end),
                              _=>start.saturating_add(end.saturating_sub(start)/100*i64::from(command-10))
                            };
                            session.TryChangePlaybackPositionAsync(target)?.get()
                        }
                        _=>Ok(true)
                    }
                    })().unwrap_or(false);
                    let media = session.TryGetMediaPropertiesAsync()?.get()?;
                    let playing=session.GetPlaybackInfo()?.PlaybackStatus()?==windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                    let (position,length)=(||->Result<_>{
                      let t=session.GetTimelineProperties()?;
                      let start=t.StartTime()?.Duration;
                      let secs=|ticks:i64| (ticks.saturating_sub(start)/10000000).clamp(0,604800) as u32;
                      Ok((secs(t.Position()?.Duration),secs(t.EndTime()?.Duration)))
                    })().unwrap_or_default();
                    Ok(Track{shuffle,repeat:match repeat{Repeat::None=>0,Repeat::List=>1,_=>2},name:media.Title()?.to_string_lossy().replace(['\n','\r']," "),artist:media.Artist().unwrap_or_default().to_string_lossy().replace(['\n','\r']," "),playing,position:position.min(length),length,seek:length>0&&session.GetPlaybackInfo()?.Controls()?.IsPlaybackPositionEnabled().unwrap_or(false),rejected:!accepted})
                })()
                .unwrap_or_default();
                if info.send(title).is_err() {
                    break;
                }
            }
            drop(manager);
            unsafe {
                CoUninitialize();
            }
        });
        Self {
            tx,
            rx,
            active: Default::default(),
        }
    }
    pub fn monitoring(&self) -> bool {
        self.active.get()
    }
    pub fn request(&self, command: u8) {
        self.active.set(true);
        let _ = self.tx.try_send(command);
    }
    pub fn latest(&self) -> Option<Track> {
        self.rx.try_iter().last()
    }
}
#[cfg(test)]
mod tests {
    use super::ranking::search;
    use super::*;
    #[test]
    fn local_units_and_invalid_input() {
        for (s, want) in [
            ("15,6 in sang cm", "39,624 cm"),
            ("68°F to °C", "20 °C"),
            ("2giờ→phút", "120 phút"),
            ("1 GiB -> MiB", "1024 MiB"),
            ("-40 c to f", "-40 °F"),
        ] {
            assert_eq!(calculation(s).as_deref(), Some(want));
        }
        for s in ["NaN cm to in", "5 kg sang cm", "4m", "100 to 150"] {
            assert!(calculation(s).is_none());
        }
    }
    #[test]
    fn understands_explicit_vietnamese_durations() {
        for (query, sec) in [
            ("hẹn 1 giờ 20 phút", 4800),
            ("timer 2m30s", 150),
            ("hen 15 phut", 900),
            ("hẹn 20 giây", 20),
            ("focus 1h05p10s", 3910),
        ] {
            assert_eq!(timer(query), Some(sec));
        }
        for query in [
            "timer 25ms",
            "hẹn 1 giờ 20",
            "timer 1m1m",
            "timer 0",
            "timer 24h1s",
            "timer +5",
            "5m",
        ] {
            assert_eq!(timer(query), None);
        }
    }
    #[test]
    fn intent() {
        assert_eq!(calculation("18% of 240").as_deref(), Some("43,2"));
        assert_eq!(calculation("-2 * 3").as_deref(), Some("-6"));
        assert!(calculation("1/0").is_none());
        for (q, n) in [
            ("128*4+16", "528"),
            ("2+3*4", "14"),
            ("(2+3)*4 - 1", "19"),
            ("12 x 8 / 3", "32"),
            ("200 + 15%", "230"),
            ("-(4-10)", "6"),
        ] {
            assert_eq!(calculation(q).as_deref(), Some(n), "{q}");
        }
        for q in [
            "42",
            "-5",
            "2+",
            "(2+3",
            "2)",
            "1.2.3+1",
            "a+b",
            "",
            "()",
            "2026-12-15",
            "29/12/2026",
            "090-123-4567",
        ] {
            assert_eq!(calculation(q), None, "{q}");
        }
        assert!(calculation(&"(".repeat(5000)).is_none());
        assert_eq!(timer("focus 25"), Some(1500));
        assert_eq!(timer("timer 8s"), Some(8));
        assert_eq!(timer("timer 1 hour 20 minutes"), Some(4800));
        assert!(timer("timer 99999999").is_none());
        assert_eq!(
            search("time", &[], &[])[0].action,
            Action::Open("ms-settings:dateandtime".to_owned())
        );
        assert!(search("cmd /c whoami", &[], &[]).is_empty());
    }
    #[test]
    fn explicit_paste() {}
    #[test]
    fn clock() {
        let t = Instant::now();
        let mut c = Countdown::default();
        c.start(t, 60);
        c.toggle(t + Duration::from_secs(5));
        assert_eq!(c.left(t + Duration::from_secs(121)), Some(55));
        c.toggle(t + Duration::from_secs(121));
        assert_eq!(c.left(t + Duration::from_secs(176)), Some(0));
    }
}
/// Windows master volume. A stale endpoint is discarded after device removal.
#[derive(Default)]
pub struct Volume(Option<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume>);
impl Volume {
    /// Only called for explicit clicks or releases on the mixer.
    pub fn adjust(&mut self, gain: Option<u8>) -> Option<u8> {
        self.0 = None;
        self.read()?;
        let d = self.0.as_ref()?;
        unsafe {
            if let Some(value) = gain {
                d.SetMasterVolumeLevelScalar(value.min(100) as f32 / 100., std::ptr::null())
                    .ok()?;
                if value > 0 {
                    d.SetMute(false, std::ptr::null()).ok()?;
                }
            } else {
                let muted = d.GetMute().ok()?.as_bool();
                d.SetMute(!muted, std::ptr::null()).ok()?;
            }
        }
        self.read()
    }
    pub fn read(&mut self) -> Option<u8> {
        use windows::Win32::{Media::Audio::*, System::Com::*};
        unsafe {
            if self.0.is_none() {
                let e: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let endpoint = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
                self.0 = endpoint.Activate(CLSCTX_ALL, None).ok();
            }
            let dev = self.0.as_ref()?;
            if dev.GetMute().ok().is_some_and(|m| m.as_bool()) {
                return Some(0);
            }
            if let Ok(v) = dev.GetMasterVolumeLevelScalar() {
                return Some((v * 100.).round() as u8);
            }
            self.0 = None;
            None
        }
    }
}

pub(crate) use crate::haul::drop_payload;
pub fn copy_files(hwnd: HWND, paths: &[&str]) -> Result<()> {
    if paths.is_empty()
        || paths.len() > 32
        || paths.iter().any(|p| p.is_empty() || p.contains('\0'))
    {
        return Err(Error::from(E_INVALIDARG));
    }
    let data = drop_payload(paths);
    unsafe {
        OpenClipboard(hwnd)?;
        let _guard = Clipboard;
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2)?;
        let ptr = GlobalLock(mem).cast::<u16>();
        if ptr.is_null() {
            let _ = GlobalFree(mem);
            return Err(Error::from(E_FAIL));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(mem);
        if let Err(e) = EmptyClipboard().and_then(|_| SetClipboardData(15, HANDLE(mem.0 as isize)))
        {
            let _ = GlobalFree(mem);
            return Err(e);
        }
    }
    Ok(())
}
#[test]
fn shell_drop_order() {
    let paths = [r"C:\Ảnh\đêm.png", r"C:\Tài liệu"];
    let data = drop_payload(&paths);
    let mut parts = data[10..].split(|n| *n == 0);
    for p in paths {
        assert_eq!(String::from_utf16(parts.next().unwrap()).unwrap(), p);
    }
    assert_eq!(data[data.len() - 2..], [0, 0]);
}
