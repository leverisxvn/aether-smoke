//! The core of Aether: what it knows, and the parts that work on it. The smoke draws,
//! the events come and go, and this lies between the two.
use crate::actions::*;
use anyhow::{Result, ensure};
use material::Layer;
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*, Imaging::*},
        System::{Com::*, LibraryLoader::*, SystemInformation::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};
mod arrange;
mod audio_watch;
mod burden;
mod controls;
mod displays;
mod drawer;
mod events;
mod ghosts;
mod inbox;
mod letters;
mod marks;
mod material;
mod names;
mod pins;
mod plans;
mod portals;
mod porter;
mod resources;
mod shaping;
mod shelf;
mod shots;
mod snip;
mod stash;
mod surface;
mod taskbar;
mod workspace;
pub use events::run;
pub use surface::preview;

#[derive(Default)]
struct State {
    /// The window of somebody else that had the keyboard last.
    foreground: Option<arrange::Owner>,
    pending_activation: Option<(HWND, Instant)>,
    /// Windows, programs and what was opened last.
    windows: Vec<Entry>,
    owners: Vec<arrange::Owner>,
    apps: Vec<Entry>,
    loader: Option<std::thread::JoinHandle<Vec<Entry>>>,
    indexed: bool,
    recent: Vec<Action>,
    shelf: shelf::Shelf,
    history: arrange::History,
    reveal: arrange::Layout,
    desks: workspace::Desks,
    /// How windows share a screen.
    shaping: shaping::Shaping,
    /// How heavy programs are, and what has been blown away.
    scales: Option<burden::Scales>,
    blown: Vec<burden::Blown>,
    /// Words, files and pictures that are kept.
    clips: Vec<Entry>,
    pins: Option<std::path::PathBuf>,
    stash: stash::Stash,
    files: names::Names,
    /// What wants to be known.
    inbox: inbox::Inbox,
    info: Signals,
    usage: crate::usage::Usage,
    toast: Option<(&'static str, Instant)>,
    countdown: Countdown,
    start_secs: u32,
    song: String,
    playing: bool,
    track_info: Track,
    /// The machine.
    links: crate::links::Reader,
    battery: Option<u8>,
    power_saver: bool,
    level: Option<u8>,
    time: String,
    date: String,
    /// Names are left out while others look at the screen.
    share: bool,
}
fn pinned(e: &Entry) -> bool {
    matches!(e.kind, "Đã ghim" | "Đã lưu trên máy")
}
fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
fn quick_paste(text: &str) -> Option<(Action, String)> {
    let lower = text.trim().to_lowercase();
    if let Some(d) = timer(&lower) {
        return Some((Action::Timer(d), format!("Hẹn giờ    {}", duration(d))));
    }
    worked(text).map(|n| (Action::Copy(n.plain()), format!("Kết quả    {}", n.full())))
}
impl State {
    /// Everything that was kept from the last time.
    fn load(&mut self, dir: &std::path::Path, safe: bool) {
        self.desks.load(dir.join("workspaces"));
        self.files.load(dir);
        self.shaping.load(dir.join("plans-v1.json"));
        if !safe {
            self.shelf.load(dir.join("shelf-v1.bin"));
        }
        self.stash.load(dir.join("stash-v1.bin"));
        self.load_pins(dir.join("pins-v1.bin"));
        self.inbox.init_windows(dir);
    }
    fn notice(&mut self, text: &'static str) {
        self.toast = Some((text, Instant::now() + Duration::from_secs(3)));
    }
    /// Puts the code that has just come on the clipboard.
    fn use_code(&mut self, hwnd: HWND, now: Instant) {
        let done = self
            .inbox
            .feed
            .take_code(now)
            .is_some_and(|n| copy_code(hwnd, &n).is_ok());
        self.notice(if done {
            "Đã chép mã"
        } else {
            "Mã đã hết hạn"
        });
    }
    fn power(&mut self) {
        use windows::Win32::System::Power::*;
        let mut status = SYSTEM_POWER_STATUS::default();
        let known = unsafe { GetSystemPowerStatus(&mut status) }.is_ok();
        self.power_saver = known && status.SystemStatusFlag == 1;
        let left = status.BatteryLifePercent;
        self.battery = (known && left <= 100).then_some(left);
    }
    /// The clock, and what has been on the screen for long enough.
    fn refresh(&mut self, now: Instant) {
        const DAYS: [&str; 7] = [
            "Chủ nhật",
            "Thứ hai",
            "Thứ ba",
            "Thứ tư",
            "Thứ năm",
            "Thứ sáu",
            "Thứ bảy",
        ];
        let t = unsafe { GetLocalTime() };
        self.time = format!("{:02}:{:02}", t.wHour, t.wMinute);
        let day = DAYS[usize::from(t.wDayOfWeek) % 7];
        self.date = format!("{day}   ·   {} tháng {}", t.wDay, t.wMonth);
        if self.toast.is_some_and(|(_, d)| now >= d) {
            self.toast = None;
        }
    }
    /// Another desktop of Windows has other windows.
    fn reset_desktop(&mut self) {
        self.desks.cancel();
        self.leave();
        self.reveal = Default::default();
        self.foreground = None;
        self.pending_activation = None;
        self.owners.clear();
        self.windows.clear();
        self.desks.members.clear();
        self.desks.reconnect(&[]);
    }
    fn show_desktop(&mut self) {
        self.refresh_windows();
        if self.reveal.is_empty() {
            let list = self.owners.clone();
            self.smoke(&list, 35);
        }
        self.reveal.show_desktop(&self.owners);
    }
    /// What the player says about itself.
    fn hear_music(&mut self, mut track: Track) {
        self.song = std::mem::take(&mut track.name);
        self.playing = track.playing;
        if track.rejected {
            self.notice("Trình phát từ chối thao tác")
        }
        self.track_info = track;
    }
    /// Starts to look for programs, once.
    fn find_apps(&mut self) {
        if !self.indexed && self.loader.is_none() {
            self.loader = std::thread::Builder::new()
                .name("Start".into())
                .spawn(shortcuts)
                .ok();
        }
    }
    fn collect_apps(&mut self) {
        if let Some(done) = self.loader.take_if(|t| t.is_finished()) {
            self.apps = done.join().unwrap_or_default();
            self.indexed = true;
        }
    }
}
/// A live picture of a window of somebody else.
#[derive(Default)]
struct Thumbnail {
    id: isize,
}
impl Drop for Thumbnail {
    fn drop(&mut self) {
        if self.id != 0 {
            unsafe {
                let _ = DwmUnregisterThumbnail(self.id);
            }
        }
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
