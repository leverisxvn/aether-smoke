//! Explicit, local resources. Never interpret a search string as a command.
use super::*;
use std::path::{Path, PathBuf};
use windows::{
    Win32::UI::Shell::*,
    core::{Interface, VARIANT},
};
pub fn web(s: &str) -> bool {
    let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
        && host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-:".contains(&c))
        && s.len() <= 4096
        && !s.contains(['"', '\\', '<', '>'])
        && !s.contains(|c: char| c.is_control() || c.is_whitespace())
}
/// The path of something on a disk of this computer.
pub(super) fn local(s: &str) -> bool {
    plain(s) && kind_of_drive(s) == 3
}
/// The same, or on a stick or a card in it.
pub(super) fn near(s: &str) -> bool {
    plain(s) && matches!(kind_of_drive(s), 2 | 3)
}
fn kind_of_drive(s: &str) -> u32 {
    let drive = windows::core::HSTRING::from(&s[..3]);
    unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(&drive) }
}
fn plain(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && &b[1..3] == b":\\"
        && !s[3..].contains([':', '/', '"', '\0'])
        && (s.len() == 3
            || s[3..]
                .split('\\')
                .all(|p| !p.is_empty() && !p.ends_with([' ', '.'])))
}
pub(super) fn document(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "pdf"
            | "txt"
            | "md"
            | "csv"
            | "docx"
            | "xlsx"
            | "pptx"
            | "odt"
            | "ods"
            | "odp"
            | "rtf"
            | "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "bmp"
            | "gif"
            | "mp3"
            | "flac"
            | "wav"
            | "mp4"
            | "mkv"
            | "mov"
            | "epub"
    )
}
pub fn kind(s: &str) -> Option<&'static str> {
    if web(s) {
        return Some("Trang web");
    }
    if !local(s) {
        return None;
    }
    let p = Path::new(s);
    if p.is_dir() {
        Some("Thư mục")
    } else if document(p) && p.is_file() {
        Some("Tài liệu")
    } else {
        None
    }
}
pub fn open(s: &str) -> bool {
    // A folder opens in Aether's own window, when that is there.
    let own = local(s) && Path::new(s).is_dir() && crate::suite::open("files", Some(Path::new(s)));
    own || kind(s).is_some() && activate(&Action::Open(s.into()))
}
pub fn parse(t: &str) -> Option<Vec<String>> {
    let values = t
        .lines()
        .map(|s| s.trim().trim_matches('"'))
        .filter(|s| !s.is_empty())
        .take(33)
        .collect::<Vec<_>>();
    if values.is_empty()
        || values.len() > 32
        || t.len() > 24000
        || values.iter().any(|s| kind(s).is_none())
    {
        return None;
    }
    Some(values.into_iter().map(String::from).collect())
}
pub fn entry(s: String) -> Entry {
    let name = Path::new(&s)
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or(&s);
    let k = kind(&s).unwrap_or("Không tìm thấy");
    Entry::new(
        if web(&s) { s.clone() } else { name.to_owned() },
        k,
        Action::Resource(s),
    )
}
/// Only query a selected Office editing surface, never the global ActiveDocument.
pub fn office(hwnd: HWND, class: &str) -> Option<String> {
    use windows::Win32::UI::Accessibility::AccessibleObjectFromWindow;
    use windows::core::{BSTR, GUID, PCWSTR, w};
    struct Target {
        class: &'static str,
        child: HWND,
    }
    unsafe extern "system" fn find(h: HWND, param: LPARAM) -> BOOL {
        unsafe {
            let target = &mut *(param.0 as *mut Target);
            let mut buf = [0; 64];
            let n = GetClassNameW(h, &mut buf);
            if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == target.class {
                target.child = h;
                return BOOL(0);
            }
            BOOL(1)
        }
    }
    fn property(obj: &IDispatch, name: PCWSTR) -> Option<VARIANT> {
        let mut id = 0;
        let mut out = VARIANT::default();
        unsafe {
            obj.GetIDsOfNames(&GUID::zeroed(), &name, 1, 1033, &mut id)
                .ok()?;
            obj.Invoke(
                id,
                &GUID::zeroed(),
                1033,
                DISPATCH_PROPERTYGET,
                &DISPPARAMS::default(),
                Some(&mut out),
                None,
                None,
            )
            .ok()?;
        }
        Some(out)
    }
    let (child, member) = match class {
        "OpusApp" => ("_WwG", w!("Document")),
        "XLMAIN" => ("EXCEL7", w!("Parent")),
        _ => return None,
    };
    let mut target = Target {
        class: child,
        child: HWND(0),
    };
    let window = unsafe {
        let _ = EnumChildWindows(
            hwnd,
            Some(find),
            LPARAM((&mut target as *mut Target) as isize),
        );
        if target.child.0 == 0 {
            return None;
        }
        let mut raw = std::ptr::null_mut();
        AccessibleObjectFromWindow(
            target.child,
            OBJID_NATIVEOM.0 as u32,
            &IDispatch::IID,
            &mut raw,
        )
        .ok()?;
        if raw.is_null() {
            return None;
        }
        IDispatch::from_raw(raw)
    };
    let doc = IDispatch::try_from(&property(&window, member)?).ok()?;
    let path = BSTR::try_from(&property(&doc, w!("FullName"))?)
        .ok()?
        .to_string();
    (kind(&path) == Some("Tài liệu")).then_some(path)
}
pub fn explorer() -> Vec<(HWND, String)> {
    unsafe {
        let Ok(list): windows::core::Result<IShellWindows> =
            CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)
        else {
            return vec![];
        };
        (0..list.Count().unwrap_or(0).min(128))
            .filter_map(|i| {
                let d = list.Item(&VARIANT::from(i)).ok()?;
                let hwnd = HWND(d.cast::<IWebBrowser2>().ok()?.HWND().ok()?.0);
                let browser: IShellBrowser = d
                    .cast::<IServiceProvider>()
                    .ok()?
                    .QueryService(&SID_STopLevelBrowser)
                    .ok()?;
                let view: IFolderView = browser.QueryActiveShellView().ok()?.cast().ok()?;
                let folder: IPersistFolder2 = view.GetFolder().ok()?;
                let id = folder.GetCurFolder().ok()?;
                if id.is_null() {
                    return None;
                }
                let mut buf = [0; 260];
                let ok = SHGetPathFromIDListW(id, &mut buf).as_bool();
                CoTaskMemFree(Some(id.cast()));
                if !ok {
                    return None;
                }
                let s = String::from_utf16(&buf[..buf.iter().position(|&c| c == 0)?]).ok()?;
                local(&s).then_some((hwnd, s))
            })
            .collect()
    }
}
pub(super) fn desktop_path() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DONT_VERIFY, None).ok()?;
        let path = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        path.filter(|s| local(s)).map(PathBuf::from)
    }
}
pub(super) fn roots() -> Vec<PathBuf> {
    known().into_iter().flatten().collect()
}
/// Desktop, documents, downloads, pictures, music, films, where they are local.
pub(super) fn known() -> [Option<PathBuf>; 6] {
    unsafe {
        [
            FOLDERID_Desktop,
            FOLDERID_Documents,
            FOLDERID_Downloads,
            FOLDERID_Pictures,
            FOLDERID_Music,
            FOLDERID_Videos,
        ]
        .map(|id| {
            let p = SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY, None).ok()?;
            let path = p.to_string().ok();
            CoTaskMemFree(Some(p.0.cast()));
            path.filter(|s| local(s)).map(PathBuf::from)
        })
    }
}
pub fn category(path: &str, kind: &str) -> &'static str {
    if kind == "Thư mục" {
        return "folder";
    }
    match Path::new(path)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" => "image",
        "mp3" | "flac" | "wav" => "audio",
        "mp4" | "mov" | "mkv" => "video",
        _ => "doc",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_groups_and_unsafe_paths() {
        assert_eq!(
            parse("https://example.test/a?x#b\r\nhttp://localhost:3000/path")
                .unwrap()
                .len(),
            2
        );
        for v in [
            "file:///c:/a.exe",
            "https://user:secret@host/a",
            "javascript:alert(0)",
            "https://host/a\nnot-a-link",
            "https://host/\"test",
            r"C:\Windows\System32\cmd.exe",
            r"C:\Windows\..\Windows",
            r"\\server\share\a.txt",
        ] {
            assert!(parse(v).is_none(), "{v}")
        }
        assert!(parse(&"https://example.test\n".repeat(33)).is_none());
    }
    #[test]
    fn a_group_of_pages_is_kept() {
        let mut state = State::default();
        state.add_clip("https://example.test/a\nhttps://example.test/b".into());
        let group = state.clips[0].name.clone();
        assert_eq!(state.clips[0].kind, "Nhóm tab");
        state.pin_clip(&group);
        for i in 0..40 {
            state.add_clip(format!("entry {i}"))
        }
        assert_eq!(state.clips.len(), 24);
        assert_eq!(state.clips[0].kind, "Đã ghim");
        state.pin_clip(&group);
        assert_eq!(state.clip_matches("example")[0].kind, "Nhóm tab");
    }
    #[test]
    #[ignore = "requires isolated Explorer fixture"]
    fn explorer_probe() {
        let Ok(path) = std::env::var("AETHER_FIXTURE_FOLDER") else {
            return;
        };
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() }
        assert!(
            explorer()
                .iter()
                .any(|(_, s)| s.eq_ignore_ascii_case(&path))
        );
        unsafe { CoUninitialize() }
    }
}
