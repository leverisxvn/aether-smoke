use crate::browser_link::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime},
};
#[cfg(not(feature = "cold-fixture"))]
fn edge_core(base: &Path) -> Option<PathBuf> {
    fs::read_dir(base.join("Microsoft/EdgeCore"))
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let version: [u32; 4] = name
                .to_str()?
                .split('.')
                .map(str::parse)
                .collect::<Result<Vec<_>, _>>()
                .ok()?
                .try_into()
                .ok()?;
            let path = entry.path().join("msedge.exe");
            path.is_file().then_some((version, path))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, path)| path)
}
fn launch(r: &Route, nonce: u128) -> bool {
    let (browser, exe) = if r.browser == "edge" {
        ("Microsoft/Edge", "msedge.exe")
    } else {
        ("Google/Chrome", "chrome.exe")
    };
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return false;
    };
    let data = local.join(browser).join("User Data");
    if !data
        .join(&r.profile)
        .join("Local Extension Settings")
        .join(EXT)
        .is_dir()
    {
        return false;
    }
    #[cfg(feature = "cold-fixture")]
    {
        assert!(
            local.starts_with(std::env::temp_dir())
                && local
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("AetherCold-")
        );
        let application = std::env::var_os(if r.browser == "edge" {
            "AETHER_COLD_EDGE"
        } else {
            "AETHER_COLD_CHROME"
        })
        .or_else(|| std::env::var_os("AETHER_COLD_EXE"))
        .expect("fixture exe");
        assert_eq!(Path::new(&application).file_name().unwrap(), exe);
        std::process::Command::new(application)
            .arg(format!("--profile-directory={}", r.profile))
            .arg(format!("--user-data-dir={}", data.display()))
            .args([
                "--disable-background-mode",
                "--no-first-run",
                "--disable-background-networking",
                "--no-default-browser-check",
                "--remote-debugging-port=0",
            ])
            .arg("--start-minimized")
            .arg(format!("--app=chrome-extension://{EXT}/wake.html#{nonce}"))
            .spawn()
            .is_ok()
    }
    #[cfg(not(feature = "cold-fixture"))]
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|dir| {
            PathBuf::from(dir)
                .join(browser)
                .join("Application")
                .join(exe)
        })
        .chain(
            (r.browser == "edge")
                .then(|| {
                    std::env::var_os("ProgramFiles(x86)")
                        .and_then(|base| edge_core(Path::new(&base)))
                })
                .flatten(),
        )
        .any(|p| {
            p.is_file()
                && std::process::Command::new(p)
                    .arg(format!("--profile-directory={}", r.profile))
                    .arg(format!("--user-data-dir={}", data.display()))
                    .arg("--start-minimized")
                    .arg(format!("--app=chrome-extension://{EXT}/wake.html#{nonce}"))
                    .spawn()
                    .is_ok()
        })
}
use std::sync::{Mutex, atomic::AtomicUsize};
use std::thread;
const GAP: Duration = Duration::from_millis(260);
const STARTUP: Duration = Duration::from_secs(16);
const CLAIMED: Duration = Duration::from_secs(25);
pub fn budget_secs(route: &Route) -> u64 {
    let attempts = if route.browser == "edge" { 2 } else { 1 };
    STARTUP.as_secs() * attempts + CLAIMED.as_secs() + 2
}
// A foreground command waits at most for the Eco profile already in flight.
static WAITING: AtomicUsize = AtomicUsize::new(0);
const QUIET: Duration = Duration::from_secs(4);
const MAX_BATCH: Duration = Duration::from_secs(15);
pub const IN_FLIGHT_SECS: u64 = STARTUP.as_secs() * 2 + CLAIMED.as_secs() + 2;
static QUEUE: Mutex<Vec<Watch>> = Mutex::new(Vec::new());
#[derive(Clone, Copy, PartialEq)]
enum Job {
    Restore,
    Save,
    Eco,
}

#[derive(Debug, PartialEq, Eq, Clone)]
struct Stamp(PathBuf, u64);

