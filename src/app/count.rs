//! Sums on a strip of paper. The answer is there while one writes, every line keeps what
//! it was made of, and changing one changes all that stand on it.
use super::*;
use sum::{Shown, Why};

const FIELD: Id = 10;
const BACK: Id = 11;
const ANSWER: Id = 12;
const CLEAR: Id = 20;
const KEYS: Id = 21;
const BAR: Id = 22;
const DO: Id = 30;
const PAD: Id = 100;
const CHIP: Id = 200;
const ROW: Id = 1000;
const TAKE: Id = 100_000;
const LINE: f32 = 38.;
/// Room for what is written and its answer.
const DESK: f32 = 118.;
const LARGE: f32 = 20.;
/// What stands on a key, what it writes, and how it is called.
const PADS: [(&str, &str, &str); 20] = [
    ("C", "", "Xóa dòng này"),
    ("(", "(", "Mở ngoặc"),
    (")", ")", "Đóng ngoặc"),
    ("÷", " ÷ ", "Chia"),
    ("7", "7", "7"),
    ("8", "8", "8"),
    ("9", "9", "9"),
    ("×", " × ", "Nhân"),
    ("4", "4", "4"),
    ("5", "5", "5"),
    ("6", "6", "6"),
    ("−", " − ", "Trừ"),
    ("1", "1", "1"),
    ("2", "2", "2"),
    ("3", "3", "3"),
    ("+", " + ", "Cộng"),
    ("0", "0", "0"),
    (",", ",", "Dấu thập phân"),
    ("%", "%", "Phần trăm"),
    ("=", "", "Bằng"),
];
/// When nothing can be turned into something else, these are at hand.
const MORE: [(&str, &str); 8] = [
    ("√", "√"),
    ("x²", "²"),
    ("xʸ", "^"),
    ("π", "π"),
    ("n!", "!"),
    ("sin", "sin "),
    ("log", "log "),
    ("ans", "ans"),
];

