#![windows_subsystem = "windows"]
mod actions;
mod agents;
#[cfg(feature = "sessions")]
mod browser;
#[cfg_attr(not(feature = "sessions"), allow(dead_code))]
mod browser_link;
mod cadence;
mod codes;
mod contrast;
mod desktop;
mod emblem;
mod finger;
mod flow;
mod guests;
mod haul;
mod journal;
mod ledger;
mod links;
mod reader;
#[allow(dead_code)]
mod seat;
#[path = "shell.rs"]
mod shell;
mod startup;
#[allow(dead_code)]
mod suite;
#[allow(dead_code)]
#[path = "app/sum.rs"]
mod sum;
mod system;
mod usage;
mod vitals;
mod words;
use anyhow::{Result, ensure};
use std::time::Instant;
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Threading::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::*,
};

struct Pace(HANDLE);
impl Drop for Pace {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Pace {
    fn new() -> Result<Self> {
        unsafe {
            Ok(Self(
                CreateWaitableTimerExW(
                    None,
                    None,
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS.0,
                )
                .or_else(|_| CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0))?,
            ))
        }
    }
    // A single interruptible, one-shot clock for all windows on the thread.
    // Keep delivery of pointer and recovery messages independent of rendering.
    fn until(&self, deadline: Instant) -> Result<()> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        let ms = left.as_millis().min(1000) as u32;
        unsafe {
            let wait = if ms >= 100 {
                MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            } else {
                let ticks = -(left.as_nanos().div_ceil(100) as i64);
                SetWaitableTimer(self.0, &ticks, 0, None, None, false)?;
                MsgWaitForMultipleObjectsEx(
                    Some(&[self.0]),
                    ms + 10,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
            ensure!(wait != WAIT_FAILED, "frame clock");
        }
        Ok(())
    }
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let flag = |s: &str| args.iter().any(|a| a == s);
    let value = |s: &str| {
        args.iter()
            .position(|a| a == s)
            .and_then(|i| args.get(i + 1))
    };
    if flag("--probe-notifications") {
        use windows::UI::Notifications::Management::{
            UserNotificationListener, UserNotificationListenerAccessStatus as Access,
        };
        use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        let mut len = 0;
        let packaged = unsafe {
            GetCurrentPackageFullName(&mut len, PWSTR::null()) == ERROR_INSUFFICIENT_BUFFER
        };
        // Diagnostic only. Never ask for consent or enumerate notifications here.
        let status = match UserNotificationListener::Current().and_then(|api| api.GetAccessStatus())
        {
            Ok(Access::Allowed) => "Allowed".into(),
            Ok(Access::Denied) => "Denied".into(),
            Ok(_) => "Unspecified".into(),
            Err(e) => format!("HRESULT {:08X}", e.code().0 as u32),
        };
        let message = format!(
            "Package identity {packaged}, listener {status}. No permission requested or messages read."
        );
        println!("{message}");
        if let Some(path) = value("--report") {
            std::fs::write(path, &message)?;
        }
        return Ok(());
    }
    if args.iter().any(|a| a.ends_with("-preview")) {
        return shell::preview();
    }
    shell::run()
}
fn main() {
    if ledger::errand() {
        return;
    }
    journal::watch("Bar");
    if std::env::args().any(|a| a == "--english") {
        words::choose(true);
    } else if !std::env::args().any(|a| a.ends_with("-preview")) {
        words::begin();
    }
    contrast::look();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Err(e) = run() {
            let msg = format!("{e:#}");
            journal::note(&format!("Bar ends: {msg}"));
            if std::env::args().len() > 1 {
                let _ = std::fs::write("aether-error.log", &msg);
            } else {
                MessageBoxW(
                    None,
                    &HSTRING::from(&*words::say(&msg)),
                    w!("Aether Smoke"),
                    MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
        if init.is_ok() {
            CoUninitialize();
        }
    }
}