// Probe a sharing violation and file metadata only. Never parse browser session data.
fn live(r: &Route) -> Option<Stamp> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join(if r.browser == "edge" {
            "Microsoft/Edge"
        } else {
            "Google/Chrome"
        })
        .join("User Data")
        .join(&r.profile)
        .join("Sessions");
    let path = fs::read_dir(base)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let n = name
                .to_str()?
                .strip_prefix("Session_")?
                .parse::<u64>()
                .ok()?;
            Some((n, e.path()))
        })
        .max_by_key(|(n, _)| *n)?
        .1;
    if fs::File::open(&path).err()?.raw_os_error() != Some(32) {
        return None;
    }
    let size = fs::metadata(&path).ok()?.len();
    Some(Stamp(path, size))
}
struct Watch {
    root: PathBuf,
    route: Route,
    stamp: Stamp,
    settle: Instant,
    due: Option<Instant>,
    limit: Option<Instant>,
    misses: u8,
}
impl Watch {
    fn changed(&mut self, stamp: Stamp, now: Instant) -> bool {
        if self.stamp != stamp {
            let initial = self.stamp.0.as_os_str().is_empty();
            self.stamp = stamp;
            if !initial && now >= self.settle {
                let limit = *self.limit.get_or_insert(now + MAX_BATCH);
                self.due = Some((now + QUIET).min(limit));
            }
        }
        self.due.is_some_and(|d| now >= d)
    }
}
fn arm(queue: &mut Vec<Watch>, root: &Path, r: &Route) {
    // The first Edge session file may not be locked yet at acknowledgement.
    let stamp = live(r).unwrap_or_else(|| Stamp(PathBuf::new(), 0));
    queue.push(Watch {
        root: root.to_owned(),
        route: r.clone(),
        stamp,
        settle: Instant::now() + Duration::from_secs(2),
        due: None,
        limit: None,
        misses: 0,
    });
}
// Run only after an explicit Eco acknowledgement. Sleep while there is no active profile.
static START: std::sync::Once = std::sync::Once::new();
fn scheduler() {
    let mut delay = Duration::from_secs(1);
    loop {
        thread::park_timeout(delay);
        delay = Duration::from_secs(1);
        let Ok(mut queue) = QUEUE.try_lock() else {
            continue;
        };
        if WAITING.load(Ordering::Acquire) > 0 {
            continue;
        }
        let now = Instant::now();
        queue.retain_mut(|w| {
            let Some(stamp) = live(&w.route) else {
                w.misses += 1;
                return w.misses
                    < if w.stamp.0.as_os_str().is_empty() {
                        8
                    } else {
                        2
                    };
            };
            w.misses = 0;
            w.changed(stamp, now);
            true
        });
        // Dispatch one page per lock acquisition. A queued checkpoint can now
        // consume the other profiles' pending changes without waking them twice.
        if let Some(index) = next_ready(&queue, now) {
            let w = queue.remove(index);
            if w.route.registered(&w.root) {
                let result = one(&w.root, &w.route, &AtomicBool::new(false), Job::Eco);
                if result != Some(false) && w.route.registered(&w.root) {
                    arm(&mut queue, &w.root, &w.route);
                }
                let until = Instant::now() + Duration::from_millis(3500);
                for idle in queue.iter_mut().filter(|w| w.due.is_none()) {
                    idle.settle = until;
                }
            }
            delay = Duration::ZERO;
        }
        let empty = queue.is_empty();
        drop(queue);
        if empty {
            thread::park();
        }
    }
}
fn next_ready(queue: &[Watch], now: Instant) -> Option<usize> {
    queue
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            let due = w.due?;
            (w.misses == 0 && due <= now).then_some((due, i))
        })
        .min()
        .map(|(_, i)| i)
}
static TIMER: std::sync::OnceLock<thread::Thread> = std::sync::OnceLock::new();

