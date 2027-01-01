//! What the panels do that hold things: words, files and pictures that are kept, and
//! places to work in. And what Start finds besides programs.
use super::*;
use boards::{Desk, Find, Pane, Places, Thing, WORDS};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::SystemTime;

/// What such a panel has in its hands.
#[derive(Default)]
pub(super) struct Holding {
    /// What the rows of the tray stand for.
    rows: Vec<Entry>,
    /// Pictures that were cut out of the screen, and when their folder has changed.
    shots: Vec<Entry>,
    stamp: Option<SystemTime>,
    /// They in the size they are shown in, by their path. None while on its way.
    pub photos: HashMap<String, Option<Vec<u32>>>,
    films: Vec<Receiver<(String, Vec<u32>)>>,
    /// The place whose name is written, and whether the next letter replaces it.
    naming: Option<(usize, String, bool)>,
    looked: Option<Instant>,
    /// How many programs Start has, and what it has found after them.
    pub own: usize,
    pub finds: Vec<Find>,
}
fn same(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (Target::Task(a), Target::Task(b)) => a == b,
        (Target::App(a), Target::App(b)) => a == b,
        (Target::Deed(a), Target::Deed(b)) => a == b,
        _ => false,
    }
}
/// What kept words are, at a glance.
fn sign(text: &str) -> &'static str {
    let t = text.trim();
    match resources::parse(t).as_deref() {
        Some([one]) if !resources::web(one) => "\u{e8b7}",
        Some(_) => "\u{e774}",
        None if calculation(t).is_some() => "\u{e8ef}",
        None if t.contains('@') && !t.contains(char::is_whitespace) => "\u{e715}",
        None if t.lines().count() > 1 => "\u{e8a5}",
        None => "\u{e8d2}",
    }
}
/// The folder something lies in, to tell it from another one of the same name.
fn within(path: &str) -> String {
    let dir = Path::new(path).parent().and_then(Path::file_name);
    dir.map_or(String::new(), |d| d.to_string_lossy().into_owned())
}
impl Panel {
    // ------------------------------------------------------------ the tray --
    /// Reads again what is kept, and shows what fits the words that were typed.
    pub(super) fn gather(&mut self, s: &State) {
        let rows = match self.look.tab {
            WORDS => s.clip_matches(&self.query),
            boards::PAPERS => s.stash.find(&self.query),
            _ => {
                self.hang();
                filter_titles(&self.query, &self.holding.shots)
            }
        };
        let old = &self.holding.rows;
        let equal = |(a, b): (&Entry, &Entry)| a.action == b.action && a.kind == b.kind;
        if rows.len() != old.len() || !rows.iter().zip(old).all(equal) {
            let choice = |e: &Entry| {
                let path = match &e.action {
                    Action::Resource(path) => path.clone(),
                    _ => String::new(),
                };
                Choice::new(e.name.clone(), Target::App(path))
            };
            self.source = rows.iter().map(choice).collect();
            self.visible = (0..rows.len()).collect();
            self.forget();
            self.holding.rows = rows;
        }
        let thing = |e: &Entry| {
            let mut it = Thing {
                stuck: pinned(e),
                ..Default::default()
            };
            (it.name, it.note, it.glyph) = match &e.action {
                Action::Resource(path) if self.look.tab == boards::PAPERS => {
                    let there = Path::new(path).exists();
                    let note = if there {
                        within(path)
                    } else {
                        "Không còn".into()
                    };
                    (e.name.clone(), note, "")
                }
                // Day and minute are enough under a picture.
                Action::Resource(_) => {
                    let part = |r| e.name.get(r).unwrap_or_default();
                    (
                        format!("{}   {}", part(0..5), part(14..19)),
                        String::new(),
                        "",
                    )
                }
                _ => {
                    let note = if e.kind == pins::SAVED {
                        "Đã lưu"
                    } else {
                        e.kind
                    };
                    (e.name.trim().to_owned(), note.into(), sign(&e.name))
                }
            };
            if s.share {
                it.name = "Mục đã ẩn".into();
            }
            it
        };
        self.look.kept.rows = self.holding.rows.iter().map(thing).collect();
        self.look.kept.counts = [s.clips.len(), s.stash.count(), self.holding.shots.len()];
        let pages = self.look.kept.rows.len().div_ceil(boards::KEPT).max(1);
        self.look.page = self.look.page.min(pages - 1);
    }
    /// The pictures of the folder, when something in it is new.
    fn hang(&mut self) {
        let Some(dir) = shots::folder() else { return };
        let stamp = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        if self.window.0.0 != 0 && stamp != self.holding.stamp {
            self.holding.stamp = stamp;
            self.holding.shots = shots::entries(&dir);
        }
    }
    /// A row was pressed. True when the panel has done its work.
    pub(super) fn take(&mut self, i: usize, s: &mut State) -> bool {
        match self.holding.rows.get(i).map(|e| e.action.clone()) {
            Some(Action::Copy(text)) => {
                let done = copy(self.bar, &text).is_ok();
                s.notice(if done {
                    "Đã chép"
                } else {
                    "Clipboard đang bận"
                });
                done
            }
            Some(Action::Resource(path)) => {
                if !resources::open(&path) {
                    s.notice("Không mở được mục này");
                }
                true
            }
            _ => false,
        }
    }
    /// What the buttons of the tray do.
    pub(super) fn keep(&mut self, act: Act, s: &mut State) {
        let row = |i: usize| self.holding.rows.get(i).cloned();
        match act {
            Act::Take => match paste(self.bar) {
                Ok(text) if !text.trim().is_empty() => s.add_clip(text),
                _ => s.notice("Chưa chép chữ nào"),
            },
            Act::Gather => {
                let paths = s.stash.paths().to_vec();
                let paths: Vec<_> = paths.iter().map(|p| &**p).collect();
                s.copy_stash(self.bar, &paths);
            }
            Act::Stick(i) => {
                if let Some(e) = row(i) {
                    s.pin_clip(&e.name);
                }
            }
            Act::Drop(i) => match row(i).map(|e| (e.action, e.name)) {
                Some((Action::Copy(_), name)) => s.drop_clip(&name),
                Some((Action::Resource(path), _)) if self.look.tab == boards::PAPERS => {
                    s.remove_stash(&path);
                }
                _ => {}
            },
            _ => {}
        }
        self.gather(s);
    }
    /// What a row stands for, for the page about it.
    pub(super) fn kept(&self, i: usize) -> Option<Subject> {
        Some(match &self.holding.rows.get(i)?.action {
            Action::Copy(text) => Subject::Words(text.clone()),
            Action::Resource(path) => {
                let path = std::path::PathBuf::from(path);
                let folder = path.is_dir();
                Subject::File(path, folder)
            }
            _ => return None,
        })
    }
    /// Asks for the pictures that are on this page and not here yet.
    pub(super) fn develop(&mut self) {
        let k = self.scale;
        let mut list = vec![];
        for mark in &self.board.marks {
            let Mark::Photo(i, at, _) = mark else {
                continue;
            };
            let target = self.visible.get(*i).map(|&n| &self.source[n].target);
            let Some(Target::App(path)) = target else {
                continue;
            };
            if !self.holding.photos.contains_key(path) {
                self.holding.photos.insert(path.clone(), None);
                let size = [at[2], at[3]].map(|v| (v as f32 * k).round() as usize);
                list.push((path.clone(), size));
            }
        }
        if self.window.0.0 == 0 {
            // A picture of a panel has pictures that are nobody's.
            for (n, (path, size)) in list.into_iter().enumerate() {
                let grey = surface::view(n as u8 % 5, size);
                let photo = grey.iter().map(|v| 0xff000000 | (*v as u32 * 0x10101));
                self.holding.photos.insert(path, Some(photo.collect()));
            }
            return;
        }
        if list.is_empty() {
            return;
        }
        let (send, film) = std::sync::mpsc::channel();
        self.holding.films.push(film);
        let window = self.window.0.0;
        let _ = std::thread::Builder::new()
            .name("Pictures".into())
            .spawn(move || {
                for (path, size) in list {
                    let Some(photo) = shots::thumbnail(Path::new(&path), size) else {
                        continue;
                    };
                    if send.send((path, photo)).is_err() {
                        return;
                    }
                    let _ = unsafe { PostMessageW(HWND(window), AGAIN, WPARAM(0), LPARAM(0)) };
                }
            });
    }
    pub(super) fn unroll(&mut self) {
        for film in &self.holding.films {
            for (path, photo) in film.try_iter() {
                self.holding.photos.insert(path, Some(photo));
                self.drawn = None;
            }
        }
    }
    /// A picture of the list, and how wide it is, once it is there.
    pub(super) fn photo(&self, i: usize, wide: i32) -> Option<(&[u32], usize)> {
        let Target::App(path) = &self.source.get(*self.visible.get(i)?)?.target else {
            return None;
        };
        let wide = (wide as f32 * self.scale).round() as usize;
        Some((self.holding.photos.get(path)?.as_ref()?, wide))
    }

