//! Sums as one writes them: `200.000 + 10%`, `5 ft 10 in sang cm`, `3 chỉ`, `15% của 2 tỷ`.
//! A number stays a fraction for as long as it can, so that a third of three is one, and
//! says when it was rounded. What a unit measures is a row of powers, so any two that
//! measure the same turn into each other.
use std::collections::HashMap;

/// As large as it gets, and still exact, or a number of the machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Num {
    Exact(i128, i128),
    Near(f64),
}
use Num::*;
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}
impl Num {
    fn of(a: i128, b: i128) -> Option<Self> {
        let g = i128::try_from(gcd(a.unsigned_abs(), b.unsigned_abs())).ok()?;
        let s = if b < 0 { -1 } else { 1 };
        (b != 0).then(|| Exact(a / g * s, b / g * s))
    }
    fn whole(n: i128) -> Self {
        Exact(n, 1)
    }
    pub fn f(self) -> f64 {
        match self {
            Exact(a, b) => a as f64 / b as f64,
            Near(f) => f,
        }
    }
    fn with(
        self,
        o: Self,
        exact: impl Fn(i128, i128, i128, i128) -> Option<(i128, i128)>,
        near: impl Fn(f64, f64) -> f64,
    ) -> Self {
        if let (Exact(a, b), Exact(c, d)) = (self, o)
            && let Some((n, m)) = exact(a, b, c, d)
            && let Some(v) = Self::of(n, m)
        {
            return v;
        }
        Near(near(self.f(), o.f()))
    }
    fn add(self, o: Self) -> Self {
        let sum = |a: i128, b, c: i128, d: i128| {
            let n = a.checked_mul(d)?.checked_add(c.checked_mul(b)?)?;
            Some((n, b.checked_mul(d)?))
        };
        self.with(o, sum, |x, y| x + y)
    }
    fn neg(self) -> Self {
        match self {
            Exact(a, b) => Exact(-a, b),
            Near(f) => Near(-f),
        }
    }
    fn mul(self, o: Self) -> Self {
        let sum = |a: i128, b: i128, c: i128, d: i128| {
            // Across first, or it grows out of its room for nothing.
            let (g, h) = (
                gcd(a.unsigned_abs(), d.unsigned_abs()) as i128,
                gcd(c.unsigned_abs(), b.unsigned_abs()) as i128,
            );
            Some(((a / g).checked_mul(c / h)?, (b / h).checked_mul(d / g)?))
        };
        self.with(o, sum, |x, y| x * y)
    }
    fn over(self, o: Self) -> Option<Self> {
        match o {
            Exact(0, _) => None,
            Near(0.) => None,
            Exact(a, b) => Some(self.mul(Self::of(b, a)?)),
            Near(f) => Some(Near(self.f() / f)),
        }
    }
    fn int(self) -> Option<i128> {
        match self {
            Exact(a, 1) => Some(a),
            _ => None,
        }
    }
    fn pow(self, o: Self) -> Self {
        if let (Exact(a, b), Some(n)) = (self, o.int())
            && n.unsigned_abs() <= 400
        {
            let e = n.unsigned_abs() as u32;
            let (a, b) = if n < 0 { (b, a) } else { (a, b) };
            if let (Some(x), Some(y)) = (a.checked_pow(e), b.checked_pow(e))
                && let Some(v) = Self::of(x, y)
            {
                return v;
            }
        }
        if o == Exact(1, 2) {
            return self.root();
        }
        Near(self.f().powf(o.f()))
    }
    fn root(self) -> Self {
        if let Exact(a, b) = self
            && a >= 0
        {
            let (x, y) = (a.isqrt(), b.isqrt());
            if x * x == a && y * y == b {
                return Exact(x, y);
            }
        }
        Near(self.f().sqrt())
    }
}

