//! The services of the machine: work that Windows and others do in the background. One
//! question to the one who runs them brings all of them with their state. How each of
//! them starts and what it is for is read once.
use super::*;
use std::collections::HashMap;
use std::sync::{Arc, mpsc::Receiver};
use windows::Win32::{Security::SC_HANDLE, System::Services::*, UI::WindowsAndMessaging::IsIconic};

const LINE: f32 = 50.;
const BAR: Id = 4;
const WHICH: Id = 100;
const DO: Id = 110;
const NO: Id = 118;
const ROW: Id = 3_000_000;
pub const IDS: std::ops::Range<Id> = ROW..ROW + 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Rests,
    /// On its way from one to the other, or held.
    Between,
    Runs,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Start {
    #[default]
    Unknown,
    Early,
    Late,
    Asked,
    Never,
}
impl Start {
    fn say(self) -> &'static str {
        match self {
            Start::Unknown => "",
            Start::Early => "Cùng máy",
            Start::Late => "Cùng máy, trễ một chút",
            Start::Asked => "Khi cần",
            Start::Never => "Đã tắt",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub key: String,
    pub name: String,
    pub words: String,
    pub path: String,
    pub id: u32,
    pub state: State,
    pub start: Start,
    /// Somebody else than Microsoft has brought it.
    pub guest: bool,
}
struct Hand(SC_HANDLE);
impl Drop for Hand {
    fn drop(&mut self) {
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}
fn desk() -> Option<Hand> {
    let right = SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE;
    unsafe { OpenSCManagerW(None, None, right) }.ok().map(Hand)
}
fn open(desk: &Hand, key: &str, right: u32) -> windows::core::Result<Hand> {
    unsafe { OpenServiceW(desk.0, &HSTRING::from(key), right) }.map(Hand)
}
/// All of them as they are now, without what is read once.
fn list(desk: &Hand, paper: &mut Vec<u64>) -> Vec<Service> {
    // More than this is never given at once.
    paper.resize(32 << 10, 0);
    let (mut out, mut next) = (vec![], 0);
    for _ in 0..16 {
        let (mut need, mut count) = (0, 0);
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(paper.as_mut_ptr().cast::<u8>(), paper.len() * 8)
        };
        let done = unsafe {
            EnumServicesStatusExW(
                desk.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(bytes),
                &mut need,
                &mut count,
                Some(&mut next),
                None,
            )
        };
        let more = done
            .as_ref()
            .is_err_and(|e| e.code() == ERROR_MORE_DATA.to_hresult());
        if done.is_err() && !more {
            break;
        }
        let first = paper.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
        for one in unsafe { std::slice::from_raw_parts(first, count as usize) } {
            let now = &one.ServiceStatusProcess;
            let text = |s: windows::core::PWSTR| unsafe { s.to_string() }.unwrap_or_default();
            out.push(Service {
                key: text(one.lpServiceName),
                name: text(one.lpDisplayName),
                id: now.dwProcessId,
                state: match now.dwCurrentState {
                    SERVICE_RUNNING => State::Runs,
                    SERVICE_STOPPED => State::Rests,
                    _ => State::Between,
                },
                ..Default::default()
            });
        }
        if !more {
            break;
        }
    }
    out
}
/// What does not change while one looks: how it starts, what it is for, where it lies.
fn learn(desk: &Hand, one: &mut Service, paper: &mut [u64]) -> Option<()> {
    let h = open(desk, &one.key, SERVICE_QUERY_CONFIG).ok()?;
    let size = std::mem::size_of_val(paper) as u32;
    let mut need = 0;
    unsafe {
        let how = paper.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        QueryServiceConfigW(h.0, Some(how), size, &mut need).ok()?;
        let line = (*how).lpBinaryPathName.to_string().unwrap_or_default();
        one.path = crate::startup::program(&line)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        one.guest = guest(&one.path);
        one.start = match (*how).dwStartType {
            SERVICE_AUTO_START => Start::Early,
            SERVICE_DEMAND_START => Start::Asked,
            SERVICE_DISABLED => Start::Never,
            _ => Start::Unknown,
        };
        let bytes = std::slice::from_raw_parts_mut(paper.as_mut_ptr().cast::<u8>(), size as usize);
        let words = SERVICE_CONFIG_DESCRIPTION;
        if QueryServiceConfig2W(h.0, words, Some(&mut *bytes), &mut need).is_ok() {
            let text = (*bytes.as_ptr().cast::<SERVICE_DESCRIPTIONW>()).lpDescription;
            if !text.is_null() {
                let text = text.to_string().unwrap_or_default();
                // Without its words Windows gives the place where they should have been.
                if !text.starts_with('@') {
                    one.words = text.split_whitespace().collect::<Vec<_>>().join(" ");
                }
            }
        }
        let late = SERVICE_CONFIG_DELAYED_AUTO_START_INFO;
        if one.start == Start::Early
            && QueryServiceConfig2W(h.0, late, Some(&mut *bytes), &mut need).is_ok()
            && (*bytes.as_ptr().cast::<SERVICE_DELAYED_AUTO_START_INFO>())
                .fDelayedAutostart
                .as_bool()
        {
            one.start = Start::Late;
        }
    }
    Some(())
}
/// By where it lies, since to read who signed each of them takes seconds. What makers of
/// hardware bring lies in a store of its own within the folder of Windows.
fn guest(path: &str) -> bool {
    let low = path.to_lowercase();
    let windows = std::env::var("SystemRoot").map_or(r"c:\windows".into(), |w| w.to_lowercase());
    !(low.is_empty()
        || low.starts_with(&windows) && !low.contains(r"\driverstore\")
        || low.contains(r"\windows defender")
        || low.contains(r"\microsoft\")
        || low.contains(r"\common files\microsoft shared\"))
}
/// Looks again and again until nobody holds the other end of `there`.
fn watch(window: HWND, there: std::sync::Weak<()>, tell: &dyn Fn(Vec<Service>) -> bool) {
    let Some(desk) = desk() else { return };
    let (mut paper, mut page) = (vec![], vec![0u64; 1 << 10]);
    let mut known: HashMap<String, Service> = HashMap::new();
    let mut last = vec![];
    loop {
        let mut all = list(&desk, &mut paper);
        // At first only their names: these are there at once.
        if last.is_empty() && !tell(all.clone()) {
            return;
        }
        for one in &mut all {
            let k = known.entry(one.key.clone()).or_insert_with(|| {
                let mut one = one.clone();
                let _ = learn(&desk, &mut one, &mut page);
                one
            });
            (one.words, one.path) = (k.words.clone(), k.path.clone());
            (one.start, one.guest) = (k.start, k.guest);
        }
        if all != last {
            last = all.clone();
            if !tell(all) {
                return;
            }
        }
        for i in 0.. {
            std::thread::sleep(Duration::from_millis(250));
            if there.strong_count() == 0 {
                return;
            }
            if i >= 4 && !unsafe { IsIconic(window) }.as_bool() {
                break;
            }
        }
    }
}
/// These watch over the machine and its games. Nobody stops them from here.
const KEPT: [&str; 9] = [
    "windefend",
    "wdnissvc",
    "mdcoresvc",
    "sense",
    "wscsvc",
    "securityhealthservice",
    "mpssvc",
    "vgc",
    "faceitservice",
];
fn kept(key: &str) -> bool {
    KEPT.iter().any(|k| key.eq_ignore_ascii_case(k))
}
/// Whether this person may start and stop it.
fn may(key: &str) -> bool {
    desk().is_some_and(|d| open(&d, key, SERVICE_START | SERVICE_STOP).is_ok())
}
fn stops(d: &Hand, key: &str) -> windows::core::Result<()> {
    let h = open(d, key, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut now = SERVICE_STATUS::default();
    unsafe { ControlService(h.0, SERVICE_CONTROL_STOP, &mut now)? };
    let end = Instant::now() + Duration::from_secs(20);
    while now.dwCurrentState != SERVICE_STOPPED && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        unsafe { QueryServiceStatus(h.0, &mut now)? };
    }
    Ok(())
}
fn starts(d: &Hand, key: &str) -> windows::core::Result<()> {
    let h = open(d, key, SERVICE_START)?;
    unsafe { StartServiceW(h.0, None) }
}
fn change(key: &str, what: Id) -> &'static str {
    let done = || -> windows::core::Result<()> {
        let d = desk().ok_or(windows::core::Error::from_win32())?;
        if what != 0 {
            stops(&d, key)?;
        }
        if what != 1 {
            starts(&d, key)?;
        }
        Ok(())
    };
    let is = |e: &windows::core::Error, w: WIN32_ERROR| e.code() == w.to_hresult();
    match done() {
        Ok(()) if what == 1 => "Đã dừng",
        Ok(()) => "Đang chạy",
        Err(e) if is(&e, ERROR_ACCESS_DENIED) => "Windows không cho đổi, cần quyền quản trị",
        Err(e) if is(&e, ERROR_DEPENDENT_SERVICES_RUNNING) => "Dịch vụ khác đang cần nó",
        Err(e) if is(&e, ERROR_SERVICE_DISABLED) => "Dịch vụ này đã bị tắt trong Windows",
        Err(_) => "Dịch vụ không trả lời",
    }
}
/// What the page wants from the window around it.
pub enum Wish {
    Process(u32),
    Folder(PathBuf),
}
pub struct Page {
    hear: Option<Receiver<Vec<Service>>>,
    _there: Arc<()>,
    doing: Option<Receiver<&'static str>>,
    all: Vec<Service>,
    rows: Vec<usize>,
    /// Everything, what runs, what others have brought.
    which: u8,
    lead: Option<String>,
    list: Scroll,
    space: Area,
    find: String,
    /// How many share the process of a number.
    crowd: HashMap<u32, u32>,
}
impl Page {
    pub fn new(window: HWND, demo: bool) -> Self {
        let there = Arc::new(());
        let (weak, at) = (Arc::downgrade(&there), window.0);
        let hear = (!demo).then(|| aside(window, move |tell| watch(HWND(at), weak, tell)));
        let mut page = Self {
            hear,
            _there: there,
            doing: None,
            all: if demo { sample() } else { vec![] },
            rows: vec![],
            which: 0,
            lead: None,
            list: Scroll::default(),
            space: [0.; 4],
            find: String::new(),
            crowd: HashMap::new(),
        };
        page.arrange();
        page
    }
    fn arrange(&mut self) {
        let words = files::plain(self.find.trim());
        self.crowd.clear();
        for s in self.all.iter().filter(|s| s.id != 0) {
            *self.crowd.entry(s.id).or_default() += 1;
        }
        let fits = |s: &Service| {
            (match self.which {
                1 => s.state != State::Rests,
                2 => s.guest,
                _ => true,
            }) && (words.is_empty()
                || files::plain(&s.name).contains(&words)
                || files::plain(&s.key).contains(&words)
                || files::plain(&s.words).contains(&words))
        };
        self.rows = (0..self.all.len())
            .filter(|i| fits(&self.all[*i]))
            .collect();
        self.rows
            .sort_by_cached_key(|i| files::plain(&self.all[*i].name));
    }
    pub fn seek(&mut self, words: &str) {
        self.find = words.into();
        self.arrange();
    }
    /// True when there is something new to be seen.
    pub fn hear(&mut self, c: &mut Cue) {
        let mut news = false;
        while let Some(all) = self.hear.as_ref().and_then(|r| r.try_recv().ok()) {
            self.all = all;
            news = true;
        }
        if news {
            self.arrange();
        }
        if let Some(words) = self.doing.as_ref().and_then(|r| r.try_recv().ok()) {
            self.doing = None;
            c.say(words);
        }
    }
    fn chosen(&self) -> Option<&Service> {
        let key = self.lead.as_ref()?;
        self.all.iter().find(|s| s.key == *key)
    }
    pub fn draw(&mut self, p: &mut Pen, c: &mut Cue, memory: &dyn Fn(u32) -> u64) {
        let [w, h] = p.size;
        let runs = self.all.iter().filter(|s| s.state != State::Rests).count();
        let words = format!("{runs} dịch vụ đang chạy");
        p.text(
            &words,
            [20., HEAD + 10., w - 40., 30.],
            Face::Bold,
            20.,
            LOUD,
            Side::Left,
        );
        let words = "Việc mà Windows và ứng dụng khác làm ngầm khi máy chạy.";
        p.text(
            words,
            [20., HEAD + 40., w - 40., 22.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
        let mut x = w - 20.;
        for (i, name) in ["Tất cả", "Đang chạy", "Ngoài Microsoft"]
            .into_iter()
            .enumerate()
            .rev()
        {
            let wide = p.fits("", name);
            x -= wide;
            let at = [x, HEAD + 14., wide, 30.];
            p.pill(WHICH + i as u64, at, "", name, self.which == i as u8);
            x -= 6.;
        }
        self.space = [12., HEAD + 76., w - 18., h - HEAD - 86.];
        let [sx, sy, sw, sh] = self.space;
        let all = self.rows.len() as f32 * LINE + 6.;
        c.moving |= self.list.step(all, sh, c.dt);
        p.spot(3, self.space, Kind::Ground, "");
        p.clip(self.space);
        for n in self.list.rows(LINE, self.rows.len()) {
            let one = &self.all[self.rows[n]];
            let y = sy + n as f32 * LINE - self.list.at;
            let at = [sx, y, sw - 10., LINE];
            let id = ROW + n as u64;
            let mine = self.lead.as_ref() == Some(&one.key);
            if mine || p.hot == Some(id) {
                let a = if mine { 0.13 } else { 0.05 };
                p.plate([at[0], y + 1., at[2], LINE - 2.], 12., a);
            }
            // Full while it works, a ring while it rests.
            let dot = [sx + 20., y + 17.];
            let runs = one.state != State::Rests;
            if runs {
                p.dot(
                    dot,
                    4.,
                    1.,
                    if one.state == State::Runs { 0.95 } else { 0.5 },
                );
            } else {
                p.edge([dot[0] - 4., dot[1] - 4., 8., 8.], 4., 0.4);
            }
            let side = 210f32.min(sw * 0.34);
            let room = (sw - 10. - 38. - side - 12.).max(60.);
            let a = if runs { LOUD } else { 0.72 };
            p.raw(
                &one.name,
                [sx + 38., y + 6., room, 22.],
                Face::Text,
                13.,
                a,
                Side::Left,
            );
            p.raw(
                &one.words,
                [sx + 38., y + 26., room, 18.],
                Face::Text,
                12.,
                CALM,
                Side::Left,
            );
            let right = [sx + sw - 24. - side, y + 6., side, 22.];
            p.text(one.start.say(), right, Face::Text, 12., CALM, Side::Right);
            if one.id != 0 {
                let many = self.crowd.get(&one.id).copied().unwrap_or(1);
                let words = if many > 1 {
                    format!("Chung tiến trình với {} cái khác", many - 1)
                } else {
                    match memory(one.id) {
                        0 => String::new(),
                        n => crate::vitals::bytes(n),
                    }
                };
                let at = [right[0], y + 26., side, 18.];
                p.text(&words, at, Face::Text, 12., 0.7, Side::Right);
            }
            p.spot(id, at, Kind::Row, &crate::words::name(&one.name));
        }
        p.unclip();
        self.list.bar(p, BAR, [sx + sw - 10., sy, 10., sh]);
        if self.rows.is_empty() {
            let words = if self.all.is_empty() {
                "Đang hỏi Windows…"
            } else {
                "Không có dịch vụ nào như vậy"
            };
            p.text(words, self.space, Face::Text, 14., CALM, Side::Middle);
        }
    }
    fn act(&mut self, what: Id, c: &mut Cue) -> Option<Wish> {
        let one = self.chosen()?.clone();
        match what {
            0..=2 => {
                let key = one.key;
                self.doing = Some(aside(c.window, move |tell| {
                    tell(change(&key, what));
                }));
            }
            3 => return Some(Wish::Process(one.id)),
            4 => {
                let dir = Path::new(&one.path).parent().filter(|d| d.is_dir())?;
                return Some(Wish::Folder(dir.into()));
            }
            5 => {
                clip::put(&format!("{} ({})", one.name, one.key));
                c.say("Đã chép");
            }
            _ => {}
        }
        None
    }
    /// None when the page has no use for it.
    pub fn on(&mut self, e: &Event, demo: bool, c: &mut Cue) -> Option<Option<Wish>> {
        match e {
            Event::Press { id: BAR, at, .. } => self.list.pull(*at, self.space, true),
            Event::Pull { id: BAR, at } => self.list.pull(*at, self.space, false),
            Event::Press { id, .. } if IDS.contains(id) => {
                let n = *self.rows.get((id - ROW) as usize)?;
                self.lead = Some(self.all[n].key.clone());
            }
            Event::Click { id, .. } if (WHICH..WHICH + 3).contains(id) => {
                self.which = (id - WHICH) as u8;
                self.arrange();
                self.list.jump(0.);
                c.veil(self.space);
            }
            Event::Right { id: Some(id), at } if IDS.contains(id) => {
                let n = *self.rows.get((id - ROW) as usize)?;
                let one = self.all[n].clone();
                self.lead = Some(one.key.clone());
                let (kept, runs) = (kept(&one.key), one.state == State::Runs);
                let free = !kept && self.doing.is_none() && (demo || may(&one.key));
                let some = |id, glyph, name, on| {
                    let mut i = item(DO + id, glyph, name, "");
                    i.on = on;
                    i
                };
                let mut all = vec![];
                if free && runs {
                    all.push(some(1, "\u{e71a}", "Dừng…", true));
                    all.push(some(2, "\u{e72c}", "Chạy lại", true));
                } else if free {
                    let on = one.state == State::Rests && one.start != Start::Never;
                    all.push(some(0, "\u{e768}", "Chạy", on));
                } else {
                    let why = if kept {
                        "Giữ để bảo vệ máy và game"
                    } else {
                        "Cần quyền quản trị để đổi"
                    };
                    all.push(some(6, "\u{e72e}", why, false));
                }
                all.push(some(3, "\u{ecaa}", "Xem tiến trình", one.id != 0));
                all.push(some(4, "\u{e838}", "Mở chỗ chứa", !one.path.is_empty()));
                all.push(some(5, "\u{e8c8}", "Chép tên", true));
                c.menu(*at, all);
            }
            Event::Chosen(id) if *id == DO + 1 => {
                let name = self.chosen()?.name.clone();
                let title = format!("{} {name}?", crate::words::say("Dừng"));
                c.ask(
                    &crate::words::name(&title),
                    "Ứng dụng đang cần dịch vụ này có thể ngừng chạy đúng. Lần mở máy sau nó lại chạy như cũ.",
                    vec![item(NO, "", "Thôi", ""), item(NO + 1, "", "Dừng", "")],
                );
            }
            Event::Chosen(NO) => {}
            Event::Chosen(id) if *id == NO + 1 => return Some(self.act(1, c)),
            Event::Chosen(id) if (DO..DO + 8).contains(id) => return Some(self.act(id - DO, c)),
            Event::Wheel { by, .. } => self.list.by(-by * LINE * 2.),
            Event::Key(k) if matches!(k.code, 0x26 | 0x28) && !self.rows.is_empty() => {
                let here = self
                    .rows
                    .iter()
                    .position(|n| Some(&self.all[*n].key) == self.lead.as_ref());
                let n = match (here, k.code) {
                    (None, _) => 0,
                    (Some(n), 0x26) => n.saturating_sub(1),
                    (Some(n), _) => (n + 1).min(self.rows.len() - 1),
                };
                self.lead = Some(self.all[self.rows[n]].key.clone());
                self.list.show(n as f32 * LINE, LINE);
            }
            Event::Key(k) if k.code == 0x0d => {
                let one = self.chosen().filter(|s| s.id != 0)?;
                return Some(Some(Wish::Process(one.id)));
            }
            Event::Key(k) if k.code == 0x43 && k.ctrl => return Some(self.act(5, c)),
            _ => return None,
        }
        Some(None)
    }
}
fn sample() -> Vec<Service> {
    let one =
        |(name, words, id, runs, start, guest): (&str, &str, u32, bool, Start, bool)| Service {
            key: name.into(),
            name: crate::words::say(name).into_owned(),
            words: crate::words::say(words).into_owned(),
            path: String::new(),
            id,
            state: if runs { State::Runs } else { State::Rests },
            start,
            guest,
        };
    use Start::*;
    [
        (
            "Âm thanh",
            "Đưa tiếng của mọi ứng dụng ra loa.",
            196,
            true,
            Early,
            false,
        ),
        (
            "Card đồ họa",
            "Giữ màn hình và bảng điều khiển của hãng.",
            200,
            true,
            Early,
            true,
        ),
        (
            "Cập nhật trình duyệt",
            "Tìm bản mới của trình duyệt.",
            0,
            false,
            Late,
            true,
        ),
        (
            "Chia sẻ tệp",
            "Cho máy khác trong nhà mở thư mục dùng chung.",
            204,
            true,
            Early,
            false,
        ),
        ("In ấn", "Giữ hàng đợi của máy in.", 208, true, Early, false),
        (
            "Lịch hẹn việc",
            "Chạy việc đã hẹn vào đúng giờ.",
            204,
            true,
            Early,
            false,
        ),
        (
            "Màu màn hình",
            "Giữ hồ sơ màu của từng màn hình.",
            0,
            false,
            Asked,
            false,
        ),
        (
            "Sao lưu của hãng máy",
            "Chép dữ liệu sang ổ khác.",
            212,
            true,
            Late,
            true,
        ),
        (
            "Tìm kiếm",
            "Lập mục lục để tìm tệp cho nhanh.",
            216,
            true,
            Late,
            false,
        ),
        (
            "Truy cập từ xa",
            "Cho nơi khác vào máy này.",
            0,
            false,
            Never,
            false,
        ),
    ]
    .map(one)
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_brought_a_service_is_told_by_its_place() {
        assert!(!guest(r"C:\Windows\System32\svchost.exe") && !guest(""));
        assert!(guest(
            r"C:\WINDOWS\System32\DriverStore\FileRepository\nv.inf\nv.exe"
        ));
        assert!(guest(r"C:\Program Files\Trò chơi\giúp.exe"));
        assert!(!guest(r"C:\Program Files (x86)\Microsoft\EdgeUpdate\u.exe"));
        assert!(!guest(
            r"C:\ProgramData\Microsoft\Windows Defender\Platform\4\MsMpEng.exe"
        ));
    }
    #[test]
    fn the_list_is_searched_and_parted() {
        let mut p = Page::new(HWND(0), true);
        assert!(p.rows.len() == p.all.len() && p.crowd[&204] == 2);
        p.which = 2;
        p.arrange();
        assert!(p.rows.len() == 3 && p.rows.iter().all(|n| p.all[*n].guest));
        p.which = 0;
        p.seek("muc luc");
        assert_eq!(p.rows.len(), 1, "without marks, and in what it is for");
    }
    /// Only counts and times. Nothing is started or stopped.
    #[test]
    fn windows_tells_about_its_services() {
        let d = desk().unwrap();
        let (mut paper, mut page) = (vec![], vec![0u64; 1 << 10]);
        let t = Instant::now();
        let mut all = list(&d, &mut paper);
        let first = t.elapsed();
        let keys: std::collections::HashSet<_> = all.iter().map(|s| s.key.clone()).collect();
        assert!(all.len() > 50 && keys.len() == all.len());
        assert!(all.iter().any(|s| s.state == State::Runs && s.id != 0));
        for s in &mut all {
            let _ = learn(&d, s, &mut page);
        }
        let told = all.iter().filter(|s| !s.words.is_empty()).count();
        println!(
            "{} services in {first:?}, all about them {:?}, {told} say what they are for, {} of others",
            all.len(),
            t.elapsed(),
            all.iter().filter(|s| s.guest).count()
        );
        assert!(told * 2 > all.len());
        // A normal user may look and not touch, and nobody touches the guards.
        assert!(kept("WinDefend") && !kept("Spooler") && !may("RpcSs"));
        assert_eq!(change("không có dịch vụ này", 0), "Dịch vụ không trả lời");
    }
}
