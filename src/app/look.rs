//! Pictures. One is seen as large as the window, the next one is ready before it is
//! asked for, and between two of them there is smoke.
use super::shot::{Dots, Shot};
use super::*;
use crate::haul::{self, Job};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

const PAGE: Id = 1;
const PREV: Id = 2;
const NEXT: Id = 3;
const LESS: Id = 4;
const MORE: Id = 5;
const FIT: Id = 6;
const TURN: Id = 7;
const SHOW: Id = 8;
const ABOUT: Id = 9;
const BIN: Id = 10;
const FULL: Id = 11;
const DO: Id = 100;
/// The hand rests for so long, and the buttons go.
const REST: f32 = 2.2;

struct Ask {
    path: PathBuf,
    turned: u32,
    room: Option<[u32; 2]>,
}
type Told = (PathBuf, u32, bool, Result<Shot>);
pub struct Look {
    path: PathBuf,
    /// All pictures of this folder in their order.
    all: Vec<PathBuf>,
    near: Option<Receiver<Vec<PathBuf>>>,
    ask: Option<Sender<Ask>>,
    hear: Option<Receiver<Told>>,
    /// As large as the window, those beside it too.
    small: HashMap<PathBuf, Shot>,
    /// The one that is looked into closely.
    large: Option<(PathBuf, Shot)>,
    asked: Vec<(PathBuf, bool)>,
    turned: HashMap<PathBuf, u32>,
    failed: Option<PathBuf>,
    /// Dots of the screen for one of the file, now and where it goes. 0 is as large as it fits.
    zoom: [f32; 2],
    /// What of the picture is in the middle, from 0 to 1.
    mid: [f32; 2],
    grip: Option<([f32; 2], [f32; 2])>,
    room: Area,
    sized: ([u32; 2], Instant),
    stirred: (Option<[f32; 2]>, Instant),
    show: Option<Instant>,
    about: bool,
    since: Instant,
    full: bool,
    demo: bool,
}
impl Look {
    pub fn new(path: Option<PathBuf>, demo: bool) -> Self {
        let now = Instant::now();
        Self {
            path: path.unwrap_or_default(),
            all: vec![],
            near: None,
            ask: None,
            hear: None,
            small: HashMap::new(),
            large: None,
            asked: vec![],
            turned: HashMap::new(),
            failed: None,
            zoom: [0.; 2],
            mid: [0.5; 2],
            grip: None,
            room: [0.; 4],
            sized: ([0; 2], now),
            stirred: (None, now),
            show: None,
            about: flag("--about"),
            since: now,
            full: false,
            demo,
        }
    }
    fn at(&self) -> Option<usize> {
        self.all.iter().position(|p| *p == self.path)
    }
    fn want(&mut self, path: &Path, room: Option<[u32; 2]>) {
        let key = (path.to_path_buf(), room.is_none());
        if self.asked.contains(&key) || self.demo {
            return;
        }
        if let Some(ask) = &self.ask {
            let turned = self.turned.get(path).copied().unwrap_or(0);
            let _ = ask.send(Ask {
                path: path.into(),
                turned,
                room,
            });
            self.asked.push(key);
        }
    }
    /// This one, the next and the one before. Everything else is let go.
    fn keep(&mut self) {
        let room = self.sized.0;
        if room[0] == 0 {
            return;
        }
        let mut near = vec![self.path.clone()];
        if let Some(i) = self.at() {
            let n = self.all.len();
            near.extend([(i + 1) % n, (i + n - 1) % n].map(|i| self.all[i].clone()));
        }
        self.small.retain(|p, _| near.contains(p));
        for p in near {
            if !p.as_os_str().is_empty()
                && !self.small.contains_key(&p)
                && self.failed.as_ref() != Some(&p)
            {
                self.want(&p, Some(room));
            }
        }
    }
    fn go(&mut self, by: isize, c: &mut Cue) {
        let n = self.all.len() as isize;
        if n < 2 {
            return;
        }
        let i = self.at().unwrap_or(0) as isize;
        self.path = self.all[(i + by).rem_euclid(n) as usize].clone();
        self.fresh(c);
    }
    fn fresh(&mut self, c: &mut Cue) {
        (self.zoom, self.mid) = ([0.; 2], [0.5; 2]);
        (self.large, self.failed, self.grip) = (None, None, None);
        self.since = Instant::now();
        if self.show.is_some() {
            self.show = Some(self.since);
        }
        self.keep();
        c.veil(self.room);
    }
    fn shot(&self) -> Option<&Shot> {
        self.small.get(&self.path)
    }
    /// How large it is when all of it is seen, in dots of the screen for one of the file.
    fn fits(&self, scale: f32) -> f32 {
        let Some(s) = self.shot() else { return 1. };
        let [_, _, w, h] = self.room.map(|v| v * scale);
        (w / s.whole[0] as f32).min(h / s.whole[1] as f32).min(1.)
    }
    fn closer(&mut self, by: f32, at: Option<[f32; 2]>, scale: f32) {
        let fit = self.fits(scale);
        let old = if self.zoom[1] == 0. {
            fit
        } else {
            self.zoom[1]
        };
        let mut new = (old * by).clamp(fit.min(0.05), 32.);
        // Whoever comes near to all of it, or to its true size, wants exactly that.
        if (new / fit - 1.).abs() < 0.06 || new < fit {
            new = 0.;
        } else if (new - 1.).abs() < 0.06 {
            new = 1.;
        }
        // What is under the hand stays there.
        if let (Some(at), Some(whole)) = (at, self.shot().map(|s| s.whole)) {
            let [x, y, w, h] = self.room;
            let k = if new == 0. { fit } else { new };
            for (i, off) in [at[0] - x - w * 0.5, at[1] - y - h * 0.5]
                .into_iter()
                .enumerate()
            {
                let long = whole[i] as f32;
                self.mid[i] += off * scale / long * (1. / old - 1. / k);
            }
        }
        if self.zoom[0] == 0. {
            self.zoom[0] = fit;
        }
        self.zoom[1] = new;
        if new == 0. {
            self.mid = [0.5; 2];
        }
    }
    fn act(&mut self, id: Id, c: &mut Cue) {
        match id - DO {
            0 => {
                let one = vec![self.path.clone()];
                if haul::offer(c.window, &one, false).is_ok() {
                    c.say("Đã chép");
                }
            }
            1 => clip::put(&self.path.to_string_lossy()),
            2 => {
                if let Some(d) = self.path.parent() {
                    files::launch("files", d);
                }
            }
            3 => files::with_windows(&self.path.clone(), "open", c),
            4 if !self.demo && self.path.is_file() => {
                let gone = self.path.clone();
                self.go(1, c);
                self.all.retain(|p| *p != gone);
                if self.path == gone {
                    self.path = PathBuf::new();
                }
                self.small.remove(&gone);
                if haul::give(Job::Bin(vec![gone]), c.window) {
                    c.say("Đã bỏ vào thùng rác. Ctrl+Z để lấy lại");
                }
            }
            5 => {
                haul::give(Job::Undo, c.window);
            }
            _ => {}
        }
    }
    fn folder(&mut self, c: &Cue) {
        let Some(dir) = self.path.parent().map(PathBuf::from) else {
            return;
        };
        self.near = Some(aside(c.window, move |tell| {
            let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
            let mut all: Vec<(String, PathBuf)> = all
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
                .filter(|(n, _)| kind(n) == Sort::Picture)
                .collect();
            all.sort_by(|a, b| files::order(&a.0, &b.0));
            tell(all.into_iter().map(|e| e.1).collect());
        }));
    }
    fn awake(&self, p: &Pen) -> bool {
        let on =
            p.hot.is_some_and(|h| (PREV..=FULL).contains(&h)) || p.held.is_some_and(|h| h != PAGE);
        on || self.about || p.focus.is_some() || self.stirred.1.elapsed().as_secs_f32() < REST
    }
}
impl App for Look {
    fn name(&self) -> String {
        let n = self
            .path
            .file_name()
            .map(|n| crate::words::name(&n.to_string_lossy()));
        n.unwrap_or_else(|| "Ảnh".into())
    }
    fn bare(&self) -> bool {
        self.full && self.stirred.1.elapsed().as_secs_f32() > REST
    }
    fn start(&mut self, c: &mut Cue) {
        if self.demo {
            demo(self);
            return;
        }
        let (ask, todo) = channel::<Ask>();
        self.ask = Some(ask);
        self.hear = Some(aside(c.window, move |tell| {
            let Ok(works) = shot::begin() else { return };
            while let Ok(a) = todo.recv() {
                let found = shot::read(&works, &a.path, a.turned, a.room);
                if !tell((a.path, a.turned, a.room.is_none(), found)) {
                    return;
                }
            }
        }));
        self.folder(c);
    }
    fn under(&mut self, out: &mut [u32], size: [usize; 2], p: &Pen) {
        let scale = p.scale;
        let Some(s) = self.small.get(&self.path) else {
            return;
        };
        let k = if self.zoom[0] == 0. {
            self.fits(scale)
        } else {
            self.zoom[0]
        };
        let whole = s.whole.map(|n| n as f32);
        let [x, y, w, h] = self.room.map(|v| v * scale);
        let at = [
            x + w * 0.5 - self.mid[0] * whole[0] * k,
            y + h * 0.5 - self.mid[1] * whole[1] * k,
        ];
        let dots: Option<&Dots> = if s.frames.is_empty() {
            // The smallest one that is still fine enough.
            let need = whole[0] * k;
            let large = self
                .large
                .iter()
                .filter(|l| l.0 == self.path)
                .flat_map(|l| &l.1.levels);
            let mut all: Vec<&Dots> = large.chain(&s.levels).collect();
            all.sort_by_key(|d| d.size[0]);
            all.iter()
                .find(|d| d.size[0] as f32 >= need * 0.98)
                .or(all.last())
                .copied()
        } else {
            let long: u32 = s.frames.iter().map(|f| f.1).sum();
            let mut t = (self.since.elapsed().as_millis() % long.max(1) as u128) as u32;
            s.frames
                .iter()
                .find(|f| {
                    let here = t < f.1;
                    t = t.saturating_sub(f.1);
                    here
                })
                .map(|f| &f.0)
        };
        if let Some(d) = dots {
            let clip = [x, y, x + w, y + h].map(|v| v.round() as i32);
            d.lay(
                out,
                size,
                clip,
                whole[0] * k / d.size[0] as f32,
                at.map(|v| if self.zoom[1] == 0. { v.round() } else { v }),
            );
        }
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        self.full = c.full;
        self.room = if c.full {
            [0., 0., w, h]
        } else {
            [1., HEAD, w - 2., h - HEAD - 1.]
        };
        let room = [self.room[2], self.room[3]].map(|v| (v * c.scale).round().max(1.) as u32);
        if room != self.sized.0 {
            // While the edge is being pulled the old one is bent. After it, it is read anew.
            let first = self.sized.0[0] == 0;
            self.sized = (room, Instant::now());
            if first {
                self.keep();
            }
        }
        let still = self.sized.1.elapsed().as_millis();
        let old = self.shot().is_some_and(|s| {
            let have = s
                .levels
                .first()
                .map_or([u32::MAX; 2], |l| l.size.map(|n| n as u32));
            have[0] + 2 < s.whole[0].min(room[0]) && have[1] + 2 < s.whole[1].min(room[1])
        });
        if old && still > 180 {
            let path = self.path.clone();
            self.want(&path, Some(room));
        } else if old {
            c.after(Duration::from_millis(200));
        }
        if p.hand != self.stirred.0 {
            self.stirred = (p.hand, Instant::now());
        }
        // Where it goes, softly.
        let fit = self.fits(c.scale);
        if self.zoom[0] != 0. {
            let aim = if self.zoom[1] == 0. {
                fit
            } else {
                self.zoom[1]
            };
            let part = 1. - (-16. * c.dt).exp();
            self.zoom[0] *= (aim / self.zoom[0]).powf(part);
            if (self.zoom[0] / aim - 1.).abs() < 0.002 {
                self.zoom[0] = if self.zoom[1] == 0. { 0. } else { aim };
            } else {
                c.moving = true;
            }
        }
        let k = if self.zoom[0] == 0. {
            fit
        } else {
            self.zoom[0]
        };
        if let Some(s) = self.shot() {
            // Its edge never comes past the middle of what is empty beside it.
            let whole = s.whole;
            let close = s.frames.is_empty()
                && k > fit * 1.02
                && self.large.as_ref().is_none_or(|l| l.0 != self.path);
            let fine = s
                .levels
                .first()
                .is_some_and(|l| l.size[0] as u32 + 1 < whole[0]);
            for i in 0..2 {
                let part = room[i] as f32 * 0.5 / (whole[i] as f32 * k);
                self.mid[i] = if part >= 0.5 {
                    0.5
                } else {
                    self.mid[i].clamp(part, 1. - part)
                };
            }
            if close && fine {
                let path = self.path.clone();
                self.want(&path, None);
            }
            if self.zoom == [0.; 2] {
                self.large = None;
            }
            let moves = self.shot().is_some_and(|s| !s.frames.is_empty());
            if moves {
                let ms = self
                    .shot()
                    .map_or(100, |s| s.frames.iter().map(|f| f.1).min().unwrap_or(100));
                c.after(Duration::from_millis(ms.clamp(16, 500) as u64));
            }
        }
        p.spot(PAGE, self.room, Kind::Ground, "");
        if let Some(t) = self.show {
            let left = 4.5 - t.elapsed().as_secs_f32();
            if left <= 0. {
                self.go(1, c);
            }
            c.after(Duration::from_secs_f32(left.max(0.05)));
        }
        if !c.full {
            p.icon("\u{eb9f}", [16., 12., 24., 24.], 16., LOUD);
            let name = self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            p.raw(
                &name,
                [48., 8., (w - 380.).max(80.), 32.],
                Face::Text,
                13.,
                LOUD,
                Side::Left,
            );
            if let Some(i) = self.at().filter(|_| self.all.len() > 1) {
                p.raw(
                    &format!("{} / {}", i + 1, self.all.len()),
                    [w - 270., 8., 130., 32.],
                    Face::Text,
                    12.,
                    CALM,
                    Side::Right,
                );
            }
        }
        if self.path.as_os_str().is_empty() || self.failed.as_ref() == Some(&self.path) {
            let words = if self.failed.is_some() {
                "Windows trên máy này chưa đọc được loại ảnh này"
            } else {
                "Kéo một tấm ảnh vào đây"
            };
            p.icon("\u{eb9f}", [0., h * 0.36, w, 60.], 40., 0.5);
            p.text(
                words,
                [0., h * 0.36 + 72., w, 28.],
                Face::Text,
                14.,
                CALM,
                Side::Middle,
            );
        }
        if self.about
            && let Some(s) = self.shot()
        {
            let at = [16., h - 208., 300., 132.];
            p.fill(at, 14., 0.07, 0.94);
            p.edge(at, 14., 0.14);
            p.rim(at, 14., 0.8);
            let meta = std::fs::metadata(&self.path).ok();
            let name = self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            p.raw(
                &name,
                [34., at[1] + 14., 264., 24.],
                Face::Bold,
                14.,
                LOUD,
                Side::Left,
            );
            let dots = format!(
                "{} × {}  ·  {:.0} MP",
                s.whole[0],
                s.whole[1],
                s.whole[0] as f32 * s.whole[1] as f32 / 1e6
            );
            p.raw(
                &dots,
                [34., at[1] + 44., 264., 22.],
                Face::Text,
                13.,
                0.85,
                Side::Left,
            );
            let size = meta.as_ref().map_or(0, |m| m.len());
            p.raw(
                &crate::vitals::bytes(size),
                [34., at[1] + 68., 264., 22.],
                Face::Text,
                13.,
                0.85,
                Side::Left,
            );
            let time = meta
                .and_then(|m| m.modified().ok())
                .map(when)
                .unwrap_or_default();
            p.raw(
                &time,
                [34., at[1] + 92., 264., 22.],
                Face::Text,
                13.,
                CALM,
                Side::Left,
            );
        }
        if self.awake(p) && !self.path.as_os_str().is_empty() {
            let left = REST - self.stirred.1.elapsed().as_secs_f32();
            if left > 0. {
                c.after(Duration::from_secs_f32(left + 0.02));
            }
            let words = format!("{:.0}%", k * 100.);
            let list: [(Id, &str, &str, bool); 10] = [
                (PREV, "\u{e76b}", "Ảnh trước", false),
                (NEXT, "\u{e76c}", "Ảnh sau", false),
                (LESS, "\u{e738}", "Nhỏ lại", false),
                (FIT, "", "Vừa cửa sổ hoặc đúng cỡ", false),
                (MORE, "\u{e710}", "Lớn lên", false),
                (TURN, "\u{e7ad}", "Xoay", false),
                (
                    SHOW,
                    if self.show.is_some() {
                        "\u{e769}"
                    } else {
                        "\u{e768}"
                    },
                    "Trình chiếu",
                    self.show.is_some(),
                ),
                (ABOUT, "\u{e946}", "Thông tin", self.about),
                (BIN, "\u{e74d}", "Bỏ vào thùng rác", false),
                (
                    FULL,
                    if c.full { "\u{e73f}" } else { "\u{e740}" },
                    "Toàn màn hình",
                    false,
                ),
            ];
            let long = list.len() as f32 * 40. + 30.;
            let bar = [(w - long) * 0.5, h - 64., long, 48.];
            p.fill(bar, 20., 0.07, 0.94);
            p.edge(bar, 20., 0.14);
            p.rim(bar, 20., 0.9);
            p.spot(FULL + 1, bar, Kind::Ground, "");
            let mut x = bar[0] + 7.;
            for (id, glyph, name, on) in list {
                if id == FIT {
                    let at = [x, bar[1] + 6., 52., 36.];
                    if p.hot == Some(id) {
                        p.plate(at, 10., 0.09);
                    }
                    p.raw(&words, at, Face::Text, 12., LOUD, Side::Middle);
                    p.spot(id, at, Kind::Button, name);
                    x += 56.;
                } else {
                    p.button(id, [x, bar[1] + 6., 36., 36.], glyph, name, on);
                    x += 40.;
                }
            }
        }
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        match e {
            Event::Wake => {
                if let Some(all) = self.near.as_ref().and_then(|r| r.try_recv().ok()) {
                    (self.all, self.near) = (all, None);
                    self.keep();
                }
                while let Some((path, turned, large, found)) =
                    self.hear.as_ref().and_then(|r| r.try_recv().ok())
                {
                    self.asked.retain(|a| *a != (path.clone(), large));
                    if self.turned.get(&path).copied().unwrap_or(0) != turned {
                        continue;
                    }
                    let here = path == self.path;
                    match found {
                        Ok(s) if large && here => self.large = Some((path, s)),
                        Ok(s) if !large => {
                            if self.small.insert(path, s).is_none() && here {
                                self.since = Instant::now();
                                c.veil(self.room);
                            }
                        }
                        Err(_) if here && !large => self.failed = Some(path),
                        _ => {}
                    }
                }
                while let Some(done) = haul::collect() {
                    if done.bad > 0 {
                        c.say("Có mục chưa làm được");
                    }
                    self.folder(c);
                }
            }
            Event::Press {
                id: PAGE,
                at,
                again,
                ..
            } => {
                self.grip = Some((at, self.mid));
                if again == 2 {
                    self.on(
                        Event::Click {
                            id: FIT,
                            at,
                            key: Key {
                                code: 0,
                                ctrl: false,
                                shift: false,
                                alt: false,
                            },
                        },
                        p,
                        c,
                    );
                }
            }
            Event::Pull { id: PAGE, at } => {
                if let (Some((from, mid)), Some(s)) = (self.grip, self.shot()) {
                    let k = if self.zoom[0] == 0. {
                        self.fits(c.scale)
                    } else {
                        self.zoom[0]
                    };
                    let whole = s.whole;
                    self.mid = [0, 1]
                        .map(|i| mid[i] - (at[i] - from[i]) * c.scale / (whole[i] as f32 * k));
                }
            }
            Event::Click { id, at, .. } => match id {
                PREV => self.go(-1, c),
                NEXT => self.go(1, c),
                LESS => self.closer(1. / 1.35, None, c.scale),
                MORE => self.closer(1.35, None, c.scale),
                FIT => {
                    let fit = self.fits(c.scale);
                    let now = if self.zoom[1] == 0. {
                        fit
                    } else {
                        self.zoom[1]
                    };
                    let to = if self.zoom[1] != 0. {
                        0.5 * fit / now
                    } else if fit < 0.95 {
                        1. / now
                    } else {
                        2. / now
                    };
                    let place = inside(self.room, at).then_some(at);
                    self.closer(to, place, c.scale);
                }
                TURN => {
                    let t = self.turned.entry(self.path.clone()).or_insert(0);
                    *t = (*t + 1) % 4;
                    self.small.remove(&self.path);
                    self.asked.retain(|a| a.0 != self.path);
                    self.fresh(c);
                }
                SHOW => {
                    self.show = if self.show.is_some() {
                        None
                    } else {
                        Some(Instant::now())
                    }
                }
                ABOUT => self.about = !self.about,
                BIN => self.act(DO + 4, c),
                FULL => c.full = !c.full,
                _ => return false,
            },
            Event::Right { at, .. } if !self.path.as_os_str().is_empty() => {
                c.menu(
                    at,
                    vec![
                        item(DO, "\u{e8c8}", "Chép", "Ctrl C"),
                        item(DO + 1, "\u{e71b}", "Chép đường dẫn", ""),
                        item(DO + 2, "\u{e838}", "Mở chỗ chứa", ""),
                        item(DO + 3, "\u{e7ac}", "Mở bằng app mặc định", ""),
                        item(DO + 4, "\u{e74d}", "Bỏ vào thùng rác", "Del"),
                    ],
                );
            }
            Event::Chosen(id) => self.act(id, c),
            Event::Wheel { by, at, key } => {
                if key.shift {
                    self.go(if by > 0. { -1 } else { 1 }, c);
                } else {
                    self.closer(1.22f32.powf(by), Some(at), c.scale);
                }
            }
            Event::Back(back) => self.go(if back { -1 } else { 1 }, c),
            Event::Paths { list, .. } => {
                if let Some(one) = list.into_iter().find(|p| p.is_file()) {
                    self.path = one;
                    self.all.clear();
                    self.fresh(c);
                    self.folder(c);
                }
            }
            Event::Key(k) => {
                let key = |id| Event::Click {
                    id,
                    at: [-1.; 2],
                    key: k,
                };
                let id = match k.code {
                    0x25 | 0x21 => PREV,
                    0x27 | 0x22 => NEXT,
                    0x26 | 0xbb | 0x6b => MORE,
                    0x28 | 0xbd | 0x6d => LESS,
                    0x30 | 0x31 => FIT,
                    0x52 => TURN,
                    0x20 if p.focus.is_none() => SHOW,
                    0x49 => ABOUT,
                    0x2e => BIN,
                    0x46 => FULL,
                    0x43 if k.ctrl => {
                        self.act(DO, c);
                        return true;
                    }
                    0x5a if k.ctrl => {
                        self.act(DO + 5, c);
                        return true;
                    }
                    0x1b if self.show.is_some() => SHOW,
                    _ => return false,
                };
                return self.on(key(id), p, c);
            }
            _ => return false,
        }
        true
    }
}
/// A picture that was made here: mountains in the haze, one behind the other.
pub fn sample([w, h]: [usize; 2]) -> Dots {
    let mut dots = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let sun = (-((u - 0.7).powi(2) * 3. + (v - 0.3).powi(2) * 5.) * 9.).exp();
            let mut c = [
                0.93 - v * 0.42 + sun * 0.2,
                0.72 - v * 0.2 + sun * 0.25,
                0.6 + v * 0.12 + sun * 0.2,
            ];
            for i in 0..5 {
                let f = i as f32;
                let line = 0.42
                    + f * 0.11
                    + 0.05 * (u * (5. + f * 2.3) + f * 1.7).sin()
                    + 0.022 * (u * (17. + f * 5.) + f * 4.1).sin()
                    + 0.006 * (u * 71. + f * 9.).sin();
                if v > line {
                    let near = f / 4.;
                    let haze = ((v - line) * 3.2).min(0.5) * (1. - near * 0.6);
                    let own = [0.42 - near * 0.36, 0.4 - near * 0.32, 0.52 - near * 0.4];
                    for k in 0..3 {
                        c[k] = own[k] + ([0.86, 0.68, 0.68][k] - own[k]) * haze;
                    }
                }
            }
            let part = |v: f32| (v.clamp(0., 1.) * 255.) as u32;
            dots[y * w + x] = 0xff00_0000 | part(c[0]) << 16 | part(c[1]) << 8 | part(c[2]);
        }
    }
    Dots { size: [w, h], dots }
}
fn demo(l: &mut Look) {
    let name = |i: u32| PathBuf::from(format!("Núi buổi sớm {i}.jpg"));
    l.all = (1..=24).map(name).collect();
    l.path = name(7);
    let s = Shot {
        whole: [6000, 4000],
        levels: vec![sample([1500, 1000])],
        frames: vec![],
    };
    l.small.insert(l.path.clone(), s);
}
