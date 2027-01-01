//! Recordings: the whole screen, a window or a part of it, with what the machine plays
//! and what one says. While it runs only a small bar is there, and nobody sees it in
//! the film.
use super::*;
use reel::{News, Reel, Source, Wish};
use std::sync::{atomic::Ordering::Relaxed, mpsc::Receiver};
use windows::Win32::{
    Graphics::{Dwm::*, Gdi::*},
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const KIND: Id = 10;
const TOGGLE: Id = 20;
const GO: Id = 30;
const REST: Id = 31;
const STOP: Id = 32;
const DROP: Id = 33;
const PART: Id = 34;
const DONE: Id = 40;
const BAR: Id = 50;
const SCREEN: Id = 100;
const ROW: Id = 1000;
const LINE: f32 = 42.;
const LOW: f32 = 92.;
/// The bar that stays while it records.
const PILL: [f32; 2] = [326., 58.];
/// Ctrl, Shift and F9 end it from everywhere.
const KEY: i32 = 1;

/// A part of a screen: which one, and where in it.
type Part = (isize, [i32; 4]);
struct Screen {
    id: isize,
    at: RECT,
}
struct Seen {
    id: isize,
    name: String,
    path: PathBuf,
}
enum Now {
    Pick,
    /// Three, two, one.
    Count(Instant, Reel),
    Run(Reel),
    /// The encoder is told to end, and the file is put in order.
    End(Reel),
    Done(PathBuf, f64),
}
pub struct Record {
    now: Now,
    /// Screen, window or part.
    kind: usize,
    screens: Vec<Screen>,
    screen: usize,
    windows: Vec<Seen>,
    window: Option<isize>,
    part: Option<Part>,
    pulling: Option<Receiver<Option<Part>>>,
    /// Sound of the machine, the voice, the hand, and sixty pictures.
    on: [bool; 4],
    list: Scroll,
    space: Area,
    art: Option<Art>,
    before: Option<RECT>,
    /// How loud it was, for the small waves in the bar.
    waves: Vec<f32>,
    rests: bool,
    saved: Option<Receiver<usize>>,
    quits: bool,
    demo: bool,
}
fn folder() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
        let s = raw.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast()));
        let dir = PathBuf::from(s?).join("Aether");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }
}
fn screens() -> Vec<Screen> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<Screen>)).push(Screen { id: m.0, at: *r }) };
        TRUE
    }
    let mut out: Vec<Screen> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&raw mut out as isize));
    }
    out.sort_by_key(|s| (s.at.left, s.at.top));
    out
}
/// Windows that somebody can see and would call a window.
fn windows_now() -> Vec<Seen> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Seen>);
            let style = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
            let mut hidden = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut hidden).cast(), 4);
            if !IsWindowVisible(h).as_bool()
                || hidden != 0
                || IsIconic(h).as_bool()
                || style.contains(WS_EX_TOOLWINDOW)
                || GetWindow(h, GW_OWNER).0 != 0
            {
                return TRUE;
            }
            let mut id = 0;
            GetWindowThreadProcessId(h, Some(&mut id));
            let mut text = [0u16; 256];
            let n = GetWindowTextW(h, &mut text) as usize;
            if n == 0 || id == GetCurrentProcessId() {
                return TRUE;
            }
            out.push(Seen {
                id: h.0,
                name: String::from_utf16_lossy(&text[..n]),
                path: crate::ledger::image(id).unwrap_or_default().into(),
            });
            TRUE
        }
    }
    let mut out: Vec<Seen> = vec![];
    unsafe {
        let _ = EnumWindows(Some(one), LPARAM(&raw mut out as isize));
    }
    out
}
/// Lets one pull a frame over the screen that is under the hand.
fn pull() -> Option<Part> {
    use std::cell::Cell;
    thread_local! {
        /// Where it began, where it is, and whether it is done. In dots of this window.
        static FROM: Cell<Option<[i32; 2]>> = const { Cell::new(None) };
        static TO: Cell<[i32; 2]> = const { Cell::new([0; 2]) };
        static END: Cell<Option<bool>> = const { Cell::new(None) };
    }
    fn area() -> Option<RECT> {
        let ([ax, ay], [bx, by]) = (FROM.get()?, TO.get());
        Some(RECT {
            left: ax.min(bx),
            top: ay.min(by),
            right: ax.max(bx),
            bottom: ay.max(by),
        })
    }
    extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
        let at = [
            (l.0 & 0xffff) as i16 as i32,
            (l.0 >> 16 & 0xffff) as i16 as i32,
        ];
        unsafe {
            match m {
                WM_LBUTTONDOWN => {
                    SetCapture(h);
                    FROM.set(Some(at));
                    TO.set(at);
                }
                WM_MOUSEMOVE if FROM.get().is_some() => {
                    TO.set(at);
                    InvalidateRect(h, None, false);
                }
                WM_LBUTTONUP => {
                    let _ = ReleaseCapture();
                    let good =
                        area().is_some_and(|r| r.right - r.left > 31 && r.bottom - r.top > 31);
                    // A press without a pull is a mistake. One can try again.
                    if good {
                        END.set(Some(true));
                    } else {
                        FROM.set(None);
                        InvalidateRect(h, None, false);
                    }
                }
                WM_KEYDOWN if wp.0 == 0x1b => END.set(Some(false)),
                WM_RBUTTONUP | WM_CLOSE => END.set(Some(false)),
                WM_ACTIVATE if wp.0 & 0xffff == 0 && END.get().is_none() => END.set(Some(false)),
                WM_ERASEBKGND => return LRESULT(1),
                WM_PAINT => {
                    let mut p = PAINTSTRUCT::default();
                    let to = BeginPaint(h, &mut p);
                    let mut all = RECT::default();
                    let _ = GetClientRect(h, &mut all);
                    // Put together beside the screen, so that nothing flickers.
                    let near = CreateCompatibleDC(to);
                    let map = CreateCompatibleBitmap(to, all.right, all.bottom);
                    let old = SelectObject(near, map);
                    let fill = |r: &RECT, c: u32| {
                        let b = CreateSolidBrush(COLORREF(c));
                        FillRect(near, r, b);
                        DeleteObject(b);
                    };
                    fill(&all, 0);
                    if let Some(r) = area() {
                        fill(
                            &RECT {
                                left: r.left - 2,
                                top: r.top - 2,
                                right: r.right + 2,
                                bottom: r.bottom + 2,
                            },
                            0xffffff,
                        );
                        // This colour is a hole.
                        fill(&r, 0x030201);
                    }
                    let _ = BitBlt(to, 0, 0, all.right, all.bottom, near, 0, 0, SRCCOPY);
                    SelectObject(near, old);
                    DeleteObject(map);
                    let _ = DeleteDC(near);
                    EndPaint(h, &p);
                }
                _ => return DefWindowProcW(h, m, wp, l),
            }
        }
        LRESULT(0)
    }
    unsafe {
        let mut hand = POINT::default();
        let _ = GetCursorPos(&mut hand);
        let screen = MonitorFromPoint(hand, MONITOR_DEFAULTTONEAREST);
        let at = screens().into_iter().find(|s| s.id == screen.0)?.at;
        let module: HINSTANCE = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
            .ok()?
            .into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_CROSS).ok()?,
            lpszClassName: w!("AetherPull"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            w!("AetherPull"),
            &HSTRING::from(crate::words::say("Kéo để chọn vùng").as_ref()),
            WS_POPUP,
            at.left,
            at.top,
            at.right - at.left,
            at.bottom - at.top,
            None,
            None,
            module,
            None,
        );
        if h.0 == 0 {
            return None;
        }
        let _ = SetLayeredWindowAttributes(h, COLORREF(0x030201), 130, LWA_ALPHA | LWA_COLORKEY);
        ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let mut m = MSG::default();
        while END.get().is_none() && GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let _ = DestroyWindow(h);
        let r = area().filter(|_| END.get() == Some(true))?;
        Some((
            screen.0,
            [r.left, r.top, r.right - r.left, r.bottom - r.top],
        ))
    }
}
fn time(s: f64) -> String {
    let s = s.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
impl Record {
    pub fn new(demo: bool) -> Self {
        let on = home().and_then(|h| std::fs::read_to_string(h.join("record.txt")).ok());
        let on = on
            .map(|t| t.trim().chars().map(|c| c == '1').collect::<Vec<_>>())
            .and_then(|v| v.try_into().ok());
        Self {
            now: Now::Pick,
            kind: 0,
            screens: vec![],
            screen: 0,
            windows: vec![],
            window: None,
            part: None,
            pulling: None,
            // The microphone is only heard when one has asked for it.
            on: on.filter(|_| !demo).unwrap_or([true, false, true, true]),
            list: Scroll::default(),
            space: [0.; 4],
            art: None,
            before: None,
            waves: vec![],
            rests: false,
            saved: None,
            quits: false,
            demo,
        }
    }
    fn source(&self) -> Option<Source> {
        match self.kind {
            0 => self.screens.get(self.screen).map(|s| Source::Screen(s.id)),
            1 => self.window.map(Source::Window),
            _ => self.part.map(|(m, r)| Source::Part(m, r)),
        }
    }
    /// From the large window to the small bar, and back.
    fn shape(&mut self, small: bool, c: &mut Cue) {
        let h = c.window;
        if h.0 == 0 || small == self.before.is_some() {
            return;
        }
        stage::tiny(small);
        unsafe {
            // The bar itself is not to be seen in the film.
            let _ = SetWindowDisplayAffinity(
                h,
                if small {
                    WDA_EXCLUDEFROMCAPTURE
                } else {
                    WDA_NONE
                },
            );
            if let Some(r) = self.before.take() {
                let _ = UnregisterHotKey(h, KEY);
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
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let _ = RegisterHotKey(
                    h,
                    KEY,
                    MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    VK_F9.0 as u32,
                );
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
                let [w, k] = PILL.map(|n| (n * c.scale) as i32);
                let a = info.rcWork;
                let _ = SetWindowPos(
                    h,
                    HWND_TOPMOST,
                    (a.left + a.right - w) / 2,
                    a.top + (14. * c.scale) as i32,
                    w,
                    k,
                    SWP_NOACTIVATE,
                );
                self.before = Some(r);
            }
        }
    }
    fn begin(&mut self, c: &mut Cue) {
        let Some(source) = self.source() else {
            c.say(if self.kind == 1 {
                "Chọn một cửa sổ trước đã"
            } else {
                "Kéo chọn một vùng trước đã"
            });
            return;
        };
        if self.demo {
            return;
        }
        if let Source::Window(h) = source {
            if !unsafe { IsWindow(HWND(h)) }.as_bool() {
                self.windows = windows_now();
                self.window = None;
                c.say("Cửa sổ này không còn nữa");
                return;
            }
            unsafe {
                let _ = SetForegroundWindow(HWND(h));
            }
        }
        if let Some(h) = home() {
            let _ = store(
                &h.join("record.txt"),
                self.on
                    .map(|b| if b { '1' } else { '0' })
                    .iter()
                    .collect::<String>()
                    .as_bytes(),
            );
        }
        let Some(dir) = folder() else {
            c.say("Không ghi được vào thư mục Video");
            return;
        };
        self.shape(true, c);
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let stem = format!(
            "{} {}-{:02}-{:02} {:02}.{:02}.{:02}",
            crate::words::say("Quay"),
            now.wYear,
            now.wMonth,
            now.wDay,
            now.wHour,
            now.wMinute,
            now.wSecond
        );
        let wish = Wish {
            source,
            rate: if self.on[3] { 60 } else { 30 },
            hand: self.on[2],
            sound: self.on[0],
            voice: self.on[1],
        };
        self.rests = false;
        self.waves.clear();
        // Everything is made ready while it counts, and the first picture is the right one.
        let reel = Reel::start(c.window, wish, zip::free(&dir, &stem, ".mp4"));
        reel.state.rest.store(true, Relaxed);
        self.now = Now::Count(Instant::now(), reel);
        c.after(Duration::from_millis(30));
    }
    fn stop(&mut self, c: &mut Cue) {
        self.now = match std::mem::replace(&mut self.now, Now::Pick) {
            Now::Run(r) => {
                r.state.stop.store(true, Relaxed);
                Now::End(r)
            }
            Now::Count(_, r) => {
                r.state.stop.store(true, Relaxed);
                self.shape(false, c);
                Now::Pick
            }
            other => other,
        };
        c.dirty = true;
    }
    fn pill(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        if matches!(&self.now, Now::Count(since, _) if since.elapsed().as_secs_f32() >= 2.1)
            && let Now::Count(_, reel) = std::mem::replace(&mut self.now, Now::Pick)
        {
            reel.state.rest.store(false, Relaxed);
            self.now = Now::Run(reel);
        }
        match &self.now {
            Now::Count(since, _) => {
                let t = (since.elapsed().as_secs_f32() / 0.7).min(2.99);
                let part = t.fract();
                let a = (part * 5.).min(1.) * (1. - ((part - 0.75) * 4.).clamp(0., 1.));
                p.raw(
                    &(3 - t as u32).to_string(),
                    [0., 0., w, h],
                    Face::Head,
                    26. + 5. * (1. - part),
                    a,
                    Side::Middle,
                );
                p.button(STOP, [w - 48., 11., 36., 36.], "\u{e711}", "Thôi", false);
                c.moving = true;
            }
            Now::Run(r) => {
                let long = r.state.long.load(Relaxed) as f64 / 1e7;
                // A light that breathes says that it runs. When it rests it stands still.
                let beat = if self.rests {
                    0.3
                } else {
                    0.62 + 0.38 * (long as f32 * 3.1).sin()
                };
                p.dot([24., h * 0.5], 9., 1., 0.10 + 0.12 * beat);
                p.dot([24., h * 0.5], 4.5, 1., beat);
                p.raw(
                    &time(long),
                    [42., 0., 76., h],
                    Face::Head,
                    18.,
                    if self.rests { CALM } else { LOUD },
                    Side::Left,
                );
                let (x, wide) = (124., w - 124. - 100.);
                let n = self.waves.len();
                for i in 0..(wide / 4.) as usize {
                    let v = n.checked_sub(i + 1).map_or(0., |k| self.waves[k]);
                    let tall = 2. + v.powf(0.6) * (h - 26.);
                    let fade = 1. - i as f32 * 4. / wide;
                    p.fill(
                        [x + wide - i as f32 * 4., (h - tall) * 0.5, 2., tall],
                        1.,
                        1.,
                        (0.25 + v * 0.7) * (0.25 + 0.75 * fade),
                    );
                }
                p.button(
                    REST,
                    [w - 90., 11., 36., 36.],
                    if self.rests { "\u{e768}" } else { "\u{e769}" },
                    if self.rests {
                        "Quay tiếp"
                    } else {
                        "Tạm dừng"
                    },
                    self.rests,
                );
                p.button(
                    STOP,
                    [w - 48., 11., 36., 36.],
                    "\u{e71a}",
                    "Dừng và lưu (Ctrl Shift F9)",
                    false,
                );
                c.after(Duration::from_millis(66));
            }
            _ => p.text(
                "Đang lưu…",
                [0., 0., w, h],
                Face::Text,
                14.,
                LOUD,
                Side::Middle,
            ),
        }
    }
    fn picks(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        let gap = 10.;
        let wide = (w - 32. - 2. * gap) / 3.;
        for (i, (glyph, name)) in [
            ("\u{e7f4}", "Cả màn hình"),
            ("\u{e737}", "Cửa sổ"),
            ("\u{ef20}", "Một vùng"),
        ]
        .into_iter()
        .enumerate()
        {
            let at = [16. + i as f32 * (wide + gap), HEAD + 8., wide, 96.];
            let id = KIND + i as u64;
            let on = self.kind == i;
            p.plate(
                at,
                14.,
                if on {
                    0.13
                } else if p.hot == Some(id) {
                    0.08
                } else {
                    0.04
                },
            );
            if on {
                p.rim(at, 14., 0.5);
            }
            let a = if on { LOUD } else { 0.7 };
            p.icon(glyph, [at[0], at[1] + 16., at[2], 36.], 26., a);
            p.text(
                name,
                [at[0], at[1] + 60., at[2], 22.],
                Face::Text,
                13.,
                a,
                Side::Middle,
            );
            p.spot(id, at, Kind::Choice(on), name);
        }
        let top = HEAD + 118.;
        self.space = [12., top, w - 18., h - top - LOW - 6.];
        let [sx, sy, sw, sh] = self.space;
        match self.kind {
            0 => {
                // The screens as they stand on the table.
                let all = self.screens.iter().fold(None::<RECT>, |a, s| {
                    let a = a.unwrap_or(s.at);
                    Some(RECT {
                        left: a.left.min(s.at.left),
                        top: a.top.min(s.at.top),
                        right: a.right.max(s.at.right),
                        bottom: a.bottom.max(s.at.bottom),
                    })
                });
                let Some(all) = all else { return };
                let (aw, ah) = ((all.right - all.left) as f32, (all.bottom - all.top) as f32);
                let k = ((sw - 60.) / aw).min((sh - 30.) / ah);
                let from = [sx + (sw - aw * k) * 0.5, sy + (sh - ah * k) * 0.5];
                for (i, s) in self.screens.iter().enumerate() {
                    let (x, y) = (
                        (s.at.left - all.left) as f32 * k,
                        (s.at.top - all.top) as f32 * k,
                    );
                    let at = [
                        from[0] + x + 3.,
                        from[1] + y + 3.,
                        (s.at.right - s.at.left) as f32 * k - 6.,
                        (s.at.bottom - s.at.top) as f32 * k - 6.,
                    ];
                    let id = SCREEN + i as u64;
                    let on = i == self.screen;
                    p.plate(
                        at,
                        14.,
                        if on {
                            0.12
                        } else if p.hot == Some(id) {
                            0.08
                        } else {
                            0.04
                        },
                    );
                    if on {
                        p.rim(at, 14., 0.6);
                    }
                    let words = format!("{} × {}", s.at.right - s.at.left, s.at.bottom - s.at.top);
                    p.raw(
                        &(i + 1).to_string(),
                        [at[0], at[1] + at[3] * 0.5 - 30., at[2], 34.],
                        Face::Head,
                        26.,
                        LOUD,
                        Side::Middle,
                    );
                    p.raw(
                        &words,
                        [at[0], at[1] + at[3] * 0.5 + 6., at[2], 22.],
                        Face::Text,
                        12.,
                        CALM,
                        Side::Middle,
                    );
                    p.spot(
                        id,
                        at,
                        Kind::Choice(on),
                        &format!("{} {}", crate::words::say("Cả màn hình"), i + 1),
                    );
                }
            }
            1 => {
                c.moving |= self
                    .list
                    .step(self.windows.len() as f32 * LINE + 6., sh, c.dt);
                p.spot(3, self.space, Kind::Ground, "");
                p.clip(self.space);
                for n in self.list.rows(LINE, self.windows.len()) {
                    let one = &self.windows[n];
                    let at = [sx, sy + n as f32 * LINE - self.list.at, sw - 10., LINE];
                    let id = ROW + n as u64;
                    let on = self.window == Some(one.id);
                    if on || p.hot == Some(id) {
                        p.plate(
                            [at[0] + 4., at[1] + 1., at[2] - 8., LINE - 2.],
                            10.,
                            if on { 0.14 } else { 0.05 },
                        );
                    }
                    let mut drawn = false;
                    if let Some(pic) = self
                        .art
                        .as_mut()
                        .and_then(|a| a.get(&one.path, (22. * p.scale) as u32))
                    {
                        p.image(pic, [at[0] + 18., at[1] + 10., 22., 22.], 0., 1.);
                        drawn = true;
                    }
                    if !drawn {
                        p.icon("\u{e737}", [at[0] + 18., at[1], 22., LINE], 15., 0.7);
                    }
                    let name = crate::words::name(&one.name);
                    p.raw(
                        &name,
                        [at[0] + 54., at[1], at[2] - 70., LINE],
                        Face::Text,
                        13.,
                        LOUD,
                        Side::Left,
                    );
                    p.spot(id, at, Kind::Choice(on), &name);
                }
                p.unclip();
                self.list.bar(p, BAR, [sx + sw - 10., sy, 10., sh]);
                if self.windows.is_empty() {
                    p.text(
                        "Chưa có cửa sổ nào đang mở",
                        self.space,
                        Face::Text,
                        14.,
                        CALM,
                        Side::Middle,
                    );
                }
            }
            _ => {
                let mid = sy + sh * 0.5;
                let words = match self.part {
                    Some((_, [_, _, w, h])) => format!("{w} × {h}"),
                    None => crate::words::say("Kéo trên màn hình để chọn").into_owned(),
                };
                p.raw(
                    &words,
                    [sx, mid - 44., sw, 32.],
                    if self.part.is_some() {
                        Face::Head
                    } else {
                        Face::Text
                    },
                    if self.part.is_some() { 24. } else { 14. },
                    if self.part.is_some() { LOUD } else { CALM },
                    Side::Middle,
                );
                let words = if self.part.is_some() {
                    "Chọn lại"
                } else {
                    "Chọn vùng"
                };
                let long = p.fits("\u{ef20}", words);
                let at = [sx + (sw - long) * 0.5, mid + 4., long, 34.];
                p.pill(PART, at, "\u{ef20}", words, false);
            }
        }
        self.foot(p);
    }
    fn foot(&mut self, p: &mut Pen) {
        let [w, h] = p.size;
        let at = [16., h - LOW, w - 32., 74.];
        p.plate(at, 20., 0.05);
        for (i, (glyph, name)) in [
            (
                if self.on[0] { "\u{e767}" } else { "\u{e74f}" },
                "Tiếng của máy",
            ),
            (if self.on[1] { "\u{e720}" } else { "\u{f781}" }, "Micro"),
            ("\u{e8b0}", "Con trỏ chuột"),
        ]
        .into_iter()
        .enumerate()
        {
            p.button(
                TOGGLE + i as u64,
                [at[0] + 16. + i as f32 * 48., at[1] + 17., 40., 40.],
                glyph,
                name,
                self.on[i],
            );
        }
        let place = [at[0] + 16. + 3. * 48., at[1] + 17., 52., 40.];
        p.pill(
            TOGGLE + 3,
            place,
            "",
            if self.on[3] { "60" } else { "30" },
            self.on[3],
        );
        // One large round thing to press, as on every camera.
        let mid = [at[0] + at[2] - 46., at[1] + 37.];
        let hot = p.hot == Some(GO);
        p.dot(mid, 27., 1., if hot { 0.22 } else { 0.13 });
        p.dot(mid, if hot { 17. } else { 15. }, 1., 0.96);
        p.spot(
            GO,
            [mid[0] - 28., mid[1] - 28., 56., 56.],
            Kind::Button,
            "Bắt đầu quay",
        );
    }
    fn done(&mut self, p: &mut Pen) {
        let [w, h] = p.size;
        let Now::Done(path, long) = &self.now else {
            return;
        };
        let (path, long) = (path.clone(), *long);
        let room = [16., HEAD + 8., w - 32., h - HEAD - 170.];
        let mut drawn = false;
        if let Some(pic) = self
            .art
            .as_mut()
            .and_then(|a| a.get(&path, (720. * p.scale.min(1.4)) as u32))
        {
            let k = pic.size[0] as f32 / pic.size[1] as f32;
            let (pw, ph) = if k > room[2] / room[3] {
                (room[2], room[2] / k)
            } else {
                (room[3] * k, room[3])
            };
            p.image(
                pic,
                [
                    room[0] + (room[2] - pw) * 0.5,
                    room[1] + (room[3] - ph) * 0.5,
                    pw,
                    ph,
                ],
                14.,
                1.,
            );
            drawn = true;
        }
        if !drawn {
            p.plate(room, 14., 0.05);
            p.icon("\u{e714}", room, 48., 0.6);
        }
        p.spot(DONE, room, Kind::Button, "Xem");
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let y = room[1] + room[3] + 14.;
        p.raw(
            &crate::words::name(&name),
            [20., y, w - 40., 24.],
            Face::Bold,
            14.,
            LOUD,
            Side::Left,
        );
        let size = if self.demo {
            48_300_000
        } else {
            std::fs::metadata(&path).map_or(0, |m| m.len())
        };
        p.raw(
            &format!("{}  ·  {}", time(long), crate::vitals::bytes(size)),
            [20., y + 24., w - 40., 20.],
            Face::Text,
            12.,
            CALM,
            Side::Left,
        );
        let y = h - 62.;
        p.pill(DONE, [16., y, 92., 40.], "\u{e768}", "Xem", true);
        p.button(
            DONE + 1,
            [118., y, 40., 40.],
            "\u{e838}",
            "Mở chỗ chứa",
            false,
        );
        p.button(DONE + 2, [164., y, 40., 40.], "\u{e8c8}", "Chép tệp", false);
        p.button(
            DROP,
            [210., y, 40., 40.],
            "\u{e74d}",
            "Bỏ vào thùng rác",
            false,
        );
        let long = p.fits("\u{e7c8}", "Quay nữa");
        let at = [w - 16. - long, y, long, 40.];
        p.pill(GO + 100, at, "\u{e7c8}", "Quay nữa", false);
    }
}
impl App for Record {
    fn name(&self) -> String {
        "Quay".into()
    }
    fn size(&self) -> [i32; 2] {
        [640, 560]
    }
    fn bare(&self) -> bool {
        matches!(self.now, Now::Count(..) | Now::Run(_) | Now::End(_))
    }
    /// The smoke hears the sound as well.
    fn thick(&self) -> f32 {
        if self.bare() {
            0.9 + self.waves.last().copied().unwrap_or(0.)
        } else {
            1.
        }
    }
    fn start(&mut self, c: &mut Cue) {
        if self.demo {
            demo(self);
            return;
        }
        self.screens = screens();
        self.screen = self
            .screens
            .iter()
            .position(|s| s.at.left == 0 && s.at.top == 0)
            .unwrap_or(0);
        self.art = Some(Art::new(c.window));
        self.saved = Some(aside(c.window, |tell| {
            tell(folder().map_or(0, |d| reel::rescue(&d).len()));
        }));
    }
    fn leave(&mut self, c: &mut Cue) -> bool {
        if matches!(self.now, Now::Run(_) | Now::End(_)) {
            // What has been recorded is saved first.
            self.quits = true;
            self.stop(c);
            return false;
        }
        true
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        if self.bare() {
            return self.pill(p, c);
        }
        p.icon("\u{e7c8}", [16., 12., 24., 24.], 17., LOUD);
        p.text(
            "Quay",
            [48., 12., 120., 24.],
            Face::Bold,
            14.,
            LOUD,
            Side::Left,
        );
        if matches!(self.now, Now::Done(..)) {
            self.done(p);
        } else {
            self.picks(p, c);
        }
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        match e {
            Event::Wake => {
                if let Some(a) = &mut self.art {
                    a.collect();
                }
                if let Some(n) = self.saved.as_ref().and_then(|s| s.try_recv().ok()) {
                    self.saved = None;
                    if n > 0 {
                        c.say("Đã cứu lại bản quay bị ngắt lần trước");
                    }
                }
                if let Some(r) = self.pulling.as_ref().and_then(|s| s.try_recv().ok()) {
                    self.pulling = None;
                    self.part = r.or(self.part);
                    unsafe {
                        ShowWindow(c.window, SW_SHOW);
                        let _ = SetForegroundWindow(c.window);
                    }
                }
                if let Now::Run(r) = &self.now
                    && !self.rests
                    && !self.demo
                {
                    let loud = r
                        .state
                        .loud
                        .iter()
                        .map(|l| l.load(Relaxed))
                        .max()
                        .unwrap_or(0) as f32
                        / 1000.;
                    self.waves.push(loud);
                    if self.waves.len() > 90 {
                        self.waves.remove(0);
                    }
                }
                let news = match &self.now {
                    Now::Run(r) | Now::End(r) | Now::Count(_, r) => r
                        .hear
                        .try_recv()
                        .ok()
                        .map(|n| (n, r.state.long.load(Relaxed) as f64 / 1e7)),
                    _ => None,
                };
                if let Some((News::Done(done), long)) = news {
                    self.shape(false, c);
                    match done {
                        Ok(p) => self.now = Now::Done(p, long),
                        Err(e) => {
                            crate::journal::once(&format!("reel: {e:#}"));
                            self.now = Now::Pick;
                            c.say("Chưa quay được. Windows không đưa hình ra");
                        }
                    }
                    if self.quits {
                        c.shut = true;
                    }
                    c.veil([0., 0., p.size[0], p.size[1]]);
                }
            }
            Event::Press { id: BAR, at, .. } => self.list.pull(at, self.space, true),
            Event::Pull { id: BAR, at } => self.list.pull(at, self.space, false),
            Event::Press { id, again: 2, .. } if id >= ROW => self.begin(c),
            Event::Click { id, .. } => match id {
                i if (KIND..KIND + 3).contains(&i) => {
                    self.kind = (i - KIND) as usize;
                    if self.kind == 1 && !self.demo {
                        self.windows = windows_now();
                    }
                    self.list = Scroll::default();
                    c.veil(self.space);
                }
                i if (TOGGLE..TOGGLE + 4).contains(&i) => self.on[(i - TOGGLE) as usize] ^= true,
                i if (SCREEN..SCREEN + 16).contains(&i) => self.screen = (i - SCREEN) as usize,
                i if i >= ROW => self.window = self.windows.get((i - ROW) as usize).map(|w| w.id),
                PART if self.pulling.is_none() && !self.demo => {
                    unsafe { ShowWindow(c.window, SW_HIDE) };
                    self.pulling = Some(aside(c.window, |tell| {
                        // The window has to be gone before one can see what is behind it.
                        std::thread::sleep(Duration::from_millis(120));
                        tell(pull());
                    }));
                }
                GO => self.begin(c),
                STOP => self.stop(c),
                REST => {
                    if let Now::Run(r) = &self.now {
                        self.rests = !self.rests;
                        r.state.rest.store(self.rests, Relaxed);
                    }
                }
                DONE | 41 | 42 | DROP => {
                    if let Now::Done(path, _) = &self.now
                        && !self.demo
                    {
                        let path = path.clone();
                        match id {
                            DONE => files::launch("play", &path),
                            41 => files::launch("files", path.parent().unwrap_or(&path)),
                            42 => c.say(if crate::haul::offer(c.window, &[path], false).is_ok() {
                                "Đã chép"
                            } else {
                                "Khay nhớ tạm đang bận"
                            }),
                            _ => {
                                crate::haul::give(crate::haul::Job::Bin(vec![path]), c.window);
                                self.now = Now::Pick;
                                c.say("Đã bỏ vào thùng rác");
                            }
                        }
                    }
                }
                130 => {
                    self.now = Now::Pick;
                    if let Some(a) = &mut self.art {
                        a.forget();
                    }
                    c.veil([0., HEAD, p.size[0], p.size[1] - HEAD]);
                }
                _ => return false,
            },
            // The keys that work everywhere.
            Event::Chosen(1) => self.stop(c),
            Event::Wheel { by, .. } => self.list.by(-by * LINE * 2.),
            Event::Key(k) => match k.code {
                0x0d if p.focus.is_none() && matches!(self.now, Now::Pick) => self.begin(c),
                0x1b if matches!(self.now, Now::Count(..)) => self.stop(c),
                0x20 if matches!(self.now, Now::Run(_)) => {
                    return self.on(
                        Event::Click {
                            id: REST,
                            at: [0.; 2],
                            key: k,
                        },
                        p,
                        c,
                    );
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}
fn demo(r: &mut Record) {
    let at = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    r.screens = vec![
        Screen {
            id: 1,
            at: at(0, 0, 2560, 1600),
        },
        Screen {
            id: 2,
            at: at(2560, 180, 4480, 1260),
        },
    ];
    let names = [
        "Kịch bản lần 4.md",
        "Trình duyệt",
        "Dựng phim",
        "Nghe nhạc",
        "Thư mục Phim ngắn",
        "Trò chuyện",
        "Bảng tính lịch quay",
    ];
    r.windows = names
        .iter()
        .enumerate()
        .map(|(i, n)| Seen {
            id: i as isize + 1,
            name: (*n).into(),
            path: PathBuf::new(),
        })
        .collect();
    r.window = Some(3);
    r.part = Some((1, [320, 200, 1280, 720]));
    r.kind = option("--kind").and_then(|k| k.parse().ok()).unwrap_or(0);
    if flag("--run") {
        let state = std::sync::Arc::new(reel::State::default());
        state.long.store(83 * 10_000_000, Relaxed);
        r.now = Now::Run(Reel {
            state,
            hear: std::sync::mpsc::channel().1,
        });
        r.waves = (0..80)
            .map(|i| ((i as f32 * 0.7).sin() * (i as f32 * 0.23).cos()).abs())
            .collect();
    }
    if flag("--done") {
        r.now = Now::Done(r"D:\Video\Aether\Quay 2026-12-31 20.14.09.mp4".into(), 83.);
    }
}
