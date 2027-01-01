//! Files. Folders open as fast as Windows can read them, one types to find something,
//! and the weight of a whole folder stands beside it when one asks for it.
use super::*;
use crate::haul::{self, Job};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::os::windows::ffi::OsStringExt;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    mpsc::Receiver,
};
use std::time::SystemTime;
use windows::Win32::{
    Storage::FileSystem::*,
    System::{Com::*, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
};

const SIDE: f32 = 206.;
const LINE: f32 = 38.;
const CARD: [f32; 2] = [138., 146.];
const TOP: f32 = HEAD + 50.;
const FOOT: f32 = 30.;

const BACK: Id = 1;
const NEXT: Id = 2;
const UP: Id = 3;
const FIND: Id = 4;
const NEW: Id = 5;
const GRID: Id = 6;
const WEIGH: Id = 7;
const LOOK: Id = 8;
const BAR: Id = 9;
const GROUND: Id = 10;
const NAME: Id = 11;
const ROUTE: Id = 12;
const PLACE: Id = 100;
const CRUMB: Id = 200;
const SORT: Id = 300;
const DO: Id = 400;
const ROW: Id = 10_000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    Name,
    Size,
    Time,
}
#[derive(Clone, Debug)]
struct Row {
    name: String,
    path: PathBuf,
    folder: bool,
    faint: bool,
    size: u64,
    time: Option<SystemTime>,
}
/// Files on their way into a pack or out of one.
struct Packing {
    hear: Receiver<Result<PathBuf>>,
    done: Arc<AtomicU64>,
    all: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    words: &'static str,
}
impl Drop for Packing {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}
struct Read {
    dir: PathBuf,
    rows: std::io::Result<Vec<Row>>,
}
struct Place {
    glyph: &'static str,
    name: String,
    path: PathBuf,
    /// How much of a drive is taken, and what is free.
    room: Option<(f32, u64)>,
}
pub struct Files {
    dir: PathBuf,
    past: Vec<PathBuf>,
    ahead: Vec<PathBuf>,
    rows: Vec<Row>,
    /// Which of them are shown, in their order.
    shown: Vec<usize>,
    chosen: BTreeSet<usize>,
    lead: usize,
    anchor: usize,
    state: Option<String>,
    reading: Option<Receiver<Read>>,
    seeking: Option<Receiver<Vec<Row>>>,
    /// It has looked everywhere.
    sought: bool,
    packing: Option<Packing>,
    /// What the last job was about, and who keeps it from being done.
    tried: Vec<PathBuf>,
    holds: Option<Receiver<Option<(String, PathBuf)>>>,
    weighing: Option<Receiver<(PathBuf, u64)>>,
    weights: HashMap<PathBuf, u64>,
    places: Vec<Place>,
    find: Field,
    route: Option<Field>,
    naming: Option<(usize, Field, String)>,
    /// To be chosen as soon as it is seen.
    fresh: Option<PathBuf>,
    by: (By, bool),
    grid: bool,
    look: bool,
    list: Scroll,
    art: Option<Art>,
    typed: Instant,
    pulled: bool,
    watch: Option<Watch>,
    demo: bool,
    /// Where the list was the last time it was drawn.
    space: Area,
}
/// Windows tells when something in a folder changes. Until then this costs nothing.
struct Watch {
    stop: HANDLE,
    dir: PathBuf,
}
impl Watch {
    fn on(dir: &Path, window: HWND) -> Option<Self> {
        unsafe {
            let stop = CreateEventW(None, true, false, None).ok()?;
            let name = HSTRING::from(dir.as_os_str());
            let what = FILE_NOTIFY_CHANGE_FILE_NAME
                | FILE_NOTIFY_CHANGE_DIR_NAME
                | FILE_NOTIFY_CHANGE_SIZE
                | FILE_NOTIFY_CHANGE_LAST_WRITE;
            let Ok(news) = FindFirstChangeNotificationW(&name, false, what) else {
                let _ = CloseHandle(stop);
                return None;
            };
            let (window, stopped, news) = (window.0, stop.0, news.0);
            let _ = std::thread::Builder::new()
                .stack_size(64 << 10)
                .spawn(move || {
                    let (stop, news) = (HANDLE(stopped), HANDLE(news));
                    while WaitForMultipleObjects(&[stop, news], false, INFINITE) == WAIT_EVENT(1) {
                        CHANGED.store(true, Relaxed);
                        stage::wake(HWND(window));
                        // A folder that is being written to is read again twice a second at most.
                        if WaitForSingleObject(stop, 500) == WAIT_OBJECT_0
                            || FindNextChangeNotification(news).is_err()
                        {
                            break;
                        }
                    }
                    let _ = FindCloseChangeNotification(news);
                    let _ = CloseHandle(stop);
                });
            Some(Self {
                stop,
                dir: dir.into(),
            })
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.stop);
        }
    }
}
static CHANGED: AtomicBool = AtomicBool::new(false);

fn row(dir: &Path, f: &dir::Found) -> Row {
    let name = String::from_utf16_lossy(f.name);
    let since = u64::try_from(f.time - 116_444_736_000_000_000).ok();
    Row {
        path: dir.join(std::ffi::OsString::from_wide(f.name)),
        name,
        folder: f.folder(),
        faint: f.marks & 6 != 0,
        size: f.size,
        time: since.map(|n| {
            std::time::UNIX_EPOCH + Duration::new(n / 10_000_000, (n % 10_000_000) as u32 * 100)
        }),
    }
}
fn read(dir: &Path) -> std::io::Result<Vec<Row>> {
    let mut rows = vec![];
    dir::each(dir, |f| rows.push(row(dir, &f)))?;
    Ok(rows)
}
/// What can be opened here: zips by this program, the others by a part of Windows.
fn packed(name: &str) -> bool {
    kind(name) == Sort::Pack
        && !matches!(
            name.rsplit_once('.')
                .map(|e| e.1.to_ascii_lowercase())
                .as_deref(),
            Some("iso" | "cab")
        )
}
pub fn glyph(name: &str, folder: bool) -> &'static str {
    if folder {
        return "\u{e8b7}";
    }
    match kind(name) {
        Sort::Picture => "\u{eb9f}",
        Sort::Film => "\u{e714}",
        Sort::Sound => "\u{e8d6}",
        Sort::Paper => "\u{e8a5}",
        Sort::Book => "\u{ea90}",
        Sort::Pack => "\u{e7b8}",
        Sort::Program => "\u{ecaa}",
        Sort::Other => "\u{e7c3}",
    }
}
/// A name one can compare: a2 comes before a10, and capitals do not matter.
pub fn order(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b) = (HSTRING::from(a), HSTRING::from(b));
    unsafe { StrCmpLogicalW(&a, &b) }.cmp(&0)
}
/// Letters without their marks, so that "bao cao" finds "Báo cáo".
pub fn plain(s: &str) -> String {
    use windows::Win32::Globalization::*;
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let wide: Vec<u16> = s.encode_utf16().collect();
    let mut out = vec![0u16; wide.len() * 4 + 8];
    let n = unsafe { FoldStringW(MAP_COMPOSITE, &wide, Some(&mut out)) };
    let text = String::from_utf16_lossy(&out[..n.max(0) as usize]);
    text.chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}