/// Length, mass, time, warmth, data, angle.
type Dim = [i8; 6];
struct Unit {
    names: &'static str,
    one: (i128, i128),
    dim: Dim,
    /// Where its zero lies.
    zero: (i128, i128),
}
const fn u(names: &'static str, a: i128, b: i128, dim: Dim) -> Unit {
    Unit {
        names,
        one: (a, b),
        dim,
        zero: (0, 1),
    }
}
const L: Dim = [1, 0, 0, 0, 0, 0];
const M: Dim = [0, 1, 0, 0, 0, 0];
const T: Dim = [0, 0, 1, 0, 0, 0];
const K: Dim = [0, 0, 0, 1, 0, 0];
const B: Dim = [0, 0, 0, 0, 1, 0];
const A: Dim = [0, 0, 0, 0, 0, 1];
const V: Dim = [3, 0, 0, 0, 0, 0];
const E: Dim = [2, 1, -2, 0, 0, 0];
const W: Dim = [2, 1, -3, 0, 0, 0];
const P: Dim = [-1, 1, -2, 0, 0, 0];
const RATE: Dim = [0, 0, -1, 0, 1, 0];
/// The first name is the one that is shown. A new unit is a new line, nothing else.
const UNITS: &[Unit] = &[
    u("m mét met meter meters", 1, 1, L),
    u("km kilomet kilomét", 1000, 1, L),
    u("dm", 1, 10, L),
    u("cm", 1, 100, L),
    u("mm", 1, 1000, L),
    u("µm um", 1, 1_000_000, L),
    u("nm", 1, 1_000_000_000, L),
    u("in inch inches", 254, 10_000, L),
    u("ft foot feet", 3048, 10_000, L),
    u("yd yard yards", 9144, 10_000, L),
    u("mi mile miles dặm", 1_609_344, 1000, L),
    u("nmi", 1852, 1, L),
    u("ha hecta", 10_000, 1, [2, 0, 0, 0, 0, 0]),
    u("l lít lit liter litre", 1, 1000, V),
    u("ml", 1, 1_000_000, V),
    u("gal gallon gallons", 3_785_411_784, 1_000_000_000_000, V),
    u("kg kilo", 1, 1, M),
    u("g gam gram", 1, 1000, M),
    u("mg", 1, 1_000_000, M),
    u("tấn ton t", 1000, 1, M),
    u("tạ", 100, 1, M),
    u("yến", 10, 1, M),
    u("lạng", 1, 10, M),
    u("lượng cây", 375, 10_000, M),
    u("chỉ", 375, 100_000, M),
    u("lb lbs pound pounds", 45_359_237, 100_000_000, M),
    u("oz ounce", 28_349_523_125, 1_000_000_000_000, M),
    u("s giây sec", 1, 1, T),
    u("ms", 1, 1000, T),
    u("min phút phut mins", 60, 1, T),
    u("h giờ gio hour hours", 3600, 1, T),
    u("ngày ngay day days", 86_400, 1, T),
    u("tuần tuan week weeks", 604_800, 1, T),
    u("K kelvin", 1, 1, K),
    Unit {
        names: "°C oC C c",
        one: (1, 1),
        dim: K,
        zero: (27_315, 100),
    },
    Unit {
        names: "°F oF F f",
        one: (5, 9),
        dim: K,
        zero: (45_967, 100),
    },
    u("B byte bytes", 1, 1, B),
    u("bit bits", 1, 8, B),
    u("KB kB", 1000, 1, B),
    u("MB", 1_000_000, 1, B),
    u("GB", 1_000_000_000, 1, B),
    u("TB", 1_000_000_000_000, 1, B),
    u("KiB", 1 << 10, 1, B),
    u("MiB", 1 << 20, 1, B),
    u("GiB", 1 << 30, 1, B),
    u("TiB", 1 << 40, 1, B),
    u("Kbps", 125, 1, RATE),
    u("Mbps", 125_000, 1, RATE),
    u("Gbps", 125_000_000, 1, RATE),
    u("km/h kmh kph", 5, 18, [1, 0, -1, 0, 0, 0]),
    u("mph", 1_609_344, 3_600_000, [1, 0, -1, 0, 0, 0]),
    u("kn knot knots", 1852, 3600, [1, 0, -1, 0, 0, 0]),
    u("N newton", 1, 1, [1, 1, -2, 0, 0, 0]),
    u("J jun joule", 1, 1, E),
    u("kJ", 1000, 1, E),
    u("cal", 4184, 1000, E),
    u("kcal calo", 4184, 1, E),
    u("Wh", 3600, 1, E),
    u("kWh", 3_600_000, 1, E),
    u("W watt", 1, 1, W),
    u("kW", 1000, 1, W),
    u("MW", 1_000_000, 1, W),
    u("hp", 74_569_987_158, 100_000_000, W),
    u("Pa", 1, 1, P),
    u("kPa", 1000, 1, P),
    u("bar", 100_000, 1, P),
    u("atm", 101_325, 1, P),
    u("psi", 6_894_757_293, 1_000_000, P),
    u("° độ deg", 1, 1, A),
];
/// Words that only make a number larger.
const LARGER: [(&str, i128); 7] = [
    ("k", 1000),
    ("nghìn", 1000),
    ("ngàn", 1000),
    ("tr", 1_000_000),
    ("triệu", 1_000_000),
    ("tỷ", 1_000_000_000),
    ("tỉ", 1_000_000_000),
];
fn find(word: &str) -> Option<usize> {
    let has = |same: &dyn Fn(&str) -> bool| UNITS.iter().position(|u| u.names.split(' ').any(same));
    has(&|n| n == word).or_else(|| {
        // `Km` and `KG` are meant all the same, but a lone letter says what it is.
        let low = word.to_lowercase();
        (word.chars().count() > 1)
            .then(|| has(&|n| n.to_lowercase() == low))
            .flatten()
    })
}
type Units = Vec<(usize, i8)>;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Form {
    #[default]
    Plain,
    /// Written in this base.
    Base(u32),
    Fraction,
    Percent,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    n: Num,
    dim: Dim,
    units: Units,
    /// It was written with a sign of percent.
    part: bool,
    form: Form,
}
/// Why there is no answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// More is to come.
    Open,
    Say(String),
}
type Out<T> = Result<T, Why>;
fn say<T>(s: impl Into<String>) -> Out<T> {
    Err(Why::Say(s.into()))
}
impl Value {
    fn new(n: Num) -> Self {
        Self {
            n,
            dim: [0; 6],
            units: vec![],
            part: false,
            form: Form::Plain,
        }
    }
    fn unit(i: usize) -> Self {
        let (a, b) = UNITS[i].one;
        Self {
            dim: UNITS[i].dim,
            units: vec![(i, 1)],
            ..Self::new(Exact(a, b))
        }
    }
    fn bare(&self) -> bool {
        self.dim == [0; 6]
    }
    /// A unit whose zero is not where nothing is.
    fn shifted(&self) -> Option<Num> {
        let [(i, 1)] = self.units[..] else {
            return None;
        };
        let (a, b) = UNITS[i].zero;
        (a != 0).then_some(Exact(a, b))
    }
    fn size(&self) -> Num {
        self.units.iter().fold(Num::whole(1), |n, (i, p)| {
            let (a, b) = UNITS[*i].one;
            n.mul(Exact(a, b).pow(Num::whole(i128::from(*p))))
        })
    }
    /// The number that stands before the unit.
    fn shown(&self) -> Num {
        let n = self.n.over(self.size()).unwrap_or(self.n);
        self.shifted().map_or(n, |z| n.add(z.neg()))
    }
    fn set(&mut self, shown: Num) {
        let n = self.shifted().map_or(shown, |z| shown.add(z));
        self.n = n.mul(self.size());
    }
    fn words(&self) -> String {
        if let [(i, 1)] = self.units[..] {
            return called(i);
        }
        let one = |(i, p): &(usize, i8), sign: i8| {
            let name = UNITS[*i].names.split(' ').next().unwrap_or_default();
            let high: String = match p * sign {
                1 => String::new(),
                n => n.to_string().chars().map(raised).collect(),
            };
            format!("{}{high}", crate::words::say(name))
        };
        let list = |sign: i8| {
            let some = self.units.iter().filter(|u| u.1 * sign > 0);
            some.map(|u| one(u, sign)).collect::<Vec<_>>().join("·")
        };
        match (list(1), list(-1)) {
            (up, down) if down.is_empty() => up,
            (up, down) => format!("{}/{down}", if up.is_empty() { "1".into() } else { up }),
        }
    }
    fn times(&self, o: &Self, sign: i8) -> Out<Self> {
        // Twice twenty degrees are forty, whatever lies at zero.
        if sign > 0 && o.bare() && self.shifted().is_some() {
            let mut v = self.clone();
            v.set(self.shown().mul(o.n));
            return Ok(v);
        }
        let n = if sign > 0 {
            self.n.mul(o.n)
        } else {
            let Some(n) = self.n.over(o.n) else {
                return say("Không chia được cho 0");
            };
            n
        };
        let mut units = self.units.clone();
        for (i, p) in &o.units {
            let same = |j: usize| j == *i || UNITS[j].dim == UNITS[*i].dim;
            match units.iter_mut().find(|u| same(u.0)) {
                Some(u) => u.1 = u.1.saturating_add(p * sign),
                None => units.push((*i, p * sign)),
            }
        }
        units.retain(|u| u.1 != 0);
        let mut v = Self::new(n);
        for (d, (a, b)) in v.dim.iter_mut().zip(self.dim.iter().zip(&o.dim)) {
            *d = a.saturating_add(b.saturating_mul(sign));
        }
        v.units = units;
        if v.bare() {
            v.units.clear();
        }
        Ok(v)
    }
    fn plus(&self, o: &Self, sign: i8) -> Out<Self> {
        let turn = |n: Num| if sign < 0 { n.neg() } else { n };
        // Ten percent more is more of what is there.
        if o.part && !self.part {
            let by = Num::whole(1).add(turn(o.n));
            let mut v = self.clone();
            v.set(self.shown().mul(by));
            return Ok(v);
        }
        if self.dim != o.dim {
            let name = |v: &Self| match v.words() {
                w if w.is_empty() => crate::words::say("số không đơn vị").into_owned(),
                w => w,
            };
            return say(format!("{} và {} không cùng loại", name(self), name(o)));
        }
        let mut v = self.clone();
        // What is added to a temperature is a difference.
        let more = o.shifted().map_or(o.n, |z| o.n.add(z.mul(o.size()).neg()));
        v.n = self.n.add(turn(more));
        v.form = Form::Plain;
        Ok(v)
    }
    fn pow(&self, o: &Self) -> Out<Self> {
        if !o.bare() {
            return say("Số mũ không có đơn vị");
        }
        let n = self.n.pow(o.n);
        let mut v = Self::new(n);
        if !self.bare() {
            let Exact(p, q) = o.n else {
                return say("Số mũ này không dùng được với đơn vị");
            };
            let turn = |d: i8| {
                let up = i128::from(d) * p;
                (up % q == 0).then(|| i8::try_from(up / q).ok()).flatten()
            };
            let units = self.units.iter().map(|(i, k)| Some((*i, turn(*k)?)));
            let dims: Option<Vec<i8>> = self.dim.iter().map(|d| turn(*d)).collect();
            let (Some(units), Some(dims)) = (units.collect::<Option<Units>>(), dims) else {
                return say("Số mũ này không dùng được với đơn vị");
            };
            v.units = units;
            v.dim.copy_from_slice(&dims);
        }
        finite(v)
    }
}
/// What a unit is called where it stands alone.
fn called(i: usize) -> String {
    let name = UNITS[i].names.split(' ').next().unwrap_or_default();
    match name {
        "h" if !crate::words::english() => "giờ".into(),
        "min" if !crate::words::english() => "phút".into(),
        "s" if !crate::words::english() => "giây".into(),
        _ => crate::words::say(name).into_owned(),
    }
}
fn finite(v: Value) -> Out<Value> {
    if v.n.f().is_nan() {
        return say("Phép tính này không có kết quả");
    }
    if v.n.f().is_infinite() {
        return say("Số quá lớn");
    }
    Ok(v)
}
fn raised(c: char) -> char {
    match c {
        '-' => '⁻',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        c => c
            .to_digit(10)
            .and_then(|d| char::from_u32(0x2070 + d))
            .unwrap_or(c),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(Num),
    Word(String),
    Op(char),
}
/// A comma or a point is what parts the whole from the rest when it stands once and last.
/// Several of one kind only make the number easier to read, and so does a single one with
/// three digits behind it when it is not the mark of the language: `200.000` is a lot of
/// money here and one `200,000` is there.
fn number(s: &str) -> Option<Num> {
    let count = |c| s.matches(c).count();
    let groups = |s: &str, c: char| {
        let mut it = s.split(c);
        it.next()
            .is_some_and(|f| (1..4).contains(&f.len()) && f != "0")
            && it.all(|g| g.len() == 3)
    };
    let own = if crate::words::english() { '.' } else { ',' };
    let mark = match (count('.'), count(',')) {
        (0, 0) => None,
        (1, 0) | (0, 1) => {
            let c = if count(',') == 1 { ',' } else { '.' };
            (c == own || !groups(s, c)).then_some(c)
        }
        // An address or a version is no number.
        (0, _) | (_, 0) => {
            let c = if count(',') > 0 { ',' } else { '.' };
            if !groups(s, c) {
                return None;
            }
            None
        }
        _ => {
            let last = s.chars().rev().find(|c| !c.is_ascii_digit())?;
            let other = if last == ',' { '.' } else { ',' };
            if count(last) != 1 || !groups(&s[..s.rfind(last)?], other) {
                return None;
            }
            Some(last)
        }
    };
    let at = mark.and_then(|m| s.rfind(m)).unwrap_or(s.len());
    let digits = |s: &str| -> String { s.chars().filter(char::is_ascii_digit).collect() };
    let (whole, rest) = (digits(&s[..at]), digits(&s[at..]));
    let tens = 10i128.checked_pow(rest.len() as u32);
    if let (Ok(n), Some(d)) = (format!("0{whole}{rest}").parse::<i128>(), tens)
        && let Some(v) = Num::of(n, d)
    {
        return Some(v);
    }
    format!("0{whole}.{rest}0").parse().ok().map(Near)
}
fn cut(s: &str) -> Out<Vec<Tok>> {
    let c: Vec<char> = s.chars().take(2000).collect();
    let at = |i: usize| c.get(i).copied().unwrap_or(' ');
    let digit = |i: usize| at(i).is_ascii_digit();
    let gap = |ch: char| matches!(ch, ' ' | '\u{a0}' | '\u{2009}' | '\u{202f}');
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '0' && matches!(at(i + 1), 'x' | 'b' | 'o') && at(i + 2).is_alphanumeric() {
            let base = match at(i + 1) {
                'x' => 16,
                'b' => 2,
                _ => 8,
            };
            let from = i + 2;
            i = from;
            while at(i).is_ascii_alphanumeric() || at(i) == '_' {
                i += 1;
            }
            let word: String = c[from..i].iter().filter(|c| **c != '_').collect();
            match i128::from_str_radix(&word, base) {
                Ok(n) => out.push(Tok::Num(Num::whole(n))),
                Err(_) => return say(format!("Chưa hiểu “{word}”")),
            }
        } else if digit(i) || matches!(ch, '.' | ',') && digit(i + 1) {
            let mut word = String::new();
            loop {
                // Three digits after a gap belong to the same number.
                let three =
                    gap(at(i)) && (1..4).all(|k| digit(i + k)) && !digit(i + 4) && !word.is_empty();
                if digit(i) || matches!(at(i), '.' | ',') && digit(i + 1) {
                    word.push(at(i));
                } else if !three {
                    break;
                }
                i += 1;
            }
            let Some(mut n) = number(&word) else {
                return say(format!("Chưa hiểu “{word}”"));
            };
            let sign = usize::from(matches!(at(i + 1), '+' | '-'));
            if matches!(at(i), 'e' | 'E') && digit(i + 1 + sign) {
                let from = i + 1;
                i = from + sign;
                while digit(i) {
                    i += 1;
                }
                let e: String = c[from..i].iter().collect();
                let e = e.parse::<i128>().unwrap_or(9999);
                n = n.mul(Num::whole(10).pow(Num::whole(e)));
            }
            out.push(Tok::Num(n));
        } else if ch == 'x'
            && digit(i + 1)
            && matches!(out.last(), Some(Tok::Num(_) | Tok::Op(')')))
        {
            // `12x8`
            out.push(Tok::Op('*'));
            i += 1;
        } else if ch.is_alphabetic() || matches!(ch, '_' | '°' | 'µ') {
            let from = i;
            while at(i).is_alphanumeric() && !matches!(at(i), '²' | '³')
                || matches!(at(i), '_' | '°')
            {
                i += 1;
            }
            out.push(Tok::Word(c[from..i].iter().collect()));
        } else {
            let two = at(i + 1);
            let (op, long) = match (ch, two) {
                ('-' | '=', '>') | ('→', _) => ('→', if ch == '→' { 1 } else { 2 }),
                ('<', '<') | ('>', '>') => (ch, 2),
                ('*', '*') => ('^', 2),
                ('×' | '·' | '∙', _) => ('*', 1),
                ('÷' | ':' | '∕', _) => ('/', 1),
                ('−' | '–', _) => ('-', 1),
                ('+' | '-' | '*' | '/' | '^' | '(' | ')' | '%' | '!' | ';' | '=', _)
                | ('&' | '|' | '√' | '²' | '³', _) => (ch, 1),
                ('"' | '”' | '″', _) => ('"', 1),
                ('\'' | '’' | '′', _) => ('\'', 1),
                _ => return say(format!("Chưa hiểu “{ch}”")),
            };
            out.push(match op {
                '"' => Tok::Word("in".into()),
                '\'' => Tok::Word("ft".into()),
                op => Tok::Op(op),
            });
            i += long;
        }
    }
    Ok(out)
}
/// What the lines above have left behind.
#[derive(Default)]
pub struct Known {
    names: HashMap<String, Value>,
    last: Option<Value>,
    /// All results since the last gap.
    all: Vec<Value>,
}
struct Reader<'a> {
    list: &'a [Tok],
    at: usize,
    deep: u32,
    known: &'a Known,
}
const TO: [&str; 4] = ["to", "sang", "ra", "thành"];
const OF: [&str; 3] = ["của", "of", "x"];
const DOES: [&str; 23] = [
    "sqrt", "căn", "abs", "sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "log2", "exp",
    "round", "tròn", "floor", "ceil", "min", "max", "nhỏ", "lớn", "tb", "avg",
];
impl Reader<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.list.get(self.at)
    }
    fn word(&self) -> Option<&str> {
        match self.peek() {
            Some(Tok::Word(w)) => Some(w),
            _ => None,
        }
    }
    fn take(&mut self, op: char) -> bool {
        let yes = self.peek() == Some(&Tok::Op(op));
        self.at += usize::from(yes);
        yes
    }
    /// A name that somebody has given here. It can be of several words.
    fn own(&self) -> Option<(usize, &Value)> {
        if self.known.names.is_empty() {
            return None;
        }
        (1..=4).rev().find_map(|n| {
            let words = self.list.get(self.at..self.at + n)?.iter();
            let words: Option<Vec<&str>> = words
                .map(|t| match t {
                    Tok::Word(w) => Some(w.as_str()),
                    _ => None,
                })
                .collect();
            Some((n, self.known.names.get(&words?.join(" "))?))
        })
    }
    /// `in` turns something into something else, except where it is the unit.
    fn turns(&self) -> bool {
        match self.word() {
            Some("in") => match self.list.get(self.at + 1) {
                Some(Tok::Word(w)) => !TO.contains(&w.as_str()) && !OF.contains(&w.as_str()),
                _ => false,
            },
            Some(w) => TO.contains(&w) && self.own().is_none(),
            None => self.peek() == Some(&Tok::Op('→')),
        }
    }
    fn of(&self) -> bool {
        self.word()
            .is_some_and(|w| OF.contains(&w) && self.own().is_none())
    }
    /// Whether something can begin here.
    fn begins(&self) -> bool {
        match self.peek() {
            Some(Tok::Num(_)) => true,
            Some(Tok::Word(w)) => !self.turns() && !self.of() && w != "mod" && w != "xor",
            Some(Tok::Op(c)) => matches!(c, '(' | '√'),
            None => false,
        }
    }
    fn line(&mut self) -> Out<Value> {
        let mut v = self.sets()?;
        while self.turns() {
            self.at += 1;
            v = self.turned(v)?;
        }
        Ok(v)
    }
    fn turned(&mut self, mut v: Value) -> Out<Value> {
        if self.take('%') {
            v.form = Form::Percent;
            return if v.bare() {
                Ok(v)
            } else {
                say("Phần trăm không có đơn vị")
            };
        }
        let form = match self.word().map(str::to_lowercase).as_deref() {
            Some("hex") => Form::Base(16),
            Some("bin") => Form::Base(2),
            Some("oct") => Form::Base(8),
            Some("frac" | "fraction") => Form::Fraction,
            Some("phân") => {
                self.at += 1;
                if self.at >= self.list.len() {
                    return Err(Why::Open);
                }
                Form::Fraction
            }
            _ => {
                let to = self.product()?;
                if to.units.is_empty() {
                    return say("Đổi sang đơn vị nào?");
                }
                if to.dim != v.dim {
                    let from = match v.words() {
                        w if w.is_empty() => crate::words::say("số không đơn vị").into_owned(),
                        w => w,
                    };
                    return say(format!("{from} và {} không cùng loại", to.words()));
                }
                v.units = to.units;
                v.form = Form::Plain;
                return Ok(v);
            }
        };
        self.at += 1;
        if matches!(form, Form::Base(_)) && v.n.int().is_none() || !v.bare() {
            return say("Chỉ số nguyên mới đổi được hệ đếm");
        }
        v.form = form;
        Ok(v)
    }
    fn bits(&mut self, v: &Value, o: &Value, f: impl Fn(i128, i128) -> Option<i128>) -> Out<Value> {
        match (v.n.int(), o.n.int()) {
            (Some(a), Some(b)) if v.bare() && o.bare() => match f(a, b) {
                Some(n) => Ok(Value::new(Num::whole(n))),
                None => say("Số quá lớn"),
            },
            _ => say("Phép này cần hai số nguyên"),
        }
    }
    fn sets(&mut self) -> Out<Value> {
        let mut v = self.sum()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(c @ ('&' | '|' | '<' | '>'))) => *c,
                Some(Tok::Word(w)) if w == "xor" => 'x',
                _ => return Ok(v),
            };
            self.at += 1;
            let o = self.sum()?;
            v = self.bits(&v, &o, |a, b| match op {
                '&' => Some(a & b),
                '|' => Some(a | b),
                'x' => Some(a ^ b),
                _ => {
                    let by = u32::try_from(b).ok().filter(|b| *b < 100)?;
                    if op == '>' {
                        return Some(a >> by);
                    }
                    a.checked_mul(1i128 << by)
                }
            })?;
        }
    }
    fn sum(&mut self) -> Out<Value> {
        let mut v = self.product()?;
        loop {
            let sign = match self.peek() {
                Some(Tok::Op('+')) => 1,
                Some(Tok::Op('-')) => -1,
                _ => return Ok(v),
            };
            self.at += 1;
            let o = self.product()?;
            v = finite(v.plus(&o, sign)?)?;
        }
    }
    fn product(&mut self) -> Out<Value> {
        let mut v = self.tight()?;
        loop {
            let of = self.of();
            let op = match self.peek() {
                Some(Tok::Op(c @ ('*' | '/' | '%'))) => *c,
                Some(Tok::Word(w)) if w == "mod" => '%',
                Some(Tok::Word(_)) if of => '*',
                _ => return Ok(v),
            };
            self.at += 1;
            // Half a kilo is written `1/2 kg`, and nobody means one over two kilos.
            let half = op == '/' && v.bare() && matches!(self.peek(), Some(Tok::Num(_)));
            let o = self.tight()?;
            v = match op {
                '*' => v.times(&o, 1)?,
                '/' if half && !o.bare() && o.shifted().is_none() => {
                    let Some(n) = v.n.over(o.shown()) else {
                        return say("Không chia được cho 0");
                    };
                    let mut all = o.clone();
                    all.set(n);
                    all
                }
                '/' => v.times(&o, -1)?,
                _ if v.dim != o.dim => return say("Phép chia lấy dư cần hai số cùng loại"),
                _ => {
                    let Some(q) = v.n.over(o.n) else {
                        return say("Không chia được cho 0");
                    };
                    let mut rest = v.clone();
                    let down = match q {
                        Exact(a, b) => Num::whole(a.div_euclid(b)),
                        Near(f) => Near(f.floor()),
                    };
                    rest.n = v.n.add(o.n.mul(down).neg());
                    rest
                }
            };
            v.part = false;
            v = finite(v)?;
        }
    }
    /// What stands side by side: a number and its unit, two and a bracket, feet and inches.
    fn tight(&mut self) -> Out<Value> {
        self.deep += 1;
        if self.deep > 60 {
            return say("Phép tính này lồng nhau quá sâu");
        }
        let mut v = self.turn()?;
        while self.begins() {
            if let Some(w) = self.word()
                && let Some(by) = larger(w)
                && v.bare()
                && self.own().is_none()
            {
                self.at += 1;
                v.n = v.n.mul(Num::whole(by));
                continue;
            }
            if matches!(self.peek(), Some(Tok::Num(_))) {
                if v.bare() {
                    return say("Giữa hai số còn thiếu một phép tính");
                }
                let o = self.tight()?;
                v = v.plus(&o, 1)?;
                continue;
            }
            let o = self.power()?;
            v = if v.bare() && o.shifted().is_some() && o.shown().f() != 0. {
                let mut warm = o.clone();
                warm.set(v.n);
                warm
            } else {
                v.times(&o, 1)?
            };
        }
        self.deep -= 1;
        Ok(v)
    }
    fn turn(&mut self) -> Out<Value> {
        if self.take('-') {
            let mut v = self.turn()?;
            v.set(v.shown().neg());
            return Ok(v);
        }
        if self.take('+') {
            return self.turn();
        }
        self.power()
    }
    fn power(&mut self) -> Out<Value> {
        let mut v = self.one()?;
        loop {
            if self.take('!') {
                let n = v.n.int().filter(|n| (0..=170).contains(n) && v.bare());
                let Some(n) = n else {
                    return say("Giai thừa cần một số nguyên từ 0 đến 170");
                };
                v = Value::new((2..=n).fold(Num::whole(1), |a, b| a.mul(Num::whole(b))));
            } else if self.take('²') {
                v = v.pow(&Value::new(Num::whole(2)))?;
            } else if self.take('³') {
                v = v.pow(&Value::new(Num::whole(3)))?;
            } else if self.take('^') {
                self.deep += 1;
                if self.deep > 60 {
                    return say("Phép tính này lồng nhau quá sâu");
                }
                let o = self.turn()?;
                self.deep -= 1;
                v = v.pow(&o)?;
            } else if self.peek() == Some(&Tok::Op('%')) && v.bare() {
                // Before another number it is what is left of a division.
                self.at += 1;
                if self.begins() && !matches!(self.peek(), Some(Tok::Word(_))) {
                    self.at -= 1;
                    return Ok(v);
                }
                v.n = v.n.mul(Exact(1, 100));
                v.part = true;
            } else {
                return Ok(v);
            }
        }
    }
    fn one(&mut self) -> Out<Value> {
        if let Some((n, v)) = self.own() {
            let v = v.clone();
            self.at += n;
            return Ok(v);
        }
        let Some(tok) = self.peek().cloned() else {
            return Err(Why::Open);
        };
        self.at += 1;
        match tok {
            Tok::Num(n) => Ok(Value::new(n)),
            Tok::Op('(') => {
                self.deep += 1;
                if self.deep > 60 {
                    return say("Phép tính này lồng nhau quá sâu");
                }
                let v = self.line()?;
                self.deep -= 1;
                // The last brackets may be missing while one still writes.
                if !self.take(')') && self.peek().is_some() {
                    return say("Thiếu một dấu ngoặc");
                }
                Ok(v)
            }
            Tok::Op('√') => {
                let v = self.power()?;
                v.pow(&Value::new(Exact(1, 2)))
            }
            Tok::Op(c) => say(format!("Chưa hiểu “{c}”")),
            Tok::Word(w) => self.named(&w),
        }
    }
    fn named(&mut self, w: &str) -> Out<Value> {
        let low = w.to_lowercase();
        // Without brackets it is a minute, and a terabyte.
        let open = !matches!(low.as_str(), "min" | "tb") || self.peek() == Some(&Tok::Op('('));
        if DOES.contains(&low.as_str()) && open {
            return self.does(&low);
        }
        match low.as_str() {
            "pi" | "π" => return Ok(Value::new(Near(std::f64::consts::PI))),
            "e" => return Ok(Value::new(Near(std::f64::consts::E))),
            "ans" | "_" => {
                return self
                    .known
                    .last
                    .clone()
                    .ok_or_else(|| Why::Say("Chưa có kết quả nào ở trên".into()));
            }
            "tổng" | "tong" | "sum" | "total" => {
                let mut all = self.known.all.iter();
                let Some(first) = all.next() else {
                    return say("Chưa có kết quả nào ở trên");
                };
                return all.try_fold(first.clone(), |a, b| a.plus(b, 1));
            }
            _ => {}
        }
        if let Some(i) = find(w) {
            return Ok(Value::unit(i));
        }
        // `m2` and `cm3`, as one writes them without small digits.
        if let Some(p) = w.chars().last().and_then(|c| c.to_digit(10))
            && let Some(i) = find(&w[..w.len() - 1])
        {
            return Value::unit(i).pow(&Value::new(Num::whole(i128::from(p))));
        }
        say(format!("Chưa hiểu “{w}”"))
    }
    fn does(&mut self, name: &str) -> Out<Value> {
        let mut all = vec![];
        if self.take('(') {
            loop {
                all.push(self.line()?);
                if !self.take(';') {
                    break;
                }
            }
            if !self.take(')') && self.peek().is_some() {
                return say("Thiếu một dấu ngoặc");
            }
        } else {
            all.push(self.tight()?);
        }
        let v = all[0].clone();
        let near = |f: f64| finite(Value::new(Near(f)));
        // A plain number is one of degrees, as on every calculator of a school.
        let turn = |v: &Value| match v.dim {
            A | [0, 0, 0, 0, 0, 0] => Ok(v.n.f().to_radians()),
            _ => say("Góc tính bằng độ"),
        };
        let angle = |f: f64| {
            let i = find("°").unwrap_or(0);
            let mut v = Value::unit(i);
            v.n = Near(f.to_degrees());
            finite(v)
        };
        // A shown number is rounded, not what lies behind the unit.
        let round = |to: fn(f64) -> f64, exact: fn(i128, i128) -> i128| {
            let mut v = v.clone();
            v.set(match v.shown() {
                Exact(a, b) => Num::whole(exact(a, b)),
                Near(f) => Near(to(f)),
            });
            v.part = false;
            Ok(v)
        };
        match name {
            "sqrt" | "căn" => v.pow(&Value::new(Exact(1, 2))),
            "abs" => {
                let mut w = v.clone();
                if v.shown().f() < 0. {
                    w.set(v.shown().neg());
                }
                Ok(w)
            }
            "sin" => near(turn(&v)?.sin()),
            "cos" => near(turn(&v)?.cos()),
            "tan" => {
                let a = turn(&v)?;
                if a.cos().abs() < 1e-15 {
                    return say("Phép tính này không có kết quả");
                }
                near(a.tan())
            }
            "round" | "tròn" => round(f64::round, |a, b| {
                let up = |a: i128| (2 * a + b).div_euclid(2 * b);
                if a < 0 { -up(-a) } else { up(a) }
            }),
            "floor" => round(f64::floor, |a, b| a.div_euclid(b)),
            "ceil" => round(f64::ceil, |a, b| -(-a).div_euclid(b)),
            "min" | "max" | "nhỏ" | "lớn" => {
                let less = matches!(name, "min" | "nhỏ");
                let mut best = v;
                for o in &all[1..] {
                    if o.dim != best.dim {
                        return say("Các số này không cùng loại");
                    }
                    if (o.n.f() < best.n.f()) == less && o.n != best.n {
                        best = o.clone();
                    }
                }
                Ok(best)
            }
            "tb" | "avg" => {
                let n = Num::whole(all.len() as i128);
                let sum = all[1..].iter().try_fold(v, |a, b| a.plus(b, 1))?;
                sum.times(&Value::new(n), -1)
            }
            _ if !v.bare() => say("Hàm này cần một số không đơn vị"),
            "ln" => near(v.n.f().ln()),
            "log" => near(v.n.f().log10()),
            "log2" => near(v.n.f().log2()),
            "exp" => near(v.n.f().exp()),
            "asin" => angle(v.n.f().asin()),
            "acos" => angle(v.n.f().acos()),
            _ => angle(v.n.f().atan()),
        }
    }
}
fn larger(w: &str) -> Option<i128> {
    let low = w.to_lowercase();
    // A capital K is one of warmth.
    (w != "K")
        .then(|| LARGER.iter().find(|(n, _)| *n == low).map(|l| l.1))
        .flatten()
}
/// One line, with what the lines above have left.
pub fn sum(s: &str, known: &Known) -> Out<(Option<String>, Value)> {
    let mut list = cut(s)?;
    if list.last() == Some(&Tok::Op('=')) {
        list.pop();
    }
    if list.is_empty() {
        return Err(Why::Open);
    }
    let words = list
        .iter()
        .take_while(|t| matches!(t, Tok::Word(_)))
        .count();
    let name = ((1..=4).contains(&words) && list.get(words) == Some(&Tok::Op('='))).then(|| {
        let word = |t: &Tok| match t {
            Tok::Word(w) => w.clone(),
            _ => String::new(),
        };
        list[..words].iter().map(word).collect::<Vec<_>>().join(" ")
    });
    if let Some(w) = &name {
        let taken = DOES.contains(&w.as_str()) || matches!(w.as_str(), "ans" | "_" | "pi" | "π");
        if taken {
            return say(format!("“{w}” đã có nghĩa khác"));
        }
    }
    let from = if name.is_some() { words + 1 } else { 0 };
    let mut r = Reader {
        list: &list[from..],
        at: 0,
        deep: 0,
        known,
    };
    let v = r.line()?;
    match r.peek() {
        None => Ok((name, v)),
        Some(Tok::Op(')')) => say("Thiếu một dấu ngoặc"),
        Some(Tok::Op(c)) => say(format!("Chưa hiểu “{c}”")),
        Some(Tok::Word(w)) => say(format!("Chưa hiểu “{w}”")),
        Some(Tok::Num(_)) => say("Giữa hai số còn thiếu một phép tính"),
    }
}
/// Whether this is a question at all: it begins like a sum, and something is to be done.
/// A date, a time or a telephone number is written in the same way and is none.
pub fn asked(s: &str) -> Option<Value> {
    let s = s.trim();
    let joined =
        |op: char| s.matches(op).count() > 1 && s.chars().all(|c| c.is_ascii_digit() || c == op);
    if s.len() > 400
        || joined('-')
        || joined('/')
        || s.matches('(').count() != s.matches(')').count()
    {
        return None;
    }
    if s.contains(':') && s.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return None;
    }
    let list = cut(s).ok()?;
    let first = match list.first()? {
        Tok::Num(_) | Tok::Op('(' | '-' | '√') => true,
        Tok::Word(w) => DOES.contains(&w.as_str()) && list.len() > 1,
        Tok::Op(_) => false,
    };
    // A sign in front is still only a number.
    let does = list.iter().skip(1).any(|t| match t {
        Tok::Op(c) => !matches!(c, '(' | ')' | ';' | '='),
        Tok::Word(w) => TO.contains(&w.as_str()) || OF.contains(&w.as_str()) || w == "in",
        Tok::Num(_) => false,
    }) || matches!(list[0], Tok::Op('√'))
        || matches!(&list[0], Tok::Word(_)) && list.contains(&Tok::Op('('));
    if !first || !does || !list.iter().any(|t| matches!(t, Tok::Num(_))) {
        return None;
    }
    let (name, v) = sum(s, &Known::default()).ok()?;
    name.is_none().then_some(v)
}
/// While somebody writes, the end is often missing. What stands before it has an answer.
pub fn early(s: &str, known: &Known) -> Out<(Value, bool)> {
    let mut whole = true;
    let mut rest = s.trim_end();
    for _ in 0..4 {
        match sum(rest, known) {
            Err(Why::Open) if !rest.is_empty() => {
                whole = false;
                rest =
                    rest[..rest.len() - rest.chars().last().map_or(0, char::len_utf8)].trim_end();
            }
            out => return out.map(|v| (v.1, whole)),
        }
    }
    Err(Why::Open)
}
/// All lines from the top. A line that changes changes every one below that needs it.
pub fn all<'a>(lines: impl Iterator<Item = &'a str>) -> (Vec<Out<Value>>, Known) {
    let mut known = Known::default();
    let out = lines.map(|l| {
        if l.trim().is_empty() {
            known.all.clear();
        }
        let (name, v) = sum(l, &known)?;
        if let Some(n) = name {
            known.names.insert(n, v.clone());
        }
        known.last = Some(v.clone());
        known.all.push(v.clone());
        Ok(v)
    });
    (out.collect(), known)
}

