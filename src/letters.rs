//! Letters from other programs of this account. The menu of a folder in Explorer sends
//! one, so that the folder is shown here. A letter can only show something: it never
//! opens a file, and what is not understood is thrown away.
use super::*;
use std::sync::Mutex;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;

/// A letter has come.
pub(super) const MAIL: u32 = WM_APP + 45;
/// What the sender writes on it, so that nothing else is taken for one.
const STAMP: usize = 0xae70;
/// Longer than any path, and no more of them than anybody can want.
const LONGEST: usize = 4096;
const MOST: usize = 16;
static BOX: Mutex<Vec<String>> = Mutex::new(vec![]);

#[derive(Debug, PartialEq)]
pub(super) enum Letter {
    /// Show the files in this folder.
    Folder(std::path::PathBuf),
}
impl Letter {
    fn read(text: &str) -> Option<Self> {
        let (kind, what) = text.split_once('\t')?;
        match kind {
            "folder" => folder(what).map(Self::Folder),
            _ => None,
        }
    }
}
/// A folder as Explorer writes it. The last sign of a drive swallows the quote behind it.
fn folder(name: &str) -> Option<std::path::PathBuf> {
    let name = name.trim().trim_end_matches('"');
    let name = match name.len() {
        2 => format!("{name}\\"),
        3 => name.into(),
        _ => name.trim_end_matches('\\').into(),
    };
    let path = std::path::PathBuf::from(&name);
    (resources::near(&name) && path.is_dir()).then_some(path)
}
/// Puts what came with a message into the box. True when it is a letter.
pub(super) fn drop_in(l: LPARAM) -> bool {
    if l.0 == 0 {
        return false;
    }
    // Windows has copied it here, and it stays until this returns.
    let data = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
    let size = data.cbData as usize;
    if data.dwData != STAMP || data.lpData.is_null() || size == 0 || size > LONGEST {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), size) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let Ok(mut all) = BOX.lock() else {
        return false;
    };
    if all.len() >= MOST {
        return false;
    }
    all.push(text.into());
    true
}
pub(super) fn collect() -> Vec<Letter> {
    let all = BOX.lock().map(|mut b| std::mem::take(&mut *b));
    let all = all.unwrap_or_default();
    all.iter().filter_map(|t| Letter::read(t)).collect()
}
/// Writes one to the Aether that runs on this desktop. False when there is none.
fn send(text: &str) -> bool {
    unsafe {
        let to = FindWindowW(w!("AetherBar"), None);
        if to.0 == 0 {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(to, Some(&mut pid));
        // Who was pressed may give the keyboard on.
        let _ = AllowSetForegroundWindow(pid);
        let data = COPYDATASTRUCT {
            dwData: STAMP,
            cbData: text.len() as u32,
            lpData: text.as_ptr().cast_mut().cast(),
        };
        let mut taken = 0;
        let how = SMTO_ABORTIFHUNG | SMTO_BLOCK;
        let at = LPARAM((&raw const data) as isize);
        SendMessageTimeoutW(to, WM_COPYDATA, WPARAM(0), at, how, 2000, Some(&mut taken)).0 != 0
            && taken != 0
    }
}
/// The folder this program was started with.
pub(super) fn asked() -> Option<String> {
    std::env::args().find_map(|a| Some(a.strip_prefix("--folder=")?.to_owned()))
}
/// Whether somebody has taken what this program was started for.
pub(super) fn delivered() -> bool {
    asked().is_some_and(|f| send(&format!("folder\t{f}")))
}
/// The same, from the host to the Aether that it has just started.
pub(super) fn first(bar: HWND) {
    if let Some(f) = asked()
        && let Ok(mut all) = BOX.lock()
    {
        all.push(format!("folder\t{f}"));
        let _ = unsafe { PostMessageW(bar, MAIL, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn post(stamp: usize, text: &[u8]) -> bool {
        let data = COPYDATASTRUCT {
            dwData: stamp,
            cbData: text.len() as u32,
            lpData: text.as_ptr().cast_mut().cast(),
        };
        drop_in(LPARAM((&raw const data) as isize))
    }
    #[test]
    fn only_a_folder_on_this_computer_is_shown() {
        let here = std::env::temp_dir();
        let here = here.to_str().unwrap().trim_end_matches('\\');
        assert!(folder(here).is_some());
        assert_eq!(folder(&format!("{here}\\")), folder(here));
        assert_eq!(folder("C:\""), folder("C:\\"));
        for no in [
            "",
            "C",
            "\\\\server\\room",
            "https://a.b/",
            "C:\\nowhere-at-all",
            "a",
        ] {
            assert_eq!(folder(no), None, "{no}");
        }
        assert_eq!(Letter::read("run\tC:\\"), None);
    }
    #[test]
    fn letters_are_taken_out_of_the_box_once() {
        assert!(!drop_in(LPARAM(0)));
        assert!(!post(1, b"folder\tC:\\") && !post(STAMP, b"") && !post(STAMP, &[0xff, 0xfe]));
        assert!(!post(STAMP, &[b'a'; LONGEST + 1]));
        assert!(post(STAMP, b"folder\tC:\\") && post(STAMP, b"nothing"));
        assert_eq!(collect(), [Letter::Folder("C:\\".into())]);
        assert!(collect().is_empty());
        let taken = (0..40).filter(|_| post(STAMP, b"nothing")).count();
        assert_eq!(taken, MOST);
        collect();
    }
}
