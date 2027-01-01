//! Only explicitly retained clips are saved, encrypted for the current Windows user.
use super::*;
use std::{fs, path::PathBuf};
use workspace::desk_store::reopen::protect;
pub(super) const SAVED: &str = "Đã lưu trên máy";
impl State {
    pub(super) fn clip_matches(&self, q: &str) -> Vec<Entry> {
        let (scope, query) = match q.split_once(':') {
            Some((s @ ("pin" | "saved" | "link" | "file" | "calc" | "mail"), rest)) => (s, rest),
            _ => ("", q),
        };
        filter_titles(query, &self.clips)
            .into_iter()
            .filter(|e| {
                let t = e.name.trim();
                match scope {
                    "pin" => pinned(e),
                    "saved" => e.kind == SAVED,
                    "link" => t.lines().all(|s| resources::web(s.trim())),
                    "file" => t.as_bytes().get(1..3) == Some(b":\\"),
                    "calc" => calculation(t).is_some(),
                    "mail" => t.contains('@') && !t.contains(char::is_whitespace),
                    _ => true,
                }
            })
            .collect()
    }
    pub(super) fn load_pins(&mut self, path: PathBuf) {
        self.pins = Some(path.clone());
        if !fs::metadata(&path).is_ok_and(|m| m.len() <= 32768) {
            return;
        }
        let Some(data) = fs::read(path).ok().and_then(|b| protect(&b, false)) else {
            return;
        };
        let Ok((tag, names)) = serde_json::from_slice::<(String, Vec<String>)>(&data) else {
            return;
        };
        if tag != "Aether.Pins.1" || names.len() > 6 {
            return;
        }
        for t in names.into_iter().rev() {
            if !self.clips.iter().any(|e| e.name == t) {
                self.clips
                    .insert(0, Entry::new(t.clone(), SAVED, Action::Copy(t)))
            }
        }
    }
    pub(super) fn persist_pin(&self, add: Option<&str>, drop: Option<&str>) -> bool {
        let Some(path) = &self.pins else { return false };
        let values: Vec<_> = add
            .into_iter()
            .chain(
                self.clips
                    .iter()
                    .filter(|e| e.kind == SAVED && drop != Some(e.name.as_str()))
                    .map(|e| e.name.as_str()),
            )
            .collect();
        if values.is_empty() {
            return fs::remove_file(path).is_ok() || !path.exists();
        }
        let Some(bytes) = serde_json::to_vec(&("Aether.Pins.1", values))
            .ok()
            .filter(|v| v.len() <= 31000)
            .and_then(|v| protect(&v, true))
        else {
            return false;
        };
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let ok = path
            .parent()
            .is_some_and(|dir| fs::create_dir_all(dir).is_ok())
            && fs::write(&temp, bytes)
                .and_then(|_| fs::rename(&temp, path))
                .is_ok();
        if !ok {
            let _ = fs::remove_file(temp);
        }
        ok
    }
    pub(super) fn add_clip(&mut self, t: String) {
        let kind = if let Some(items) = resources::parse(&t) {
            if items.len() == 1 {
                resources::kind(&items[0]).unwrap_or("Văn bản")
            } else if items.iter().all(|s| resources::web(s)) {
                "Nhóm tab"
            } else {
                "Nhóm mục"
            }
        } else if calculation(&t).is_some() {
            "Phép tính"
        } else if t.contains('@') && !t.contains(char::is_whitespace) {
            "Email"
        } else if t.lines().count() > 1 {
            "Nhiều dòng"
        } else {
            "Văn bản"
        };
        if self.clips.iter().any(|e| e.name == t && pinned(e)) {
            return;
        }
        self.clips.retain(|e| e.name != t);
        let pos = self.clips.iter().take_while(|e| pinned(e)).count();
        self.clips
            .insert(pos, Entry::new(t.clone(), kind, Action::Copy(t)));
        self.clips.truncate(24);
    }
    /// Pinned until Aether ends, or as it was.
    pub(super) fn pin_clip(&mut self, name: &str) {
        let Some(row) = self.clips.iter().find(|e| e.name == name).cloned() else {
            return;
        };
        if pinned(&row) {
            if row.kind == SAVED && !self.persist_pin(None, Some(name)) {
                self.notice("Chưa xóa được bản lưu");
                return;
            }
            self.clips.retain(|e| e.name != name);
            self.add_clip(row.name);
        } else if self.full() {
            self.notice("Tối đa 6 mục ghim");
        } else {
            self.stick(Entry {
                kind: "Đã ghim",
                ..row
            });
        }
    }
    /// Pinned for good, sealed on this machine.
    pub(super) fn keep_clip(&mut self, name: &str) {
        let Some(row) = self.clips.iter().find(|e| e.name == name).cloned() else {
            return;
        };
        if row.kind == SAVED {
            self.pin_clip(name);
        } else if !pinned(&row) && self.full() {
            self.notice("Tối đa 6 mục ghim");
        } else if !self.persist_pin(Some(name), None) {
            self.notice("Không lưu được · tối đa 31 KB");
        } else {
            self.stick(Entry { kind: SAVED, ..row });
            self.notice("Đã lưu trên máy");
        }
    }
    fn full(&self) -> bool {
        self.clips.iter().filter(|e| pinned(e)).count() >= 6
    }
    fn stick(&mut self, row: Entry) {
        self.clips.retain(|e| e.name != row.name);
        self.clips.insert(0, row);
    }
    /// One clip less, wherever it was kept.
    pub(super) fn drop_clip(&mut self, name: &str) {
        let saved = |e: &Entry| e.name == name && e.kind == SAVED;
        if self.clips.iter().any(saved) && !self.persist_pin(None, Some(name)) {
            self.notice("Chưa xóa được bản lưu");
            return;
        }
        self.clips.retain(|e| e.name != name);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_pins_persist() {
        let path = std::env::temp_dir().join(format!("AetherPins-{}.bin", std::process::id()));
        let mut s = State::default();
        s.load_pins(path.clone());
        s.add_clip("Bản tạm".into());
        s.add_clip("https://example.test/a".into());
        s.keep_clip("https://example.test/a");
        assert_eq!(s.clip_matches("link:").len(), 1);
        assert!(!String::from_utf8_lossy(&fs::read(&path).unwrap()).contains("example.test"));
        let mut b = State::default();
        b.load_pins(path.clone());
        assert_eq!(b.clips.len(), 1);
        b.pin_clip("https://example.test/a");
        assert!(!path.exists());
        assert_eq!(b.clips.len(), 1);
    }
}
