//! How the machine is doing. A quiet strip asks for two numbers now and then.
//! The panel wants everything once a second, on a thread that lives as long
//! as the panel does.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{FILETIME, HWND},
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Performance::*,
            Power::{CallNtPowerInformation, SYSTEM_BATTERY_STATE, SystemBatteryState},
            SystemInformation::{
                GetSystemTimeAsFileTime, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
            },
            Threading::GetSystemTimes,
        },
        UI::WindowsAndMessaging::GetPropW,
    },
    core::{s, w},
};

/// Points in a graph, one a second.
pub const SPAN: usize = 60;
const TASKS: usize = 5;

pub fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys),
        Err(_) => (0, 1),
    }
}
pub fn part(n: u64, of: u64) -> u8 {
    ((n * 100 + of / 2) / of.max(1)).min(100) as u8
}
/// Busy and whole time of all processors since the last question.
#[derive(Default)]
pub struct Clock([u64; 2]);
impl Clock {
    pub fn read(&mut self) -> u8 {
        let mut t = [FILETIME::default(); 3];
        let [idle, kernel, user] = &mut t;
        if unsafe { GetSystemTimes(Some(idle), Some(kernel), Some(user)) }.is_err() {
            return 0;
        }
        let [idle, kernel, user] =
            t.map(|t| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64);
        // The time of the kernel contains the idle time.
        let now = [kernel + user - idle, kernel + user];
        let old = std::mem::replace(&mut self.0, now);
        if old[1] == 0 {
            return 0;
        }
        part(now[0].saturating_sub(old[0]), now[1].saturating_sub(old[1]))
    }
}
/// Processor and memory in percent, at most every few seconds.
#[derive(Default)]
pub struct Pulse {
    clock: Clock,
    due: Option<Instant>,
    warm: bool,
}
impl Pulse {
    pub fn read(&mut self, now: Instant) -> Option<[u8; 2]> {
        if self.due.is_some_and(|t| now < t) {
            return None;
        }
        let cpu = self.clock.read();
        let warm = std::mem::replace(&mut self.warm, true);
        // The first answer only starts the count.
        self.due = Some(now + Duration::from_millis(if warm { 3000 } else { 400 }));
        let (used, total) = memory();
        Some([cpu, part(used, total)])
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub name: String,
    /// Tenths of a percent of the whole machine.
    pub cpu: u32,
    pub gpu: u32,
    pub memory: u64,
    /// Of how many processes it is made.
    pub count: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// Thousandths of a watt, negative while the battery empties.
    pub power: i32,
    pub minutes: Option<u32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vitals {
    /// Processor, memory, graphics and network, in percent of the graph.
    pub lines: [Vec<u8>; 4],
    pub ram: (u64, u64),
    /// Bytes in a second: received, sent, read and written on disk.
    pub down: u64,
    pub up: u64,
    pub disk: u64,
    pub cell: Option<Cell>,
    pub tasks: Vec<Task>,
    /// Every program, the largest first, and the first weighing of this session.
    pub apps: Vec<Task>,
    pub first: Option<crate::ledger::Weigh>,
    pub kernel: u64,
    pub processes: u32,
    /// This shell: pictures in a second, bytes, tenths of a percent.
    pub own: (u32, u64, u32),
    pub uptime: u64,
    pub ready: bool,
}
impl Vitals {
    pub fn last(&self, i: usize) -> u8 {
        self.lines[i].last().copied().unwrap_or(0)
    }
}
/// "1,2 GB". Three digits at most, as one reads them.
pub fn bytes(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if v < 999.5 || unit == "TB" {
            return if v < 9.95 && unit != "B" && unit != "KB" {
                format!("{v:.1} {unit}").replace('.', ",")
            } else {
                format!("{v:.0} {unit}")
            };
        }
        v /= 1024.;
    }
    unreachable!()
}

/// Everything Windows knows about the programs, in one question.
pub struct Census {
    ask: Option<unsafe extern "system" fn() -> isize>,
    buffer: Vec<u64>,
    old: HashMap<u32, u64>,
    owners: crate::ledger::Owners,
    when: Instant,
}
/// One process, as Windows describes it. Times in 100 ns, memory of its own.
#[derive(Clone, Debug, Default)]
pub struct Proc {
    pub id: u32,
    pub parent: u32,
    pub born: u64,
    pub session: u32,
    pub name: String,
    pub time: u64,
    pub memory: u64,
    /// Bytes read, written and sent since it was born, be it to the disk or not.
    pub moved: u64,
    /// Bytes that went to or came from a drive for it. An older Windows does not say.
    #[allow(dead_code)]
    pub disk: Option<u64>,
}
/// All programs, the largest first, and what belongs to the whole.
#[derive(Default)]
pub struct Crowd {
    pub apps: Vec<Task>,
    pub me: Task,
    pub processes: u32,
    /// When the session of this user has begun, and how many seconds ago.
    pub session: u64,
    pub age: u64,
    pub bodies: Vec<crate::ledger::Body>,
}
impl Census {
    pub fn new() -> Self {
        let ask = unsafe {
            GetModuleHandleW(w!("ntdll.dll"))
                .ok()
                .and_then(|m| GetProcAddress(m, s!("NtQuerySystemInformation")))
        };
        Self {
            ask,
            buffer: vec![0; 64 << 10],
            old: HashMap::new(),
            owners: Default::default(),
            when: Instant::now(),
        }
    }
    fn rows(&mut self) -> Vec<Proc> {
        type Ask = unsafe extern "system" fn(i32, *mut u64, u32, *mut u32) -> i32;
        const TOO_SMALL: i32 = 0xc0000004u32 as i32;
        let Some(ask) = self.ask else { return vec![] };
        let ask: Ask = unsafe { std::mem::transmute(ask) };
        for _ in 0..4 {
            let size = self.buffer.len() * 8;
            let mut need = 0;
            let state = unsafe { ask(5, self.buffer.as_mut_ptr(), size as u32, &mut need) };
            if state == TOO_SMALL {
                let more = (need as usize).max(size) + (64 << 10);
                self.buffer = vec![0; more / 8];
                continue;
            }
            return if state == 0 { self.parse() } else { vec![] };
        }
        vec![]
    }
    fn parse(&self) -> Vec<Proc> {
        let data = unsafe {
            std::slice::from_raw_parts(self.buffer.as_ptr().cast::<u8>(), self.buffer.len() * 8)
        };
        let base = data.as_ptr() as usize;
        let word = |at: usize, n: usize| {
            let mut v = [0; 8];
            if let Some(from) = data.get(at..at + n) {
                v[..n].copy_from_slice(from);
            }
            u64::from_le_bytes(v)
        };
        let mut out = vec![];
        let mut at = 0;
        loop {
            // Offsets of SYSTEM_PROCESS_INFORMATION on a machine of 64 bits.
            let id = word(at + 80, 8) as u32;
            let time = word(at + 40, 8) + word(at + 48, 8);
            let size = word(at + 56, 2) as usize;
            let from = (word(at + 64, 8) as usize).wrapping_sub(base);
            let name = data.get(from..from.wrapping_add(size)).map(|v| {
                let wide: Vec<_> = v
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                String::from_utf16_lossy(&wide)
            });
            // Behind its threads and before its name newer versions of Windows write down
            // more about it, the bytes of the drives first of all.
            let behind = at + 256 + word(at + 4, 4) as usize * 80;
            let told = size > 0 && from >= behind + 48 && from < data.len();
            if id != 0 {
                let name = name.filter(|n| !n.is_empty()).unwrap_or("System".into());
                out.push(Proc {
                    id,
                    parent: word(at + 88, 8) as u32,
                    born: word(at + 32, 8),
                    session: word(at + 100, 4) as u32,
                    name,
                    time,
                    memory: word(at + 8, 8),
                    moved: word(at + 232, 8) + word(at + 240, 8) + word(at + 248, 8),
                    disk: told.then(|| word(behind, 8).wrapping_add(word(behind + 8, 8))),
                });
            }
            let next = word(at, 4) as usize;
            if next == 0 {
                return out;
            }
            at += next;
        }
    }
    /// Every process with the program it belongs to, and whether that is a game.
    #[allow(dead_code)]
    pub fn each(&mut self) -> Vec<(Proc, String, bool)> {
        let rows = self.rows();
        self.owners.learn(&rows);
        let whose = |p: Proc| {
            let (name, game) = (self.owners.of(&p).to_owned(), self.owners.game(&p));
            (p, name, game)
        };
        rows.into_iter().map(whose).collect()
    }
    /// `graphics`: tenths of a percent of each process.
    pub fn read(&mut self, graphics: &HashMap<u32, u32>) -> Crowd {
        let rows = self.rows();
        self.owners.learn(&rows);
        let gone = std::mem::replace(&mut self.when, Instant::now()).elapsed();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as u128;
        let whole = (gone.as_nanos() / 100 * cores).max(1);
        let own = std::process::id();
        let mut out = Crowd {
            processes: rows.len() as u32,
            ..Default::default()
        };
        let mut sums: HashMap<&str, Task> = HashMap::new();
        let mut fresh = HashMap::with_capacity(rows.len());
        for p in &rows {
            let spent = self
                .old
                .get(&p.id)
                .map_or(0, |old| p.time.saturating_sub(*old));
            fresh.insert(p.id, p.time);
            let one = Task {
                name: self.owners.of(p).into(),
                cpu: (spent as u128 * 1000 / whole).min(1000) as u32,
                gpu: graphics.get(&p.id).copied().unwrap_or(0),
                memory: p.memory,
                count: 1,
            };
            if p.id == own {
                // Windows makes this one first of all in every session.
                let first = rows.iter().find(|q| {
                    q.session == p.session && q.name.eq_ignore_ascii_case("winlogon.exe")
                });
                let now = unsafe { GetSystemTimeAsFileTime() };
                let now = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
                out.session = first.unwrap_or(p).born;
                out.age = now.saturating_sub(out.session) / 10_000_000;
                out.me = one.clone();
            }
            out.bodies.push(crate::ledger::Body {
                id: p.id,
                born: p.born,
                app: one.name.clone(),
                moved: p.moved,
                spared: self.owners.game(p),
            });
            let sum = sums.entry(self.owners.of(p)).or_insert_with(|| Task {
                name: one.name.clone(),
                ..Default::default()
            });
            sum.cpu += one.cpu;
            sum.gpu += one.gpu;
            sum.memory += one.memory;
            sum.count += 1;
        }
        self.old = fresh;
        out.apps = sums.into_values().collect();
        out.apps
            .sort_by(|a, b| b.memory.cmp(&a.memory).then(a.name.cmp(&b.name)));
        out
    }
}
/// The ones that do the most.
fn busiest(apps: &[Task]) -> Vec<Task> {
    let mut list = apps.to_vec();
    // A percent weighs as much as half a gigabyte, so that the list has
    // something to say while nothing works.
    let weight = |t: &Task| t.cpu as u64 * 50 + (t.memory >> 20);
    list.sort_by(|a, b| weight(b).cmp(&weight(a)).then(a.name.cmp(&b.name)));
    list.truncate(TASKS);
    list
}

/// The counters behind graphics. To ask the cards themselves takes a question for each
/// process and each engine, hundreds in all, where this is one.
pub struct Counters {
    query: isize,
    id: isize,
}
impl Counters {
    pub fn new() -> Option<Self> {
        let mut query = 0;
        if unsafe { PdhOpenQueryW(None, 0, &mut query) } != 0 {
            return None;
        }
        let mut id = 0;
        let path = w!(r"\GPU Engine(*)\Utilization Percentage");
        unsafe { PdhAddEnglishCounterW(query, path, 0, &mut id) };
        Some(Self { query, id })
    }
    /// Every engine of every process with its value.
    fn list(&self) -> Vec<(String, f64)> {
        const NO_CAP: u32 = 0x8000;
        let format = PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP);
        let (mut size, mut count) = (0, 0);
        if self.id == 0 {
            return vec![];
        }
        unsafe {
            PdhGetFormattedCounterArrayW(self.id, format, &mut size, &mut count, None);
            // Rounded up to whole items, which also aligns it.
            let item = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut data: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> =
                Vec::with_capacity((size as usize).div_ceil(item) + 1);
            let at = data.as_mut_ptr();
            if size == 0
                || PdhGetFormattedCounterArrayW(self.id, format, &mut size, &mut count, Some(at))
                    != 0
            {
                return vec![];
            }
            (0..count as usize)
                .filter_map(|n| {
                    let item = &*at.add(n);
                    let good = item.FmtValue.CStatus <= 1;
                    good.then(|| {
                        let name = item.szName.to_string().unwrap_or_default();
                        (name, item.FmtValue.Anonymous.doubleValue)
                    })
                })
                .collect()
        }
    }
    pub fn read(&self) -> Load {
        unsafe { PdhCollectQueryData(self.query) };
        let mut engines: HashMap<String, f64> = HashMap::new();
        let mut each: HashMap<u32, f64> = HashMap::new();
        for (name, value) in self.list() {
            // pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3D
            let engine = name.split_once("_luid_").map_or("", |n| n.1);
            *engines.entry(engine.into()).or_default() += value;
            let id = name.split('_').nth(1).and_then(|n| n.parse().ok());
            if let Some(id) = id {
                // One program keeps one engine busy at a time, more or less.
                let most = each.entry(id).or_default();
                *most = most.max(value);
            }
        }
        let gpu = engines.into_values().fold(0., f64::max).min(100.);
        Load {
            gpu: gpu.round() as u8,
            each: each
                .into_iter()
                .map(|(id, v)| (id, (v.min(100.) * 10.).round() as u32))
                .collect(),
        }
    }
}
/// Percent of the busiest engine, and tenths of a percent of every process.
#[derive(Default)]
pub struct Load {
    pub gpu: u8,
    pub each: HashMap<u32, u32>,
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
fn cell() -> Option<Cell> {
    let mut b = SYSTEM_BATTERY_STATE::default();
    let size = size_of::<SYSTEM_BATTERY_STATE>() as u32;
    let at = std::ptr::from_mut(&mut b).cast();
    let state = unsafe { CallNtPowerInformation(SystemBatteryState, None, 0, Some(at), size) };
    (state.is_ok() && b.BatteryPresent.0 != 0).then(|| Cell {
        power: b.Rate as i32,
        minutes: (b.EstimatedTime != u32::MAX && b.EstimatedTime > 0)
            .then_some(b.EstimatedTime / 60),
    })
}

/// Measures while it lives.
pub struct Monitor {
    data: Arc<Mutex<Vitals>>,
    _stop: mpsc::Sender<()>,
}
impl Monitor {
    pub fn start(desktop: HWND) -> Self {
        let data = Arc::new(Mutex::new(Vitals::default()));
        let (stop, ended) = mpsc::channel::<()>();
        let (out, window) = (data.clone(), desktop.0);
        let work = move || {
            let mut clock = Clock::default();
            let mut census = Census::new();
            let counters = Counters::new();
            let mut flow = crate::flow::Flow::default();
            let frames = || unsafe { GetPropW(HWND(window), w!("Aether.Vapor.Frames")) }.0;
            let mut seen = (frames(), Instant::now());
            let mut lines: [Vec<u8>; 4] = Default::default();
            let mut net: Vec<u64> = vec![];
            clock.read();
            census.read(&HashMap::new());
            let mut first = None;
            let mut looked = 0;
            if let Some(c) = &counters {
                c.read();
            }
            flow.read();
            let mut wait = Duration::from_millis(350);
            while ended.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
                wait = Duration::from_secs(1);
                let cpu = clock.read();
                let ram = memory();
                let load = counters.as_ref().map(Counters::read).unwrap_or_default();
                let (gpu, [down, up, disk]) = (load.gpu, flow.read());
                let all = census.read(&load.each);
                // It may be written down while somebody looks.
                if first.is_none() && looked % 10 == 0 {
                    let known = crate::ledger::load();
                    first = known.into_iter().rfind(|w| w.session == all.session);
                }
                looked += 1;
                let me = &all.me;
                let now = (frames(), Instant::now());
                let fps = (now.0 - seen.0) as f64 / (now.1 - seen.1).as_secs_f64();
                seen = now;
                net.push(down + up);
                if net.len() > SPAN {
                    net.remove(0);
                }
                // The network has no whole. Its graph is as high as its peak.
                let peak = net.iter().copied().max().unwrap_or(0).max(64 << 10);
                for (line, v) in lines.iter_mut().zip([cpu, part(ram.0, ram.1), gpu]) {
                    line.push(v);
                    if line.len() > SPAN {
                        line.remove(0);
                    }
                }
                lines[3] = net.iter().map(|n| part(*n, peak)).collect();
                let fresh = Vitals {
                    lines: lines.clone(),
                    ram,
                    down,
                    up,
                    disk,
                    cell: cell(),
                    tasks: busiest(&all.apps),
                    kernel: crate::ledger::kernel(),
                    processes: all.processes,
                    first: first.clone(),
                    own: (fps.round().max(0.) as u32, me.memory, me.cpu),
                    apps: all.apps,
                    uptime: unsafe { GetTickCount64() } / 1000,
                    ready: true,
                };
                if let Ok(mut slot) = out.lock() {
                    *slot = fresh;
                }
            }
        };
        let _ = std::thread::Builder::new()
            .name("Vitals".into())
            .spawn(work);
        Self { data, _stop: stop }
    }
    pub fn now(&self) -> Vitals {
        self.data.lock().map(|v| v.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_are_short_enough_to_read() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1300), "1 KB");
        assert_eq!(bytes(5 << 20), "5,0 MB");
        assert_eq!(bytes(1000 << 20), "1,0 GB");
        assert_eq!(bytes(63 << 30), "63 GB");
        assert_eq!((part(1, 3), part(5, 0), part(9, 3)), (33, 100, 100));
    }
    #[test]
    fn the_machine_answers() {
        let mut c = Census::new();
        c.read(&HashMap::new());
        let end = Instant::now() + Duration::from_millis(120);
        let mut n = 0u64;
        while Instant::now() < end {
            n = n.wrapping_mul(31).wrapping_add(7);
        }
        std::hint::black_box(n);
        let all = c.read(&HashMap::new());
        let (tasks, me) = (busiest(&all.apps), all.me);
        assert!(tasks.len() == TASKS && tasks.iter().all(|t| t.cpu <= 1000));
        // This test keeps one core busy and owns some memory.
        assert!(me.cpu > 0 && me.memory > 100_000, "{me:?}");
        let (used, total) = memory();
        assert!(used > 0 && used < total);
        if let Some(c) = Counters::new() {
            c.read();
            std::thread::sleep(Duration::from_millis(120));
            assert!(c.read().gpu <= 100);
        }
    }
}