    // -------------------------------------------------------- the places --
    /// Looks at the windows and at the places that are saved.
    pub(super) fn survey(&mut self, s: &mut State) {
        s.refresh_windows();
        let mut source = vec![];
        let mut rows = vec![];
        for e in &s.windows {
            let Action::Window(h) = e.action else {
                continue;
            };
            let Some(o) = s.owners.iter().find(|o| o.hwnd == h) else {
                continue;
            };
            let name = if s.share {
                "Cửa sổ".into()
            } else {
                e.name.clone()
            };
            rows.push((name.clone(), s.marked(*o).is_some()));
            source.push(Choice::new(name, Target::Task(*o)));
        }
        // The chosen ones, or whatever is there.
        let mark = |o: &&arrange::Owner| s.desks.members.is_empty() || s.marked(**o).is_some();
        let able = s.owners.iter().filter(mark);
        let able = able.filter(|o| arrange::bends(**o)).count();
        let mut desk = |i: usize| {
            let pane = |j: usize| {
                let icon = s.desks.face(i, j).map(|path| {
                    source.push(Choice::new("", Target::App(path)));
                    source.len() - 1
                });
                Some(Pane {
                    at: s.desks.outline(i, j)?,
                    icon,
                    live: s.desk_title(i, j).is_some(),
                })
            };
            Desk {
                name: s.desks.label(i),
                windows: (0..s.desks.count(i)).filter_map(pane).collect(),
                items: s.contents(i).len(),
                here: s.desks.stands(i),
                busy: s.desks.progress(i),
            }
        };
        self.look.places = Places {
            desks: (0..3).map(&mut desk).collect(),
            rows,
            undo: s.history.available(),
            plans: s.shaping.open(able, self.bar),
            naming: self.holding.naming.clone(),
        };
        let old = &self.source;
        let equal = |(a, b): (&Choice, &Choice)| same(&a.target, &b.target);
        if source.len() != old.len() || !source.iter().zip(old).all(equal) {
            self.forget();
        }
        self.visible = (0..source.len()).collect();
        self.source = source;
        let pages = self.look.places.rows.len().div_ceil(boards::LYING).max(1);
        self.look.page = self.look.page.min(pages - 1);
    }
    /// A place was pressed: go there, or keep what is open in it. True when the panel
    /// has done its work.
    pub(super) fn settle_in(&mut self, i: usize, s: &mut State) -> bool {
        if s.desks.on_its_way(i) {
            s.desks.cancel();
            s.notice("Đã dừng");
            return false;
        }
        if s.desks.count(i) > 0 {
            // Like a light: once more, and it is gone.
            if s.desks.stands(i) {
                return s.stow(i, false);
            }
            s.start_desk(i, false, true);
            return true;
        }
        self.settle_down(i, s);
        false
    }
    /// The windows that are meant belong to this place from now on. When none is meant
    /// it is all of them, as far as there is room.
    fn settle_down(&mut self, i: usize, s: &mut State) {
        if s.desks.members.is_empty() {
            s.desks.members = s.owners.iter().copied().take(arrange::MOST).collect();
        }
        s.start_desk(i, true, false);
        s.desks.members.clear();
        self.told();
    }
    /// A window counts among those that are meant, or no longer.
    pub(super) fn mean(&mut self, i: usize, s: &mut State) {
        if let Some(Target::Task(o)) = self.source.get(i).map(|c| &c.target) {
            s.mark_window(*o);
        }
    }
    /// The name of a place, and the keys while it is written.
    pub(super) fn naming(&self) -> bool {
        self.holding.naming.is_some()
    }
    pub(super) fn name_key(&mut self, key: usize, msg: &MSG, s: &mut State) {
        let Some((i, name, whole)) = &mut self.holding.naming else {
            return;
        };
        match key {
            13 => {
                s.name_desk(*i, name);
                self.holding.naming = None;
            }
            27 => self.holding.naming = None,
            8 => {
                if std::mem::take(whole) {
                    name.clear();
                }
                name.pop();
            }
            35 | 36 | 37 | 39 => *whole = false,
            _ => unsafe {
                let _ = TranslateMessage(msg);
            },
        }
        self.survey(s);
    }
    pub(super) fn name_letter(&mut self, ch: Option<char>) {
        if let Some((_, name, whole)) = &mut self.holding.naming
            && let Some(ch) = ch.filter(|c| !c.is_control())
        {
            if std::mem::take(whole) {
                name.clear();
            }
            if name.chars().count() < 24 {
                name.push(ch);
            }
        }
        self.look.places.naming.clone_from(&self.holding.naming);
    }
    /// The whole name at once, from somebody who does not type.
    pub(super) fn name_whole(&mut self, words: &str) {
        if let Some((_, name, whole)) = &mut self.holding.naming {
            let words = words.chars().filter(|c| !c.is_control());
            (*name, *whole) = (words.take(24).collect(), false);
        }
        self.look.places.naming.clone_from(&self.holding.naming);
    }

