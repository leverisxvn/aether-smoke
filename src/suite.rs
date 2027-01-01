//! The apps of Aether, as the shell knows them and as they know themselves. They are one
//! program beside this one. To the shell each is an app of its own, with a name such as
//! `aether:files` where others have a path.
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
    core::{PCWSTR, w},
};

pub const OWN: &str = "aether:";
const FILE: &str = "Aether App.exe";
const CLASS: PCWSTR = w!("AetherApp");
const MARK: PCWSTR = w!("Aether.App");
pub struct One {
    pub kind: &'static str,
    pub name: &'static str,
    /// What somebody may write who looks for it.
    pub words: &'static str,
}
/// Their order is that of their marks in `emblem`, and nothing may change it: icons
/// are found by number.
pub const ALL: [One; 8] = [
    One {
        kind: "files",
        name: "Tệp",
        words: "tep files file explorer thu muc folder quan ly tep aether",
    },
    One {
        kind: "tasks",
        name: "Máy",
        words: "may machine task manager quan ly tac vu tien trinh process cpu ram khoi dong startup dich vu services dang giu tep aether",
    },
    One {
        kind: "notes",
        name: "Giấy",
        words: "giay paper papers notepad text editor ghi chu soan thao van ban aether",
    },
    One {
        kind: "look",
        name: "Ảnh",
        words: "anh photos pictures image viewer xem anh hinh aether",
    },
    One {
        kind: "book",
        name: "PDF",
        words: "pdf reader doc sach tai lieu aether",
    },
    One {
        kind: "play",
        name: "Phim",
        words: "phim film films video player media music xem phim nghe nhac aether",
    },
    One {
        kind: "record",
        name: "Quay",
        words: "quay record screen recorder quay man hinh game bar aether",
    },
    One {
        kind: "sum",
        name: "Tính",
        words: "tinh may tinh bo tui calculator calc sums doi don vi convert unit phep tinh aether",
    },
];
/// The number of the app with a name like `aether:files`.
pub fn which(face: &str) -> Option<usize> {
    let kind = face.strip_prefix(OWN)?;
    ALL.iter().position(|o| o.kind == kind)
}
/// What one may write to find this one.
pub fn words(face: &str) -> Option<&'static str> {
    which(face).map(|i| ALL[i].words)
}
pub fn face(i: usize) -> String {
    format!("{OWN}{}", ALL[i].kind)
}
pub fn exe() -> Option<&'static Path> {
    static AT: OnceLock<Option<PathBuf>> = OnceLock::new();
    AT.get_or_init(|| {
        let at = std::env::current_exe().ok()?.with_file_name(FILE);
        at.is_file().then_some(at)
    })
    .as_deref()
}
/// Opens one of them, with something in it or without.
pub fn open(kind: &str, what: Option<&Path>) -> bool {
    use std::{os::windows::process::CommandExt, process::*};
    let Some(exe) = exe() else { return false };
    let mut run = Command::new(exe);
    run.arg(kind).args(what);
    if let Some(dir) = exe.parent() {
        run.current_dir(dir);
    }
    let made = run
        .creation_flags(0x0800_0000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(child) = &made {
        // The hand was here a moment ago. It goes along to the new window.
        let _ = unsafe { AllowSetForegroundWindow(child.id()) };
    }
    made.is_ok()
}
/// A window says which app it is.
pub fn sign(window: HWND, kind: &str) {
    if let Some(i) = ALL.iter().position(|o| o.kind == kind) {
        let _ = unsafe { SetPropW(window, MARK, HANDLE(i as isize + 1)) };
    }
}
pub fn unsign(window: HWND) {
    let _ = unsafe { RemovePropW(window, MARK) };
}
pub fn of(window: HWND) -> Option<usize> {
    unsafe {
        let mut class = [0u16; 16];
        let n = GetClassNameW(window, &mut class).max(0) as usize;
        if class[..n] != *CLASS.as_wide() {
            return None;
        }
        let i = GetPropW(window, MARK).0;
        (1..=ALL.len() as isize)
            .contains(&i)
            .then(|| i as usize - 1)
    }
}
/// Its icon for those who want one of Windows. Who takes it destroys it.
pub fn icon(i: usize, n: usize) -> Option<HICON> {
    let mut dots = crate::emblem::app(i, n);
    for d in &mut dots {
        // Colours are not multiplied by alpha in an icon.
        let a = *d >> 24;
        let g = ((*d & 255) * 255).checked_div(a).unwrap_or(0).min(255);
        *d = (a << 24) | (g * 0x0001_0101);
    }
    unsafe {
        let color = CreateBitmap(n as i32, n as i32, 1, 32, Some(dots.as_ptr().cast()));
        let mask = CreateBitmap(n as i32, n as i32, 1, 1, None);
        let made = CreateIconIndirect(&ICONINFO {
            fIcon: TRUE,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        });
        let _ = DeleteObject(color);
        let _ = DeleteObject(mask);
        made.ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_app_has_a_name_and_a_picture_of_its_own() {
        let mut seen = vec![];
        for (i, one) in ALL.iter().enumerate() {
            assert_eq!(which(&face(i)), Some(i));
            assert!(!one.name.is_empty() && one.words.is_ascii());
            let art = crate::emblem::app(i, 48);
            assert_eq!(art[0], 0, "nothing at the corner");
            assert!(
                art.iter().filter(|d| **d & 255 > 200).count() > 60,
                "{}",
                one.kind
            );
            assert!(!seen.contains(&art));
            seen.push(art);
            let h = icon(i, 48).expect("icon");
            let _ = unsafe { DestroyIcon(h) };
        }
        assert_eq!(which("aether:cmd"), None);
        assert_eq!(which("files"), None);
    }
}
