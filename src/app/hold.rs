//! Who holds a file. When Windows does not let go of one, some program has it open. The
//! Restart Manager of Windows, made for its own updates, knows whose files are in use
//! and answers for a thousand of them at once. A folder it does not know, so for those
//! the file system is asked. Nothing is taken out of the hand of anybody: other programs
//! are not opened, and what holds a file is asked to close or ended as a whole.
use super::*;
use crate::flow::door;
use std::collections::HashSet;
use std::sync::{Arc, mpsc::Receiver};
use windows::Win32::Storage::FileSystem::*;
use windows::core::{PCWSTR, s, w};

const LINE: f32 = 54.;
const BAR: Id = 5;
const PICK: Id = 140;
const ANEW: Id = 142;
const DO: Id = 144;
const CLOSE: Id = 4_100_000;
const ROW: Id = 4_000_000;
pub const IDS: std::ops::Range<Id> = ROW..ROW + 200_000;

/// A process by its number and its birth, since numbers are given out again.
pub type Who = (u32, u64);
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Something in there, which one is still being looked for.
    Within,
    File(PathBuf),
    /// It works in this folder, or looks at it.
    Folder(PathBuf),
}
#[derive(Clone, Debug)]
pub enum News {
    Found(Who, What),
    /// So many files have been asked for.
    Seen(usize),
    /// Folders that nobody has asked for, there were too many.
    Left(usize),
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Unique {
    id: u32,
    born: [u32; 2],
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Told {
    process: Unique,
    app: [u16; 256],
    service: [u16; 64],
    kind: i32,
    state: u32,
    session: u32,
    again: i32,
}
type Begin = unsafe extern "system" fn(*mut u32, u32, *mut u16) -> u32;
type Name = unsafe extern "system" fn(
    u32,
    u32,
    *const PCWSTR,
    u32,
    *const Unique,
    u32,
    *const PCWSTR,
) -> u32;
type List = unsafe extern "system" fn(u32, *mut u32, *mut u32, *mut Told, *mut u32) -> u32;
type End = unsafe extern "system" fn(u32) -> u32;
type Ask = unsafe extern "system" fn(HANDLE, *mut usize, *mut u64, u32, i32) -> i32;
type Any = unsafe extern "system" fn() -> isize;

/// The two that are asked.
pub struct Oracle {
    begin: Begin,
    name: Name,
    list: List,
    end: End,
    ask: Ask,
}
impl Oracle {
    pub fn new() -> Option<Self> {
        let find = |name| door(w!("rstrtmgr.dll"), name);
        unsafe {
            Some(Self {
                begin: std::mem::transmute::<Any, Begin>(find(s!("RmStartSession"))?),
                name: std::mem::transmute::<Any, Name>(find(s!("RmRegisterResources"))?),
                list: std::mem::transmute::<Any, List>(find(s!("RmGetList"))?),
                end: std::mem::transmute::<Any, End>(find(s!("RmEndSession"))?),
                ask: std::mem::transmute::<Any, Ask>(door(
                    w!("ntdll.dll"),
                    s!("NtQueryInformationFile"),
                )?),
            })
        }
    }
    /// Who has one of these files open. Folders must not be among them.
    fn files(&self, files: &[PathBuf]) -> Vec<Who> {
        const MORE: u32 = 234;
        let names: Vec<HSTRING> = files.iter().map(|f| HSTRING::from(f.as_os_str())).collect();
        let names: Vec<PCWSTR> = names.iter().map(|n| PCWSTR(n.as_ptr())).collect();
        let (mut session, mut key) = (0, [0u16; 64]);
        let mut out = vec![];
        unsafe {
            if (self.begin)(&mut session, 0, key.as_mut_ptr()) != 0 {
                return out;
            }
            let count = names.len() as u32;
            let none = std::ptr::null();
            if (self.name)(session, count, names.as_ptr(), 0, none, 0, std::ptr::null()) == 0 {
                let mut room: Vec<Told> = vec![];
                // More can come while one makes room for them.
                for _ in 0..4 {
                    let (mut need, mut n, mut why) = (0, room.len() as u32, 0);
                    let done = (self.list)(session, &mut need, &mut n, room.as_mut_ptr(), &mut why);
                    if done == MORE {
                        room = vec![std::mem::zeroed(); need as usize + 4];
                        continue;
                    }
                    if done == 0 {
                        room.truncate(n as usize);
                        out = room
                            .iter()
                            .map(|t| t.process)
                            .map(|p| (p.id, (p.born[1] as u64) << 32 | p.born[0] as u64))
                            .collect();
                    }
                    break;
                }
            }
            (self.end)(session);
        }
        out
    }
    /// Who has this folder itself open, by number alone.
    fn folder(&self, dir: &Path) -> Vec<u32> {
        const USERS: i32 = 47;
        let mut paper = vec![0u64; 1 << 10];
        unsafe {
            let Ok(h) = CreateFileW(
                &dir::long(dir),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            ) else {
                return vec![];
            };
            let size = std::mem::size_of_val(&paper[..]) as u32;
            let done = (self.ask)(h, [0; 2].as_mut_ptr(), paper.as_mut_ptr(), size, USERS);
            let _ = CloseHandle(h);
            if done != 0 {
                return vec![];
            }
        }
        let n = paper[0] as u32 as usize;
        paper[1..].iter().take(n).map(|id| *id as u32).collect()
    }
    /// Parts the pile until it is known which file each of them holds, eight parts at a
    /// time. One file for each is enough: whoever closes it closes the others as well.
    fn part(
        &self,
        files: &[PathBuf],
        who: Vec<Who>,
        known: &mut HashSet<Who>,
        tell: &dyn Fn(News) -> bool,
    ) {
        let new: Vec<Who> = who.into_iter().filter(|w| !known.contains(w)).collect();
        if new.is_empty() {
            return;
        }
        if let [one] = files {
            for who in new {
                known.insert(who);
                tell(News::Found(who, What::File(one.clone())));
            }
            return;
        }
        if !new.into_iter().all(|w| tell(News::Found(w, What::Within))) {
            return;
        }
        let parts: Vec<_> = files.chunks(files.len().div_ceil(8)).collect();
        let answers: Vec<Vec<Who>> = std::thread::scope(|s| {
            let all: Vec<_> = parts.iter().map(|p| s.spawn(|| self.files(p))).collect();
            let all = all.into_iter().map(|h| h.join().unwrap_or_default());
            all.collect()
        });
        for (part, who) in parts.into_iter().zip(answers) {
            self.part(part, who, known, tell);
        }
    }
}
/// As many as one question takes without anybody having to wait.
const PILE: usize = 1000;
/// One folder takes sixteen thousandths of a second.
const FOLDERS: usize = 240;

/// Asks for these and for all that lies below them. `tell` says no when nobody listens.
pub fn seek(what: &[PathBuf], tell: &dyn Fn(News) -> bool) {
    let Some(oracle) = Oracle::new() else { return };
    let all = crate::vitals::Census::new().each();
    let born = |id: u32| all.iter().find(|p| p.0.id == id).map(|p| p.0.born);
    let mut known = HashSet::new();
    let (mut pile, mut seen): (Vec<PathBuf>, usize) = (vec![], 0);
    let mut dirs: std::collections::VecDeque<PathBuf> = Default::default();
    let (mut asked, mut left) = (0, 0);
    let mut ask = |dir: &Path, known: &HashSet<Who>| {
        if asked == FOLDERS {
            left += 1;
            return true;
        }
        asked += 1;
        oracle.folder(dir).into_iter().all(|id| {
            let who = (id, born(id).unwrap_or(0));
            // A file says more than a folder does.
            known.contains(&who) || tell(News::Found(who, What::Folder(dir.into())))
        })
    };
    for p in what {
        if p.is_dir() {
            if !ask(p, &known) {
                return;
            }
            dirs.push_back(p.clone());
        } else {
            pile.push(p.clone());
        }
    }
    // The near ones first: most often it is one of those.
    let mut later = vec![];
    loop {
        while pile.len() < PILE
            && let Some(d) = dirs.pop_front()
        {
            let _ = dir::each(&d, |f| {
                let path = d.join(String::from_utf16_lossy(f.name));
                if f.door() {
                } else if f.folder() {
                    dirs.push_back(path.clone());
                    later.push(path);
                } else if !f.far() {
                    pile.push(path);
                }
            });
        }
        if pile.is_empty() {
            break;
        }
        let now: Vec<_> = pile.drain(..pile.len().min(PILE)).collect();
        oracle.part(&now, oracle.files(&now), &mut known, tell);
        seen += now.len();
        if !tell(News::Seen(seen)) {
            return;
        }
    }
    for d in &later {
        if !ask(d, &known) {
            return;
        }
    }
    if left > 0 {
        tell(News::Left(left));
    }
}

/// The first one that holds any of these, and which. Nobody waits longer than this.
pub fn first(what: &[PathBuf]) -> Option<(String, PathBuf)> {
    let (since, me) = (Instant::now(), std::process::id());
    let out = std::cell::RefCell::new(None);
    seek(what, &|news| {
        if let News::Found(who, What::File(p) | What::Folder(p)) = news
            && who.0 != me
        {
            out.replace(Some((who, p)));
        }
        out.borrow().is_none() && since.elapsed() < Duration::from_secs(4)
    });
    let (who, path) = out.into_inner()?;
    let all = crate::vitals::Census::new().each();
    let app = all.into_iter().find(|p| (p.0.id, p.0.born) == who)?.1;
    Some((app, path))
}

#[derive(Clone, Debug)]
pub struct Holder {
    pub who: Who,
    pub what: What,
}
pub enum Wish {
    Close(Who),
    End(Who),
    Folder(PathBuf),
    /// The person wants to choose something: a file, or a folder.
    Pick(bool),
}
#[derive(Default)]
pub struct Page {
    hear: Option<Receiver<News>>,
    /// Nobody waits for an old question any more once this is gone.
    there: Arc<()>,
    pub what: Vec<PathBuf>,
    pub found: Vec<Holder>,
    /// Those that the question on its way has brought already.
    fresh: HashSet<Who>,
    seen: usize,
    left: usize,
    busy: bool,
    lead: Option<Who>,
    list: Scroll,
    space: Area,
}
/// How a process is called, whose it is, and where it lies.
#[derive(Default)]
pub struct Known {
    pub name: String,
    pub app: String,
    pub path: String,
}
impl Page {
    pub fn ask(&mut self, what: Vec<PathBuf>, window: HWND) {
        let new = self.what != what;
        *self = Self {
            what: what.clone(),
            busy: true,
            // What is known stays in sight until the new answer is there.
            found: if new {
                vec![]
            } else {
                std::mem::take(&mut self.found)
            },
            ..Default::default()
        };
        let there = Arc::downgrade(&self.there);
        self.hear = Some(aside(window, move |tell| {
            let me = std::process::id();
            seek(&what, &|news| {
                there.strong_count() > 0
                    && (matches!(news, News::Found(w, _) if w.0 == me) || tell(news))
            });
        }));
    }
    /// `lives`: whether this process is still there.
    pub fn hear(&mut self, lives: &dyn Fn(&Who) -> bool) {
        let mut fresh = vec![];
        let mut over = false;
        while let Some(r) = self.hear.as_ref().map(|r| r.try_recv()) {
            match r {
                Ok(News::Found(who, what)) => fresh.push(Holder { who, what }),
                Ok(News::Seen(n)) => self.seen = n,
                Ok(News::Left(n)) => self.left = n,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.hear = None;
                    over = true;
                }
            }
        }
        for h in fresh {
            self.fresh.insert(h.who);
            match self.found.iter_mut().find(|o| o.who == h.who) {
                // A file says the most, and that it is somewhere the least.
                Some(o) => {
                    if matches!(h.what, What::File(_)) || o.what == What::Within {
                        o.what = h.what
                    }
                }
                None => self.found.push(h),
            }
        }
        if over {
            self.busy = false;
            // Whoever was there before and has not been found again has let go.
            let fresh = &self.fresh;
            self.found.retain(|h| fresh.contains(&h.who));
        }
        if !self.busy {
            self.found.retain(|h| h.who.1 == 0 || lives(&h.who));
        }
    }
    fn title(&self) -> String {
        match &self.what[..] {
            [] => String::new(),
            [one] => one
                .file_name()
                .unwrap_or(one.as_os_str())
                .to_string_lossy()
                .into_owned(),
            all => format!("{} mục", all.len()),
        }
    }
    pub fn draw(
        &mut self,
        p: &mut Pen,
        c: &mut Cue,
        face: &dyn Fn(&Who) -> Known,
        art: &mut Option<Art>,
    ) {
        let [w, h] = p.size;
        if self.what.is_empty() {
            return self.empty(p);
        }
        let title = self.title();
        p.raw(
            &title,
            [20., HEAD + 10., w - 250., 30.],
            Face::Bold,
            20.,
            LOUD,
            Side::Left,
        );
        let words = match (self.busy, self.found.len()) {
            (true, 0) if self.seen == 0 => "Đang hỏi Windows…".into(),
            (true, _) => format!("Đang xem, đã qua {} tệp", self.seen),
            (_, 0) => "Không ứng dụng nào đang giữ".into(),
            (_, 1) => "Một tiến trình đang giữ".into(),
            (_, n) => format!("{n} tiến trình đang giữ"),
        };
        let words = if self.left > 0 && !self.busy {
            format!("{words}. Còn {} thư mục con chưa hỏi", self.left)
        } else {
            words
        };
        p.text(
            &words,
            [20., HEAD + 40., w - 250., 22.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
        let mut x = w - 20.;
        for (id, glyph, name) in [
            (PICK + 1, "\u{e8b7}", "Chọn thư mục"),
            (PICK, "\u{e8a5}", "Chọn tệp"),
            (ANEW, "\u{e72c}", "Hỏi lại"),
        ] {
            x -= 34.;
            p.button(id, [x, HEAD + 14., 34., 34.], glyph, name, false);
            x -= 6.;
        }
        self.space = [12., HEAD + 76., w - 18., h - HEAD - 86.];
        let [sx, sy, sw, sh] = self.space;
        let all = self.found.len() as f32 * LINE + 6.;
        c.moving |= self.list.step(all, sh, c.dt);
        p.spot(3, self.space, Kind::Ground, "");
        p.clip(self.space);
        for n in self.list.rows(LINE, self.found.len()) {
            let one = &self.found[n];
            let f = face(&one.who);
            let y = sy + n as f32 * LINE - self.list.at;
            let at = [sx, y, sw - 10., LINE];
            let id = ROW + n as u64;
            let mine = self.lead == Some(one.who);
            if mine || p.hot == Some(id) || p.hot == Some(CLOSE + n as u64) {
                let a = if mine { 0.13 } else { 0.05 };
                p.plate([at[0], y + 1., at[2], LINE - 2.], 12., a);
            }
            let mut drawn = false;
            if let Some(art) = art
                && !f.path.is_empty()
                && let Some(pic) = art.get(Path::new(&f.path), (24. * p.scale) as u32)
            {
                p.image(pic, [sx + 14., y + 15., 24., 24.], 0., 1.);
                drawn = true;
            }
            if !drawn {
                p.icon("\u{ecaa}", [sx + 14., y, 24., LINE], 16., 0.7);
            }
            let wide = p.fits("", "Đóng");
            let room = (sw - 10. - 54. - wide - 30.).max(60.);
            let long = p.width(&f.app, Face::Text, 13.).min(room);
            for (words, x, a) in [(&f.app, 0., LOUD), (&f.name, long + 10., CALM)] {
                let at = [sx + 52. + x, y + 8., (room - x).max(0.), 22.];
                p.raw(words, at, Face::Text, 13., a, Side::Left);
            }
            let words = match &one.what {
                What::Within => "Đang tìm xem nó mở tệp nào".into(),
                What::Folder(d) if self.what.contains(d) => "Đang dùng chính thư mục này".into(),
                What::Folder(d) => format!("Đang dùng thư mục {}", self.short(d)),
                What::File(t) if same(t, &f.path) => "Đang chạy từ đây".into(),
                What::File(t) => format!("Đang mở {}", self.short(t)),
            };
            p.text(
                &words,
                [sx + 52., y + 28., room, 18.],
                Face::Text,
                12.,
                CALM,
                Side::Left,
            );
            p.spot(id, at, Kind::Row, &crate::words::name(&f.app));
            let k = [sx + sw - 22. - wide, y + 12., wide, 30.];
            p.pill(CLOSE + n as u64, k, "", "Đóng", false);
        }
        p.unclip();
        self.list.bar(p, BAR, [sx + sw - 10., sy, 10., sh]);
        if self.found.is_empty() {
            let (glyph, words) = if self.busy {
                ("\u{e721}", "")
            } else {
                ("\u{e73e}", "Bạn đổi tên, chuyển hay xóa được rồi")
            };
            let mid = sy + sh * 0.42;
            p.icon(glyph, [sx, mid - 40., sw, 40.], 30., 0.6);
            let at = [sx, mid + 8., sw, 24.];
            p.text(words, at, Face::Text, 14., CALM, Side::Middle);
        }
    }
    /// The way below what was asked for, or its name alone.
    fn short(&self, path: &Path) -> String {
        let below = self
            .what
            .iter()
            .find_map(|w| path.strip_prefix(w).ok())
            .filter(|p| !p.as_os_str().is_empty());
        let name = path.file_name().map(Path::new);
        below
            .or(name)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned()
    }
    fn empty(&mut self, p: &mut Pen) {
        let [w, h] = p.size;
        let at = [20., HEAD + 14., w - 40., h - HEAD - 34.];
        self.space = at;
        p.plate(at, 20., 0.035);
        p.edge(at, 20., 0.16);
        let mid = at[1] + at[3] * 0.5;
        p.icon("\u{e72e}", [at[0], mid - 92., at[2], 44.], 34., 0.85);
        p.text(
            "Thả tệp hoặc thư mục vào đây",
            [at[0], mid - 36., at[2], 30.],
            Face::Bold,
            20.,
            LOUD,
            Side::Middle,
        );
        p.text(
            "Để biết ứng dụng nào đang giữ, khiến bạn không xóa hay đổi tên được",
            [at[0], mid - 4., at[2], 22.],
            Face::Text,
            12.,
            CALM,
            Side::Middle,
        );
        let names = ["Chọn tệp", "Chọn thư mục"];
        let wide = names.map(|n| p.fits("\u{e8a5}", n));
        let mut x = at[0] + (at[2] - wide[0] - wide[1] - 8.) * 0.5;
        for (i, (name, wide)) in names.into_iter().zip(wide).enumerate() {
            let glyph = ["\u{e8a5}", "\u{e8b7}"][i];
            p.pill(
                PICK + i as u64,
                [x, mid + 34., wide, 34.],
                glyph,
                name,
                false,
            );
            x += wide + 8.;
        }
    }
    /// None when the page has no use for it.
    pub fn on(&mut self, e: &Event, c: &mut Cue) -> Option<Option<Wish>> {
        let of = |id: Id, from: Id| self.found.get((id - from) as usize).map(|h| h.who);
        match e {
            Event::Press { id: BAR, at, .. } => self.list.pull(*at, self.space, true),
            Event::Pull { id: BAR, at } => self.list.pull(*at, self.space, false),
            Event::Press { id, .. } if (ROW..CLOSE).contains(id) => self.lead = of(*id, ROW),
            Event::Click { id, .. } if *id == PICK || *id == PICK + 1 => {
                return Some(Some(Wish::Pick(*id != PICK)));
            }
            Event::Click { id: ANEW, .. } => self.ask(self.what.clone(), c.window),
            Event::Click { id, .. } if (CLOSE..IDS.end).contains(id) => {
                self.lead = of(*id, CLOSE);
                return Some(self.lead.map(Wish::Close));
            }
            Event::Right { id: Some(id), at } if (ROW..CLOSE).contains(id) => {
                self.lead = of(*id, ROW);
                let mut all = vec![
                    item(DO, "\u{e8bb}", "Đóng", ""),
                    item(DO + 1, "\u{e74d}", "Buộc dừng…", "Del"),
                    item(DO + 2, "\u{e838}", "Mở chỗ chứa", ""),
                ];
                let what = self.held();
                all[2].on = what.is_some();
                c.menu(*at, all);
            }
            Event::Chosen(DO) => return Some(self.lead.map(Wish::Close)),
            Event::Chosen(id) if *id == DO + 1 => return Some(self.lead.map(Wish::End)),
            Event::Chosen(id) if *id == DO + 2 => return Some(self.held().map(Wish::Folder)),
            Event::Wheel { by, .. } => self.list.by(-by * LINE * 2.),
            Event::Key(k) if k.code == 0x74 && !self.what.is_empty() => {
                self.ask(self.what.clone(), c.window)
            }
            Event::Key(k) if k.code == 0x2e => return Some(self.lead.map(Wish::End)),
            Event::Key(k) if matches!(k.code, 0x26 | 0x28) && !self.found.is_empty() => {
                let here = self.found.iter().position(|h| Some(h.who) == self.lead);
                let n = match (here, k.code) {
                    (None, _) => 0,
                    (Some(n), 0x26) => n.saturating_sub(1),
                    (Some(n), _) => (n + 1).min(self.found.len() - 1),
                };
                self.lead = Some(self.found[n].who);
                self.list.show(n as f32 * LINE, LINE);
            }
            _ => return None,
        }
        Some(None)
    }
    /// The folder in which lies what the chosen one holds.
    fn held(&self) -> Option<PathBuf> {
        let one = self.found.iter().find(|h| Some(h.who) == self.lead)?;
        match &one.what {
            What::Within => None,
            What::File(f) => f.parent().map(Path::to_owned),
            What::Folder(d) => Some(d.clone()),
        }
    }
    /// Three that hold something, for the pictures.
    pub fn sample(who: [Who; 3]) -> Self {
        let root = PathBuf::from(r"D:\Kế hoạch 2027");
        let what = [
            What::File(root.join("Thu chi.xlsx")),
            What::File(root.join(r"Quay\Cảnh 1.mp4")),
            What::Folder(root.clone()),
        ];
        let found = who.into_iter().zip(what);
        Self {
            found: found.map(|(who, what)| Holder { who, what }).collect(),
            what: vec![root],
            seen: 1240,
            ..Default::default()
        }
    }
}
fn same(a: &Path, b: &str) -> bool {
    !b.is_empty() && a.to_string_lossy().eq_ignore_ascii_case(b)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::os::windows::fs::OpenOptionsExt;
    fn ask(what: &[PathBuf]) -> Vec<(Who, What)> {
        let out = RefCell::new(vec![]);
        seek(what, &|n| {
            if let News::Found(w, t) = n
                && t != What::Within
            {
                out.borrow_mut().push((w, t));
            }
            true
        });
        out.into_inner()
    }
    #[test]
    fn whoever_holds_a_file_is_found() {
        let dir = std::env::temp_dir().join(format!("aether-hold-{}", std::process::id()));
        let deep = dir.join("trong/sâu");
        std::fs::create_dir_all(&deep).unwrap();
        for i in 0..1500 {
            std::fs::write(deep.join(format!("{i}.txt")), "x").unwrap();
        }
        let mine = deep.join("1234.txt");
        let nobody = ask(std::slice::from_ref(&dir));
        let t = Instant::now();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&mine)
            .unwrap();
        let one = ask(std::slice::from_ref(&mine));
        let alone = t.elapsed();
        let t = Instant::now();
        let all = ask(std::slice::from_ref(&dir));
        println!(
            "one file {alone:?}, 1500 files and which of them {:?}",
            t.elapsed()
        );
        drop(held);
        // Another program that works in the folder.
        let system = std::env::var("SystemRoot").unwrap();
        use std::os::windows::process::CommandExt;
        let mut child = std::process::Command::new(format!(r"{system}\System32\ping.exe"))
            .args(["-n", "20", "127.0.0.1"])
            .current_dir(&deep)
            .creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let work = ask(std::slice::from_ref(&dir));
        let first = first(&[mine.clone(), dir.clone()]);
        let _ = child.kill();
        let _ = child.wait();
        let after = ask(std::slice::from_ref(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        let me = std::process::id();
        assert!(
            nobody.is_empty() && after.is_empty(),
            "{nobody:?} {after:?}"
        );
        assert!(one.len() == 1 && one[0].0.0 == me && one[0].1 == What::File(mine.clone()));
        assert!(all.len() == 1 && all[0] == one[0], "{all:?}");
        assert!(work.len() == 1 && work[0].0.0 == child.id() && work[0].0.1 != 0);
        assert!(first.is_some_and(|f| !f.0.is_empty() && f.1.ends_with("sâu")));
        assert!(matches!(&work[0].1, What::Folder(d) if d.ends_with("sâu")));
    }
    #[test]
    fn what_runs_from_a_folder_holds_it() {
        let me = std::env::current_exe().unwrap();
        let who = ask(std::slice::from_ref(&me));
        assert!(who.iter().any(|w| w.0.0 == std::process::id()), "{who:?}");
        assert!(same(&me, &me.to_string_lossy().to_uppercase()));
    }
    #[test]
    fn the_page_keeps_the_best_answer() {
        let (tell, hear) = std::sync::mpsc::channel();
        let mut p = Page {
            what: vec![r"C:\a".into()],
            hear: Some(hear),
            busy: true,
            ..Default::default()
        };
        let file = What::File(r"C:\a\b\c.txt".into());
        for (who, what) in [
            ((7, 1), What::Within),
            ((8, 1), What::Folder(r"C:\a".into())),
            ((7, 1), file.clone()),
            ((7, 1), What::Folder(r"C:\a\b".into())),
        ] {
            tell.send(News::Found(who, what)).unwrap();
        }
        p.hear(&|_| true);
        assert!(p.busy && p.found.len() == 2 && p.found[0].what == file);
        assert_eq!(p.short(Path::new(r"C:\a\b\c.txt")), r"b\c.txt");
        drop(tell);
        // It is over, and one of them has ended meanwhile.
        p.hear(&|w| w.0 == 8);
        assert!(!p.busy && p.found.len() == 1);
    }
}
