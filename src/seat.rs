//! Aether as the shell of one Windows account: the value that Windows reads at login,
//! kept in the branch of that user alone, and every way back to Explorer.
//! Windows opens its desktop only if Explorer is the shell at that moment, so on the
//! way back the old value returns first.
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{ERROR_SUCCESS, HWND},
        System::Registry::*,
        UI::WindowsAndMessaging::{FindWindowExW, GetPropW},
    },
    core::{HSTRING, w},
};

/// So many logins in a row that did not get anywhere, and Explorer is the shell again.
pub const TRIES: u32 = 2;
#[derive(Serialize, Deserialize)]
struct Before {
    before: Option<String>,
    ours: String,
}
pub struct Seat {
    key: String,
    dir: PathBuf,
    explorer: PathBuf,
}
impl Seat {
    /// A test has a branch of its own, and a program of its own in place of Explorer.
    pub fn here() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("AetherSmoke");
        if let Ok(test) = std::env::var("AETHER_SEAT_TEST") {
            let (key, program) = test.split_once('|')?;
            return Some(Self {
                key: key.into(),
                dir,
                explorer: program.into(),
            });
        }
        let mut name = [0u16; 260];
        let n = unsafe {
            windows::Win32::System::SystemInformation::GetWindowsDirectoryW(Some(&mut name))
        } as usize;
        (n > 0 && n < name.len()).then(|| Self {
            key: r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon".into(),
            dir,
            explorer: PathBuf::from(String::from_utf16_lossy(&name[..n])).join("explorer.exe"),
        })
    }
    fn value(&self) -> Option<String> {
        let mut data = [0u16; 1024];
        let mut size = std::mem::size_of_val(&data) as u32;
        let done = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(self.key.as_str()),
                w!("Shell"),
                RRF_RT_REG_SZ,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        let end = data.iter().position(|c| *c == 0)?;
        (done == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&data[..end]))
    }
    fn put(&self, value: Option<&str>) -> bool {
        let key = HSTRING::from(self.key.as_str());
        let done = unsafe {
            match value {
                Some(v) => {
                    let wide: Vec<u16> = v.encode_utf16().chain([0]).collect();
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        &key,
                        w!("Shell"),
                        REG_SZ.0,
                        Some(wide.as_ptr().cast()),
                        wide.len() as u32 * 2,
                    )
                }
                None => RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, w!("Shell")),
            }
        };
        done == ERROR_SUCCESS || value.is_none() && self.value().is_none()
    }
    fn book(&self) -> PathBuf {
        self.dir.join("shell-v1.json")
    }
    fn kept(&self) -> Option<Before> {
        serde_json::from_slice(&std::fs::read(self.book()).ok()?).ok()
    }
    /// Whether the next login of this user opens Aether.
    pub fn taken(&self) -> bool {
        let ours = self.kept().map(|b| b.ours);
        ours.is_some() && ours == self.value()
    }
    pub fn take(&self, program: &Path) -> Result<(), &'static str> {
        let program = program.to_string_lossy();
        // Windows reads this value as a list.
        if program.contains([',', '"']) {
            return Err("Đường dẫn của Aether có dấu phẩy nên Windows không đọc được");
        }
        let ours = format!("\"{program}\" --login");
        let now = self.value();
        if self.taken() && now.as_ref() == Some(&ours) {
            return Ok(());
        }
        let before = match self.kept() {
            Some(b) if Some(&b.ours) == now.as_ref() => b.before,
            _ => now,
        };
        let raw = serde_json::to_vec_pretty(&Before {
            before,
            ours: ours.clone(),
        });
        let kept = std::fs::create_dir_all(&self.dir)
            .and_then(|_| std::fs::write(self.book(), raw.unwrap_or_default()));
        if kept.is_err() || self.kept().is_none_or(|b| b.ours != ours) {
            return Err("Không ghi được giá trị cũ nên không đổi");
        }
        self.settled();
        if self.put(Some(&ours)) {
            Ok(())
        } else {
            Err("Windows không cho đổi")
        }
    }
    /// The old shell again. What somebody else has set since then stays.
    pub fn leave(&self) -> bool {
        let Some(b) = self.kept() else { return true };
        if self.value().as_ref() == Some(&b.ours) && !self.put(b.before.as_deref()) {
            return false;
        }
        self.settled();
        std::fs::remove_file(self.book()).is_ok()
    }
    fn tally(&self) -> PathBuf {
        self.dir.join("logins")
    }
    /// Counts this login. Returns how many before it failed one after the other.
    pub fn begin(&self) -> u32 {
        let before = std::fs::read_to_string(self.tally());
        let before = before.ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(self.tally(), format!("{}", before + 1));
        before
    }
    /// It works, or somebody has ended it on purpose.
    pub fn settled(&self) {
        let _ = std::fs::remove_file(self.tally());
    }
    /// Opens the desktop of Windows for this session. The next login is Aether again,
    /// unless it was given up. Whatever happens in between, Explorer remains.
    pub fn explorer(&self) {
        if there() {
            return;
        }
        let ours = self.taken().then(|| self.kept()).flatten();
        if let Some(b) = &ours {
            self.put(b.before.as_deref());
        }
        // Explorer outlives this program.
        let opened = Command::new(&self.explorer).spawn().is_ok();
        let end = Instant::now() + Duration::from_secs(20);
        while opened && !there() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(b) = ours.filter(|_| there()) {
            self.put(Some(&b.ours));
        }
    }
}
/// The taskbar of Explorer. Aether has a window of that class too, when it is the shell.
fn there() -> bool {
    let mut h = HWND::default();
    loop {
        h = unsafe { FindWindowExW(None, h, w!("Shell_TrayWnd"), None) };
        if h.0 == 0 {
            return false;
        }
        if unsafe { GetPropW(h, w!("Aether.Guests")) }.0 == 0 {
            return true;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_old_shell_comes_back() {
        let id = format!("seat-{}", std::process::id());
        let dir = std::env::temp_dir().join(format!("aether-{id}"));
        let seat = Seat {
            key: format!(r"Software\AetherSmokeTest\{id}"),
            dir: dir.clone(),
            explorer: "none".into(),
        };
        let (one, two) = (Path::new(r"C:\a b\one.exe"), Path::new(r"C:\two.exe"));
        // Nothing was there, which is how Windows comes.
        assert!(!seat.taken() && seat.leave());
        seat.take(one).unwrap();
        assert_eq!(seat.value().unwrap(), r#""C:\a b\one.exe" --login"#);
        // Another place of Aether does not become what was there before.
        seat.take(two).unwrap();
        assert!(seat.taken() && seat.leave());
        assert_eq!(seat.value(), None);
        // Another shell was there.
        assert!(seat.put(Some("other.exe")));
        seat.take(one).unwrap();
        assert!(seat.leave());
        assert_eq!(seat.value().unwrap(), "other.exe");
        // Somebody else has changed it in the meantime.
        seat.take(one).unwrap();
        assert!(seat.put(Some("third.exe")));
        assert!(!seat.taken() && seat.leave());
        assert_eq!(seat.value().unwrap(), "third.exe");
        assert!(seat.take(Path::new(r"C:\a,b.exe")).is_err());
        // Logins are counted until one works.
        assert_eq!((seat.begin(), seat.begin(), seat.begin()), (0, 1, 2));
        seat.settled();
        assert_eq!(seat.begin(), 0);
        let key = HSTRING::from(seat.key.as_str());
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &key) };
        let _ = std::fs::remove_dir_all(dir);
    }
}