type Answer = Result<Shown, Why>;
pub struct Count {
    /// What was written, and what came out.
    tape: Vec<String>,
    out: Vec<Answer>,
    known: sum::Known,
    field: Field,
    now: Option<(Answer, bool)>,
    /// What the answer can be turned into: its face, and the word for it.
    turns: Vec<[String; 2]>,
    /// A line from above that is being written anew.
    edit: Option<usize>,
    was: Vec<Vec<String>>,
    list: Scroll,
    space: Area,
    down: bool,
    keys: bool,
    lit: Option<(usize, Instant)>,
    typed: Instant,
    /// Where the writing begins, and how far it has moved to the left.
    line: [f32; 2],
    demo: bool,
}
fn file() -> Option<PathBuf> {
    Some(home()?.join("sums.txt"))
}
impl Count {
    pub fn new(demo: bool) -> Self {
        let mut s = Self {
            tape: vec![],
            out: vec![],
            known: sum::Known::default(),
            field: Field::default(),
            now: None,
            turns: vec![],
            edit: None,
            was: vec![],
            list: Scroll::default(),
            space: [0.; 4],
            down: true,
            keys: true,
            lit: None,
            typed: Instant::now(),
            line: [0.; 2],
            demo,
        };
        if demo {
            sample_tape(&mut s);
        } else if let Some(all) = file().and_then(|f| std::fs::read_to_string(f).ok()) {
            s.tape = all.lines().rev().take(200).map(str::to_owned).collect();
            s.tape.reverse();
        }
        s.all();
        s.think();
        s
    }
    /// Every line from the top.
    fn all(&mut self) {
        let (out, known) = sum::all(self.tape.iter().map(String::as_str));
        self.out = out.into_iter().map(|v| v.map(|v| sum::show(&v))).collect();
        self.known = known;
    }
    /// What the line that is being written comes to.
    fn think(&mut self) {
        self.turns.clear();
        if self.field.text.trim().is_empty() {
            self.now = None;
            return;
        }
        // A line from above only knows those before it.
        let known = match self.edit {
            Some(i) => &sum::all(self.tape[..i].iter().map(String::as_str)).1,
            None => &self.known,
        };
        self.now = Some(match sum::early(&self.field.text, known) {
            Ok((v, whole)) => {
                self.turns = sum::others(&v)
                    .into_iter()
                    .map(|u| [u.clone(), u])
                    .collect();
                if let Some(f) = sum::fraction(&v) {
                    let word = if crate::words::english() {
                        "fraction"
                    } else {
                        "phân số"
                    };
                    self.turns.push([f, word.into()]);
                }
                (Ok(sum::show(&v)), whole)
            }
            Err(why) => (Err(why), true),
        });
    }
    fn keep(&mut self) {
        self.was.push(self.tape.clone());
        if self.was.len() > 60 {
            self.was.remove(0);
        }
    }
    fn save(&self) {
        if !self.demo
            && let Some(f) = file()
        {
            let _ = store(&f, self.tape.join("\n").as_bytes());
        }
    }
    fn changed(&mut self) {
        self.all();
        self.think();
        self.save();
    }
    fn put(&mut self, s: &str) {
        // A sign at the very beginning goes on with what came out last.
        let sign = s
            .trim_start()
            .starts_with(['+', '-', '−', '*', '×', '/', '÷', '^', '²', '!', '%']);
        if sign && self.field.text.is_empty() && self.edit.is_none() && !self.tape.is_empty() {
            self.field.put("ans");
        }
        let fresh = self.field.text.is_empty() || self.field.text.ends_with(' ');
        self.field.put(if fresh { s.trim_start() } else { s });
        self.typed = Instant::now();
        self.think();
    }
    fn enter(&mut self, c: &mut Cue) {
        let text = self.field.text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        if let Some((Err(Why::Say(why)), _)) = &self.now {
            c.say(why);
            return;
        }
        // What has no end yet is not kept.
        if !matches!(self.now, Some((Ok(_), true))) {
            return;
        }
        self.keep();
        let at = match self.edit.take() {
            Some(i) if i < self.tape.len() => {
                self.tape[i] = text;
                i
            }
            _ => {
                self.tape.push(text);
                self.down = true;
                self.tape.len() - 1
            }
        };
        if self.tape.len() > 500 {
            self.tape.remove(0);
        }
        self.field = Field::default();
        self.changed();
        self.blow(at, c);
    }
    fn stop(&mut self) {
        self.edit = None;
        self.field = Field::default();
        self.think();
    }
    fn copy(&self, i: usize, c: &mut Cue) {
        if let Some(Ok(s)) = self.out.get(i) {
            clip::put(&s.plain());
            c.say("Đã chép kết quả");
        }
    }
    fn write_again(&mut self, i: usize) {
        if let Some(t) = self.tape.get(i) {
            self.field = Field::with(t);
            self.field.anchor = self.field.caret;
            self.edit = Some(i);
            self.typed = Instant::now();
            self.think();
        }
    }
    /// The answer of a line goes into the one that is written: by name when it has one, so
    /// that it follows when that line changes.
    fn take(&mut self, i: usize) {
        let name = self.tape[i].split_once('=').map(|n| n.0.trim().to_owned());
        let named = name.filter(|n| !n.is_empty() && !self.tape[i].trim_end().ends_with('='));
        let last = i + 1 == self.tape.len() && self.edit.is_none();
        let word = match (named, last, &self.out[i]) {
            (Some(n), ..) => n,
            (_, true, _) => "ans".into(),
            (_, _, Ok(s)) => s.plain(),
            _ => return,
        };
        self.field.put(&word);
        self.typed = Instant::now();
        self.think();
    }
    fn press(&mut self, i: usize, c: &mut Cue) {
        self.lit = Some((i, Instant::now()));
        match PADS[i].0 {
            "C" => self.stop(),
            "=" => self.enter(c),
            "," => self.put(if crate::words::english() { "." } else { "," }),
            _ => self.put(PADS[i].1),
        }
    }
    /// The key of the picture that belongs to one of the keyboard.
    fn light(&mut self, ch: char) {
        let mark = match ch {
            '*' | 'x' => "×".into(),
            '/' | ':' => "÷".into(),
            '-' => "−".into(),
            '.' => ",".into(),
            ch => ch.to_string(),
        };
        if let Some(i) = PADS.iter().position(|p| p.0 == mark) {
            self.lit = Some((i, Instant::now()));
        }
    }