    // ------------------------------------------- the page about one of them --
    /// What is done with kept words, a place or a message. None when it is about
    /// something else, or else whether the panel closes.
    pub(super) fn handle(&mut self, deed: menu::Deed, s: &mut State) -> Option<bool> {
        use menu::Deed;
        let act = Act::Do(deed);
        match self.subject.clone()? {
            Subject::Words(text) => match deed {
                Deed::Copy => return Some(copy(self.bar, &text).is_ok()),
                Deed::Open => {
                    let list = resources::parse(&text).unwrap_or_default();
                    if !list.iter().all(|p| resources::open(p)) {
                        s.notice("Không mở được mục này");
                    }
                    return Some(true);
                }
                Deed::Pin => s.pin_clip(&text),
                Deed::Save => s.keep_clip(&text),
                Deed::Throw => s.drop_clip(&text),
                _ => return None,
            },
            // What cannot be taken back wants to be pressed twice.
            Subject::Desk(_)
                if matches!(deed, Deed::Throw | Deed::Save) && self.look.sure != Some(act) =>
            {
                self.look.sure = Some(act);
                return Some(false);
            }
            Subject::Desk(i) => match deed {
                Deed::Open => {
                    s.start_desk(i, false, true);
                    return Some(true);
                }
                Deed::Away | Deed::Part => {
                    if s.stow(i, deed == Deed::Part) {
                        return Some(true);
                    }
                }
                Deed::Save => self.settle_down(i, s),
                Deed::Name => {
                    self.holding.naming = Some((i, s.desks.label(i), true));
                }
                Deed::Give => s.give(i, s.stash.paths().to_vec()),
                Deed::Web => s.checkpoint(i),
                Deed::Throw => {
                    let done = s.desks.forget(i);
                    s.notice(if done {
                        "Đã bỏ"
                    } else {
                        "Chưa xóa được"
                    });
                }
                _ => return None,
            },
            Subject::Note(id) => match deed {
                Deed::Open => {
                    self.read(id, s);
                    return Some(true);
                }
                Deed::Later => {
                    s.inbox.snooze(id, Instant::now());
                    s.notice("Sẽ nhắc lại sau 10 phút");
                }
                // Gone from Windows as well, when it came from there.
                Deed::Throw => {
                    if !s.inbox.remove_native(id) {
                        s.inbox.dismiss(id);
                    }
                }
                Deed::Seen => s.inbox.read_all(),
                _ => return None,
            },
            _ => return None,
        }
        self.leave();
        self.renew(s);
        Some(false)
    }
    /// Opens what a message is about.
    pub(super) fn read(&self, id: u64, s: &mut State) {
        if let Some(page) = s.open_note(id) {
            self.call(page);
        }
    }
    /// Asks for another panel, or for something to be done, by its number.
    pub(super) fn call(&self, page: usize) {
        let _ = unsafe { PostMessageW(self.bar, taskbar::PAGE, WPARAM(page), LPARAM(0)) };
    }