fn drives() -> Vec<Place> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = vec![];
    for i in 0..26u8 {
        if mask >> i & 1 == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i) as char);
        let name = HSTRING::from(root.as_str());
        // A drive in the net may let one wait for long. It is shown without its room.
        let far = unsafe { GetDriveTypeW(&name) } == 4;
        let (mut free, mut all) = (0u64, 0u64);
        let known = !far
            && unsafe { GetDiskFreeSpaceExW(&name, Some(&mut free), Some(&mut all), None) }.is_ok();
        out.push(Place {
            glyph: if far { "\u{e8ce}" } else { "\u{eda2}" },
            name: format!("Ổ {}", (b'A' + i) as char),
            path: root.into(),
            room: (known && all > 0).then(|| ((all - free.min(all)) as f32 / all as f32, free)),
        });
    }
    out
}
/// The drives inside this machine.
fn fixed() -> Vec<PathBuf> {
    let mine = |p: &PathBuf| unsafe { GetDriveTypeW(&HSTRING::from(p.as_os_str())) } == 3;
    drives().into_iter().map(|d| d.path).filter(mine).collect()
}
fn places() -> Vec<Place> {
    let known = |id: &windows::core::GUID| unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        s.map(PathBuf::from)
    };
    let list = [
        (&FOLDERID_Desktop, "\u{e7f4}", "Màn hình"),
        (&FOLDERID_Downloads, "\u{e896}", "Tải về"),
        (&FOLDERID_Documents, "\u{e8a5}", "Tài liệu"),
        (&FOLDERID_Pictures, "\u{e8b9}", "Ảnh"),
        (&FOLDERID_Videos, "\u{e714}", "Video"),
        (&FOLDERID_Music, "\u{e8d6}", "Nhạc"),
        (&FOLDERID_Profile, "\u{e77b}", "Của tôi"),
    ];
    let mut out: Vec<Place> = list
        .into_iter()
        .filter_map(|(id, glyph, name)| {
            Some(Place {
                glyph,
                name: name.into(),
                path: known(id)?,
                room: None,
            })
        })
        .collect();
    out.extend(drives());
    out
}
impl Files {
    pub fn new(at: Option<PathBuf>, demo: bool) -> Self {
        // A file is shown in the folder it lies in, already chosen.
        let (at, fresh) = match at {
            Some(p) if p.is_file() => (p.parent().map(Path::to_owned), Some(p)),
            at => (at, None),
        };
        Self {
            dir: at.unwrap_or_default(),
            past: vec![],
            ahead: vec![],
            rows: vec![],
            shown: vec![],
            chosen: BTreeSet::new(),
            lead: 0,
            anchor: 0,
            state: None,
            reading: None,
            seeking: None,
            sought: false,
            packing: None,
            tried: vec![],
            holds: None,
            weighing: None,
            weights: HashMap::new(),
            places: vec![],
            find: Field::default(),
            route: None,
            naming: None,
            fresh,
            by: (By::Name, false),
            grid: false,
            look: false,
            list: Scroll::default(),
            art: None,
            typed: Instant::now(),
            pulled: false,
            watch: None,
            demo,
            space: [0.; 4],
        }
    }
    fn go(&mut self, to: PathBuf, c: &mut Cue) {
        if to != self.dir {
            self.past.push(std::mem::replace(&mut self.dir, to));
            self.ahead.clear();
        }
        self.enter(c);
    }
    fn enter(&mut self, c: &mut Cue) {
        self.find = Field::default();
        self.route = None;
        self.naming = None;
        self.chosen.clear();
        (self.lead, self.anchor) = (0, 0);
        self.list = Scroll::default();
        (self.seeking, self.weighing) = (None, None);
        self.rows.clear();
        self.shown.clear();
        if let Some(a) = &mut self.art {
            a.forget();
        }
        self.load(c);
        c.veil(self.space);
    }
    fn load(&mut self, c: &mut Cue) {
        if self.demo {
            return;
        }
        let dir = self.dir.clone();
        if self.watch.as_ref().is_none_or(|w| w.dir != dir) {
            self.watch = Watch::on(&dir, c.window);
        }
        self.reading = Some(aside(c.window, move |tell| {
            let rows = read(&dir);
            tell(Read { dir, rows });
        }));
    }
    fn arrange(&mut self) {
        let kept: HashSet<PathBuf> = self.picked().into_iter().collect();
        let lead = self
            .shown
            .get(self.lead)
            .map(|i| self.rows[*i].path.clone());
        let words = plain(self.find.text.trim());
        let all = self.seeking.is_some();
        let (rows, weights) = (&self.rows, &self.weights);
        let mut shown: Vec<usize> = (0..rows.len())
            .filter(|&i| !rows[i].faint || !words.is_empty())
            .filter(|&i| {
                all || words.is_empty()
                    || words.split(' ').all(|w| plain(&rows[i].name).contains(w))
            })
            .collect();
        let (by, down) = self.by;
        let heavy = |r: &Row| {
            if r.folder {
                weights.get(&r.path).copied().unwrap_or(0)
            } else {
                r.size
            }
        };
        shown.sort_by(|&a, &b| {
            let (a, b) = (&rows[a], &rows[b]);
            let first = match by {
                By::Name => b.folder.cmp(&a.folder),
                By::Size => heavy(b).cmp(&heavy(a)),
                By::Time => b.time.cmp(&a.time),
            };
            let first = if down && by != By::Name {
                first.reverse()
            } else {
                first
            };
            let name = order(&a.name, &b.name);
            first.then(if down && by == By::Name {
                name.reverse()
            } else {
                name
            })
        });
        self.shown = shown;
        let mut chosen = BTreeSet::new();
        for (n, i) in self.shown.iter().enumerate() {
            let p = &self.rows[*i].path;
            if kept.contains(p) {
                chosen.insert(n);
            }
            if lead.as_ref() == Some(p) {
                self.lead = n;
            }
            if self.fresh.as_ref() == Some(p) {
                chosen = [n].into();
                (self.lead, self.anchor) = (n, n);
            }
        }
        if self
            .fresh
            .as_ref()
            .is_some_and(|f| self.shown.iter().any(|i| &self.rows[*i].path == f))
        {
            self.fresh = None;
        }
        self.chosen = chosen;
        self.lead = self.lead.min(self.shown.len().saturating_sub(1));
    }
    fn picked(&self) -> Vec<PathBuf> {
        self.chosen
            .iter()
            .filter_map(|n| Some(self.rows[*self.shown.get(*n)?].path.clone()))
            .collect()
    }
    fn row_at(&self, n: usize) -> Option<&Row> {
        self.rows.get(*self.shown.get(n)?)
    }
    fn open(&mut self, c: &mut Cue) {
        let list: Vec<Row> = self
            .chosen
            .iter()
            .filter_map(|n| self.row_at(*n).cloned())
            .collect();
        if let [one] = &list[..]
            && one.folder
        {
            return self.go(one.path.clone(), c);
        }
        for r in list.iter().take(12) {
            if r.folder {
                launch("files", &r.path);
            } else {
                launch_file(&r.path, c);
            }
        }
    }
    fn up(&mut self, c: &mut Cue) {
        if let Some(p) = self.dir.parent().map(PathBuf::from) {
            let from = self.dir.clone();
            self.go(p, c);
            self.fresh = Some(from);
        } else if !self.dir.as_os_str().is_empty() {
            self.go(PathBuf::new(), c);
        }
    }
    fn weigh(&mut self, c: &mut Cue) {
        let dirs: Vec<PathBuf> = self
            .rows
            .iter()
            .filter(|r| r.folder)
            .map(|r| r.path.clone())
            .collect();
        self.by = (By::Size, false);
        self.weighing = Some(aside(c.window, move |tell| {
            let gone = AtomicBool::new(false);
            let stop = || gone.load(Relaxed);
            // One folder after the other, each on all threads: the first results come at once.
            let (say, hear) = std::sync::mpsc::channel();
            std::thread::scope(|s| {
                s.spawn(|| {
                    dir::crew(move || {
                        for d in dirs {
                            let n = dir::weight(&d, &stop);
                            if say.send((d, n)).is_err() || stop() {
                                return;
                            }
                        }
                    })
                });
                for one in hear {
                    if !tell(one) {
                        gone.store(true, Relaxed);
                        return;
                    }
                }
            });
        }));
    }
    /// Everything below this folder whose name has these words in it.
    fn seek(&mut self, c: &mut Cue) {
        let words: Vec<String> = plain(self.find.text.trim())
            .split(' ')
            .map(String::from)
            .collect();
        let mut todo = if self.dir.as_os_str().is_empty() {
            fixed()
        } else {
            vec![self.dir.clone()]
        };
        self.rows.clear();
        self.shown.clear();
        self.chosen.clear();
        self.sought = false;
        self.seeking = Some(aside(c.window, move |tell| {
            let Ok(pool) = rayon::ThreadPoolBuilder::new().stack_size(1 << 20).build() else {
                return;
            };
            let mut most = 4000;
            // A handful of folders at a time on all threads: what is near comes first, and
            // every handful shows at once what it has found.
            let mut from = 0;
            while from < todo.len() && most > 0 {
                let to = todo.len().min(from + 400);
                let some: Vec<(Vec<PathBuf>, Vec<Row>)> = pool.install(|| {
                    let look = |d: &PathBuf| {
                        let (mut deeper, mut found) = (vec![], vec![]);
                        let _ = dir::each(d, |f| {
                            if f.folder() && !f.door() {
                                deeper.push(d.join(std::ffi::OsString::from_wide(f.name)));
                            }
                            let name = plain(&String::from_utf16_lossy(f.name));
                            if words.iter().all(|w| name.contains(w)) {
                                found.push(row(d, &f));
                            }
                        });
                        (deeper, found)
                    };
                    todo[from..to].par_iter().map(look).collect()
                });
                from = to;
                // What has been looked at need not be kept.
                if from > 20_000 {
                    todo.drain(..from);
                    from = 0;
                }
                let mut news = vec![];
                for (deeper, found) in some {
                    todo.extend(deeper);
                    news.extend(found);
                }
                news.truncate(most);
                most -= news.len();
                if !tell(news) {
                    return;
                }
            }
        }));
        c.veil(self.space);
    }
    fn pack(&mut self, list: Vec<PathBuf>, open: bool, c: &mut Cue) {
        let (done, all, stop) = (
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let (d, a, s) = (done.clone(), all.clone(), stop.clone());
        let hear = aside(c.window, move |tell| {
            let halt = || s.load(Relaxed);
            if open {
                for p in list {
                    tell(zip::open(&p, &d, &halt));
                }
            } else {
                a.store(zip::heft(&list), Relaxed);
                tell(zip::close(&list, &d, &halt));
            }
        });
        let words = if open {
            "Đang giải nén"
        } else {
            "Đang nén"
        };
        self.packing = Some(Packing {
            hear,
            done,
            all,
            stop,
            words,
        });
    }
    fn job(&mut self, job: Job, c: &mut Cue) {
        self.tried = match &job {
            Job::Bin(v) | Job::Move(v, _) => v.clone(),
            Job::Name(one, _) => vec![one.clone()],
            _ => vec![],
        };
        if !haul::give(job, c.window) {
            c.say("Windows chưa nhận việc này");
        }
    }
    fn act(&mut self, id: Id, c: &mut Cue) {
        let list = self.picked();
        match id - DO {
            0 => self.open(c),
            1 => {
                for p in &list {
                    with_windows(p, "open", c);
                }
            }
            2 | 3 if !list.is_empty() => {
                let cut = id - DO == 2;
                match haul::offer(c.window, &list, cut) {
                    Ok(()) => c.say(if cut {
                        "Đã cắt. Dán vào chỗ mới"
                    } else {
                        "Đã chép"
                    }),
                    Err(_) => c.say("Khay nhớ tạm đang bận"),
                }
            }
            4 => {
                if let Some((what, cut)) = haul::taken(c.window) {
                    let to = self.dir.clone();
                    self.job(
                        if cut {
                            Job::Move(what, to)
                        } else {
                            Job::Copy(what, to)
                        },
                        c,
                    );
                    if cut {
                        haul::settle(c.window);
                    }
                }
            }
            5 => {
                if let Some(r) = self.row_at(self.lead) {
                    let (stem, end) = haul::parts(&r.path, r.folder);
                    self.naming = Some((self.lead, Field::with(&stem), end));
                }
            }
            6 if !list.is_empty() => self.job(Job::Bin(list), c),
            7 => self.job(Job::Folder(self.dir.clone(), "Thư mục mới".into()), c),
            8 => {
                let words: Vec<_> = list.iter().map(|p| p.to_string_lossy()).collect();
                clip::put(&words.join("\n"));
                c.say("Đã chép đường dẫn");
            }
            9 => {
                if let Some(p) = list.first().or(Some(&self.dir)) {
                    with_windows(p, "properties", c);
                }
            }
            10 => self.job(Job::Undo, c),
            11 => launch("files", &self.dir),
            12 => {
                for p in &list {
                    launch("notes", p);
                }
            }
            13 if self.packing.is_none() && !list.is_empty() => self.pack(list, false, c),
            14 if self.packing.is_none() && !list.is_empty() => self.pack(list, true, c),
            13 | 14 => c.say("Đang có một gói chưa xong"),
            15 if !list.is_empty() => launch_all("tasks", &list),
            _ => {}
        }
    }
    fn select(&mut self, n: usize, k: &Key) {
        if k.shift {
            let (a, b) = (self.anchor.min(n), self.anchor.max(n));
            if !k.ctrl {
                self.chosen.clear();
            }
            self.chosen.extend(a..=b);
        } else if k.ctrl {
            if !self.chosen.remove(&n) {
                self.chosen.insert(n);
            }
            self.anchor = n;
        } else {
            self.chosen = [n].into();
            self.anchor = n;
        }
        self.lead = n;
    }
    fn columns(&self) -> usize {
        if self.grid {
            ((self.space[2] - 12.) / CARD[0]).floor().max(1.) as usize
        } else {
            1
        }
    }
    fn place_of(&self, n: usize) -> Area {
        let [x, y, w, _] = self.space;
        if self.grid {
            let cols = self.columns();
            let wide = (w - 12.) / cols as f32;
            let at = [(n % cols) as f32 * wide, (n / cols) as f32 * CARD[1]];
            [x + at[0], y + at[1] - self.list.at, wide, CARD[1]]
        } else {
            [x, y + n as f32 * LINE - self.list.at, w - 10., LINE]
        }
    }
    fn reveal(&mut self) {
        let (row, high) = if self.grid {
            (self.lead / self.columns(), CARD[1])
        } else {
            (self.lead, LINE)
        };
        self.list.show(row as f32 * high, high);
    }
}
impl Files {
    fn head(&mut self, p: &mut Pen, c: &mut Cue) {
        let w = p.size[0];
        let y = 8.;
        for (i, (id, glyph, name, can)) in [
            (BACK, "\u{e72b}", "Lùi", !self.past.is_empty()),
            (NEXT, "\u{e72a}", "Tới", !self.ahead.is_empty()),
            (
                UP,
                "\u{e74a}",
                "Lên một cấp",
                !self.dir.as_os_str().is_empty(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let at = [SIDE + 14. + i as f32 * 36., y, 32., 30.];
            if can {
                p.button(id, at, glyph, name, false);
            } else {
                p.icon(glyph, at, 13., 0.24);
            }
        }
        let right = w - 130.;
        let find = 210f32.min(w * 0.24);
        let blink = c.blink(self.typed);
        p.field(
            FIND,
            [right - find, y - 1., find, 32.],
            "\u{e721}",
            &self.find,
            "Tìm ở đây",
            blink,
        );
        // The way to here, each part of it a door.
        let (from, to) = (SIDE + 130., right - find - 14.);
        if let Some(f) = &self.route {
            p.field(
                ROUTE,
                [from, y - 1., to - from, 32.],
                "",
                f,
                "Đường dẫn",
                blink,
            );
            return;
        }
        let mut parts: Vec<(String, usize)> = vec![("Máy này".into(), 0)];
        for (i, a) in self
            .dir
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .enumerate()
        {
            let name = a.file_name().map_or_else(
                || a.to_string_lossy().trim_end_matches('\\').to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            if !name.is_empty() {
                parts.push((name, i + 1));
            }
        }
        let wide: Vec<f32> = parts
            .iter()
            .map(|(s, _)| p.width(&crate::words::say(s), Face::Text, 13.).min(180.) + 16.)
            .collect();
        // The end of a long way counts more than its beginning.
        let mut first = 0;
        while first + 1 < parts.len()
            && wide[first..].iter().map(|w| w + 14.).sum::<f32>() > to - from
        {
            first += 1;
        }
        let mut x = from;
        for (n, (name, depth)) in parts.iter().enumerate().skip(first) {
            let id = CRUMB + *depth as u64;
            let last = n + 1 == parts.len();
            let at = [x, y + 1., wide[n].min(to - x), 28.];
            if p.hot == Some(id) {
                p.plate(at, 8., 0.09);
            }
            p.text(
                name,
                [x + 8., at[1], at[2] - 12., 28.],
                Face::Text,
                13.,
                if last { LOUD } else { CALM },
                Side::Left,
            );
            p.spot(id, at, Kind::Button, name);
            x += wide[n];
            if !last {
                p.icon("\u{e76c}", [x, y + 1., 14., 28.], 8., 0.4);
                x += 14.;
            }
        }
        p.spot(
            ROUTE,
            [x + 4., y, (to - x - 4.).max(0.), 30.],
            Kind::Ground,
            "",
        );
    }
    fn side(&mut self, p: &mut Pen) {
        p.icon("\u{e8b7}", [16., 12., 24., 24.], 17., LOUD);
        p.text(
            "Tệp",
            [48., 12., 120., 24.],
            Face::Bold,
            14.,
            LOUD,
            Side::Left,
        );
        let mut y = HEAD + 12.;
        for (i, one) in self.places.iter().enumerate() {
            let drive = one.path.parent().is_none();
            if drive && i > 0 && self.places[i - 1].path.parent().is_some() {
                p.fill([18., y + 6., SIDE - 36., 1.], 0., 1., 0.07);
                y += 14.;
            }
            let high = if one.room.is_some() { 46. } else { 34. };
            let at = [8., y, SIDE - 16., high];
            let id = PLACE + i as u64;
            let here = one.path == self.dir;
            if here || p.hot == Some(id) {
                p.plate(at, 10., if here { 0.1 } else { 0.06 });
            }
            let a = if here { LOUD } else { 0.78 };
            p.icon(one.glyph, [18., y, 20., 34.], 15., a);
            p.text(
                &one.name,
                [48., y, 96., 34.],
                Face::Text,
                13.,
                a,
                Side::Left,
            );
            if let Some((part, free)) = one.room {
                p.text(
                    &crate::vitals::bytes(free),
                    [100., y, SIDE - 118., 34.],
                    Face::Text,
                    12.,
                    CALM,
                    Side::Right,
                );
                p.fill([48., y + 34., SIDE - 66., 3.], 1.5, 1., 0.12);
                p.fill(
                    [48., y + 34., (SIDE - 66.) * part, 3.],
                    1.5,
                    1.,
                    if part > 0.9 { 0.95 } else { 0.6 },
                );
            }
            p.spot(id, at, Kind::Choice(here), &one.name);
            y += high + 2.;
        }
    }
    fn bar(&mut self, p: &mut Pen) {
        let w = p.size[0];
        let name = if self.dir.as_os_str().is_empty() {
            "Máy này".to_string()
        } else {
            let n = self
                .dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            crate::words::name(&n.unwrap_or_else(|| self.dir.to_string_lossy().into_owned()))
        };
        let x = SIDE + 22.;
        p.text(
            &name,
            [x, HEAD + 8., w - x - 420., 32.],
            Face::Bold,
            20.,
            LOUD,
            Side::Left,
        );
        let buttons: [(Id, &str, &str, bool); 4] = [
            (LOOK, "\u{e890}", "Xem nhanh (phím cách)", self.look),
            (
                WEIGH,
                "\u{e9d2}",
                "Cân các thư mục",
                self.weighing.is_some(),
            ),
            (GRID, "\u{f0e2}", "Lưới", self.grid),
            (NEW, "\u{e8f4}", "Thư mục mới", false),
        ];
        for (i, (id, glyph, name, on)) in buttons.into_iter().enumerate() {
            p.button(
                id,
                [w - 50. - i as f32 * 40., HEAD + 8., 34., 34.],
                glyph,
                name,
                on,
            );
        }
    }
    fn table(&mut self, p: &mut Pen, c: &mut Cue) {
        let [x, _, w, _] = self.space;
        let wide = w - 10.;
        let (size_w, time_w) = if w > 560. { (150., 110.) } else { (96., 0.) };
        if !self.grid {
            let y = TOP - 2.;
            let col = |p: &mut Pen, id: u64, by: By, at: Area, name: &str, side: Side| {
                let on = self.by.0 == by;
                let a = if p.hot == Some(SORT + id) {
                    LOUD
                } else if on {
                    0.8
                } else {
                    CALM * 0.85
                };
                p.text(name, at, Face::Text, 12., a, side);
                if on {
                    let n = p.width(&crate::words::say(name), Face::Text, 12.);
                    let gx = if side == Side::Left {
                        at[0] + n + 4.
                    } else {
                        at[0] + at[2] - n - 18.
                    };
                    let up = self.by.1;
                    p.icon(
                        if up { "\u{e70e}" } else { "\u{e70d}" },
                        [gx, at[1], 12., at[3]],
                        8.,
                        a,
                    );
                }
                p.spot(SORT + id, at, Kind::Button, name);
            };
            col(p, 0, By::Name, [x + 48., y, 120., 24.], "Tên", Side::Left);
            col(
                p,
                1,
                By::Size,
                [x + wide - time_w - size_w - 8., y, size_w, 24.],
                "Dung lượng",
                Side::Right,
            );
            if time_w > 0. {
                col(
                    p,
                    2,
                    By::Time,
                    [x + wide - time_w - 4., y, time_w - 8., 24.],
                    "Sửa lúc",
                    Side::Right,
                );
            }
        }
        let count = self.shown.len();
        let cols = self.columns();
        let (high, lines) = if self.grid {
            (CARD[1], count.div_ceil(cols))
        } else {
            (LINE, count)
        };
        c.moving |= self
            .list
            .step(lines as f32 * high + 8., self.space[3], c.dt);
        p.spot(GROUND, self.space, Kind::Ground, "");
        p.clip(self.space);
        let heaviest = self
            .shown
            .iter()
            .map(|i| self.heft(&self.rows[*i]).unwrap_or(0))
            .max()
            .unwrap_or(1)
            .max(1);
        for line in self.list.rows(high, lines) {
            for n in line * cols..((line + 1) * cols).min(count) {
                let at = self.place_of(n);
                let r = self.rows[self.shown[n]].clone();
                let id = ROW + n as u64;
                let on = self.chosen.contains(&n);
                let hot = p.hot == Some(id);
                let inner = [at[0] + 2., at[1] + 1., at[2] - 4., at[3] - 2.];
                if on || hot {
                    p.plate(inner, 10., if on { 0.13 } else { 0.05 });
                }
                let a = if r.faint { 0.5 } else { LOUD };
                let real = matches!(kind(&r.name), Sort::Program) && !r.folder;
                let photo = matches!(kind(&r.name), Sort::Picture | Sort::Film) && !r.folder;
                let naming = self.naming.as_ref().is_some_and(|f| f.0 == n);
                let mut drawn = false;
                if (real || (photo && self.grid))
                    && let Some(art) = &mut self.art
                {
                    let n = ((if self.grid { 84. } else { 22. }) * p.scale) as u32;
                    if let Some(pic) = art.get(&r.path, n) {
                        let k = pic.size[0] as f32 / pic.size[1] as f32;
                        let place = if self.grid {
                            let (bw, bh) = if photo {
                                (at[2] - 24., 88.)
                            } else {
                                (52., 52.)
                            };
                            let (pw, ph) = if k > bw / bh {
                                (bw, bw / k)
                            } else {
                                (bh * k, bh)
                            };
                            [
                                at[0] + (at[2] - pw) * 0.5,
                                at[1] + 10. + (90. - ph) * 0.5,
                                pw,
                                ph,
                            ]
                        } else {
                            [at[0] + 15., at[1] + 8., 22., 22.]
                        };
                        p.image(
                            pic,
                            place,
                            if photo { 8. } else { 0. },
                            if r.faint { 0.5 } else { 1. },
                        );
                        drawn = true;
                    }
                }
                if self.grid {
                    if !drawn {
                        p.icon(
                            glyph(&r.name, r.folder),
                            [at[0], at[1] + 12., at[2], 84.],
                            38.,
                            a * 0.8,
                        );
                    }
                    let place = [at[0] + 10., at[1] + 108., at[2] - 20., 22.];
                    if !naming {
                        p.raw(&r.name, place, Face::Text, 12., a, Side::Middle);
                    }
                } else {
                    if !drawn {
                        p.icon(
                            glyph(&r.name, r.folder),
                            [at[0] + 14., at[1], 24., LINE],
                            16.,
                            a * 0.85,
                        );
                    }
                    let end = at[0] + wide - time_w - size_w - 20.;
                    if !naming {
                        let room = end - at[0] - 48.;
                        let mut long = room;
                        if self.seeking.is_some()
                            && let Some(d) = r.path.parent()
                        {
                            // Where it was found, as seen from here.
                            let d = d.strip_prefix(&self.dir).unwrap_or(d).to_string_lossy();
                            long = (p.width(&r.name, Face::Text, 13.) + 14.).min(room * 0.7);
                            p.raw(
                                &d,
                                [at[0] + 48. + long, at[1], room - long, LINE],
                                Face::Text,
                                12.,
                                CALM * 0.8,
                                Side::Left,
                            );
                        }
                        p.raw(
                            &r.name,
                            [at[0] + 48., at[1], long, LINE],
                            Face::Text,
                            13.,
                            a,
                            Side::Left,
                        );
                    }
                    let place = [at[0] + wide - time_w - size_w - 8., at[1], size_w, LINE];
                    if let Some(n) = self.heft(&r) {
                        p.text(
                            &crate::vitals::bytes(n),
                            place,
                            Face::Text,
                            12.,
                            CALM,
                            Side::Right,
                        );
                        if self.by.0 == By::Size && size_w > 100. {
                            let long = 70. * (n as f32 / heaviest as f32);
                            p.fill([place[0], at[1] + LINE * 0.5 - 1.5, 70., 3.], 1.5, 1., 0.08);
                            p.fill(
                                [place[0], at[1] + LINE * 0.5 - 1.5, long.max(1.), 3.],
                                1.5,
                                1.,
                                0.75,
                            );
                        }
                    }
                    if time_w > 0. {
                        let when = r.time.map(when).unwrap_or_default();
                        p.raw(
                            &when,
                            [at[0] + wide - time_w - 4., at[1], time_w - 8., LINE],
                            Face::Text,
                            12.,
                            CALM,
                            Side::Right,
                        );
                    }
                }
                p.spot(id, at, Kind::Row, &crate::words::name(&r.name));
                if naming {
                    let place = if self.grid {
                        [at[0] + 4., at[1] + 104., at[2] - 8., 30.]
                    } else {
                        [at[0] + 38., at[1] + 3., (at[2] * 0.6).min(420.), LINE - 6.]
                    };
                    let blink = c.blink(self.typed);
                    if let Some((_, f, _)) = &self.naming {
                        p.focus = Some(NAME);
                        p.fill(place, 10., 0.05, 1.);
                        p.field(NAME, place, "", f, "Tên mới", blink);
                    }
                }
            }
        }
        p.unclip();
        let [x, y, w, h] = self.space;
        self.list.bar(p, BAR, [x + w - 10., y, 10., h]);
        if count == 0 {
            let words = if let Some(why) = &self.state {
                why.clone()
            } else if self.reading.is_some() || self.seeking.is_some() && !self.sought {
                String::new()
            } else if self.seeking.is_some() {
                "Không có tên nào như vậy".into()
            } else if !self.find.text.is_empty() {
                "Không có tên nào như vậy ở đây. Enter để tìm sâu hơn".into()
            } else {
                "Thư mục trống".into()
            };
            p.text(
                &words,
                [x, y + h * 0.36, w, 30.],
                Face::Text,
                14.,
                CALM,
                Side::Middle,
            );
        }
    }
    fn heft(&self, r: &Row) -> Option<u64> {
        if r.folder {
            self.weights.get(&r.path).copied()
        } else {
            Some(r.size)
        }
    }
    fn home(&mut self, p: &mut Pen) {
        // This machine: its drives, large enough to be read from afar.
        let [x, y, w, _] = self.space;
        let drives: Vec<usize> = (0..self.places.len())
            .filter(|i| self.places[*i].path.parent().is_none())
            .collect();
        let cols = (w / 260.).floor().max(1.);
        let wide = ((w - 12.) / cols).min(340.);
        for (n, i) in drives.into_iter().enumerate() {
            let one = &self.places[i];
            let at = [
                x + 4. + (n as f32 % cols) * wide,
                y + (n as f32 / cols).floor() * 128.,
                wide - 14.,
                114.,
            ];
            let id = PLACE + 40 + i as u64;
            p.plate(at, 14., if p.hot == Some(id) { 0.1 } else { 0.05 });
            p.icon(one.glyph, [at[0] + 18., at[1] + 16., 26., 26.], 22., LOUD);
            p.text(
                &one.name,
                [at[0] + 56., at[1] + 16., 120., 26.],
                Face::Bold,
                16.,
                LOUD,
                Side::Left,
            );
            if let Some((part, free)) = one.room {
                let words = format!("{:.0}%", part * 100.);
                p.raw(
                    &words,
                    [at[0], at[1] + 16., at[2] - 18., 26.],
                    Face::Head,
                    20.,
                    LOUD,
                    Side::Right,
                );
                p.fill([at[0] + 18., at[1] + 64., at[2] - 36., 5.], 2.5, 1., 0.12);
                p.fill(
                    [at[0] + 18., at[1] + 64., (at[2] - 36.) * part, 5.],
                    2.5,
                    1.,
                    0.85,
                );
                let left = format!("Còn {}", crate::vitals::bytes(free));
                p.text(
                    &left,
                    [at[0] + 18., at[1] + 78., at[2] - 36., 22.],
                    Face::Text,
                    12.,
                    CALM,
                    Side::Left,
                );
            }
            p.spot(id, at, Kind::Button, &one.name);
        }
    }
    fn glance(&mut self, p: &mut Pen, at: Area) {
        p.plate(at, 14., 0.04);
        let Some(r) = self
            .row_at(self.lead)
            .filter(|_| !self.chosen.is_empty())
            .cloned()
        else {
            p.text(
                "Chọn một tệp để xem",
                at,
                Face::Text,
                13.,
                CALM,
                Side::Middle,
            );
            return;
        };
        let [x, y, w, h] = at;
        let sort = kind(&r.name);
        let mut top = y + 20.;
        let mut shown = false;
        if !r.folder
            && matches!(
                sort,
                Sort::Picture | Sort::Film | Sort::Program | Sort::Book
            )
            && let Some(art) = &mut self.art
        {
            let key = r.path.clone();
            if let Some(pic) = art.get(&key, (260. * p.scale) as u32) {
                let k = pic.size[0] as f32 / pic.size[1] as f32;
                let (bw, bh) = (w - 32., (h * 0.45).min(280.));
                let (pw, ph) = if k > bw / bh {
                    (bw, bw / k)
                } else {
                    (bh * k, bh)
                };
                p.image(pic, [x + (w - pw) * 0.5, top, pw, ph], 10., 1.);
                top += ph + 18.;
                shown = true;
            }
        }
        if !shown {
            p.icon(glyph(&r.name, r.folder), [x, top, w, 90.], 48., 0.8);
            top += 104.;
        }
        top += p.block(
            &crate::words::name(&r.name),
            [x + 18., top, w - 36.],
            Face::Bold,
            14.,
            LOUD,
        ) + 8.;
        let mut lines = vec![];
        if let Some(n) = self.heft(&r) {
            lines.push(crate::vitals::bytes(n));
        }
        if let Some(t) = r.time {
            lines.push(when(t));
        }
        for l in lines {
            p.raw(
                &l,
                [x + 18., top, w - 36., 20.],
                Face::Text,
                12.,
                CALM,
                Side::Left,
            );
            top += 20.;
        }
        if sort == Sort::Paper && !r.folder && r.size < 4 << 20 && !self.demo {
            // The first lines are read in the moment they are needed, and only those.
            use std::io::Read;
            let mut head = vec![];
            if std::fs::File::open(&r.path)
                .is_ok_and(|f| f.take(1500).read_to_end(&mut head).is_ok())
            {
                let text = String::from_utf8_lossy(&head).replace('\t', "  ");
                p.clip([x + 18., top + 8., w - 36., (y + h - top - 24.).max(0.)]);
                p.block(
                    &crate::words::name(&text),
                    [x + 18., top + 8., w - 36.],
                    Face::Mono,
                    11.,
                    0.7,
                );
                p.unclip();
            }
        }
    }
}
impl App for Files {
    fn name(&self) -> String {
        let n = self
            .dir
            .file_name()
            .map(|n| crate::words::name(&n.to_string_lossy()));
        n.unwrap_or_else(|| {
            if self.dir.as_os_str().is_empty() {
                "Tệp".into()
            } else {
                crate::words::name(&self.dir.to_string_lossy())
            }
        })
    }
    fn body(&self) -> Ground {
        Ground::Smoke { side: SIDE }
    }
    fn start(&mut self, c: &mut Cue) {
        if self.demo {
            demo(self);
        } else {
            self.places = places();
            self.art = Some(Art::new(c.window));
            self.load(c);
        }
        self.arrange();
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        let look = if self.look && w > 820. { 280. } else { 0. };
        let table = !self.grid && (!self.dir.as_os_str().is_empty() || self.seeking.is_some());
        let top = if table { TOP + 24. } else { TOP + 6. };
        self.space = [SIDE + 12., top, w - SIDE - 18. - look, h - top - FOOT];
        self.side(p);
        self.head(p, c);
        self.bar(p);
        if self.dir.as_os_str().is_empty() && self.seeking.is_none() {
            self.home(p);
            return;
        }
        self.table(p, c);
        if look > 0. {
            self.glance(p, [w - look - 4., TOP + 2., look - 8., h - TOP - 14.]);
        }
        let (busy, _) = haul::state();
        let mut foot = match self.chosen.len() {
            0 => format!("{} mục", self.shown.len()),
            n => {
                let sum: u64 = self
                    .chosen
                    .iter()
                    .filter_map(|i| self.heft(self.row_at(*i)?))
                    .sum();
                format!("Đã chọn {n}  ·  {}", crate::vitals::bytes(sum))
            }
        };
        for (on, words) in [
            (busy, "Đang làm…"),
            (self.weighing.is_some(), "Đang cân…"),
            (self.seeking.is_some() && !self.sought, "Đang tìm…"),
        ] {
            if on {
                foot = format!("{foot}  ·  {words}");
            }
        }
        if let Some(k) = &self.packing {
            let (n, all) = (k.done.load(Relaxed), k.all.load(Relaxed));
            let words = crate::words::say(k.words);
            foot = if all > 0 {
                let part = (n as f32 / all as f32).min(1.);
                p.fill(
                    [SIDE + 24., h - FOOT - 4., w - SIDE - 48., 2.],
                    1.,
                    1.,
                    0.08,
                );
                p.fill(
                    [SIDE + 24., h - FOOT - 4., (w - SIDE - 48.) * part, 2.],
                    1.,
                    1.,
                    0.8,
                );
                format!("{words} {:.0}%  ·  Esc", part * 100.)
            } else {
                format!("{words} {}  ·  Esc", crate::vitals::bytes(n))
            };
            c.after(Duration::from_millis(120));
        }
        p.text(
            &foot,
            [SIDE + 24., h - FOOT, w - SIDE - 40., FOOT - 4.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        match e {
            Event::Wake => {
                if CHANGED.swap(false, Relaxed) && self.seeking.is_none() && self.reading.is_none()
                {
                    self.load(c);
                }
                if let Some(r) = self.reading.as_ref().and_then(|r| r.try_recv().ok()) {
                    self.reading = None;
                    if r.dir == self.dir && self.seeking.is_none() {
                        match r.rows {
                            Ok(rows) => (self.rows, self.state) = (rows, None),
                            Err(e) => {
                                self.rows.clear();
                                self.state =
                                    (!self.dir.as_os_str().is_empty()).then(|| match e.kind() {
                                        std::io::ErrorKind::PermissionDenied => {
                                            "Windows không cho mở thư mục này".into()
                                        }
                                        std::io::ErrorKind::NotFound => {
                                            "Thư mục này không còn nữa".into()
                                        }
                                        _ => "Không đọc được thư mục này".into(),
                                    });
                            }
                        }
                        if self.naming.is_none() {
                            self.arrange();
                            if self.chosen.len() == 1 {
                                self.reveal();
                            }
                        }
                    }
                }
                let mut news = false;
                while let Some(w) = self.weighing.as_ref().map(|r| r.try_recv()) {
                    match w {
                        Ok((d, n)) => {
                            self.weights.insert(d, n);
                            news = true;
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(_) => {
                            self.weighing = None;
                            news = true;
                        }
                    }
                }
                while let Some(s) = self.seeking.as_ref().map(|r| r.try_recv()) {
                    match s {
                        Ok(mut rows) => {
                            self.rows.append(&mut rows);
                            news = true;
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(_) => {
                            self.sought = true;
                            break;
                        }
                    }
                }
                if news && self.naming.is_none() {
                    self.arrange();
                }
                if let Some(a) = &mut self.art {
                    a.collect();
                }
                while let Some(k) = self.packing.as_ref().map(|k| k.hear.try_recv()) {
                    match k {
                        Ok(Ok(new)) => {
                            c.say(if new.is_dir() {
                                "Đã giải nén"
                            } else {
                                "Đã nén"
                            });
                            if new.parent() == Some(&self.dir) {
                                self.fresh = Some(new);
                                self.load(c);
                            }
                        }
                        Ok(Err(_)) => c.say("Gói này chưa làm được, không có gì bị đổi"),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(_) => self.packing = None,
                    }
                }
                if let Some(who) = self.holds.as_ref().and_then(|r| r.try_recv().ok()) {
                    self.holds = None;
                    if let Some((app, file)) = who {
                        let name = file.file_name().unwrap_or_default().to_string_lossy();
                        c.say(&format!("{app} đang giữ {name}"));
                    }
                }
                while let Some(done) = haul::collect() {
                    if done.bad > 0 {
                        c.say("Có mục chưa làm được");
                        // It lies where it lay: somebody may be holding it.
                        let mut what = std::mem::take(&mut self.tried);
                        what.retain(|p| p.exists());
                        if !what.is_empty() {
                            self.holds = Some(aside(c.window, move |tell| {
                                tell(hold::first(&what));
                            }));
                        }
                    } else if done.mixed {
                        c.say("Đã gộp vào thư mục có sẵn");
                    } else if done.good > 0 && done.undo > 0 {
                        c.say("Xong. Ctrl+Z để lấy lại");
                    }
                    self.fresh = done.fresh.filter(|f| f.parent() == Some(&self.dir));
                    self.load(c);
                }
            }
            Event::Press { id, at, again, key } => match id {
                BAR => self.list.pull(at, self.space, true),
                FIND | ROUTE | NAME => {
                    p.focus = Some(id);
                    self.typed = Instant::now();
                    if id == ROUTE && self.route.is_none() {
                        self.route = Some(Field::with(&self.dir.to_string_lossy()));
                    }
                }
                GROUND => {
                    if !key.ctrl {
                        self.chosen.clear();
                    }
                    self.finish(c);
                }
                i if i >= ROW => {
                    self.finish(c);
                    self.pulled = false;
                    let n = (i - ROW) as usize;
                    if again == 2 {
                        self.chosen = [n].into();
                        self.open(c);
                    } else if !(self.chosen.contains(&n) && !key.ctrl && !key.shift) {
                        self.select(n, &key);
                    }
                    self.lead = n;
                }
                _ => {}
            },
            Event::Pull { id, at } => {
                if id == BAR {
                    self.list.pull(at, self.space, false);
                } else if id >= ROW && !self.pulled && !self.demo {
                    self.pulled = true;
                    let list = self.picked();
                    unsafe {
                        use windows::Win32::System::Ole::*;
                        let window = c.window;
                        let _ = haul::with_drag_data(&list, |data| {
                            SHDoDragDrop(
                                window,
                                data,
                                None,
                                DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK,
                            )?;
                            Ok(())
                        });
                    }
                }
            }
            Event::Click { id, key, .. } => match id {
                BACK => return self.on(Event::Back(true), p, c),
                NEXT => return self.on(Event::Back(false), p, c),
                UP => self.up(c),
                NEW => self.act(DO + 7, c),
                GRID => {
                    self.grid = !self.grid;
                    self.list = Scroll::default();
                    if let Some(a) = &mut self.art {
                        a.forget();
                    }
                    c.veil(self.space);
                }
                LOOK => self.look = !self.look,
                WEIGH => {
                    if self.weighing.take().is_none() {
                        self.weigh(c);
                    }
                }
                i if (SORT..SORT + 3).contains(&i) => {
                    let by = [By::Name, By::Size, By::Time][(i - SORT) as usize];
                    self.by = (by, self.by.0 == by && !self.by.1);
                    self.arrange();
                }
                i if (CRUMB..CRUMB + 100).contains(&i) => {
                    let all: Vec<PathBuf> = self.dir.ancestors().map(PathBuf::from).collect();
                    let depth = (i - CRUMB) as usize;
                    let to = if depth == 0 {
                        PathBuf::new()
                    } else {
                        all[all.len() - depth].clone()
                    };
                    self.go(to, c);
                }
                i if (PLACE..PLACE + 80).contains(&i) => {
                    let n = (i - PLACE) as usize;
                    if let Some(one) = self.places.get(if n >= 40 { n - 40 } else { n }) {
                        let to = one.path.clone();
                        self.go(to, c);
                    }
                }
                i if i >= ROW && !key.ctrl && !key.shift && !self.pulled => {
                    let n = (i - ROW) as usize;
                    if self.chosen.len() > 1 && self.chosen.contains(&n) {
                        self.select(n, &key);
                    }
                }
                _ => return false,
            },
            Event::Right { id, at } => {
                self.finish(c);
                let paste = haul::offered() && !self.dir.as_os_str().is_empty();
                let mut list = vec![];
                match id {
                    Some(i) if i >= ROW => {
                        let n = (i - ROW) as usize;
                        if !self.chosen.contains(&n) {
                            self.select(
                                n,
                                &Key {
                                    code: 0,
                                    ctrl: false,
                                    shift: false,
                                    alt: false,
                                },
                            );
                        }
                        list.push(item(DO, "\u{e8e5}", "Mở", "Enter"));
                        if self.row_at(n).is_some_and(|r| !r.folder) {
                            list.push(item(DO + 1, "\u{e7ac}", "Mở bằng app mặc định", ""));
                            list.push(item(DO + 12, "\u{e70f}", "Mở như văn bản", ""));
                        }
                        list.push(item(DO + 2, "\u{e8c6}", "Cắt", "Ctrl X"));
                        list.push(item(DO + 3, "\u{e8c8}", "Chép", "Ctrl C"));
                        list.push(item(DO + 8, "\u{e71b}", "Chép đường dẫn", ""));
                        if self.chosen.iter().all(|n| {
                            self.row_at(*n)
                                .is_some_and(|r| !r.folder && packed(&r.name))
                        }) {
                            list.push(item(DO + 14, "\u{e8b7}", "Giải nén ở đây", ""));
                        } else {
                            list.push(item(DO + 13, "\u{f012}", "Nén thành zip", ""));
                        }
                        list.push(item(DO + 5, "\u{e8ac}", "Đổi tên", "F2"));
                        list.push(item(DO + 6, "\u{e74d}", "Bỏ vào thùng rác", "Del"));
                        list.push(item(DO + 15, "\u{e72e}", "Ai đang giữ?", ""));
                    }
                    _ => {
                        list.push(item(DO + 7, "\u{e8f4}", "Thư mục mới", "Ctrl Shift N"));
                        list.push(item(DO + 11, "\u{e8a7}", "Cửa sổ mới ở đây", "Ctrl N"));
                    }
                }
                let mut p4 = item(DO + 4, "\u{e77f}", "Dán", "Ctrl V");
                p4.on = paste;
                list.push(p4);
                if haul::state().1 {
                    list.push(item(DO + 10, "\u{e7a7}", "Lấy lại việc vừa làm", "Ctrl Z"));
                }
                list.push(item(
                    DO + 9,
                    "\u{e946}",
                    "Thông tin của Windows",
                    "Alt Enter",
                ));
                c.menu(at, list);
            }
            Event::Chosen(id) => self.act(id, c),
            Event::Wheel { by, key, .. } => {
                if key.ctrl {
                    self.grid = by > 0.;
                } else {
                    self.list
                        .by(-by * if self.grid { CARD[1] } else { LINE * 3. });
                }
            }
            Event::Back(back) => {
                let from = if back {
                    self.past.pop()
                } else {
                    self.ahead.pop()
                };
                if let Some(to) = from {
                    let old = std::mem::replace(&mut self.dir, to);
                    self.fresh = Some(old.clone());
                    if back {
                        &mut self.ahead
                    } else {
                        &mut self.past
                    }
                    .push(old);
                    self.enter(c);
                }
            }
            Event::Paths { list, copy, at } => {
                let on = p.under(at).map(|s| s.id);
                let into = match on {
                    Some(i) if i >= ROW => self
                        .row_at((i - ROW) as usize)
                        .filter(|r| r.folder)
                        .map(|r| r.path.clone()),
                    Some(i) if (PLACE..PLACE + 80).contains(&i) => self
                        .places
                        .get(((i - PLACE) % 40) as usize)
                        .map(|p| p.path.clone()),
                    _ => None,
                }
                .unwrap_or_else(|| self.dir.clone());
                if into.as_os_str().is_empty() || list.contains(&into) {
                    return true;
                }
                let root = |p: &Path| {
                    p.components()
                        .next()
                        .map(|c| c.as_os_str().to_ascii_lowercase())
                };
                let near = list.first().is_some_and(|l| root(l) == root(&into));
                self.job(
                    if near && !copy {
                        Job::Move(list, into)
                    } else {
                        Job::Copy(list, into)
                    },
                    c,
                );
            }
            Event::Type(ch) => {
                self.typed = Instant::now();
                match p.focus {
                    Some(NAME) if self.naming.is_some() => {
                        if haul::allowed(ch)
                            && let Some(n) = &mut self.naming
                        {
                            n.1.put(&ch.to_string());
                        }
                    }
                    Some(ROUTE) if self.route.is_some() => {
                        if let Some(r) = &mut self.route {
                            r.put(&ch.to_string());
                        }
                    }
                    _ => {
                        // Whoever types looks for something.
                        if ch == ' ' && self.find.text.is_empty() {
                            return true;
                        }
                        p.focus = Some(FIND);
                        self.find.put(&ch.to_string());
                        self.arrange();
                        (self.lead, self.chosen) = (
                            0,
                            if self.shown.is_empty() {
                                BTreeSet::new()
                            } else {
                                [0].into()
                            },
                        );
                        self.list.jump(0.);
                    }
                }
            }
            Event::Key(k) => return self.key(k, p, c),
            Event::Front(true) if !self.demo => {
                self.places = places();
            }
            Event::Drop { .. } => self.pulled = false,
            _ => return false,
        }
        true
    }
}
impl Files {
    /// The new name counts when one goes on with something else.
    fn finish(&mut self, c: &mut Cue) {
        self.route = None;
        let Some((n, f, end)) = self.naming.take() else {
            return;
        };
        let Some(r) = self.row_at(n).cloned() else {
            return;
        };
        let name = format!("{}{end}", f.text.trim());
        if !f.text.trim().is_empty() && name != r.name {
            self.job(Job::Name(r.path, name), c);
        }
    }
    fn key(&mut self, k: Key, p: &mut Pen, c: &mut Cue) -> bool {
        self.typed = Instant::now();
        if let Some((_, f, _)) = &mut self.naming {
            match k.code {
                0x0d => self.finish(c),
                0x1b => self.naming = None,
                _ => {
                    f.key(&k);
                }
            }
            if self.naming.is_none() {
                p.focus = None;
            }
            return true;
        }
        if let (Some(f), true) = (&mut self.route, p.focus == Some(ROUTE)) {
            match k.code {
                0x0d => {
                    let to = PathBuf::from(f.text.trim().trim_matches('"'));
                    self.route = None;
                    if to.is_dir() {
                        self.go(to, c);
                    } else if to.is_file() {
                        self.fresh = Some(to.clone());
                        self.go(to.parent().unwrap_or(Path::new("")).into(), c);
                    } else {
                        c.say("Không có chỗ nào như vậy");
                    }
                }
                0x1b => self.route = None,
                _ => {
                    f.key(&k);
                }
            }
            return true;
        }
        if p.focus == Some(FIND) && !matches!(k.code, 0x26 | 0x28 | 0x0d | 0x1b | 0x09) {
            let before = self.find.text.clone();
            if self.find.key(&k) {
                if self.find.text != before {
                    if self.seeking.take().is_some() {
                        self.load(c);
                    }
                    self.arrange();
                }
                return true;
            }
        }
        let count = self.shown.len();
        let cols = self.columns();
        let page =
            ((self.space[3] / if self.grid { CARD[1] } else { LINE }) as usize * cols).max(1);
        let to = match k.code {
            0x26 if k.alt => {
                self.up(c);
                return true;
            }
            0x25 | 0x27 if k.alt => return self.on(Event::Back(k.code == 0x25), p, c),
            0x26 => Some(self.lead.saturating_sub(cols)),
            0x28 => Some(
                (self.lead + if self.chosen.is_empty() { 0 } else { cols })
                    .min(count.saturating_sub(1)),
            ),
            0x25 if self.grid => Some(self.lead.saturating_sub(1)),
            0x27 if self.grid => Some((self.lead + 1).min(count.saturating_sub(1))),
            0x24 => Some(0),
            0x23 => Some(count.saturating_sub(1)),
            0x21 => Some(self.lead.saturating_sub(page)),
            0x22 => Some((self.lead + page).min(count.saturating_sub(1))),
            _ => None,
        };
        if let Some(n) = to {
            if count > 0 {
                self.select(n, &Key { ctrl: false, ..k });
                self.reveal();
            }
            return true;
        }
        match k.code {
            0x0d if k.alt => self.act(DO + 9, c),
            0x0d if p.focus == Some(FIND)
                && self.shown.is_empty()
                && !self.find.text.is_empty() =>
            {
                self.seek(c)
            }
            0x0d if p.focus.is_none_or(|f| f == FIND) => self.open(c),
            0x08 => self.up(c),
            0x1b if self.packing.take().is_some() => c.say("Đã dừng, phần dở đã được dọn"),
            0x1b if !self.find.text.is_empty() || self.seeking.is_some() => {
                self.find = Field::default();
                if self.seeking.take().is_some() {
                    self.load(c);
                }
                p.focus = None;
                self.arrange();
            }
            0x20 if p.focus.is_none() => self.look = !self.look,
            0x2e => self.act(DO + 6, c),
            0x71 => self.act(DO + 5, c),
            0x74 => self.load(c),
            0x46 if k.ctrl => p.focus = Some(FIND),
            0x4c if k.ctrl => {
                self.route = Some(Field::with(&self.dir.to_string_lossy()));
                p.focus = Some(ROUTE);
            }
            0x41 if k.ctrl => self.chosen = (0..count).collect(),
            0x58 if k.ctrl => self.act(DO + 2, c),
            0x43 if k.ctrl => self.act(DO + if k.shift { 8 } else { 3 }, c),
            0x56 if k.ctrl => self.act(DO + 4, c),
            0x5a if k.ctrl => self.act(DO + 10, c),
            0x4e if k.ctrl && k.shift => self.act(DO + 7, c),
            0x4e if k.ctrl => self.act(DO + 11, c),
            _ => return false,
        }
        true
    }
}
/// Another window of this program.
pub fn launch(what: &str, path: &Path) {
    if let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me).arg(what).arg(path).spawn();
    }
}
/// As many as a command line can hold without trouble.
fn launch_all(what: &str, paths: &[PathBuf]) {
    if let Ok(me) = std::env::current_exe() {
        let paths = paths.iter().take(60);
        let _ = std::process::Command::new(me).arg(what).args(paths).spawn();
    }
}
fn launch_file(path: &Path, c: &mut Cue) {
    let name = path.to_string_lossy();
    match kind(&name) {
        Sort::Picture => launch("look", path),
        Sort::Book => launch("book", path),
        Sort::Film | Sort::Sound => launch("play", path),
        Sort::Paper if std::fs::metadata(path).is_ok_and(|m| m.len() < 512 << 20) => {
            launch("notes", path)
        }
        _ => with_windows(path, "open", c),
    }
}
/// The person points at files, or at one folder.
pub fn pick(folder: bool, owner: HWND) -> Vec<PathBuf> {
    use windows::Win32::System::Com::*;
    let run = || -> windows::core::Result<Vec<PathBuf>> {
        let mut out = vec![];
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let kind = if folder {
                FOS_PICKFOLDERS
            } else {
                FOS_ALLOWMULTISELECT
            };
            d.SetOptions(d.GetOptions()? | kind | FOS_FORCEFILESYSTEM)?;
            d.Show(owner)?;
            let all = d.GetResults()?;
            for i in 0..all.GetCount()? {
                let raw = all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                out.extend(raw.to_string().ok().map(PathBuf::from));
                CoTaskMemFree(Some(raw.0.cast()));
            }
        }
        Ok(out)
    };
    run().unwrap_or_default()
}
/// The way Explorer does it, with every question that Windows asks for things from the net.
pub fn with_windows(path: &Path, verb: &str, c: &mut Cue) {
    let (file, verb_) = (HSTRING::from(path.as_os_str()), HSTRING::from(verb));
    let dir = HSTRING::from(path.parent().unwrap_or(Path::new("")).as_os_str());
    let mut how = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if verb == "properties" {
            SEE_MASK_INVOKEIDLIST
        } else {
            SEE_MASK_NOASYNC
        },
        hwnd: c.window,
        lpVerb: PCWSTR(verb_.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut how) }.is_err() {
        c.say("Windows chưa mở được tệp này");
    }
}
/// Nothing of the person at this machine: names for pictures and tests.
fn demo(f: &mut Files) {
    let gb = |n: f64| (n * 1073741824.) as u64;
    f.dir = r"D:\Dự án\Phim ngắn".into();
    let now = SystemTime::now();
    let ago = |h: u64| Some(now - Duration::from_secs(h * 3600));
    for (i, (name, folder, size)) in [
        ("Bản dựng", true, gb(18.4)),
        ("Cảnh quay", true, gb(64.2)),
        ("Âm thanh", true, gb(3.1)),
        ("Hậu trường", true, gb(9.7)),
        ("Kịch bản lần 4.md", false, 48_200),
        ("Lịch quay.xlsx", false, 91_000),
        ("Poster dọc.png", false, 8_400_000),
        ("Poster ngang.png", false, 6_100_000),
        ("Nháp giới thiệu.mp4", false, gb(1.2)),
        ("Nhạc nền.flac", false, 41_000_000),
        ("Hợp đồng.pdf", false, 640_000),
        ("Phông chữ.zip", false, 22_000_000),
        ("ghi chú.txt", false, 2_100),
        ("Cảnh 10 thử.mp4", false, 310_000_000),
        ("Cảnh 2 thử.mp4", false, 280_000_000),
    ]
    .into_iter()
    .enumerate()
    {
        let path = f.dir.join(name);
        if folder && flag("--weighed") {
            f.weights.insert(path.clone(), size);
        }
        f.rows.push(Row {
            name: name.into(),
            path,
            folder,
            faint: false,
            size,
            time: ago(3 + (i as u64 * 29) % 700),
        });
    }
    if flag("--weighed") {
        f.by = (By::Size, false);
    }
    f.look = flag("--look");
    f.grid = flag("--grid");
    let place = |glyph, name: &str, path: &str, room| Place {
        glyph,
        name: name.into(),
        path: path.into(),
        room,
    };
    f.places = vec![
        place("\u{e7f4}", "Màn hình", r"C:\a\1", None),
        place("\u{e896}", "Tải về", r"C:\a\2", None),
        place("\u{e8a5}", "Tài liệu", r"C:\a\3", None),
        place("\u{e8b9}", "Ảnh", r"C:\a\4", None),
        place("\u{e714}", "Video", r"C:\a\5", None),
        place("\u{e8d6}", "Nhạc", r"C:\a\6", None),
        place("\u{eda2}", "Ổ C", r"C:\", Some((0.71, gb(138.)))),
        place("\u{eda2}", "Ổ D", r"D:\", Some((0.93, gb(62.)))),
    ];
    if flag("--home") {
        f.dir = PathBuf::new();
    }
    f.chosen = [6].into();
    f.lead = 6;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_found_without_marks_and_sorted_as_one_reads() {
        assert_eq!(plain("Báo Cáo Đợt 2.PDF"), "bao cao dot 2.pdf");
        let mut f = Files::new(None, true);
        demo(&mut f);
        f.arrange();
        let names: Vec<_> = f.shown.iter().map(|i| f.rows[*i].name.as_str()).collect();
        let at = |n: &str| names.iter().position(|x| *x == n).unwrap();
        assert!(at("Cảnh 2 thử.mp4") < at("Cảnh 10 thử.mp4"));
        assert!(
            at("Hậu trường") < at("Cảnh 2 thử.mp4"),
            "folders come first"
        );
        f.find = Field::with("canh thu");
        f.arrange();
        assert_eq!(f.shown.len(), 2);
    }
    #[test]
    fn a_folder_weighs_what_is_in_it() {
        let dir = std::env::temp_dir().join(format!("aether-weigh-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/one"), [0; 700]).unwrap();
        std::fs::write(dir.join("a/b/two"), [0; 50]).unwrap();
        let n = dir::weight(&dir, &|| false);
        let rows = read(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(n, 750);
        assert!(rows.len() == 1 && rows[0].folder);
    }
}