fn one(root: &Path, r: &Route, cancel: &AtomicBool, job: Job) -> Option<bool> {
    let op = match job {
        Job::Save => "save ",
        Job::Eco => "eco ",
        Job::Restore => "",
    };
    let path = r.path(root, "request");
    let reply = r.path(root, "reply");
    for attempt in 0..2 {
        if !r.registered(root) || cancel.load(Ordering::Relaxed) {
            return None;
        }
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_micros();
        let tmp = path.with_extension(format!("{nonce}.tmp"));
        let ticket = format!("{op}{} {nonce}", r.desk);
        fs::write(&tmp, &ticket).ok()?;
        fs::rename(tmp, &path).ok()?;
        let start = Instant::now();
        let mut claimed = false;
        if launch(r, nonce) {
            let mut deadline = start + STARTUP;
            while Instant::now() < deadline {
                // Withdraw our unclaimed ticket, or drain the in-flight response
                // before starting another renderer. Never relaunch a claimed job.
                if !claimed
                    && cancel.load(Ordering::Relaxed)
                    && fs::read_to_string(&path).as_deref().ok() == Some(ticket.as_str())
                    && fs::remove_file(&path).is_ok()
                {
                    thread::sleep(GAP);
                    return None;
                }
                if !claimed && matches!(path.try_exists(), Ok(false)) {
                    claimed = true;
                    deadline = Instant::now() + CLAIMED;
                }
                if recent(&reply)
                    && let Ok(s) = fs::read_to_string(&reply)
                    && let Some(status) = s.strip_prefix(&format!("{nonce} "))
                {
                    let _ = fs::remove_file(&reply);
                    // Allow the previous extension page and its renderer to exit.
                    thread::sleep(GAP);
                    return match status {
                        "true" => Some(false),
                        "eco" => Some(true),
                        _ => None,
                    };
                }
                thread::sleep(Duration::from_millis(45));
            }
        }
        // Never replay a claimed job. Only an unclaimed Edge startup may be retried.
        if claimed || fs::read_to_string(&path).ok()? != ticket {
            return None;
        }
        fs::remove_file(&path).ok()?;
        if attempt > 0
            || r.browser != "edge"
            || cancel.load(Ordering::Relaxed)
            || (job != Job::Restore && live(r).is_none())
        {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    None
}

pub fn request(
    root: &Path,
    routes: &[Route],
    cancel: &AtomicBool,
    checkpoint: bool,
    progress: &AtomicUsize,
) -> bool {
    WAITING.fetch_add(1, Ordering::AcqRel);
    let lock = QUEUE.lock();
    WAITING.fetch_sub(1, Ordering::AcqRel);
    let Ok(mut queue) = lock else {
        return false;
    };
    let mut processed = 0;
    let mut success = true;
    for (index, r) in routes.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            // Even a partial restore can have armed the first Eco watch.
            success = false;
            break;
        }
        processed = index + 1;
        progress.store(processed, Ordering::Relaxed);
        let watched = queue.iter().any(|w| w.route.id == r.id);
        queue.retain(|w| w.route.id != r.id);
        match one(
            root,
            r,
            cancel,
            if checkpoint { Job::Save } else { Job::Restore },
        ) {
            Some(true) => arm(&mut queue, root, r),
            Some(false) => {}
            None => {
                success = false;
                if watched && r.registered(root) {
                    arm(&mut queue, root, r)
                }
            }
        }
    }
    // Earlier profiles can still be flushing their startup state as later ones open.
    for w in queue
        .iter_mut()
        .filter(|w| routes[..processed].contains(&w.route))
    {
        w.settle = Instant::now() + Duration::from_millis(3500);
        if let Some(current) = live(&w.route) {
            w.stamp = current;
        }
    }
    if !queue.is_empty() {
        START.call_once(|| {
            if let Ok(t) = thread::Builder::new()
                .name("Aether Eco".into())
                .spawn(scheduler)
            {
                let _ = TIMER.set(t.thread().clone());
            }
        });
        if let Some(t) = TIMER.get() {
            t.unpark()
        }
    }
    success
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eco_batches_changes_and_ignores_startup_writes() {
        let now = Instant::now();
        let stamp = |n| Stamp(PathBuf::from("Session_1"), n);
        let mut watch = Watch {
            root: PathBuf::new(),
            route: Route {
                id: "a".repeat(32),
                browser: "edge".into(),
                profile: "Default".into(),
                desk: 1,
            },
            stamp: stamp(1),
            settle: now + Duration::from_secs(2),
            due: None,
            limit: None,
            misses: 0,
        };
        let at = |secs| now + Duration::from_secs(secs);
        assert!(!watch.changed(stamp(2), at(1)));
        assert!(!watch.changed(stamp(2), at(6)));
        assert!(!watch.changed(stamp(3), at(7)));
        assert!(!watch.changed(stamp(4), at(10)));
        assert!(!watch.changed(stamp(4), at(13)));
        assert!(watch.changed(stamp(4), at(14)));
        for sec in 15..22 {
            assert!(!watch.changed(stamp(sec), at(sec)));
        }
        assert!(watch.changed(stamp(22), at(22)));
        assert_eq!(watch.due, Some(at(22)));
        assert_eq!(next_ready(std::slice::from_ref(&watch), at(22)), Some(0));
        watch.misses = 1;
        assert_eq!(next_ready(&[watch], at(25)), None);
    }
    #[test]
    fn cancelled_request_never_starts_a_profile() {
        let route = Route {
            id: "f".repeat(32),
            desk: 1,
            browser: "chrome".into(),
            profile: "Default".into(),
        };
        let index = AtomicUsize::new(0);
        assert!(!request(
            Path::new(""),
            &[route],
            &AtomicBool::new(true),
            true,
            &index
        ));
        assert_eq!(index.load(Ordering::Relaxed), 0);
        assert_eq!(WAITING.load(Ordering::Relaxed), 0);
    }
    #[test]
    fn invalid_routes_are_not_executable() {
        let mut r = Route {
            id: "f".repeat(32),
            desk: 1,
            browser: "chrome".into(),
            profile: "Profile 1".into(),
        };
        assert!(r.valid());
        for profile in [
            "../Default",
            "--test",
            "Profile 1 --other",
            "Default/../",
            "Profile 1.",
        ] {
            r.profile = profile.into();
            assert!(!r.valid())
        }
    }
}
