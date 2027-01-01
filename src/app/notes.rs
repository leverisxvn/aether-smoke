//! Papers: plain words, and nothing between the hand and them. What has not been saved
//! is kept beside all the time and comes back, whatever happens to the machine.
use super::text::Text;
use super::*;
use std::ops::Range;
use windows::Win32::{
    Graphics::DirectWrite::*,
    Storage::FileSystem::*,
    System::{Com::*, Threading::*},
    UI::Shell::{Common::COMDLG_FILTERSPEC, *},
};

const FOOT: f32 = 30.;
const PAGE: Id = 1;
const BAR: Id = 2;
const FIND: Id = 3;
const SWAP: Id = 4;
const PREV: Id = 5;
const NEXT: Id = 6;
const ONE: Id = 7;
const ALL: Id = 8;
const NEW: Id = 9;
const WRAP: Id = 10;
const FACE: Id = 11;
const HIDE: Id = 12;
const MORE: Id = 13;
const DO: Id = 100;
const TAB: Id = 1000;
const GONE: Id = 2000;

struct Line {
    layout: IDWriteTextLayout,
    /// Its letters, ready to be drawn.
    words: ink::Words,
    high: f32,
}
struct Paper {
    path: Option<PathBuf>,
    text: Text,
    caret: usize,
    anchor: usize,
    /// The first line in sight, and how much of it is above.
    top: (usize, f32),
    /// Where up and down try to stay.
    column: Option<f32>,
    /// The file as it was when it was read.
    stamp: Option<std::time::SystemTime>,
    draft: Option<PathBuf>,
    /// The turn that lies in the draft.
    kept: u64,
    cache: std::collections::HashMap<usize, Line>,
    seen: (u64, u32, u32),
}
pub struct Notes {
    papers: Vec<Paper>,
    at: usize,
    page: Area,
    glide: f32,
    wrap: bool,
    mono: bool,
    size: f32,
    find: Option<Field>,
    swap: Option<Field>,
    found: (Vec<Range<usize>>, u64, String),
    typed: Instant,
    by_word: bool,
    asked: Option<usize>,
    demo: bool,
}
impl Paper {
    fn new() -> Self {
        Self {
            path: None,
            text: Text::default(),
            caret: 0,
            anchor: 0,
            top: (0, 0.),
            column: None,
            stamp: None,
            draft: None,
            kept: 1,
            cache: Default::default(),
            seen: (0, 0, 0),
        }
    }
    fn read(path: &Path) -> Result<Self> {
        let raw = std::fs::read(path)?;
        anyhow::ensure!(raw.len() < 1 << 30, "too large");
        let mut p = Self::new();
        p.text = Text::read(raw).context("not words")?;
        p.stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        p.path = Some(path.into());
        Ok(p)
    }
    fn name(&self) -> String {
        if let Some(n) = self.path.as_ref().and_then(|p| p.file_name()) {
            return n.to_string_lossy().into_owned();
        }
        // A paper without a name is called by its first words.
        let r = self.text.line(0);
        let first: String = self
            .text
            .get(r)
            .trim_start_matches(['#', ' '])
            .chars()
            .take(26)
            .collect();
        if first.trim().is_empty() {
            crate::words::say("Giấy mới").into_owned()
        } else {
            first
        }
    }
    fn empty(&self) -> bool {
        self.path.is_none() && self.text.len() == 0
    }
    fn chosen(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
    fn go(&mut self, to: usize, keep: bool) {
        self.caret = self.text.whole(to);
        if !keep {
            self.anchor = self.caret;
        }
    }
    fn put(&mut self, s: &str) {
        let r = self.chosen();
        self.text.replace(r.clone(), s, self.caret);
        self.go(r.start + s.len(), false);
        self.column = None;
    }
    fn line(&mut self, i: usize, p: &mut Pen, how: &How) -> Option<&Line> {
        let now = (
            self.text.turn,
            (how.size * 16.) as u32,
            how.width.map_or(0, |w| w as u32) * 2 + how.mono as u32,
        );
        if self.seen != now {
            self.cache.clear();
            self.seen = now;
        }
        if self.cache.len() > 400 {
            let near = self.top.0;
            self.cache.retain(|k, _| k.abs_diff(near) < 150);
        }
        if !self.cache.contains_key(&i) {
            let s = self.text.get(self.text.line(i));
            // A heading of a paper in Markdown looks like one.
            let head =
                how.marks && s.starts_with('#') && s.trim_start_matches('#').starts_with(' ');
            let wide: Vec<u16> = s.encode_utf16().collect();
            let face = if how.mono {
                Face::Mono
            } else if head {
                Face::Bold
            } else {
                Face::Text
            };
            let layout = p.layout(
                &wide,
                face,
                if head { how.size * 1.22 } else { how.size },
                how.width,
            )?;
            let words = p.read(&layout);
            self.cache.insert(
                i,
                Line {
                    layout,
                    high: words.size[1] + how.size * 0.22,
                    words,
                },
            );
        }
        self.cache.get(&i)
    }
    /// Units of the layout, which counts differently, from bytes, and back.
    fn units(&self, line: usize, at: usize) -> u32 {
        let r = self.text.line(line);
        self.text
            .get(r.start..at.clamp(r.start, r.end))
            .encode_utf16()
            .count() as u32
    }
    fn bytes(&self, line: usize, units: u32) -> usize {
        let r = self.text.line(line);
        let s = self.text.get(r.clone());
        let mut n = 0;
        for (i, c) in s.char_indices() {
            if n >= units {
                return r.start + i;
            }
            n += c.len_utf16() as u32;
        }
        r.end
    }
    /// Where the caret stands within its line: left, top, height.
    fn stand(&mut self, at: usize, p: &mut Pen, how: &How) -> Option<[f32; 3]> {
        let line = self.text.line_of(at);
        let unit = self.units(line, at);
        let l = self.line(line, p, how)?;
        let (mut x, mut y, mut m) = (0., 0., DWRITE_HIT_TEST_METRICS::default());
        unsafe {
            l.layout
                .HitTestTextPosition(unit, false, &mut x, &mut y, &mut m)
                .ok()?
        };
        Some([x, y, m.height])
    }
    fn hit(&mut self, line: usize, x: f32, y: f32, p: &mut Pen, how: &How) -> Option<usize> {
        let l = self.line(line, p, how)?;
        let (mut after, mut on, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        unsafe {
            l.layout
                .HitTestPoint(x, y, &mut after, &mut on, &mut m)
                .ok()?
        };
        let unit = m.textPosition + if after.as_bool() { m.length } else { 0 };
        Some(self.bytes(line, unit))
    }
    /// The place on the page under a point.
    fn under(&mut self, [x, y]: [f32; 2], p: &mut Pen, how: &How, page: Area) -> usize {
        let (mut line, mut top) = (self.top.0, page[1] - self.top.1);
        while y < top && line > 0 {
            line -= 1;
            top -= self.line(line, p, how).map_or(20., |l| l.high);
        }
        loop {
            let high = self.line(line, p, how).map_or(20., |l| l.high);
            if y < top + high || line + 1 >= self.text.count() {
                return self
                    .hit(line, x - page[0], (y - top).max(0.), p, how)
                    .unwrap_or(0);
            }
            top += high;
            line += 1;
        }
    }
    /// Moves the page by so much, from line to line.
    fn shift(&mut self, by: f32, p: &mut Pen, how: &How) {
        self.top.1 += by;
        while self.top.1 < 0. {
            if self.top.0 == 0 {
                self.top.1 = 0.;
                break;
            }
            self.top.0 -= 1;
            self.top.1 += self.line(self.top.0, p, how).map_or(20., |l| l.high);
        }
        while let Some(high) = self.line(self.top.0, p, how).map(|l| l.high) {
            if self.top.1 < high {
                break;
            }
            if self.top.0 + 1 >= self.text.count() {
                self.top.1 = 0f32.max(high - 20.).min(self.top.1);
                break;
            }
            self.top.1 -= high;
            self.top.0 += 1;
        }
    }
    /// The page follows the caret.
    fn follow(&mut self, p: &mut Pen, how: &How, page: Area) {
        let line = self.text.line_of(self.caret);
        let Some([_, y, high]) = self.stand(self.caret, p, how) else {
            return;
        };
        if line < self.top.0 || (line == self.top.0 && y < self.top.1) {
            let far = self.top.0 - line > 60;
            self.top = (line, y);
            if far {
                self.shift(-page[3] * 0.4, p, how);
            }
            return;
        }
        if line - self.top.0 > 200 {
            self.top = (line, 0.);
            self.shift(-page[3] * 0.5, p, how);
            return;
        }
        let mut at = -self.top.1;
        for i in self.top.0..line {
            at += self.line(i, p, how).map_or(20., |l| l.high);
        }
        let over = at + y + high + 6. - page[3];
        if over > 0. {
            self.shift(over, p, how);
        }
    }
    /// One line on the screen up or down.
    fn step(&mut self, down: bool, p: &mut Pen, how: &How) -> Option<usize> {
        let line = self.text.line_of(self.caret);
        let [x, y, high] = self.stand(self.caret, p, how)?;
        let x = *self.column.get_or_insert(x);
        let all = self.line(line, p, how)?.high - how.size * 0.22;
        if down {
            if y + high * 1.5 < all {
                return self.hit(line, x, y + high * 1.5, p, how);
            }
            if line + 1 >= self.text.count() {
                return Some(self.text.len());
            }
            return self.hit(line + 1, x, 2., p, how);
        }
        if y > high * 0.5 {
            return self.hit(line, x, y - high * 0.5, p, how);
        }
        if line == 0 {
            return Some(0);
        }
        let all = self.line(line - 1, p, how)?.high - how.size * 0.22;
        self.hit(line - 1, x, all - 2., p, how)
    }
    /// The file takes its new words all at once, and keeps who may read it.
    fn save(&mut self, path: &Path) -> Result<()> {
        let bytes = self.text.write();
        let mut near = path.as_os_str().to_owned();
        near.push(".aether-tmp");
        let near = PathBuf::from(near);
        let put = || -> Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&near)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            drop(f);
            if path.exists() {
                let (to, from) = (
                    HSTRING::from(path.as_os_str()),
                    HSTRING::from(near.as_os_str()),
                );
                unsafe { ReplaceFileW(&to, &from, None, REPLACE_FILE_FLAGS(0), None, None)? };
            } else {
                std::fs::rename(&near, path)?;
            }
            Ok(())
        };
        if let Err(e) = put() {
            let _ = std::fs::remove_file(&near);
            return Err(e);
        }
        self.text.saved = self.text.turn;
        self.kept = self.text.turn;
        self.path = Some(path.into());
        self.stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        self.forget();
        Ok(())
    }
    fn forget(&mut self) {
        if let Some(d) = self.draft.take() {
            let _ = std::fs::remove_file(d);
        }
    }
    /// What has not been saved lies beside, with a first line that says what it is.
    fn keep(&mut self) {
        if self.kept == self.text.turn || self.text.len() > 64 << 20 {
            return;
        }
        if self.text.fresh() || self.empty() {
            self.forget();
            self.kept = self.text.turn;
            return;
        }
        if self.draft.is_none() {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            self.draft = home().map(|h| h.join(format!("{t}-{}-{n}.draft", std::process::id())));
        }
        let Some(to) = &self.draft else { return };
        let head = serde_json::json!({
            "path": self.path, "caret": self.caret, "code": self.text.code as u8,
            "windows": self.text.windows, "owner": std::process::id(),
        });
        let all = format!("{head}\n{}", self.text.get(0..self.text.len()));
        if store(to, all.as_bytes()).is_ok() {
            self.kept = self.text.turn;
        }
    }
    fn revive(from: &Path) -> Option<Self> {
        use super::text::Code;
        let all = std::fs::read_to_string(from).ok()?;
        let (head, words) = all.split_once('\n')?;
        let head: serde_json::Value = serde_json::from_str(head).ok()?;
        let owner = head["owner"].as_u64()? as u32;
        // Another window that is still open writes in it.
        if owner != std::process::id() && alive(owner) {
            return None;
        }
        let mut p = Self::new();
        let code = [
            Code::Utf8,
            Code::Marked,
            Code::Utf16,
            Code::Utf16Big,
            Code::Old,
        ];
        let code = code.get(head["code"].as_u64()? as usize)?;
        p.text = Text::new(words, *code, head["windows"].as_bool()?);
        p.text.saved = 0;
        p.path = head["path"].as_str().map(PathBuf::from);
        p.stamp = p
            .path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
        let mut at = (head["caret"].as_u64()? as usize).min(words.len());
        while !words.is_char_boundary(at) {
            at -= 1;
        }
        p.go(at, false);
        p.draft = Some(from.into());
        p.kept = 0;
        Some(p)
    }
}
fn alive(id: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            id,
        ) else {
            return false;
        };
        let lives = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        let _ = CloseHandle(h);
        lives
            && crate::ledger::image(id)
                .is_some_and(|p| p.ends_with("App.exe") || p.ends_with("aether-app.exe"))
    }
}
struct How {
    size: f32,
    mono: bool,
    width: Option<f32>,
    marks: bool,
}
impl Notes {
    pub fn new(path: Option<PathBuf>, demo: bool) -> Self {
        let mut papers = vec![];
        if demo {
            papers = sample();
        } else if let Some(path) = path {
            papers.extend(Paper::read(&path).ok());
        } else if let Some(all) = home().and_then(|h| std::fs::read_dir(h).ok()) {
            let mut all: Vec<PathBuf> = all
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "draft"))
                .collect();
            all.sort();
            papers.extend(all.iter().filter_map(|p| Paper::revive(p)));
        }
        if papers.is_empty() {
            papers.push(Paper::new());
        }
        Self {
            papers,
            at: 0,
            page: [0.; 4],
            glide: 0.,
            wrap: true,
            mono: false,
            size: 15.,
            find: None,
            swap: None,
            found: (vec![], 0, String::new()),
            typed: Instant::now(),
            by_word: false,
            asked: None,
            demo,
        }
    }
    fn how(&self) -> How {
        let p = &self.papers[self.at];
        How {
            size: self.size,
            mono: self.mono,
            width: self.wrap.then_some(self.page[2]),
            marks: p
                .path
                .as_ref()
                .is_none_or(|p| p.extension().is_some_and(|e| e == "md")),
        }
    }
    fn paper(&mut self) -> &mut Paper {
        &mut self.papers[self.at]
    }
    fn open(&mut self, path: &Path, c: &mut Cue) {
        if let Some(i) = self
            .papers
            .iter()
            .position(|p| p.path.as_deref() == Some(path))
        {
            self.at = i;
            return;
        }
        match Paper::read(path) {
            Ok(p) => {
                if self.papers[self.at].empty() {
                    self.papers[self.at] = p;
                } else {
                    self.papers.push(p);
                    self.at = self.papers.len() - 1;
                }
                c.veil(self.page);
            }
            Err(_) => c.say("Tệp này không phải văn bản, hoặc không đọc được"),
        }
    }
    fn dialog(&self, save: bool, c: &Cue) -> Option<PathBuf> {
        unsafe {
            let id = if save {
                &FileSaveDialog
            } else {
                &FileOpenDialog
            };
            let d: IFileDialog = CoCreateInstance(id, None, CLSCTX_INPROC_SERVER).ok()?;
            let kinds = [
                COMDLG_FILTERSPEC {
                    pszName: w!("Văn bản"),
                    pszSpec: w!("*.txt;*.md;*.log;*.json;*.csv;*.ini"),
                },
                COMDLG_FILTERSPEC {
                    pszName: w!("*.*"),
                    pszSpec: w!("*.*"),
                },
            ];
            d.SetFileTypes(&kinds).ok()?;
            if save {
                let name = self.papers[self.at].name();
                let clean: String = name.chars().filter(|c| crate::haul::allowed(*c)).collect();
                let _ = d.SetFileName(&HSTRING::from(clean.trim()));
                let _ = d.SetDefaultExtension(w!("txt"));
            } else {
                let _ = d.SetFileTypeIndex(2);
            }
            d.Show(c.window).ok()?;
            let raw = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0.cast()));
            s.map(PathBuf::from)
        }
    }
    /// False when it was not saved after all.
    fn save(&mut self, other: bool, c: &mut Cue) -> bool {
        let known = self.papers[self.at].path.clone().filter(|_| !other);
        let Some(to) = known.or_else(|| self.dialog(true, c)) else {
            return false;
        };
        match self.paper().save(&to) {
            Ok(()) => {
                c.say("Đã lưu");
                true
            }
            Err(_) => {
                c.say("Chưa lưu được vào chỗ đó. Chữ của bạn vẫn còn đây");
                false
            }
        }
    }
    fn drop_tab(&mut self, i: usize, c: &mut Cue) {
        self.papers[i].forget();
        self.papers.remove(i);
        if self.papers.is_empty() {
            self.papers.push(Paper::new());
            c.shut = true;
        }
        self.at = self.at.min(self.papers.len() - 1);
        if i < self.at {
            self.at -= 1;
        }
        self.found.1 = 0;
    }
    fn shut_tab(&mut self, i: usize, c: &mut Cue) {
        let p = &self.papers[i];
        if p.empty() || p.text.fresh() {
            return self.drop_tab(i, c);
        }
        self.asked = Some(i);
        let title = crate::words::name(&p.name());
        c.ask(
            &title,
            "Giấy này có chữ chưa lưu.",
            vec![
                item(DO + 50, "", "Thôi", ""),
                item(DO + 51, "", "Bỏ", ""),
                item(DO + 52, "", "Lưu", ""),
            ],
        );
    }
    fn search(&mut self) {
        let Some(f) = &self.find else { return };
        let p = &self.papers[self.at];
        if self.found.1 != p.text.turn || self.found.2 != f.text {
            self.found = (p.text.find(&f.text, 20_000), p.text.turn, f.text.clone());
        }
    }
    fn jump(&mut self, back: bool) {
        self.search();
        let p = &mut self.papers[self.at];
        let r = p.chosen();
        let list = &self.found.0;
        let next = if back {
            list.iter()
                .rev()
                .find(|f| f.start < r.start)
                .or(list.last())
        } else {
            list.iter()
                .find(|f| f.start >= r.end.max(r.start + usize::from(!r.is_empty())))
                .or(list.first())
        };
        if let Some(f) = next.cloned() {
            (p.anchor, p.caret) = (f.start, f.end);
        }
    }
    fn exchange(&mut self, all: bool, c: &mut Cue) {
        self.search();
        let (Some(new), list) = (
            self.swap.as_ref().map(|s| s.text.clone()),
            self.found.0.clone(),
        ) else {
            return;
        };
        if all {
            // From the end, so that the places before stay where they are. One step to take back.
            let p = &mut self.papers[self.at];
            if let (Some(a), Some(b)) = (list.first(), list.last()) {
                let mut words = p.text.get(a.start..b.end).into_owned();
                for r in list.iter().rev() {
                    words.replace_range(r.start - a.start..r.end - a.start, &new);
                }
                p.text.replace(a.start..b.end, &words, p.caret);
                p.go(a.start, false);
            }
            c.say(&format!("Đã thay {} chỗ", list.len()));
        } else {
            let p = &mut self.papers[self.at];
            if list.contains(&p.chosen()) {
                p.put(&new);
            }
            self.jump(false);
        }
    }
    fn act(&mut self, id: Id, p: &mut Pen, c: &mut Cue) {
        match id - DO {
            0 => {
                self.papers.push(Paper::new());
                self.at = self.papers.len() - 1;
                c.veil(self.page);
            }
            1 => {
                if let Some(path) = self.dialog(false, c) {
                    self.open(&path, c);
                }
            }
            2 => {
                self.save(false, c);
            }
            3 => {
                self.save(true, c);
            }
            4 => {
                let q = self.paper();
                let r = q.chosen();
                let words = q.text.get(r.clone()).into_owned();
                self.find = Some(Field::with(if r.len() < 100 && !words.contains('\n') {
                    &words
                } else {
                    ""
                }));
                p.focus = Some(FIND);
            }
            5 => {
                self.act(DO + 4, p, c);
                self.swap = Some(Field::default());
            }
            6 | 7 => {
                let q = self.paper();
                let r = q.chosen();
                if !r.is_empty() {
                    clip::put(&q.text.get(r));
                    if id - DO == 6 {
                        q.put("");
                    }
                }
            }
            8 => {
                if let Some(s) = clip::text() {
                    self.paper().put(
                        &s.replace("\r\n", "\n")
                            .replace('\r', "\n")
                            .replace('\0', ""),
                    );
                }
            }
            9 => {
                let q = self.paper();
                (q.anchor, q.caret) = (0, q.text.len());
            }
            10 | 11 => {
                let q = self.paper();
                let at = if id - DO == 10 {
                    q.text.undo()
                } else {
                    q.text.redo()
                };
                if let Some(at) = at {
                    q.go(at, false);
                }
            }
            12 => {
                if let Some(d) = self.paper().path.as_ref().and_then(|p| p.parent()) {
                    files::launch("files", d);
                }
            }
            50 => self.asked = None,
            51 => {
                if let Some(i) = self.asked.take() {
                    self.drop_tab(i, c);
                }
            }
            52 => {
                if let Some(i) = self.asked.take() {
                    self.at = i;
                    if self.save(false, c) {
                        self.drop_tab(i, c);
                    }
                }
            }
            60 => {
                let q = self.paper();
                if let Some(path) = q.path.clone()
                    && let Ok(mut new) = Paper::read(&path)
                {
                    (new.caret, new.anchor, new.top) = (
                        q.caret.min(new.text.len()),
                        q.anchor.min(new.text.len()),
                        q.top,
                    );
                    q.forget();
                    *q = new;
                    q.top.0 = q.top.0.min(q.text.count() - 1);
                }
            }
            61 => {
                // The own words stay. The file is what it is until they are saved.
                let q = self.paper();
                q.stamp = q
                    .path
                    .as_ref()
                    .and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
                q.text.saved = 0;
            }
            _ => {}
        }
    }
    fn tabs(&mut self, p: &mut Pen) {
        let w = p.size[0];
        p.icon("\u{e8a5}", [16., 12., 24., 24.], 16., LOUD);
        let room = w - 48. - 44. - 124.;
        let wide = (room / self.papers.len() as f32).clamp(56., 190.);
        let mut x = 48.;
        for (i, q) in self.papers.iter().enumerate() {
            if x + wide > w - 160. {
                break;
            }
            let id = TAB + i as u64;
            let at = [x, 8., wide - 4., 31.];
            let on = i == self.at;
            let close = GONE + i as u64;
            let hot = p.hot == Some(id) || p.hot == Some(close);
            if on || hot {
                p.plate(at, 10., if on { 0.11 } else { 0.05 });
            }
            let name = q.name();
            p.raw(
                &name,
                [x + 13., 8., wide - 48., 31.],
                Face::Text,
                13.,
                if on { LOUD } else { CALM },
                Side::Left,
            );
            p.spot(id, at, Kind::Choice(on), &crate::words::name(&name));
            let end = [x + wide - 32., 12., 24., 24.];
            if hot || on && self.papers.len() > 1 {
                p.icon(
                    "\u{e8bb}",
                    end,
                    8.,
                    if p.hot == Some(close) { LOUD } else { CALM },
                );
                p.spot(close, end, Kind::Button, "Đóng giấy");
            } else if !q.text.fresh() && !q.empty() {
                p.dot([x + wide - 20., 24.], 3., 1., 0.8);
            }
            x += wide;
        }
        p.button(NEW, [x + 2., 8., 32., 31.], "\u{e710}", "Giấy mới", false);
    }
}
impl App for Notes {
    fn name(&self) -> String {
        crate::words::name(&self.papers[self.at].name())
    }
    fn size(&self) -> [i32; 2] {
        [860, 700]
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        if p.focus.is_none() {
            p.focus = Some(PAGE);
        }
        self.tabs(p);
        let mut top = HEAD + 14.;
        let blink = c.blink(self.typed);
        if self.find.is_some() {
            self.search();
            let two = self.swap.is_some();
            let at = [20., HEAD + 6., w - 40., if two { 86. } else { 46. }];
            p.plate(at, 14., 0.05);
            let field = (at[2] - 220.).min(420.);
            if let Some(f) = &self.find {
                p.field(
                    FIND,
                    [at[0] + 8., at[1] + 7., field, 32.],
                    "\u{e721}",
                    f,
                    "Tìm trong giấy",
                    blink,
                );
            }
            let q = &self.papers[self.at];
            let r = q.chosen();
            let n = self.found.0.iter().position(|f| *f == r);
            let words = match (self.found.0.len(), n) {
                (0, _) => "0".into(),
                (all, Some(n)) => format!("{}/{all}", n + 1),
                (all, None) => format!("{all}"),
            };
            p.raw(
                &words,
                [at[0] + field + 16., at[1] + 7., 64., 32.],
                Face::Text,
                12.,
                CALM,
                Side::Left,
            );
            for (i, (id, g, name)) in [
                (PREV, "\u{e70e}", "Chỗ trước"),
                (NEXT, "\u{e70d}", "Chỗ sau"),
                (HIDE, "\u{e8bb}", "Đóng"),
            ]
            .into_iter()
            .enumerate()
            {
                p.button(
                    id,
                    [at[0] + at[2] - 116. + i as f32 * 36., at[1] + 7., 32., 32.],
                    g,
                    name,
                    false,
                );
            }
            if let Some(s) = &self.swap {
                p.field(
                    SWAP,
                    [at[0] + 8., at[1] + 46., field, 32.],
                    "\u{e8ab}",
                    s,
                    "Thay bằng",
                    blink,
                );
                p.pill(
                    ONE,
                    [at[0] + field + 16., at[1] + 46., 74., 32.],
                    "",
                    "Thay",
                    false,
                );
                p.pill(
                    ALL,
                    [at[0] + field + 96., at[1] + 46., 96., 32.],
                    "",
                    "Thay hết",
                    false,
                );
            }
            top = at[1] + at[3] + 10.;
        }
        // A page is not wider than one can read.
        let wide = if self.wrap {
            (w - 72.).min(860.)
        } else {
            w - 72.
        };
        let side = if self.wrap { (w - wide) * 0.5 } else { 36. };
        self.page = [side, top, wide, h - top - FOOT];
        let page = self.page;
        let how = self.how();
        let on = p.focus == Some(PAGE);
        if self.glide.abs() > 0.4 {
            let by = self.glide * (1. - (-20. * c.dt).exp());
            self.glide -= by;
            self.papers[self.at].shift(by, p, &how);
            c.moving = true;
        }
        let q = &mut self.papers[self.at];
        p.spot(
            PAGE,
            [0., top, w - 14., h - top - FOOT],
            Kind::Field,
            "Giấy",
        );
        p.clip([page[0] - 8., page[1], page[2] + 22., page[3]]);
        let chosen = q.chosen();
        let (mut i, mut y) = (q.top.0, page[1] - q.top.1);
        while y < page[1] + page[3] && i < q.text.count() {
            let r = q.text.line(i);
            let mut marks: Vec<(u32, u32, f32)> = vec![];
            if self.find.is_some() {
                let from = self.found.0.partition_point(|f| f.end <= r.start);
                for f in self.found.0[from..]
                    .iter()
                    .take_while(|f| f.start < r.end)
                    .take(200)
                {
                    let a = q.units(i, f.start);
                    marks.push((a, q.units(i, f.end) - a, 0.12));
                }
            }
            if chosen.start < r.end && chosen.end > r.start {
                let a = q.units(i, chosen.start);
                marks.push((a, q.units(i, chosen.end) - a, if on { 0.26 } else { 0.16 }));
            }
            let across = chosen.start <= r.end && chosen.end > r.end;
            let Some(l) = q.line(i, p, &how) else { break };
            for (a, n, light) in marks {
                let mut boxes = [DWRITE_HIT_TEST_METRICS::default(); 64];
                let mut count = 0;
                unsafe {
                    let _ =
                        l.layout
                            .HitTestTextRange(a, n, page[0], y, Some(&mut boxes), &mut count);
                }
                for b in &boxes[..(count as usize).min(64)] {
                    p.fill([b.left, b.top, b.width, b.height], 3., 1., light);
                }
            }
            if across {
                // The end of a line is chosen as well.
                p.fill(
                    [
                        page[0] + l.words.size[0],
                        y + l.high - how.size * 1.55,
                        6.,
                        how.size * 1.33,
                    ],
                    2.,
                    1.,
                    0.2,
                );
            }
            p.lay(&l.words, [page[0], y], LOUD);
            y += l.high;
            i += 1;
        }
        if let Some([cx, cy, ch]) = q.stand(q.caret, p, &how) {
            let line = q.text.line_of(q.caret);
            if line >= q.top.0 && line < i {
                let mut at = page[1] - q.top.1 + cy;
                for k in q.top.0..line {
                    at += q.line(k, p, &how).map_or(0., |l| l.high);
                }
                if on {
                    c.caret = Some([page[0] + cx, at]);
                    if blink {
                        p.fill([page[0] + cx - 0.5, at, 1.6, ch], 0.8, 1., 1.);
                    }
                }
            }
        }
        if q.empty() {
            p.text(
                "Viết gì đó. Chữ tự được giữ lại",
                [page[0] + 4., page[1], page[2], how.size * 1.5],
                Face::Text,
                how.size,
                0.42,
                Side::Left,
            );
        }
        p.unclip();
        // How far one is, by lines.
        let all = q.text.count() as f32;
        if all > 1. && (q.top.0 > 0 || y >= page[1] + page[3]) {
            let seen = (i - q.top.0) as f32;
            let long = (page[3] * seen / (all + seen)).max(28.);
            let from = page[1] + (page[3] - long) * (q.top.0 as f32 / (all - 1.).max(1.));
            let hot = p.hot == Some(BAR) || p.held == Some(BAR);
            let wide = if hot { 5. } else { 3. };
            p.fill(
                [w - wide - 4., from, wide, long],
                wide * 0.5,
                1.,
                if hot { 0.5 } else { 0.22 },
            );
            p.spot(BAR, [w - 13., page[1], 13., page[3]], Kind::Ground, "");
        }
        let line = q.text.line_of(q.caret);
        let col = q.text.get(q.text.line(line).start..q.caret).chars().count() + 1;
        let mut words = format!("Dòng {}, cột {col}", line + 1);
        if !chosen.is_empty() {
            words = format!("{words}  ·  Đã chọn {}", q.text.get(chosen).chars().count());
        }
        p.text(
            &words,
            [22., h - FOOT, w * 0.5, FOOT - 4.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
        let code = format!(
            "{}  ·  {}",
            q.text.code.name(),
            if q.text.windows { "CRLF" } else { "LF" }
        );
        p.raw(
            &code,
            [w * 0.5, h - FOOT, w * 0.5 - 140., FOOT - 4.],
            Face::Text,
            12.,
            CALM,
            Side::Right,
        );
        for (i, (id, g, name, on)) in [
            (MORE, "\u{e712}", "Thêm", false),
            (FACE, "\u{e943}", "Chữ đều nhau", self.mono),
            (WRAP, "\u{e751}", "Xuống dòng theo cửa sổ", self.wrap),
        ]
        .into_iter()
        .enumerate()
        {
            p.button(
                id,
                [w - 44. - i as f32 * 34., h - FOOT - 1., 30., 26.],
                g,
                name,
                on,
            );
        }
        // Words that are not in a file yet are put beside after a moment of rest.
        if !self.demo && self.papers.iter().any(|q| q.kept != q.text.turn) {
            c.after(Duration::from_millis(1200));
        }
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        let page = self.page;
        match e {
            Event::Wake => {
                if !self.demo && self.typed.elapsed().as_millis() > 1000 {
                    self.papers.iter_mut().for_each(Paper::keep);
                }
            }
            Event::Press { id, at, again, key } => {
                self.typed = Instant::now();
                match id {
                    PAGE => {
                        p.focus = Some(PAGE);
                        self.glide = 0.;
                        let how = self.how();
                        let q = self.paper();
                        let to = q.under(at, p, &how, page);
                        q.column = None;
                        match again {
                            1 => q.go(to, key.shift),
                            2 => {
                                let r = q.text.word(to);
                                (q.anchor, q.caret) = (r.start, r.end);
                            }
                            _ => {
                                let r = q.text.line(q.text.line_of(to));
                                (q.anchor, q.caret) = (r.start, r.end);
                            }
                        }
                        self.by_word = again == 2;
                    }
                    FIND | SWAP => p.focus = Some(id),
                    BAR => {
                        self.on(Event::Pull { id, at }, p, c);
                    }
                    i if (TAB..GONE).contains(&i) => {
                        let i = (i - TAB) as usize;
                        if i != self.at {
                            self.at = i;
                            self.found.1 = 0;
                            c.veil(page);
                        }
                    }
                    _ => {}
                }
            }
            Event::Pull { id: BAR, at } => {
                let q = self.paper();
                let part = ((at[1] - page[1]) / page[3]).clamp(0., 1.);
                q.top = ((part * (q.text.count() - 1) as f32) as usize, 0.);
            }
            Event::Pull { id: PAGE, at } => {
                let how = self.how();
                let word = self.by_word;
                let q = self.paper();
                let to = q.under(at, p, &how, page);
                q.caret = if word {
                    let r = q.text.word(to);
                    if to < q.anchor { r.start } else { r.end }
                } else {
                    to
                };
                if at[1] < page[1] || at[1] > page[1] + page[3] {
                    q.follow(p, &how, page);
                }
            }
            Event::Click { id, .. } => match id {
                NEW => self.act(DO, p, c),
                WRAP => {
                    self.wrap = !self.wrap;
                    self.paper().top.1 = 0.;
                }
                FACE => self.mono = !self.mono,
                PREV | NEXT => {
                    self.jump(id == PREV);
                    let how = self.how();
                    self.paper().follow(p, &how, page);
                }
                HIDE => (self.find, self.swap, p.focus) = (None, None, Some(PAGE)),
                ONE | ALL => self.exchange(id == ALL, c),
                MORE => {
                    let [w, h] = p.size;
                    let mut place = item(DO + 12, "\u{e838}", "Mở chỗ chứa", "");
                    place.on = self.paper().path.is_some();
                    c.menu(
                        [w - 260., h - 40.],
                        vec![
                            item(DO + 1, "\u{e8e5}", "Mở…", "Ctrl O"),
                            item(DO + 2, "\u{e74e}", "Lưu", "Ctrl S"),
                            item(DO + 3, "\u{e792}", "Lưu thành…", "Ctrl Shift S"),
                            item(DO + 4, "\u{e721}", "Tìm", "Ctrl F"),
                            item(DO + 5, "\u{e8ab}", "Thay", "Ctrl H"),
                            place,
                        ],
                    );
                }
                i if i >= GONE => self.shut_tab((i - GONE) as usize, c),
                _ => return false,
            },
            Event::Right { id: Some(PAGE), at } => {
                let some = !self.paper().chosen().is_empty();
                let mut cut = item(DO + 6, "\u{e8c6}", "Cắt", "Ctrl X");
                let mut copy = item(DO + 7, "\u{e8c8}", "Chép", "Ctrl C");
                (cut.on, copy.on) = (some, some);
                c.menu(
                    at,
                    vec![
                        cut,
                        copy,
                        item(DO + 8, "\u{e77f}", "Dán", "Ctrl V"),
                        item(DO + 9, "\u{e8b3}", "Chọn hết", "Ctrl A"),
                        item(DO + 10, "\u{e7a7}", "Hoàn tác", "Ctrl Z"),
                    ],
                );
            }
            Event::Chosen(id) => {
                self.act(id, p, c);
                let how = self.how();
                self.paper().follow(p, &how, page);
            }
            Event::Wheel { by, key, .. } => {
                if key.ctrl {
                    self.size = (self.size + by).clamp(10., 40.);
                } else {
                    self.glide -= by * self.size * 4.6;
                }
            }
            Event::Type(ch) => {
                self.typed = Instant::now();
                match p.focus {
                    Some(FIND) => {
                        if let Some(f) = &mut self.find {
                            f.put(&ch.to_string());
                        }
                        let q = self.paper();
                        q.caret = q.chosen().start;
                        q.anchor = q.caret;
                        self.jump(false);
                    }
                    Some(SWAP) => {
                        if let Some(f) = &mut self.swap {
                            f.put(&ch.to_string());
                        }
                        return true;
                    }
                    _ => {
                        p.focus = Some(PAGE);
                        self.paper().put(&ch.to_string());
                    }
                }
                let how = self.how();
                self.paper().follow(p, &how, page);
            }
            Event::Key(k) => return self.key(k, p, c),
            Event::Paths { list, .. } => {
                for path in list.iter().take(20) {
                    self.open(path, c);
                }
            }
            Event::Front(true) if !self.demo => {
                // Somebody else may have written in the file meanwhile.
                let q = &self.papers[self.at];
                let new = q
                    .path
                    .as_ref()
                    .and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
                if new.is_some() && new != q.stamp && q.stamp.is_some() {
                    if q.text.fresh() {
                        self.act(DO + 60, p, c);
                        c.say("Tệp đã đổi ở nơi khác, đã đọc lại");
                    } else {
                        let title = crate::words::name(&q.name());
                        c.ask(
                            &title,
                            "Tệp này đã đổi ở nơi khác, và ở đây cũng có chữ chưa lưu.",
                            vec![
                                item(DO + 61, "", "Giữ của tôi", ""),
                                item(DO + 60, "", "Đọc lại tệp", ""),
                            ],
                        );
                    }
                }
            }
            Event::Front(false) if !self.demo => self.papers.iter_mut().for_each(Paper::keep),
            _ => return false,
        }
        true
    }
    fn leave(&mut self, _: &mut Cue) -> bool {
        // Nobody is asked at the door. What is not saved is kept, and is here the next time.
        if !self.demo {
            self.papers.iter_mut().for_each(Paper::keep);
        }
        true
    }
}
impl Notes {
    fn key(&mut self, k: Key, p: &mut Pen, c: &mut Cue) -> bool {
        self.typed = Instant::now();
        let page = self.page;
        if k.ctrl && !k.alt {
            let todo = match k.code {
                0x4e | 0x54 => Some(0),
                0x4f => Some(1),
                0x53 => Some(if k.shift { 3 } else { 2 }),
                0x46 => Some(4),
                0x48 => Some(5),
                _ => None,
            };
            if let Some(n) = todo {
                self.act(DO + n, p, c);
                return true;
            }
            match k.code {
                0x57 => {
                    self.shut_tab(self.at, c);
                    return true;
                }
                0x09 => {
                    let n = self.papers.len();
                    self.at = (self.at + if k.shift { n - 1 } else { 1 }) % n;
                    self.found.1 = 0;
                    c.veil(page);
                    return true;
                }
                0xbb | 0x6b => self.size = (self.size + 1.).min(40.),
                0xbd | 0x6d => self.size = (self.size - 1.).max(10.),
                0x30 => self.size = 15.,
                _ => {}
            }
        }
        if matches!(p.focus, Some(FIND | SWAP)) {
            let find = p.focus == Some(FIND);
            match k.code {
                0x1b => (self.find, self.swap, p.focus) = (None, None, Some(PAGE)),
                0x0d if find => self.jump(k.shift),
                0x0d => self.exchange(k.ctrl, c),
                0x09 if self.swap.is_some() => p.focus = Some(if find { SWAP } else { FIND }),
                _ => {
                    let f = if find { &mut self.find } else { &mut self.swap };
                    if let Some(f) = f {
                        f.key(&k);
                    }
                    return true;
                }
            }
            let how = self.how();
            self.paper().follow(p, &how, page);
            return true;
        }
        if k.code == 0x72 {
            self.jump(k.shift);
        } else if k.code == 0x1b {
            if self.find.is_none() {
                return false;
            }
            (self.find, self.swap) = (None, None);
        } else if p.focus != Some(PAGE) {
            return false;
        }
        let how = self.how();
        let q = self.paper();
        let line = q.text.line_of(q.caret);
        let mut keep = false;
        let to = match k.code {
            0x25 if !k.shift && !k.ctrl && !q.chosen().is_empty() => Some(q.chosen().start),
            0x27 if !k.shift && !k.ctrl && !q.chosen().is_empty() => Some(q.chosen().end),
            0x25 => Some(if k.ctrl {
                q.text.word_before(q.caret)
            } else {
                q.text.before(q.caret)
            }),
            0x27 => Some(if k.ctrl {
                q.text.word_after(q.caret)
            } else {
                q.text.after(q.caret)
            }),
            0x26 | 0x28 if k.alt => {
                // The line itself goes up or down.
                let down = k.code == 0x28;
                let other = if down { line + 1 } else { line.wrapping_sub(1) };
                if other < q.text.count() {
                    let (a, b) = (q.text.line(line.min(other)), q.text.line(line.max(other)));
                    let words = format!("{}\n{}", q.text.get(b.clone()), q.text.get(a.clone()));
                    let (col, long) = (q.caret - q.text.line(line).start, b.len() + 1);
                    q.text.replace(a.start..b.end, &words, q.caret);
                    q.go(a.start + col + if down { long } else { 0 }, false);
                }
                None
            }
            0x26 | 0x28 => {
                keep = true;
                q.step(k.code == 0x28, p, &how)
            }
            0x21 | 0x22 => {
                keep = true;
                let n = (page[3] / (how.size * 1.6)) as usize;
                for _ in 0..n.saturating_sub(2) {
                    if let Some(at) = q.step(k.code == 0x22, p, &how) {
                        q.caret = at;
                    }
                }
                Some(q.caret)
            }
            0x24 if k.ctrl => Some(0),
            0x23 if k.ctrl => Some(q.text.len()),
            0x24 => {
                // First to where the words begin, then to the edge.
                let r = q.text.line(line);
                let lead = q
                    .text
                    .get(r.clone())
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .map(char::len_utf8)
                    .sum::<usize>();
                Some(if q.caret == r.start + lead {
                    r.start
                } else {
                    r.start + lead
                })
            }
            0x23 => Some(q.text.line(line).end),
            0x08 | 0x2e => {
                if q.chosen().is_empty() {
                    q.anchor = match (k.code, k.ctrl) {
                        (8, true) => q.text.word_before(q.caret),
                        (8, _) => q.text.before(q.caret),
                        (_, true) => q.text.word_after(q.caret),
                        _ => q.text.after(q.caret),
                    };
                }
                q.put("");
                None
            }
            0x0d => {
                // The new line begins as far in as the last one, and a list goes on.
                let r = q.text.line(line);
                let s = q
                    .text
                    .get(r.start..q.caret.clamp(r.start, r.end))
                    .into_owned();
                let lead: String = s.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                let rest = &s[lead.len()..];
                let mark = ["- [ ] ", "- [x] ", "- ", "* "]
                    .into_iter()
                    .find(|m| rest.starts_with(m));
                match mark {
                    Some(m) if rest == m => {
                        q.anchor = r.start;
                        q.put("");
                    }
                    Some(m) => q.put(&format!("\n{lead}{}", m.replace('x', " "))),
                    None => q.put(&format!("\n{lead}")),
                }
                None
            }
            0x09 => {
                let r = q.chosen();
                let (a, b) = (q.text.line_of(r.start), q.text.line_of(r.end));
                if a == b && !k.shift {
                    q.put("\t");
                } else {
                    let all = q.text.line(a).start..q.text.line(b).end;
                    let words = q.text.get(all.clone()).into_owned();
                    let new: Vec<String> = words
                        .split('\n')
                        .map(|l| {
                            if !k.shift {
                                format!("\t{l}")
                            } else if let Some(l) = l.strip_prefix('\t') {
                                l.into()
                            } else {
                                l[l.len()
                                    - l.trim_start_matches(' ')
                                        .len()
                                        .max(l.len().saturating_sub(4))..]
                                    .into()
                            }
                        })
                        .collect();
                    let new = new.join("\n");
                    q.text.replace(all.clone(), &new, q.caret);
                    (q.anchor, q.caret) = (all.start, all.start + new.len());
                }
                None
            }
            0x41 if k.ctrl => {
                self.act(DO + 9, p, c);
                return true;
            }
            0x58 | 0x43 | 0x56 | 0x5a | 0x59 if k.ctrl => {
                let n = match k.code {
                    0x58 => 6,
                    0x43 => 7,
                    0x56 => 8,
                    0x5a if !k.shift => 10,
                    _ => 11,
                };
                self.act(DO + n, p, c);
                None
            }
            0x1b | 0x72 => None,
            // Everything else that is a letter comes as one.
            _ => return !k.alt && !k.ctrl && !(0x70..0x88).contains(&k.code),
        };
        let q = self.paper();
        if let Some(to) = to {
            if !keep {
                q.column = None;
            }
            q.go(to, k.shift);
        }
        q.follow(p, &how, page);
        true
    }
}
fn sample() -> Vec<Paper> {
    let mut a = Paper::new();
    a.text = Text::new(
        "# Kịch bản lần 4\n\nCảnh 1. Bến cảng, trước lúc trời sáng.\n\nSương từ mặt nước dâng lên, chậm và dày. Chiếc thuyền cuối cùng rời bến mà không bật đèn. Trên bờ, một người đứng yên, tay còn cầm sợi dây vừa tháo.\n\n- [x] Xin phép quay ở bến\n- [x] Thuê máy tạo khói\n- [ ] Hỏi lại giờ thủy triều\n- [ ] Thu tiếng nước lúc vắng người\n\nLời thoại đầu tiên chỉ vang lên sau bốn mươi giây. Trước đó chỉ có tiếng nước.\n\nCảnh 2. Trong khoang thuyền.\n\nÁnh sáng lọt qua khe ván thành từng vệt. Khói thuốc trôi ngang, để lộ ra tấm ảnh cũ ghim trên vách.\n",
        text::Code::Utf8,
        true,
    );
    a.path = Some(r"D:\Dự án\Phim ngắn\Kịch bản lần 4.md".into());
    a.caret = a.text.line(4).start + 60;
    a.anchor = a.text.line(4).start + 27;
    let mut b = Paper::new();
    b.text = Text::new("Mua thêm pin cho máy thu", text::Code::Utf8, true);
    b.text.saved = 0;
    let mut c = Paper::new();
    c.path = Some("lịch quay.csv".into());
    vec![a, b, c]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_paper_is_saved_and_a_draft_comes_back() {
        let dir = std::env::temp_dir().join(format!("aether-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Giấy.txt");
        std::fs::write(&file, "một\r\nhai").unwrap();
        let mut p = Paper::read(&file).unwrap();
        // In the middle of a letter of three bytes: it stays whole, and so does the paper.
        p.go(3, false);
        p.put("!");
        p.save(&file).unwrap();
        assert_eq!(
            std::fs::read(&file).unwrap(),
            "m!ột\r\nhai".as_bytes().to_vec().as_slice()
        );
        assert!(
            p.text.fresh() && dir.read_dir().unwrap().count() == 1,
            "nothing is left beside it"
        );
        // As if the machine had stopped here.
        p.put("chưa lưu");
        p.draft = Some(dir.join("x.draft"));
        p.keep();
        let q = Paper::revive(&dir.join("x.draft")).unwrap();
        assert_eq!(q.text.get(0..q.text.len()), p.text.get(0..p.text.len()));
        assert!(q.path == Some(file) && !q.text.fresh() && q.caret == p.caret);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
