//! How heavy each program is, seen from the dock, and two ways to make it lighter:
//! to blow it away, which asks it to close and remembers how to call it back, and to
//! let what nobody sees make room for the rest. Nothing is ever closed by force.
use super::*;
use crate::ledger::{Body, WINDOWS};
use crate::vitals::Census;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, mpsc};
use windows::Win32::System::Threading::*;
use workspace::desk_store::{Key, reopen::Launch};

/// What the thread that weighs has to know, and what it has found.
#[derive(Default)]
struct Slate {
    /// Hidden programs make room for the others.
    yields: bool,
    /// A game fills the screen, and nobody looks at the dock.
    still: bool,
    loads: HashMap<String, u64>,
    whose: HashMap<u32, String>,
    games: HashSet<String>,
    /// Programs that make room at the moment.
    eased: Vec<String>,
}
pub(super) struct Scales {
    slate: Arc<Mutex<Slate>>,
    // The thread ends with it, and gives back what it has taken.
    stop: Option<mpsc::Sender<()>>,
    work: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Scales {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(work) = self.work.take() {
            let _ = work.join();
        }
    }
}
const PACE: Duration = Duration::from_secs(5);
/// So long nobody has seen any window of a program before it makes room.
const HIDDEN: Duration = Duration::from_secs(60);
/// Bytes a second above which a program has something to do, a download for example.
const WORKS: u64 = 200 << 10;
/// These listen, type or think while nobody looks at them.
const BUSY: [&str; 12] = [
    "aether",
    "defender",
    "chatgpt",
    "claude",
    "codex",
    "cursor",
    "antigravity",
    "unikey",
    "evkey",
    "obs",
    "teams",
    "zoom",
];
fn spared(app: &str) -> bool {
    let app = app.to_lowercase();
    app == WINDOWS.to_lowercase() || BUSY.iter().any(|b| app.starts_with(b))
}
/// Whether any of a window can be seen.
fn seen(h: HWND) -> bool {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let (w, t) = (r.right - r.left, r.bottom - r.top);
        (0..24).any(|i| {
            let at = POINT {
                x: r.left + w * (2 * (i % 6) + 1) / 12,
                y: r.top + t * (2 * (i / 6) + 1) / 8,
            };
            GetAncestor(WindowFromPoint(at), GA_ROOT) == h
        })
    }
}
/// What a process was allowed before, to be put back.
struct Eased {
    id: u32,
    born: u64,
    app: String,
    memory: u32,
}
/// The process, if it is still the same one.
fn open(id: u32, born: u64) -> Option<HANDLE> {
    unsafe {
        let ask = PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION;
        let h = OpenProcess(ask, false, id).ok()?;
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        let same = GetProcessTimes(h, a, b, c, d).is_ok()
            && (a.dwHighDateTime as u64) << 32 | a.dwLowDateTime as u64 == born;
        if !same {
            let _ = CloseHandle(h);
        }
        same.then_some(h)
    }
}
fn priority(h: HANDLE) -> Option<u32> {
    let mut now = MEMORY_PRIORITY_INFORMATION::default();
    let size = size_of_val(&now) as u32;
    let to = std::ptr::from_mut(&mut now).cast();
    unsafe { GetProcessInformation(h, ProcessMemoryPriority, to, size) }.ok()?;
    Some(now.MemoryPriority.0)
}
fn set(h: HANDLE, memory: u32, slow: bool) -> bool {
    let place = MEMORY_PRIORITY_INFORMATION {
        MemoryPriority: MEMORY_PRIORITY(memory),
    };
    // Without a mask Windows decides again by itself, as it did before.
    let power = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if slow {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: if slow {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    unsafe {
        let one = std::ptr::from_ref(&place).cast();
        let two = std::ptr::from_ref(&power).cast();
        SetProcessInformation(h, ProcessMemoryPriority, one, size_of_val(&place) as u32).is_ok()
            && SetProcessInformation(h, ProcessPowerThrottling, two, size_of_val(&power) as u32)
                .is_ok()
    }
}
const LOW: u32 = 2;
/// Asks Windows to run it on the thrifty cores and to take its memory first.
fn ease(b: &Body) -> Option<Eased> {
    let h = open(b.id, b.born)?;
    // Browsers do the same with their own pages. Those are left as they are.
    let memory = priority(h).filter(|m| *m > LOW);
    let done = memory.filter(|_| set(h, LOW, true));
    let _ = unsafe { CloseHandle(h) };
    Some(Eased {
        id: b.id,
        born: b.born,
        app: b.app.clone(),
        memory: done?,
    })
}
impl Drop for Eased {
    fn drop(&mut self) {
        if let Some(h) = open(self.id, self.born) {
            // Whatever has changed it in the meantime knows better.
            if priority(h) == Some(LOW) {
                set(h, self.memory, false);
            }
            let _ = unsafe { CloseHandle(h) };
        }
    }
}
/// The programs that can make room: all their windows have been hidden for long,
/// nothing can be heard of them and they do nothing.
fn hidden(
    since: &mut HashMap<String, Instant>,
    windows: &[(String, bool)],
    busy: &HashSet<String>,
    (now, after): (Instant, Duration),
) -> Vec<String> {
    let mut apps: HashMap<&str, bool> = HashMap::new();
    for (app, seen) in windows {
        *apps.entry(app).or_default() |= *seen;
    }
    let quiet = |app: &str| !busy.contains(app) && !spared(app);
    since.retain(|app, _| apps.get(app.as_str()) == Some(&false) && quiet(app));
    let mut out = vec![];
    for (app, _) in apps.into_iter().filter(|(app, seen)| !seen && quiet(app)) {
        if *since.entry(app.into()).or_insert(now) + after <= now {
            out.push(app.to_owned());
        }
    }
    out
}
impl Scales {
    pub fn start() -> Option<Self> {
        let slate = Arc::new(Mutex::new(Slate::default()));
        let (stop, ended) = mpsc::channel::<()>();
        let own = slate.clone();
        let work = move || {
            use windows::Win32::System::Com::*;
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            // The live test does not wait for a minute.
            let patience = std::env::var("AETHER_HIDDEN_AFTER").ok();
            let patience = patience.and_then(|n| n.parse().ok());
            let patience = patience.map_or(HIDDEN, Duration::from_secs);
            let mut census = Census::new();
            let mut since = HashMap::new();
            let mut moved: HashMap<String, u64> = HashMap::new();
            let mut last = Instant::now();
            let mut eased: Vec<Eased> = vec![];
            loop {
                if own.lock().is_ok_and(|s| s.still) {
                    if ended.recv_timeout(PACE) != Err(mpsc::RecvTimeoutError::Timeout) {
                        break;
                    }
                    continue;
                }
                let all = census.read(&HashMap::new());
                let whose: HashMap<u32, String> =
                    all.bodies.iter().map(|b| (b.id, b.app.clone())).collect();
                let yields = own.lock().is_ok_and(|s| s.yields);
                if yields {
                    let now = Instant::now();
                    let gone = now.duration_since(last).as_secs().max(1);
                    last = now;
                    let mut flow: HashMap<String, u64> = HashMap::new();
                    for b in &all.bodies {
                        *flow.entry(b.app.clone()).or_default() += b.moved;
                    }
                    let mut busy: HashSet<String> = flow
                        .iter()
                        .filter(|(app, n)| {
                            let old = moved.get(*app).copied().unwrap_or(**n);
                            n.saturating_sub(old) / gone > WORKS
                        })
                        .map(|(app, _)| app.clone())
                        .collect();
                    moved = flow;
                    busy.extend(
                        all.bodies
                            .iter()
                            .filter(|b| b.spared)
                            .map(|b| b.app.clone()),
                    );
                    let heard = controls::audible();
                    // Without an answer everything counts as heard.
                    let deaf = heard.is_none();
                    let heard = heard.unwrap_or_default();
                    busy.extend(heard.iter().filter_map(|id| whose.get(id).cloned()));
                    let windows: Vec<_> = crate::actions::windows_now()
                        .into_iter()
                        .filter_map(|e| {
                            let Action::Window(h) = e.action else {
                                return None;
                            };
                            let o = arrange::Owner::inspect(h)?;
                            Some((whose.get(&o.pid)?.clone(), seen(h)))
                        })
                        .collect();
                    let list = match deaf {
                        true => vec![],
                        false => hidden(&mut since, &windows, &busy, (now, patience)),
                    };
                    eased.retain(|e| list.contains(&e.app) && whose.get(&e.id) == Some(&e.app));
                    for b in all.bodies.iter().filter(|b| list.contains(&b.app)) {
                        if !eased.iter().any(|e| (e.id, e.born) == (b.id, b.born)) {
                            eased.extend(ease(b));
                        }
                    }
                } else {
                    eased.clear();
                    since.clear();
                }
                if let Ok(mut s) = own.lock() {
                    s.loads = all
                        .apps
                        .iter()
                        .map(|a| (a.name.clone(), a.memory))
                        .collect();
                    s.whose = whose;
                    let games = all.bodies.iter().filter(|b| b.spared);
                    s.games = games.map(|b| b.app.clone()).collect();
                    s.eased = eased.iter().map(|e| e.app.clone()).collect();
                    s.eased.sort();
                    s.eased.dedup();
                }
                // Programs that are shown again should not wait for five seconds.
                let pace = if eased.is_empty() { PACE } else { PACE / 5 };
                if ended.recv_timeout(pace) != Err(mpsc::RecvTimeoutError::Timeout) {
                    break;
                }
            }
            drop(eased);
            if com {
                unsafe { CoUninitialize() };
            }
        };
        let name = std::thread::Builder::new().name("Scales".into());
        let work = name.spawn(work).ok()?;
        Some(Self {
            slate,
            stop: Some(stop),
            work: Some(work),
        })
    }
    pub fn wish(&self, still: bool, yields: bool) {
        if let Ok(mut s) = self.slate.lock() {
            (s.still, s.yields) = (still, yields);
        }
    }
    /// The program of a process and its memory.
    pub fn of(&self, pid: u32) -> Option<(String, u64)> {
        let s = self.slate.lock().ok()?;
        let app = s.whose.get(&pid)?;
        Some((app.clone(), s.loads.get(app).copied().unwrap_or(0)))
    }
    pub fn load(&self, app: &str) -> u64 {
        let s = self.slate.lock();
        s.map_or(0, |s| s.loads.get(app).copied().unwrap_or(0))
    }
    fn game(&self, app: &str) -> bool {
        self.slate.lock().is_ok_and(|s| s.games.contains(app))
    }
    pub fn eased(&self) -> Vec<String> {
        self.slate.lock().map_or(vec![], |s| s.eased.clone())
    }
}
/// How dense the smoke around an icon is, from 0 to 1. Light programs have none,
/// so that a heavy one is seen at once.
pub(super) fn heft(memory: u64) -> f32 {
    let mb = (memory >> 20) as f32;
    ((mb - 250.) / 1750.).clamp(0., 1.).powf(0.6)
}

/// A program that has been blown away.
pub(super) struct Blown {
    pub app: String,
    /// What it has weighed.
    pub memory: u64,
    launch: Launch,
    windows: Vec<HWND>,
    since: Instant,
    pub state: Fate,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fate {
    /// It has been asked, and has not answered yet.
    Asked,
    Gone,
    /// Its windows are closed, and it goes on without them.
    Lurks,
}
/// Windows of the same program, which go together.
fn windows_of(app: &str, scales: &Scales) -> Vec<arrange::Owner> {
    crate::actions::windows_now()
        .into_iter()
        .filter_map(|e| match e.action {
            Action::Window(h) => arrange::Owner::inspect(h),
            _ => None,
        })
        .filter(|o| scales.of(o.pid).is_some_and(|(a, _)| a == app))
        .filter(|o| crate::desktop::allowed(o.hwnd))
        .collect()
}
/// These bring back what was open last, which is one window.
fn browser(exe: &str) -> bool {
    let name = std::path::Path::new(exe).file_stem();
    let name = name.map(|n| n.to_string_lossy().to_lowercase());
    name.is_some_and(|n| {
        ["chrome", "msedge", "brave", "vivaldi", "opera", "firefox"].contains(&n.as_str())
    })
}
/// They end what runs in them without a question.
const TERMINALS: [&str; 7] = [
    "windowsterminal",
    "cmd",
    "powershell",
    "pwsh",
    "conhost",
    "openconsole",
    "wezterm-gui",
];
impl State {
    pub(super) fn heft(&self, o: &arrange::Owner) -> f32 {
        let found = self.scales.as_ref().and_then(|s| s.of(o.pid));
        found.map_or(0., |(_, memory)| heft(memory))
    }
    /// Whether it is known whose window this is, so that it can be blown away.
    pub(super) fn weighs(&self, o: &arrange::Owner) -> bool {
        let found = self.scales.as_ref().and_then(|s| s.of(o.pid));
        found.is_some_and(|(app, _)| app != WINDOWS && app != "Aether")
    }
    pub(super) fn blow_window(&mut self, o: &arrange::Owner) -> bool {
        match self.scales.as_ref().and_then(|s| s.of(o.pid)) {
            Some((app, _)) if self.weighs(o) => self.blow(&app),
            _ => {
                self.notice("Chưa nhận ra ứng dụng này");
                false
            }
        }
    }
    /// Whether this window can be closed and comes back as good as it was. A terminal
    /// may be at work, a game and a browser are more than their window.
    pub(super) fn parts(&self, o: &arrange::Owner) -> bool {
        let exe = controls::process_name(o.pid).unwrap_or_default();
        let game = |s: &Scales| s.of(o.pid).is_some_and(|(app, _)| s.game(&app));
        !exe.is_empty()
            && !TERMINALS.contains(&exe.to_lowercase().as_str())
            && !browser(&exe)
            && !self.scales.as_ref().is_some_and(game)
            && self.owners.iter().filter(|a| a.pid == o.pid).count() == 1
    }
    /// Those of them that are only smoke in the air: their picture stays private.
    pub(super) fn plays(&self, o: &arrange::Owner) -> bool {
        let scales = self.scales.as_ref();
        scales.is_some_and(|s| s.of(o.pid).is_some_and(|(app, _)| s.game(&app)))
    }
    pub(super) fn eased(&self) -> Vec<String> {
        self.scales.as_ref().map_or(vec![], |s| s.eased())
    }
    pub(super) fn away(&self) -> Vec<(String, u64, bool)> {
        let row = |b: &Blown| (b.app.clone(), b.memory, b.state == Fate::Lurks);
        self.blown.iter().map(row).collect()
    }
    /// Names of programs that have a window, which can be blown away.
    pub(super) fn light(&self) -> Vec<String> {
        let Some(scales) = &self.scales else {
            return vec![];
        };
        let mut out: Vec<String> = crate::actions::windows_now()
            .into_iter()
            .filter_map(|e| match e.action {
                Action::Window(h) => scales.of(arrange::Owner::inspect(h)?.pid),
                _ => None,
            })
            .map(|(app, _)| app)
            .filter(|app| app != WINDOWS && app != "Aether")
            .collect();
        out.sort();
        out.dedup();
        out
    }
    /// Asks all windows of a program to close, the way its own cross does. It can
    /// still ask what to do with a document, or refuse.
    pub(super) fn blow(&mut self, app: &str) -> bool {
        let done = self.try_blow(app);
        self.notice(done.unwrap_or_else(|e| e));
        done.is_ok()
    }
    fn try_blow(&mut self, app: &str) -> std::result::Result<&'static str, &'static str> {
        let scales = self.scales.as_ref().ok_or("Chưa cân xong")?;
        let list = windows_of(app, scales);
        let what = |o: &arrange::Owner| controls::process_name(o.pid).unwrap_or_default();
        if list
            .iter()
            .any(|o| TERMINALS.contains(&what(o).to_lowercase().as_str()))
        {
            return Err("Cửa sổ lệnh có thể đang làm việc nên giữ");
        }
        if scales.game(app) {
            return Err("Trò chơi thì tự thoát trong game");
        }
        let first = list.first().ok_or("Không có cửa sổ để thổi")?;
        let key = Key::read(*first).ok_or("Không nhận diện được")?;
        if browser(&key.exe) && list.len() > 1 {
            // Only the last one would come back.
            return Err("Trình duyệt có nhiều cửa sổ, chưa thổi");
        }
        // What cannot be called back is not sent away.
        let launch = self.shelf.launch(&key).ok_or("Không mở lại được nên giữ")?;
        let memory = scales.load(app);
        // Into the tile where it can be called back.
        let plain = |o: &arrange::Owner| self.share || self.plays(o);
        surface::fly(ghosts::seen(&list, plain), 23, true);
        for o in &list {
            unsafe {
                let _ = PostMessageW(o.hwnd, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
            }
        }
        self.blown.retain(|b| b.app != app);
        self.blown.push(Blown {
            app: app.into(),
            memory,
            launch,
            windows: list.iter().map(|o| o.hwnd).collect(),
            since: Instant::now(),
            state: Fate::Asked,
        });
        Ok("Đã thổi. Gọi lại ở ô RAM")
    }
    /// Calls a program back that was sent away. If that fails it stays in the list.
    pub(super) fn recall(&mut self, which: impl Fn(&str) -> bool) {
        let Some(i) = self.blown.iter().position(|b| which(&b.app)) else {
            return;
        };
        if self.blown[i].launch.again() {
            self.blown.remove(i);
        } else {
            self.notice("Không mở lại được");
        }
    }
    /// Looks what has become of them. True when something has changed.
    pub(super) fn follow(&mut self, still: bool, yields: bool) -> bool {
        let Some(scales) = &self.scales else {
            return false;
        };
        scales.wish(still, yields);
        let mut word = None;
        let mut changed = false;
        self.blown.retain_mut(|b| {
            let open = b
                .windows
                .iter()
                .any(|h| unsafe { IsWindow(*h).as_bool() && IsWindowVisible(*h).as_bool() });
            let next = match b.state {
                Fate::Asked if open && b.since.elapsed() > Duration::from_secs(20) => {
                    // It asks something, or it stays. That is its answer.
                    word = Some("Ứng dụng muốn ở lại");
                    changed = true;
                    return false;
                }
                Fate::Asked if open => Fate::Asked,
                // The scales need a moment to notice.
                _ if b.since.elapsed() < Duration::from_secs(12) => b.state,
                _ if scales.load(&b.app) > b.memory / 3 => Fate::Lurks,
                _ => Fate::Gone,
            };
            changed |= next != b.state;
            b.state = next;
            true
        });
        if let Some(word) = word {
            self.notice(word);
        }
        changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heavy_programs_have_more_smoke() {
        assert_eq!(heft(120 << 20), 0.);
        assert!(heft(600 << 20) > 0.2 && heft(600 << 20) < heft(1500 << 20));
        assert_eq!(heft(9 << 30), 1.);
    }
    #[test]
    fn only_what_is_hidden_quiet_and_idle_makes_room() {
        let start = Instant::now();
        let late = start + HIDDEN;
        let w = |app: &str, seen| (app.to_owned(), seen);
        let windows = [
            w("Editor", false),
            w("Editor", false),
            w("Browser", false),
            w("Browser", true),
            w("Music", false),
            w("Claude", false),
            w("UniKeyNT", false),
            w(WINDOWS, false),
        ];
        let busy: HashSet<String> = ["Music".to_owned()].into();
        let mut since = HashMap::new();
        assert!(hidden(&mut since, &windows, &busy, (start, HIDDEN)).is_empty());
        assert_eq!(
            hidden(&mut since, &windows, &busy, (late, HIDDEN)),
            ["Editor"]
        );
        // Shown once, it starts from the beginning.
        let shown = [w("Editor", true)];
        assert!(hidden(&mut since, &shown, &busy, (late, HIDDEN)).is_empty());
        assert!(hidden(&mut since, &windows, &busy, (late, HIDDEN)).is_empty());
    }
    #[test]
    fn a_process_gets_back_what_it_had() {
        // A program of this test, which has no window and waits.
        let mut child = std::process::Command::new("ping")
            .args(["-n", "20", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut census = Census::new();
        let all = census.read(&HashMap::new());
        let body = all.bodies.iter().find(|b| b.id == child.id()).unwrap();
        let now = || {
            let h = open(body.id, body.born).unwrap();
            let p = priority(h);
            let _ = unsafe { CloseHandle(h) };
            p
        };
        let before = now();
        let eased = ease(body).unwrap();
        assert_eq!(now(), Some(LOW));
        // It is not done twice, or the first value would be lost.
        assert!(ease(body).is_none());
        drop(eased);
        assert_eq!(now(), before);
        // A number that belongs to somebody else by now.
        assert!(open(body.id, body.born + 1).is_none());
        let _ = child.kill();
        let _ = child.wait();
    }
}
