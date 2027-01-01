//! Names of the files of this person, so that a search answers at once.
//!
//! Windows has an index of its own, but it holds only the folders that somebody told it
//! to hold, and on many machines these are not the ones with the documents in them.
//! This one is a single file beside the settings. It is looked at only while somebody
//! searches, and takes no memory otherwise. It knows names, folders and times, and
//! nothing of what is written in a file. It never leaves this computer.
//!
//! It is written front to back, folder by folder. A folder that has not changed since
//! the last time is copied from the old file instead of being read again.
use super::*;
use crate::actions::ranking::{fold, rank};
use std::{
    collections::{BinaryHeap, HashMap, HashSet, VecDeque},
    fs,
    io::{self, Seek, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};
use windows::{
    Win32::{
        Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
        System::{Memory::*, Threading::*},
    },
    core::HSTRING,
};

const MAGIC: [u8; 8] = *b"AENAMES1";
/// Magic, number of the turn, seconds since 1970, entries, folders, all of it, length.
const HEAD: usize = 40;
/// Two files take turns, since nobody can write to one that is being searched.
const FILES: [&str; 2] = ["names-a.bin", "names-b.bin"];
const ENTRIES: u32 = 300_000;
const FOLDERS: u32 = 60_000;
/// More than that in one folder is the stock of some program.
const CROWD: usize = 4000;
/// An index that is so old is looked through once more before it is asked again.
const STALE: Duration = Duration::from_secs(90);

fn seconds(filetime: u64) -> u32 {
    (filetime / 10_000_000).saturating_sub(11_644_473_600) as u32
}
fn today() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
}
/// One path is the same in every spelling that Windows takes for the same.
fn mark(path: &str) -> u64 {
    path.chars()
        .flat_map(char::to_lowercase)
        .fold(0xcbf29ce484222325, |h, c| {
            (h ^ c as u64).wrapping_mul(0x100000001b3)
        })
}

// ------------------------------------------------------------- the file --
enum Bytes {
    Own(Vec<u8>),
    Map(HANDLE, *const u8, usize),
}
// The pages are never written to while they are mapped.
unsafe impl Send for Bytes {}
impl Drop for Bytes {
    fn drop(&mut self) {
        if let Self::Map(section, at, _) = self {
            unsafe {
                let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: at.cast_mut().cast(),
                });
                let _ = CloseHandle(*section);
            }
        }
    }
}
struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn n<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn short(&mut self) -> Option<&'a str> {
        let n = u16::from_le_bytes(self.n()?) as usize;
        std::str::from_utf8(self.take(n)?).ok()
    }
}
struct Folder<'a> {
    path: &'a str,
    changed: u64,
    count: u32,
    rows: &'a [u8],
}
struct Row<'a> {
    folder: bool,
    time: u32,
    name: &'a str,
    key: &'a str,
}
fn folders(all: &[u8]) -> impl Iterator<Item = Folder<'_>> {
    let mut c = Cursor(all);
    std::iter::from_fn(move || {
        let path = c.short()?;
        let changed = u64::from_le_bytes(c.n()?);
        let count = u32::from_le_bytes(c.n()?);
        let n = u32::from_le_bytes(c.n()?) as usize;
        Some(Folder {
            path,
            changed,
            count,
            rows: c.take(n)?,
        })
    })
}
fn rows(all: &[u8]) -> impl Iterator<Item = Row<'_>> {
    let mut c = Cursor(all);
    std::iter::from_fn(move || {
        let [kind] = c.n()?;
        let time = u32::from_le_bytes(c.n()?);
        let name = c.short()?;
        let key = if kind & 2 != 0 { name } else { c.short()? };
        Some(Row {
            folder: kind & 1 != 0,
            time,
            name,
            key,
        })
    })
}
fn put(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u16).to_le_bytes());
    out.extend(text.as_bytes());
}
fn write_row(out: &mut Vec<u8>, folder: bool, time: u32, name: &str) {
    let key = fold(name);
    out.push(folder as u8 | (u8::from(key == name) << 1));
    out.extend(time.to_le_bytes());
    put(out, name);
    if key != name {
        put(out, &key);
    }
}
fn write_folder(to: &mut impl Write, f: &Folder) -> io::Result<()> {
    to.write_all(&(f.path.len() as u16).to_le_bytes())?;
    to.write_all(f.path.as_bytes())?;
    to.write_all(&f.changed.to_le_bytes())?;
    to.write_all(&f.count.to_le_bytes())?;
    to.write_all(&(f.rows.len() as u32).to_le_bytes())?;
    to.write_all(f.rows)
}

