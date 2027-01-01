//! What went wrong, in a text file that never leaves this machine by itself. It has
//! times, the graphics chip and places in the source, but no names of windows or files.
use std::{fs, io::Write, path::PathBuf, sync::Mutex};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime};

/// After this it begins again. The one before is kept.
const MOST: u64 = 64 << 10;

/// What Windows says about the end of a program.
#[repr(C)]
struct Record {
    code: u32,
    flags: u32,
    next: *const Record,
    address: usize,
}
type Filter = unsafe extern "system" fn(*const *const Record) -> i32;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
}

fn path() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    Some(root.join("AetherSmoke/journal.txt"))
}
/// One line, short, whatever was in it.
fn line(time: &str, words: &str) -> String {
    let words: String = words
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(240)
        .collect();
    format!(
        "{time}  {}  {}\r\n",
        env!("CARGO_PKG_VERSION"),
        words.trim()
    )
}
fn put(path: &std::path::Path, line: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if fs::metadata(path).is_ok_and(|m| m.len() > MOST) {
        fs::rename(path, path.with_file_name("journal-old.txt"))?;
    }
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)?;
    file.write_all(line.as_bytes())
}
pub fn note(words: &str) {
    let t = unsafe { GetLocalTime() };
    let time = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    if let Some(path) = path() {
        let _ = put(&path, &line(&time, words));
    }
}
/// The same words again and again say nothing new.
#[allow(dead_code)] // The host has no use for it.
pub fn once(words: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    if let Ok(mut last) = LAST.lock()
        && *last != words
    {
        words.clone_into(&mut last);
        note(words);
    }
}
unsafe extern "system" fn fallen(at: *const *const Record) -> i32 {
    unsafe {
        let r = &**at;
        let base = GetModuleHandleW(None).map_or(0, |h| h.0 as usize);
        let place = r.address.wrapping_sub(base);
        note(&format!("fell with {:08x} at +{place:x}", r.code));
    }
    // Windows goes on as it would have done.
    0
}
/// From now on the end of this program leaves a line, however it ends.
pub fn watch(who: &'static str) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location();
        let place = place.map_or_else(String::new, |l| format!("{}:{}", l.file(), l.line()));
        let words = info.payload();
        let words = words
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| words.downcast_ref::<String>().map(String::as_str));
        note(&format!(
            "{who} stopped at {place}: {}",
            words.unwrap_or("?")
        ));
        before(info);
    }));
    unsafe { SetUnhandledExceptionFilter(Some(fallen)) };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_stays_a_line_and_the_file_stays_small() {
        let long = line("T", &format!("a\r\nb{}", "x".repeat(900)));
        assert_eq!(long.matches('\n').count(), 1);
        assert!(long.len() < 300 && long.contains("a  b"));
        let folder = std::env::temp_dir().join(format!("aether-journal-{}", std::process::id()));
        let path = folder.join("journal.txt");
        for _ in 0..400 {
            put(&path, &long).unwrap();
        }
        assert!(fs::metadata(&path).unwrap().len() <= MOST + 300);
        assert!(path.with_file_name("journal-old.txt").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
