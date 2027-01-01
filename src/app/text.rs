//! The words of a paper. They lie in one piece of memory with a gap where one writes,
//! beside a list of where each line begins. A file of a hundred megabytes needs a
//! hundred megabytes, and a letter in the middle of it costs nothing one could notice.
use super::*;
use std::borrow::Cow;
use std::ops::Range;

/// Longer lines are cut for the screen. In the file they stay whole.
const LONG: usize = 3000;
/// So much of what was changed can be taken back.
const PAST: usize = 48 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Utf8,
    /// With three bytes in front that say so.
    Marked,
    Utf16,
    Utf16Big,
    /// The old one of this Windows.
    Old,
}
impl Code {
    pub fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Marked => "UTF-8 BOM",
            Self::Utf16 => "UTF-16 LE",
            Self::Utf16Big => "UTF-16 BE",
            Self::Old => "ANSI",
        }
    }
}
#[derive(Clone, Debug)]
struct Change {
    at: usize,
    gone: String,
    new: String,
    when: Instant,
    caret: usize,
}
#[derive(Clone, Debug)]
pub struct Text {
    bytes: Vec<u8>,
    gap: Range<usize>,
    /// Where each line begins, the first one at 0.
    starts: Vec<usize>,
    past: Vec<Change>,
    next: Vec<Change>,
    kept: usize,
    /// Each change makes it another one.
    pub turn: u64,
    pub saved: u64,
    pub code: Code,
    pub windows: bool,
}
fn lines(s: &str, from: usize, out: &mut Vec<usize>) {
    let b = s.as_bytes();
    let mut last = 0;
    let cut = |last: &mut usize, end: usize, out: &mut Vec<usize>| {
        while end - *last > LONG {
            let mut n = *last + LONG;
            while !s.is_char_boundary(n) {
                n -= 1;
            }
            out.push(from + n);
            *last = n;
        }
    };
    for i in memchr::memchr_iter(b'\n', b) {
        cut(&mut last, i, out);
        out.push(from + i + 1);
        last = i + 1;
    }
    cut(&mut last, b.len(), out);
}
impl Default for Text {
    fn default() -> Self {
        Self::new("", Code::Utf8, true)
    }
}
impl Text {
    pub fn new(s: &str, code: Code, windows: bool) -> Self {
        let mut starts = vec![0];
        lines(s, 0, &mut starts);
        Self {
            bytes: s.as_bytes().to_vec(),
            gap: s.len()..s.len(),
            starts,
            past: vec![],
            next: vec![],
            kept: 0,
            turn: 1,
            saved: 1,
            code,
            windows,
        }
    }
    /// What a file says, whatever it was written in. None when it is not made of words.
    pub fn read(raw: Vec<u8>) -> Option<Self> {
        use windows::Win32::Globalization::*;
        let wide = |b: &[u8], big: bool| {
            let two = b.as_chunks::<2>().0.iter();
            let units: Vec<u16> = two
                .map(|c| {
                    if big {
                        u16::from_be_bytes(*c)
                    } else {
                        u16::from_le_bytes(*c)
                    }
                })
                .collect();
            String::from_utf16_lossy(&units)
        };
        let (text, code) = if let Some(b) = raw.strip_prefix(&[0xef, 0xbb, 0xbf]) {
            (String::from_utf8_lossy(b).into_owned(), Code::Marked)
        } else if let Some(b) = raw.strip_prefix(&[0xff, 0xfe]) {
            (wide(b, false), Code::Utf16)
        } else if let Some(b) = raw.strip_prefix(&[0xfe, 0xff]) {
            (wide(b, true), Code::Utf16Big)
        } else {
            match String::from_utf8(raw) {
                Ok(s) => (s, Code::Utf8),
                Err(e) => {
                    let raw = e.into_bytes();
                    if raw.iter().take(8000).any(|b| *b == 0) {
                        return None;
                    }
                    let n = unsafe {
                        MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), &raw, None)
                    };
                    let mut out = vec![0u16; n.max(0) as usize];
                    unsafe {
                        MultiByteToWideChar(
                            CP_ACP,
                            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
                            &raw,
                            Some(&mut out),
                        )
                    };
                    (String::from_utf16_lossy(&out), Code::Old)
                }
            }
        };
        if text.as_bytes().iter().take(8000).any(|b| *b == 0) {
            return None;
        }
        let windows = text.contains("\r\n") || !text.contains('\n');
        let text = if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text
        };
        Some(Self::new(&text, code, windows))
    }
    /// The bytes for the file. What the old code cannot say is written as UTF-8.
    pub fn write(&mut self) -> Vec<u8> {
        use windows::Win32::Globalization::*;
        let all = self.get(0..self.len()).into_owned();
        let all = if self.windows {
            all.replace('\n', "\r\n")
        } else {
            all
        };
        match self.code {
            Code::Utf8 => all.into_bytes(),
            Code::Marked => [&[0xef, 0xbb, 0xbf], all.as_bytes()].concat(),
            Code::Utf16 => std::iter::once(0xfeff)
                .chain(all.encode_utf16())
                .flat_map(u16::to_le_bytes)
                .collect(),
            Code::Utf16Big => std::iter::once(0xfeff)
                .chain(all.encode_utf16())
                .flat_map(u16::to_be_bytes)
                .collect(),
            Code::Old => {
                let wide: Vec<u16> = all.encode_utf16().collect();
                let mut lost = BOOL(0);
                let mut out = vec![0u8; wide.len() * 3 + 1];
                let n = unsafe {
                    WideCharToMultiByte(
                        CP_ACP,
                        WC_NO_BEST_FIT_CHARS,
                        &wide,
                        Some(&mut out),
                        None,
                        Some(&mut lost),
                    )
                };
                if lost.as_bool() || (n == 0 && !wide.is_empty()) {
                    self.code = Code::Utf8;
                    return all.into_bytes();
                }
                out.truncate(n.max(0) as usize);
                out
            }
        }
    }
    pub fn len(&self) -> usize {
        self.bytes.len() - self.gap.len()
    }
    pub fn count(&self) -> usize {
        self.starts.len()
    }
    fn byte(&self, i: usize) -> u8 {
        self.bytes[if i < self.gap.start {
            i
        } else {
            i + self.gap.len()
        }]
    }
    pub fn get(&self, r: Range<usize>) -> Cow<'_, str> {
        let (g, n) = (self.gap.start, self.gap.len());
        // Only whole letters are ever asked for, and only whole letters are put in. If that
        // should fail once, one letter is wrong, and never is a whole paper gone.
        let words = |b| String::from_utf8_lossy(b);
        if r.end <= g {
            words(&self.bytes[r])
        } else if r.start >= g {
            words(&self.bytes[r.start + n..r.end + n])
        } else {
            let mut s = String::with_capacity(r.len());
            s.push_str(&words(&self.bytes[r.start..g]));
            s.push_str(&words(&self.bytes[g + n..r.end + n]));
            Cow::Owned(s)
        }
    }
    pub fn line_of(&self, at: usize) -> usize {
        self.starts.partition_point(|s| *s <= at) - 1
    }
    /// A line without its end.
    pub fn line(&self, i: usize) -> Range<usize> {
        let from = self.starts[i];
        let to = self.starts.get(i + 1).copied().unwrap_or(self.len());
        let ends = to > from && self.byte(to - 1) == b'\n';
        from..to - usize::from(ends)
    }
    fn swap(&mut self, r: Range<usize>, s: &str) -> String {
        let gone = self.get(r.clone()).into_owned();
        // The gap comes to where something happens.
        let g = self.gap.clone();
        if r.start < g.start {
            self.bytes
                .copy_within(r.start..g.start, g.end - (g.start - r.start));
            self.gap = r.start..g.end - (g.start - r.start);
        } else if r.start > g.start {
            let n = r.start - g.start;
            self.bytes.copy_within(g.end..g.end + n, g.start);
            self.gap = r.start..g.end + n;
        }
        self.gap.end += r.len();
        if self.gap.len() < s.len() {
            let more = s.len() - self.gap.len() + (self.len() / 16).clamp(4096, 8 << 20);
            let tail = self.bytes.len() - self.gap.end;
            self.bytes.resize(self.bytes.len() + more, 0);
            self.bytes
                .copy_within(self.gap.end..self.gap.end + tail, self.gap.end + more);
            self.gap.end += more;
        }
        self.bytes[self.gap.start..self.gap.start + s.len()].copy_from_slice(s.as_bytes());
        self.gap.start += s.len();
        // Lines begin anew from the one before the change to the end of the one after it.
        let mut first = self.line_of(r.start);
        while first > 0 && self.byte_before(self.starts[first], r.start) != b'\n' {
            first -= 1;
        }
        let grown = s.len() as isize - r.len() as isize;
        let after = self.starts.partition_point(|x| *x <= r.end);
        for x in &mut self.starts[after..] {
            *x = (*x as isize + grown) as usize;
        }
        let mut last = after;
        while last < self.starts.len() && self.byte(self.starts[last] - 1) != b'\n' {
            last += 1;
        }
        let from = self.starts[first];
        let to = self.starts.get(last).copied().unwrap_or(self.len());
        let mut new = vec![];
        lines(&self.get(from..to), from, &mut new);
        // The end of the last one is where the next begins, and that is known already.
        if new.last() == Some(&to) && last < self.starts.len() {
            new.pop();
        }
        self.starts.splice(first + 1..last, new);
        self.turn += 1;
        gone
    }
    /// What stood in front of a line before the change. Only what lies before it counts.
    fn byte_before(&self, start: usize, _changed: usize) -> u8 {
        self.byte(start - 1)
    }
    /// The beginning of the letter that a place lies in.
    pub fn whole(&self, at: usize) -> usize {
        let mut i = at.min(self.len());
        while i > 0 && i < self.len() && self.byte(i) & 0xc0 == 0x80 {
            i -= 1;
        }
        i
    }
    pub fn replace(&mut self, r: Range<usize>, s: &str, caret: usize) {
        let r = self.whole(r.start)..self.whole(r.end);
        if r.is_empty() && s.is_empty() {
            return;
        }
        let gone = self.swap(r.clone(), s);
        self.next.clear();
        let now = Instant::now();
        // Letters that are written one after the other are taken back together.
        if let Some(c) = self.past.last_mut() {
            let soon = (now - c.when).as_millis() < 900;
            let on = c.at + c.new.len() == r.start
                && gone.is_empty()
                && s.len() < 5
                && !s.contains('\n');
            let back = c.new.is_empty() && r.end == c.at && s.is_empty() && gone.len() < 5;
            if soon && on && c.gone.is_empty() {
                c.new.push_str(s);
                c.when = now;
                return;
            }
            if soon && back {
                c.gone.insert_str(0, &gone);
                c.at = r.start;
                c.when = now;
                return;
            }
        }
        self.kept += gone.len() + s.len();
        self.past.push(Change {
            at: r.start,
            gone,
            new: s.into(),
            when: now,
            caret,
        });
        while self.kept > PAST && self.past.len() > 1 {
            let old = self.past.remove(0);
            self.kept -= (old.gone.len() + old.new.len()).min(self.kept);
        }
    }
    /// Where the caret belongs then.
    pub fn undo(&mut self) -> Option<usize> {
        let c = self.past.pop()?;
        self.swap(c.at..c.at + c.new.len(), &c.gone);
        let at = c.caret.min(self.len());
        self.next.push(c);
        Some(at)
    }
    pub fn redo(&mut self) -> Option<usize> {
        let c = self.next.pop()?;
        self.swap(c.at..c.at + c.gone.len(), &c.new);
        let at = c.at + c.new.len();
        self.past.push(c);
        Some(at)
    }
    pub fn before(&self, at: usize) -> usize {
        let mut i = at;
        while i > 0 {
            i -= 1;
            while self.byte(i) & 0xc0 == 0x80 {
                i -= 1;
            }
            if !joins(self.char_at(i)) {
                break;
            }
        }
        i
    }
    pub fn after(&self, at: usize) -> usize {
        let mut i = at;
        while i < self.len() {
            i += self.char_at(i).map_or(1, char::len_utf8);
            if i >= self.len() || !joins(self.char_at(i)) {
                break;
            }
        }
        i.min(self.len())
    }
    pub fn char_at(&self, i: usize) -> Option<char> {
        if i >= self.len() {
            return None;
        }
        let n = match self.byte(i) {
            0..0x80 => 1,
            0x80..0xe0 => 2,
            0xe0..0xf0 => 3,
            _ => 4,
        };
        self.get(i..(i + n).min(self.len())).chars().next()
    }
    /// 0 for nothing, 1 for signs, 2 for letters.
    fn class(&self, i: usize) -> u8 {
        self.char_at(i).map_or(0, |c| {
            if c.is_whitespace() {
                0
            } else if c.is_alphanumeric() || c == '_' {
                2
            } else {
                1
            }
        })
    }
    pub fn word_before(&self, mut at: usize) -> usize {
        while at > 0 && self.class(self.before(at)) == 0 {
            at = self.before(at);
        }
        if at > 0 {
            let class = self.class(self.before(at));
            while at > 0 && self.class(self.before(at)) == class {
                at = self.before(at);
            }
        }
        at
    }
    pub fn word_after(&self, mut at: usize) -> usize {
        let class = self.class(at);
        while at < self.len() && class != 0 && self.class(at) == class {
            at = self.after(at);
        }
        while at < self.len() && self.class(at) == 0 {
            at = self.after(at);
        }
        at
    }
    pub fn word(&self, at: usize) -> Range<usize> {
        let at = if at == self.len() && at > 0 {
            self.before(at)
        } else {
            at
        };
        let class = self.class(at);
        let line = self.line(self.line_of(at));
        let (mut from, mut to) = (at, at);
        while from > line.start && self.class(self.before(from)) == class {
            from = self.before(from);
        }
        while to < line.end && self.class(to) == class {
            to = self.after(to);
        }
        from..to
    }
    /// Every place where these words stand. Capitals do not matter.
    pub fn find(&self, what: &str, most: usize) -> Vec<Range<usize>> {
        let low = |c: char| c.to_lowercase().next().unwrap_or(c);
        let want: Vec<char> = what.chars().map(low).collect();
        let Some(first) = want.first().copied() else {
            return vec![];
        };
        // The first byte of the first letter, small and large. All others are skipped
        // sixteen at a time.
        let lead = |c: char| c.encode_utf8(&mut [0; 4]).as_bytes()[0];
        let leads = [
            lead(first),
            lead(first.to_uppercase().next().unwrap_or(first)),
        ];
        let mut out = vec![];
        let end = Instant::now() + Duration::from_millis(400);
        for i in 0..self.count() {
            let r = self.line(i);
            let s = self.get(r.clone());
            let mut skip = 0;
            for n in memchr::memchr2_iter(leads[0], leads[1], s.as_bytes()) {
                if n < skip || s[n..].chars().next().map(low) != Some(first) {
                    continue;
                }
                let mut rest = s[n..].char_indices();
                let same = want
                    .iter()
                    .all(|w| rest.next().is_some_and(|c| low(c.1) == *w));
                if same {
                    let long = rest.next().map_or(s.len() - n, |c| c.0);
                    out.push(r.start + n..r.start + n + long);
                    skip = n + long;
                    if out.len() >= most {
                        return out;
                    }
                }
            }
            if i % 4096 == 0 && Instant::now() > end {
                break;
            }
        }
        out
    }
    pub fn fresh(&self) -> bool {
        self.turn == self.saved
    }
}
fn joins(c: Option<char>) -> bool {
    c.is_some_and(|c| matches!(c, '\u{300}'..='\u{36f}' | '\u{fe00}'..='\u{fe0f}' | '\u{200d}' | '\u{1f3fb}'..='\u{1f3ff}'))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(t: &Text, s: &str) {
        assert_eq!(t.get(0..t.len()), s);
        let mut starts = vec![0];
        lines(s, 0, &mut starts);
        assert_eq!(t.starts, starts, "{s:?}");
    }
    #[test]
    fn a_thousand_changes_are_right_and_can_all_be_taken_back() {
        let first = "Dòng một\nDòng hai\n\nCuối";
        let mut t = Text::new(first, Code::Utf8, true);
        let mut s = first.to_string();
        let mut seed = 7u32;
        let mut roll = |n: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as usize % n.max(1)
        };
        let long = "x".repeat(LONG * 2 + 9);
        for _ in 0..1000 {
            let edge = |s: &str, mut i: usize| {
                while !s.is_char_boundary(i) {
                    i -= 1;
                }
                i
            };
            let a = edge(&s, roll(s.len() + 1));
            let b = edge(&s, (a + roll(9)).min(s.len()));
            let b = b.max(a);
            let new = ["", "a", "\n", "ế", "hai\ndòng", "\n\n", long.as_str()]
                [if roll(40) == 0 { 6 } else { roll(6) }];
            t.replace(a..b, new, a);
            s.replace_range(a..b, new);
            check(&t, &s);
        }
        while t.undo().is_some() {}
        check(&t, first);
        while t.redo().is_some() {}
        check(&t, &s);
    }
    #[test]
    fn a_file_comes_out_as_it_went_in() {
        let words = "Tiếng Việt\r\ncó dấu\r\n";
        let wide: Vec<u8> = [0xff, 0xfe]
            .into_iter()
            .chain(words.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        for raw in [
            words.as_bytes().to_vec(),
            [&[0xef, 0xbb, 0xbf], words.as_bytes()].concat(),
            wide,
            b"a\nb".to_vec(),
            vec![b'a', 0xe9, b'!'],
        ] {
            let mut t = Text::read(raw.clone()).unwrap();
            assert_eq!(t.write(), raw, "{:?}", t.code);
        }
        assert!(
            Text::read(vec![0x4d, 0x5a, 0, 0, 1, 0]).is_none(),
            "a program is no paper"
        );
    }
    #[test]
    fn words_are_found_and_walked() {
        let t = Text::new("Khói đặc, KHÓI tan.\nkhói", Code::Utf8, true);
        assert_eq!(t.find("khói", 99).len(), 3);
        let r = t.word(t.whole(7));
        assert_eq!(t.get(r), "đặc");
        assert_eq!(t.get(t.word_before(t.len())..t.len()), "khói");
        assert_eq!(t.after(2), 4, "one letter, however many bytes");
        // Even a hand that points into a letter breaks nothing.
        let mut t = t;
        t.replace(7..7, "!", 0);
        assert_eq!(t.get(0..t.len()), "Khói !đặc, KHÓI tan.\nkhói");
    }
    #[test]
    fn a_large_paper_is_quick() {
        let line = "2026-12-31 20:14:09 INFO một dòng nhật ký bình thường, không quá dài\n";
        let all = line.repeat(400_000);
        let since = Instant::now();
        let mut t = Text::read(all.into_bytes()).unwrap();
        let opened = since.elapsed();
        let mid = t.line(200_000).start;
        t.replace(mid..mid, "a", mid);
        let since = Instant::now();
        for i in 1..100 {
            t.replace(mid + i..mid + i, "a", mid);
        }
        let each = since.elapsed() / 100;
        println!("{} MB open {opened:?}, a letter {each:?}", t.len() >> 20);
        assert_eq!(t.count(), 400_001);
        if !cfg!(debug_assertions) {
            assert!(each < Duration::from_millis(4), "{each:?}");
        }
    }
}