pub(super) struct Catalogue(Bytes);
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Head {
    turn: u64,
    made: u64,
    entries: u32,
    folders: u32,
    /// Not only the folders that everybody has.
    whole: bool,
}
impl Head {
    fn read(b: &[u8]) -> Option<Self> {
        let mut c = Cursor(b);
        if c.n::<8>()? != MAGIC {
            return None;
        }
        let head = Self {
            turn: u64::from_le_bytes(c.n()?),
            made: u64::from_le_bytes(c.n()?),
            entries: u32::from_le_bytes(c.n()?),
            folders: u32::from_le_bytes(c.n()?),
            whole: u32::from_le_bytes(c.n()?) != 0,
        };
        // Written last, so half a file has none.
        (u32::from_le_bytes(c.n()?) as usize == b.len()).then_some(head)
    }
    fn write(&self, to: &mut (impl Write + Seek), len: u32) -> io::Result<()> {
        to.seek(io::SeekFrom::Start(0))?;
        to.write_all(&MAGIC)?;
        to.write_all(&self.turn.to_le_bytes())?;
        to.write_all(&self.made.to_le_bytes())?;
        for n in [self.entries, self.folders, self.whole as u32, len] {
            to.write_all(&n.to_le_bytes())?;
        }
        to.flush()
    }
}
impl Catalogue {
    fn map(path: &Path) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        let file = fs::File::open(path).ok()?;
        let len = file.metadata().ok()?.len() as usize;
        if !(HEAD..1 << 28).contains(&len) {
            return None;
        }
        unsafe {
            let handle = HANDLE(file.as_raw_handle() as isize);
            let section = CreateFileMappingW(handle, None, PAGE_READONLY, 0, 0, None).ok()?;
            let at = MapViewOfFile(section, FILE_MAP_READ, 0, 0, 0).Value;
            if at.is_null() {
                let _ = CloseHandle(section);
                return None;
            }
            let this = Self(Bytes::Map(section, at.cast(), len));
            this.head().map(|_| this)
        }
    }
    fn bytes(&self) -> &[u8] {
        match &self.0 {
            Bytes::Own(v) => v,
            Bytes::Map(_, at, n) => unsafe { std::slice::from_raw_parts(*at, *n) },
        }
    }
    fn head(&self) -> Option<Head> {
        Head::read(self.bytes())
    }
    /// The newer one of the two files, and which it is.
    fn newest(dir: &Path) -> Option<(Self, usize)> {
        let all = FILES.iter().enumerate();
        let all = all.filter_map(|(i, f)| Some((Self::map(&dir.join(f))?, i)));
        all.max_by_key(|(c, _)| c.head().map(|h| h.turn))
    }
    fn body(&self) -> &[u8] {
        self.bytes().get(HEAD..).unwrap_or_default()
    }
    /// The best ones first, and of equal ones the last that was changed.
    fn find(&self, query: &str, most: usize) -> Vec<Entry> {
        let (mut words, mut filters) = (vec![], vec![]);
        for w in query.split_whitespace() {
            match w.split_once(':') {
                Some((k @ ("type" | "in" | "age" | "ext"), v)) if !v.is_empty() => {
                    filters.push((k, fold(v)))
                }
                _ => words.push(w),
            }
        }
        let text = words.join(" ");
        let key = fold(&text);
        // Signs alone have no letters to go by.
        let signs = key.is_empty() && !text.is_empty();
        let now = today() as u32;
        let fits = |f: &Folder, r: &Row| {
            filters.iter().all(|(k, v)| match *k {
                "type" => super::resources::category(r.name, kind(r.folder)) == v,
                "ext" => {
                    let ext = Path::new(r.name).extension();
                    !r.folder && ext.is_some_and(|e| e.eq_ignore_ascii_case(v.as_str()))
                }
                "age" => {
                    let days = v.strip_suffix('d').and_then(|n| n.parse::<u32>().ok());
                    days.is_some_and(|d| now.saturating_sub(r.time) < d.saturating_mul(86400))
                }
                _ => !v.is_empty() && fold(f.path).contains(v),
            })
        };
        // The worst one of those that are kept lies on top.
        type Place = (u16, std::cmp::Reverse<u32>, u32, u32);
        let mut best: BinaryHeap<(Place, String, bool)> = BinaryHeap::with_capacity(most + 1);
        for (i, f) in folders(self.body()).enumerate() {
            for (j, r) in rows(f.rows).enumerate() {
                if signs && !r.name.contains(&text) {
                    continue;
                }
                let Some(score) = rank(&key, r.key) else {
                    continue;
                };
                let place = (score, std::cmp::Reverse(r.time), i as u32, j as u32);
                let full = best.len() == most;
                if full && best.peek().is_some_and(|(p, ..)| *p <= place) || !fits(&f, &r) {
                    continue;
                }
                let sep = if f.path.ends_with('\\') { "" } else { "\\" };
                let path = format!("{}{sep}{}", f.path, r.name);
                best.push((place, path, r.folder));
                if full {
                    best.pop();
                }
            }
        }
        let entry = |(_, path, folder): (_, String, bool)| {
            let name = path.rsplit('\\').next().unwrap_or(&path).to_owned();
            Entry::new(name, kind(folder), Action::Resource(path))
        };
        best.into_sorted_vec().into_iter().map(entry).collect()
    }
}
fn kind(folder: bool) -> &'static str {
    if folder { "Thư mục" } else { "Tài liệu" }
}

