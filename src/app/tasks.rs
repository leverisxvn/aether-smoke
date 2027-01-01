//! The machine: what runs on it, what each of it takes, and how to end it. The more
//! the machine has to do, the denser the smoke of this window.
use super::*;
use crate::flow::{Flow, Wire};
use crate::startup;
use crate::vitals::{self, Census, Clock, Counters, Proc};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Receiver;
use windows::Win32::{System::Threading::*, UI::WindowsAndMessaging::*};

const LINE: f32 = 36.;
const FIND: Id = 1;
const BAR: Id = 2;
const TAB: Id = 10;
const SORT: Id = 20;
const DO: Id = 40;
const END: Id = 60;
const ROW: Id = 10_000;
const FOLD: Id = 1_000_000;
const BOOT: Id = 2_000_000;
const BACK: Id = 16;
/// Points of a graph, one in a second.
const SPAN: usize = 90;

#[derive(Clone, Debug, Default)]
struct One {
    id: u32,
    born: u64,
    name: String,
    app: String,
    path: String,
    cpu: f32,
    gpu: f32,
    memory: u64,
    /// Bytes that went to a drive or came from one in the last second.
    disk: u64,
    /// The same of the network. Some do not say.
    net: Option<u64>,
    game: bool,
}
#[derive(Clone, Debug, Default)]
struct Look {
    cpu: u8,
    cores: Vec<u8>,
    ram: (u64, u64),
    gpu: u8,
    flows: [u64; 3],
    /// An older Windows only knows what a program reads and writes, wherever it goes.
    older: bool,
    all: Vec<One>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    Name,
    Cpu,
    Ram,
    Gpu,
    Disk,
    Net,
}
/// What a line of the list stands for.
#[derive(Clone, Debug)]
struct Line {
    app: String,
    /// None for the sum of an app.
    one: Option<One>,
    sum: One,
    count: usize,
}
pub struct Tasks {
    hear: Option<Receiver<Look>>,
    now: Look,
    runs: [Vec<f32>; 5],
    lines: Vec<Line>,
    open: HashSet<String>,
    by: (By, bool),
    each: bool,
    find: Field,
    typed: Instant,
    lead: Option<(String, u32)>,
    list: Scroll,
    space: Area,
    art: Option<Art>,
    /// Which of them were told to be modest.
    modest: HashSet<(u32, u64)>,
    about: Option<Line>,
    /// What starts along with Windows, while one looks at it.
    boot: Option<Vec<startup::Item>>,
    serve: Option<serve::Page>,
    hold: Option<hold::Page>,
    /// What it was opened for.
    asked: Vec<PathBuf>,
    demo: bool,
}
/// Busy parts of each processor since the last question.
#[derive(Default)]
struct Cores(Vec<[i64; 2]>);
impl Cores {
    fn read(&mut self) -> Vec<u8> {
        use windows::Wdk::System::SystemInformation::*;
        let n = std::thread::available_parallelism().map_or(1, |n| n.get());
        // Idle, kernel with idle in it, user, and three that are not needed.
        let mut raw = vec![[0i64; 6]; n];
        let mut got = 0;
        let size = std::mem::size_of_val(&raw[..]) as u32;
        let state = unsafe {
            NtQuerySystemInformation(
                SYSTEM_INFORMATION_CLASS(8),
                raw.as_mut_ptr().cast(),
                size,
                &mut got,
            )
        };
        if state.is_err() {
            return vec![];
        }
        let now: Vec<[i64; 2]> = raw
            .iter()
            .map(|r| [r[1] + r[2] - r[0], r[1] + r[2]])
            .collect();
        let old = std::mem::replace(&mut self.0, now);
        if old.is_empty() {
            return vec![0; n];
        }
        let part = |(a, b): (&[i64; 2], &[i64; 2])| {
            ((a[0] - b[0]) * 100 / (a[1] - b[1]).max(1)).clamp(0, 100) as u8
        };
        self.0.iter().zip(&old).map(part).collect()
    }
}
fn watch(window: HWND, tell: &dyn Fn(Look) -> bool) {
    let (mut clock, mut cores, mut census) = (Clock::default(), Cores::default(), Census::new());
    let (mut counters, mut flow, mut wire) = (None, Flow::default(), Wire::new());
    let mut old: HashMap<(u32, u64), (u64, u64, u64)> = HashMap::new();
    let mut paths: HashMap<(u32, u64), String> = HashMap::new();
    let mut when = Instant::now();
    clock.read();
    cores.read();
    let me = std::process::id();
    let whole = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    for turn in 0u32.. {
        let gone = when.elapsed().as_secs_f32().max(0.05);
        when = Instant::now();
        // To open these takes a tenth of a second. The list is there before them.
        if turn == 1 {
            counters = Counters::new();
        }
        let load = counters.as_ref().map(Counters::read).unwrap_or_default();
        let mut seen = HashMap::new();
        let mut older = false;
        let all = census
            .each()
            .into_iter()
            .map(|(p, app, game): (Proc, String, bool)| {
                let key = (p.id, p.born);
                older |= p.id == me && p.disk.is_none();
                let disk = p.disk.unwrap_or(p.moved);
                // A game is left alone, and so is what watches over it.
                let net = if game { None } else { wire.of(p.id, p.born) };
                let now = (p.time, disk, net.unwrap_or(0));
                let before = old.get(&key).copied().unwrap_or(now);
                let since = |now: u64, then: u64| (now.saturating_sub(then) as f32 / gone) as u64;
                seen.insert(key, now);
                let path = paths
                    .entry(key)
                    .or_insert_with(|| crate::ledger::image(p.id).unwrap_or_default());
                One {
                    cpu: (p.time.saturating_sub(before.0) as f32 / 1e7 / gone / whole * 100.)
                        .min(100.),
                    gpu: load.each.get(&p.id).map_or(0., |v| *v as f32 / 10.),
                    disk: since(disk, before.1),
                    net: net.map(|n| since(n, before.2)),
                    id: p.id,
                    born: p.born,
                    name: p.name,
                    memory: p.memory,
                    path: path.clone(),
                    app,
                    game,
                }
            })
            .collect();
        old = seen;
        paths.retain(|k, _| old.contains_key(k));
        wire.keep(|k| old.contains_key(k));
        let look = Look {
            cpu: clock.read(),
            cores: cores.read(),
            ram: vitals::memory(),
            gpu: load.gpu,
            flows: flow.read(),
            older,
            all,
        };
        if !tell(look) {
            return;
        }
        std::thread::sleep(Duration::from_millis(if turn == 0 { 350 } else { 1000 }));
        // Nobody looks at a window that is put away, so nothing is counted for it.
        while unsafe { IsIconic(window) }.as_bool() {
            std::thread::sleep(Duration::from_millis(400));
        }
    }
}
impl Tasks {
    pub fn new(path: Option<PathBuf>, demo: bool) -> Self {
        Self {
            hear: None,
            now: Look::default(),
            runs: Default::default(),
            lines: vec![],
            open: HashSet::new(),
            by: (By::Ram, false),
            each: false,
            find: Field::default(),
            typed: Instant::now(),
            lead: None,
            list: Scroll::default(),
            space: [0.; 4],
            art: None,
            modest: HashSet::new(),
            about: None,
            boot: None,
            serve: None,
            hold: None,
            asked: path.into_iter().chain(more()).collect(),
            demo,
        }
    }
    fn arrange(&mut self) {
        let words = files::plain(self.find.text.trim());
        let fits = |o: &One| {
            words.is_empty()
                || files::plain(&o.name).contains(&words)
                || files::plain(&o.app).contains(&words)
        };
        let mut apps: HashMap<&str, (One, Vec<&One>)> = HashMap::new();
        for o in self.now.all.iter().filter(|o| fits(o)) {
            let key = if self.each { "" } else { o.app.as_str() };
            let (sum, list) = apps.entry(key).or_default();
            sum.cpu += o.cpu;
            sum.gpu = (sum.gpu + o.gpu).min(100.);
            sum.memory += o.memory;
            sum.disk += o.disk;
            if let Some(n) = o.net {
                *sum.net.get_or_insert(0) += n;
            }
            sum.game |= o.game;
            // The face of an app is the one of its largest process.
            if sum.path.is_empty() || list.iter().all(|x: &&One| x.memory < o.memory) {
                sum.path = o.path.clone();
            }
            list.push(o);
        }
        let (by, up) = self.by;
        let sort = |a: &One, an: &str, b: &One, bn: &str| {
            let first = match by {
                By::Name => std::cmp::Ordering::Equal,
                By::Cpu => (b.cpu * 10.).round().total_cmp(&(a.cpu * 10.).round()),
                By::Ram => b.memory.cmp(&a.memory),
                By::Gpu => b.gpu.total_cmp(&a.gpu),
                By::Disk => b.disk.cmp(&a.disk),
                By::Net => b.net.cmp(&a.net),
            };
            let name = an.to_lowercase().cmp(&bn.to_lowercase());
            let all = first.then(name).then(a.id.cmp(&b.id));
            if up { all.reverse() } else { all }
        };
        let mut heads: Vec<(&str, (One, Vec<&One>))> = apps.into_iter().collect();
        heads.sort_by(|a, b| sort(&a.1.0, a.0, &b.1.0, b.0));
        let mut out = vec![];
        for (app, (sum, mut list)) in heads {
            if !self.each {
                out.push(Line {
                    app: app.into(),
                    one: None,
                    sum,
                    count: list.len(),
                });
            }
            if self.each || self.open.contains(app) {
                list.sort_by(|a, b| sort(a, &a.name, b, &b.name));
                out.extend(list.into_iter().map(|o| Line {
                    app: o.app.clone(),
                    one: Some(o.clone()),
                    sum: o.clone(),
                    count: 1,
                }));
            }
        }
        self.lines = out;
    }
    fn chosen(&self) -> Option<&Line> {
        let (app, id) = self.lead.as_ref()?;
        self.lines
            .iter()
            .find(|l| &l.app == app && l.one.as_ref().map_or(0, |o| o.id) == *id)
    }
    fn members(&self, l: &Line) -> Vec<One> {
        match &l.one {
            Some(o) => vec![o.clone()],
            None => self
                .now
                .all
                .iter()
                .filter(|o| o.app == l.app)
                .cloned()
                .collect(),
        }
    }
    fn cards(&mut self, p: &mut Pen) -> f32 {
        let w = p.size[0];
        let gap = 10.;
        let wide = (w - 32. - 4. * gap) / 5.;
        let high = 118.;
        let n = &self.now;
        let (used, all) = n.ram;
        let speed = |v: u64| format!("{}/s", vitals::bytes(v));
        let cards = [
            (
                "CPU",
                format!("{}%", n.cpu),
                format!("{} luồng", n.cores.len()),
                &self.runs[0],
            ),
            (
                "RAM",
                format!("{}%", vitals::part(used, all)),
                format!("{} / {}", vitals::bytes(used), vitals::bytes(all)),
                &self.runs[1],
            ),
            ("GPU", format!("{}%", n.gpu), String::new(), &self.runs[2]),
            ("Đĩa", speed(n.flows[2]), String::new(), &self.runs[3]),
            (
                "Mạng",
                speed(n.flows[0]),
                format!("↑ {}", speed(n.flows[1])),
                &self.runs[4],
            ),
        ];
        for (i, (name, large, small, run)) in cards.into_iter().enumerate() {
            let at = [16. + i as f32 * (wide + gap), HEAD + 8., wide, high];
            p.plate(at, 14., 0.045);
            p.clip([at[0] + 1., at[1] + 1., at[2] - 2., at[3] - 2.]);
            if i == 0 && n.cores.len() > 1 {
                // Each processor as a small column at the foot: one that is stuck is seen.
                let step = (at[2] - 28.) / n.cores.len() as f32;
                for (k, v) in n.cores.iter().enumerate() {
                    let h = 26. * *v as f32 / 100. + 1.;
                    p.fill(
                        [
                            at[0] + 14. + k as f32 * step,
                            at[1] + high - 10. - h,
                            (step - 2.).max(1.),
                            h,
                        ],
                        1.,
                        1.,
                        0.25 + *v as f32 / 160.,
                    );
                }
            } else {
                p.graph(
                    [at[0], at[1] + 62., at[2], high - 63.],
                    run,
                    SPAN,
                    0.8,
                    ([at[0] + 1., at[1] + 1., at[2] - 2., at[3] - 2.], 13.),
                );
            }
            p.unclip();
            p.text(
                name,
                [at[0] + 14., at[1] + 10., at[2] - 28., 20.],
                Face::Text,
                12.,
                CALM,
                Side::Left,
            );
            p.text(
                &large,
                [at[0] + 14., at[1] + 30., at[2] - 28., 30.],
                Face::Head,
                22.,
                LOUD,
                Side::Left,
            );
            if at[2] > 150. {
                p.text(
                    &small,
                    [at[0] + 60., at[1] + 10., at[2] - 74., 20.],
                    Face::Text,
                    12.,
                    CALM,
                    Side::Right,
                );
            }
            p.spot(
                5000 + i as u64,
                at,
                Kind::Text,
                &format!("{} {large}", crate::words::say(name)),
            );
        }
        HEAD + 8. + high
    }
    /// Windows asks its owner to close it: what has not been saved can still be.
    fn close(&mut self, l: &Line, c: &mut Cue) {
        let ids: Vec<u32> = self.members(l).iter().map(|o| o.id).collect();
        struct Hunt(Vec<u32>, usize);
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                let hunt = &mut *(l.0 as *mut Hunt);
                let mut id = 0;
                GetWindowThreadProcessId(h, Some(&mut id));
                if hunt.0.contains(&id)
                    && IsWindowVisible(h).as_bool()
                    && GetWindow(h, GW_OWNER).0 == 0
                {
                    let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
                    hunt.1 += 1;
                }
                TRUE
            }
        }
        let mut hunt = Hunt(ids, 0);
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&raw mut hunt as isize));
        }
        c.say(if hunt.1 > 0 {
            "Đã nhờ ứng dụng tự đóng"
        } else {
            "Không có cửa sổ nào để đóng"
        });
    }
    /// Ends it at once. What Windows cannot live without is left alone.
    fn end(&mut self, l: &Line, c: &mut Cue) {
        let (mut good, mut bad, mut vital) = (0, 0, 0);
        for o in self.members(l) {
            unsafe {
                let Ok(h) = OpenProcess(
                    PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    o.id,
                ) else {
                    bad += 1;
                    continue;
                };
                // The number may belong to somebody else by now.
                let mut t = [FILETIME::default(); 4];
                let [born, a, b, d] = &mut t;
                let same = GetProcessTimes(h, born, a, b, d).is_ok()
                    && (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64 == o.born;
                let mut critical = BOOL(0);
                if !same {
                } else if IsProcessCritical(h, &mut critical).is_ok() && critical.as_bool() {
                    vital += 1;
                } else if TerminateProcess(h, 1).is_ok() {
                    good += 1;
                } else {
                    bad += 1;
                }
                let _ = CloseHandle(h);
            }
        }
        c.say(if vital > 0 {
            "Windows cần tiến trình này để chạy, nên mình giữ lại"
        } else if bad > 0 {
            "Windows không cho dừng, cần quyền quản trị"
        } else if good > 0 {
            "Đã dừng"
        } else {
            "Nó đã tự kết thúc rồi"
        });
    }
    /// Little power and the last place in the queue. Windows calls it efficiency mode.
    fn modesty(&mut self, l: &Line, c: &mut Cue) {
        let all = self.members(l);
        let on = !all.iter().any(|o| self.modest.contains(&(o.id, o.born)));
        let mut good = 0;
        for o in all.iter().filter(|o| !o.game) {
            unsafe {
                let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION, false, o.id) else {
                    continue;
                };
                let how = PROCESS_POWER_THROTTLING_STATE {
                    Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    StateMask: if on {
                        PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                    } else {
                        0
                    },
                };
                let size = std::mem::size_of_val(&how) as u32;
                let done =
                    SetProcessInformation(h, ProcessPowerThrottling, (&raw const how).cast(), size)
                        .is_ok()
                        && SetPriorityClass(
                            h,
                            if on {
                                IDLE_PRIORITY_CLASS
                            } else {
                                NORMAL_PRIORITY_CLASS
                            },
                        )
                        .is_ok();
                let _ = CloseHandle(h);
                if done {
                    good += 1;
                    if on {
                        self.modest.insert((o.id, o.born));
                    } else {
                        self.modest.remove(&(o.id, o.born));
                    }
                }
            }
        }
        c.say(match (good, on) {
            (0, _) => "Windows không cho đổi ứng dụng này",
            (_, true) => "Đang chạy nhẹ lại",
            _ => "Đã chạy như thường",
        });
    }
    fn act(&mut self, id: Id, c: &mut Cue) {
        if id == END {
            self.about = None;
            return;
        }
        if id == END + 1 {
            if let Some(l) = self.about.take() {
                self.end(&l, c);
            }
            return;
        }
        let Some(l) = self.chosen().cloned() else {
            return;
        };
        match id - DO {
            0 => self.close(&l, c),
            1 => self.sure(l, c),
            2 => self.modesty(&l, c),
            3 => {
                if let Some(dir) = Path::new(&l.sum.path).parent().filter(|d| d.is_dir()) {
                    files::launch("files", dir);
                }
            }
            4 => {
                clip::put(
                    &l.one
                        .map_or(l.app, |o| format!("{} {} {}", o.name, o.id, o.path)),
                );
                c.say("Đã chép");
            }
            _ => {}
        }
    }
    fn columns(&self) -> [(By, &'static str, f32); 5] {
        [
            (By::Net, "Mạng", 84.),
            (
                By::Disk,
                if self.now.older {
                    "Đọc ghi"
                } else {
                    "Đĩa"
                },
                84.,
            ),
            (By::Gpu, "GPU", 58.),
            (By::Ram, "RAM", 78.),
            (By::Cpu, "CPU", 66.),
        ]
    }
    /// The process of this number, as a line of its own.
    fn line(&self, id: u32) -> Option<Line> {
        let one = self.now.all.iter().find(|o| o.id == id)?;
        Some(Line {
            app: one.app.clone(),
            one: Some(one.clone()),
            sum: one.clone(),
            count: 1,
        })
    }
    /// Which of the pages is seen: apps, processes, what starts, services, who holds.
    fn page(&self) -> usize {
        match () {
            _ if self.boot.is_some() => 2,
            _ if self.serve.is_some() => 3,
            _ if self.hold.is_some() => 4,
            _ => self.each as usize,
        }
    }
    fn turn(&mut self, page: usize, p: &Pen, c: &mut Cue) {
        (self.boot, self.serve, self.hold) = (None, None, None);
        match page {
            2 => self.boot = Some(if self.demo { sample() } else { startup::list() }),
            3 => {
                let mut page = serve::Page::new(c.window, self.demo);
                self.find = Field::default();
                page.seek("");
                self.serve = Some(page);
            }
            4 => self.hold = Some(hold::Page::default()),
            _ => {
                self.each = page == 1;
                self.arrange();
            }
        }
        self.list.jump(0.);
        c.veil([0., HEAD, p.size[0], p.size[1] - HEAD]);
    }
    /// Who holds these?
    fn ask(&mut self, what: Vec<PathBuf>, p: &Pen, c: &mut Cue) {
        if what.is_empty() {
            return;
        }
        if self.hold.is_none() {
            self.turn(4, p, c);
        }
        if let Some(page) = &mut self.hold {
            page.ask(what, c.window);
        }
    }
    /// Asks before it ends something for good.
    fn sure(&mut self, l: Line, c: &mut Cue) {
        let words = if l.app == "Windows" || l.app == "Defender" {
            "Đây là một phần của Windows. Dừng nó có thể làm máy mất tiếng, mất mạng hoặc phải khởi động lại."
        } else {
            "Những gì chưa lưu trong ứng dụng này sẽ mất."
        };
        let name = l.one.as_ref().map_or(l.app.clone(), |o| o.name.clone());
        self.about = Some(l);
        let title = format!("{} {name}?", crate::words::say("Buộc dừng"));
        c.ask(
            &crate::words::name(&title),
            words,
            vec![
                item(END, "", "Thôi", ""),
                item(END + 1, "", "Buộc dừng", ""),
            ],
        );
    }
    fn wish(&mut self, w: hold::Wish, p: &Pen, c: &mut Cue) {
        use hold::Wish::*;
        match w {
            Close(who) => {
                if let Some(l) = self.line(who.0) {
                    self.close(&l, c);
                }
            }
            End(who) => {
                if let Some(l) = self.line(who.0) {
                    self.sure(l, c);
                }
            }
            Folder(dir) => files::launch("files", &dir),
            Pick(folder) => {
                let what = files::pick(folder, c.window);
                self.ask(what, p, c);
            }
        }
    }
}
/// What was named besides the first one.
fn more() -> impl Iterator<Item = PathBuf> {
    std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .skip(2)
        .map(PathBuf::from)
}
impl App for Tasks {
    fn name(&self) -> String {
        "Máy".into()
    }
    fn size(&self) -> [i32; 2] {
        [980, 720]
    }
    fn thick(&self) -> f32 {
        0.65 + self.now.cpu as f32 / 70.
    }
    fn start(&mut self, c: &mut Cue) {
        if self.demo {
            demo(self);
            self.arrange();
        } else {
            self.art = Some(Art::new(c.window));
            let window = c.window.0;
            self.hear = Some(aside(c.window, move |tell| watch(HWND(window), tell)));
        }
        let asked = std::mem::take(&mut self.asked);
        if !asked.is_empty() {
            let mut page = hold::Page::default();
            page.ask(asked, c.window);
            self.hold = Some(page);
        }
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        p.icon("\u{e9d9}", [16., 12., 24., 24.], 17., LOUD);
        p.text(
            "Máy",
            [48., 12., 80., 24.],
            Face::Bold,
            14.,
            LOUD,
            Side::Left,
        );
        let here = self.page();
        // Where there is little room the signs alone stay.
        let narrow = w < 860.;
        let mut x = 48. + p.width(&crate::words::say("Máy"), Face::Bold, 14.).ceil() + 18.;
        for (i, (glyph, name)) in [
            ("\u{ecaa}", "Ứng dụng"),
            ("\u{e9f5}", "Tiến trình"),
            ("\u{e7e8}", "Khởi động"),
            ("\u{e912}", "Dịch vụ"),
            ("\u{e72e}", "Đang giữ"),
        ]
        .into_iter()
        .enumerate()
        {
            let id = TAB + i as u64;
            if narrow {
                p.button(id, [x, 7., 32., 32.], glyph, name, i == here);
                x += 36.;
            } else {
                let wide = p.fits("", name);
                p.pill(id, [x, 8., wide, 30.], "", name, i == here);
                x += wide + 6.;
            }
        }
        match here {
            2 => return self.boots(p, c),
            4 => {
                let all = &self.now.all;
                let face = |who: &hold::Who| {
                    let one = all.iter().find(|o| o.id == who.0);
                    one.map_or_else(
                        || hold::Known {
                            app: who.0.to_string(),
                            ..Default::default()
                        },
                        |o| hold::Known {
                            name: o.name.clone(),
                            app: o.app.clone(),
                            path: o.path.clone(),
                        },
                    )
                };
                if let Some(page) = &mut self.hold {
                    page.draw(p, c, &face, &mut self.art);
                }
                return;
            }
            _ => {}
        }
        let blink = c.blink(self.typed);
        let find = 200f32.min(w - 140. - x).max(40.);
        p.field(
            FIND,
            [w - 130. - find, 7., find, 32.],
            "\u{e721}",
            &self.find,
            if here == 3 {
                "Tìm dịch vụ"
            } else {
                "Tìm ứng dụng"
            },
            blink,
        );
        if let Some(page) = &mut self.serve {
            let all = &self.now.all;
            let weigh = |id| all.iter().find(|o| o.id == id).map_or(0, |o| o.memory);
            return page.draw(p, c, &weigh);
        }
        let top = self.cards(p) + 12.;
        let numbers: f32 = self.columns().iter().map(|c| c.2).sum();
        let mut x = w - 26.;
        for (by, name, wide) in self.columns() {
            x -= wide;
            let id = SORT + by as u64;
            let on = self.by.0 == by;
            let a = if on || p.hot == Some(id) { LOUD } else { CALM };
            p.text(
                name,
                [x, top, wide - 6., 22.],
                if on { Face::Bold } else { Face::Text },
                12.,
                a,
                Side::Right,
            );
            p.spot(id, [x, top, wide, 24.], Kind::Button, name);
        }
        let on = self.by.0 == By::Name;
        p.text(
            "Tên",
            [58., top, 100., 22.],
            if on { Face::Bold } else { Face::Text },
            12.,
            if on { LOUD } else { CALM },
            Side::Left,
        );
        p.spot(SORT, [58., top, 100., 24.], Kind::Button, "Tên");
        self.space = [12., top + 26., w - 18., h - top - 36.];
        let [sx, sy, sw, sh] = self.space;
        c.moving |= self
            .list
            .step(self.lines.len() as f32 * LINE + 6., sh, c.dt);
        p.spot(3, self.space, Kind::Ground, "");
        p.clip(self.space);
        let all = self.now.ram.1.max(1) as f32;
        for n in self.list.rows(LINE, self.lines.len()) {
            let l = self.lines[n].clone();
            let y = sy + n as f32 * LINE - self.list.at;
            let at = [sx, y, sw - 10., LINE];
            let id = ROW + n as u64;
            let mine = self
                .lead
                .as_ref()
                .is_some_and(|(a, i)| *a == l.app && *i == l.one.as_ref().map_or(0, |o| o.id));
            if mine || p.hot == Some(id) || p.hot == Some(FOLD + n as u64) {
                p.plate(
                    [at[0], y + 1., at[2], LINE - 2.],
                    10.,
                    if mine { 0.13 } else { 0.05 },
                );
            }
            // Weight is seen as a mist behind the line.
            let heavy = (l.sum.memory as f32 / all * 4.).min(1.);
            p.fill([at[0], y + 1., at[2] * heavy, LINE - 2.], 10., 1., 0.035);
            let child = l.one.is_some() && !self.each;
            let left = at[0] + if child { 38. } else { 12. };
            let mut drawn = false;
            if let Some(art) = &mut self.art
                && !l.sum.path.is_empty()
                && let Some(pic) = art.get(Path::new(&l.sum.path), (20. * p.scale) as u32)
            {
                p.image(pic, [left, y + 8., 20., 20.], 0., 1.);
                drawn = true;
            }
            if !drawn {
                p.icon("\u{ecaa}", [left, y, 20., LINE], 14., 0.6);
            }
            let name = l.one.as_ref().map_or(&l.app, |o| &o.name);
            let modest = self.members_modest(&l);
            let mut words = name.clone();
            if l.count > 1 {
                words = format!("{name}  {}", l.count);
            }
            p.raw(
                &words,
                [
                    left + 32.,
                    y,
                    (w - 26. - numbers - left - 60.).max(60.),
                    LINE,
                ],
                Face::Text,
                13.,
                if child { 0.8 } else { LOUD },
                Side::Left,
            );
            if modest {
                p.icon(
                    "\u{ec0a}",
                    [w - 26. - numbers - 22., y, 18., LINE],
                    12.,
                    0.7,
                );
            }
            let some = |n: u64| match n {
                0..=1000 => String::new(),
                n => format!("{}/s", vitals::bytes(n)),
            };
            let mut x = w - 26.;
            for (by, _, wide) in self.columns() {
                x -= wide;
                let (v, hot) = match by {
                    By::Net => match l.sum.net {
                        Some(n) => (some(n), n as f32 / 5e6),
                        // It has not been told, and that is not the same as nothing.
                        None => {
                            p.icon("\u{e72e}", [x + wide - 20., y, 14., LINE], 10., 0.45);
                            continue;
                        }
                    },
                    By::Disk => (some(l.sum.disk), l.sum.disk as f32 / 5e7),
                    By::Gpu => (
                        if l.sum.gpu >= 0.1 {
                            format!("{:.0}%", l.sum.gpu)
                        } else {
                            String::new()
                        },
                        l.sum.gpu / 40.,
                    ),
                    By::Ram => (vitals::bytes(l.sum.memory), heavy),
                    _ => (
                        if l.sum.cpu >= 0.05 {
                            format!("{:.1}%", l.sum.cpu).replace('.', ",")
                        } else {
                            String::new()
                        },
                        l.sum.cpu / 15.,
                    ),
                };
                p.text(
                    &v,
                    [x, y, wide - 6., LINE],
                    Face::Text,
                    12.,
                    0.62 + hot.min(1.) * 0.36,
                    Side::Right,
                );
            }
            p.spot(id, at, Kind::Row, &crate::words::name(name));
            if l.one.is_none() && l.count > 1 {
                let open = self.open.contains(&l.app);
                let place = [w - 26. - numbers - 48., y + 5., 26., 26.];
                p.icon(if open { "\u{e70e}" } else { "\u{e70d}" }, place, 9., 0.6);
                p.spot(
                    FOLD + n as u64,
                    place,
                    Kind::Button,
                    if open {
                        "Thu lại"
                    } else {
                        "Xem từng tiến trình"
                    },
                );
            }
        }
        p.unclip();
        self.list.bar(p, BAR, [sx + sw - 10., sy, 10., sh]);
        if self.lines.is_empty() && !self.find.text.is_empty() {
            p.text(
                "Không có ứng dụng nào như vậy",
                self.space,
                Face::Text,
                14.,
                CALM,
                Side::Middle,
            );
        }
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        if let Some(page) = &mut self.serve
            && let Some(wish) = page.on(&e, self.demo, c)
        {
            match wish {
                Some(serve::Wish::Folder(dir)) => files::launch("files", &dir),
                Some(serve::Wish::Process(id)) => {
                    self.find = Field::default();
                    self.turn(1, p, c);
                    if let Some(n) = self
                        .lines
                        .iter()
                        .position(|l| l.one.as_ref().is_some_and(|o| o.id == id))
                    {
                        self.lead = Some((self.lines[n].app.clone(), id));
                        self.list.all = self.lines.len() as f32 * LINE;
                        self.list.show(n as f32 * LINE, LINE);
                    }
                }
                None => {}
            }
            return true;
        }
        if let Some(page) = &mut self.hold
            && let Some(wish) = page.on(&e, c)
        {
            if let Some(w) = wish {
                self.wish(w, p, c);
            }
            return true;
        }
        // The lines of the lists are not there on the other pages.
        let away = self.page() > 1;
        match e {
            Event::Wake => {
                let mut last = None;
                while let Some(l) = self.hear.as_ref().and_then(|r| r.try_recv().ok()) {
                    last = Some(l);
                }
                if let Some(l) = last {
                    // These have no whole. What passes now is drawn against a scale that grows by tens.
                    let tens = |n: u64| ((n as f32 / 1024.).max(1.).log10() / 6.).clamp(0., 1.);
                    let new = [
                        l.cpu as f32 / 100.,
                        l.ram.0 as f32 / l.ram.1.max(1) as f32,
                        l.gpu as f32 / 100.,
                        tens(l.flows[2]),
                        tens(l.flows[0] + l.flows[1]),
                    ];
                    for (run, v) in self.runs.iter_mut().zip(new) {
                        run.push(v);
                        if run.len() > SPAN {
                            run.remove(0);
                        }
                    }
                    self.now = l;
                    // Nothing changes its place under a hand that is about to press.
                    let still =
                        p.hand.is_some_and(|at| inside(self.space, at)) && !self.lines.is_empty();
                    if still {
                        self.refresh();
                    } else {
                        self.arrange();
                    }
                }
                if let Some(a) = &mut self.art {
                    a.collect();
                }
                if let Some(page) = &mut self.serve {
                    page.hear(c);
                }
                if let Some(page) = &mut self.hold {
                    let all = &self.now.all;
                    let last = all.iter().map(|o| o.born).max().unwrap_or(0);
                    // One that is younger than the last look is not missed.
                    page.hear(&|w| w.1 > last || all.iter().any(|o| (o.id, o.born) == *w));
                }
            }
            Event::Paths { list, .. } => self.ask(list, p, c),
            Event::Key(k) if k.ctrl && k.code == 0x56 && self.hold.is_some() => {
                let named = || {
                    let path = PathBuf::from(clip::text()?.trim().trim_matches('"'));
                    path.exists().then(|| vec![path])
                };
                let what = crate::haul::taken(c.window).map(|t| t.0).or_else(named);
                self.ask(what.unwrap_or_default(), p, c);
            }
            Event::Press { id, at, .. } => match id {
                BAR => self.list.pull(at, self.space, true),
                FIND => p.focus = Some(FIND),
                _ if away => {}
                i if (ROW..FOLD).contains(&i) => {
                    if let Some(l) = self.lines.get((i - ROW) as usize) {
                        self.lead = Some((l.app.clone(), l.one.as_ref().map_or(0, |o| o.id)));
                    }
                }
                _ => {}
            },
            Event::Pull { id: BAR, at } => self.list.pull(at, self.space, false),
            Event::Click { id, .. } => match id {
                TAB..=14 => {
                    let to = (id - TAB) as usize;
                    if self.serve.is_some() && to != 3 {
                        self.find = Field::default();
                    }
                    self.turn(to, p, c);
                }
                BACK if !self.demo => {
                    let (_, other) = startup::undo();
                    c.say(if other > 0 {
                        "Có mục đã bị đổi nơi khác nên giữ nguyên"
                    } else {
                        "Đã trả lại như cũ"
                    });
                    self.boot = Some(startup::list());
                }
                i if (BOOT..BOOT + 10_000).contains(&i) => {
                    if let Some(one) = self
                        .boot
                        .as_mut()
                        .and_then(|b| b.get_mut((i - BOOT) as usize))
                    {
                        if let Some(why) = one.fixed {
                            c.say(why);
                        } else if self.demo {
                            one.on = !one.on;
                        } else {
                            // The list stays as it is under the hand. Only the switch moves.
                            match startup::set(one, !one.on) {
                                Ok(()) => one.on = !one.on,
                                Err(why) => c.say(why),
                            }
                        }
                    }
                }
                i if (SORT..SORT + 6).contains(&i) => {
                    let by = [By::Name, By::Cpu, By::Ram, By::Gpu, By::Disk, By::Net]
                        [(i - SORT) as usize];
                    self.by = (by, self.by.0 == by && !self.by.1);
                    self.arrange();
                }
                i if (FOLD..BOOT).contains(&i) => {
                    if let Some(l) = self.lines.get((i - FOLD) as usize) {
                        let app = l.app.clone();
                        if !self.open.remove(&app) {
                            self.open.insert(app);
                        }
                        self.arrange();
                    }
                }
                _ => return false,
            },
            Event::Right { id: Some(i), at } if (ROW..FOLD).contains(&i) => {
                if let Some(l) = self.lines.get((i - ROW) as usize).cloned() {
                    self.lead = Some((l.app.clone(), l.one.as_ref().map_or(0, |o| o.id)));
                    let mut calm = item(
                        DO + 2,
                        "\u{ec0a}",
                        if self.members_modest(&l) {
                            "Chạy như thường"
                        } else {
                            "Chạy nhẹ lại"
                        },
                        "",
                    );
                    calm.on = !l.sum.game;
                    let mut place = item(DO + 3, "\u{e838}", "Mở chỗ chứa", "");
                    place.on = !l.sum.path.is_empty();
                    c.menu(
                        at,
                        vec![
                            item(DO, "\u{e8bb}", "Đóng", ""),
                            item(DO + 1, "\u{e74d}", "Buộc dừng…", "Del"),
                            calm,
                            place,
                            item(DO + 4, "\u{e8c8}", "Chép tên", "Ctrl C"),
                        ],
                    );
                }
            }
            Event::Chosen(id) => self.act(id, c),
            Event::Wheel { by, .. } => self.list.by(-by * LINE * 3.),
            Event::Type(_) if away && self.serve.is_none() => {}
            Event::Type(ch) => {
                self.typed = Instant::now();
                p.focus = Some(FIND);
                self.find.put(&ch.to_string());
                self.sift();
            }
            Event::Key(_) if away && self.serve.is_none() => return false,
            Event::Key(k) => {
                self.typed = Instant::now();
                if p.focus == Some(FIND)
                    && !matches!(k.code, 0x26 | 0x28 | 0x1b | 0x09 | 0x0d | 0x2e)
                    && self.find.key(&k)
                {
                    self.sift();
                    return true;
                }
                if away && !(k.code == 0x1b && !self.find.text.is_empty()) {
                    return false;
                }
                let here = self.chosen().and_then(|l| {
                    let id = l.one.as_ref().map_or(0, |o| o.id);
                    self.lines
                        .iter()
                        .position(|x| x.app == l.app && x.one.as_ref().map_or(0, |o| o.id) == id)
                });
                match k.code {
                    0x26 | 0x28 if !self.lines.is_empty() => {
                        let n = match (here, k.code) {
                            (None, _) => 0,
                            (Some(n), 0x26) => n.saturating_sub(1),
                            (Some(n), _) => (n + 1).min(self.lines.len() - 1),
                        };
                        let l = &self.lines[n];
                        self.lead = Some((l.app.clone(), l.one.as_ref().map_or(0, |o| o.id)));
                        self.list.show(n as f32 * LINE, LINE);
                    }
                    0x0d if p.focus.is_none_or(|f| f == FIND) => {
                        if let Some(l) = self.chosen().filter(|l| l.count > 1) {
                            let app = l.app.clone();
                            if !self.open.remove(&app) {
                                self.open.insert(app);
                            }
                            self.arrange();
                        }
                    }
                    0x2e => self.act(DO + 1, c),
                    0x43 if k.ctrl => self.act(DO + 4, c),
                    0x46 if k.ctrl => p.focus = Some(FIND),
                    0x1b if !self.find.text.is_empty() => {
                        self.find = Field::default();
                        p.focus = None;
                        self.sift();
                    }
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }
}
impl Tasks {
    /// What starts along with Windows, and what each of it weighs right now.
    fn boots(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        let Some(all) = &self.boot else { return };
        let on = all.iter().filter(|i| i.on).count();
        let words = format!("{on} ứng dụng tự chạy khi mở máy");
        p.text(
            &words,
            [20., HEAD + 10., w - 120., 30.],
            Face::Bold,
            20.,
            LOUD,
            Side::Left,
        );
        let words =
            "Tắt ở đây thì lần mở máy sau ứng dụng không tự chạy nữa. Ứng dụng vẫn còn nguyên.";
        p.text(
            words,
            [20., HEAD + 40., w - 120., 22.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
        if self.demo || startup::changes() > 0 {
            p.button(
                BACK,
                [w - 54., HEAD + 14., 34., 34.],
                "\u{e7a7}",
                "Trả tất cả lại như cũ",
                false,
            );
        }
        self.space = [12., HEAD + 76., w - 18., h - HEAD - 86.];
        let [sx, sy, sw, sh] = self.space;
        let high = 46.;
        c.moving |= self.list.step(all.len() as f32 * high + 6., sh, c.dt);
        p.clip(self.space);
        for n in self.list.rows(high, all.len()) {
            let one = &all[n];
            let y = sy + n as f32 * high - self.list.at;
            let at = [sx, y, sw - 10., high];
            let id = BOOT + n as u64;
            if p.hot == Some(id) {
                p.plate([at[0], y + 1., at[2], high - 2.], 12., 0.05);
            }
            let a = if one.on { LOUD } else { 0.55 };
            p.icon("\u{ecaa}", [sx + 12., y, 20., high], 15., a * 0.7);
            let name = crate::words::name(&one.name);
            let long = p.width(&name, Face::Text, 13.).min(sw * 0.5);
            p.raw(
                &name,
                [sx + 46., y, long + 4., high],
                Face::Text,
                13.,
                a,
                Side::Left,
            );
            let why = one
                .fixed
                .or(one.gone.then_some("Tệp không còn trên máy"))
                .unwrap_or("");
            p.text(
                why,
                [sx + 62. + long, y, (sw - long - 260.).max(0.), high],
                Face::Text,
                12.,
                CALM,
                Side::Left,
            );
            let heavy: u64 = self
                .now
                .all
                .iter()
                .filter(|o| o.app == one.app)
                .map(|o| o.memory)
                .sum();
            if heavy > 0 {
                p.text(
                    &vitals::bytes(heavy),
                    [sx + sw - 190., y, 100., high],
                    Face::Text,
                    12.,
                    CALM,
                    Side::Right,
                );
            }
            let k = [sx + sw - 72., y + high * 0.5 - 10., 38., 20.];
            let dim = if one.fixed.is_some() { 0.35 } else { 1. };
            p.fill(k, 10., 1., if one.on { 0.88 * dim } else { 0.12 * dim });
            p.dot(
                [k[0] + if one.on { 28. } else { 10. }, k[1] + 10.],
                7.,
                if one.on { 0.06 } else { 1. },
                if one.on { 1. } else { 0.7 * dim },
            );
            p.spot(id, at, Kind::Choice(one.on), &name);
        }
        p.unclip();
        self.list.bar(p, BAR, [sx + sw - 10., sy, 10., sh]);
        if all.is_empty() {
            p.text(
                "Không có gì tự chạy khi mở máy",
                self.space,
                Face::Text,
                14.,
                CALM,
                Side::Middle,
            );
        }
    }
    /// The words that are looked for have changed.
    fn sift(&mut self) {
        match &mut self.serve {
            Some(page) => page.seek(&self.find.text),
            None => self.arrange(),
        }
    }
    fn members_modest(&self, l: &Line) -> bool {
        !self.modest.is_empty()
            && self
                .members(l)
                .iter()
                .any(|o| self.modest.contains(&(o.id, o.born)))
    }
    /// New numbers in the lines as they stand.
    fn refresh(&mut self) {
        let old: Vec<(String, u32)> = self
            .lines
            .iter()
            .map(|l| (l.app.clone(), l.one.as_ref().map_or(0, |o| o.id)))
            .collect();
        self.arrange();
        let place = |l: &Line| {
            old.iter()
                .position(|o| o.0 == l.app && o.1 == l.one.as_ref().map_or(0, |o| o.id))
                .unwrap_or(usize::MAX)
        };
        self.lines.sort_by_cached_key(place);
    }
}
fn sample() -> Vec<startup::Item> {
    use startup::Place::*;
    let one = |(name, on, place, fixed, gone): (
        &str,
        bool,
        startup::Place,
        Option<&'static str>,
        bool,
    )| startup::Item {
        place,
        key: name.into(),
        name: name.into(),
        app: name.into(),
        on,
        fixed,
        gone,
        line: String::new(),
    };
    [
        ("Trò chuyện", true, Own, None, false),
        ("Đồng bộ", true, Own, None, false),
        ("Nghe nhạc", true, Own, None, false),
        (
            "Defender",
            true,
            Machine,
            Some("Giữ để bảo vệ máy và game"),
            false,
        ),
        ("Âm thanh", true, Machine, Some("Cần quyền quản trị"), false),
        ("Trình duyệt", false, Own, None, false),
        ("Máy in cũ", false, Own, None, true),
    ]
    .map(one)
    .into()
}
/// Programs that nobody at this machine has to run.
fn demo(t: &mut Tasks) {
    let gb = |n: f64| (n * 1073741824.) as u64;
    let list = [
        ("Trình duyệt", 3.2, 6.1, 4., 14, 310_000, 2_100_000),
        ("Dựng phim", 2.6, 18.4, 31., 3, 88_000_000, 0),
        ("Windows", 1.9, 1.2, 0.6, 92, 400_000, 0),
        ("Trò chuyện", 0.7, 0.4, 0., 6, 0, 12_000),
        ("Soạn mã", 1.4, 2.2, 1.2, 11, 640_000, 0),
        ("Nghe nhạc", 0.31, 0.3, 0., 4, 0, 160_000),
        ("Defender", 0.28, 0.1, 0., 2, 0, 0),
        ("Đồng bộ", 0.19, 0., 0., 2, 0, 38_000),
        ("Aether", 0.03, 0.1, 0.4, 2, 0, 0),
    ];
    let mut id = 100;
    for (app, memory, cpu, gpu, count, disk, net) in list {
        for i in 0..count {
            id += 4;
            let part = if i == 0 {
                0.5
            } else {
                0.5 / (count - 1) as f64
            };
            t.now.all.push(One {
                id,
                born: 1,
                name: format!("{app}.exe"),
                app: app.into(),
                path: String::new(),
                cpu: (cpu * part) as f32,
                gpu: if i == 0 { gpu } else { 0. },
                memory: gb(memory * part),
                disk: if i == 0 { disk } else { 0 },
                net: (app != "Windows" && app != "Defender").then_some(if i == 0 {
                    net
                } else {
                    0
                }),
                game: false,
            });
        }
    }
    t.now.cpu = 29;
    t.now.gpu = 37;
    t.now.ram = (gb(11.2), gb(15.7));
    t.now.flows = [2_400_000, 310_000, 88_000_000];
    t.now.cores = (0..20)
        .map(|i| [62, 40, 18, 9, 33, 71, 12, 5, 26, 8][i % 10] as u8)
        .collect();
    for i in 0..SPAN {
        let x = i as f32;
        let wave = |a: f32, b: f32| (x * a).sin() * 0.5 + (x * b).sin() * 0.5;
        t.runs[0].push(0.28 + 0.14 * wave(0.31, 0.77));
        t.runs[1].push(0.7 + 0.02 * wave(0.07, 0.2));
        t.runs[2].push(0.34 + 0.2 * wave(0.21, 0.5));
        t.runs[3].push(0.52 + 0.3 * wave(0.4, 0.93));
        t.runs[4].push(0.4 + 0.22 * wave(0.27, 0.61));
    }
    t.lead = Some(("Dựng phim".into(), 0));
    if flag("--boot") {
        t.boot = Some(sample());
    }
    if flag("--services") {
        t.serve = Some(serve::Page::new(HWND(0), true));
    }
    if flag("--holds") {
        let of = |app: &str| {
            let one = t.now.all.iter().find(|o| o.app == app);
            one.map_or((0, 0), |o| (o.id, o.born))
        };
        t.hold = Some(hold::Page::sample(
            ["Soạn mã", "Dựng phim", "Trò chuyện"].map(of),
        ));
    }
    if flag("--nobody") {
        t.hold = Some(hold::Page::default());
    }
    if flag("--open") {
        t.open.insert("Dựng phim".into());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_app_is_the_sum_of_its_processes() {
        let mut t = Tasks::new(None, true);
        demo(&mut t);
        t.arrange();
        assert_eq!(t.lines.len(), 9);
        assert!(t.lines[0].app == "Trình duyệt" && t.lines[0].count == 14);
        t.open.insert("Dựng phim".into());
        t.arrange();
        assert_eq!(t.lines.len(), 12);
        t.find = Field::with("dung");
        t.open.clear();
        t.arrange();
        assert_eq!(t.lines.len(), 1, "without marks");
    }
    #[test]
    fn processors_and_processes_are_read() {
        let mut cores = Cores::default();
        cores.read();
        std::thread::sleep(Duration::from_millis(60));
        let n = std::thread::available_parallelism().unwrap().get();
        assert_eq!(cores.read().len(), n);
        let me = std::process::id();
        let mine = || {
            let all = Census::new().each();
            all.into_iter().find(|(p, _, _)| p.id == me).unwrap().0
        };
        let before = mine();
        assert!(before.memory > 0);
        // What goes to the disk is told apart from what is only written somewhere.
        let Some(old) = before.disk else { return };
        let path = std::env::temp_dir().join(format!("aether-disk-{me}"));
        let file = std::fs::File::create(&path).unwrap();
        std::io::Write::write_all(&mut &file, &vec![7; 6 << 20]).unwrap();
        file.sync_all().unwrap();
        drop(file);
        std::fs::remove_file(path).unwrap();
        let new = mine();
        assert!((6 << 20..64 << 20).contains(&(new.disk.unwrap() - old)));
    }
}