    // ------------------------------------------------------ the search of Start --
    /// Looks for more than programs: windows, places, settings, things to do, files.
    /// What is found stands in the list behind the programs. No number of the list is
    /// used twice, since pictures may still be on their way.
    pub(super) fn seek(&mut self, s: &mut State) {
        self.holding.finds.clear();
        let query = self.query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        let files = query.split_once(':');
        let files = files.filter(|(k, _)| matches!(&*fold(k), "file" | "tep"));
        let mut found = match files {
            Some(_) => vec![],
            None => s.context_results(&query),
        };
        // Programs and answers have places of their own.
        found.retain(|e| match &e.action {
            Action::Open(uri) => uri.starts_with("ms-settings:"),
            Action::Copy(_) => false,
            Action::Timer(_) => e.kind == "Lệnh",
            _ => true,
        });
        found.truncate(40);
        if files.is_some() || !query.contains(':') && !query.starts_with('>') {
            s.files.start();
            let words = files.map_or(&*query, |(_, words)| words.trim());
            found.extend(s.files.find(words).into_iter().take(40));
        }
        for e in found {
            let mut find = Find {
                name: e.name.clone(),
                note: e.kind.into(),
                glyph: None,
            };
            let target = match &e.action {
                Action::Window(h) => match arrange::Owner::inspect(*h) {
                    Some(o) => Target::Task(o),
                    None => continue,
                },
                Action::Resource(path) if !resources::web(path) => {
                    find.note = within(path);
                    Target::App(path.clone())
                }
                action => {
                    find.glyph = Some(match action {
                        Action::Workspace(_) => {
                            find.note = "Không gian".into();
                            "\u{e8a9}"
                        }
                        Action::Windows => "\u{e8a9}",
                        Action::Open(_) => "\u{e713}",
                        Action::Timer(_) | Action::MoreTime => "\u{e916}",
                        Action::ToggleTimer(true) | Action::Media => "\u{e768}",
                        Action::ToggleTimer(false) => "\u{e769}",
                        Action::Snip => "\u{e722}",
                        Action::Shots => "\u{e91b}",
                        Action::Home => "\u{e787}",
                        Action::Inbox | Action::Alert(_) => "\u{ea8f}",
                        _ => "\u{e774}",
                    });
                    Target::Deed(action.clone())
                }
            };
            if s.share && find.glyph.is_none() {
                find.name = if find.note.is_empty() {
                    "Mục"
                } else {
                    e.kind
                }
                .into();
            }
            let list = &self.source[self.holding.own..];
            let known = list.iter().position(|c| same(&c.target, &target));
            let n = known.map_or(self.source.len(), |i| i + self.holding.own);
            if known.is_none() {
                self.source.push(Choice::new(e.name, target));
            }
            self.visible.push(n);
            self.holding.finds.push(find);
        }
    }
    /// Does what was found.
    pub(super) fn run(&mut self, action: Action, s: &mut State) {
        let now = Instant::now();
        match action {
            Action::Snip => self.call(11),
            Action::Shots => self.call(SHOTS),
            Action::Windows => self.call(DESKS),
            Action::Home => self.call(TODAY),
            Action::Inbox => self.call(NEWS),
            Action::Media => self.call(41),
            Action::Alert(id) => self.read(id, s),
            Action::Workspace(i) => s.start_desk(i, false, true),
            Action::Timer(d) => {
                s.start_secs = d;
                s.countdown.start(now, d);
                s.notice("Bắt đầu đếm giờ");
            }
            Action::ToggleTimer(_) => s.countdown.toggle(now),
            Action::MoreTime => {
                if let Some(left) = s.countdown.left(now) {
                    let held = s.countdown.held.is_some();
                    s.countdown.start(now, left + 300);
                    s.start_secs = s.start_secs.max(left + 300);
                    if held {
                        s.countdown.toggle(now);
                    }
                }
            }
            Action::Resource(path) if !resources::open(&path) => {
                s.notice("Không mở được mục này");
            }
            action @ Action::Open(_) if !activate(&action) => {
                s.notice("Không mở được cài đặt");
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- both --
    /// Everything of the list again, whatever kind of list it is.
    pub(super) fn renew(&mut self, s: &mut State) {
        match self.kind {
            KEEP => self.gather(s),
            DESKS => self.survey(s),
            START => {
                self.filter();
                self.seek(s);
            }
            _ => self.filter(),
        }
    }
    /// Now and then: is anything else in there by now?
    pub(super) fn look_in(&mut self, s: &mut State) {
        if self.kind == START && s.files.collect() && !self.query.is_empty() {
            let page = self.look.page;
            self.renew(s);
            self.look.page = page;
        }
        let pause = match self.kind {
            KEEP => 700,
            DESKS => 1000,
            _ => return,
        };
        let now = Instant::now();
        if self.press.is_none() && self.holding.looked.is_none_or(|t| now >= t) {
            self.holding.looked = Some(now + Duration::from_millis(pause));
            self.renew(s);
        }
    }
    /// Keys that mean something in one panel only.
    pub(super) fn shortcut(&self, key: usize) -> Option<Act> {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let (ctrl, shift) = (held(VK_CONTROL), held(VK_SHIFT));
        let row = match self.at(self.focus) {
            Some(Act::App(i) | Act::Stick(i) | Act::Drop(i)) => Some(i),
            _ => None,
        };
        Some(match (self.kind, key) {
            _ if self.look.about.is_some() => return None,
            (KEEP, 46) => Act::Drop(row?),
            (KEEP, 67) if ctrl && self.look.tab == WORDS => Act::App(row?),
            (KEEP, 86) if ctrl && self.look.tab == WORDS => Act::Take,
            (DESKS | TODAY, 90) if ctrl => Act::Tidy,
            // What plays: back and on by some seconds, in any order, again and again,
            // and another player.
            (TODAY, 37) if ctrl => Act::Page(71),
            (TODAY, 39) if ctrl => Act::Page(72),
            (TODAY, 83) if ctrl => Act::Page(73),
            (TODAY, 82) if ctrl => Act::Page(74),
            (TODAY, 77) if ctrl && shift => Act::Page(70),
            _ => return None,
        })
    }
}
/// For pictures of the panels: things that nobody has kept.
pub(super) fn sample_panel(p: &mut Panel, s: &mut State, root: &Path) {
    let file = |name: &str| root.join(name).to_string_lossy().into_owned();
    match p.kind {
        START if !p.query.is_empty() => {
            let list = [
                "Bản thảo",
                "Bản vẽ nhà.pdf",
                "Bảng màu.png",
                "Bàn giao.docx",
            ];
            let entry = |name: &str| {
                let path = format!(r"C:\Studio\{name}");
                Entry::new(name, "Tệp", Action::Resource(path))
            };
            s.files.demo(&list.map(entry));
            p.seek(s);
            // Files that nobody has have no icon either.
            let own = p.holding.own;
            let icons = ["notepad.exe", "charmap.exe", "osk.exe", "control.exe"];
            for (c, f) in p.source[own..].iter_mut().zip(icons.iter().cycle()) {
                if matches!(c.target, Target::App(_)) {
                    c.target = Target::App(file(f));
                }
            }
        }
        KEEP => {
            s.stash.preview(&[
                "Kế hoạch.pdf",
                "Bản vẽ.png",
                "Ngân sách.xlsx",
                "Ghi chú.txt",
                "Khói",
            ]);
            p.holding.shots = (0..14)
                .map(|i| {
                    let name = format!("{:02}/12/2026    {:02}:41:08.120", 26 - i / 3, 21 - i);
                    Entry::new(name, "Ảnh chụp", Action::Resource(format!("{i}")))
                })
                .collect();
            p.gather(s);
            if p.look.tab == boards::PAPERS {
                let list = [
                    "notepad.exe",
                    "charmap.exe",
                    "calc.exe",
                    "control.exe",
                    "spool",
                ];
                for (c, f) in p.source.iter_mut().zip(list) {
                    c.target = Target::App(file(f));
                }
                for (row, note) in p.look.kept.rows.iter_mut().zip([
                    "Tài liệu",
                    "Ảnh",
                    "Tải về",
                    "Màn hình",
                    "Studio",
                ]) {
                    row.note = note.into();
                }
            }
        }
        DESKS => {
            let apps = [
                ("Bản thảo", "notepad.exe"),
                ("Bảng màu", "cleanmgr.exe"),
                ("Terminal", "cmd.exe"),
                ("Máy tính", "calc.exe"),
                ("Bản đồ ký tự", "charmap.exe"),
                ("Theo dõi hiệu năng", "perfmon.exe"),
            ];
            p.source = apps
                .iter()
                .map(|(name, exe)| Choice::new(*name, Target::App(file(exe))))
                .collect();
            p.visible = (0..p.source.len()).collect();
            let pane = |(icon, at, live)| Pane {
                at,
                icon: Some(icon),
                live,
            };
            let desk = |name: &str, items, windows: Vec<_>| Desk {
                name: name.into(),
                windows: windows.into_iter().map(pane).collect(),
                items,
                here: items > 0,
                busy: None,
            };
            p.look.places = Places {
                desks: vec![
                    desk(
                        "Bản thảo",
                        3,
                        vec![
                            (0, [0., 0., 0.58, 1.], true),
                            (1, [0.58, 0., 0.42, 0.5], true),
                            (2, [0.58, 0.5, 0.42, 0.5], true),
                        ],
                    ),
                    desk(
                        "Kỹ thuật",
                        0,
                        vec![
                            (2, [0., 0., 0.5, 1.], false),
                            (5, [0.5, 0., 0.5, 1.], false),
                        ],
                    ),
                    desk("Bàn 3", 0, vec![]),
                ],
                rows: (0..6).map(|i| (apps[i].0.to_owned(), i < 2)).collect(),
                undo: true,
                plans: (0..plans::COUNT - 1).collect(),
                naming: None,
            };
        }
        _ => {}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn panel(kind: usize) -> Panel {
        Panel::blank(Window(HWND(0)), kind, HWND(0), 1., None)
    }
    fn typed(p: &mut Panel, s: &mut State, words: &str) {
        p.query = words.into();
        p.renew(s);
    }
    #[test]
    fn start_finds_more_than_programs() {
        let mut s = State {
            apps: vec![
                Entry::new("Bản đồ", "Ứng dụng", Action::Open("map.lnk".into())),
                Entry::new("Âm nhạc", "Ứng dụng", Action::Open("song.lnk".into())),
            ],
            indexed: true,
            ..Default::default()
        };
        let file = Action::Resource(r"C:\Studio\Bản vẽ.pdf".into());
        s.files.demo(&[Entry::new("Bản vẽ.pdf", "Tệp", file)]);
        let mut p = panel(START);
        p.source = applications(&s);
        p.holding.own = p.source.len();
        typed(&mut p, &mut s, "");
        assert_eq!((p.visible.len(), p.holding.finds.len()), (2, 0));
        typed(&mut p, &mut s, "ban");
        // One program, then the file behind it, with the folder it lies in.
        let last = p.holding.finds.last().unwrap();
        assert_eq!((&*last.name, &*last.note), ("Bản vẽ.pdf", "Studio"));
        assert_eq!(p.source[p.visible[0]].name, "Bản đồ");
        assert_eq!(p.visible.len(), 1 + p.holding.finds.len());
        let (numbers, known) = (p.visible.clone(), p.source.len());
        typed(&mut p, &mut s, "ban ve");
        typed(&mut p, &mut s, "ban");
        // Pictures are fetched by number, so nobody gets another number.
        assert_eq!((p.visible.clone(), p.source.len()), (numbers, known));
        typed(&mut p, &mut s, "file: ban");
        assert_eq!((p.visible.len(), p.holding.finds.len()), (1, 1));
        typed(&mut p, &mut s, "app: nhac");
        assert_eq!((&*p.visible, p.holding.finds.len()), (&[0][..], 0));
        typed(&mut p, &mut s, "bluetooth");
        assert!(p.holding.finds.iter().any(|f| f.glyph == Some("\u{e713}")));
        s.share = true;
        typed(&mut p, &mut s, "ban ve");
        assert!(p.holding.finds.iter().all(|f| !f.name.contains("vẽ")));
    }
    #[test]
    fn the_tray_keeps_words_and_lets_them_go() {
        let mut s = State::default();
        let mut p = panel(KEEP);
        p.look.tab = WORDS;
        for t in ["Gặp lúc 13:00", "https://rust-lang.org", "12 * 3"] {
            s.add_clip(t.into());
        }
        p.gather(&s);
        let signs: Vec<_> = p.look.kept.rows.iter().map(|r| r.glyph).collect();
        assert_eq!(signs, ["\u{e8ef}", "\u{e774}", "\u{e8d2}"]);
        p.keep(Act::Stick(2), &mut s);
        assert!(p.look.kept.rows[0].stuck);
        p.keep(Act::Drop(1), &mut s);
        assert_eq!(p.look.kept.rows.len(), 2);
        assert_eq!(p.look.kept.counts[0], 2);
        p.query = "gap".into();
        p.gather(&s);
        assert_eq!(p.look.kept.rows.len(), 1);
        s.share = true;
        p.gather(&s);
        assert_eq!(p.look.kept.rows[0].name, "Mục đã ẩn");
    }
    #[test]
    fn a_place_gets_its_name_from_the_keys() {
        let mut p = panel(DESKS);
        p.holding.naming = Some((1, "Bàn 2".into(), true));
        for ch in ['K', '\r', 'ỹ'] {
            p.name_letter(Some(ch));
        }
        // The first letter takes the place of the old name.
        let name = |p: &Panel| p.look.places.naming.clone().unwrap();
        assert_eq!(name(&p), (1, "Kỹ".into(), false));
        p.name_whole(&"dài ".repeat(20));
        assert_eq!(name(&p).1.chars().count(), 24);
    }
}
