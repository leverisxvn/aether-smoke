//! Whose memory it is. Programs are made of many processes, so that a list of those
//! says little. Here they are put together: what a program has started belongs to
//! it. Once after signing in all of it is weighed and written down, which every
//! later weighing is compared with. The file stays on this machine.
use crate::vitals::{Census, Clock, Counters, Proc, Task, memory};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION},
            Threading::*,
        },
    },
    core::PWSTR,
};

pub const WINDOWS: &str = "Windows";
/// Helpers that work for whoever has started them.
const HELPERS: [&str; 13] = [
    "msedgewebview2",
    "conhost",
    "openconsole",
    "cmd",
    "powershell",
    "pwsh",
    "bash",
    "sh",
    "git",
    "node",
    "python",
    "dotnet",
    "crashpad_handler",
];
/// Parts of Windows that keep their place to themselves.
const PROTECTED: [&str; 9] = [
    "system",
    "registry",
    "secure system",
    "csrss",
    "smss",
    "wininit",
    "services",
    "lsaiso",
    "vmmemcws",
];
const GUARDS: [&str; 5] = [
    "msmpeng",
    "nissrv",
    "mpdefendercoreservice",
    "securityhealthservice",
    "securityhealthsystray",
];
fn stem(name: &str) -> &str {
    let cut = name.len().saturating_sub(4);
    match name.get(cut..) {
        Some(end) if end.eq_ignore_ascii_case(".exe") => &name[..cut],
        _ => name,
    }
}
/// The program that a file belongs to, as people call it.
pub fn owner(path: &str, name: &str) -> String {
    let small = stem(name).to_lowercase();
    if GUARDS.contains(&small.as_str()) {
        return "Defender".into();
    }
    if small == "memory compression" {
        return "RAM nén".into();
    }
    let parts: Vec<&str> = path.split('\\').filter(|p| !p.is_empty()).collect();
    let find = |name: &str| parts.iter().position(|p| p.eq_ignore_ascii_case(name));
    // A folder, not the program itself.
    let folder = |i: usize| parts.get(i).filter(|_| i + 1 < parts.len()).copied();
    if small.starts_with("aether") {
        return "Aether".into();
    }
    if PROTECTED.contains(&small.as_str()) {
        return WINDOWS.into();
    }
    if let Some(pack) = find("WindowsApps").and_then(|i| folder(i + 1)) {
        // Publisher.Name_1.2.3.4_x64__key
        let whole = pack.split('_').next().unwrap_or(pack);
        let name = whole.rsplit('.').next().unwrap_or(whole);
        return if whole.starts_with("MicrosoftWindows.") {
            WINDOWS.into()
        } else {
            name.into()
        };
    }
    if find("Windows").is_some_and(|i| i <= 1) {
        return WINDOWS.into();
    }
    let from = find("Program Files")
        .or(find("Program Files (x86)"))
        .or(find("ProgramData"))
        .or(find("Programs"))
        .or(find("Roaming"))
        .or(find("Local"));
    if let Some(i) = from
        && let Some(first) = folder(i + 1)
    {
        const MAKERS: [&str; 6] = [
            "Google",
            "Microsoft",
            "Common Files",
            "JetBrains",
            "BraveSoftware",
            "Mozilla",
        ];
        let maker = MAKERS.iter().any(|m| m.eq_ignore_ascii_case(first));
        let name = folder(i + 2).filter(|_| maker).unwrap_or(first);
        // Some keep what they write apart from what they are.
        let name = name.strip_suffix("-Data").unwrap_or(name);
        return name.strip_suffix(" Corporation").unwrap_or(name).into();
    }
    stem(name).into()
}
/// The file that a process runs. Most of them tell everybody.
pub fn image(id: u32) -> Option<String> {
    let mut name = [0u16; 1024];
    let mut n = name.len() as u32;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let good =
            QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(name.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        good.ok()?;
    }
    Some(String::from_utf16_lossy(&name[..n as usize]))
}
/// One process: whose it is and how much it has read, written and sent.
pub struct Body {
    pub id: u32,
    pub born: u64,
    pub app: String,
    pub moved: u64,
    /// A game, which nobody touches.
    pub spared: bool,
}
/// Folders that games live in, and what watches over them.
const GAMES: [&str; 8] = [
    "Riot Games",
    "Riot Vanguard",
    "FACEIT",
    "FACEIT AC",
    "steamapps",
    "Epic Games",
    "EA Games",
    "XboxGames",
];
fn game(path: &str) -> bool {
    path.split('\\')
        .any(|p| GAMES.iter().any(|g| g.eq_ignore_ascii_case(p)))
}
/// Remembers whose each process is, since that never changes, and which are games.
#[derive(Default)]
pub struct Owners(HashMap<(u32, u64), String>, HashSet<(u32, u64)>);
impl Owners {
    pub fn learn(&mut self, all: &[Proc]) {
        self.0
            .retain(|k, _| all.iter().any(|p| (p.id, p.born) == *k));
        self.1.retain(|k| self.0.contains_key(k));
        for p in all {
            let place = || {
                // The most careful ones say nothing. Most of those are of Windows.
                let system = std::env::var_os("SystemRoot").map(PathBuf::from);
                let own = system.map(|r| r.join("System32").join(&p.name));
                let own = own.filter(|f| f.is_file()).unwrap_or_default();
                image(p.id).unwrap_or_else(|| own.to_string_lossy().into_owned())
            };
            let key = (p.id, p.born);
            if !self.0.contains_key(&key) {
                let place = place();
                if game(&place) {
                    self.1.insert(key);
                }
                self.0.insert(key, owner(&place, &p.name));
            }
        }
        // Numbers are used again, and nobody is older than who has started it.
        let above = |p: &Proc| all.iter().find(|q| q.id == p.parent && q.born <= p.born);
        for p in all {
            if !HELPERS.contains(&stem(&p.name).to_lowercase().as_str()) {
                continue;
            }
            let mut at = p;
            for _ in 0..8 {
                let Some(next) = above(at) else { break };
                at = next;
                if !HELPERS.contains(&stem(&at.name).to_lowercase().as_str()) {
                    let whose = self.of(at).to_owned();
                    // What one starts by hand comes from Windows, and stays itself.
                    if whose != WINDOWS {
                        self.0.insert((p.id, p.born), whose);
                    }
                    break;
                }
            }
        }
    }
    pub fn game(&self, p: &Proc) -> bool {
        self.1.contains(&(p.id, p.born))
    }
    pub fn of(&self, p: &Proc) -> &str {
        self.0.get(&(p.id, p.born)).map_or(WINDOWS, String::as_str)
    }
}
/// Bytes that the kernel and the drivers keep for themselves.
pub fn kernel() -> u64 {
    let mut p = PERFORMANCE_INFORMATION::default();
    let size = size_of_val(&p) as u32;
    match unsafe { GetPerformanceInfo(&mut p, size) } {
        Ok(()) => (p.KernelTotal * p.PageSize) as u64,
        Err(_) => 0,
    }
}
/// All of it at one moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Weigh {
    /// Seconds since 1970.
    pub at: i64,
    /// When this session has begun, as Windows counts. Tells sessions apart.
    pub session: u64,
    /// Seconds since then.
    pub after: u64,
    pub used: u64,
    pub total: u64,
    pub kernel: u64,
    pub processes: u32,
    /// Percent over a few seconds.
    pub cpu: u8,
    pub gpu: u8,
    pub apps: Vec<Task>,
}
/// Quiet enough by then that what starts along with Windows has started.
const AFTER: Duration = Duration::from_secs(180);
const KEPT: usize = 60;