    fn paper(&mut self, p: &mut Pen, c: &mut Cue) {
        let [x, y, w, h] = self.space;
        let all = self.tape.len() as f32 * LINE;
        c.moving |= self.list.step(all, h, c.dt);
        if std::mem::take(&mut self.down) {
            self.list.jump(f32::MAX);
        }
        if self.tape.is_empty() {
            let lines = ["3 chỉ sang g", "15% của 2 tỷ", "5 ft 10 in sang cm"];
            for (i, l) in lines.into_iter().enumerate() {
                let at = [x, y + h * 0.5 - 45. + i as f32 * 30., w, 30.];
                p.text(l, at, Face::Text, 14., FAINT, Side::Middle);
            }
            return;
        }
        p.clip(self.space);
        // The last line lies right above what is written now.
        let top = y + (h - all).max(0.) - self.list.at;
        for i in self.list.rows(LINE, self.tape.len()) {
            let at = [x + 6., top + i as f32 * LINE, w - 12., LINE - 2.];
            let id = ROW + i as u64;
            let hot = p.hot == Some(id) || p.hot == Some(TAKE + i as u64);
            if self.edit == Some(i) || hot {
                p.plate(at, 10., if self.edit == Some(i) { 0.12 } else { 0.05 });
            }
            let mut long = 0.;
            let right = at[0] + at[2] - 12.;
            if let Ok(s) = &self.out[i] {
                let unit = if s.unit.is_empty() {
                    0.
                } else {
                    let n = p.width(&s.unit, Face::Text, 13.);
                    p.raw(
                        &s.unit,
                        [right - n, at[1], n + 2., at[3]],
                        Face::Text,
                        13.,
                        CALM,
                        Side::Left,
                    );
                    n + if matches!(&*s.unit, "%" | "°") {
                        1.
                    } else {
                        5.
                    }
                };
                let number = if s.near {
                    format!("≈ {}", s.number)
                } else {
                    s.number.clone()
                };
                let n = p.width(&number, Face::Bold, 15.).min(w * 0.7);
                p.raw(
                    &number,
                    [right - unit - n, at[1], n + 2., at[3]],
                    Face::Bold,
                    15.,
                    LOUD,
                    Side::Left,
                );
                long = unit + n;
            }
            let room = (right - long - 14. - at[0] - 12.).max(20.);
            let text = self.tape[i].clone();
            p.raw(
                &text,
                [at[0] + 12., at[1], room, at[3]],
                Face::Text,
                13.,
                CALM,
                Side::Left,
            );
            p.spot(id, at, Kind::Row, &crate::words::name(&text));
            if let Ok(s) = &self.out[i] {
                let name = crate::words::name(&s.plain());
                p.spot(
                    TAKE + i as u64,
                    [right - long - 6., at[1], long + 18., at[3]],
                    Kind::Button,
                    &name,
                );
            }
        }
        p.unclip();
        self.list.bar(p, BAR, [x + w - 10., y, 10., h]);
    }
    fn desk(&mut self, p: &mut Pen, c: &mut Cue, [x, y, w]: [f32; 3]) {
        p.plate([x, y, w, DESK], 20., 0.05);
        let place = [x + 18., y + 12., w - 74., 30.];
        let blink = c.blink(self.typed);
        let f = &self.field;
        if f.text.is_empty() {
            p.text(
                "Gõ một phép tính",
                place,
                Face::Text,
                15.,
                FAINT + 0.12,
                Side::Left,
            );
        }
        let before = p.width(&f.text[..f.caret], Face::Text, LARGE);
        let mark = p.width(&f.text[..f.anchor], Face::Text, LARGE);
        let slip = (before - place[2] + 6.).max(0.);
        self.line = [place[0], slip];
        p.clip(place);
        if mark != before {
            let (l, r) = (mark.min(before), mark.max(before));
            p.fill(
                [place[0] - slip + l, place[1] + 2., r - l, 26.],
                4.,
                1.,
                0.24,
            );
        }
        p.raw(
            &f.text,
            [place[0] - slip, place[1], 9000., 30.],
            Face::Text,
            LARGE,
            LOUD,
            Side::Left,
        );
        if blink {
            p.fill(
                [place[0] - slip + before, place[1] + 4., 1.5, 22.],
                0.,
                1.,
                0.95,
            );
        }
        p.unclip();
        p.spot(FIELD, [x, y, w - 52., 48.], Kind::Field, "Phép tính");
        if !f.text.is_empty() {
            p.button(
                BACK,
                [x + w - 48., y + 10., 36., 34.],
                "\u{e750}",
                "Lùi một chữ",
                false,
            );
        }
        // The answer, as large as it fits.
        let last = self.out.last().map(|l| (l.clone(), true));
        let (answer, fresh) = match &self.now {
            Some(n) => (Some(n.clone()), true),
            None => (last, false),
        };
        let at = [x + 18., y + 48., w - 36., 58.];
        match answer {
            Some((Ok(s), whole)) => {
                let a = if fresh && whole { LOUD } else { CALM };
                let mut size = 42.;
                let (mut n, mut u);
                loop {
                    n = p.width(&s.number, Face::Head, size);
                    u = p.width(&s.unit, Face::Text, size * 0.46);
                    if n + u + size * 0.6 <= at[2] || size < 15. {
                        break;
                    }
                    size *= 0.86;
                }
                let gap = match &*s.unit {
                    "" => 0.,
                    "%" | "°" => 3.,
                    _ => size * 0.2,
                };
                let right = at[0] + at[2];
                p.raw(
                    &s.unit,
                    [right - u, at[1] + size * 0.13, u + 2., at[3]],
                    Face::Text,
                    size * 0.46,
                    CALM,
                    Side::Left,
                );
                p.raw(
                    &s.number,
                    [right - u - gap - n, at[1], n + 2., at[3]],
                    Face::Head,
                    size,
                    a,
                    Side::Left,
                );
                if s.near {
                    p.raw(
                        "≈",
                        [right - u - gap - n - size * 0.62, at[1], size * 0.6, at[3]],
                        Face::Text,
                        size * 0.46,
                        CALM,
                        Side::Left,
                    );
                }
                let name = crate::words::name(&s.plain());
                p.spot(
                    ANSWER,
                    [right - u - gap - n - 6., at[1] + 4., n + u + gap + 12., 50.],
                    Kind::Button,
                    &name,
                );
            }
            Some((Err(Why::Say(w)), _)) => {
                p.text(&w, at, Face::Text, 14., CALM, Side::Right);
            }
            _ => {}
        }
    }
    fn pads(&mut self, p: &mut Pen, c: &mut Cue, [x, y, w, h]: Area) {
        const GAP: f32 = 8.;
        // What the answer can be turned into, and the signs that no key has.
        let chips: Vec<[String; 2]> = (0..)
            .map_while(|i| self.chip(i))
            .map(|(face, _, name)| [face, name])
            .collect();
        let n = chips.len().max(1) as f32;
        let wide = (w - (n - 1.) * 6.) / n;
        for (i, [face, name]) in chips.iter().enumerate() {
            let at = [x + i as f32 * (wide + 6.), y, wide, 30.];
            let id = CHIP + i as u64;
            let (hot, held) = (p.hot == Some(id), p.held == Some(id));
            p.plate(
                at,
                10.,
                if held {
                    0.18
                } else if hot {
                    0.1
                } else {
                    0.03
                },
            );
            p.raw(
                face,
                at,
                Face::Text,
                12.,
                if hot { LOUD } else { CALM },
                Side::Middle,
            );
            p.ring(id, at, 10.);
            p.spot(id, at, Kind::Button, &crate::words::name(name));
        }
        let (y, h) = (y + 38., h - 38.);
        let (kw, kh) = ((w - 3. * GAP) / 4., (h - 4. * GAP) / 5.);
        for (i, (face, _, name)) in PADS.into_iter().enumerate() {
            let at = [
                x + (i % 4) as f32 * (kw + GAP),
                y + (i / 4) as f32 * (kh + GAP),
                kw,
                kh,
            ];
            let id = PAD + i as u64;
            let digit = face.as_bytes()[0].is_ascii_digit() || face == ",";
            // Light that goes out slowly, whichever keyboard it came from.
            let left = self
                .lit
                .filter(|l| l.0 == i)
                .map_or(0., |l| (1. - l.1.elapsed().as_secs_f32() / 0.26).max(0.));
            let still = if digit {
                0.075
            } else if face == "=" {
                0.2
            } else {
                0.035
            };
            let a = if p.held == Some(id) {
                0.26
            } else if p.hot == Some(id) {
                still + 0.05
            } else {
                still
            };
            p.plate(at, 14., a + 0.24 * left * left);
            let face = if face == "," && crate::words::english() {
                "."
            } else {
                face
            };
            let size = if digit { 19. } else { 17. };
            p.raw(
                face,
                at,
                Face::Text,
                size,
                if digit || face == "=" { LOUD } else { 0.8 },
                Side::Middle,
            );
            p.ring(id, at, 14.);
            p.spot(id, at, Kind::Button, name);
        }
        if let Some((_, t)) = self.lit {
            if t.elapsed().as_secs_f32() < 0.26 {
                c.after(Duration::from_millis(16));
            } else {
                self.lit = None;
            }
        }
    }
}
impl App for Count {
    fn name(&self) -> String {
        "Tính".into()
    }
    fn size(&self) -> [i32; 2] {
        [400, 660]
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        p.icon("\u{e8ef}", [16., 12., 24., 24.], 17., LOUD);
        p.text(
            "Tính",
            [48., 12., 100., 24.],
            Face::Bold,
            14.,
            LOUD,
            Side::Left,
        );
        let mut x = w - 172.;
        p.button(
            KEYS,
            [x, 7., 32., 32.],
            "\u{e75f}",
            "Bàn phím số",
            self.keys,
        );
        if !self.tape.is_empty() {
            x -= 36.;
            p.button(CLEAR, [x, 7., 32., 32.], "\u{e74d}", "Xóa hết", false);
        }
        let beside = self.keys && w >= 720.;
        let below = self.keys && !beside && h >= 470.;
        let wide = if beside { w - 32. - 336. } else { w - 32. };
        let high = if below {
            ((h - HEAD) * 0.52).clamp(250., 344.) + 10.
        } else {
            0.
        };
        let y = h - 16. - high - DESK;
        self.space = [10., HEAD, wide + 12., (y - 8. - HEAD).max(0.)];
        self.paper(p, c);
        self.desk(p, c, [16., y, wide]);
        if beside {
            self.pads(
                p,
                c,
                [w - 336., HEAD + 8., 320., (h - HEAD - 24.).min(520.)],
            );
        } else if below {
            self.pads(p, c, [16., h - 16. - high + 10., wide, high - 10.]);
        }
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        match e {
            Event::Type(ch) => {
                p.focus = Some(FIELD);
                self.light(ch);
                // What the signs of the keyboard stand for.
                let nice = match ch {
                    '*' => " × ".to_owned(),
                    '/' if self
                        .field
                        .text
                        .ends_with(|c: char| c.is_ascii_digit() || c == ')') =>
                    {
                        "/".into()
                    }
                    ch => ch.to_string(),
                };
                self.put(&nice);
            }
            Event::Key(k) => match k.code {
                0x0d => {
                    // A key that was reached with Tab does what stands on it.
                    if p.focus.is_some_and(|f| f != FIELD) {
                        return false;
                    }
                    self.light('=');
                    self.enter(c);
                }
                0x1b if !self.field.text.is_empty() || self.edit.is_some() => {
                    self.light('C');
                    self.stop();
                }
                0x26 if !self.tape.is_empty() => {
                    let i = self.edit.unwrap_or(self.tape.len());
                    if i > 0 {
                        self.write_again(i - 1);
                        self.list.show((i - 1) as f32 * LINE, LINE);
                    }
                }
                0x28 => match self.edit {
                    Some(i) if i + 1 < self.tape.len() => {
                        self.write_again(i + 1);
                        self.list.show((i + 1) as f32 * LINE, LINE);
                    }
                    Some(_) => self.stop(),
                    None => return false,
                },
                0x5a if k.ctrl => {
                    let Some(was) = self.was.pop() else {
                        return true;
                    };
                    self.tape = was;
                    self.edit = None;
                    self.down = true;
                    self.changed();
                    c.veil(self.space);
                }
                0x43 if k.ctrl && self.field.chosen().is_empty() => match &self.now {
                    Some((Ok(s), _)) => {
                        clip::put(&s.plain());
                        c.say("Đã chép kết quả");
                    }
                    _ => self.copy(self.tape.len().wrapping_sub(1), c),
                },
                _ => {
                    if !self.field.key(&k) {
                        return false;
                    }
                    p.focus = Some(FIELD);
                    self.typed = Instant::now();
                    self.think();
                }
            },
            Event::Press { id, at, again, key } => match id {
                BAR => self.list.pull(at, self.space, true),
                FIELD => {
                    p.focus = Some(FIELD);
                    self.typed = Instant::now();
                    if again == 2 {
                        (self.field.anchor, self.field.caret) = (0, self.field.text.len());
                    } else {
                        self.field.caret = self.hit(p, at[0]);
                        if !key.shift {
                            self.field.anchor = self.field.caret;
                        }
                    }
                }
                _ => return false,
            },
            Event::Pull { id: BAR, at } => self.list.pull(at, self.space, false),
            Event::Pull { id: FIELD, at } => self.field.caret = self.hit(p, at[0]),
            Event::Click { id, .. } => match id {
                BACK => {
                    let key = Key {
                        code: 8,
                        ctrl: false,
                        shift: false,
                        alt: false,
                    };
                    self.field.key(&key);
                    self.typed = Instant::now();
                    self.think();
                }
                KEYS => self.keys = !self.keys,
                CLEAR => {
                    self.keep();
                    self.tape.clear();
                    self.stop();
                    self.changed();
                    c.veil(self.space);
                    c.say("Đã xóa. Ctrl+Z để lấy lại");
                }
                ANSWER => match &self.now {
                    Some((Ok(s), _)) => {
                        clip::put(&s.plain());
                        c.say("Đã chép kết quả");
                    }
                    _ => self.copy(self.tape.len().wrapping_sub(1), c),
                },
                i if (PAD..PAD + 20).contains(&i) => self.press((i - PAD) as usize, c),
                i if (CHIP..CHIP + 20).contains(&i) => {
                    match self.chip((i - CHIP) as usize) {
                        Some((_, word, name)) if word == name => {
                            // Another unit takes the place of the one before.
                            let text = self.field.text.clone();
                            let end = [" sang ", " to "]
                                .iter()
                                .filter_map(|t| text.rfind(t))
                                .max();
                            self.field = Field::with(&text[..end.unwrap_or(text.len())]);
                            self.field.anchor = self.field.caret;
                            self.put(&format!(" {word}"));
                        }
                        Some((_, word, _)) => self.put(&word),
                        None => {}
                    }
                }
                i if i >= TAKE => self.take((i - TAKE) as usize),
                i if i >= ROW => self.write_again((i - ROW) as usize),
                _ => return false,
            },
            Event::Right { id: Some(i), at } if i >= ROW => {
                let i = if i >= TAKE { i - TAKE } else { i - ROW };
                self.edit = Some(i as usize);
                c.menu(
                    at,
                    vec![
                        item(DO, "\u{e8c8}", "Chép kết quả", ""),
                        item(DO + 1, "\u{e70f}", "Sửa dòng này", ""),
                        item(DO + 2, "\u{e74d}", "Bỏ dòng này", ""),
                    ],
                );
            }
            Event::Chosen(id) => {
                let Some(i) = self.edit.take().filter(|i| *i < self.tape.len()) else {
                    return true;
                };
                match id - DO {
                    0 => self.copy(i, c),
                    1 => self.write_again(i),
                    _ => {
                        self.keep();
                        self.tape.remove(i);
                        self.stop();
                        self.changed();
                        c.veil(self.space);
                    }
                }
            }
            Event::Wheel { by, .. } => self.list.by(-by * LINE * 3.),
            _ => return false,
        }
        true
    }
}
impl Count {
    /// Face, what it writes, and its name. Those that turn write what they are called.
    fn chip(&self, i: usize) -> Option<(String, String, String)> {
        if let Some([face, word]) = self.turns.get(i) {
            let to = if crate::words::english() {
                "to"
            } else {
                "sang"
            };
            let name = format!("{to} {word}");
            return Some((face.clone(), name.clone(), name));
        }
        // A few units leave no room for the signs, a fraction does.
        let left = if self.turns.len() > 1 {
            0
        } else {
            MORE.len() - self.turns.len()
        };
        let (face, word) = MORE
            .get(i - self.turns.len())
            .filter(|_| i < left + self.turns.len())?;
        Some(((*face).into(), (*word).into(), format!("{face} ")))
    }
    /// Those from this line on have come out anew.
    fn blow(&self, from: usize, c: &mut Cue) {
        let [x, y, w, h] = self.space;
        let high = ((self.tape.len().max(from + 1) - from) as f32 * LINE).min(h);
        if high > 0. {
            c.veil([x, y + h - high, w, high]);
        }
    }
    /// Between which letters a place lies.
    fn hit(&self, p: &mut Pen, x: f32) -> usize {
        let x = x - self.line[0] + self.line[1];
        let mut before = 0.;
        for (i, ch) in self.field.text.char_indices() {
            let end = i + ch.len_utf8();
            let now = p.width(&self.field.text[..end], Face::Text, LARGE);
            if x < (before + now) * 0.5 {
                return i;
            }
            before = now;
        }
        self.field.text.len()
    }
}

