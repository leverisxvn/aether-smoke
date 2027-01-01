//! Films and sound. A film appears out of the smoke of the window, and with sound
//! alone the smoke itself moves with what one hears.
use super::cinema::{self, Cinema};
use super::*;
use std::sync::mpsc::{Receiver, channel};
use windows::{
    Foundation::TypedEventHandler,
    Media::*,
    Win32::{
        System::{Power::*, WinRT::ISystemMediaTransportControlsInterop},
        UI::WindowsAndMessaging::*,
    },
};

const PAGE: Id = 1;
const PLAY: Id = 2;
const PREV: Id = 3;
const NEXT: Id = 4;
const TIME: Id = 5;
const LOUD_: Id = 6;
const MUTE: Id = 7;
const PACE: Id = 8;
const WORDS: Id = 9;
const SMALL: Id = 10;
const FULL: Id = 11;
const DO: Id = 100;
const REST: f32 = 2.4;
const PACES: [f64; 7] = [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.];

#[derive(Clone, Debug, PartialEq)]
struct Line {
    from: f64,
    to: f64,
    words: String,
}
pub struct Play {
    path: PathBuf,
    all: Vec<PathBuf>,
    near: Option<Receiver<(Vec<PathBuf>, Vec<Line>)>>,
    film: bool,
    cinema: Option<Cinema>,
    art: Option<Art>,
    /// Buttons of the keyboard and of the shell.
    keys: Option<(
        SystemMediaTransportControls,
        Receiver<SystemMediaTransportControlsButton>,
    )>,
    long: f64,
    /// When the first picture was there. From then on the smoke before it goes.
    seen: Option<Instant>,
    failed: bool,
    loud: f64,
    mute: bool,
    pace: f64,
    lines: Vec<Line>,
    words: bool,
    pulled: Option<f64>,
    room: Area,
    place: Area,
    stirred: (Option<[f32; 2]>, Instant),
    beat: f32,
    small: Option<RECT>,
    full: bool,
    resume: Option<f64>,
    demo: bool,
}
/// Words under a film: SubRip and WebVTT, which differ in a comma.
fn lines(s: &str) -> Vec<Line> {
    let time = |s: &str| -> Option<f64> {
        let s = s.trim().split(' ').next()?.replace(',', ".");
        s.split(':')
            .try_fold(0., |sum, p| Some(sum * 60. + p.parse::<f64>().ok()?))
    };
    let s = s.replace("\r\n", "\n");
    let mut out = vec![];
    for block in s.split("\n\n") {
        let mut all = block.lines().skip_while(|l| !l.contains("-->"));
        let Some((a, b)) = all.next().and_then(|l| l.split_once("-->")) else {
            continue;
        };
        let (Some(from), Some(to)) = (time(a), time(b)) else {
            continue;
        };
        let mut words = String::new();
        let mut mark = false;
        for c in all.collect::<Vec<_>>().join("\n").chars() {
            match c {
                '<' => mark = true,
                '>' if mark => mark = false,
                _ if !mark => words.push(c),
                _ => {}
            }
        }
        if !words.trim().is_empty() && to > from {
            out.push(Line {
                from,
                to,
                words: words.trim().into(),
            });
        }
    }
    out.sort_by(|a, b| a.from.total_cmp(&b.from));
    out
}
fn clock(t: f64) -> String {
    let t = t.max(0.) as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}