// ------------------------------------------------------------- the walk --
/// Where to look: first the folders that everybody has, then all the rest.
#[derive(Clone, Default)]
struct Roots {
    first: Vec<PathBuf>,
    rest: Vec<PathBuf>,
}
impl Roots {
    fn read() -> Self {
        // A test has a folder of its own.
        if let Some(at) = std::env::var_os("AETHER_NAMES_AT") {
            return Self {
                first: vec![PathBuf::from(at)],
                rest: vec![],
            };
        }
        let mut rest: Vec<_> = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .into_iter()
            .collect();
        let there = unsafe { GetLogicalDrives() };
        for i in (0..26).filter(|i| there >> i & 1 == 1) {
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            if unsafe { GetDriveTypeW(&HSTRING::from(&*root)) } == 3 {
                rest.push(root.into());
            }
        }
        Self {
            first: resources::roots(),
            rest,
        }
    }
}
/// Folders that belong to a program or to Windows, and to nobody.
fn foreign(name: &str, top: bool) -> bool {
    const TOP: [&str; 14] = [
        "windows",
        "windows.old",
        "program files",
        "program files (x86)",
        "programdata",
        "perflogs",
        "recovery",
        "system volume information",
        "users",
        "msocache",
        "xboxgames",
        "riot games",
        "epic games",
        "onedrivetemp",
    ];
    const ANY: [&str; 12] = [
        "node_modules",
        "target",
        "appdata",
        "__pycache__",
        "site-packages",
        "venv",
        "bower_components",
        "deriveddatacache",
        "steamapps",
        "intermediate",
        "obj",
        "packagecache",
    ];
    let low = name.to_ascii_lowercase();
    name.starts_with(['.', '$', '~']) || ANY.contains(&&*low) || top && TOP.contains(&&*low)
}
/// What is in one folder, as rows. None when it cannot be read.
fn read(path: &Path, top: bool, out: &mut Vec<u8>) -> Option<u32> {
    out.clear();
    let mut count = 0;
    for f in fs::read_dir(path).ok()?.flatten() {
        let Ok(m) = f.metadata() else { continue };
        // Hidden, of the system, or a way to somewhere else. A folder in a cloud that
        // was never opened would have to be fetched first.
        if m.file_attributes() & (2 | 4 | 0x1000 | 0x4_0000) != 0 || m.is_symlink() {
            continue;
        }
        let name = f.file_name();
        let Some(name) = name.to_str() else { continue };
        let folder = m.is_dir();
        if folder && foreign(name, top) || !folder && !resources::document(Path::new(name)) {
            continue;
        }
        write_row(out, folder, seconds(m.last_write_time()), name);
        count += 1;
        if count as usize >= CROWD {
            break;
        }
    }
    Some(count)
}
/// Writes all that is found from `roots` on. Folders near to the roots come first.
fn walk(
    to: &mut (impl Write + Seek),
    old: Option<&Catalogue>,
    first: &[PathBuf],
    rest: &[PathBuf],
    turn: u64,
) -> io::Result<Head> {
    let known: HashMap<u64, (usize, u64)> = {
        let body = old.map(Catalogue::body).unwrap_or_default();
        let start = body.as_ptr() as usize;
        let place = |f: Folder| {
            // Where its rows begin, from which the folder is found again.
            let at = f.rows.as_ptr() as usize - start;
            (
                mark(f.path),
                (at, (f.rows.len() as u64) << 32 | f.count as u64),
            )
        };
        folders(body).map(place).collect()
    };
    let changed: HashMap<u64, u64> = {
        let body = old.map(Catalogue::body).unwrap_or_default();
        folders(body).map(|f| (mark(f.path), f.changed)).collect()
    };
    let mut head = Head {
        turn,
        made: today(),
        whole: !rest.is_empty(),
        ..Default::default()
    };
    to.seek(io::SeekFrom::Start(0))?;
    to.write_all(&[0; HEAD])?;
    let mut len = HEAD as u64;
    let mut seen = HashSet::new();
    let mut fresh = vec![];
    for (roots, near) in [(first, true), (rest, false)] {
        let mut queue: VecDeque<_> = roots.iter().map(|p| (p.clone(), 0u8)).collect();
        while let Some((path, depth)) = queue.pop_front() {
            let Some(name) = path.to_str().filter(|p| p.len() < 4000) else {
                continue;
            };
            let id = mark(name);
            if head.entries >= ENTRIES || head.folders >= FOLDERS || !seen.insert(id) {
                continue;
            }
            let Ok(m) = fs::metadata(&path) else { continue };
            let time = m.last_write_time();
            // A folder does not notice when one of its files is written to. Near the
            // surface that matters: these are the ones people work with.
            let reread = near && depth < 2;
            let same = known
                .get(&id)
                .filter(|_| !reread && changed.get(&id) == Some(&time));
            let (rows_, count) = match (same, old) {
                (Some(&(at, size)), Some(old)) => {
                    let n = (size >> 32) as usize;
                    (&old.body()[at..at + n], size as u32)
                }
                _ => match read(&path, path.parent().is_none(), &mut fresh) {
                    Some(count) => (&fresh[..], count),
                    None => continue,
                },
            };
            let block = Folder {
                path: name,
                changed: time,
                count,
                rows: rows_,
            };
            write_folder(to, &block)?;
            len += (2 + name.len() + 16 + rows_.len()) as u64;
            head.entries += count;
            head.folders += 1;
            for r in rows(rows_).filter(|r| r.folder) {
                queue.push_back((path.join(r.name), depth.saturating_add(1)));
            }
        }
    }
    if len > u32::MAX as u64 {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    head.write(to, len as u32)?;
    Ok(head)
}
/// Looks through everything once more. On a machine that has no index yet the folders
/// that everybody has can be searched before the rest of it is done.
fn renew(dir: &Path, news: &AtomicU32) -> io::Result<Head> {
    fs::create_dir_all(dir)?;
    let roots = Roots::read();
    let once = |first: &[PathBuf], rest: &[PathBuf]| {
        let old = Catalogue::newest(dir);
        let turn = old.as_ref().and_then(|o| o.0.head()).map_or(0, |h| h.turn) + 1;
        let next = old.as_ref().map_or(0, |o| 1 - o.1);
        let file = fs::File::create(dir.join(FILES[next]))?;
        let mut to = io::BufWriter::with_capacity(1 << 16, file);
        let head = walk(&mut to, old.as_ref().map(|o| &o.0), first, rest, turn)?;
        news.fetch_add(1, Relaxed);
        Ok(head)
    };
    if Catalogue::newest(dir).is_none() && !roots.rest.is_empty() {
        once(&roots.first, &[])?;
    }
    once(&roots.first, &roots.rest)
}

// -------------------------------------------------------- for the search --
#[derive(Default)]
pub(super) struct Names {
    /// Where it is kept, and since when that is known.
    dir: Option<PathBuf>,
    born: Option<Instant>,
    data: Option<Catalogue>,
    worker: Option<std::thread::JoinHandle<()>>,
    /// Counts the files that were finished, and how many of them are known here.
    news: Arc<AtomicU32>,
    told: u32,
    renewed: Option<Instant>,
    used: Option<Instant>,
}
impl Names {
    pub fn load(&mut self, dir: &Path) {
        self.dir = Some(dir.to_owned());
        self.born = Some(Instant::now());
    }
    /// Somebody searches. What is known already answers at once.
    pub fn start(&mut self) {
        let now = Instant::now();
        self.used = Some(now);
        let Some(dir) = &self.dir else { return };
        if self.data.is_none() {
            self.data = Catalogue::newest(dir).map(|n| n.0);
        }
        if self.renewed.is_none_or(|t| now - t > STALE) {
            self.renew(now, self.data.is_some());
        }
    }
    fn renew(&mut self, now: Instant, quietly: bool) {
        let Some(dir) = self.dir.clone().filter(|_| self.worker.is_none()) else {
            return;
        };
        self.renewed = Some(now);
        let news = self.news.clone();
        let work = move || {
            if quietly {
                // Behind everything else, with the disk as well.
                let me = unsafe { GetCurrentThread() };
                let _ = unsafe { SetThreadPriority(me, THREAD_MODE_BACKGROUND_BEGIN) };
            }
            let _ = renew(&dir, &news);
        };
        let thread = std::thread::Builder::new().name("Names".into());
        self.worker = thread.spawn(work).ok();
    }
    /// Once in a while when nobody is busy, so that the first search has an answer.
    pub fn prepare(&mut self, now: Instant) {
        let settled = self.born.is_some_and(|t| now - t > Duration::from_secs(90));
        let due = |t: Instant| now - t > Duration::from_secs(6 * 3600);
        if settled && self.worker.is_none() && self.renewed.is_none_or(due) {
            self.renew(now, true);
        }
    }
    /// Nothing is known yet, and will be in a moment.
    pub fn busy(&self) -> bool {
        self.data.is_none() && self.worker.is_some() && self.used.is_some()
    }
    /// True when there is more to be found than before.
    pub fn collect(&mut self) -> bool {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            self.worker = None;
        }
        let news = self.news.load(Relaxed);
        if news == self.told || self.used.is_none() {
            return false;
        }
        self.told = news;
        self.data = None;
        self.data = self
            .dir
            .as_ref()
            .and_then(|d| Catalogue::newest(d))
            .map(|n| n.0);
        true
    }
    /// A while after the last search it lets go of the file.
    pub fn rest(&mut self, now: Instant) {
        if self.used.is_some_and(|t| now - t > Duration::from_secs(20)) && self.dir.is_some() {
            (self.data, self.used) = (None, None);
        }
    }
    pub fn find(&self, query: &str) -> Vec<Entry> {
        self.data.as_ref().map_or(vec![], |d| d.find(query, 60))
    }
    /// Files that never were.
    pub fn demo(&mut self, entries: &[Entry]) {
        let mut out = io::Cursor::new(vec![0; HEAD]);
        let _ = out.seek(io::SeekFrom::End(0));
        for (i, e) in entries.iter().enumerate() {
            let Action::Resource(path) = &e.action else {
                continue;
            };
            let Some((folder, name)) = path.rsplit_once('\\') else {
                continue;
            };
            let ago = [720, 3600, 86400, 105000, 108000, 192000][i % 6];
            let mut row = vec![];
            write_row(&mut row, e.kind == "Thư mục", today() as u32 - ago, name);
            let one = Folder {
                path: folder,
                changed: 0,
                count: 1,
                rows: &row,
            };
            let _ = write_folder(&mut out, &one);
        }
        self.data = Some(Catalogue(Bytes::Own(out.into_inner())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn found(c: &Catalogue, q: &str) -> Vec<String> {
        c.find(q, 60).into_iter().map(|e| e.name).collect()
    }
    fn in_memory(old: Option<&Catalogue>, root: &Path) -> (Catalogue, Head) {
        let mut out = io::Cursor::new(vec![]);
        let head = walk(&mut out, old, &[], &[root.to_owned()], 1).unwrap();
        (Catalogue(Bytes::Own(out.into_inner())), head)
    }
    #[test]
    fn a_file_is_found_by_its_name_kind_and_folder() {
        let make = |path: &str| Entry::new("Bản vẽ.pdf", "Tài liệu", Action::Resource(path.into()));
        let mut names = Names::default();
        names.demo(&[make(r"C:\Studio\Bản vẽ.pdf"), make(r"C:\Khác\Bản vẽ.pdf")]);
        assert_eq!(names.find("ban ve type:doc").len(), 2);
        let one = names.find("in:khac ext:pdf");
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].action, make(r"C:\Khác\Bản vẽ.pdf").action);
        assert!(names.find("age:0d").is_empty());
        assert_eq!(names.find("").len(), 2);
    }
    #[test]
    fn only_what_has_changed_is_read_again() {
        let root = std::env::temp_dir().join(format!("aether-names-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in ["Đồ án/Bản vẽ", "node_modules/x", ".git", "Ảnh"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        let write = |p: &str| fs::write(root.join(p), "x").unwrap();
        for p in [
            "Đồ án/Đề cương.pdf",
            "Đồ án/chạy.cmd",
            "Đồ án/Bản vẽ/Mặt bằng.png",
        ] {
            write(p);
        }
        for p in ["node_modules/x/readme.md", ".git/ghi.txt", "Ảnh/Biển.jpg"] {
            write(p);
        }
        let (one, head) = in_memory(None, &root);
        assert_eq!((head.entries, head.folders), (6, 4));
        assert_eq!(one.head(), Some(head));
        assert_eq!(found(&one, "de cuong"), ["Đề cương.pdf"]);
        assert_eq!(found(&one, "mat bang in:do"), ["Mặt bằng.png"]);
        assert_eq!(found(&one, "ban ve type:folder"), ["Bản vẽ"]);
        assert!(found(&one, "readme").is_empty() && found(&one, "ghi").is_empty());
        assert!(found(&one, "ext:cmd").is_empty() && found(&one, "chay").is_empty());
        // One more, one less, and the rest is taken over as it was.
        std::thread::sleep(Duration::from_millis(20));
        write("Ảnh/Núi.jpg");
        fs::remove_file(root.join("Đồ án/Đề cương.pdf")).unwrap();
        let (two, head) = in_memory(Some(&one), &root);
        assert_eq!(head.entries, 6);
        assert!(found(&two, "de cuong").is_empty());
        assert_eq!(found(&two, "nui ext:JPG"), ["Núi.jpg"]);
        let (again, _) = in_memory(None, &root);
        assert_eq!(two.body(), again.body());
        // The newer one of two files counts, and half a file does not.
        let dir = root.join("aether");
        fs::create_dir(&dir).unwrap();
        let save = |c: &Catalogue, turn, name: &str| {
            let mut out = io::Cursor::new(c.bytes().to_vec());
            let head = Head {
                turn,
                ..c.head().unwrap()
            };
            head.write(&mut out, c.bytes().len() as u32).unwrap();
            fs::write(dir.join(name), out.into_inner()).unwrap();
        };
        save(&one, 7, FILES[0]);
        save(&two, 8, FILES[1]);
        assert_eq!(Catalogue::newest(&dir).map(|n| n.1), Some(1));
        fs::write(dir.join(FILES[1]), &two.bytes()[..two.bytes().len() - 9]).unwrap();
        assert_eq!(Catalogue::newest(&dir).map(|n| n.1), Some(0));
        // Nonsense is no reason to fall over.
        for n in [0, 3, HEAD, HEAD + 1, HEAD + 40] {
            let broken = Catalogue(Bytes::Own(one.bytes()[..n].to_vec()));
            let _ = broken.find("a", 60);
        }
        let noise: Vec<u8> = (0..4000u32)
            .map(|i| (i.wrapping_mul(2654435761) >> 13) as u8)
            .collect();
        let _ = Catalogue(Bytes::Own(noise)).find("a", 60);
        fs::remove_dir_all(root).unwrap();
    }
    /// Counts and times only. What it writes is gone afterwards.
    #[test]
    #[ignore = "looks through the disks of this computer"]
    fn how_long_it_takes() {
        let dir = std::env::temp_dir().join(format!("aether-names-time-{}", std::process::id()));
        let news = AtomicU32::new(0);
        let t = Instant::now();
        let first = renew(&dir, &news).unwrap();
        println!("first time {:?}, {first:?}", t.elapsed());
        let t = Instant::now();
        let again = renew(&dir, &news).unwrap();
        println!("again {:?}, {} entries", t.elapsed(), again.entries);
        let t = Instant::now();
        let c = Catalogue::newest(&dir).unwrap().0;
        println!("{} KiB, opened in {:?}", c.bytes().len() >> 10, t.elapsed());
        for q in ["a", "bao cao", "readme", "xyzzy khong co", "ext:pdf", ""] {
            let t = Instant::now();
            let n = c.find(q, 60).len();
            println!("{:>14} {n:>3} in {:?}", q, t.elapsed());
        }
        drop(c);
        fs::remove_dir_all(dir).unwrap();
    }
}
