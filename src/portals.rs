//! Native shell panels. Lifetime is limited to one open panel. Keep the
//! Alt+Tab order fixed until release, including on activation notifications.
use super::*;
use rayon::prelude::*;
#[path = "boards.rs"]
mod boards;
#[path = "filing.rs"]
mod filing;
#[path = "folders.rs"]
mod folders;
#[path = "island.rs"]
pub(super) mod island;
#[path = "keeping.rs"]
mod keeping;
#[path = "menu.rs"]
mod menu;
#[path = "spoken.rs"]
mod spoken;
use crate::actions::ranking::{fold, rank};
use crate::system::{Ask, Secret, System};
use crate::{contrast, reader};
use boards::{Act, Board, Look, Mark};
pub(super) use menu::{Subject, own_art, store_art, store_name};
use windows::{
    Win32::{
        Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES},
        UI::{
            Controls::{IImageList, ILD_TRANSPARENT},
            Shell::*,
        },
    },
    core::{HSTRING, w},
};
pub(super) const START: usize = 17;
const STATUS: usize = 18;
const SWITCH: usize = 19;
pub(super) const TODAY: usize = 20;
/// The same panel, opened on its notifications.
const NEWS: usize = 21;
/// What is left of the limits of the AI tools.
pub(super) const USAGE: usize = 22;
/// How the machine is doing.
pub(super) const VITALS: usize = 23;
/// The drop at the top of the screen.
pub(super) const ISLAND: usize = 24;
pub(super) const FILES: usize = 25;
/// What the right button opens, where it was pressed.
const MENU: usize = 26;
/// The control panel, opened on the looks of the desktop.
pub(super) const LOOKS: usize = 27;
/// The control panel on the first evening.
pub(super) const HELLO: usize = 29;
/// The page for the screens.
const SCREEN: usize = 28;
/// What is kept: words, files, pictures. The files and the pictures of it have numbers
/// of their own.
const KEEP: usize = 34;
pub(super) const HELD: usize = 9;
pub(super) const SHOTS: usize = 12;
/// Places to work in.
const DESKS: usize = 35;
/// These are no panels. The strip takes the keyboard, or whatever is open goes away.
pub(super) const LISTEN: usize = 65;
pub(super) const AWAY: usize = 66;
const CANCEL: u32 = WM_APP + 83;
/// Icons have arrived that the last picture did not have.
const AGAIN: u32 = WM_APP + 84;
/// Room between a panel and the strip it grows out of.
const GAP: f32 = 16.;
fn panel_scale(dpi: u32) -> f32 {
    ((dpi as f32 / 96. * 0.9).clamp(0.94, 2.) * crate::contrast::text()).min(2.6)
}
#[derive(Clone)]
enum Target {
    App(String),
    Pin(usize),
    Task(arrange::Owner),
    /// An icon of the tray.
    Guest(Option<std::sync::Arc<crate::guests::Face>>),
    /// Something to do. It has no picture.
    Deed(Action),
}
#[derive(Clone)]
struct Choice {
    name: String,
    target: Target,
}
impl Choice {
    fn new(name: impl Into<String>, target: Target) -> Self {
        Self {
            name: name.into(),
            target,
        }
    }
}
fn applications(s: &State) -> Vec<Choice> {
    let mut items = vec![];
    for i in 0..s.shelf.paths().count() {
        items.push(Choice::new(s.shelf.name(i), Target::Pin(i)))
    }
    let mut shortcuts = s
        .apps
        .iter()
        .filter_map(|entry| {
            let Action::Open(ref p) = entry.action else {
                return None;
            };
            let priority = s
                .recent
                .iter()
                .position(|a| *a == entry.action)
                .unwrap_or(8);
            Some((priority, Choice::new(&entry.name, Target::App(p.clone()))))
        })
        .collect::<Vec<_>>();
    shortcuts.sort_by_cached_key(|(n, item)| (*n, fold(&item.name)));
    items.extend(shortcuts.into_iter().map(|(_, app)| app));
    items
}
fn tasks(private: bool) -> Vec<Choice> {
    windows_now()
        .into_iter()
        .filter_map(|e| {
            let Action::Window(h) = e.action else {
                return None;
            };
            let o = arrange::Owner::inspect(h)?;
            Some(Choice::new(
                if private { "Cửa sổ".into() } else { e.name },
                Target::Task(o),
            ))
        })
        .collect()
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_GETOBJECT
        && let Some(answer) = reader::object(h, w, l)
    {
        return answer;
    }
    if crate::finger::hear(h, m, w, l, true) {
        return LRESULT(0);
    }
    unsafe {
        if m == WM_ERASEBKGND {
            return LRESULT(1);
        }
        if m == WM_KILLFOCUS || m == WM_CLOSE {
            let _ = PostMessageW(h, CANCEL, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        // A panel that is dissolving no longer catches the pointer.
        if m == WM_NCHITTEST && GetWindowLongPtrW(h, GWLP_USERDATA) != 0 {
            return LRESULT(HTTRANSPARENT as isize);
        }
        DefWindowProcW(h, m, w, l)
    }
}
pub(super) fn package_art(path: &std::path::Path, size: i32) -> Result<Layer> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(
            &HSTRING::from(path.as_os_str()),
            None,
            windows::Win32::Foundation::GENERIC_READ,
            WICDecodeMetadataCacheOnLoad,
        )?;
        let image = decoder.GetFrame(0)?;
        scaled_art(&factory, &image.cast()?, size)
    }
}
fn scaled_art(factory: &IWICImagingFactory, raw: &IWICBitmapSource, size: i32) -> Result<Layer> {
    ensure!((1..=256).contains(&size), "icon size");
    unsafe {
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, raw)?;
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(
            &source,
            size as u32,
            size as u32,
            WICBitmapInterpolationModeHighQualityCubic,
        )?;
        let mut layer = Layer::new(size, size)?;
        let pixels = layer.output();
        scaler.CopyPixels(
            std::ptr::null(),
            size as u32 * 4,
            std::slice::from_raw_parts_mut(
                pixels.as_mut_ptr().cast(),
                std::mem::size_of_val(pixels),
            ),
        )?;
        Ok(layer)
    }
}