fn store() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("AetherSmoke/ledger-v1.json"))
}
pub fn load() -> Vec<Weigh> {
    let raw = store().and_then(|p| std::fs::read(p).ok());
    raw.and_then(|r| serde_json::from_slice(&r).ok())
        .unwrap_or_default()
}
fn save(all: &[Weigh]) -> Option<()> {
    let path = store()?;
    std::fs::create_dir_all(path.parent()?).ok()?;
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, serde_json::to_vec(all).ok()?).ok()?;
    std::fs::rename(fresh, path).ok()
}
/// Looks twice, some seconds apart, for what the machine does in between.
pub fn weigh(pause: Duration) -> Weigh {
    let (mut clock, mut census) = (Clock::default(), Census::new());
    let counters = Counters::new();
    let graphics = || counters.as_ref().map(Counters::read).unwrap_or_default();
    clock.read();
    census.read(&HashMap::new());
    graphics();
    std::thread::sleep(pause);
    let load = graphics();
    let all = census.read(&load.each);
    let (used, total) = memory();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    Weigh {
        at: now.map_or(0, |t| t.as_secs() as i64),
        session: all.session,
        after: all.age,
        used,
        total,
        kernel: kernel(),
        processes: all.processes,
        cpu: clock.read(),
        gpu: load.gpu,
        apps: all.apps,
    }
}
/// Starts this program only to weigh.
const FLAG: &str = "--weigh";
/// True when it was started for that, and has done it.
pub fn errand() -> bool {
    if !std::env::args().any(|a| a == FLAG) {
        return false;
    }
    let mut all = load();
    let session = Census::new().read(&HashMap::new()).session;
    if all.last().is_none_or(|w| w.session != session) {
        all.push(weigh(Duration::from_secs(4)));
        let old = all.len().saturating_sub(KEPT);
        all.drain(..old);
        let _ = save(&all);
    }
    true
}
/// Writes the first weighing of this session down. Lives as long as the desktop.
pub struct Keeper(#[allow(dead_code)] mpsc::Sender<()>);
impl Keeper {
    pub fn start() -> Option<Self> {
        let (stop, ended) = mpsc::channel::<()>();
        let after = std::env::var("AETHER_WEIGH_AFTER").ok();
        let after = after.and_then(|v| v.parse().ok()).map(Duration::from_secs);
        let work = move || {
            if ended.recv_timeout(after.unwrap_or(AFTER)) != Err(mpsc::RecvTimeoutError::Timeout) {
                return;
            }
            // What Windows loads for its counters it never lets go of. A program of
            // its own takes that along when it ends, a few seconds later.
            use std::os::windows::process::CommandExt;
            if let Ok(me) = std::env::current_exe() {
                let mut one = std::process::Command::new(me);
                let _ = one.arg(FLAG).creation_flags(CREATE_NO_WINDOW.0).status();
            }
        };
        let name = std::thread::Builder::new().name("Ledger".into());
        name.spawn(work).ok().map(|_| Self(stop))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn programs(w: &Weigh) -> u64 {
        w.apps.iter().map(|a| a.memory).sum()
    }
    #[test]
    fn a_file_belongs_to_a_program() {
        for (path, name, whose) in [
            (
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                "chrome.exe",
                "Chrome",
            ),
            (r"C:\Windows\System32\svchost.exe", "svchost.exe", WINDOWS),
            (r"C:\Windows\explorer.exe", "explorer.exe", WINDOWS),
            (
                r"C:\Program Files\WindowsApps\OpenAI.ChatGPT_1.2_x64__abc\app\ChatGPT.exe",
                "ChatGPT.exe",
                "ChatGPT",
            ),
            (
                r"C:\Program Files\WindowsApps\MicrosoftWindows.Client.WebExperience_1_x64__c\Dash\Widgets.exe",
                "Widgets.exe",
                WINDOWS,
            ),
            (
                r"C:\Users\a\AppData\Local\Programs\Studio\resources\bin\helper.exe",
                "helper.exe",
                "Studio",
            ),
            (
                r"C:\Users\a\AppData\Local\Discord\app-1.0\Discord.exe",
                "Discord.exe",
                "Discord",
            ),
            (
                r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\x.exe",
                "x.exe",
                "NVIDIA",
            ),
            (r"D:\Tools\UniKeyNT.exe", "UniKeyNT.exe", "UniKeyNT"),
            ("", "MsMpEng.exe", "Defender"),
            ("", "Memory Compression", "RAM nén"),
            ("", "Registry", WINDOWS),
        ] {
            assert_eq!(owner(path, name), whose, "{path}");
        }
    }
    #[test]
    fn helpers_belong_to_who_started_them() {
        let one = |id, parent, born, name: &str| Proc {
            id,
            parent,
            born,
            name: name.into(),
            ..Default::default()
        };
        // Numbers of no process that is there, so that only names count.
        let n = 0xffff_fff0u32;
        let all = [
            one(n, 1, 10, "Editor.exe"),
            one(n + 1, n, 20, "node.exe"),
            one(n + 2, n + 1, 30, "conhost.exe"),
            // The number of its parent has been given to a younger one.
            one(n + 3, n + 1, 15, "python.exe"),
        ];
        let mut o = Owners::default();
        o.learn(&all);
        let whose: Vec<_> = all.iter().map(|p| o.of(p)).collect();
        assert_eq!(whose, ["Editor", "Editor", "Editor", "python"]);
    }
    #[test]
    fn a_weighing_adds_up_and_can_be_read_again() {
        let w = weigh(Duration::from_millis(150));
        assert!(w.used > 0 && w.used < w.total && w.processes > 10);
        assert!(programs(&w) + w.kernel < w.total, "{w:?}");
        assert!(w.apps.iter().any(|a| a.name == WINDOWS && a.count > 5));
        assert!(w.session > 0 && w.after > 0);
        let raw = serde_json::to_vec(&vec![w.clone()]).unwrap();
        assert_eq!(serde_json::from_slice::<Vec<Weigh>>(&raw).unwrap(), [w]);
    }
    /// The whole table for a person: `--ignored --nocapture the_table`.
    #[test]
    #[ignore = "prints names of programs"]
    fn the_table() {
        let w = weigh(Duration::from_secs(4));
        let mb = |n: u64| n >> 20;
        println!(
            "used {} of {} MiB, {} processes, cpu {}% gpu {}%, {} s after",
            mb(w.used),
            mb(w.total),
            w.processes,
            w.cpu,
            w.gpu,
            w.after
        );
        println!(
            "programs {}  kernel {}  rest {}",
            mb(programs(&w)),
            mb(w.kernel),
            mb(w.used.saturating_sub(programs(&w) + w.kernel))
        );
        for a in &w.apps {
            println!(
                "{:>6} MiB  {:>3} x  cpu {:>5.1}  gpu {:>5.1}  {}",
                mb(a.memory),
                a.count,
                a.cpu as f32 / 10.,
                a.gpu as f32 / 10.,
                a.name
            );
        }
    }
}
