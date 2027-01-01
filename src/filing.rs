//! The panel of the files as a place to work in: rows that are meant together, names
//! that are written, and what the porter is asked to carry.
use super::*;
use crate::shell::porter::{self, Job};
use boards::{Naming, Tool};
use std::path::PathBuf;

const NOTHING: &str = "Chưa chọn tệp nào";
fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}
/// What is known of the work in this panel.
#[derive(Default)]
pub(super) struct Filing {
    /// By path, so that it survives a search and another page.
    marked: std::collections::BTreeSet<PathBuf>,
    anchor: Option<usize>,
    /// Whose name is written. None for a new folder.
    naming: Option<(Option<PathBuf>, Naming)>,
    cut: Vec<PathBuf>,
    /// To be shown as soon as the folder has been read again.
    fresh: Option<PathBuf>,
    /// The keyboard has chosen the row, not a hand that happens to be over it.
    pub keyed: bool,
    paste: bool,
    looked: Option<Instant>,
    pub grip: (i32, i32),
}
impl Panel {
    fn path(&self, i: usize) -> Option<PathBuf> {
        if self.kind == KEEP {
            return match &self.source.get(*self.visible.get(i)?)?.target {
                Target::App(path) if !path.is_empty() => Some(path.into()),
                _ => None,
            };
        }
        let item = self.folder.items.get(*self.visible.get(i)?)?;
        Some(item.path().to_owned())
    }
    /// The marked ones, or else the one that the keyboard is on.
    fn meant(&self) -> Vec<PathBuf> {
        if !self.filing.marked.is_empty() {
            return self.filing.marked.iter().cloned().collect();
        }
        match self.at(self.focus) {
            Some(Act::App(i) | Act::Mark(i)) => self.path(i).into_iter().collect(),
            _ => vec![],
        }
    }
    pub(super) fn files(&self, s: &State) -> boards::Files {
        let (f, w) = (&self.folder, &self.filing);
        let row = |&i: &usize| {
            let item = f.items.get(i)?;
            let name = if s.share {
                format!("Mục {}", i + 1)
            } else {
                item.name.clone()
            };
            Some(boards::Lying {
                name,
                note: item.note.clone(),
                folder: item.folder,
                marked: w.marked.contains(item.path()),
                faint: w.cut.iter().any(|p| p == item.path()),
            })
        };
        let (busy, undo) = porter::state();
        boards::Files {
            places: f.places.clone(),
            place: f.place(),
            title: if s.share { "Tệp".into() } else { f.title() },
            top: f.dir.parent().is_none(),
            ready: f.ready,
            rows: self.visible.iter().filter_map(row).collect(),
            marked: w.marked.len(),
            naming: w.naming.as_ref().map(|(_, n)| {
                let wide = island::span(&n.stem, 14, self.scale);
                Naming { wide, ..n.clone() }
            }),
            paste: w.paste,
            busy,
            undo,
        }
    }
    /// Nothing is meant any more, and nothing is written.
    pub(super) fn release(&mut self) {
        self.filing.marked.clear();
        (self.filing.anchor, self.filing.naming) = (None, None);
    }
    /// Another click takes it back. With Shift everything in between is meant.
    fn mark(&mut self, i: usize, range: bool) {
        let from = self.filing.anchor.filter(|_| range);
        if let Some(from) = from {
            for j in from.min(i)..=from.max(i) {
                let path = self.path(j);
                self.filing.marked.extend(path);
            }
            return;
        }
        self.filing.anchor = Some(i);
        if let Some(path) = self.path(i)
            && !self.filing.marked.remove(&path)
        {
            self.filing.marked.insert(path);
        }
    }
    /// True when a press on a row or its icon means it instead of opening it.
    pub(super) fn picks(&mut self, act: Act) -> bool {
        let (ctrl, shift) = (held(VK_CONTROL), held(VK_SHIFT));
        let i = match act {
            Act::Mark(i) => i,
            Act::App(i) if ctrl || shift || !self.filing.marked.is_empty() => i,
            _ => return false,
        };
        if self.kind != FILES {
            return false;
        }
        self.mark(i, shift);
        true
    }
    /// The menu is about this one, whatever was meant before.
    pub(super) fn only(&mut self, path: PathBuf) {
        self.release();
        self.filing.marked.insert(path);
    }
    /// For pictures: some rows that are meant, or a name that is written.
    pub(super) fn pose(&mut self, marks: usize, naming: Option<String>) {
        for i in 1..=marks {
            self.mark(i, false);
        }
        if let Some(name) = naming {
            self.write(None);
            if let Some((_, n)) = self.filing.naming.as_mut().filter(|_| !name.is_empty()) {
                (n.stem, n.whole) = (name, false);
            }
        }
    }
    fn write(&mut self, whose: Option<PathBuf>) {
        let (stem, ending) = match &whose {
            Some(p) => porter::parts(p, p.is_dir()),
            None => ("Thư mục mới".into(), String::new()),
        };
        let name = Naming {
            stem,
            ending,
            new: whose.is_none(),
            whole: true,
            wide: 0,
        };
        self.filing.naming = Some((whose, name));
    }
    fn written(&mut self, s: &mut State) {
        let Some((whose, name)) = &self.filing.naming else {
            return;
        };
        let stem = name.stem.trim();
        let full = format!("{stem}{}", name.ending);
        // Windows drops a dot at the end without a word.
        if stem.is_empty() || full.ends_with('.') || !crate::shell::drawer::leaf(&full) {
            s.notice("Tên không hợp lệ");
            return;
        }
        let job = match whose {
            Some(p) if p.file_name().is_some_and(|n| n == full.as_str()) => None,
            Some(p) => Some(Job::Name(p.clone(), full)),
            None => Some(Job::Folder(self.folder.dir.clone(), full)),
        };
        self.release();
        if let Some(job) = job {
            porter::give(job, self.bar);
        }
    }
    /// What the buttons, the keys and the menu ask for.
    pub(super) fn tool(&mut self, tool: Tool, s: &mut State) {
        let meant = self.meant();
        let here = self.folder.dir.clone();
        match tool {
            Tool::New => self.write(None),
            Tool::Fine => self.written(s),
            Tool::Clear => self.release(),
            Tool::Undo => {
                if porter::state().1 {
                    porter::give(Job::Undo, self.bar);
                } else {
                    s.notice("Chưa có gì để hoàn tác");
                }
            }
            Tool::Paste => match porter::taken(self.window.0) {
                Some((paths, true)) => {
                    porter::settle(self.window.0);
                    self.filing.cut.clear();
                    porter::give(Job::Move(paths, here), self.bar);
                }
                Some((paths, false)) => {
                    porter::give(Job::Copy(paths, here), self.bar);
                }
                None => s.notice("Chưa có tệp nào để dán"),
            },
            _ if meant.is_empty() => s.notice(NOTHING),
            Tool::Copy | Tool::Cut => {
                let cut = tool == Tool::Cut;
                if porter::offer(self.window.0, &meant, cut).is_err() {
                    s.notice("Clipboard đang bận");
                    return;
                }
                self.filing.cut = if cut { meant } else { vec![] };
                self.release();
                self.filing.paste = true;
                s.notice(if cut { "Đã cắt" } else { "Đã chép" });
            }
            Tool::Name => {
                let one = meant.into_iter().next();
                self.release();
                self.write(one);
            }
            Tool::Keep => {
                let paths = meant.iter().filter_map(|p| p.to_str());
                s.keep_files(paths.map(str::to_owned).collect());
                self.release();
            }
            Tool::Throw => {
                self.release();
                porter::give(Job::Bin(meant), self.bar);
            }
        }
    }
    /// True when the key was meant for the files.
    pub(super) fn file_key(&mut self, key: usize, msg: &MSG, s: &mut State) -> bool {
        if let Some((_, name)) = &mut self.filing.naming {
            match key {
                13 => self.written(s),
                27 => self.release(),
                8 => {
                    if std::mem::take(&mut name.whole) {
                        name.stem.clear();
                    }
                    name.stem.pop();
                }
                // To where the writing is, without losing the name.
                35 | 36 | 37 | 39 => name.whole = false,
                _ => unsafe {
                    let _ = TranslateMessage(msg);
                },
            }
            return true;
        }
        let ctrl = held(VK_CONTROL);
        let tool = match key {
            27 if !self.filing.marked.is_empty() => Tool::Clear,
            46 => {
                // A row under the hand is shown first. The second press means it.
                if self.filing.marked.is_empty() && !self.filing.keyed {
                    match self.at(self.focus) {
                        Some(Act::App(i) | Act::Mark(i)) => self.mark(i, false),
                        _ => s.notice(NOTHING),
                    }
                    return true;
                }
                Tool::Throw
            }
            113 => Tool::Name,
            116 => {
                self.folder.again(self.window.0);
                return true;
            }
            32 if ctrl => {
                if let Some(Act::App(i) | Act::Mark(i)) = self.at(self.focus) {
                    self.mark(i, held(VK_SHIFT));
                }
                return true;
            }
            65 if ctrl => {
                let every = (0..self.visible.len()).filter_map(|i| self.path(i));
                self.filing.marked = every.collect();
                return true;
            }
            67 if ctrl => Tool::Copy,
            78 if ctrl => Tool::New,
            86 if ctrl => Tool::Paste,
            88 if ctrl => Tool::Cut,
            90 if ctrl => Tool::Undo,
            _ => return false,
        };
        self.tool(tool, s);
        true
    }
    /// True while a name is written. Then the letters belong to it.
    pub(super) fn spell(&mut self, ch: Option<char>) -> bool {
        let Some((_, name)) = &mut self.filing.naming else {
            return false;
        };
        if let Some(ch) = ch.filter(|c| porter::allowed(*c)) {
            if std::mem::take(&mut name.whole) {
                name.stem.clear();
            }
            if name.stem.chars().count() < 200 {
                name.stem.push(ch);
            }
        }
        true
    }
    /// The whole name at once, from somebody who does not type.
    pub(super) fn rename(&mut self, words: &str) {
        if let Some((_, name)) = &mut self.filing.naming {
            let words = words.chars().filter(|c| porter::allowed(*c));
            (name.stem, name.whole) = (words.take(200).collect(), false);
        }
    }
    pub(super) fn writes(&self) -> bool {
        self.filing.naming.is_some()
    }
    /// The folder has been read once more, or for the first time.
    pub(super) fn arrived(&mut self, s: &State) {
        let page = self.look.page;
        let at = self.at(self.focus);
        self.entries();
        self.filing.marked.retain(|p| p.exists());
        self.filing.cut.retain(|p| p.exists());
        self.look.page = page.min(self.visible.len().saturating_sub(1) / boards::LISTED);
        let fresh = self.filing.fresh.take();
        let new =
            fresh.and_then(|p| (0..self.visible.len()).find(|&i| self.path(i) == Some(p.clone())));
        if let Some(i) = new {
            self.look.page = i / boards::LISTED;
        }
        self.rebuild(s);
        let shown = new.map(Act::App).or(at);
        self.focus = shown.and_then(|a| self.board.spots.iter().position(|s| s.act == a));
        self.filing.keyed = new.is_some();
    }
    /// Now and then: has anybody else worked in here, are there files to paste?
    pub(super) fn watch(&mut self) {
        let now = Instant::now();
        if self.kind != FILES || self.filing.looked.is_some_and(|t| now < t) {
            return;
        }
        self.filing.looked = Some(now + Duration::from_millis(700));
        self.filing.paste = porter::offered();
        if self.folder.stale() {
            self.folder.again(self.window.0);
        }
    }
    /// The hand moves with a row in it: to another program, or to a folder here.
    pub(super) fn carry(&mut self, desk: Option<&surface::Desktop>) {
        let from = self.press.take();
        // Let go in the meantime, it would be dropped at once.
        let down = [VK_LBUTTON, VK_RBUTTON];
        if !down
            .iter()
            .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
        {
            return;
        }
        let Some(Act::App(i) | Act::Mark(i)) = self.at(from) else {
            return;
        };
        let Some(path) = self.path(i) else { return };
        let paths = if self.filing.marked.contains(&path) {
            self.meant()
        } else {
            vec![path]
        };
        let m = self.mist.unwrap_or(0);
        let corner = surface::corner(self.window.0);
        let mut zones = vec![];
        for n in 0..self.board.spots.len() {
            let dir = match self.board.spots[n].act {
                Act::Place(i) => self.folder.places.get(i as usize).map(|p| p.path.clone()),
                Act::Up => self.folder.dir.parent().map(ToOwned::to_owned),
                Act::App(i) => {
                    let item = self.visible.get(i).and_then(|&n| self.folder.items.get(n));
                    let item = item.filter(|f| f.folder).map(|f| f.path().to_owned());
                    item.filter(|p| !paths.contains(p))
                }
                _ => None,
            };
            let (Some(dir), Some(corner)) = (dir, corner) else {
                continue;
            };
            self.focus = Some(n);
            let [x, y, w, h] = self.board.spots[n].at;
            let at = |v: i32| (v as f32 * self.scale).round() as i32 + m;
            zones.push(porter::Zone {
                at: RECT {
                    left: at(x),
                    top: at(y),
                    right: at(x + w),
                    bottom: at(y + h),
                },
                dir,
                plates: self.plates(corner, true),
            });
        }
        self.focus = None;
        self.mould(true);
        let window = self.window.0;
        let go = || porter::drag(window, &paths, zones);
        let job = match desk {
            Some(d) => d.meanwhile(go),
            None => go(),
        };
        if let Some(job) = job {
            self.release();
            porter::give(job, self.bar);
        }
    }
}
impl Portals {
    /// The porter has done something.
    pub fn harvest(&mut self, s: &mut State) {
        while let Some(done) = porter::collect() {
            if done.bad > 0 {
                s.notice(if done.good > 0 {
                    "Có mục không làm được"
                } else {
                    "Không làm được việc này"
                });
            }
            if done.mixed {
                s.notice("Đã gộp. Không hoàn tác được");
            }
            let Some(p) = self.panel.as_mut().filter(|p| p.kind == FILES) else {
                if done.bad == 0 && !done.mixed {
                    s.notice("Tệp đã xong");
                }
                continue;
            };
            p.filing.fresh = done.fresh;
            p.folder.again(p.window.0);
        }
    }
}