pub(super) struct Icon(HICON, std::cell::RefCell<Option<(i32, Layer)>>);
impl Icon {
    fn new(h: HICON) -> Self {
        Self(h, Default::default())
    }
    // Bound the cache to one target size per visible icon, even during magnification.
    pub(super) fn resample(&self, size: i32) -> Result<Layer> {
        ensure!((1..=256).contains(&size), "icon size");
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let raw = factory.CreateBitmapFromHICON(self.0)?;
            scaled_art(&factory, &raw.cast()?, size)
        }
    }
    /// Its pixels, for smoke that carries it.
    pub(super) fn face(&self, size: i32) -> Option<ghosts::Face> {
        let mut layer = self.resample(size).ok()?;
        Some((layer.output().to_vec(), (size as u32, size as u32)))
    }
    pub(super) fn draw(&self, dc: HDC, x: i32, y: i32, size: i32) {
        unsafe {
            if !RectVisible(
                dc,
                &RECT {
                    left: x,
                    top: y,
                    right: x + size,
                    bottom: y + size,
                },
            )
            .as_bool()
            {
                return;
            }
            let mut cache = self.1.borrow_mut();
            if cache.as_ref().is_none_or(|(n, _)| *n != size) {
                *cache = self.resample(size).ok().map(|layer| (size, layer));
            }
            if let Some((_, img)) = &*cache
                && GdiAlphaBlend(
                    dc,
                    x,
                    y,
                    size,
                    size,
                    img.dc,
                    0,
                    0,
                    size,
                    size,
                    BLENDFUNCTION {
                        BlendOp: 0,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: 1,
                    },
                )
                .as_bool()
            {
                return;
            }
            let _ = DrawIconEx(dc, x, y, self.0, size, size, 0, None, DI_NORMAL);
        }
    }
}
pub(super) fn file_icon(path: &std::path::Path) -> Option<Icon> {
    let path = path.to_str()?;
    if !path.is_empty() && std::path::Path::new(path).is_file() {
        let mut h = HICON::default();
        if unsafe { SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut h), None, 80) }.is_ok()
            && h.0 != 0
        {
            return Some(Icon::new(h));
        }
    }
    None
}
pub(super) fn task_icon(owner: arrange::Owner) -> Option<Icon> {
    icon(&Target::Task(owner))
}
pub(super) fn app_icon(path: String) -> Option<Icon> {
    icon(&Target::App(path))
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}
fn icon(target: &Target) -> Option<Icon> {
    unsafe {
        match target {
            Target::App(path) if crate::suite::which(path).is_some() => {
                return crate::suite::icon(crate::suite::which(path)?, 96).map(Icon::new);
            }
            Target::App(path) => {
                // The shell finds nothing behind a path with forward slashes.
                let path = &path.replace('/', "\\");
                let mut info = SHFILEINFOW::default();
                // The 48 pixel list of the system, sharp enough for a panel.
                if SHGetFileInfoW(
                    &HSTRING::from(path),
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&mut info),
                    size_of::<SHFILEINFOW>() as u32,
                    SHGFI_SYSICONINDEX,
                ) != 0
                    && let Ok(list) = SHGetImageList::<IImageList>(SHIL_EXTRALARGE as i32)
                    && let Ok(h) = list.GetIcon(info.iIcon, ILD_TRANSPARENT.0)
                    && h.0 != 0
                {
                    return Some(Icon::new(h));
                }
                if SHGetFileInfoW(
                    &HSTRING::from(path),
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&mut info),
                    size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON | SHGFI_LARGEICON,
                ) != 0
                    && info.hIcon.0 != 0
                {
                    return Some(Icon::new(info.hIcon));
                }
                // It is gone, or out of reach. Its kind is known all the same.
                if SHGetFileInfoW(
                    &HSTRING::from(path),
                    FILE_ATTRIBUTE_NORMAL,
                    Some(&mut info),
                    size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
                ) != 0
                    && info.hIcon.0 != 0
                {
                    return Some(Icon::new(info.hIcon));
                }
            }
            Target::Task(owner) if owner.current() => {
                if let Some(i) = crate::suite::of(owner.hwnd) {
                    return crate::suite::icon(i, 96).map(Icon::new);
                }
                let mut handle = 0;
                let _ = SendMessageTimeoutW(
                    owner.hwnd,
                    WM_GETICON,
                    WPARAM(ICON_BIG as usize),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG | SMTO_BLOCK,
                    18,
                    Some(&mut handle),
                );
                if handle == 0 {
                    handle = GetClassLongPtrW(owner.hwnd, GCLP_HICON)
                }
                if handle != 0 {
                    return CopyIcon(HICON(handle as isize)).ok().map(Icon::new);
                }
                // Some windows have none of their own. Then it is the program's.
                return icon(&Target::App(crate::ledger::image(owner.pid)?));
            }
            Target::Guest(Some(face)) => return face.copy().map(Icon::new),
            _ => {}
        }
        None
    }
}
/// The picture of a program, from its file or from the Store.
fn art(target: &Target, size: i32) -> Option<Layer> {
    let own = match target {
        Target::App(path) => crate::suite::which(path),
        Target::Task(owner) if owner.current() => crate::suite::of(owner.hwnd),
        _ => None,
    };
    if let Some(i) = own {
        return own_art(i, size).ok();
    }
    match target {
        Target::App(path) if path.starts_with(crate::actions::STORE) => store_art(path, size).ok(),
        _ => icon(target)?.resample(size).ok(),
    }
}
/// Where and how a panel opens.
#[derive(Default)]
struct Wish {
    /// Alt+Tab: it follows the keys, without the keyboard being given to it.
    automatic: bool,
    reverse: bool,
    tab: Option<u8>,
    sub: u8,
    /// What the menu is about, the place of the hand, and whether that is a
    /// thing of the strip, above which the menu then stands.
    subject: Option<(Subject, POINT, bool)>,
}
/// Number, size and premultiplied colours of one picture.
type Parcel = (usize, i32, Vec<u32>);
const OVER: BLENDFUNCTION = BLENDFUNCTION {
    BlendOp: 0,
    BlendFlags: 0,
    SourceConstantAlpha: 255,
    AlphaFormat: 1,
};
struct Panel {
    // Made of the desktop's smoke, with this much loose vapour on each side.
    mist: Option<i32>,
    front: HWND,
    thumbs: Vec<Thumbnail>,
    window: Window,
    kind: usize,
    source: Vec<Choice>,
    visible: Vec<usize>,
    query: String,
    index: usize,
    press: Option<usize>,
    /// The panel itself in the hand, on its way back into the strip.
    sink: Option<surface::Pull>,
    /// The slider in the hand, and its value.
    scrub: Option<(Act, u8)>,
    /// What Windows lets one change. Only while the control panel is open.
    system: Option<System>,
    voices: controls::Controls,
    heard: Instant,
    monitor: Option<crate::vitals::Monitor>,
    /// A network and its password, while it is being typed.
    secret: Option<(String, Secret)>,
    folder: folders::Browser,
    filing: filing::Filing,
    holding: keeping::Holding,
    /// The smoke behind a window that cannot hold smoke itself.
    veil: Option<Backing>,
    /// The body stands here instead of filling the window.
    body: Option<[i32; 4]>,
    scale: f32,
    bar: HWND,
    automatic: bool,
    last: Instant,
    private: bool,
    loaded: bool,
    look: Look,
    board: Board,
    /// What the window shows now.
    drawn: Option<Board>,
    /// The spot under the hand or the keyboard.
    focus: Option<usize>,
    /// Pictures by number in `source`. None while one is on its way, or missing.
    /// Every program twice, in silver and in colour.
    art: std::collections::HashMap<usize, Option<[Layer; 2]>>,
    parcels: Vec<std::sync::mpsc::Receiver<Parcel>>,
    /// Small pictures of the scenes, by number and size.
    views: std::collections::HashMap<(u8, [usize; 2]), Vec<u8>>,
    /// Programs of the dock, by number.
    pins: Vec<String>,
    /// What the menu, or the page about one thing, is about.
    subject: Option<Subject>,
    /// The strip goes to another screen, and this panel after it.
    again: bool,
    /// Which state of the tray is shown, and the icon that was pressed last.
    seated: u32,
    tapped: Option<(u64, Instant)>,
    /// Tells a screen reader what is on the panel, when something of it has changed.
    reader: Option<reader::Reader>,
    unsaid: std::cell::Cell<bool>,
}
impl Panel {
    /// A panel with nothing in it yet.
    fn blank(window: Window, kind: usize, bar: HWND, scale: f32, mist: Option<i32>) -> Self {
        let now = Instant::now();
        Self {
            mist,
            front: HWND(0),
            thumbs: vec![],
            window,
            kind,
            source: vec![],
            visible: vec![],
            query: String::new(),
            index: 0,
            press: None,
            sink: None,
            scrub: None,
            system: None,
            voices: Default::default(),
            heard: now,
            monitor: None,
            secret: None,
            folder: Default::default(),
            filing: Default::default(),
            holding: Default::default(),
            veil: None,
            body: None,
            scale,
            bar,
            automatic: false,
            last: now,
            private: false,
            loaded: true,
            look: Look::default(),
            board: Board::default(),
            drawn: None,
            focus: None,
            art: Default::default(),
            parcels: vec![],
            views: Default::default(),
            pins: vec![],
            subject: None,
            again: false,
            seated: 0,
            tapped: None,
            reader: None,
            unsaid: Default::default(),
        }
    }
    fn size(&self) -> [i32; 2] {
        self.board.size
    }
    fn open(
        kind: usize,
        bar: HWND,
        s: &mut State,
        wish: Wish,
        desk: Option<&surface::Desktop>,
    ) -> Result<Self> {
        let Wish {
            automatic,
            reverse,
            tab,
            sub,
            subject,
        } = wish;
        unsafe {
            let front = GetForegroundWindow();
            let source = match kind {
                START => {
                    s.find_apps();
                    s.refresh_windows();
                    applications(s)
                }
                STATUS | USAGE | VITALS | FILES | MENU | KEEP | DESKS => vec![],
                _ => tasks(s.share),
            };
            let class = w!("AetherPortal");
            let module = GetModuleHandleW(None)?;
            RegisterClassW(&WNDCLASSW {
                hInstance: module.into(),
                lpfnWndProc: Some(proc),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            let home =
                MonitorFromWindow(desk.map_or(bar, |d| d.window()), MONITOR_DEFAULTTOPRIMARY);
            let place = match &subject {
                Some((_, at, false)) => MonitorFromPoint(*at, MONITOR_DEFAULTTONEAREST),
                _ if automatic => MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY),
                _ => home,
            };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(place, &mut info).ok()?;
            let r = info.rcWork;
            let mut dpi = 0;
            let mut dpi_y = 0;
            if GetDpiForMonitor(place, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).is_err() {
                dpi = GetDpiForWindow(bar);
            }
            let mut look = Look {
                scene: surface::scene(),
                level: s.level,
                bridge: desk.is_some_and(|d| d.can_show_tray()),
                hosts: crate::guests::here(),
                tab: tab.unwrap_or_else(|| s.first_tab(kind)),
                sub,
                loading: !s.indexed,
                about: subject.as_ref().map(|(it, ..)| menu::about(it, s)),
                ..Default::default()
            };
            describe(&mut look, &source, kind, s);
            let system = (kind == STATUS).then(System::start);
            if let Some(system) = &system {
                look.machine = system.now();
                if sub > 0 {
                    system.ask(Ask::Look(sub));
                }
            }
            look.style = surface::style();
            let window = desk.map_or(HWND(0), |d| d.window());
            let monitor = (kind == VITALS).then(|| crate::vitals::Monitor::start(window));
            if kind == SWITCH {
                let first = source.iter().take(boards::TILES);
                let pages = source.len().div_ceil(boards::TILES).max(1);
                look.windows = (
                    first.map(|c| (c.name.clone(), true)).collect(),
                    0,
                    [0, pages],
                );
            }
            let board = compose(kind, &look, s);
            let [wide, high] = board.size;
            let anchor = surface::anchor(kind).filter(|_| desk.is_some() && place == home);
            let dip = dpi as f32 / 96.;
            // The strip is part of the desktop, below it there is nothing to hide.
            let floor = anchor.map_or(r.bottom - (12. * dip) as i32, |(_, top)| {
                top - (GAP * dip).round() as i32
            });
            let scale = panel_scale(dpi)
                .min((r.right - r.left - 20) as f32 / wide as f32)
                .min((floor - r.top - 12) as f32 / high as f32)
                .max(0.5);
            let w = (wide as f32 * scale).round() as i32;
            let h = (high as f32 * scale).round() as i32;
            let margin = (20. * dip).round() as i32;
            let title = match kind {
                START => w!("Aether Start"),
                STATUS => w!("Aether Tray"),
                TODAY => w!("Aether Today"),
                USAGE => w!("Aether Usage"),
                VITALS => w!("Aether Vitals"),
                FILES => w!("Aether Files"),
                KEEP => w!("Aether Keep"),
                DESKS => w!("Aether Desks"),
                MENU => w!("Aether Menu"),
                _ => w!("Aether Switch"),
            };
            let aside = |left: i32| {
                let least = r.left + margin;
                left.clamp(least, (r.right - margin - w).max(least))
            };
            let (x, y) = match &subject {
                // Beside the hand, and never on the strip.
                Some((_, at, false)) => {
                    let gap = (3. * dip).round() as i32;
                    let left = if at.x + gap + w > r.right - margin {
                        at.x - gap - w
                    } else {
                        at.x + gap
                    };
                    let top = (at.y + gap).min(floor - h).max(r.top + margin);
                    (aside(left), top)
                }
                Some((_, at, true)) => (aside(at.x - w / 2), floor - h),
                None if kind == SWITCH => ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2),
                // Right above the pill that opened it, inside the screen.
                None => {
                    let middle = anchor.map_or((r.left + r.right) / 2, |(x, _)| x);
                    (aside(middle - w / 2), floor - h)
                }
            };
            // The switcher holds live thumbnails, which need a surface of their own.
            let mist = desk
                .filter(|_| kind != SWITCH)
                .and_then(|_| surface::margin());
            let m = mist.unwrap_or(0);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | if mist.is_some() {
                        WS_EX_NOREDIRECTIONBITMAP
                    } else if kind != SWITCH {
                        WS_EX_LAYERED
                    } else {
                        WINDOW_EX_STYLE(0)
                    }
                    | if automatic {
                        WS_EX_NOACTIVATE
                    } else {
                        WINDOW_EX_STYLE(0)
                    },
                class,
                title,
                WS_POPUP,
                x - m,
                y - m,
                w + 2 * m,
                h + 2 * m,
                None,
                None,
                module,
                None,
            );
            ensure!(hwnd.0 != 0, "Aether panel");
            if kind == SWITCH {
                let preference = DWMWCP_ROUND;
                if DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    std::ptr::from_ref(&preference).cast(),
                    size_of_val(&preference) as u32,
                )
                .is_err()
                {
                    let region = CreateRoundRectRgn(
                        0,
                        0,
                        w + 1,
                        h + 1,
                        (44. * scale) as i32,
                        (44. * scale) as i32,
                    );
                    if SetWindowRgn(hwnd, region, false) == 0 {
                        let _ = DeleteObject(region);
                    }
                }
            }
            let mut result = Self::blank(Window(hwnd), kind, bar, scale, mist);
            result.front = front;
            result.source = source;
            result.system = system;
            result.monitor = monitor;
            result.automatic = automatic;
            result.private = s.share;
            result.loaded = s.indexed;
            result.look = look;
            result.board = board;
            result.pins = s.shelf.faces().collect();
            result.subject = subject.map(|(it, ..)| it);
            result.reader = Some(reader::Reader::new(hwnd, result.called()));
            if kind == FILES {
                result.folder = folders::Browser::start();
                let dir = result.folder.dir.clone();
                result.folder.visit(dir, hwnd);
            }
            result.holding.own = result.source.len();
            result.renew(s);
            if kind == KEEP {
                DragAcceptFiles(hwnd, true);
            }
            if kind == SWITCH
                && let Some(d) = desk
            {
                let body = RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                };
                result.veil = Backing::open(hwnd, body, scale, d).ok();
                if result.veil.is_some() {
                    // An empty region blurs nothing, and lets the alpha count.
                    let none = CreateRectRgn(0, 0, -1, -1);
                    let clear = DWM_BLURBEHIND {
                        dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                        fEnable: TRUE,
                        hRgnBlur: none,
                        ..Default::default()
                    };
                    if DwmEnableBlurBehindWindow(hwnd, &clear).is_err() {
                        result.veil = None;
                    }
                    let _ = DeleteObject(none);
                }
            }
            result.rebuild(s);
            if let Some(d) = desk.filter(|_| mist.is_some()) {
                surface::attach(hwnd, d.window())?;
            }
            if automatic {
                SetTimer(hwnd, 1, 1000, None);
            }
            if automatic && !result.visible.is_empty() {
                if let Some(i) = result
                    .source
                    .iter()
                    .position(|e| matches!(e.target,Target::Task(o) if o.hwnd==front))
                {
                    result.index = i;
                    result.step(if reverse { -1 } else { 1 });
                } else if reverse {
                    result.index = result.visible.len() - 1;
                }
            }
            let _ = ShowWindow(
                hwnd,
                if automatic {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_SHOW
                },
            );
            if !automatic {
                let _ = SetForegroundWindow(hwnd);
            }
            result.dirty();
            Ok(result)
        }
    }
    /// Calls it back while it is still dispersing. False when it no longer fits.
    fn revive(&mut self, s: &mut State, tab: Option<u8>) -> bool {
        if self.mist.is_none() || self.private != s.share || !surface::attached(self.window.0) {
            return false;
        }
        let size = self.size();
        self.look.tab = tab.unwrap_or_else(|| s.first_tab(self.kind));
        (self.look.sub, self.look.week, self.look.page) = (0, 0, 0);
        (self.look.about, self.subject) = (None, None);
        self.query.clear();
        (self.secret, self.scrub, self.press, self.focus) = (None, None, None, None);
        self.renew(s);
        let old = self.board.clone();
        self.rebuild(s);
        if self.size() != size {
            // It goes on dissolving as it was.
            self.board = old;
            return false;
        }
        unsafe {
            self.front = GetForegroundWindow();
            SetWindowLongPtrW(self.window.0, GWLP_USERDATA, 0);
            let _ = ShowWindow(self.window.0, SW_SHOW);
            let _ = SetForegroundWindow(self.window.0);
        }
        self.dirty();
        true
    }
    fn pulse(&self, desktop: Option<&surface::Desktop>) {
        let (Some(d), Some(spot)) = (desktop, self.spot()) else {
            return;
        };
        let m = self.mist.unwrap_or(0);
        let at = |v: i32| (v as f32 * self.scale) as i32 + m;
        let mut pt = POINT {
            x: at(spot.at[0] + spot.at[2] / 2),
            y: at(spot.at[1] + spot.at[3] / 2),
        };
        unsafe {
            if ClientToScreen(self.window.0, &mut pt).as_bool() {
                d.pulse(pt)
            }
        }
    }
    fn spot(&self) -> Option<&boards::Spot> {
        self.board.spots.get(self.focus?)
    }
    /// Reads the state again. True when the picture is no longer the same.
    fn rebuild(&mut self, s: &State) -> bool {
        if self.kind == SWITCH {
            return false;
        }
        let held = |act| self.scrub.filter(|(a, _)| *a == act).map(|(_, n)| n);
        self.look.level = held(Act::Level).or(s.level);
        self.look.song = held(Act::Song).filter(|n| *n <= 100);
        self.look.style = surface::style();
        if self.kind == STATUS {
            self.look.screens = surface::screens();
            self.look.trial = crate::system::trial();
        }
        if let Some(m) = &self.monitor {
            self.look.vitals = m.now();
            (self.look.light, self.look.eased) = (s.light(), s.eased());
            self.look.blown = s.away();
        }
        if let Some(system) = &self.system {
            self.look.machine = system.now();
            if self.look.machine.light.is_some() {
                self.look.machine.light = held(Act::Light).or(self.look.machine.light);
            }
            self.look.secret = self.secret.as_ref().map(|(n, s)| (n.clone(), s.len()));
            let voice = |(i, v): (usize, &controls::SessionLevel)| {
                let level = held(Act::Voice(i as u8)).unwrap_or(v.level);
                (v.name.clone(), level, v.muted)
            };
            self.look.voices = self.voices.sessions.iter().enumerate().map(voice).collect();
        }
        self.look.scene = surface::scene();
        self.look.loading = !self.loaded;
        self.look.query.clone_from(&self.query);
        if self.kind == START {
            let pin = |&&i: &&usize| matches!(self.source[i].target, Target::Pin(_));
            self.look.pins = if self.query.is_empty() {
                self.visible.iter().filter(pin).count()
            } else {
                0
            };
            self.look.finds.clone_from(&self.holding.finds);
            let apps = self.visible.len() - self.holding.finds.len();
            let name = |&i: &usize| self.source[i].name.clone();
            self.look.apps = self.visible[..apps].iter().map(name).collect();
            self.look.answer = answer(&self.query).map(|(g, title, note, _)| (g, title, note));
        }
        if matches!(self.kind, START | KEEP | DESKS) {
            self.look.lit = self.spot().and_then(|s| match s.act {
                Act::App(i) | Act::Mark(i) => Some(i),
                _ => None,
            });
        }
        if self.kind == FILES {
            self.look.files = self.files(s);
        }
        let guests = &self.look.guests;
        let hint = match self.at(self.focus) {
            Some(Act::Guest(n)) => guests
                .iter()
                .find(|g| g.0 == n)
                .map_or(String::new(), |g| crate::words::name(&g.1)),
            act => act.map_or("", |a| boards::caption(a, s)).to_owned(),
        };
        self.look.hint = hint;
        describe(&mut self.look, &self.source, self.kind, s);
        let fresh = compose(self.kind, &self.look, s);
        let changed = fresh != self.board;
        if self.focus.is_some_and(|i| i >= fresh.spots.len()) {
            self.focus = None;
        }
        self.board = fresh;
        changed
    }
    // The body of the panel and the denser spot under the selection, relative
    // to a window whose corner lies at `at` on the desktop.
    fn plates(&self, at: [f32; 2], shown: bool) -> [material::Plate; 2] {
        let k = self.scale;
        let m = self.mist.unwrap_or(0) as f32;
        let at = [at[0] + m, at[1] + m];
        let area = |l: i32, t: i32, r: i32, b: i32| {
            [
                at[0] + l as f32 * k,
                at[1] + t as f32 * k,
                at[0] + r as f32 * k,
                at[1] + b as f32 * k,
            ]
        };
        let [w, h] = self.size();
        let spot = self.spot();
        let [x, y, dx, dy] = spot.map_or([0; 4], |s| s.at);
        // A button gives way a little under the finger.
        let give = 2 * i32::from(self.press.is_some() && self.press == self.focus);
        let [l, t, r, b] = self.body.unwrap_or([0, 0, w, h]);
        [
            material::Plate {
                area: area(l, t, r, b),
                radius: surface::CURVE.min((b - t) as f32 / 2.) * k,
                density: 0.78,
                shown,
                morph: self.body.is_some(),
                ..Default::default()
            },
            material::Plate {
                area: area(x + give, y + give, x + dx - give, y + dy - give),
                radius: spot.map_or(14., |s| s.radius as f32) * k,
                density: 0.92,
                shown: shown && spot.is_some(),
                hot: true,
                morph: true,
                airy: false,
                pulled: None,
            },
        ]
    }
    /// What the window is called now.
    fn called(&self) -> &str {
        let about = self.look.about.as_ref().map(|a| &*a.title);
        let about = about.filter(|t| !t.is_empty());
        about.unwrap_or_else(|| spoken::title(self.kind, &self.look))
    }
    /// The parts of the board that is shown, and the one the keys are on.
    fn parts(&self, s: &State) -> (Vec<(reader::Part, Option<usize>)>, Option<u64>) {
        let mut parts = spoken::parts(&self.board, self.kind, &self.look, s);
        let m = self.mist.unwrap_or(0);
        for (part, _) in &mut parts {
            let [x, y, w, h] = part.at.map(|v| (v as f32 * self.scale).round() as i32);
            part.at = [x + m, y + m, w, h];
        }
        let on = match self.kind {
            SWITCH => Some(self.index % boards::TILES),
            _ => self.focus,
        };
        // Who types does not leave the field, whatever the smoke shows.
        let field = parts.iter().find(|p| p.0.key == reader::key(spoken::FIELD));
        let field = field.filter(|_| on.is_none() || self.writes() || self.secret.is_some());
        let part = field.or_else(|| parts.iter().find(|p| on.is_some() && p.1 == on));
        let key = part.map(|p| p.0.key);
        (parts, key)
    }
    fn speak(&self, s: &State) {
        if let Some(r) = self.reader.as_ref().filter(|r| r.heard())
            && self.unsaid.take()
        {
            let (parts, on) = self.parts(s);
            r.tell(self.called(), parts.into_iter().map(|p| p.0).collect(), on);
        }
    }
    /// Writes into the field of the panel, in place of what is there.
    fn write_in(&mut self, words: &str, s: &mut State) {
        if let Some((_, secret)) = &mut self.secret {
            while secret.len() > 0 {
                secret.pop();
            }
            for ch in words.chars().filter(|c| (' '..='~').contains(c)) {
                secret.push(ch);
            }
        } else if self.naming() {
            self.name_whole(words);
        } else if self.writes() {
            self.rename(words);
        } else {
            let words = words.chars().filter(|c| !c.is_control());
            self.query = words.take(64).collect();
            return self.search(s);
        }
        self.rebuild(s);
        self.dirty();
    }
    /// How far the hand has pushed it down, once it does.
    fn sunk(&mut self, y: i32) -> Option<f32> {
        let scale = self.scale;
        self.sink.as_mut()?.at(-y as f32, Instant::now(), scale)
    }
    fn mould(&self, shown: bool) -> bool {
        self.unsaid.set(true);
        if let Some(veil) = &self.veil {
            let spot = || self.tile(self.index % boards::TILES);
            return veil.mould(shown, (!self.visible.is_empty()).then(spot));
        }
        if self.mist.is_none() {
            return true;
        }
        let Some(at) = surface::corner(self.window.0) else {
            return false;
        };
        let [body, spot] = self.plates(at, shown);
        surface::shape(self.window.0, body, spot)
    }
    fn dirty(&self) {
        self.mould(true);
        unsafe {
            let _ = InvalidateRect(self.window.0, None, false);
        }
    }
    fn filter(&mut self) {
        let (words, list) = match self.kind {
            START => (programs(&self.query), &self.source[..self.holding.own]),
            _ => (Some(&*self.query), &self.source[..]),
        };
        let q = words.map(fold).unwrap_or_default();
        let mut hits = list
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if self.query.is_empty() {
                    Some((0, i))
                } else if q.is_empty() {
                    None
                } else {
                    // The apps of Aether are found by what they are for as well.
                    let purpose = match &e.target {
                        Target::App(face) => crate::suite::words(face),
                        _ => None,
                    };
                    let meant = purpose.and_then(|w| rank(&q, w)).map(|n| n + 2);
                    let named = rank(&q, &fold(&e.name));
                    named.into_iter().chain(meant).min().map(|n| (n, i))
                }
            })
            .collect::<Vec<_>>();
        hits.sort_unstable();
        self.visible = hits.into_iter().map(|(_, i)| i).collect();
        self.index = 0;
        self.thumbs.clear();
        self.press = None;
    }
    fn step(&mut self, d: isize) {
        if !self.visible.is_empty() {
            let i = (self.index as isize + d).rem_euclid(self.visible.len() as isize) as usize;
            self.goto(i);
        }
        self.last = Instant::now();
        self.dirty();
    }
    fn page(&mut self, d: isize) {
        let size = boards::TILES;
        let pages = self.visible.len().div_ceil(size);
        if pages > 1 {
            let next =
                (self.index as isize / size as isize + d).rem_euclid(pages as isize) as usize;
            self.goto(next * size);
            self.dirty()
        }
    }
    fn goto(&mut self, i: usize) {
        if i / boards::TILES != self.index / boards::TILES {
            self.thumbs.clear();
        }
        self.index = i;
    }
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let hit = self.board.hit(x, y);
        if self.kind != SWITCH {
            return hit;
        }
        hit.map(|i| self.index / boards::TILES * boards::TILES + i)
    }
    /// True when the panel has done its work and closes.
    fn choose(&mut self, i: usize, s: &mut State) -> bool {
        let Some(&n) = self.visible.get(i) else {
            return false;
        };
        if self.kind == KEEP {
            return self.take(i, s);
        }
        if self.kind == FILES {
            let Some(item) = self.folder.items.get(n) else {
                return false;
            };
            let path = item.path().to_owned();
            if item.folder {
                self.visit(path, 1.);
                return false;
            }
            let done = path.to_str().is_some_and(resources::open);
            if !done {
                s.notice("Không mở được mục này");
            }
            return true;
        }
        match self.source[n].target.clone() {
            Target::Task(o) => {
                if o.current() {
                    activate(&Action::Window(o.hwnd));
                }
            }
            Target::Deed(action) => self.run(action, s),
            Target::App(path) if n >= self.holding.own => {
                self.run(Action::Resource(path), s);
            }
            Target::App(path) => {
                if !menu::open(&path, s) {
                    s.notice("Không mở được ứng dụng");
                }
            }
            Target::Pin(k) => s.open_pin(k, false, Instant::now()),
            Target::Guest(_) => {}
        }
        true
    }
    fn act(
        &mut self,
        act: Act,
        s: &mut State,
        volume: &mut Volume,
        desk: Option<&surface::Desktop>,
    ) -> bool {
        let now = Instant::now();
        let mut close = false;
        match act {
            Act::App(i) => {
                if self.choose(i, s) {
                    return true;
                }
            }
            Act::Place(i) => {
                if let Some(p) = self.folder.places.get(i as usize) {
                    self.visit(p.path.clone(), 1.);
                }
            }
            Act::Up => {
                if let Some(p) = self.folder.dir.parent() {
                    self.visit(p.to_owned(), -1.);
                }
            }
            Act::Mark(i) => {
                if self.kind == DESKS {
                    self.mean(i, s);
                    self.survey(s);
                }
            }
            Act::Take | Act::Gather | Act::Stick(_) | Act::Drop(_) => self.keep(act, s),
            Act::Desk(i) => {
                close = self.settle_in(usize::from(i), s);
                self.survey(s);
            }
            Act::More(i) => self.describe(Subject::Desk(usize::from(i)), None, s),
            Act::Shape(form) => {
                close = true;
                s.arrange(usize::from(form), self.bar, Instant::now());
            }
            Act::All => {
                s.mark_all();
                self.survey(s);
            }
            Act::Tidy if self.kind == TODAY => {
                if !s.inbox.undo_recent(Instant::now()) {
                    s.notice("Chưa có gì để hoàn tác");
                }
            }
            Act::Tidy => {
                if !s.history.undo() {
                    s.notice("Chưa có gì để hoàn tác");
                }
            }
            Act::Tool(tool) => {
                self.tool(tool, s);
                self.rebuild(s);
                self.dirty();
            }
            Act::Explorer => {
                close = true;
                if !self.folder.dir.to_str().is_some_and(resources::open) {
                    s.notice("Không mở được thư mục này");
                }
            }
            Act::Open(uri) => {
                // The message would be behind the panel, so it closes either way.
                close = true;
                if uri.ends_with(".exe") {
                    let root = std::env::var("SystemRoot").unwrap_or_default();
                    if !activate(&Action::Open(format!("{root}\\System32\\{uri}"))) {
                        s.notice("Không mở được ứng dụng");
                    }
                } else if !activate(&Action::Open(uri.into())) {
                    s.notice("Không mở được cài đặt");
                }
            }
            Act::Page(id) => {
                self.call(id);
                // The buttons of the player leave the panel open.
                close = id < 40;
            }
            Act::Song => {}
            Act::Level => {
                if let Some(n) = volume.adjust(None) {
                    s.level = Some(n)
                }
            }
            Act::Scene(n) => {
                if let Some(d) = desk {
                    d.select(n);
                }
            }
            Act::Quiet => {
                s.inbox.quiet = !s.inbox.quiet;
                s.inbox.feed.clear_pulse();
                s.info.event.clear();
            }
            Act::Pause => s.countdown.toggle(now),
            Act::Stop => s.countdown = Countdown::default(),
            Act::Tab(n) => {
                (self.look.tab, self.look.page) = (n, 0);
                if self.kind == KEEP {
                    self.gather(s);
                }
            }
            Act::Week(d) => self.look.week += d,
            Act::Turn(d) => self.turn(d, s),
            Act::Clip(i) => {
                if let Some(Action::Copy(text)) = s.clips.get(i).map(|e| &e.action) {
                    close = copy(self.bar, text).is_ok();
                }
            }
            Act::Task(i) => {
                if let Some(Target::Task(o)) = self.source.get(i).map(|c| &c.target)
                    && o.current()
                {
                    activate(&Action::Window(o.hwnd));
                }
                close = true;
            }
            Act::Link => s.inbox.toggle_windows(),
            Act::Note(id) => {
                close = true;
                self.read(id, s);
            }
            Act::Code(id) => {
                let code = s.inbox.note(id).map(|n| n.source);
                let code = code.and_then(|n| s.inbox.feed.find(n)?.code());
                close = code.is_some_and(|c| copy_code(self.bar, &c).is_ok());
                s.inbox.route(id);
                s.inbox.feed.take_code(now);
                s.notice(if close {
                    "Đã chép mã"
                } else {
                    "Không thể sao chép"
                });
            }
            Act::Answer => {
                close = true;
                match answer(&self.query).map(|a| a.3) {
                    Some(Action::Copy(text)) => {
                        let done = copy(self.bar, &text).is_ok();
                        s.notice(if done {
                            "Đã chép kết quả"
                        } else {
                            "Không thể sao chép"
                        });
                    }
                    Some(Action::Timer(d)) => {
                        s.start_secs = d;
                        s.countdown.start(now, d);
                        s.notice("Bắt đầu đếm giờ");
                    }
                    Some(action) if !activate(&action) => s.notice("Chưa có ứng dụng cho việc này"),
                    _ => {}
                }
            }
            Act::Switcher => {
                let found = s.apps.iter().find(|e| fold(&e.name) == "codex switcher");
                close = found
                    .map(|e| e.action.clone())
                    .is_some_and(|a| activate(&a));
                if !close {
                    s.notice("Không thấy Codex Switcher");
                }
            }
            Act::Tray => {
                if let Some(d) = desk {
                    d.show_tray()
                }
                close = true;
            }
            Act::Sub(_) if self.look.about.is_some() => self.leave(),
            Act::Sub(n) => self.leaf(n),
            Act::Do(deed) => {
                let Some(it) = self.subject.clone() else {
                    return false;
                };
                if let Some(done) = self.handle(deed, s) {
                    self.rebuild(s);
                    self.dirty();
                    return done;
                }
                use menu::Deed;
                let line = match (&it, deed) {
                    (Subject::Net(name, _), Deed::Forget) => Some(Ask::Forget(name.clone())),
                    (Subject::Net(_, true), Deed::Link) => Some(Ask::Leave),
                    (Subject::Net(name, _), Deed::Link) => Some(Ask::Join(name.clone(), None)),
                    (Subject::Gadget(_, g), Deed::Forget) => Some(Ask::Unpair(g.id.clone())),
                    (Subject::Gadget(i, _), Deed::Link) => Some(Ask::Gadget(*i)),
                    _ => None,
                };
                if let Some(line) = line {
                    // To be forgotten wants to be pressed twice.
                    if deed == Deed::Forget && self.look.sure != Some(act) {
                        self.look.sure = Some(act);
                    } else {
                        self.ask(line);
                        self.leave();
                    }
                    self.rebuild(s);
                    self.dirty();
                    return false;
                }
                let tool = match deed {
                    Deed::Copy => Some(boards::Tool::Copy),
                    Deed::Cut => Some(boards::Tool::Cut),
                    Deed::Name => Some(boards::Tool::Name),
                    Deed::Throw => Some(boards::Tool::Throw),
                    _ => None,
                };
                if let (Some(tool), Subject::File(path, _)) = (tool, &it) {
                    self.leave();
                    self.only(path.clone());
                    self.tool(tool, s);
                    self.rebuild(s);
                    self.dirty();
                    return false;
                }
                let done = menu::perform(&it, deed, self.bar, s);
                if done && self.kind == START && deed == menu::Deed::Pin {
                    // The list behind this page shows at once what has changed.
                    self.stock(s);
                    self.leave();
                } else {
                    close = true;
                }
            }
            // Sliders act while they are held.
            Act::Light | Act::Voice(_) => {}
            Act::Wifi(on) => self.ask(Ask::Wifi(on)),
            Act::Blue(on) => self.ask(Ask::Blue(on)),
            Act::Leave => self.ask(Ask::Leave),
            Act::Seek => self.ask(Ask::Seek),
            Act::Gadget(i) => self.ask(Ask::Gadget(i as usize)),
            Act::Out(i) => {
                self.ask(Ask::Output(i as usize));
                self.heard = now;
            }
            Act::Mode(n) => self.ask(Ask::Mode(n)),
            Act::Rate(n) => self.ask(Ask::Rate(n)),
            Act::Size(w, h) => {
                if self.look.machine.size != [w, h] {
                    self.ask(Ask::Size([w, h]));
                }
            }
            Act::Hold(keep) => self.ask(Ask::Hold(keep)),
            Act::Home(i) => self.again = desk.is_some_and(|d| d.move_to(i as usize)),
            Act::Net(i) => {
                if let Some(n) = self.look.machine.nets.get(i as usize).cloned() {
                    if n.known || !n.locked {
                        self.ask(Ask::Join(n.name, None));
                    } else {
                        self.secret = Some((n.name, Secret::default()));
                        self.focus = None;
                        surface::turn(self.window.0, 1.);
                    }
                }
            }
            Act::Join => {
                if self.secret.as_ref().is_some_and(|s| s.1.len() >= 8)
                    && let Some((name, secret)) = self.secret.take()
                {
                    self.ask(Ask::Join(name, Some(secret)));
                    surface::turn(self.window.0, -1.);
                }
            }
            Act::Hush(i) => {
                self.voices.set(i as usize, None);
            }
            Act::Blow(tag) => {
                // The names may have changed their order since the first press.
                let name = self.look.light.iter().find(|n| boards::tag(n) == tag);
                if self.look.sure != Some(act) {
                    self.look.sure = Some(act);
                } else if let Some(name) = name.cloned() {
                    self.look.sure = None;
                    s.blow(&name);
                }
            }
            Act::Guest(n) => {
                use crate::guests::Press;
                let limit = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
                let twice = self.tapped.take();
                let twice = twice.is_some_and(|(last, t)| last == n && now - t < limit);
                let how = if twice { Press::Twice } else { Press::Left };
                if !twice {
                    self.tapped = Some((n, now));
                }
                if !crate::guests::press(n, how) {
                    s.notice("Ứng dụng không trả lời");
                }
            }
            Act::Recall(tag) => s.recall(|n| boards::tag(n) == tag),
            Act::Boot(tag) => {
                let item = self.look.boot.iter().find(|i| boards::tag(&i.key) == tag);
                if let Some(i) = item {
                    match crate::startup::set(i, !i.on) {
                        Ok(()) => self.told(),
                        Err(word) => s.notice(word),
                    }
                }
                self.booted(false);
            }
            Act::Back => {
                if self.look.sure != Some(act) {
                    self.look.sure = Some(act);
                } else {
                    self.look.sure = None;
                    let (_, other) = crate::startup::undo();
                    if other > 0 {
                        s.notice("Có mục đã bị đổi nơi khác nên giữ nguyên");
                    } else {
                        s.notice("Đã trả lại như cũ");
                        self.told();
                    }
                    self.booted(true);
                }
            }
            Act::Style(id) => {
                if let Some(d) = desk {
                    d.choose(id as usize);
                }
            }
            Act::Session(n) => {
                // What cannot be taken back wants to be pressed twice.
                if n < 2 || self.look.sure == Some(act) {
                    close = true;
                    if !crate::system::session(n) {
                        s.notice("Windows không cho phép");
                    }
                } else {
                    self.look.sure = Some(act);
                }
            }
            Act::Exit => {
                unsafe {
                    let _ = PostMessageW(self.bar, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                close = true;
            }
        }
        self.rebuild(s);
        self.dirty();
        close
    }
    /// The page about one program or one file. What lies deeper comes in from
    /// the right, like another folder.
    fn study(&mut self, i: usize, s: &State) {
        let Some(&n) = self.visible.get(i) else {
            return;
        };
        let it = if self.kind == FILES {
            let Some(item) = self.folder.items.get(n) else {
                return;
            };
            Subject::File(item.path().to_owned(), item.folder)
        } else if self.kind == KEEP {
            let Some(it) = self.kept(i) else { return };
            it
        } else {
            let one = &self.source[n];
            match &one.target {
                Target::Pin(k) => Subject::Pin(*k),
                Target::App(path) if n >= self.holding.own => {
                    let path = std::path::PathBuf::from(path);
                    let folder = path.is_dir();
                    Subject::File(path, folder)
                }
                Target::App(path) => Subject::Program(one.name.clone(), path.clone()),
                Target::Task(o) => Subject::Window(*o, one.name.clone()),
                Target::Guest(_) | Target::Deed(_) => return,
            }
        };
        // Words have a sign instead of an icon, and a picture is not small enough.
        let icon = self.kind != KEEP || self.look.tab == boards::PAPERS;
        self.describe(it, icon.then_some(i), s);
    }
    /// The same for a network or a device that Windows knows.
    fn inspect(&mut self, act: Act, s: &State) {
        let m = &self.look.machine;
        let net = |n: &crate::system::Net| n.known.then(|| Subject::Net(n.name.clone(), n.on));
        let it = match act {
            Act::Clip(i) => {
                let row = s.clips.get(i).map(|e| e.name.clone());
                row.map(Subject::Words)
            }
            Act::Note(id) | Act::Code(id) => Some(Subject::Note(id)),
            Act::Stick(i) | Act::Drop(i) => return self.study(i, s),
            Act::Desk(i) | Act::More(i) => {
                let i = usize::from(i);
                (s.desks.count(i) > 0).then_some(Subject::Desk(i))
            }
            Act::Task(i) | Act::Mark(i) => match self.source.get(i).map(|c| (&c.name, &c.target)) {
                Some((name, Target::Task(o))) if o.current() => {
                    Some(Subject::Window(*o, name.clone()))
                }
                _ => None,
            },
            Act::Leave => m.nets.iter().find(|n| n.on).and_then(net),
            Act::Net(i) => m.nets.get(i as usize).and_then(net),
            Act::Gadget(i) => {
                let g = m.gadgets.get(i as usize).filter(|g| g.paired);
                g.map(|g| Subject::Gadget(i as usize, g.clone()))
            }
            _ => None,
        };
        if let Some(it) = it {
            self.describe(it, None, s);
        }
    }
    fn describe(&mut self, it: Subject, face: Option<usize>, s: &State) {
        let mut about = menu::about(&it, s);
        // There is room for two rows, and for one more where files are.
        if self.kind != FILES && matches!(it, Subject::File(..)) {
            // A name is written in the list of the files, and nowhere else.
            use menu::Deed::*;
            about.items.retain(|i| !matches!(i.2, Cut | Name | Keep));
        }
        about.items.truncate(if self.kind == FILES { 9 } else { 6 });
        (self.look.about, self.look.face) = (Some(about), face);
        (self.subject, self.focus) = (Some(it), None);
        self.look.sure = None;
        surface::turn(self.window.0, 1.);
        self.rebuild(s);
        self.dirty();
    }
    fn leave(&mut self) {
        (self.look.about, self.look.face) = (None, None);
        (self.subject, self.focus) = (None, None);
        self.look.sure = None;
        surface::turn(self.window.0, -1.);
    }
    /// The programs again, after the dock or the list of them has changed.
    fn stock(&mut self, s: &mut State) {
        self.pins = s.shelf.faces().collect();
        self.source = applications(s);
        self.holding.own = self.source.len();
        self.forget();
        self.renew(s);
    }
    /// The numbers of the list mean something else from now on.
    fn forget(&mut self) {
        self.art.clear();
        self.parcels.clear();
    }
    /// Shows another folder. What lies deeper comes in from the right.
    fn visit(&mut self, dir: std::path::PathBuf, way: f32) {
        self.folder.visit(dir, self.window.0);
        self.release();
        self.look.page = 0;
        self.query.clear();
        self.entries();
        self.focus = None;
        surface::turn(self.window.0, way);
    }
    /// The rows of the folder, to be searched and drawn like programs.
    fn entries(&mut self) {
        let choice = |i: &folders::Item| {
            let path = i.path().to_string_lossy().into_owned();
            Choice::new(i.name.clone(), Target::App(path))
        };
        self.source = self.folder.items.iter().map(choice).collect();
        self.forget();
        self.filter();
    }
    fn ask(&self, ask: Ask) {
        if let Some(system) = &self.system {
            system.ask(ask);
        }
    }
    /// Reads again what starts with Windows. While a hand is on the list, everything
    /// stays at its place.
    fn booted(&mut self, fresh: bool) {
        let mut list = crate::startup::list();
        if !fresh {
            let at = |i: &crate::startup::Item| {
                let old = &self.look.boot;
                let same = |o: &crate::startup::Item| (o.place, &o.key) == (i.place, &i.key);
                old.iter().position(same).unwrap_or(usize::MAX)
            };
            list.sort_by_key(at);
        }
        self.look.boot = list;
        self.look.undo = crate::startup::changes();
    }
    /// The icons of the tray, as they are now.
    fn seat(&mut self) {
        self.seated = crate::guests::stamp();
        let all = crate::guests::list();
        self.look.guests = all.iter().map(|g| (g.serial, g.name.clone())).collect();
        self.source = all
            .into_iter()
            .map(|g| Choice::new(g.name, Target::Guest(g.face)))
            .collect();
        self.visible = (0..self.source.len()).collect();
        self.forget();
        // The marks are the same when only a picture has changed.
        self.drawn = None;
    }
    /// The smoke answers a change.
    fn told(&self) {
        surface::turn(self.window.0, 1.);
    }
    /// Another page of the control panel. The first one lies to the left.
    fn leaf(&mut self, n: u8) {
        let way = if n == 0 { -1. } else { 1. };
        if self.secret.take().is_none() {
            self.look.sub = n;
            self.look.page = 0;
            self.look.sure = None;
            self.ask(Ask::Look(n));
            match n {
                3 => {
                    self.voices.refresh();
                }
                8 => self.booted(true),
                9 => self.look.services = crate::startup::services(),
                10 => self.seat(),
                _ => {}
            }
        }
        self.focus = None;
        surface::turn(self.window.0, way);
    }
    /// Moves the slider under the hand.
    fn slide(&mut self, x: i32, volume: &mut Volume, s: &mut State) {
        let Some((act, old)) = self.scrub else { return };
        let Some(at) = self.board.spots.iter().find(|s| s.act == act) else {
            return;
        };
        let n = boards::gain(at.at, x);
        if n == old {
            return;
        }
        self.scrub = Some((act, n));
        self.set(act, n, volume, s);
    }
    /// Gives a slider another value. The machine follows at once.
    fn set(&mut self, act: Act, n: u8, volume: &mut Volume, s: &mut State) {
        match act {
            Act::Light => self.ask(Ask::Light(n)),
            Act::Voice(i) => self.voices.set(i as usize, Some(n)),
            // The player hears of it when the hand lets go.
            Act::Song if self.scrub.is_some() => {}
            Act::Song => self.call(100 + usize::from(n)),
            _ => {
                if let Some(n) = volume.adjust(Some(n)) {
                    s.level = Some(n);
                }
            }
        }
        self.rebuild(s);
        self.dirty();
    }
    fn turn(&mut self, d: isize, s: &State) {
        if self.kind == STATUS {
            let pages = boards::list_pages(&self.look) as isize;
            self.look.page = (self.look.page as isize + d).rem_euclid(pages) as usize;
            return;
        }
        if self.look.sub == 10 {
            let pages = self.look.guests.len().div_ceil(boards::GUESTS).max(1) as isize;
            self.look.page = (self.look.page as isize + d).rem_euclid(pages) as usize;
            return;
        }
        if self.look.sub == 8 {
            let pages = self.look.boot.len().div_ceil(boards::BOOTED).max(1) as isize;
            self.look.page = (self.look.page as isize + d).rem_euclid(pages) as usize;
            return;
        }
        if self.kind == USAGE {
            let pages = boards::account_pages(s) as isize;
            self.look.page = (self.look.page as isize + d).rem_euclid(pages) as usize;
            return;
        }
        if self.kind == FILES {
            let pages = self.visible.len().div_ceil(boards::LISTED).max(1) as isize;
            self.look.page = (self.look.page as isize + d).rem_euclid(pages) as usize;
            return;
        }
        let pages = match self.kind {
            KEEP => self.look.kept.rows.len().div_ceil(boards::KEPT),
            DESKS => self.look.places.rows.len().div_ceil(boards::LYING),
            _ => boards::start_pages(&self.look),
        };
        let pages = pages.max(1) as isize;
        self.look.page = (self.look.page as isize + d).rem_euclid(pages) as usize;
    }
    fn walk(&mut self, dx: i32, dy: i32) {
        let next = match self.focus {
            Some(i) => self.board.toward(i, dx, dy),
            // The first press shows where the keyboard is.
            None => self.first(),
        };
        if next.is_some() {
            self.focus = next;
            self.filing.keyed = true;
            self.mould(true);
        }
    }
    fn at(&self, spot: Option<usize>) -> Option<Act> {
        self.board.spots.get(spot?).map(|s| s.act)
    }
    /// The words have changed, and with them the list.
    fn search(&mut self, s: &mut State) {
        self.renew(s);
        self.look.page = 0;
        self.rebuild(s);
        self.focus = (!self.query.is_empty()).then(|| self.first()).flatten();
        self.dirty();
    }
    /// A slider under the keys and what it says now. The arrows across it change it.
    fn dial(&self, s: &State) -> Option<(Act, u8)> {
        let act = self.at(self.focus)?;
        let now = match act {
            Act::Level => self.look.level,
            Act::Song => {
                let track = &s.track_info;
                let part = u64::from(track.position) * 100 / u64::from(track.length.max(1));
                Some(part.min(100) as u8)
            }
            Act::Light => self.look.machine.light,
            Act::Voice(i) => self.look.voices.get(i as usize).map(|v| v.1),
            _ => None,
        };
        now.map(|n| (act, n))
    }
    fn first(&self) -> Option<usize> {
        // The menu starts at its top, a page about something at what it can do.
        let page = self.kind != MENU;
        let app = |s: &boards::Spot| match s.act {
            Act::App(_) | Act::Answer => true,
            Act::Do(_) => page,
            _ => false,
        };
        let n = self.board.spots.iter().position(app);
        n.or((!self.board.spots.is_empty()).then_some(0))
    }
    fn update(&mut self, s: &mut State) {
        if self.scrub.is_some() && unsafe { GetCapture() } != self.window.0 {
            self.scrub = None;
            self.dirty();
        }
        if self.kind == START && !self.loaded && s.indexed {
            self.loaded = true;
            (self.look.about, self.subject) = (None, None);
            self.stock(s);
            self.last = Instant::now() - Duration::from_secs(1);
        }
        if self.kind != SWITCH && self.last.elapsed() >= Duration::from_millis(200) {
            self.last = Instant::now();
            // Programs come and go while their volumes are shown.
            if self.look.sub == 3
                && self.scrub.is_none()
                && self.heard.elapsed() >= Duration::from_secs(1)
            {
                self.heard = Instant::now();
                self.voices.refresh();
            }
            let moved = self.look.sub == 10 && self.seated != crate::guests::stamp();
            if moved {
                self.seat();
            }
            self.watch();
            self.look_in(s);
            if self.rebuild(s) || moved {
                self.dirty();
            }
        }
    }
    fn paint(&mut self, dc: HDC) {
        if self.kind == SWITCH {
            self.tiles();
        }
        if self.paint_board(dc).is_err() && self.window.0.0 != 0 {
            unsafe {
                let _ = PostMessageW(self.window.0, CANCEL, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Asks for the pictures that are not there yet. Finding one takes the shell
    /// some ten milliseconds, and the smoke is drawn on this thread.
    fn fetch(&mut self, size: i32) {
        let mut list = vec![];
        for mark in &self.board.marks {
            let Mark::Icon(i, ..) = mark else { continue };
            let Some(&n) = self.visible.get(*i) else {
                continue;
            };
            if self.art.contains_key(&n) {
                continue;
            }
            // Here already, so it takes no time.
            if let guest @ Target::Guest(_) = &self.source[n].target {
                let pair = art(guest, size).zip(art(guest, size));
                self.art.insert(n, pair.map(|(a, b)| [a, b]));
                continue;
            }
            let target = match &self.source[n].target {
                Target::Pin(k) => self.pins.get(*k).cloned().map(Target::App),
                other => Some(other.clone()),
            };
            self.art.insert(n, None);
            list.extend(target.map(|t| (n, t)));
        }
        if list.is_empty() {
            return;
        }
        let (send, parcel) = std::sync::mpsc::channel();
        self.parcels.push(parcel);
        let window = self.window.0.0;
        let work = move || {
            let again = || unsafe {
                if window != 0 {
                    let _ = PostMessageW(HWND(window), AGAIN, WPARAM(0), LPARAM(0));
                }
            };
            let mut last = Instant::now();
            for (n, target) in list {
                if let Some(mut art) = art(&target, size)
                    && send.send((n, size, art.output().to_vec())).is_err()
                {
                    return;
                }
                if last.elapsed() > Duration::from_millis(70) {
                    last = Instant::now();
                    again();
                }
            }
            again();
        };
        if window == 0 {
            // A preview has all the time it needs.
            work();
            self.unpack();
            return;
        }
        let _ = std::thread::Builder::new()
            .name("Icons".into())
            .spawn(move || unsafe {
                let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                work();
                if ready.is_ok() {
                    CoUninitialize();
                }
            });
    }
    fn unpack(&mut self) {
        for parcel in &self.parcels {
            for (n, size, pixels) in parcel.try_iter() {
                let layer = || {
                    let mut layer = Layer::new(size, size)?;
                    layer.output().copy_from_slice(&pixels);
                    Ok::<_, anyhow::Error>(layer)
                };
                if let (Ok(mut plain), Ok(color)) = (layer(), layer()) {
                    if surface::silver() {
                        surface::to_silver(plain.output(), size as usize);
                    }
                    self.art.insert(n, Some([plain, color]));
                    self.drawn = None;
                }
            }
        }
    }
    /// Panes first, at the resolution of the screen, then ink over them.
    fn paint_board(&mut self, dc: HDC) -> Result<()> {
        let k = self.scale;
        let m = self.mist.unwrap_or(0);
        let whole = self
            .board
            .size
            .map(|v| (v as f32 * k).round() as i32 + 2 * m);
        self.fetch((40. * k * 2.).round() as i32);
        self.develop();
        // Only what differs from the picture that is there already.
        let old = self.drawn.take().filter(|_| self.mist.is_some());
        let part = match old.and_then(|old| self.board.damage(&old)) {
            Some([l, _, r, _]) if l > r => {
                self.drawn = Some(self.board.clone());
                return Ok(());
            }
            Some([l, t, r, b]) => {
                let at = |v: i32, d: i32| (v as f32 * k).round() as i32 + m + d;
                RECT {
                    left: at(l, -2).max(0),
                    top: at(t, -2).max(0),
                    right: at(r, 2).min(whole[0]),
                    bottom: at(b, 2).min(whole[1]),
                }
            }
            None => RECT {
                left: 0,
                top: 0,
                right: whole[0],
                bottom: whole[1],
            },
        };
        let [w, h] = [part.right - part.left, part.bottom - part.top];
        let [ox, oy] = [m - part.left, m - part.top];
        let mut panes = vec![[0f32; 4]; (w * h) as usize];
        let plain = contrast::on().then(contrast::colors);
        let place = |c: [i32; 4]| {
            let [l, t] = [c[0] as f32 * k + ox as f32, c[1] as f32 * k + oy as f32];
            [l, t, l + c[2] as f32 * k, t + c[3] as f32 * k]
        };
        let near = |mark: &&Mark| {
            let [l, t, r, b] = place(mark.bounds());
            r >= 0. && b >= 0. && l <= w as f32 && t <= h as f32
        };
        if self.mist.is_none() && self.veil.is_none() {
            let [wide, high] = self.board.size;
            let [l, t, r, b] = place([0, 0, wide, high]);
            // A hair of light around it, stronger where the light comes from.
            let hair = k.round().max(1.);
            let shades = match plain {
                Some(c) => [(0., [c.text; 2]), (2. * hair, [c.ground; 2])],
                None => [(0., [0x707070, 0x343434]), (hair, [0x1f1f1f, 0x131313])],
            };
            for (inset, colors) in shades {
                pane(
                    &mut panes,
                    w as usize,
                    [l + inset, t + inset, r - inset, b - inset],
                    surface::CURVE * k - inset,
                    colors,
                    if plain.is_some() { 1. } else { 0.985 },
                );
            }
        }
        for mark in self.board.marks.iter().filter(near) {
            if let (Some(c), Mark::Fill(at, r, color, a) | Mark::Blend(at, r, color, _, a)) =
                (plain, mark)
            {
                let (area, r) = (place(*at), *r as f32 * k);
                match c.pane([at[2], at[3]], *color, *a) {
                    contrast::Pane::Full(c) => pane(&mut panes, w as usize, area, r, [c; 2], 1.),
                    contrast::Pane::Line(c) => rim(&mut panes, w as usize, area, r, k, c),
                }
                continue;
            }
            match mark {
                Mark::Fill(c, r, color, a) => pane(
                    &mut panes,
                    w as usize,
                    place(*c),
                    *r as f32 * k,
                    [*color; 2],
                    *a,
                ),
                Mark::Blend(c, r, from, to, a) => pane(
                    &mut panes,
                    w as usize,
                    place(*c),
                    *r as f32 * k,
                    [*from, *to],
                    *a,
                ),
                Mark::View(c, r, scene) => {
                    let at = place(*c).map(f32::round);
                    let size = [(at[2] - at[0]) as usize, (at[3] - at[1]) as usize];
                    let picture = self
                        .views
                        .entry((*scene, size))
                        .or_insert_with(|| surface::view(*scene, size));
                    picture_in(&mut panes, w as usize, at, *r as f32 * k, picture);
                }
                Mark::Photo(i, c, r) => {
                    let [l, t, ..] = place(*c).map(f32::round);
                    if let Some((photo, wide)) = self.photo(*i, c[2]) {
                        photo_in(&mut panes, w as usize, [l, t], *r as f32 * k, photo, wide);
                    }
                }
                Mark::Graph(c, line) => graph(&mut panes, w as usize, place(*c), k, line),
                Mark::Ring(x, y, r, part, color) if plain.is_some() => {
                    let at = [*x as f32 * k + ox as f32, *y as f32 * k + oy as f32];
                    let color = plain.map_or(*color, |c| c.text);
                    ring(
                        &mut panes,
                        w as usize,
                        at,
                        *r as f32 * k,
                        3. * k,
                        *part,
                        color,
                    )
                }
                Mark::Ring(x, y, r, part, color) => {
                    let at = [*x as f32 * k + ox as f32, *y as f32 * k + oy as f32];
                    ring(
                        &mut panes,
                        w as usize,
                        at,
                        *r as f32 * k,
                        2.2 * k,
                        *part,
                        *color,
                    )
                }
                _ => {}
            }
        }
        // The smoke shows where the keys are. Without it a line has to.
        if self.mist.is_none()
            && self.kind != SWITCH
            && let Some(s) = self.spot()
        {
            let color = plain.map_or(0xf6f6f6, |c| c.text);
            let area = place(s.at).map(|v| v.round());
            let wide = if plain.is_some() { 3. * k } else { 1.5 * k };
            rim(
                &mut panes,
                w as usize,
                area,
                s.radius as f32 * k,
                wide,
                color,
            );
        }
        // A new layer is black.
        let mut layer = Layer::new(2 * w, 2 * h)?;
        unsafe {
            let dc = layer.dc;
            let px = |v: i32| 2 * ox + (v as f32 * k * 2.).round() as i32;
            let py = |v: i32| 2 * oy + (v as f32 * k * 2.).round() as i32;
            let _ = SetBkMode(dc, TRANSPARENT);
            // White is coverage here. Every text gets its colour afterwards, so
            // that dark ink on a bright button is as smooth as light ink.
            let _ = SetTextColor(dc, COLORREF(0xffffff));
            for mark in self.board.marks.iter().filter(near) {
                match mark {
                    // An empty slice has no address that Windows could look at.
                    Mark::Text(_, _, value) if value.is_empty() => {}
                    Mark::Text([l, t, w, h], pen, value) => {
                        let value = crate::words::say(value);
                        debug_assert!(!value.is_empty());
                        let size = (pen.size as f32 * k * 2.).round() as i32;
                        let font = surface::ink_font(size, pen.glyph, pen.bold);
                        let old = SelectObject(dc, font);
                        surface::track(dc, size, pen.glyph);
                        let mut r = RECT {
                            left: px(*l),
                            top: py(*t),
                            right: px(l + w),
                            bottom: py(t + h),
                        };
                        DrawTextW(
                            dc,
                            &mut value.encode_utf16().collect::<Vec<_>>(),
                            &mut r,
                            DT_VCENTER
                                | DT_SINGLELINE
                                | DT_NOPREFIX
                                | DT_END_ELLIPSIS
                                | [DT_LEFT, DT_CENTER, DT_RIGHT][pen.side.min(2) as usize],
                        );
                        SelectObject(dc, old);
                    }
                    Mark::Brand(i, x, y, d, _) => {
                        let side = (*d as f32 * k * 2.).round() as i32;
                        surface::brand(dc, *i, px(*x), py(*y), side, 255);
                    }
                    Mark::Icon(i, x, y, d, lit) => {
                        let art = self.visible.get(*i).and_then(|n| self.art.get(n));
                        if let Some(Some(pair)) = art {
                            let art = &pair[usize::from(*lit)];
                            let d = (*d as f32 * k * 2.).round() as i32;
                            let _ = GdiAlphaBlend(
                                dc,
                                px(*x),
                                py(*y),
                                d,
                                d,
                                art.dc,
                                0,
                                0,
                                art.w,
                                art.h,
                                OVER,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        layer.resolve_ink();
        let stride = 2 * w as usize;
        let out = layer.output();
        for mark in self.board.marks.iter().filter(near) {
            let (c, color) = match mark {
                Mark::Text(c, pen, _) => (*c, pen.color),
                Mark::Brand(.., color) => (mark.bounds(), *color),
                _ => continue,
            };
            let [l, t, r, b] = place(c).map(|v| v.round().max(0.) as usize);
            let color = plain.map_or(color, |c| c.ink(color));
            let tint = [0, 8, 16].map(|s| color >> s & 255);
            for row in out.chunks_exact_mut(stride).take(b.min(h as usize)).skip(t) {
                for c in &mut row[l.min(w as usize)..r.min(w as usize)] {
                    if *c != 0 {
                        let a = *c >> 24;
                        let [b, g, r] = tint.map(|v| (v * a + 127) / 255);
                        *c = a << 24 | r << 16 | g << 8 | b;
                    }
                }
            }
        }
        let rows = out
            .par_chunks_exact_mut(stride)
            .zip(panes.par_chunks_exact(w as usize))
            .with_min_len(24);
        material::workers().install(|| {
            rows.for_each(|(row, under)| {
                for (c, u) in row.iter_mut().zip(under) {
                    let left = 1. - (*c >> 24) as f32 / 255.;
                    let part = |i: usize, s: u32| {
                        ((*c >> s & 255) as f32 + u[i] * left + 0.5).min(255.) as u32
                    };
                    *c = part(3, 24) << 24 | part(0, 16) << 16 | part(1, 8) << 8 | part(2, 0);
                }
            })
        });
        if self.window.0.0 == 0 {
            unsafe {
                let _ = GdiAlphaBlend(dc, -m, -m, w, h, layer.dc, 0, 0, w, h, OVER);
            }
            return Ok(());
        }
        if self.kind == SWITCH {
            // Live pictures of windows need a plain window. Its alpha counts.
            unsafe { BitBlt(dc, 0, 0, w, h, layer.dc, 0, 0, SRCCOPY)? };
        } else if self.mist.is_some() {
            surface::sheet_ink(self.window.0, part, layer)?;
            self.drawn = Some(self.board.clone());
        } else {
            unsafe {
                UpdateLayeredWindow(
                    self.window.0,
                    None,
                    None,
                    Some(&SIZE { cx: w, cy: h }),
                    layer.dc,
                    Some(&POINT::default()),
                    COLORREF(0),
                    Some(&OVER),
                    ULW_ALPHA,
                )?;
            }
        }
        Ok(())
    }
    fn tile(&self, i: usize) -> [i32; 4] {
        boards::tile(i, self.visible.len().min(boards::TILES))
    }
    /// The windows of this page: their live pictures and what the board says.
    fn tiles(&mut self) {
        let page = self.index / boards::TILES;
        let start = page * boards::TILES;
        let shown = self.visible.iter().skip(start).take(boards::TILES);
        let shown: Vec<_> = shown.copied().collect();
        let screen = |x: i32| (x as f32 * self.scale).round() as i32;
        for (j, &n) in shown.iter().enumerate().skip(self.thumbs.len()) {
            let mut thumb = Thumbnail::default();
            let [x, y, w, _] = self.tile(j);
            let [wide, high] = boards::PICTURE;
            if let Target::Task(owner) = self.source[n].target
                && !self.private
                && self.window.0.0 != 0
                && owner.current()
                && crate::desktop::allowed(owner.hwnd)
                && let Ok(id) = unsafe { DwmRegisterThumbnail(self.window.0, owner.hwnd) }
            {
                thumb.id = id;
                if let Ok(dim) = unsafe { DwmQueryThumbnailSourceSize(id) } {
                    let k = (wide as f32 / dim.cx.max(1) as f32)
                        .min(high as f32 / dim.cy.max(1) as f32);
                    let half = [dim.cx, dim.cy].map(|v| (k * v as f32 / 2.) as i32);
                    let middle = [x + w / 2, y + 8 + high / 2];
                    let place = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                        rcDestination: RECT {
                            left: screen(middle[0] - half[0]),
                            top: screen(middle[1] - half[1]),
                            right: screen(middle[0] + half[0]),
                            bottom: screen(middle[1] + half[1]),
                        },
                        opacity: 255,
                        fVisible: TRUE,
                        ..Default::default()
                    };
                    let _ = unsafe { DwmUpdateThumbnailProperties(id, &place) };
                }
            }
            self.thumbs.push(thumb);
        }
        // Windows are few, and their icons are at hand.
        let size = (44. * self.scale).round() as i32;
        for &n in &shown {
            self.art.entry(n).or_insert_with(|| {
                let art = icon(&self.source[n].target)?;
                Some([art.resample(size).ok()?, art.resample(size).ok()?])
            });
        }
        let known = |n: usize| self.art.get(&n).is_some_and(Option::is_some);
        let names = shown
            .iter()
            .map(|&n| (self.source[n].name.clone(), known(n)));
        let pages = self.visible.len().div_ceil(boards::TILES).max(1);
        self.look.windows = (names.collect(), self.index - start, [page, pages]);
        self.board = boards::switch(&self.look);
    }
}
/// Rounded pane over premultiplied colours, 0 to 255. Thin panes get the lit
/// upper edge that a piece of ice has.
fn pane(out: &mut [[f32; 4]], w: usize, at: [f32; 4], r: f32, colors: [u32; 2], alpha: f32) {
    let h = out.len() / w;
    let [l, t, right, b] = at;
    let half = [(right - l) * 0.5, (b - t) * 0.5];
    let r = r.min(half[0]).min(half[1]);
    let rgb = colors.map(|c| [16, 8, 0].map(|s| (c >> s & 255) as f32));
    let edge = if alpha < 0.25 { 0.16 } else { 0. };
    let rows = (t.floor().max(0.) as usize).min(h)..(b.ceil().max(0.) as usize).min(h);
    let first = rows.start;
    let lines = out[first * w..rows.end.max(first) * w].par_chunks_exact_mut(w);
    let shade = |(i, line): (usize, &mut [[f32; 4]])| {
        let v = (first + i) as f32 + 0.5 - t;
        let dy = (v - half[1]).abs() - half[1] + r;
        let (from, to) = (l.floor().max(0.) as usize, right.ceil().max(0.) as usize);
        for (x, c) in line.iter_mut().enumerate().take(to).skip(from) {
            let u = x as f32 + 0.5 - l;
            let dx = (u - half[0]).abs() - half[0] + r;
            let d = if dx > 0. && dy > 0. {
                dx.hypot(dy)
            } else {
                dx.max(dy)
            } - r;
            let cover = (0.5 - d).clamp(0., 1.);
            if cover <= 0. {
                continue;
            }
            let rim = edge * (1. - (d + 0.7).abs()).max(0.) * (1. - v / (2. * half[1]));
            let a = (alpha + rim) * cover;
            let k = (0.5 * u / (2. * half[0]) + 0.5 * v / (2. * half[1])).clamp(0., 1.);
            for i in 0..3 {
                let tone = rgb[0][i] + (rgb[1][i] - rgb[0][i]) * k;
                c[i] = c[i] * (1. - a) + tone * a;
            }
            c[3] = c[3] * (1. - a) + 255. * a;
        }
    };
    let lines = lines.enumerate().with_min_len(24);
    material::workers().install(|| lines.for_each(shade));
}
/// Only the outline of a pane.
fn rim(out: &mut [[f32; 4]], w: usize, at: [f32; 4], r: f32, wide: f32, color: u32) {
    let h = out.len() / w;
    let [l, t, right, b] = at;
    let half = [(right - l) * 0.5, (b - t) * 0.5];
    let r = r.min(half[0]).min(half[1]);
    let rgb = [16, 8, 0].map(|s| (color >> s & 255) as f32);
    for y in (t.max(0.) as usize)..(b.ceil().max(0.) as usize).min(h) {
        for x in (l.max(0.) as usize)..(right.ceil().max(0.) as usize).min(w) {
            let u = x as f32 + 0.5 - l - half[0];
            let v = y as f32 + 0.5 - t - half[1];
            let [dx, dy] = [u.abs() - half[0] + r, v.abs() - half[1] + r];
            let d = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r;
            let a = (0.5 - d).clamp(0., 1.) * (d + wide + 0.5).clamp(0., 1.);
            let c = &mut out[y * w + x];
            for i in 0..3 {
                c[i] = c[i] * (1. - a) + rgb[i] * a;
            }
            c[3] = c[3] * (1. - a) + 255. * a;
        }
    }
}
/// The last minute as a line that ends at the right, with a shade under it.
fn graph(out: &mut [[f32; 4]], w: usize, at: [f32; 4], k: f32, line: &[u8]) {
    let [l, t, r, b] = at;
    if line.len() < 2 {
        return;
    }
    let step = (r - l) / (crate::vitals::SPAN - 1) as f32;
    let first = r - step * (line.len() - 1) as f32;
    let high = b - t - 2. * k;
    let point = |i: isize| line[i.clamp(0, line.len() as isize - 1) as usize] as f32;
    let level = |x: f32| {
        let p = ((x - first) / step).clamp(0., (line.len() - 1) as f32);
        let i = p as isize;
        let f = p - i as f32;
        // A curve through all points, a machine has no sharp corners.
        let [a, b0, c, d] = [-1, 0, 1, 2].map(|n| point(i + n));
        let v = b0
            + 0.5 * f * (c - a + f * (2. * a - 5. * b0 + 4. * c - d + f * (3. * (b0 - c) + d - a)));
        b - k - high * v.clamp(0., 100.) / 100.
    };
    let h = out.len() / w;
    for x in (first.max(l).max(0.) as usize)..(r.max(0.) as usize).min(w) {
        let (y, next) = (level(x as f32), level(x as f32 + 1.));
        // A steep line is as thick as a flat one.
        let lean = (1. + (next - y) * (next - y)).sqrt();
        let mid = (y + next) * 0.5;
        let fade = ((x as f32 - l) / (18. * k)).clamp(0., 1.);
        let from = (y.min(next) - 2. * k).max(t).max(0.) as usize;
        for row in from..(b.max(0.) as usize).min(h) {
            let d = (row as f32 + 0.5 - mid) / lean;
            let ink = (1.1 * k + 0.5 - d.abs()).clamp(0., 1.) * 0.95;
            let under = if d > 0. {
                0.20 * (1. - (row as f32 - mid) / (b - mid).max(1.)).max(0.)
            } else {
                0.
            };
            let a = ink.max(under) * fade;
            let c = &mut out[row * w + x];
            for (i, c) in c.iter_mut().enumerate() {
                *c = *c * (1. - a) + if i == 3 { 255. } else { 240. } * a;
            }
        }
    }
}
/// A grey picture with round corners.
fn picture_in(out: &mut [[f32; 4]], w: usize, at: [f32; 4], r: f32, from: &[u8]) {
    let [l, t, right, b] = at;
    let wide = (right - l) as usize;
    let half = [(right - l) * 0.5, (b - t) * 0.5];
    for (i, v) in from.iter().enumerate() {
        let (x, y) = ((i % wide) as f32, (i / wide) as f32);
        let (u, v0) = (l + x, t + y);
        if u < 0. || v0 < 0. || u >= w as f32 {
            continue;
        }
        let Some(c) = out.get_mut(v0 as usize * w + u as usize) else {
            break;
        };
        let q = [(x + 0.5, half[0]), (y + 0.5, half[1])].map(|(p, h)| (p - h).abs() - h + r);
        let d = q[0].max(0.).hypot(q[1].max(0.)) + q[0].max(q[1]).min(0.) - r;
        let a = (0.5 - d).clamp(0., 1.);
        for (k, c) in c.iter_mut().enumerate() {
            let own = if k == 3 { 255. } else { *v as f32 };
            *c = *c * (1. - a) + own * a;
        }
    }
}
/// A picture with round corners, in its own colours.
fn photo_in(out: &mut [[f32; 4]], w: usize, at: [f32; 2], r: f32, from: &[u32], wide: usize) {
    let half = [wide, from.len() / wide.max(1)].map(|v| v as f32 * 0.5);
    for (i, v) in from.iter().enumerate() {
        let (x, y) = ((i % wide) as f32, (i / wide) as f32);
        let [u, v0] = [at[0] + x, at[1] + y];
        if u < 0. || v0 < 0. || u >= w as f32 {
            continue;
        }
        let Some(c) = out.get_mut(v0 as usize * w + u as usize) else {
            break;
        };
        let q = [(x + 0.5, half[0]), (y + 0.5, half[1])].map(|(p, h)| (p - h).abs() - h + r);
        let d = q[0].max(0.).hypot(q[1].max(0.)) + q[0].max(q[1]).min(0.) - r;
        let a = (0.5 - d).clamp(0., 1.);
        for (c, s) in c.iter_mut().zip([16, 8, 0, 24]) {
            *c = *c * (1. - a) + (v >> s & 255) as f32 * a;
        }
    }
}
/// A dial that empties clockwise from the top.
fn ring(out: &mut [[f32; 4]], w: usize, at: [f32; 2], r: f32, wide: f32, part: f32, color: u32) {
    let rgb = [16, 8, 0].map(|s| (color >> s & 255) as f32);
    let reach = r + wide;
    let h = out.len() / w;
    for y in ((at[1] - reach).max(0.) as usize)..((at[1] + reach + 1.) as usize).min(h) {
        for x in ((at[0] - reach).max(0.) as usize)..((at[0] + reach + 1.) as usize).min(w) {
            let (u, v) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
            let cover = (0.5 + wide * 0.5 - (u.hypot(v) - r).abs()).clamp(0., 1.);
            let turn = (u.atan2(-v) / std::f32::consts::TAU).rem_euclid(1.);
            // One pixel of the circle between lit and unlit.
            let lit = ((part - turn) * std::f32::consts::TAU * r + 0.5).clamp(0., 1.);
            let a = cover * (0.18 + 0.82 * lit);
            let c = &mut out[y * w + x];
            for i in 0..3 {
                c[i] = c[i] * (1. - a) + rgb[i] * a;
            }
            c[3] = c[3] * (1. - a) + 255. * a;
        }
    }
}
impl State {
    /// The list that a panel opens with.
    fn first_tab(&self, kind: usize) -> u8 {
        match kind {
            KEEP if self.clips.is_empty() && self.stash.count() > 0 => boards::PAPERS,
            KEEP => boards::WORDS,
            _ => self.first_list(),
        }
    }
    /// The list of Today that has something to say.
    fn first_list(&self) -> u8 {
        let mut fresh = self.inbox.entries().into_iter().filter_map(|e| {
            let Action::Alert(id) = e.action else {
                return None;
            };
            let note = self.inbox.note(id).filter(|n| n.unread)?;
            let mail = self.inbox.feed.find(note.source).is_some_and(|t| t.mail());
            Some(if mail { boards::MAIL } else { 1 })
        });
        fresh.next().unwrap_or(u8::from(self.clips.is_empty()) * 2)
    }
}
/// The part of the words that looks for programs. Who asks for windows, for files or for
/// a thing to do gets no programs.
fn programs(query: &str) -> Option<&str> {
    const OTHERS: [&str; 18] = [
        "win",
        "window",
        "cua so",
        "set",
        "settings",
        "cai dat",
        "here",
        "day",
        "nay",
        "n",
        "tb",
        "inbox",
        "thong bao",
        "ws",
        "workspace",
        "ban",
        "file",
        "tep",
    ];
    match query.split_once(':') {
        Some((k, rest)) if matches!(&*fold(k), "app" | "ung dung") => Some(rest),
        Some((k, _)) if OTHERS.contains(&&*fold(k)) => None,
        _ => Some(query).filter(|q| !q.trim_start().starts_with('>')),
    }
}
/// What the words typed into Start mean by themselves: a sum, a time to wait,
/// somebody to write to, a page to open.
fn answer(query: &str) -> Option<(&'static str, String, &'static str, Action)> {
    let q = query.trim();
    if let Some(to) = crate::codes::address(q) {
        let open = Action::Open(format!("mailto:{to}"));
        return Some((
            "\u{e715}",
            format!("Soạn thư tới {to}"),
            "Enter để soạn",
            open,
        ));
    }
    if resources::web(q) {
        return Some(("\u{e774}", q.into(), "Enter để mở", Action::Open(q.into())));
    }
    let (action, _) = quick_paste(q)?;
    Some(match &action {
        Action::Timer(d) => (
            "\u{e916}",
            format!("Hẹn giờ {}", duration(*d)),
            "Enter để bắt đầu",
            action,
        ),
        Action::Copy(_) => {
            let shown = worked(q)?.full();
            let title = if shown.starts_with('≈') {
                shown
            } else {
                format!("= {shown}")
            };
            ("\u{e8ef}", title, "Enter để chép", action)
        }
        _ => return None,
    })
}
/// The parts of a look that come from the clock and from the open windows.
fn describe(look: &mut Look, source: &[Choice], kind: usize, s: &State) {
    look.now = crate::usage::now();
    if kind != TODAY {
        return;
    }
    let t = unsafe { GetLocalTime() };
    look.today = [t.wYear, t.wMonth, t.wDay].map(i32::from);
    look.tasks = source
        .iter()
        .map(|c| {
            if s.share {
                "Cửa sổ".into()
            } else {
                c.name.clone()
            }
        })
        .collect();
}
fn compose(kind: usize, look: &Look, s: &State) -> Board {
    let board = match kind {
        START if look.about.is_some() => boards::about(look, START_SIZE),
        FILES if look.about.is_some() => boards::about(look, FILES_SIZE),
        STATUS if look.about.is_some() => boards::about(look, boards::CONTROL),
        TODAY if look.about.is_some() => boards::about(look, boards::TODAY),
        KEEP if look.about.is_some() => boards::about(look, boards::KEEP_SIZE),
        DESKS if look.about.is_some() => boards::about(look, boards::DESKS_SIZE),
        KEEP => boards::keep(look),
        DESKS => boards::desks(look),
        MENU => boards::menu(s, look),
        START => boards::start(look),
        STATUS => boards::controls(s, look),
        TODAY => boards::today(s, look),
        USAGE => boards::usage(s, look),
        VITALS => boards::vitals(look),
        ISLAND => boards::island(look),
        FILES => boards::files(look),
        SWITCH => boards::switch(look),
        _ => Board::default(),
    };
    Board {
        english: crate::words::english(),
        ..board
    }
}
const START_SIZE: [i32; 2] = [616, 526];
const FILES_SIZE: [i32; 2] = [760, 496];
/// Smoke behind the body of the Bar, for as long as the Bar is open over a
/// desktop. It is only seen: every click goes to what lies under it.
pub(super) struct Backing(Window, f32);
impl Backing {
    /// `body` is the place of the Bar's body on the screen, `k` its scale.
    pub fn open(bar: HWND, body: RECT, k: f32, desk: &surface::Desktop) -> Result<Self> {
        unsafe {
            let m = surface::margin().ok_or_else(|| anyhow::anyhow!("no smoke"))?;
            let module = GetModuleHandleW(None)?;
            let class = w!("AetherMist");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: module.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                class,
                w!("Aether Mist"),
                WS_POPUP,
                body.left - m,
                body.top - m,
                body.right - body.left + 2 * m,
                body.bottom - body.top + 2 * m,
                None,
                None,
                module,
                None,
            );
            ensure!(hwnd.0 != 0, "Aether mist");
            let this = Self(Window(hwnd), k);
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            surface::attach(hwnd, desk.window())?;
            SetWindowPos(
                hwnd,
                bar,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )?;
            ensure!(this.mould(true, None), "no smoke");
            Ok(this)
        }
    }
    /// False when the renderer it belonged to is gone.
    /// `spot` is a place on the body that the light goes to.
    pub fn mould(&self, shown: bool, spot: Option<[i32; 4]>) -> bool {
        let (Some(at), Some(m)) = (surface::corner(self.0.0), surface::margin()) else {
            return false;
        };
        let mut r = RECT::default();
        if unsafe { GetWindowRect(self.0.0, &mut r) }.is_err() {
            return false;
        }
        let m = m as f32;
        let body = material::Plate {
            area: [
                at[0] + m,
                at[1] + m,
                at[0] + (r.right - r.left) as f32 - m,
                at[1] + (r.bottom - r.top) as f32 - m,
            ],
            radius: surface::CURVE * self.1,
            density: 0.82,
            shown,
            ..Default::default()
        };
        let spot = spot.map_or_else(Default::default, |[x, y, w, h]| {
            let [l, t] = [body.area[0], body.area[1]];
            let [x, y, w, h] = [x, y, w, h].map(|v| v as f32 * self.1);
            material::Plate {
                area: [l + x, t + y, l + x + w, t + y + h],
                radius: 14. * self.1,
                density: 0.92,
                shown,
                hot: true,
                morph: true,
                airy: false,
                pulled: None,
            }
        });
        surface::shape(self.0.0, body, spot)
    }
    pub fn gone(&self) -> bool {
        surface::dispersed(self.0.0)
    }
}
impl Drop for Backing {
    fn drop(&mut self) {
        surface::detach(self.0.0);
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        // The renderer lets go before the window is destroyed.
        if self.mist.is_some() {
            surface::detach(self.window.0);
        }
    }
}
#[derive(Default)]
enum Tidy {
    #[default]
    Due,
    At(Instant),
    Done,
}
#[derive(Default)]
pub(super) struct Portals {
    panel: Option<Panel>,
    /// Panels on their way out, the oldest first. Each keeps its smoke until that
    /// has dispersed, and comes back out of it when it is asked for again.
    leaving: Vec<(Panel, Instant)>,
    /// Smoke that is still dispersing behind the switcher.
    veil: Option<Backing>,
    /// Which panel lost the keyboard, and when.
    lost: Option<(usize, Instant)>,
    /// When to clean up behind the last panel. None once that is done.
    tidy: Tidy,
    island: Option<island::Island>,
    /// When to try again, after there was no smoke to make it of.
    retry: Option<Instant>,
    agents: Option<crate::agents::Reader>,
    /// Weighs the machine once after signing in.
    ledger: Option<crate::ledger::Keeper>,
}
impl Portals {
    /// The control panel is open.
    pub fn tuning(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.kind == STATUS)
    }
    /// It says something that the strip does not have to say as well.
    pub fn speaks(&self) -> bool {
        self.island.as_ref().is_some_and(|i| i.speaks())
    }
    /// Hears what happened and shows it at the top of the screen.
    pub fn attend(&mut self, bar: HWND, s: &mut State, desk: Option<&surface::Desktop>) {
        use crate::agents::Reader;
        let now = Instant::now();
        let Some(desk) = desk else {
            self.island = None;
            self.agents = None;
            return;
        };
        if self.ledger.is_none() {
            self.ledger = crate::ledger::Keeper::start();
        }
        if desk.asleep() {
            // There is no smoke to make a drop of. What arrives waits in the list.
            (self.island, self.retry) = (None, None);
            while self
                .agents
                .as_ref()
                .and_then(Reader::next)
                .is_some_and(|e| {
                    s.inbox.agent(&e, now);
                    true
                })
            {}
            return;
        }
        if self.island.as_ref().is_some_and(|i| !i.alive()) {
            self.island = None;
        }
        if self.island.is_none() && self.retry.is_none_or(|t| now >= t) {
            self.retry = Some(now + Duration::from_secs(5));
            self.island = island::Island::open(bar, desk, s).ok();
            if self.agents.is_none() {
                self.agents = Reader::start();
            }
        }
        while let Some(e) = self.agents.as_ref().and_then(Reader::next) {
            // Whoever looks at the program knows already.
            if !island::belongs(unsafe { GetForegroundWindow() }, e.tool) {
                s.inbox.agent(&e, now);
            }
        }
        if let Some(i) = &mut self.island {
            // The slider itself says how loud it is.
            let muted = self.panel.as_ref().is_some_and(|p| p.kind == STATUS);
            i.update(s, desk, now, muted);
        }
    }
    pub fn clear(&mut self) {
        let Some(mut p) = self.panel.take() else {
            return;
        };
        self.disperse(&mut p);
        if p.mist.is_none() || !p.mould(false) {
            return;
        }
        // Give the keyboard back at once, then let the smoke disperse.
        unsafe {
            SetWindowLongPtrW(p.window.0, GWLP_USERDATA, 1);
            if GetForegroundWindow() == p.window.0 && IsWindow(p.front).as_bool() {
                let _ = SetForegroundWindow(p.front);
            }
            // The smoke has a window of its own, and nothing is in its way.
            let _ = ShowWindow(p.window.0, SW_HIDE);
        }
        self.leaving.push((p, Instant::now()));
        if self.leaving.len() > 4 {
            self.leaving.remove(0);
        }
    }
    /// The screen of the strip is another one, or has another size. Panels do
    /// not stay where nobody expects them, but the page that did it comes along.
    pub fn moved(&mut self, bar: HWND, s: &mut State, desk: Option<&surface::Desktop>) {
        let again = self.panel.as_ref().is_some_and(|p| p.again);
        self.clear();
        self.leaving.clear();
        self.lost = None;
        if again || crate::system::trial().is_some() {
            self.open(SCREEN, bar, s, desk);
        }
    }
    /// The same panel again before its smoke is gone.
    fn recall(&mut self, kind: usize, s: &mut State, tab: Option<u8>) -> bool {
        let Some(i) = self.leaving.iter().rposition(|(p, _)| p.kind == kind) else {
            return false;
        };
        if !self.leaving[i].0.revive(s, tab) {
            return false;
        }
        let (p, _) = self.leaving.remove(i);
        self.panel = Some(p);
        true
    }
    /// The window goes at once, the smoke behind it takes its time.
    fn disperse(&mut self, p: &mut Panel) {
        self.veil = p
            .veil
            .take()
            .filter(|v| v.mould(false, None))
            .or(self.veil.take());
    }
    /// Runs on every turn of the loop, also while the Bar itself is hidden. True
    /// once, when nothing has been open for a while.
    pub fn settle(&mut self, resting: bool) -> bool {
        let mut calm = false;
        if self
            .veil
            .as_ref()
            .is_some_and(|v| v.gone() || !v.mould(false, None))
        {
            self.veil = None;
        }
        self.tidy = match self.tidy {
            _ if !resting || self.panel.is_some() || !self.leaving.is_empty() => Tidy::Due,
            Tidy::Due => Tidy::At(Instant::now() + Duration::from_secs(3)),
            Tidy::At(t) if Instant::now() >= t => {
                calm = true;
                Tidy::Done
            }
            Tidy::At(t) => Tidy::At(t),
            Tidy::Done => Tidy::Done,
        };
        self.leaving.retain(|(p, since)| {
            !surface::dispersed(p.window.0) && since.elapsed() < Duration::from_millis(1800)
        });
        if self.panel.as_ref().is_some_and(|p| match &p.veil {
            Some(v) => !surface::attached(v.0.0),
            None => p.mist.is_some() && !surface::attached(p.window.0),
        }) {
            self.panel = None;
        }
        calm
    }
    /// Shows this folder in the files that are open. False when they are not.
    pub fn visit(&mut self, dir: &std::path::Path) -> bool {
        let Some(p) = self.panel.as_mut().filter(|p| p.kind == FILES) else {
            return false;
        };
        if p.look.about.is_some() {
            p.leave();
        }
        p.visit(dir.to_owned(), 1.);
        p.dirty();
        true
    }
    /// The files open in this folder the next time.
    pub fn go(&self, dir: Option<std::path::PathBuf>) {
        folders::begin(dir);
    }
    /// A letter that was typed on the desktop is the first one of a search.
    pub fn type_into_start(
        &mut self,
        letter: u32,
        bar: HWND,
        s: &mut State,
        desk: &surface::Desktop,
    ) {
        if !self.panel.as_ref().is_some_and(|p| p.kind == START) {
            self.open(START, bar, s, Some(desk));
        }
        if let Some(p) = self.panel.as_mut().filter(|p| p.kind == START)
            && let Some(letter) = char::from_u32(letter)
        {
            p.query.push(letter);
            p.search(s);
        }
    }
    pub fn open(&mut self, id: usize, bar: HWND, s: &mut State, desk: Option<&surface::Desktop>) {
        // The menu of the tray and the hosts of older versions know the panels by the
        // numbers that the Bar had for them.
        let id = match id {
            1 | 7 => START,
            2 | 3 => DESKS,
            4 => KEEP,
            5 => NEWS,
            6 => TODAY,
            8 => USAGE,
            13 | 14 => FILES,
            id => id,
        };
        if matches!(id, 32 | 33) {
            if let Some(mut panel) = self.panel.take_if(|p| p.automatic) {
                self.disperse(&mut panel);
                if id == 32 {
                    panel.choose(panel.index, s);
                }
            }
            return;
        }
        let auto = matches!(id, 30 | 31);
        if let Some(p) = &mut self.panel {
            if auto && p.automatic {
                p.step(if id == 31 { -1 } else { 1 });
                return;
            }
            if id == p.kind || id == NEWS && p.kind == TODAY && p.look.tab == 1 {
                self.clear();
                return;
            }
            // Another list of the tray that is open.
            if let Some(tab) = kept_tab(id).filter(|_| p.kind == KEEP) {
                if p.look.tab == tab && p.look.about.is_none() {
                    self.clear();
                    return;
                }
                if p.look.about.is_some() {
                    p.leave();
                }
                (p.look.tab, p.look.page, p.focus) = (tab, 0, None);
                p.renew(s);
                p.rebuild(s);
                p.dirty();
                return;
            }
        }
        // The press that opens a panel first takes the keyboard from the one
        // that is open. On its own button that press means close.
        let kind = match id {
            NEWS => TODAY,
            LOOKS | SCREEN | HELLO | 10 => STATUS,
            HELD | SHOTS => KEEP,
            _ => id,
        };
        if self
            .lost
            .take()
            .is_some_and(|(k, t)| k == kind && t.elapsed() < Duration::from_millis(450))
        {
            return;
        }
        self.clear();
        let wish = Wish {
            automatic: auto,
            reverse: id == 31,
            tab: (id == NEWS).then_some(1).or(kept_tab(id)),
            sub: match id {
                LOOKS => 5,
                SCREEN => 4,
                HELLO => 11,
                10 => 3,
                _ => 0,
            },
            subject: None,
        };
        if !auto && self.recall(kind, s, wish.tab) {
            if let Some(p) = &mut self.panel {
                if wish.sub > 0 {
                    p.leaf(wish.sub);
                    p.rebuild(s);
                    p.dirty();
                }
                p.pulse(desk);
            }
            return;
        }
        self.unfold(if auto { SWITCH } else { kind }, bar, s, wish, desk);
    }
    fn unfold(
        &mut self,
        kind: usize,
        bar: HWND,
        s: &mut State,
        wish: Wish,
        desk: Option<&surface::Desktop>,
    ) {
        if let Some(d) = desk {
            // Somebody asks for a panel in the middle of a game.
            d.wake(false);
        }
        match Panel::open(kind, bar, s, wish, desk) {
            Ok(panel) => {
                panel.pulse(desk);
                self.panel = Some(panel)
            }
            Err(_) => s.notice("Không mở được bảng"),
        }
    }
    /// The menu of what is under the hand. It is a new one every time.
    pub fn menu(
        &mut self,
        subject: (Subject, POINT, bool),
        bar: HWND,
        s: &mut State,
        desk: &surface::Desktop,
    ) {
        self.clear();
        self.lost = None;
        s.shelf.refresh();
        let wish = Wish {
            subject: Some(subject),
            ..Default::default()
        };
        self.unfold(MENU, bar, s, wish, Some(desk));
    }
    pub fn update(&mut self, s: &mut State) {
        if let Some(p) = &mut self.panel {
            if p.private != s.share {
                self.clear();
                return;
            }
            p.update(s);
            p.speak(s);
        }
    }
    pub fn message(
        &mut self,
        msg: &MSG,
        s: &mut State,
        volume: &mut Volume,
        desk: Option<&surface::Desktop>,
    ) -> bool {
        if self.leaving.iter().any(|(p, _)| p.window.0 == msg.hwnd) {
            unsafe {
                DispatchMessageW(msg);
            }
            return true;
        }
        if let Some(i) = &mut self.island
            && i.owns(msg.hwnd)
        {
            if let Some(act) = i.message(msg, desk) {
                i.panel.act(act, s, volume, desk);
            }
            return true;
        }
        let Some(p) = &mut self.panel else {
            return false;
        };
        let h = p.window.0;
        // Files that are let go over a panel are kept, as on the strip.
        if h != msg.hwnd || msg.message == WM_DROPFILES {
            return false;
        }
        let mut close = false;
        let mut choose = None;
        let m = p.mist.unwrap_or(0);
        let raw = POINT {
            x: msg.lParam.0 as i16 as i32,
            y: (msg.lParam.0 >> 16) as i16 as i32,
        };
        let x = ((raw.x - m) as f32 / p.scale).floor() as i32;
        let y = ((raw.y - m) as f32 / p.scale).floor() as i32;
        let [wide, high] = p.size();
        let inside = (0..wide).contains(&x) && (0..high).contains(&y);
        let hit = p.hit(x, y);
        let old = (p.index, p.focus);
        let mut act = None;
        let mut lost = false;
        // The smoke of a panel answers the hand like the smoke around it.
        if msg.message == WM_MOUSEMOVE
            && p.mist.is_some()
            && let Some(d) = desk
        {
            let mut at = raw;
            if unsafe { ClientToScreen(h, &mut at) }.as_bool() {
                d.pulse(at);
            }
        }
        unsafe {
            match msg.message {
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    p.paint(dc);
                    let _ = EndPaint(h, &ps);
                }
                AGAIN => {
                    if p.folder.collect() {
                        p.arrived(s);
                    }
                    p.unpack();
                    p.unroll();
                    p.dirty()
                }
                // Somebody listens, or asks for something in words.
                reader::ASKED => {
                    p.unsaid.set(true);
                    while !close && let Some((key, wish)) = p.reader.as_ref().and_then(|r| r.wish())
                    {
                        let (parts, _) = p.parts(s);
                        let Some((_, spot)) = parts.into_iter().find(|p| p.0.key == key) else {
                            continue;
                        };
                        let on = p.at(spot);
                        match (wish, spot) {
                            (reader::Wish::Write(words), None) => p.write_in(&words, s),
                            (reader::Wish::Slide(n), Some(_)) => {
                                if let Some(act) = on {
                                    p.set(act, n.min(100), volume, s);
                                }
                            }
                            (reader::Wish::Focus, Some(i)) if p.kind == SWITCH => {
                                p.goto(p.index / boards::TILES * boards::TILES + i);
                                p.dirty();
                            }
                            (reader::Wish::Focus, Some(_)) => {
                                (p.focus, p.filing.keyed) = (spot, true);
                                p.mould(true);
                            }
                            (reader::Wish::Focus, None) => p.focus = None,
                            (reader::Wish::Press, Some(i)) if p.kind == SWITCH => {
                                let i = p.index / boards::TILES * boards::TILES + i;
                                close = p.choose(i, s);
                            }
                            (reader::Wish::Press, Some(_)) => match on {
                                Some(a @ Act::Mark(_)) if p.kind == FILES => {
                                    p.picks(a);
                                    p.rebuild(s);
                                    p.dirty();
                                }
                                Some(a) => close = p.act(a, s, volume, desk),
                                None => {}
                            },
                            _ => {}
                        }
                    }
                }
                // Left over from before it was called back.
                CANCEL if GetFocus() == h => {}
                CANCEL | WM_CLOSE => {
                    lost = msg.message == CANCEL;
                    close = true;
                }
                WM_TIMER if p.automatic => close = p.last.elapsed() > Duration::from_secs(8),
                WM_MOUSEMOVE if p.scrub.is_some() => p.slide(x, volume, s),
                WM_MOUSEMOVE if p.sink.is_some() && msg.wParam.0 & 1 != 0 => {
                    if let Some(k) = p.sunk(raw.y) {
                        SetCapture(h);
                        surface::pull(h, Some(1. - k));
                    }
                }
                WM_MOUSEMOVE
                    if matches!(p.kind, FILES | KEEP)
                        && msg.wParam.0 & 1 != 0
                        && p.press.is_some()
                        && (x - p.filing.grip.0).abs().max((y - p.filing.grip.1).abs()) > 6 =>
                {
                    p.carry(desk);
                    p.rebuild(s);
                    p.dirty();
                }
                WM_MOUSEMOVE if p.kind != SWITCH => {
                    if hit != p.focus {
                        p.focus = hit;
                        p.filing.keyed = false;
                        p.mould(true);
                    }
                }
                WM_MOUSEMOVE => {
                    if let Some(i) = hit
                        && i != p.index
                    {
                        p.goto(i);
                        p.dirty()
                    }
                }
                // Loose vapour around the panel is outside of it.
                WM_LBUTTONDOWN | WM_RBUTTONDOWN if p.mist.is_some() && !inside => close = true,
                WM_LBUTTONDOWN
                    if let Some(act @ (Act::Level | Act::Light | Act::Voice(_) | Act::Song)) =
                        p.at(hit) =>
                {
                    SetCapture(h);
                    p.press = None;
                    // No value is like this one, so that the first one counts.
                    p.scrub = Some((act, u8::MAX));
                    p.slide(x, volume, s);
                }
                WM_LBUTTONDOWN => {
                    // Where nothing is to be pressed, the panel itself can be taken.
                    let free = hit.is_none() && p.mist.is_some() && p.kind != SWITCH;
                    p.sink = free.then(|| surface::Pull::new(-raw.y as f32));
                    p.press = hit;
                    p.filing.grip = (x, y);
                    p.mould(true);
                }
                WM_LBUTTONUP if p.sink.is_some_and(|p| p.live) => {
                    let part = p.sunk(raw.y).unwrap_or(0.);
                    // Thrown down, or more than half gone.
                    close = p.sink.take().is_some_and(|p| p.stays(part));
                    surface::pull(h, None);
                    if GetCapture() == h {
                        let _ = ReleaseCapture();
                    }
                }
                WM_LBUTTONUP if p.scrub.is_some() => {
                    p.slide(x, volume, s);
                    if let Some((act @ Act::Song, n)) = p.scrub.take() {
                        p.set(act, n, volume, s);
                    }
                    if GetCapture() == h {
                        let _ = ReleaseCapture();
                    }
                    p.rebuild(s);
                    p.dirty();
                }
                WM_LBUTTONUP => {
                    p.sink = None;
                    let down = p.press.take();
                    p.mould(true);
                    if down == hit && p.at(hit).is_some_and(|a| p.picks(a)) {
                        p.rebuild(s);
                        p.dirty();
                    } else if down == hit {
                        act = p.at(hit);
                        choose = hit.filter(|_| p.kind == SWITCH);
                    }
                }
                WM_RBUTTONUP | WM_KEYDOWN
                    if matches!(p.kind, START | FILES | STATUS | TODAY | KEEP | DESKS)
                        && (msg.message == WM_RBUTTONUP || msg.wParam.0 == VK_APPS.0 as usize) =>
                {
                    let of = if msg.message == WM_RBUTTONUP {
                        hit
                    } else {
                        p.focus
                    };
                    match p.at(of) {
                        Some(Act::App(i)) => p.study(i, s),
                        Some(Act::Guest(n)) => {
                            crate::guests::press(n, crate::guests::Press::Right);
                        }
                        Some(act) if !matches!(p.kind, START | FILES) => p.inspect(act, s),
                        _ => {}
                    }
                }
                crate::finger::GLIDE => {
                    let (d, upright) = (msg.wParam.0 as isize, msg.lParam.0 != 0);
                    p.press = None;
                    let deep = p.look.about.is_some();
                    let pages = match p.kind {
                        STATUS => matches!(p.look.sub, 1 | 2 | 10),
                        VITALS => p.look.sub == 8,
                        kind => matches!(kind, START | USAGE | FILES | KEEP | DESKS),
                    };
                    match (p.kind, upright) {
                        // Pushed to the right, a deeper page makes room for the one before.
                        (_, false) if d < 0 && (deep || p.look.sub > 0) => act = Some(Act::Sub(0)),
                        (SWITCH, _) => p.page(d),
                        (TODAY, _) if !deep => p.look.week += d as i32,
                        _ if pages && !deep => p.turn(d, s),
                        // Down is back into the strip.
                        (_, true) if d < 0 => close = true,
                        _ => {}
                    }
                    p.rebuild(s);
                    p.dirty();
                }
                WM_MOUSEWHEEL if p.look.about.is_some() => {}
                WM_MOUSEWHEEL => {
                    let d = if msg.wParam.0 as u32 as i32 > 0 {
                        -1
                    } else {
                        1
                    };
                    match (p.kind, s.level) {
                        (STATUS, _) if matches!(p.look.sub, 1 | 2 | 10) => p.turn(d, s),
                        (STATUS, Some(level)) => {
                            let to = (level as isize - 3 * d).clamp(0, 100) as u8;
                            if let Some(n) = volume.adjust(Some(to)) {
                                s.level = Some(n);
                            }
                        }
                        (START | USAGE | FILES | KEEP | DESKS, _) => p.turn(d, s),
                        (TODAY, _) => p.look.week += d as i32,
                        (SWITCH, _) => p.page(d),
                        _ => {}
                    }
                    p.rebuild(s);
                    p.dirty();
                }
                WM_KEYDOWN
                    if p.kind == FILES
                        && p.look.about.is_none()
                        && p.file_key(msg.wParam.0, msg, s) =>
                {
                    p.rebuild(s);
                    p.dirty();
                }
                WM_KEYDOWN if p.naming() => {
                    p.name_key(msg.wParam.0, msg, s);
                    p.rebuild(s);
                    p.dirty();
                }
                WM_KEYDOWN if let Some(a) = p.shortcut(msg.wParam.0) => act = Some(a),
                WM_KEYDOWN if p.kind != SWITCH => match msg.wParam.0 {
                    8 | 27 if p.kind != MENU && p.look.about.is_some() => act = Some(Act::Sub(0)),
                    27 if !p.query.is_empty() => {
                        p.query.clear();
                        p.search(s);
                    }
                    27 if p.look.sub > 0 => act = Some(Act::Sub(0)),
                    13 if p.secret.is_some() => act = Some(Act::Join),
                    8 if p.secret.is_some() => {
                        if let Some((_, secret)) = &mut p.secret {
                            secret.pop();
                        }
                        p.rebuild(s);
                        p.dirty();
                    }
                    27 => close = true,
                    // The value of a voice belongs to the arrows, its silence to Enter.
                    13 => {
                        act = match p.at(p.focus.or_else(|| p.first())) {
                            Some(Act::Voice(i)) => Some(Act::Hush(i)),
                            a => a,
                        }
                    }
                    8 if p.kind == FILES && p.query.is_empty() => act = Some(Act::Up),
                    8 => {
                        p.query.pop();
                        p.search(s);
                    }
                    way @ (37 | 39) if let Some((act, n)) = p.dial(s) => {
                        let to = if way == 37 {
                            n.saturating_sub(5)
                        } else {
                            n + 5
                        };
                        p.set(act, to.min(100), volume, s);
                    }
                    37 => p.walk(-1, 0),
                    38 => p.walk(0, -1),
                    39 => p.walk(1, 0),
                    40 => p.walk(0, 1),
                    9 => {
                        let n = p.board.spots.len().max(1);
                        let back = GetKeyState(VK_SHIFT.0 as i32) < 0;
                        let next = p.focus.map_or(0, |i| i + if back { n - 1 } else { 1 });
                        p.focus = Some(next % n);
                        p.mould(true);
                    }
                    33 | 34
                        if matches!(p.kind, START | FILES | KEEP | DESKS)
                            && p.look.about.is_none() =>
                    {
                        p.turn(if msg.wParam.0 == 33 { -1 } else { 1 }, s);
                        p.rebuild(s);
                        p.dirty();
                    }
                    _ => {
                        let _ = TranslateMessage(msg);
                    }
                },
                WM_KEYDOWN => match msg.wParam.0 {
                    27 => close = true,
                    13 => choose = Some(p.index),
                    37 => p.step(-1),
                    38 => p.step(-3),
                    39 | 9 => p.step(1),
                    40 => p.step(3),
                    33 => p.page(-1),
                    34 => p.page(1),
                    _ => {
                        let _ = TranslateMessage(msg);
                    }
                },
                WM_CHAR if p.secret.is_some() => {
                    if let Some((_, secret)) = &mut p.secret
                        && let Some(ch) = char::from_u32(msg.wParam.0 as u32)
                        && (' '..='~').contains(&ch)
                    {
                        secret.push(ch);
                        p.rebuild(s);
                        p.dirty();
                    }
                }
                WM_CHAR if p.naming() => {
                    p.name_letter(char::from_u32(msg.wParam.0 as u32));
                    p.rebuild(s);
                    p.dirty();
                }
                WM_CHAR if p.writes() => {
                    p.spell(char::from_u32(msg.wParam.0 as u32));
                    p.rebuild(s);
                    p.dirty();
                }
                WM_CHAR => {
                    if matches!(p.kind, START | FILES | KEEP)
                        && let Some(ch) = char::from_u32(msg.wParam.0 as u32)
                        && !ch.is_control()
                        && p.query.len() < 128
                    {
                        if p.look.about.is_some() {
                            p.leave();
                        }
                        p.query.push(ch);
                        p.search(s);
                    }
                }
                _ => {
                    DispatchMessageW(msg);
                }
            }
        }
        // The panel names what the hand is on.
        if p.kind != SWITCH && old.1 != p.focus && (p.rebuild(s) || p.mist.is_none()) {
            p.dirty();
        }
        if old != (p.index, p.focus) && msg.message != WM_MOUSEMOVE {
            p.pulse(desk);
        }
        if let Some(i) = choose {
            close = p.choose(i, s);
        }
        if let Some(a) = act {
            close = p.act(a, s, volume, desk);
        }
        if close {
            let kind = p.kind;
            self.lost = lost.then(|| (kind, Instant::now()));
            self.clear();
        } else {
            p.speak(s);
        }
        true
    }
}

/// The list of the tray that a page number stands for.
fn kept_tab(id: usize) -> Option<u8> {
    match id {
        HELD => Some(boards::PAPERS),
        SHOTS => Some(boards::PICTURES),
        _ => None,
    }
}
/// Numbers for pictures. Nothing of the person at this machine is in them.
fn sample_usage() -> crate::usage::Usage {
    use crate::usage::{Account, Limit, Reading, Usage};
    let now = crate::usage::now();
    let reading = |a: f32, b: f32, age: i64| Reading {
        at: now - age,
        limits: [(a, 7_900, 300), (b, 270_000, 10_080)].map(|(used, left, minutes)| {
            Some(Limit {
                used,
                resets: now + left,
                minutes,
            })
        }),
    };
    let account = |(i, (name, plan, used)): (usize, (&str, &str, Option<f32>))| Account {
        id: i.to_string(),
        name: name.into(),
        plan: plan.into(),
        active: i == 0,
        reading: used.map(|a| reading(a, a * 0.55, 300 + 4000 * i as i64)),
    };
    Usage {
        codex: [
            ("studio", "plus", Some(18.)),
            ("du.phong.1", "team", Some(4.)),
            ("du.phong.2", "team", Some(35.)),
            ("thu.nghiem", "team", Some(71.)),
            ("ca.nhan", "free", None),
        ]
        .into_iter()
        .enumerate()
        .map(account)
        .collect(),
        claude: Some(reading(36., 52., 700)),
        gravity: true,
    }
}
fn sample_folder(root: &std::path::Path) -> folders::Browser {
    let place = |(glyph, name, room): (&'static str, &str, Option<(u8, &str)>)| folders::Place {
        glyph,
        name: name.into(),
        room: room.map(|(n, left)| (n, left.to_owned())),
        path: format!("X:\\{name}").into(),
    };
    let item = |(name, folder, note, file): (&str, bool, &str, &str)| {
        folders::Item::sample(name, folder, note, root.join(file))
    };
    folders::Browser {
        places: [
            ("\u{e7f4}", "Màn hình", None),
            ("\u{e8a5}", "Tài liệu", None),
            ("\u{e896}", "Tải về", None),
            ("\u{e8b9}", "Ảnh", None),
            ("\u{e8d6}", "Nhạc", None),
            ("\u{e714}", "Video", None),
            ("\u{eda2}", "Ổ C", Some((71, "138 GB"))),
            ("\u{eda2}", "Ổ D", Some((34, "612 GB"))),
        ]
        .map(place)
        .into(),
        dir: "X:\\Tài liệu\\Studio".into(),
        items: [
            ("Bản thảo", true, "24/12/2026", "drivers"),
            ("Khói", true, "22/12/2026", "config"),
            ("Âm thanh", true, "18/12/2026", "spool"),
            ("Ghi chú.txt", false, "4 KB   26/12/2026", "license.rtf"),
            ("Máy tính.exe", false, "48 KB   20/12/2026", "calc.exe"),
            ("Vẽ.exe", false, "1,2 MB   19/12/2026", "charmap.exe"),
        ]
        .map(item)
        .into(),
        ready: Some(true),
        ..Default::default()
    }
}
fn sample_machine() -> crate::system::Machine {
    use crate::system::*;
    let net = |(name, bars, locked, known): (&str, u8, bool, bool)| Net {
        name: name.into(),
        bars,
        locked,
        known,
        on: name == "Aether",
        ..Default::default()
    };
    let gadget = |(name, on, sound, paired): (&str, bool, bool, bool)| Gadget {
        name: name.into(),
        on,
        sound,
        paired,
        ..Default::default()
    };
    let output = |(name, head): (&str, bool)| Output {
        name: name.into(),
        on: !head,
        head,
        ..Default::default()
    };
    Machine {
        wifi: Some(true),
        reach: Reach::Ready,
        nets: [
            ("Aether", 4, true, true),
            ("Studio 08", 3, true, true),
            ("Aether 5G", 3, true, false),
            ("Quán cà phê", 2, false, false),
            ("Tầng 2", 2, true, false),
            ("Khách", 1, true, false),
        ]
        .map(net)
        .into(),
        blue: Some(true),
        gadgets: [
            ("Tai nghe Nocturne", true, true, true),
            ("Loa phòng khách", false, true, true),
            ("Chuột", false, false, true),
            ("Bàn phím", false, false, true),
        ]
        .map(gadget)
        .into(),
        outputs: [("Loa của máy", false), ("Tai nghe Nocturne", true)]
            .map(output)
            .into(),
        light: Some(64),
        mode: Some(1),
        rates: vec![60, 165],
        rate: 165,
        sizes: vec![[1920, 1200], [1680, 1050], [1440, 900]],
        size: [1920, 1200],
        ..Default::default()
    }
}
/// Icons that every Windows has, in place of those of somebody.
fn sample_guests() -> Vec<Choice> {
    let n: usize = std::env::args()
        .find_map(|a| a.strip_prefix("--guests=")?.parse().ok())
        .unwrap_or(4);
    let names = [
        "Đồng bộ",
        "Nhạc",
        "Bàn phím",
        "Lá chắn",
        "Trò chuyện",
        "Máy ảo",
    ];
    let kinds = [IDI_SHIELD, IDI_INFORMATION, IDI_APPLICATION, IDI_WARNING];
    (0..n)
        .map(|i| {
            let face = crate::guests::Face::sample(kinds[i % 4]).map(std::sync::Arc::new);
            Choice::new(names[i % 6], Target::Guest(face))
        })
        .collect()
}
fn sample_boot() -> Vec<crate::startup::Item> {
    use crate::startup::{Item, Place};
    [
        ("Studio", true, None, false),
        ("Trò chuyện", true, None, false),
        ("Âm nhạc", true, None, false),
        ("Lá chắn", true, Some("Giữ để bảo vệ máy và game"), false),
        ("Đám mây", true, Some("Cần quyền quản trị"), false),
        ("Trình duyệt", false, None, false),
        ("Máy ảo", false, None, true),
        ("Xưởng ảnh", false, None, false),
        ("Ghi chú", false, None, false),
    ]
    .map(|(name, on, fixed, gone)| Item {
        place: Place::Own,
        key: name.into(),
        name: name.into(),
        app: name.into(),
        on,
        fixed,
        gone,
        line: String::new(),
    })
    .into()
}
fn sample_vitals() -> crate::vitals::Vitals {
    use crate::vitals::*;
    let wave = |a: f32, b: f32, c: f32| {
        let point = |i: usize| {
            let x = i as f32;
            let v = a + b * (x * 0.31 + c).sin() + b * 0.7 * (x * 0.77 + c * 2.).sin();
            v.clamp(1., 100.) as u8
        };
        (0..SPAN).map(point).collect::<Vec<_>>()
    };
    let task = |(name, cpu, mb): (&str, u32, u64)| Task {
        name: name.into(),
        cpu,
        gpu: 0,
        memory: mb << 20,
        count: 1 + mb as u32 / 90,
    };
    let apps: Vec<_> = [
        ("Trình duyệt", 64, 1840),
        ("Studio", 31, 920),
        ("Trợ lý", 12, 760),
        ("Windows", 8, 540),
        ("Âm nhạc", 9, 310),
        ("Defender", 2, 290),
        ("Trò chuyện", 3, 240),
        ("Tệp", 4, 160),
        ("Aether", 9, 24),
    ]
    .map(task)
    .into();
    let mut first = crate::ledger::Weigh {
        used: 6 << 30,
        after: 184,
        processes: 171,
        apps: apps.clone(),
        ..Default::default()
    };
    for (a, less) in first
        .apps
        .iter_mut()
        .zip([1130u64, 0, 420, 20, 310, 0, 0, 160, 0])
    {
        a.memory -= less << 20;
    }
    first.apps.retain(|a| a.memory > 0);
    Vitals {
        apps,
        first: Some(first),
        kernel: 1380 << 20,
        processes: 214,
        lines: [
            wave(24., 13., 0.),
            wave(47., 1.4, 1.),
            wave(12., 9., 2.),
            wave(38., 27., 4.),
        ],
        ram: (15 << 30, 32 << 30),
        down: 2_400_000,
        up: 310_000,
        disk: 5_100_000,
        cell: Some(Cell {
            power: -8100,
            minutes: Some(320),
        }),
        tasks: [
            ("Trình duyệt", 64, 1840),
            ("Studio", 31, 920),
            ("Âm nhạc", 9, 310),
            ("Tệp", 4, 160),
            ("System", 3, 90),
        ]
        .map(task)
        .into(),
        own: (165, 48 << 20, 9),
        uptime: 41_000,
        ready: true,
    }
}
/// One panel over the picture of a desktop, for looking at it without a window.
pub(super) fn preview(
    dc: HDC,
    kind: usize,
    [x, y, right, _]: [i32; 4],
    dpi: u32,
    scene: u8,
    studio: Option<&material::Offscreen>,
) {
    let arg = |key: &str| std::env::args().find_map(|a| a.strip_prefix(key).map(str::to_owned));
    let now = Instant::now();
    let mut s = State {
        indexed: true,
        level: Some(arg("--level=").and_then(|v| v.parse().ok()).unwrap_or(56)),
        battery: Some(82),
        time: "09:41".into(),
        date: "Thứ bảy   ·   26 tháng 12".into(),
        ..Default::default()
    };
    s.links.now = crate::links::Links {
        net: Some("Aether".into()),
        bars: Some(4),
        bluetooth: Some(true),
    };
    if arg("--empty").is_none() {
        s.song = "Nocturne".into();
        s.playing = true;
        s.track_info.artist = "Studio".into();
        (s.track_info.position, s.track_info.length) = (83, 214);
        for t in [
            "482 913",
            "Gặp ở cổng phía bắc lúc 13:00",
            "https://rust-lang.org/learn",
            "18% của 240",
        ] {
            s.add_clip(t.into());
        }
        s.toast = None;
        for (id, app, title, body) in [
            (
                1,
                "Ngân hàng",
                "Xác nhận giao dịch",
                "Mã OTP của bạn là 482913, có hiệu lực trong 2 phút",
            ),
            (
                2,
                "Outlook",
                "Minh Anh",
                "Bản thiết kế tuần này đã xong, bạn xem giúp nhé",
            ),
            (
                3,
                "Outlook",
                "Studio 08",
                "Lịch họp thứ hai đổi sang 10 giờ",
            ),
        ] {
            s.inbox.demo_toast(
                inbox::windows_feed::Toast {
                    id,
                    time: 134_112_200_000_000_000,
                    app_id: String::new(),
                    app: app.into(),
                    title: title.into(),
                    body: body.into(),
                },
                now,
            );
        }
    }
    s.usage = sample_usage();
    if arg("--running").is_some() {
        s.start_secs = 1500;
        s.countdown.start(now, 1034);
    }
    let root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join("System32");
    let folder = root.clone();
    let source: Vec<_> = if kind == START {
        [
            ("Ghi chú", "notepad.exe"),
            ("Máy tính", "calc.exe"),
            ("Terminal", "cmd.exe"),
            ("PowerShell", "WindowsPowerShell\\v1.0\\powershell.exe"),
            ("Bản đồ ký tự", "charmap.exe"),
            ("Âm thanh", "sndvol.exe"),
            ("Bàn phím", "osk.exe"),
            ("Dọn dẹp đĩa", "cleanmgr.exe"),
            ("Điều khiển", "control.exe"),
            ("Kết nối từ xa", "mstsc.exe"),
            ("Phóng đại", "Magnify.exe"),
            ("Quản lý tác vụ", "Taskmgr.exe"),
            ("Theo dõi hiệu năng", "perfmon.exe"),
            ("Thông tin hệ thống", "msinfo32.exe"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, file))| {
            let path = root.join(file).to_string_lossy().into_owned();
            let target = if i < 5 {
                Target::Pin(i)
            } else {
                Target::App(path)
            };
            Choice::new(name, target)
        })
        .collect()
    } else {
        ["Aether Smoke", "Ghi chú"]
            .map(|n| Choice::new(n, Target::App(String::new())))
            .into()
    };
    let about = arg("--about=").map(|n| sample_about(&n));
    let mist = studio.map(|_| material::Vapor::margin(dpi as f32 / 96.));
    let mut p = Panel::blank(Window(HWND(0)), kind, HWND(0), 1., mist);
    p.source = source;
    p.query = arg("--query=").unwrap_or_default();
    p.look = Look {
        bridge: true,
        tab: arg("--tab=").and_then(|v| v.parse().ok()).unwrap_or(0),
        sub: arg("--sub=").and_then(|v| v.parse().ok()).unwrap_or(0),
        guests: sample_guests()
            .iter()
            .map(|g| (0, g.name.clone()))
            .collect(),
        machine: sample_machine(),
        vitals: sample_vitals(),
        light: ["Trình duyệt", "Studio", "Trợ lý", "Âm nhạc", "Trò chuyện"]
            .map(String::from)
            .into(),
        boot: sample_boot(),
        undo: 2,
        services: [
            ("Tìm kiếm", "Tìm tệp trong Windows chậm hơn", true),
            ("Máy in", "Không in được, kể cả ra PDF", true),
            ("Bonjour", "iTunes và AirPlay không thấy thiết bị", false),
        ]
        .map(|(name, loses, runs)| crate::startup::Service { name, loses, runs })
        .into(),
        blown: match std::env::args().any(|a| a == "--blown") {
            true => vec![("Xưởng ảnh".into(), 1310 << 20, false)],
            false => vec![],
        },
        voices: [
            ("Trình duyệt", 72, false),
            ("Nhạc", 46, false),
            ("Windows", 24, true),
        ]
        .map(|(n, l, m)| (n.to_owned(), l, m))
        .into(),
        secret: arg("--secret=").map(|n| ("Aether 5G".into(), n.parse().unwrap_or(0))),
        face: about
            .as_ref()
            .filter(|a| !a.desk && a.sign.is_empty())
            .map(|_| 4),
        about,
        ..Default::default()
    };
    p.pins = [
        "notepad.exe",
        "calc.exe",
        "cmd.exe",
        "WindowsPowerShell\\v1.0\\powershell.exe",
        "charmap.exe",
    ]
    .map(|f| root.join(f).to_string_lossy().into_owned())
    .into();
    p.holding.own = p.source.len();
    p.filter();
    keeping::sample_panel(&mut p, &mut s, &folder);
    p.rebuild(&s);
    p.look.scene = scene;
    p.look.screens = arg("--screens=").map_or(vec![], |n| (0..n.len()).map(|i| i == 1).collect());
    p.look.trial = arg("--trial=").and_then(|v| v.parse().ok());
    // The day and the hour that the clock of the preview shows.
    p.look.today = [2026, 12, 26];
    if kind == FILES {
        p.folder = sample_folder(&root);
        p.entries();
        let marks = arg("--marks=").and_then(|v| v.parse().ok());
        p.pose(marks.unwrap_or(0), arg("--naming="));
        p.rebuild(&s);
    }
    if p.look.sub == 10 {
        p.source = sample_guests();
        p.visible = (0..p.source.len()).collect();
        p.forget();
    }
    if kind == ISLAND {
        let dip = dpi as f32 / 96.;
        p.say(
            island::sample(&arg("--island=").unwrap_or_default(), &s, now),
            dip,
        );
        let [w, h] = boards::island_size(&p.look);
        let left = (island::CANVAS[0] - w) / 2;
        p.body = Some([left, 0, left + w, h]);
    }
    if matches!(kind, FILES | TODAY) && p.look.about.is_none() {
        p.look.about = arg("--about=").map(|n| sample_about(&n));
    }
    p.focus = arg("--focus=").and_then(|v| v.parse().ok());
    let hint = p.at(p.focus).map_or("", |a| boards::caption(a, &s));
    hint.clone_into(&mut p.look.hint);
    p.board = compose(kind, &p.look, &s);
    unsafe {
        let [wide, high] = p.board.size;
        p.scale = (right - x) as f32 / wide as f32;
        let [w, h] = [wide, high].map(|v| (v as f32 * p.scale).round() as i32);
        let moving = std::env::args().any(|a| a.starts_with("--reveal="));
        if let Some(g) = studio
            && let Some(m) = p.mist
        {
            let window = [(x - m) as f32, (y - m) as f32];
            let m = m + g.reach();
            let size = [w + 2 * m, h + 2 * m];
            let at = [(x - m) as f32, (y - m) as f32];
            // On its way the smoke takes along what is written on it.
            let mut note = moving.then(|| Layer::new(w, h).ok()).flatten();
            if let Some(note) = &mut note {
                note.output().fill(0);
                p.paint(note.dc);
                let _ = GdiFlush();
            }
            let place = [x as f32, y as f32, w as f32, h as f32];
            let ink = note.as_mut().map(|n| (&*n.output(), place));
            if let Ok(pixels) = g.sheet(size, at, p.plates(window, true), ink) {
                let _ = surface::lay(dc, [x - m, y - m, size[0], size[1]], &pixels);
            }
        }
        if moving {
            return;
        }
        let save = SaveDC(dc);
        let _ = SetViewportOrgEx(dc, x, y, None);
        p.paint(dc);
        let _ = RestoreDC(dc, save);
    }
}
/// Menus for pictures: of the desktop, of a window, of a program, of a file.
fn sample_about(what: &str) -> boards::About {
    use boards::{About, Item};
    use menu::Deed::*;
    let page = |title: &str, places, items: Vec<Item>| About {
        title: title.into(),
        desk: false,
        places,
        items,
        sign: "",
    };
    let item = |glyph, word: &str, deed| Item(glyph, word.into(), deed);
    match what {
        "net" => About {
            sign: "\u{e701}",
            ..page(
                "Studio 08",
                false,
                vec![
                    item("\u{e701}", "Nối", Link),
                    item("\u{e74d}", "Quên mạng", Forget),
                ],
            )
        },
        "window" => page(
            "Bản đồ ký tự",
            true,
            vec![
                item("\u{e8a7}", "Mở thêm cửa sổ", Another),
                item("\u{e718}", "Ghim vào dock", Pin),
                item("\u{e7f4}", "Sang màn hình kia", Screen),
                item("\u{e8bb}", "Đóng", Close),
            ],
        ),
        "pin" => page(
            "Ghi chú",
            false,
            vec![
                item("\u{e7c4}", "Danh sách việc", Front(0)),
                item("\u{e7c4}", "Bản thảo", Front(1)),
                item("\u{e8a7}", "Mở thêm cửa sổ", Another),
                item("\u{e7ef}", "Quyền quản trị", Admin),
                item("\u{e838}", "Nơi chứa", Where),
                item("\u{e77a}", "Bỏ khỏi dock", Pin),
            ],
        ),
        "app" => page(
            "Bản đồ ký tự",
            false,
            vec![
                item("\u{e8a7}", "Mở", Open),
                item("\u{e7ef}", "Quyền quản trị", Admin),
                item("\u{e718}", "Ghim vào dock", Pin),
                item("\u{e838}", "Nơi chứa", Where),
            ],
        ),
        "file" => page(
            "Máy tính.exe",
            false,
            vec![
                item("\u{e8a7}", "Mở", Open),
                item("\u{e7ac}", "Mở bằng", With),
                item("\u{e8c8}", "Chép", Copy),
                item("\u{e8c6}", "Cắt", Cut),
                item("\u{e8ac}", "Đổi tên", Name),
                item("\u{e74d}", "Bỏ vào thùng rác", Throw),
                item("\u{e7b8}", "Giữ trong khay", Keep),
                item("\u{e71b}", "Chép đường dẫn", Path),
                item("\u{e838}", "Hiện trong Explorer", Where),
            ],
        ),
        _ => About {
            desk: true,
            ..Default::default()
        },
    }
}
/// Place of a panel in a preview, before anything of it is drawn.
pub(super) fn outline(kind: usize, anchor: (i32, i32), width: i32, dpi: u32) -> [i32; 4] {
    let s = State {
        usage: sample_usage(),
        ..Default::default()
    };
    let arg = |key: &str| std::env::args().find_map(|a| a.strip_prefix(key).map(str::to_owned));
    let look = Look {
        bridge: true,
        about: arg("--about=").map(|n| sample_about(&n)),
        ..Default::default()
    };
    let board = compose(kind, &look, &s);
    let dip = dpi as f32 / 96.;
    // The menu lies where the hand was, or above what it is about.
    if kind == MENU
        && let Some(at) = arg("--menu-at=")
        && let Some((x, y)) = at.split_once(':')
        && let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>())
    {
        let [w, h] = board
            .size
            .map(|v| (v as f32 * panel_scale(dpi)).round() as i32);
        return [x, y, x + w, y + h];
    }
    let floor = anchor.1 - (GAP * dip).round() as i32;
    let [wide, high] = board.size;
    if kind == ISLAND {
        let [w, h] = [wide, high].map(|v| (v as f32 * panel_scale(dpi)).round() as i32);
        let (x, y) = ((width - w) / 2, (8. * dip) as i32);
        return [x, y, x + w, y + h];
    }
    let k = panel_scale(dpi).min((floor - 12) as f32 / high as f32);
    let [w, h] = [wide, high].map(|v| (v as f32 * k).round() as i32);
    let margin = (20. * dip) as i32;
    let x = (anchor.0 - w / 2).clamp(margin, width - margin - w);
    [x, floor - h, x + w, floor]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start_prefers_recent_then_alphabetical() {
        let s = State {
            apps: vec![
                Entry::new("Phóng đại", "Ứng dụng", Action::Open("zoom.lnk".into())),
                Entry::new("Âm thanh", "Ứng dụng", Action::Open("audio.lnk".into())),
                Entry::new("Tệp", "Ứng dụng", Action::Open("files.lnk".into())),
            ],
            recent: vec![Action::Open("files.lnk".into())],
            ..Default::default()
        };
        let choices = applications(&s);
        assert_eq!(
            choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["Tệp", "Âm thanh", "Phóng đại"]
        );
        assert!(rank("phong dai", &fold(&choices[2].name)).is_some());
    }
}
