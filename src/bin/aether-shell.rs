//! The host: starts Aether, watches over it, and brings Explorer back when it ends.
#![windows_subsystem = "windows"]
use anyhow::{Context, Result, ensure};
use std::{
    os::windows::io::AsRawHandle,
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::{HSTRING, w},
};
#[path = "../host.rs"]
mod host;
#[path = "../journal.rs"]
mod journal;
#[path = "../seat.rs"]
mod seat;
#[path = "../taskbar.rs"]
mod taskbar;
#[path = "../words.rs"]
mod words;
use host::{EXIT, Host};
use seat::Seat;
use taskbar::{PAGE, Taskbar};
#[path = "../alt_cycle.rs"]
mod alt_cycle;
fn bar(pid: u32) -> Option<HWND> {
    unsafe {
        let mut h = HWND::default();
        loop {
            h = FindWindowExW(None, h, w!("AetherBar"), None);
            if h.0 == 0 {
                return None;
            }
            let mut id = 0;
            GetWindowThreadProcessId(h, Some(&mut id));
            if id == pid {
                return Some(h);
            }
        }
    }
}

fn login() -> bool {
    std::env::args().any(|s| s == "--login")
}
struct Recovery {
    task: Option<Taskbar>,
    seat: Option<Seat>,
}
impl Drop for Recovery {
    fn drop(&mut self) {
        if let Some(task) = self.task {
            task.restore()
        }
        if let Some(s) = &self.seat {
            s.explorer();
        }
    }
}
/// Windows waits for its shell before it lifts the curtain, and leaves minimized
/// windows on the desktop unless the shell wants them gone.
fn ready() {
    use windows::Win32::System::Threading::*;
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, w!("ShellDesktopSwitchEvent")) {
            let _ = SetEvent(e);
            let _ = CloseHandle(e);
        }
        let mut m = MINIMIZEDMETRICS {
            cbSize: std::mem::size_of::<MINIMIZEDMETRICS>() as u32,
            ..Default::default()
        };
        let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        let at = Some((&raw mut m).cast());
        let known = SystemParametersInfoW(SPI_GETMINIMIZEDMETRICS, m.cbSize, at, none).is_ok();
        if known && m.iArrange.0 & ARW_HIDE == 0 {
            m.iArrange.0 |= ARW_HIDE;
            let at = Some((&raw mut m).cast());
            let _ = SystemParametersInfoW(SPI_SETMINIMIZEDMETRICS, m.cbSize, at, none);
        }
    }
}
/// Makes Aether the shell of this account, or gives that up. Always asks first.
fn choose(on: bool) -> Result<()> {
    let seat = Seat::here().context("Không đọc được thư mục của tài khoản này")?;
    let say = |text: &str, kind| unsafe {
        let text = HSTRING::from(&*words::say(text));
        MessageBoxW(None, &text, w!("Aether Smoke Shell"), kind)
    };
    if !on {
        ensure!(seat.leave(), "Windows không cho đổi shell");
        say(
            "Đã trả shell cũ. Lần đăng nhập sau là Windows như trước.",
            MB_ICONINFORMATION,
        );
        return Ok(());
    }
    let user = words::name(&std::env::var("USERNAME").unwrap_or_default());
    let text = format!(
        "Từ lần đăng nhập sau, tài khoản \u{201c}{user}\u{201d} vào thẳng Aether và không mở Explorer. \
         Chỉ nên làm trên một tài khoản riêng để thử.\n\n\
         Đường lui: Ctrl+Alt+F10 mở Explorer. Aether lỗi hai lần liền thì Windows tự trở lại như cũ. \
         Ctrl+Shift+Esc luôn mở Task Manager.\n\nĐặt cho tài khoản này?"
    );
    if say(&text, MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2) == IDYES {
        let me = std::env::current_exe()?;
        seat.take(&me).map_err(anyhow::Error::msg)?;
        say(
            "Xong. Đăng xuất rồi đăng nhập lại để thử.",
            MB_ICONINFORMATION,
        );
    }
    Ok(())
}
/// `begin` says what to do with the programs that start with Windows, if anything.
fn spawn(safe: bool, begin: &str) -> Result<Child> {
    let path = std::env::current_exe()?.with_file_name("Aether Bar.exe");
    let mut cmd = Command::new(&path);
    cmd.arg("--shell");
    cmd.arg(format!("--desktop-session={}", std::process::id()));
    let passed = [
        "--static-desktop",
        "--vapor-nvidia",
        "--vapor-intel",
        "--snip-fixture",
    ];
    let first = begin == "--begin";
    let wanted = |a: &String| passed.contains(&&**a) || first && a.starts_with("--folder=");
    cmd.args(std::env::args().filter(wanted));
    if login() && unsafe { GetShellWindow() }.0 == 0 {
        // What starts with Windows is opened by Explorer otherwise.
        cmd.args(["--login-fallback", begin]);
    }
    if safe {
        cmd.arg("--safe-mode");
    }
    cmd.spawn()
        .with_context(|| format!("Không mở được {}", path.display()))
}
/// One that was ended can stay for long: Windows buries it only after a driver, or a
/// program it was just opening, lets go of it. Nobody sits before an empty screen for that.
const BURIAL: Duration = Duration::from_secs(3);
/// Whether it draws its desktop and answers.
fn well(pid: u32) -> bool {
    bar(pid).is_some_and(|h| unsafe {
        let desk = FindWindowW(w!("AetherDesktop"), None);
        let mut owner = 0;
        GetWindowThreadProcessId(desk, Some(&mut owner));
        let how = SMTO_ABORTIFHUNG | SMTO_BLOCK;
        owner == pid
            && IsWindowVisible(desk).as_bool()
            && SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), how, 450, None).0 != 0
    })
}
fn run() -> Result<()> {
    unsafe {
        let guard = Recovery {
            task: Taskbar::capture(),
            seat: if login() && GetShellWindow().0 == 0 {
                Seat::here()
            } else {
                None
            },
        };
        let Some(host) = Host::open()? else {
            return Ok(());
        };
        let seat = guard.seat.as_ref();
        if let Some(s) = seat
            && s.begin() >= seat::TRIES
        {
            // Explorer comes when this function ends, now as the shell.
            s.leave();
            return Ok(());
        }
        // Whether it works at all, and whether it had a second chance.
        let (mut settled, mut greeted) = (false, false);
        let mut again = false;
        let has = |a: &str| std::env::args().any(|v| v == a);
        let safe = has("--safe-mode");
        host.listen(!safe)?;
        let mut child = spawn(safe, "--begin")?;
        let mut cycle = None;
        let mut try_cycle = !safe && !has("--native-alt-tab");
        let mut pending = None;
        let mut shutdown: Option<Instant> = None;
        let mut next_probe = Instant::now() + Duration::from_secs(2);
        let mut misses = 0;
        let mut felled: Option<Instant> = None;
        let mut launched = Instant::now();
        loop {
            if try_cycle && let Some(window) = bar(child.id()) {
                try_cycle = false;
                cycle = alt_cycle::Binding::attach(window).ok();
            }
            let handle = HANDLE(child.as_raw_handle() as isize);
            let wait = MsgWaitForMultipleObjectsEx(
                Some(&[handle]),
                if pending.is_some() || try_cycle {
                    80
                } else if shutdown.is_some() || felled.is_some() {
                    250
                } else {
                    2000
                },
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            ensure!(wait != WAIT_FAILED, "Aether wait");
            let lost = felled.is_some_and(|t| t.elapsed() >= BURIAL);
            if wait == WAIT_OBJECT_0 || lost {
                let fine = if wait == WAIT_OBJECT_0 {
                    let status = child.wait()?;
                    if !status.success() && shutdown.is_none() {
                        let code = status.code().unwrap_or(0) as u32;
                        journal::note(&format!("the bar ended with {code:08x}"));
                    }
                    status.success()
                } else {
                    journal::note("the bar was ended and is still there");
                    false
                };
                let Some(s) = seat else { return Ok(()) };
                if fine || shutdown.is_some() {
                    s.settled();
                    return Ok(());
                }
                if !std::mem::replace(&mut again, true) {
                    // The first one may have ended in the middle of the list.
                    match spawn(safe, "--begin-rest") {
                        Ok(next) => {
                            child = next;
                            (felled, misses) = (None, 0);
                            launched = Instant::now();
                            next_probe = Instant::now() + Duration::from_secs(4);
                            continue;
                        }
                        // A second chance that cannot even begin is a second crash.
                        // Explorer comes, and no message waits for a click.
                        Err(e) => journal::note(&format!(
                            "the bar did not start again: {}",
                            e.root_cause()
                        )),
                    }
                }
                if settled {
                    s.begin();
                }
                return Ok(());
            }
            let watch = shutdown.is_none() && felled.is_none();
            if watch && Instant::now() >= next_probe {
                next_probe = Instant::now() + Duration::from_secs(2);
                if well(child.id()) {
                    misses = 0;
                    if let Some(s) = seat
                        && !settled
                    {
                        if !std::mem::replace(&mut greeted, true) {
                            ready();
                        }
                        if launched.elapsed() > Duration::from_secs(20) {
                            settled = true;
                            s.settled();
                        }
                    }
                } else {
                    misses += 1
                }
                if misses >= 4 {
                    journal::note("the bar does not answer");
                    if let Some(task) = guard.task {
                        task.restore()
                    }
                    child.kill()?;
                    // Its end is seen above, like a crash.
                    misses = 0;
                    felled = Some(Instant::now());
                    continue;
                }
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                match host.asked(&msg) {
                    Some(EXIT) => {
                        drop(cycle.take());
                        try_cycle = false;
                        shutdown.get_or_insert_with(Instant::now);
                        pending = Some(EXIT);
                    }
                    Some(id @ 1..EXIT) if shutdown.is_none() => pending = Some(id),
                    Some(_) => {}
                    None => {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
            // Only an end that was asked for can take too long. Hold the original
            // process handle throughout, never terminate by name or recycled PID.
            if shutdown.is_some_and(|t| t.elapsed() >= Duration::from_secs(6)) && felled.is_none() {
                child.kill()?;
                felled = Some(Instant::now());
                pending = None;
                continue;
            }
            if let Some(id) = pending {
                if let Some(window) = bar(child.id()) {
                    if id == EXIT {
                        let _ = PostMessageW(window, WM_CLOSE, WPARAM(0), LPARAM(0));
                    } else {
                        let _ = AllowSetForegroundWindow(child.id());
                        let _ = PostMessageW(window, PAGE, WPARAM(id), LPARAM(0));
                    }
                    pending = None;
                } else if launched.elapsed() > Duration::from_secs(10) {
                    pending = None;
                }
            }
        }
    }
}
fn main() {
    journal::watch("Shell");
    words::begin();
    let has = |a: &str| std::env::args().any(|s| s == a);
    let done = if has("--seat") || has("--unseat") {
        choose(has("--seat"))
    } else {
        run()
    };
    if let Err(e) = done {
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(&*words::say(&format!("{e:#}"))),
                w!("Aether Smoke Shell"),
                MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}
