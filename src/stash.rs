//! File references only. Removing an entry never touches its source.
use super::*;
use std::{fs, path::PathBuf};
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use workspace::desk_store::reopen::protect;
pub(super) const LIMIT: usize = 32;
const TAG: &str = "Aether.Stash.1";
#[derive(Default)]
pub(super) struct Stash {
    file: Option<PathBuf>,
    items: Vec<String>,
}
impl Stash {
    pub(super) fn load(&mut self, file: PathBuf) {
        let Ok(meta) = fs::metadata(&file) else {
            if !file.exists() {
                self.file = Some(file)
            }
            return;
        };
        if meta.len() > 32768 {
            return;
        }
        let Some(data) = fs::read(&file).ok().and_then(|v| protect(&v, false)) else {
            return;
        };
        let Ok((tag, items)) = serde_json::from_slice::<(String, Vec<String>)>(&data) else {
            return;
        };
        if tag == TAG && items.len() <= LIMIT && items.iter().all(|s| resources::local(s)) {
            self.file = Some(file);
            self.items = items;
        }
    }
    fn commit(&mut self, items: Vec<String>) -> bool {
        let Some(file) = &self.file else { return false };
        if items.is_empty() {
            if fs::remove_file(file).is_err() && file.exists() {
                return false;
            }
        } else {
            let Some(data) = serde_json::to_vec(&(TAG, &items))
                .ok()
                .filter(|b| b.len() <= 31000)
                .and_then(|b| protect(&b, true))
            else {
                return false;
            };
            let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
            if !file.parent().is_some_and(|p| fs::create_dir_all(p).is_ok())
                || fs::write(&tmp, data)
                    .and_then(|_| fs::rename(&tmp, file))
                    .is_err()
            {
                let _ = fs::remove_file(tmp);
                return false;
            }
        }
        self.items = items;
        true
    }
    fn add(&mut self, paths: Vec<String>) -> Result<usize, &'static str> {
        if paths.is_empty()
            || paths.len() > LIMIT
            || paths
                .iter()
                .any(|p| !resources::local(p) || resources::kind(p).is_none())
        {
            return Err("Chọn tài liệu hoặc thư mục trên máy");
        }
        let mut items = self.items.clone();
        let before = items.len();
        for path in paths.into_iter().rev() {
            items.retain(|s| !s.eq_ignore_ascii_case(&path));
            items.insert(0, path);
        }
        if items.len() > LIMIT {
            return Err("Khay tối đa 32 mục");
        }
        let count = items.len() - before;
        self.commit(items)
            .then_some(count)
            .ok_or("Không thể lưu khay")
    }
    pub(super) fn count(&self) -> usize {
        self.items.len()
    }
    pub(super) fn paths(&self) -> &[String] {
        &self.items
    }
    pub(super) fn preview(&mut self, names: &[&str]) {
        if self.file.is_none() {
            self.items = names
                .iter()
                .map(|name| format!(r"C:\Studio\Aether\{name}"))
                .collect();
        }
    }
    pub(super) fn find(&self, q: &str) -> Vec<Entry> {
        filter_titles(
            q,
            &self
                .items
                .iter()
                .cloned()
                .map(resources::entry)
                .collect::<Vec<_>>(),
        )
    }
}
impl State {
    /// Keeps files in the tray. They stay where they are.
    pub(super) fn keep_files(&mut self, paths: Vec<String>) {
        match self.stash.add(paths) {
            Ok(0) => self.notice("Đã có trong khay"),
            Ok(_) => self.notice("Đã giữ trong khay"),
            Err(msg) => self.notice(msg),
        }
    }
    /// Files that were let go on the strip. False when there was nothing in it.
    pub(super) fn take_drop(&mut self, w: WPARAM) -> bool {
        let drop = HDROP(w.0 as isize);
        let mut paths = Vec::new();
        unsafe {
            let n = DragQueryFileW(drop, u32::MAX, None);
            if n <= LIMIT as u32 {
                for i in 0..n {
                    let len = DragQueryFileW(drop, i, None);
                    if !(1..=4096).contains(&len) {
                        paths.clear();
                        break;
                    }
                    let mut buf = vec![0; len as usize + 1];
                    if DragQueryFileW(drop, i, Some(&mut buf)) != len {
                        paths.clear();
                        break;
                    }
                    let Ok(p) = String::from_utf16(&buf[..len as usize]) else {
                        paths.clear();
                        break;
                    };
                    paths.push(p);
                }
            }
            DragFinish(drop);
        }
        if paths.is_empty() {
            return false;
        }
        self.keep_files(paths);
        true
    }
    pub(super) fn remove_stash(&mut self, path: &str) {
        let mut next = self.stash.items.clone();
        next.retain(|s| s != path);
        let done = self.stash.commit(next);
        self.notice(if done {
            "Đã gỡ · Tệp gốc vẫn còn"
        } else {
            "Chưa gỡ được"
        });
    }
    pub(super) fn copy_stash(&mut self, hwnd: HWND, paths: &[&str]) {
        let there = |p: &&str| resources::local(p) && resources::kind(p).is_some();
        if paths.is_empty() || !paths.iter().all(there) {
            self.notice("Kiểm tra lại tệp gốc");
            return;
        }
        self.notice(match copy_files(hwnd, paths) {
            Ok(_) if paths.len() == 1 => "Đã chép tệp",
            Ok(_) => "Đã chép nhóm tệp",
            Err(_) => "Clipboard đang bận",
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sealed_stash_transaction() {
        let dir = std::env::temp_dir().join(format!("AetherStash-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kế hoạch.txt");
        fs::write(&path, "source").unwrap();
        let name = path.to_str().unwrap().to_string();
        let file = dir.join("stash.bin");
        let mut stash = Stash::default();
        stash.load(file.clone());
        assert_eq!(stash.add(vec![name.clone(), name.clone()]), Ok(1));
        assert!(
            stash
                .add(vec![name.clone(), "https://example.org".into()])
                .is_err()
        );
        assert!(!String::from_utf8_lossy(&fs::read(&file).unwrap()).contains("hoạch"));
        let mut state = State::default();
        state.stash.load(file.clone());
        assert_eq!(state.stash.find("ke hoach").len(), 1);
        use windows::Win32::System::Memory::*;
        let data = drop_payload(&[&name, dir.to_str().unwrap()]);
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).unwrap();
            let dst = GlobalLock(mem).cast::<u16>();
            assert!(!dst.is_null());
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
            let _ = GlobalUnlock(mem);
            assert!(state.take_drop(WPARAM(mem.0 as usize)));
        }
        let rows = state.stash.find("");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "kế hoạch.txt");
        for (left, row) in [1, 0].into_iter().zip(rows) {
            let Action::Resource(path) = row.action else {
                panic!("not a file")
            };
            state.remove_stash(&path);
            assert_eq!(state.stash.count(), left);
        }
        assert!(!file.exists());
        assert_eq!(fs::read_to_string(&path).unwrap(), "source");
        fs::write(&file, b"corrupt").unwrap();
        let mut locked = Stash::default();
        locked.load(file.clone());
        assert!(locked.add(vec![name]).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"corrupt");
        fs::remove_file(file).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
