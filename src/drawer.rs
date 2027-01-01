//! What lies in a folder, and names that Windows allows.
use super::*;
use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::SystemTime,
};
pub(super) type Rows = Vec<(Entry, u64, Option<SystemTime>)>;
pub(super) fn valid(p: &Path) -> bool {
    p.to_str().is_some_and(resources::local)
        && p.ancestors()
            .all(|a| fs::symlink_metadata(a).is_ok_and(|m| m.file_attributes() & 1024 == 0))
}
pub(super) fn leaf(n: &str) -> bool {
    let stem = n
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    !n.is_empty()
        && !n.ends_with(['.', ' '])
        && !n
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
        })
}
pub(super) fn list(dir: Option<&Path>) -> io::Result<Rows> {
    let paths = if let Some(p) = dir {
        if !valid(p) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if p.ends_with(BIN) {
            return thrown(p);
        }
        fs::read_dir(p)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .take(8001)
            .collect::<Vec<_>>()
    } else {
        let mut v = resources::roots();
        for disk in b'C'..=b'Z' {
            let root = format!("{}:\\", disk as char);
            if resources::local(&root) {
                v.push(root.into())
            }
        }
        v
    };
    let mut rows = vec![];
    for p in paths {
        let Ok(m) = fs::symlink_metadata(&p) else {
            continue;
        };
        if m.file_attributes() & (2 | 4 | 1024) != 0 && p.parent().is_some() {
            continue;
        }
        let Some(path) = p.to_str() else { continue };
        if p.ends_with(BIN) {
            continue;
        }
        let name = p.file_name().and_then(|v| v.to_str()).unwrap_or(path);
        rows.push((
            Entry::new(
                name,
                if m.is_dir() { "Thư mục" } else { "Tệp" },
                Action::Resource(path.to_owned()),
            ),
            m.len(),
            m.modified().ok(),
        ));
    }
    rows.sort_by_cached_key(|(e, _, _)| (e.kind != "Thư mục", e.name.to_lowercase()));
    let bin = dir.map(|d| d.join(BIN)).filter(|b| b.is_dir());
    if let Some(bin) = bin
        && thrown(&bin).is_ok_and(|r| !r.is_empty())
    {
        let action = Action::Resource(bin.to_string_lossy().into_owned());
        let row = Entry::new("Thùng rác cũ của Aether", "Thư mục", action);
        rows.push((row, 0, None));
    }
    Ok(rows)
}
/// Before 1.6 Aether had a bin of its own in every folder it threw something out of.
/// Nothing is put there any more, but what lies in one can still be taken out.
const BIN: &str = ".AetherTrash";
fn thrown(bin: &Path) -> io::Result<Rows> {
    let numbered = |p: &PathBuf| {
        let name = p.file_name().and_then(|n| n.to_str());
        let number = |n: &str| n.len() == 24 && n.bytes().all(|b| b.is_ascii_digit());
        name.is_some_and(number) && valid(p) && p.is_dir()
    };
    let dirs = fs::read_dir(bin)?.flatten().map(|e| e.path());
    let mut dirs: Vec<_> = dirs.filter(numbered).collect();
    dirs.sort();
    let mut rows = vec![];
    for item in dirs.iter().rev().flat_map(fs::read_dir).flatten().flatten() {
        let path = item.path();
        let Ok(m) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !valid(&path) || rows.len() > 8000 {
            continue;
        }
        let entry = Entry::new(
            item.file_name().to_string_lossy(),
            if m.is_dir() { "Thư mục" } else { "Tệp" },
            Action::Resource(path.to_string_lossy().into_owned()),
        );
        rows.push((entry, m.len(), m.modified().ok()));
    }
    Ok(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_special_names() {
        for bad in [
            "", ".", "a.", "a ", "a/b", "CON", "con.txt", "LPT1.a", "a\nb",
        ] {
            assert!(!leaf(bad), "{bad:?}");
        }
        for good in ["Kế hoạch.txt", "COM10", ".cấu hình", "a b"] {
            assert!(leaf(good), "{good}");
        }
    }
    #[test]
    fn what_lies_in_an_old_bin_is_still_found() {
        let dir = std::env::temp_dir().join(format!("AetherBin-{}", std::process::id()));
        let batch = dir.join(BIN).join("0".repeat(24));
        fs::create_dir_all(&batch).unwrap();
        fs::create_dir(dir.join("Ảnh")).unwrap();
        let names = |rows: Rows| rows.into_iter().map(|r| r.0.name).collect::<Vec<_>>();
        // An empty bin is not worth a word.
        assert_eq!(names(list(Some(&dir)).unwrap()), ["Ảnh"]);
        fs::write(batch.join("cũ.txt"), "x").unwrap();
        fs::write(dir.join(BIN).join("không phải của ta"), "x").unwrap();
        assert_eq!(names(list(Some(&dir)).unwrap()).len(), 2);
        assert_eq!(names(list(Some(&dir.join(BIN))).unwrap()), ["cũ.txt"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