/// A number and what it counts, as one reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub number: String,
    pub unit: String,
    /// It was rounded.
    pub near: bool,
}
impl Shown {
    /// As one reads it.
    pub fn full(&self) -> String {
        let near = if self.near { "≈ " } else { "" };
        match self.unit.as_str() {
            "" => format!("{near}{}", self.number),
            u @ ("%" | "°") => format!("{near}{}{u}", self.number),
            u => format!("{near}{} {u}", self.number),
        }
    }
    /// What goes to another program: no gaps in it, and only signs that it knows.
    pub fn plain(&self) -> String {
        let (n, high) = self
            .number
            .split_once(" × 10")
            .unwrap_or((&self.number, ""));
        let plain = |s: &str| -> String {
            let low = |c| {
                ('-'..='9')
                    .find(|d| raised(*d) == c && raised(*d) != *d)
                    .unwrap_or(c)
            };
            let some = s.chars().filter(|c| *c != GAP);
            some.map(|c| if c == '−' { '-' } else { low(c) }).collect()
        };
        let high = plain(high);
        let mark = if high.is_empty() { "" } else { "e" };
        let n = format!("{}{mark}{high}", plain(n));
        match self.unit.as_str() {
            "" => n,
            u @ ("%" | "°") => format!("{n}{u}"),
            u => format!("{n} {u}"),
        }
    }
}
/// It parts the thousands and is never taken for a point or a comma.
const GAP: char = '\u{2009}';
/// How many digits a rounded number has.
const DIGITS: i32 = 12;
fn grouped(whole: &str, rest: &str) -> String {
    let (sign, whole) = whole.strip_prefix('-').map_or(("", whole), |w| ("−", w));
    let n = whole.len();
    let mut s = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) && n > 4 {
            s.push(GAP);
        }
        s.push(c);
    }
    if !rest.is_empty() {
        s.push(if crate::words::english() { '.' } else { ',' });
        s.push_str(rest);
    }
    s
}
fn write(n: Num) -> (String, bool) {
    // Every digit of it, when there is an end to them.
    if let Exact(a, b) = n {
        for k in 0..=12u32 {
            let ten = 10i128.pow(k);
            if ten % b == 0
                && let Some(all) = a.checked_mul(ten / b)
                && all.unsigned_abs() < 10u128.pow(21)
            {
                let sign = if all < 0 { "-" } else { "" };
                let s = format!("{:0>1$}", all.unsigned_abs(), k as usize + 1);
                let (w, r) = s.split_at(s.len() - k as usize);
                return (grouped(&format!("{sign}{w}"), r), false);
            }
        }
    }
    let f = n.f();
    if f == 0. {
        return ("0".into(), false);
    }
    let s = format!("{f:.*e}", DIGITS as usize - 1);
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let back: f64 = s.parse().unwrap_or(f);
    let near = ((back - f) / f).abs() > 2e-15;
    let digits: String = m.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let sign = if f < 0. { "-" } else { "" };
    if (-6..15).contains(&e) {
        let (w, r) = if e < 0 {
            (
                "0".into(),
                format!("{}{digits}", "0".repeat((-e - 1) as usize)),
            )
        } else {
            let all = format!("{digits:0<long$}", long = e as usize + 1);
            let (w, r) = all.split_at(e as usize + 1);
            (w.to_owned(), r.to_owned())
        };
        return (grouped(&format!("{sign}{w}"), &r), near);
    }
    let (w, r) = digits.split_at(1.min(digits.len()));
    let high: String = e.to_string().chars().map(raised).collect();
    (
        format!("{} × 10{high}", grouped(&format!("{sign}{w}"), r)),
        near,
    )
}
/// Understood, but nobody asks for them every day.
const SELDOM: [&str; 11] = [
    "µm", "nm", "dm", "yd", "nmi", "ha", "yến", "bit", "K", "cal", "atm",
];
/// The same number as a fraction, when it has no end as a decimal.
pub fn fraction(v: &Value) -> Option<String> {
    let n = v.clone().n;
    let short = matches!(n, Exact(_, b) if b < 100_000) && write(n).1;
    let v = Value {
        form: Form::Fraction,
        ..v.clone()
    };
    (v.bare() && short).then(|| show(&v).number)
}
/// What else this can be measured in, those of about the same size first.
pub fn others(v: &Value) -> Vec<String> {
    let [(now, 1)] = v.units[..] else {
        return vec![];
    };
    let size = |i: usize| UNITS[i].one.0 as f64 / UNITS[i].one.1 as f64;
    let mut all: Vec<usize> = (0..UNITS.len())
        .filter(|i| UNITS[*i].dim == v.dim && *i != now)
        .filter(|i| !SELDOM.contains(&UNITS[*i].names.split(' ').next().unwrap_or_default()))
        .collect();
    let far = |i: usize| (size(i) / size(now)).ln().abs();
    all.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
    all.truncate(7);
    all.sort_by(|a, b| size(*a).total_cmp(&size(*b)));
    all.into_iter().map(called).collect()
}
pub fn show(v: &Value) -> Shown {
    let mut out = Shown {
        unit: v.words(),
        ..Default::default()
    };
    let n = v.shown();
    match (v.form, n) {
        (Form::Base(b), Exact(a, 1)) => {
            let sign = if a < 0 { "−" } else { "" };
            let a = a.unsigned_abs();
            out.number = match b {
                16 => format!("{sign}0x{a:X}"),
                2 => format!("{sign}0b{a:b}"),
                _ => format!("{sign}0o{a:o}"),
            };
        }
        (Form::Fraction, Exact(a, b)) if b != 1 => {
            out.number = format!("{}/{b}", a.to_string().replace('-', "−"));
        }
        (Form::Percent, n) => {
            (out.number, out.near) = write(n.mul(Num::whole(100)));
            out.unit = "%".into();
        }
        (_, n) => (out.number, out.near) = write(n),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ask(s: &str) -> String {
        match all(s.split('\n')).0.pop() {
            Some(Ok(v)) => {
                let s = show(&v);
                format!("{}{}", if s.near { "≈" } else { "" }, s.plain())
            }
            Some(Err(Why::Say(w))) => format!("!{w}"),
            _ => "…".into(),
        }
    }
    #[test]
    fn sums_are_what_one_means() {
        for (s, out) in [
            ("0,1 + 0,2", "0,3"),
            ("1/3 * 3", "1"),
            ("1/3", "≈0,333333333333"),
            ("2 + 3 × 4 − 6 : 2", "11"),
            ("(1 + 2", "3"),
            ("-2^2", "-4"),
            ("2^3^2", "512"),
            ("2^-1", "0,5"),
            ("√16 + căn 9", "7"),
            ("√2", "≈1,41421356237"),
            ("5!", "120"),
            ("200 + 10%", "220"),
            ("200 - 10%", "180"),
            ("5% * 80", "4"),
            ("15% của 2 tỷ", "300000000"),
            ("5% + 3%", "0,08"),
            ("10 % 3", "1"),
            ("500k x 3", "1500000"),
            ("2,5tr / 4", "625000"),
            ("1.000.000 + 1", "1000001"),
            ("1 000 000 + 1", "1000001"),
            ("1.234,5 * 2", "2469"),
            ("1,234.5 * 2", "2469"),
            ("2(3 + 4)", "14"),
            ("sin 30", "0,5"),
            ("cos(60°)", "0,5"),
            ("asin 0,5", "30°"),
            ("log 1000 + ln e", "4"),
            ("0xff + 1", "256"),
            ("255 to hex", "0xFF"),
            ("5 -> bin", "0b101"),
            ("0b1100 & 0b1010", "8"),
            ("1 << 10", "1024"),
            ("1/3 + 1/4 to frac", "7/12"),
            ("1/3 + 1/4 ra phân số", "7/12"),
            ("3/8 to %", "37,5%"),
            ("max(3; 9; 4)", "9"),
            ("tb(1; 2; 6)", "3"),
            ("tròn(2,5)", "3"),
            ("round(-2,5)", "-3"),
            ("1e3 + 2e-1", "1000,2"),
            ("1234567890123,45 + 0,01", "1234567890123,46"),
            ("2^100", "1,26765060023e30"),
            ("12 =", "12"),
            ("12x8", "96"),
            ("200.000 + 10%", "220000"),
            ("0.125 * 8", "1"),
            ("1.2.3 + 1", "!Chưa hiểu “1.2.3”"),
        ] {
            let got = ask(s);
            assert!(
                got == out || got == format!("≈{out}") && s == "2^100",
                "{s}: {got}, not {out}"
            );
        }
    }
    #[test]
    fn units_turn_into_each_other() {
        for (s, out) in [
            ("5 ft 10 in sang cm", "177,8 cm"),
            ("5'10\" to cm", "177,8 cm"),
            ("5 m in cm", "500 cm"),
            ("10 in to cm", "25,4 cm"),
            ("10 in * 2", "20 in"),
            ("100 km / 2 h", "50 km/h"),
            ("15 km/h * 30 min", "7,5 km"),
            ("36 km/h to m/s", "10 m/s"),
            ("50 cm / 2 m", "0,25"),
            ("1/2 kg", "0,5 kg"),
            ("3 m * 4 m", "12 m²"),
            ("20 m2 to cm2", "200000 cm²"),
            ("√(16 m²)", "4 m"),
            ("1 giờ 30 phút to phút", "90 phút"),
            ("2 tạ + 5 yến", "2,5 tạ"),
            ("1 lượng to chỉ", "10 chỉ"),
            ("20 °C to °F", "68 °F"),
            ("212 F to C", "100 °C"),
            ("20 °C + 5 °C", "25 °C"),
            ("-40 °C to °F", "-40 °F"),
            ("1 TB to GiB", "≈931,322574615 GiB"),
            ("100 Mbps * 8 s to MB", "100 MB"),
            ("2 kWh to kJ", "7200 kJ"),
            ("100 kg + 10%", "110 kg"),
            ("0 C to K", "273,15 K"),
            ("5 kg + 3 m", "!kg và m không cùng loại"),
            ("5 kg to m", "!kg và m không cùng loại"),
            ("1/0", "!Không chia được cho 0"),
            ("5 5", "!Giữa hai số còn thiếu một phép tính"),
            ("7 abcd", "!Chưa hiểu “abcd”"),
            ("√(-1)", "!Phép tính này không có kết quả"),
            ("12 +", "…"),
        ] {
            assert_eq!(ask(s), out, "{s}");
        }
    }
    #[test]
    fn lines_know_what_stands_above() {
        assert_eq!(ask("tiền nhà = 6tr\nđiện = 850k\ntổng"), "6850000");
        assert_eq!(ask("tiền nhà = 6tr\ntiền nhà * 12"), "72000000");
        assert_eq!(ask("a = 5 m\nb = 2\na * b"), "10 m");
        assert_eq!(ask("12\nans * 2\n_ + 1"), "25");
        assert_eq!(ask("7\n\n1\n2\nsum"), "3");
        assert_eq!(ask("m = 3\n2m"), "6", "a name of one's own comes first");
        assert_eq!(ask("sin = 3"), "!“sin” đã có nghĩa khác");
        let known = Known::default();
        let (v, whole) = early("12 + 30 *", &known).unwrap();
        assert!(!whole && show(&v).number == "42");
    }
    #[test]
    fn a_question_is_told_from_a_name() {
        for s in [
            "200 + 15%",
            "12x8",
            "5 km to mi",
            "√16",
            "sin(30)",
            "15% của 2 tỷ",
            "-(4-10)",
            "10 in to cm",
        ] {
            assert!(asked(s).is_some(), "{s}");
        }
        for s in [
            "42",
            "-5",
            "5 km",
            "2+",
            "(2+3",
            "2)",
            "a+b",
            "",
            "()",
            "2026-12-15",
            "29/12/2026",
            "14:30",
            "090-123-4567",
            "192.168.1.1",
            "sin",
            "max 2",
            "c++",
            "e-1",
            "100 to 150",
            "report 2",
        ] {
            assert!(asked(s).is_none(), "{s}");
        }
    }
    /// Whatever is written, it answers, and soon.
    #[test]
    fn nothing_brings_it_down() {
        let parts = [
            "(", ")", "-", "+", "*", "/", "%", "^", "!", "9", "0", "1e99", "2,5", "km", "°C", "√",
            "to", "=", "a", "sin", "k", "&", "<<", ";", "²", "0x", "in", "của", "tổng", "ans", ".",
            ",",
        ];
        let mut seed = 7u32;
        let t = std::time::Instant::now();
        for _ in 0..40_000 {
            let mut s = String::new();
            for _ in 0..seed % 13 + 1 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                s.push_str(parts[(seed >> 9) as usize % parts.len()]);
                if seed & 64 == 0 {
                    s.push(' ');
                }
            }
            if let (Some(Ok(v)), _) = {
                let (mut out, k) = all([s.as_str(), "ans"].into_iter());
                (out.pop(), k)
            } {
                show(&v);
            }
            let _ = early(&s, &Known::default());
        }
        let deep = "(".repeat(1900);
        assert!(sum(&deep, &Known::default()).is_err());
        assert!(sum(&"-".repeat(1900), &Known::default()).is_err());
        assert!(t.elapsed().as_secs() < 20);
    }
}