fn sample_tape(s: &mut Count) {
    s.tape = [
        "tiền nhà = 6tr",
        "điện nước = 850k",
        "tổng",
        "15% của 2 tỷ",
        "1/3 + 1/4",
    ]
    .map(str::to_owned)
    .to_vec();
    s.field = Field::with(option("--write").as_deref().unwrap_or("5 ft 10 in sang cm"));
    s.field.anchor = s.field.caret;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fresh() -> Count {
        let mut c = Count::new(true);
        c.tape.clear();
        c.stop();
        c.all();
        c
    }
    fn line(c: &mut Count, s: &str) {
        c.put(s);
        c.enter(&mut Cue::blank());
    }
    fn answers(c: &Count) -> Vec<String> {
        let one = |a: &Answer| a.as_ref().map_or("?".into(), Shown::plain);
        c.out.iter().map(one).collect()
    }
    #[test]
    fn a_line_that_changes_changes_those_below() {
        let mut c = fresh();
        line(&mut c, "giá = 200");
        line(&mut c, "giá + 10%");
        // A sign alone goes on with the last answer.
        line(&mut c, " × 2");
        assert_eq!(answers(&c), ["200", "220", "440"]);
        c.write_again(0);
        c.field = Field::with("giá = 100");
        c.think();
        c.enter(&mut Cue::blank());
        assert_eq!(answers(&c), ["100", "110", "220"]);
        // The answer of a line that has a name is taken by its name.
        c.take(0);
        assert_eq!(c.field.text, "giá");
        c.stop();
        c.take(1);
        assert_eq!(c.field.text, "110");
        c.stop();
        // What has no answer is not kept, and what has no end is not either.
        line(&mut c, "5 kg + 3 m");
        c.stop();
        line(&mut c, "5 +");
        assert_eq!(c.tape.len(), 3);
    }
    #[test]
    fn keys_write_what_stands_on_them() {
        let mut c = fresh();
        let mut cue = Cue::blank();
        for face in ["1", "2", "+", "(", "3", "×", "4", ")", "="] {
            let i = PADS.iter().position(|p| p.0 == face).unwrap();
            c.press(i, &mut cue);
        }
        assert_eq!(c.tape, ["12 + (3 × 4)"]);
        assert_eq!(answers(&c), ["24"]);
        c.put("5 km");
        let faces: Vec<&str> = c.turns.iter().map(|t| &*t[0]).collect();
        assert!(faces.contains(&"m") && !faces.contains(&"km"));
        c.stop();
        c.put("7/12");
        assert_eq!(c.turns, [["7/12", "phân số"]]);
        assert_eq!(c.chip(1).unwrap().0, "√");
        assert!(c.chip(7).is_some() && c.chip(8).is_none());
    }
}