/// Which file it was is not written down, only a number made of its place.
fn number(path: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    format!("{:016x}", h.finish())
}
impl Play {
    pub fn new(path: Option<PathBuf>, demo: bool) -> Self {
        let path = path.unwrap_or_default();
        let film = kind(&path.to_string_lossy()) != Sort::Sound && !flag("--sound");
        let kept = home()
            .and_then(|h| std::fs::read_to_string(h.join("play.txt")).ok())
            .unwrap_or_default();
        let loud = kept
            .lines()
            .next()
            .and_then(|l| l.parse().ok())
            .unwrap_or(0.8);
        Self {
            path,
            all: vec![],
            near: None,
            film,
            cinema: None,
            art: None,
            keys: None,
            long: 0.,
            seen: None,
            failed: false,
            loud: if demo { 0.7 } else { f64::clamp(loud, 0., 1.) },
            mute: false,
            pace: 1.,
            lines: vec![],
            words: true,
            pulled: None,
            room: [0.; 4],
            place: [0.; 4],
            stirred: (None, Instant::now()),
            beat: 0.,
            small: None,
            full: false,
            resume: None,
            demo,
        }
    }
    fn open(&mut self, c: &mut Cue) {
        self.failed = false;
        self.seen = None;
        self.long = 0.;
        self.lines.clear();
        self.resume = self.place_of(&self.path);
        if self.demo || self.path.as_os_str().is_empty() {
            return;
        }
        let path = self.path.clone();
        self.near = Some(aside(c.window, move |tell| {
            let sort = kind(&path.to_string_lossy());
            let (mut all, mut words) = (vec![], vec![]);
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            for e in path
                .parent()
                .and_then(|d| std::fs::read_dir(d).ok())
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = e.file_name().to_string_lossy().into_owned();
                let low = name.to_lowercase();
                if kind(&name) == sort {
                    all.push((name, e.path()));
                } else if low.starts_with(&stem)
                    && (low.ends_with(".srt") || low.ends_with(".vtt"))
                    && words.is_empty()
                    && let Some(mut t) = std::fs::read(e.path())
                        .ok()
                        .and_then(super::text::Text::read)
                {
                    t.windows = false;
                    words = lines(&t.get(0..t.len()));
                }
            }
            all.sort_by(|a, b| files::order(&a.0, &b.0));
            tell((all.into_iter().map(|a| a.1).collect(), words));
        }));
        if self.cinema.is_none() {
            self.cinema = Cinema::new(c.window, self.film).ok();
        }
        let path = self.path.clone();
        let good = self.cinema.as_mut().is_some_and(|m| m.open(&path).is_ok());
        self.failed = !good;
        self.set();
        if let Some(m) = &self.cinema {
            let _ = unsafe { m.engine.Play() };
        }
        self.tell(true);
    }
    fn set(&self) {
        if let Some(m) = &self.cinema {
            unsafe {
                // The ear hears the square of it.
                let _ = m.engine.SetVolume(self.loud * self.loud);
                let _ = m.engine.SetMuted(self.mute);
                let _ = m.engine.SetDefaultPlaybackRate(self.pace);
                let _ = m.engine.SetPlaybackRate(self.pace);
            }
        }
    }
    fn plays(&self) -> bool {
        self.demo || self.cinema.as_ref().is_some_and(|m| m.plays())
    }
    fn time(&self) -> f64 {
        if self.demo {
            754.
        } else {
            self.cinema.as_ref().map_or(0., |m| m.time())
        }
    }
    fn kept() -> Option<PathBuf> {
        home().map(|h| h.join("play.txt"))
    }
    fn place_of(&self, path: &Path) -> Option<f64> {
        let all = std::fs::read_to_string(Self::kept()?).ok()?;
        let n = number(path);
        all.lines()
            .skip(1)
            .find_map(|l| l.strip_prefix(&n)?.trim().parse().ok())
    }
    /// How loud, and how far one has come in the last films.
    fn remember(&self) {
        if self.demo || self.path.as_os_str().is_empty() {
            return;
        }
        let (Some(to), t) = (Self::kept(), self.time()) else {
            return;
        };
        let old = std::fs::read_to_string(&to).unwrap_or_default();
        let me = number(&self.path);
        let mut out = vec![format!("{:.3}", self.loud)];
        if self.film && t > 60. && t < self.long - 60. {
            out.push(format!("{me} {t:.1}"));
        }
        out.extend(
            old.lines()
                .skip(1)
                .filter(|l| !l.starts_with(&me))
                .take(60)
                .map(String::from),
        );
        let _ = store(&to, out.join("\n").as_bytes());
    }
    fn go(&mut self, by: isize, c: &mut Cue) {
        let n = self.all.len() as isize;
        if n < 2 {
            return;
        }
        self.remember();
        let i = self.all.iter().position(|p| *p == self.path).unwrap_or(0) as isize;
        self.path = self.all[(i + by).rem_euclid(n) as usize].clone();
        c.veil(self.room);
        self.open(c);
    }
    fn toggle(&mut self) {
        if let Some(m) = &self.cinema {
            unsafe {
                let _ = if m.plays() {
                    m.engine.Pause()
                } else {
                    m.engine.Play()
                };
            }
        }
        self.stirred.1 = Instant::now();
    }
    fn jump(&mut self, by: f64) {
        if let Some(m) = &self.cinema {
            m.seek(m.time() + by, false);
        }
        self.stirred.1 = Instant::now();
    }
    fn turn(&mut self, to: f64) {
        (self.loud, self.mute) = (to.clamp(0., 1.), false);
        self.set();
        self.stirred.1 = Instant::now();
    }
    /// The shell and the keys of the keyboard know what plays here.
    fn listen(&mut self, c: &Cue) -> Result<()> {
        let maker = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()?;
        let it: SystemMediaTransportControls = unsafe { maker.GetForWindow(c.window)? };
        it.SetIsPlayEnabled(true)?;
        it.SetIsPauseEnabled(true)?;
        it.SetIsNextEnabled(true)?;
        it.SetIsPreviousEnabled(true)?;
        let (say, hear) = channel();
        let (say, window) = (std::sync::Mutex::new(say), c.window.0);
        it.ButtonPressed(&TypedEventHandler::new(
            move |_, e: &Option<SystemMediaTransportControlsButtonPressedEventArgs>| {
                if let (Some(e), Ok(say)) = (e, say.lock()) {
                    let _ = say.send(e.Button()?);
                    stage::wake(HWND(window));
                }
                Ok(())
            },
        ))?;
        self.keys = Some((it, hear));
        Ok(())
    }
    fn tell(&self, name: bool) {
        let Some((it, _)) = &self.keys else { return };
        let run = || -> windows::core::Result<()> {
            it.SetPlaybackStatus(if self.plays() {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            })?;
            if name {
                let about = it.DisplayUpdater()?;
                about.SetType(MediaPlaybackType::Music)?;
                let stem = self
                    .path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                about.MusicProperties()?.SetTitle(&HSTRING::from(stem))?;
                about.Update()?;
            }
            Ok(())
        };
        let _ = run();
        // A film does not let the screen go dark.
        let on = if self.film {
            ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        } else {
            ES_SYSTEM_REQUIRED
        };
        unsafe {
            SetThreadExecutionState(if self.plays() {
                ES_CONTINUOUS | on
            } else {
                ES_CONTINUOUS
            });
        }
    }
    /// A small window that stays above all others, and back.
    fn shrink(&mut self, c: &mut Cue) {
        let h = c.window;
        if h.0 == 0 {
            return;
        }
        c.full = false;
        unsafe {
            stage::tiny(self.small.is_none());
            if let Some(r) = self.small.take() {
                let _ = SetWindowPos(
                    h,
                    HWND_NOTOPMOST,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE,
                );
            } else {
                use windows::Win32::Graphics::Gdi::*;
                let mut r = RECT::default();
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let _ = GetWindowRect(h, &mut r);
                let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
                let [fw, fh] = self
                    .cinema
                    .as_ref()
                    .and_then(|m| m.size())
                    .unwrap_or([16., 9.]);
                let w = 440. * c.scale;
                let (w, k) = (w as i32, (w * fh / fw) as i32);
                let edge = (18. * c.scale) as i32;
                let _ = SetWindowPos(
                    h,
                    HWND_TOPMOST,
                    info.rcWork.right - w - edge,
                    info.rcWork.bottom - k - edge,
                    w,
                    k,
                    SWP_NOACTIVATE,
                );
                self.small = Some(r);
            }
        }
    }
    fn awake(&self, p: &Pen) -> bool {
        let on = p.hot.is_some_and(|h| (PLAY..=FULL + 1).contains(&h))
            || p.held.is_some_and(|h| h != PAGE);
        let rests = self.stirred.1.elapsed().as_secs_f32() < REST;
        on || self.pulled.is_some() || rests || !self.film || !self.plays()
    }
    fn act(&mut self, id: Id, c: &mut Cue) {
        match id {
            i if (DO..DO + 10).contains(&i) => {
                self.pace = PACES[(i - DO) as usize % PACES.len()];
                self.set();
            }
            110 => files::with_windows(&self.path.clone(), "open", c),
            111 => {
                if let Some(d) = self.path.parent() {
                    files::launch("files", d);
                }
            }
            _ => {}
        }
    }
    fn controls(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        let tight = w < 620.;
        let wide = (w - 32.).min(860.);
        let bar = [(w - wide) * 0.5, h - 92., wide, 76.];
        p.fill(bar, 20., 0.06, if self.film { 0.9 } else { 0.5 });
        p.edge(bar, 20., 0.14);
        p.rim(bar, 20., 0.9);
        p.spot(FULL + 1, bar, Kind::Ground, "");
        c.tips = Some(bar[1] - 34.);
        let t = self.pulled.unwrap_or_else(|| self.time());
        let line = [bar[0] + 70., bar[1] + 8., wide - 140., 20.];
        let part = if self.long > 0. {
            (t / self.long) as f32
        } else {
            0.
        };
        p.slider(TIME, line, part, "Vị trí");
        p.raw(
            &clock(t),
            [bar[0] + 8., bar[1] + 8., 54., 20.],
            Face::Text,
            12.,
            LOUD,
            Side::Right,
        );
        p.raw(
            &clock(self.long),
            [bar[0] + wide - 62., bar[1] + 8., 54., 20.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
        if p.hot == Some(TIME)
            && self.long > 0.
            && let Some(at) = p.hand
        {
            let there = ((at[0] - line[0]) / line[2]).clamp(0., 1.) as f64 * self.long;
            let place = [at[0] - 32., bar[1] - 34., 64., 26.];
            p.fill(place, 9., 0.1, 0.96);
            p.raw(&clock(there), place, Face::Text, 12., LOUD, Side::Middle);
        }
        let y = bar[1] + 33.;
        let mid = w * 0.5;
        let on = self.plays();
        p.button(PREV, [mid - 62., y, 36., 36.], "\u{e892}", "Trước", false);
        p.button(
            PLAY,
            [mid - 20., y - 1., 40., 38.],
            if on { "\u{e769}" } else { "\u{e768}" },
            if on { "Dừng" } else { "Phát" },
            true,
        );
        p.button(NEXT, [mid + 26., y, 36., 36.], "\u{e893}", "Sau", false);
        let glyph = if self.mute || self.loud < 0.01 {
            "\u{e74f}"
        } else {
            "\u{e767}"
        };
        p.button(
            MUTE,
            [bar[0] + 10., y, 36., 36.],
            glyph,
            "Tắt tiếng",
            self.mute,
        );
        if !tight {
            p.slider(
                LOUD_,
                [bar[0] + 52., y + 8., 92., 20.],
                if self.mute { 0. } else { self.loud as f32 },
                "Âm lượng",
            );
        }
        let mut x = bar[0] + wide - 46.;
        let mut put = |p: &mut Pen, id: Id, glyph: &str, name: &str, on: bool| {
            p.button(id, [x, y, 36., 36.], glyph, name, on);
            x -= 40.;
        };
        if self.film {
            put(
                p,
                FULL,
                if c.full { "\u{e73f}" } else { "\u{e740}" },
                "Toàn màn hình",
                false,
            );
            put(
                p,
                SMALL,
                "\u{ee49}",
                "Cửa sổ nhỏ ở trên",
                self.small.is_some(),
            );
        }
        if !self.lines.is_empty() {
            put(p, WORDS, "\u{e7f0}", "Phụ đề", self.words);
        }
        if !tight {
            let at = [x - 14., y, 50., 36.];
            if p.hot == Some(PACE) {
                p.plate(at, 10., 0.09);
            }
            let words = format!("{}×", self.pace).replace('.', ",");
            p.raw(
                &words,
                at,
                Face::Text,
                13.,
                if self.pace == 1. { CALM } else { LOUD },
                Side::Middle,
            );
            p.spot(PACE, at, Kind::Button, "Tốc độ");
        }
    }
}
impl App for Play {
    fn name(&self) -> String {
        let n = self
            .path
            .file_stem()
            .map(|n| crate::words::name(&n.to_string_lossy()));
        n.unwrap_or_else(|| "Phim".into())
    }
    fn film(&self) -> bool {
        self.film
    }
    fn size(&self) -> [i32; 2] {
        if self.film { [1120, 690] } else { [560, 640] }
    }
    fn thick(&self) -> f32 {
        if self.film { 1. } else { 0.7 + self.beat * 1.5 }
    }
    fn body(&self) -> Ground {
        if self.full {
            Ground::Dark
        } else {
            Ground::Smoke { side: 0. }
        }
    }
    fn hole(&self) -> Option<(Area, f32)> {
        let t = self
            .seen
            .filter(|_| self.film && !self.demo)?
            .elapsed()
            .as_secs_f32();
        Some((self.place, t / 0.8))
    }
    fn show(&mut self, dots: &[u32], size: [usize; 2]) -> bool {
        self.cinema.as_mut().is_some_and(|m| m.show(dots, size))
    }
    fn bare(&self) -> bool {
        (self.full || self.small.is_some())
            && self.plays()
            && self.stirred.1.elapsed().as_secs_f32() > REST
    }
    fn start(&mut self, c: &mut Cue) {
        if self.demo {
            self.long = 5520.;
            self.path = if self.film {
                "Núi buổi sớm.mp4"
            } else {
                "Sương trên bến.flac"
            }
            .into();
            self.lines = vec![Line {
                from: 750.,
                to: 760.,
                words: "Trước đó chỉ có tiếng nước.".into(),
            }];
            self.beat = 0.5;
            return;
        }
        let _ = self.listen(c);
        self.art = Some(Art::new(c.window));
        // The layers have to be there even before there is a film.
        self.cinema = Cinema::new(c.window, self.film).ok();
        self.open(c);
    }
    fn under(&mut self, out: &mut [u32], size: [usize; 2], p: &Pen) {
        if self.demo && self.film {
            let [x, y, w, _] = self.place.map(|v| v * p.scale);
            let s = look::sample([1280, 720]);
            let all = [0, 0, size[0] as i32, size[1] as i32];
            s.lay(out, size, all, w / 1280., [x, y]);
        }
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        self.full = c.full;
        let bare = c.full || self.small.is_some();
        self.room = if bare {
            [0., 0., w, h]
        } else {
            [0., HEAD, w, h - HEAD]
        };
        let room = self.room;
        if p.hand != self.stirred.0 {
            self.stirred = (p.hand, Instant::now());
        }
        p.spot(PAGE, room, Kind::Ground, "");
        if !bare {
            p.icon(
                if self.film { "\u{e714}" } else { "\u{e8d6}" },
                [16., 12., 24., 24.],
                16.,
                LOUD,
            );
            let name = self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            p.raw(
                &name,
                [48., 8., (w - 190.).max(60.), 32.],
                Face::Text,
                13.,
                LOUD,
                Side::Left,
            );
        }
        let size = if self.demo {
            Some([16., 9.])
        } else {
            self.cinema.as_ref().and_then(|m| m.size())
        };
        if let Some([fw, fh]) = size.filter(|_| self.film) {
            let k = (room[2] / fw).min(room[3] / fh);
            let (pw, ph) = (fw * k, fh * k);
            self.place = [
                room[0] + (room[2] - pw) * 0.5,
                room[1] + (room[3] - ph) * 0.5,
                pw,
                ph,
            ];
            let place = self.place.map(|v| (v * c.scale).round() as i32);
            if let Some(m) = &mut self.cinema {
                m.lay(place);
            }
        }
        if self.failed || self.path.as_os_str().is_empty() {
            let words = if self.failed {
                "Windows trên máy này chưa phát được loại tệp này"
            } else {
                "Kéo một tệp phim hoặc nhạc vào đây"
            };
            p.icon("\u{e714}", [0., h * 0.34, w, 60.], 40., 0.5);
            p.text(
                words,
                [0., h * 0.34 + 72., w, 28.],
                Face::Text,
                14.,
                CALM,
                Side::Middle,
            );
            return;
        }
        let on = self.plays();
        if !self.film {
            // The cover of the record, if it has one, and what it is called.
            let side = (w - 120.).min(h - 290.).clamp(80., 320.);
            let at = [(w - side) * 0.5, HEAD + 26., side, side];
            p.plate(at, 20., 0.05);
            p.icon("\u{e8d6}", at, side * 0.3, 0.35 + self.beat * 0.5);
            if let Some(art) = &mut self.art
                && let Some(pic) = art.get(&self.path, (side * c.scale) as u32)
            {
                p.image(pic, at, 20., 1.);
            }
            let stem = self
                .path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            p.raw(
                &stem,
                [24., at[1] + side + 20., w - 48., 32.],
                Face::Bold,
                20.,
                LOUD,
                Side::Middle,
            );
            if let Some(i) = self
                .all
                .iter()
                .position(|x| *x == self.path)
                .filter(|_| self.all.len() > 1)
            {
                p.raw(
                    &format!("{} / {}", i + 1, self.all.len()),
                    [24., at[1] + side + 52., w - 48., 22.],
                    Face::Text,
                    12.,
                    CALM,
                    Side::Middle,
                );
            }
            if on && !self.demo {
                let now = self.cinema.as_mut().map_or(0., |m| m.loud());
                self.beat += (now - self.beat) * if now > self.beat { 0.5 } else { 0.12 };
                c.after(Duration::from_millis(33));
            } else if self.beat > 0.01 && !self.demo {
                self.beat *= 0.86;
                c.after(Duration::from_millis(33));
            }
        }
        let awake = self.awake(p);
        let t = self.time();
        if self.words && self.film && !self.lines.is_empty() {
            let line = self.lines.iter().rfind(|l| l.from <= t && t < l.to);
            if let Some(l) = line {
                let size = (self.place[3] * 0.045).clamp(14., 40.);
                let rows = l.words.lines().count() as f32;
                let foot = self.place[1] + self.place[3] - if awake { 110. } else { 24. };
                for (i, s) in l.words.lines().enumerate() {
                    let long = p.width(s, Face::Bold, size) + size;
                    let y = foot - (rows - i as f32) * size * 1.5;
                    p.fill(
                        [(w - long) * 0.5, y, long, size * 1.5],
                        size * 0.35,
                        0.,
                        0.62,
                    );
                    p.raw(
                        s,
                        [0., y, w, size * 1.5],
                        Face::Bold,
                        size,
                        1.,
                        Side::Middle,
                    );
                }
            }
            // Asleep until the next of them comes or goes.
            let next = self
                .lines
                .iter()
                .flat_map(|l| [l.from, l.to])
                .filter(|x| *x > t + 0.005)
                .fold(f64::MAX, f64::min);
            if on && next < f64::MAX && !self.demo {
                c.after(Duration::from_secs_f64(
                    ((next - t) / self.pace).clamp(0.01, 30.) + 0.01,
                ));
            }
        }
        if awake {
            self.controls(p, c);
            if on && !self.demo {
                let left = REST - self.stirred.1.elapsed().as_secs_f32();
                c.after(Duration::from_secs_f32(if left > 0. {
                    left.min(0.5) + 0.01
                } else {
                    0.5
                }));
            }
        }
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        match e {
            Event::Wake => {
                if let Some((all, words)) = self.near.as_ref().and_then(|r| r.try_recv().ok()) {
                    (self.all, self.lines, self.near) = (all, words, None);
                }
                if let Some(a) = &mut self.art {
                    a.collect();
                }
                while let Some(b) = self.keys.as_ref().and_then(|k| k.1.try_recv().ok()) {
                    match b {
                        SystemMediaTransportControlsButton::Play
                        | SystemMediaTransportControlsButton::Pause => {
                            if (b == SystemMediaTransportControlsButton::Play) != self.plays() {
                                self.toggle();
                            }
                        }
                        SystemMediaTransportControlsButton::Next => self.go(1, c),
                        SystemMediaTransportControlsButton::Previous => self.go(-1, c),
                        _ => {}
                    }
                }
                let news = self.cinema.as_ref().map_or(0, |m| m.news());
                if news & cinema::READY != 0
                    && let Some(m) = &mut self.cinema
                {
                    let _ = m.hang();
                    self.long = m.long();
                    if let Some(t) = self.resume.take().filter(|t| *t < self.long - 60.) {
                        m.seek(t, false);
                        c.say(&format!("Xem tiếp từ {}", clock(t)));
                    }
                }
                if news & (cinema::FRAME | cinema::READY) != 0 && self.film && self.seen.is_none() {
                    let there = self.cinema.as_ref().and_then(|m| m.size()).is_some();
                    self.seen = there.then(Instant::now);
                }
                if news & cinema::FAILED != 0 {
                    self.failed = true;
                }
                if news & cinema::ENDED != 0 {
                    // One song after the other. A film ends when it ends.
                    let last = self.all.last() == Some(&self.path);
                    if !self.film && !last {
                        self.go(1, c);
                    }
                }
                if news != 0 {
                    self.tell(false);
                }
            }
            Event::Press {
                id: PAGE, again, ..
            } => {
                if again == 2 && self.film {
                    if self.small.is_some() {
                        self.shrink(c);
                    } else {
                        c.full = !c.full;
                    }
                }
            }
            Event::Press {
                id: id @ (TIME | LOUD_),
                at,
                ..
            }
            | Event::Pull {
                id: id @ (TIME | LOUD_),
                at,
            } => {
                let Some(s) = p.spots.iter().find(|s| s.id == id).map(|s| s.at) else {
                    return true;
                };
                let part = ((at[0] - s[0]) / s[2]).clamp(0., 1.) as f64;
                if id == LOUD_ {
                    self.turn(part);
                } else if self.long > 0. {
                    let to = part * self.long;
                    let far = self
                        .pulled
                        .is_none_or(|p| (p - to).abs() > self.long / 400.);
                    self.pulled = Some(to);
                    if let Some(m) = self.cinema.as_ref().filter(|_| far) {
                        m.seek(to, true);
                    }
                }
            }
            Event::Drop { id: TIME } => {
                if let (Some(t), Some(m)) = (self.pulled.take(), &self.cinema) {
                    m.seek(t, false);
                }
            }
            Event::Click { id, .. } => match id {
                PLAY => self.toggle(),
                PAGE if self.film && self.small.is_none() => {}
                PREV if self.time() > 5. => self.jump(-self.time()),
                PREV => self.go(-1, c),
                NEXT => self.go(1, c),
                MUTE => {
                    self.mute = !self.mute;
                    self.set();
                }
                PACE => {
                    let list = PACES.iter().enumerate().map(|(i, v)| {
                        let mark = if *v == self.pace { "\u{e73e}" } else { "" };
                        item(DO + i as u64, mark, &format!("{v}×").replace('.', ","), "")
                    });
                    c.menu([p.size[0] - 260., p.size[1] - 96.], list.collect());
                }
                WORDS => self.words = !self.words,
                SMALL => self.shrink(c),
                FULL => {
                    if self.small.is_some() {
                        self.shrink(c);
                    }
                    c.full = !c.full;
                }
                _ => return false,
            },
            Event::Right { at, .. } if !self.path.as_os_str().is_empty() => {
                c.menu(
                    at,
                    vec![
                        item(111, "\u{e838}", "Mở chỗ chứa", ""),
                        item(110, "\u{e7ac}", "Mở bằng app mặc định", ""),
                    ],
                );
            }
            Event::Chosen(id) => self.act(id, c),
            Event::Wheel { by, .. } => self.turn(self.loud + by as f64 * 0.05),
            Event::Paths { list, .. } => {
                if let Some(one) = list
                    .into_iter()
                    .find(|p| matches!(kind(&p.to_string_lossy()), Sort::Film | Sort::Sound))
                {
                    if (kind(&one.to_string_lossy()) == Sort::Film) != self.film {
                        files::launch("play", &one);
                        c.shut = true;
                    } else {
                        self.remember();
                        self.path = one;
                        self.open(c);
                    }
                }
            }
            Event::Key(k) => match k.code {
                0x20 | 0x4b => self.toggle(),
                0x25 => self.jump(if k.ctrl { -30. } else { -5. }),
                0x27 => self.jump(if k.ctrl { 30. } else { 5. }),
                0x26 => self.turn(self.loud + 0.05),
                0x28 => self.turn(self.loud - 0.05),
                0x21 => self.go(-1, c),
                0x22 => self.go(1, c),
                0x24 => self.jump(-1e9),
                0x4d => {
                    self.mute = !self.mute;
                    self.set();
                }
                0x46 if self.film => c.full = !c.full,
                0x43 => self.words = !self.words,
                0x54 if self.film => self.shrink(c),
                0x1b if self.small.is_some() => self.shrink(c),
                0xbe | 0xbc if !self.plays() => {
                    // One picture after the other, while it stands.
                    if let Some(m) = &self.cinema {
                        let _ = unsafe { m.engine.FrameStep(k.code == 0xbe) };
                    }
                }
                0xbb | 0xbd => {
                    let i = PACES.iter().position(|p| *p == self.pace).unwrap_or(2) as i32;
                    let i =
                        (i + if k.code == 0xbb { 1 } else { -1 }).clamp(0, PACES.len() as i32 - 1);
                    self.pace = PACES[i as usize];
                    self.set();
                    c.say(&format!("{}×", self.pace).replace('.', ","));
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }
    fn leave(&mut self, _: &mut Cue) -> bool {
        self.remember();
        if let Some(m) = &self.cinema {
            let _ = unsafe { m.engine.Pause() };
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_come_at_their_time() {
        let srt = "1\r\n00:00:01,500 --> 00:00:03,000\r\n<i>Xin chào</i>\r\nbạn\r\n\r\n2\r\n00:01:00,000 --> 00:01:02,250\r\nĐi thôi\r\n";
        let got = lines(srt);
        assert_eq!(got.len(), 2);
        assert_eq!(
            (got[0].from, got[0].to, got[0].words.as_str()),
            (1.5, 3., "Xin chào\nbạn")
        );
        assert_eq!(got[1].from, 60.);
        let vtt = "WEBVTT\n\n00:05.000 --> 00:06.000 line:0\nMột\n\nsai\n";
        assert_eq!(lines(vtt)[0].from, 5.);
        assert_eq!(
            (clock(65.), clock(3723.)),
            ("1:05".into(), "1:02:03".into())
        );
    }
    /// A second of a tone that nobody hears: it is played without being loud.
    #[test]
    fn sound_is_opened_without_a_graphics_driver() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            );
        }
        let n = 8000u32;
        let mut wav = vec![];
        for part in [
            &b"RIFF"[..],
            &(36 + n).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &[1, 0, 1, 0],
            &n.to_le_bytes(),
            &n.to_le_bytes(),
            &[1, 0, 8, 0],
            b"data",
            &n.to_le_bytes(),
        ] {
            wav.extend_from_slice(part);
        }
        wav.extend(std::iter::repeat_n(128u8, n as usize));
        let file = std::env::temp_dir().join(format!("aether-play-{}.wav", std::process::id()));
        std::fs::write(&file, wav).unwrap();
        let mut m = Cinema::new(HWND(0), false).unwrap();
        unsafe { m.engine.SetMuted(true).unwrap() };
        m.open(&file).unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        let mut news = 0;
        while news & (cinema::READY | cinema::FAILED) == 0 && Instant::now() < end {
            news |= m.news();
            std::thread::sleep(Duration::from_millis(10));
        }
        let long = m.long();
        drop(m);
        let _ = std::fs::remove_file(&file);
        assert!(
            news & cinema::FAILED == 0 && (long - 1.).abs() < 0.05,
            "{news} {long}"
        );
    }
}
