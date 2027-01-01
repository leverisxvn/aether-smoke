//! Pinned launch targets use the same validation as workspaces. Never save arguments or titles.
use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use workspace::desk_store::{Key, reopen};
const CAP: usize = 5;
const TAG: &str = "Aether.Shelf.1";
#[derive(Clone, Serialize, Deserialize)]
struct Pin {
    key: Key,
    seal: Vec<u8>,
}
impl Pin {
    fn new(key: Key) -> Option<Self> {
        let seal = reopen::receipt(&key).filter(|_| resources::local(&key.exe))?;
        Some(Self { key, seal })
    }
}
#[derive(Default)]
pub(super) struct Shelf {
    file: Option<PathBuf>,
    pins: Vec<Pin>,
    live: Vec<(arrange::Owner, Key)>,
}
impl Shelf {
    pub(super) fn load(&mut self, file: PathBuf) {
        if matches!(file.try_exists(), Ok(false)) {
            self.file = Some(file);
            return;
        }
        if !fs::metadata(&file).is_ok_and(|m| m.len() <= 65536) {
            return;
        }
        let Some(raw) = fs::read(&file)
            .ok()
            .and_then(|b| reopen::protect(&b, false))
        else {
            return;
        };
        let Ok((tag, pins)) = serde_json::from_slice::<(String, Vec<Pin>)>(&raw) else {
            return;
        };
        if tag == TAG
            && pins.len() <= CAP
            && pins
                .iter()
                .all(|p| reopen::decode(&p.key, &p.seal).is_some() && resources::local(&p.key.exe))
        {
            self.file = Some(file);
            self.pins = pins;
            self.refresh();
        }
    }
    fn commit(&mut self, next: Vec<Pin>) -> bool {
        let Some(file) = &self.file else { return false };
        if next.len() > CAP {
            return false;
        }
        if next.is_empty() {
            if fs::remove_file(file).is_err() && !matches!(file.try_exists(), Ok(false)) {
                return false;
            }
        } else {
            let Some(data) = serde_json::to_vec(&(TAG, &next))
                .ok()
                .and_then(|v| reopen::protect(&v, true))
                .filter(|v| v.len() <= 65536)
            else {
                return false;
            };
            let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
            if !file
                .parent()
                .is_some_and(|dir| fs::create_dir_all(dir).is_ok())
                || fs::write(&tmp, data)
                    .and_then(|_| fs::rename(&tmp, file))
                    .is_err()
            {
                let _ = fs::remove_file(tmp);
                return false;
            }
        }
        self.pins = next;
        true
    }
    pub(super) fn refresh(&mut self) {
        self.live.clear();
        if self.pins.is_empty() {
            return;
        }
        for e in windows_now() {
            if let Action::Window(h) = e.action
                && let Some(o) = arrange::Owner::inspect(h)
                && let Some(key) = Key::read(o)
                && self.pins.iter().any(|p| p.key.program(&key))
            {
                self.live.push((o, key));
            }
        }
    }
    pub(super) fn paths(&self) -> impl Iterator<Item = &str> {
        self.pins.iter().map(|p| p.key.exe.as_str())
    }
    /// The same programs as something that has a name and a picture.
    pub(super) fn faces(&self) -> impl Iterator<Item = String> + '_ {
        self.pins.iter().map(|p| p.key.face())
    }
    pub(super) fn name(&self, i: usize) -> String {
        self.pins.get(i).map_or(String::new(), |p| {
            face_name(&p.key.face()).unwrap_or_else(|| "Ứng dụng".into())
        })
    }
    pub(super) fn key(&self, i: usize) -> Option<&Key> {
        self.pins.get(i).map(|p| &p.key)
    }
    /// Whether it stands in the dock. None for what cannot stand there.
    pub(super) fn holds(&self, key: &Key) -> Option<bool> {
        if self.pins.iter().any(|p| p.key.program(key)) {
            return Some(true);
        }
        (self.file.is_some() && self.launch(key).is_some()).then_some(false)
    }
    /// How to start one more of it, without its arguments and its documents.
    pub(super) fn launch(&self, key: &Key) -> Option<reopen::Launch> {
        if let Some(pin) = self.pins.iter().find(|p| p.key.program(key)) {
            return reopen::decode(&pin.key, &pin.seal);
        }
        resources::local(&key.exe)
            .then(|| reopen::receipt(key))
            .flatten()
            .and_then(|seal| reopen::decode(key, &seal))
    }
    pub(super) fn windows(&self, i: usize) -> impl Iterator<Item = arrange::Owner> + '_ {
        self.live
            .iter()
            .filter(move |(_, k)| self.pins.get(i).is_some_and(|p| p.key.program(k)))
            .map(|(o, _)| *o)
    }
    /// Puts a program into the dock, or takes it out.
    pub(super) fn toggle(
        &mut self,
        mut key: Key,
    ) -> std::result::Result<&'static str, &'static str> {
        key.caption = 0;
        let mut next = self.pins.clone();
        let msg = if let Some(i) = next.iter().position(|p| p.key.program(&key)) {
            next.remove(i);
            "Đã bỏ ghim"
        } else {
            if next.len() == CAP {
                return Err("Đã đủ 5 ứng dụng");
            }
            next.push(Pin::new(key).ok_or("Không hỗ trợ ghim")?);
            "Đã ghim ứng dụng"
        };
        if !self.commit(next) {
            return Err("Không lưu được");
        }
        self.refresh();
        Ok(msg)
    }
    /// The row as somebody has put it together by hand. Nothing gets lost by it:
    /// all that was pinned has to be there.
    pub(super) fn line_up(&mut self, faces: &[String]) -> std::result::Result<(), &'static str> {
        let mut next: Vec<Pin> = Vec::new();
        for face in faces {
            let known = self.pins.iter().find(|p| p.key.face() == *face).cloned();
            let made = || {
                let key = match face.strip_prefix(crate::actions::STORE) {
                    Some(id) => Key::package(id),
                    None if face.starts_with(crate::suite::OWN) => Key::own(face),
                    None => Some(Key::at(face.clone())),
                };
                key.and_then(Pin::new)
            };
            let pin = known.or_else(made).ok_or("Không hỗ trợ ghim")?;
            if !next.iter().any(|p| p.key.program(&pin.key)) {
                next.push(pin);
            }
        }
        let there = |p: &Pin| next.iter().any(|n| n.key.program(&p.key));
        if !self.pins.iter().all(there) || !self.commit(next) {
            return Err("Không lưu được");
        }
        self.refresh();
        Ok(())
    }
}
/// The name under which a person knows a program.
pub(super) fn face_name(face: &str) -> Option<String> {
    if let Some(i) = crate::suite::which(face) {
        return Some(crate::words::say(crate::suite::ALL[i].name).into_owned());
    }
    if face.starts_with(crate::actions::STORE) {
        return portals::store_name(face);
    }
    let name = std::path::Path::new(face).file_stem()?.to_string_lossy();
    // Keys are kept in small letters. A name is not.
    let mut letters = name.chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}
// When cycling, use a stable order. Z order changes after every activation.
fn cycle(list: &[arrange::Owner], front: Option<arrange::Owner>) -> arrange::Owner {
    let Some(active) = front.filter(|o| list.contains(o)) else {
        return list[0];
    };
    *list
        .iter()
        .min_by_key(|o| (o.hwnd.0 <= active.hwnd.0, o.hwnd.0))
        .unwrap()
}
impl State {
    pub(super) fn open_pin(&mut self, i: usize, new: bool, now: Instant) {
        self.shelf.refresh();
        let Some(pin) = self.shelf.pins.get(i) else {
            return;
        };
        let list: Vec<_> = self.shelf.windows(i).filter(|o| o.current()).collect();
        if !new && !list.is_empty() {
            let h = cycle(&list, self.foreground).hwnd;
            if !activate(&Action::Window(h)) {
                self.pending_activation = Some((h, now + Duration::from_millis(600)));
            }
        } else if !reopen::decode(&pin.key, &pin.seal).is_some_and(|a| a.run()) {
            self.notice("Cần ghim lại ứng dụng")
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycle_after_z_order_changes() {
        let [a, b, c] = [1, 2, 3].map(arrange::Owner::demo);
        assert!(cycle(&[a, b, c], None) == a);
        let second = cycle(&[a, b, c], Some(a));
        let third = cycle(&[second, a, if second == b { c } else { b }], Some(second));
        assert!(a != second && second != third && third != a);
        assert!(cycle(&[third, second, a], Some(third)) == a);
    }
}
