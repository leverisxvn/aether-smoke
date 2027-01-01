//! One smoke volume, one small fluid and every panel made from them.
//! No readback or full-desktop DIB on the interactive path.
//!
//! The expensive part (rays through the volume) runs on a slow clock with a
//! constant budget per second. The part that answers the hand (fluid, light,
//! panels) is cheap and runs at the rate of the display.
use super::*;
#[path = "condensate.rs"]
mod condensate;
pub use condensate::{Drift, Plate, SCENES};
#[path = "flight.rs"]
mod flight;
use condensate::{Engine, MARGIN, Mass, Note, Pipeline, REACH};
pub use flight::Ghost;
use std::{cell::Cell, cell::RefCell, rc::Rc};
use windows::Win32::Graphics::DirectComposition::*;
use windows::core::w;
/// Puts a visual on top of the ones already there. With no reference, "above"
/// means above nothing, which is the very bottom.
fn stack(root: &IDCompositionVisual, visual: &IDCompositionVisual) -> Result<()> {
    unsafe { root.AddVisual(visual, false, None)? };
    Ok(())
}
struct Ink {
    ready: Cell<bool>,
    /// The GPU may still read what was written last. More than one is only
    /// made when that happens.
    uploads: RefCell<Vec<ID3D11Texture2D>>,
    visual: IDCompositionVisual,
    fade: IDCompositionEffectGroup,
    area: RECT,
    surface: IDCompositionSurface,
    /// The same for the smoke, which takes the ink along when it moves.
    twin: Option<(ID3D11Texture2D, ViewRef)>,
}
impl Ink {
    /// Lets the ink move with the smoke. `corner` is where it lies then.
    fn note(&self, corner: [f32; 2]) -> Option<Note> {
        let (_, view) = self.twin.as_ref().filter(|_| self.ready.get())?;
        let r = self.area;
        Some(Note {
            view: view.clone(),
            area: [
                corner[0] + r.left as f32,
                corner[1] + r.top as f32,
                (r.right - r.left) as f32,
                (r.bottom - r.top) as f32,
            ],
        })
    }
    fn follow(&mut self, dev: &ID3D11Device) -> Result<()> {
        let (w, h) = (
            self.area.right - self.area.left,
            self.area.bottom - self.area.top,
        );
        let t = Texture::new(dev, (w as u32, h as u32), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        self.twin = Some((t.tex, t.srv));
        Ok(())
    }
    fn new(
        dev: &ID3D11Device,
        comp: &IDCompositionDevice,
        root: &IDCompositionVisual,
        area: RECT,
    ) -> Result<Self> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        ensure!(w > 0 && h > 0, "ink area");
        unsafe {
            let surface = comp.CreateSurface(
                w as u32,
                h as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let visual = comp.CreateVisual()?;
            visual.SetOffsetX2(area.left as f32)?;
            visual.SetOffsetY2(area.top as f32)?;
            visual.SetContent(&surface)?;
            let fade = comp.CreateEffectGroup()?;
            visual.SetEffect(&fade)?;
            stack(root, &visual)?;
            Ok(Self {
                ready: Cell::new(false),
                uploads: RefCell::new(vec![Self::staging(dev, w as u32, h as u32)?]),
                area,
                surface,
                visual,
                fade,
                twin: None,
            })
        }
    }
    fn staging(dev: &ID3D11Device, w: u32, h: u32) -> Result<ID3D11Texture2D> {
        let mut upload = None;
        unsafe {
            dev.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut upload),
            )?;
        }
        Ok(upload.unwrap())
    }
    /// A texture to write to, without waiting for a frame of smoke that the GPU
    /// has not finished. That wait is longer than one frame of the icons.
    fn upload(
        &self,
        ctx: &ID3D11DeviceContext,
    ) -> Result<(ID3D11Texture2D, D3D11_MAPPED_SUBRESOURCE)> {
        const MOST: usize = 4;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        let mut list = self.uploads.borrow_mut();
        let hurry = D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32;
        unsafe {
            for item in list.iter() {
                match ctx.Map(item, 0, D3D11_MAP_WRITE, hurry, Some(&mut mapped)) {
                    Ok(()) => return Ok((item.clone(), mapped)),
                    Err(e) if e.code() == DXGI_ERROR_WAS_STILL_DRAWING => {}
                    Err(e) => return Err(e.into()),
                }
            }
            let next = if list.len() < MOST {
                let RECT {
                    left,
                    top,
                    right,
                    bottom,
                } = self.area;
                let (w, h) = ((right - left) as u32, (bottom - top) as u32);
                list.push(Self::staging(&ctx.GetDevice()?, w, h)?);
                list[list.len() - 1].clone()
            } else {
                list[0].clone()
            };
            ctx.Map(&next, 0, D3D11_MAP_WRITE, 0, Some(&mut mapped))?;
            Ok((next, mapped))
        }
    }
    // `r` is in the coordinates of `area`. The upload texture is reused, so
    // the driver's transient pool does not grow with every hover.
    fn copy(&self, ctx: &ID3D11DeviceContext, r: RECT, mut dib: Layer) -> Result<()> {
        let region = RECT {
            left: r.left - self.area.left,
            top: r.top - self.area.top,
            right: r.right - self.area.left,
            bottom: r.bottom - self.area.top,
        };
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        unsafe {
            let (upload, mapped) = self.upload(ctx)?;
            for (i, row) in dib
                .output()
                .chunks_exact(2 * w as usize)
                .take(h as usize)
                .enumerate()
            {
                let dst = mapped.pData.cast::<u8>().add(i * mapped.RowPitch as usize);
                std::ptr::copy_nonoverlapping(row.as_ptr().cast::<u8>(), dst, w as usize * 4);
            }
            ctx.Unmap(&upload, 0);
            dib.recycle_ink();
            let whole = D3D11_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: w as u32,
                bottom: h as u32,
                back: 1,
            };
            let to = |tex: &ID3D11Texture2D, x: i32, y: i32| {
                let (x, y) = (x as u32, y as u32);
                ctx.CopySubresourceRegion(tex, 0, x, y, 0, &upload, 0, Some(&whole));
            };
            if let Some((twin, _)) = &self.twin {
                to(twin, region.left, region.top);
            }
            write(&self.surface, Some(region), |tex, pt| {
                to(tex, pt.x, pt.y);
                Ok(())
            })?;
        }
        self.ready.set(true);
        Ok(())
    }
}
// A UI thread has at most one Desktop. Keep the D3D context between
// opens, but never retain an HWND or its visuals in the device cache.
type Shared = (Rc<Pipeline>, IDCompositionDevice);
thread_local! {
    static DEVICE: RefCell<Option<Shared>> = const { RefCell::new(None) };
}
fn shared() -> Result<Shared> {
    DEVICE.with_borrow_mut(|slot| unsafe {
        if let Some(pair) = slot.as_ref()
            && pair.0.dev.GetDeviceRemovedReason().is_ok()
            && !pair.0.outdone()
        {
            return Ok(pair.clone());
        }
        *slot = None;
        let pipe = Rc::new(Pipeline::new()?);
        crate::journal::once(&format!("smoke on {}", pipe.name));
        let dx: IDXGIDevice = pipe.dev.cast()?;
        let comp: IDCompositionDevice = DCompositionCreateDevice(&dx)?;
        let pair = (pipe, comp);
        *slot = Some(pair.clone());
        Ok(pair)
    })
}
// Marks are retained in the compositor. A hover only changes the size and
// position of a few visuals, even when the display runs at 240 Hz.
struct Stamp {
    visual: IDCompositionVisual,
    scale: IDCompositionScaleTransform,
}
impl Stamp {
    fn mount(
        comp: &IDCompositionDevice,
        root: &IDCompositionVisual,
        surface: &IDCompositionSurface,
    ) -> Result<Self> {
        unsafe {
            let visual = comp.CreateVisual()?;
            let scale = comp.CreateScaleTransform()?;
            visual.SetTransform(&scale)?;
            visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            visual.SetContent(surface)?;
            stack(root, &visual)?;
            Ok(Self { visual, scale })
        }
    }
    fn place(&self, x: f32, y: f32, d: f32) -> Result<()> {
        unsafe {
            self.scale.SetScaleX2(d / 80.)?;
            self.scale.SetScaleY2(d / 80.)?;
            self.visual.SetOffsetX2(x - d * 0.5)?;
            self.visual.SetOffsetY2(y - d * 0.5)?;
        }
        Ok(())
    }
}
struct Station {
    mist: Stamp,
    opacity: IDCompositionEffectGroup,
    icon: Stamp,
    color: Option<(Stamp, IDCompositionEffectGroup)>,
    last: std::cell::Cell<([f32; 4], f32)>,
}

fn write(
    s: &IDCompositionSurface,
    region: Option<RECT>,
    draw: impl FnOnce(&ID3D11Texture2D, POINT) -> Result<()>,
) -> Result<()> {
    unsafe {
        let mut pt = POINT::default();
        let dx: IDXGISurface = s.BeginDraw(region.as_ref().map(std::ptr::from_ref), &mut pt)?;
        let result = match dx.cast::<ID3D11Texture2D>() {
            Ok(tex) => draw(&tex, pt),
            Err(e) => Err(e.into()),
        };
        drop(dx);
        s.EndDraw()?;
        result?;
    }
    Ok(())
}

/// Place of the dock among the plates of the desktop.
pub const DOCK: usize = 4;
/// What one sees of a panel. It is larger than the panel, so that the smoke has
/// somewhere to go, and every click goes through it to what lies under it.
struct Cloud(HWND);
impl Cloud {
    fn open(under: HWND, reach: i32) -> Result<Self> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(under, &mut r)? };
        Self::over(RECT {
            left: r.left - reach,
            top: r.top - reach,
            right: r.right + reach,
            bottom: r.bottom + reach,
        })
    }
    fn over(r: RECT) -> Result<Self> {
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m == WM_ERASEBKGND {
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        unsafe {
            let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
            let class = w!("AetherCloud");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: module.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                class,
                w!("Aether Cloud"),
                WS_POPUP,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                None,
                None,
                module,
                None,
            );
            ensure!(h.0 != 0, "Aether cloud");
            let this = Self(h);
            SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)?;
            Ok(this)
        }
    }
    /// Right below this window, and above all the others.
    fn under(&self, window: HWND) {
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe {
            if SetWindowPos(self.0, window, 0, 0, 0, 0, keep).is_err() {
                self.rise();
            }
        }
    }
    /// Above everything, before what lies under it goes.
    fn rise(&self) {
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe {
            let _ = SetWindowPos(self.0, HWND_TOPMOST, 0, 0, 0, 0, keep);
        }
    }
    /// Right under the window that takes the hand, wherever that is by now.
    fn show(&self, under: HWND, shown: bool) {
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let _ = if shown {
                SetWindowPos(self.0, under, 0, 0, 0, 0, keep | SWP_SHOWWINDOW)
            } else {
                SetWindowPos(
                    self.0,
                    None,
                    0,
                    0,
                    0,
                    0,
                    keep | SWP_NOZORDER | SWP_HIDEWINDOW,
                )
            };
        }
    }
}
impl Drop for Cloud {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
/// A panel with a window of its own, made of the desktop's smoke.
struct Sheet {
    window: HWND,
    target: IDCompositionTarget,
    _root: IDCompositionVisual,
    field: IDCompositionSurface,
    ink: Ink,
    corner: [f32; 2],
    body: Mass,
    /// The light under the hand, last, and the ones it has left behind. Each
    /// stays where it is: a light that travels is always late.
    glow: Vec<Mass>,
    want: [Plate; 2],
    /// Where another page of ink comes in from, -1 to 1, until it is there.
    turn: Drift,
    /// Nothing is on it, and that has been drawn.
    blank: bool,
    /// Its picture is one of smoke, with the ink in it, and this many seconds old.
    loose: bool,
    age: f32,
    /// Last, because the others let go of it first.
    cloud: Cloud,
}
impl Sheet {
    /// Nothing of it can be seen: the last of the smoke is thinner than one step
    /// of grey.
    fn empty(&self) -> bool {
        self.body.reveal.value < if self.want[0].shown { 0.002 } else { 0.012 }
    }
    /// It is smoke on its way in or out.
    fn drifts(&self) -> bool {
        self.body.reveal.value < 1. && (self.want[0].shown || !self.empty())
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            let _ = self.target.SetRoot(None);
        }
    }
}
/// The smoke on another screen. It is worked out for the desktop, and here it is
/// only drawn once more.
struct Twin {
    window: HWND,
    size: [i32; 2],
    map: [f32; 3],
    target: IDCompositionTarget,
    root: IDCompositionVisual,
    /// Eight megabytes on most screens, which are given back while windows hide it.
    field: Option<IDCompositionSurface>,
    /// Nothing is there yet, or what is there is old: it wants all of it.
    fresh: bool,
    covered: bool,
    /// Seconds since any of it was drawn.
    age: f32,
    /// Which half comes next, when they take turns.
    lower: bool,
}
/// What the desktop shows of the smoke in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    Nothing,
    /// The rows around the hand.
    Band,
    /// One of two halves that take turns, because nothing moves fast.
    Half,
    All,
}
/// What another screen shows of it in the same frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Share {
    Nothing,
    /// The rows that the desktop shows.
    Same,
    /// One of its own halves.
    Half,
    All,
}
/// Both screens do not fit into one frame of a fast display, so the one without the
/// hand gets the frames that the other one has left over, and only half of it at a
/// time. Its smoke is slow enough for that. `hand` says it is on that other screen,
/// `age` how long that has been still.
/// `beat` is how long a frame lasts when none is late.
fn share(shown: Shown, hand: bool, crowd: bool, [age, beat]: [f32; 2], strain: f32) -> Share {
    let pace = if crowd { 34. } else { 68. } * (1. - 0.55 * strain);
    match shown {
        // At rest there is time for both, and they do the same.
        Shown::Half => Share::Same,
        Shown::Nothing if hand => Share::Nothing,
        Shown::Band if hand => Share::Same,
        Shown::All if hand => Share::All,
        // A slow display has time for both in every frame.
        _ if beat > ROOMY => match shown {
            Shown::All => Share::All,
            _ => Share::Nothing,
        },
        // Whatever happens, it never stands still.
        Shown::All if age < 4. / pace => Share::Nothing,
        _ if age + beat * 0.5 < 1. / pace => Share::Nothing,
        _ => Share::Half,
    }
}
/// How far the graphics chip falls behind, from 0 to 1. One that has just woken up
/// runs slowly for half a second. The room is drawn less often then, and as well as
/// ever, so that whatever the hand is on keeps the pace of the display.
fn strain(took: f32, beat: f32) -> f32 {
    ((took / beat - 1.08) / 0.25).clamp(0., 1.)
}
/// How often the room is drawn in a second, if it should be `want` times. On a fast
/// display at least every other frame is free for something else. 84 times are every
/// other frame at 165 Hz, but would be all of them at 120 Hz.
fn often(want: f32, beat: f32, strain: f32) -> f32 {
    let most = if beat < ROOMY { 0.5 / beat } else { want };
    want.min(most) * (1. - 0.3 * strain)
}
/// The rows that belong to a frame while the room is drawn in parts, or nothing when
/// it is the turn of the hand.
fn slice(n: i32, parts: i32, height: i32, hand: bool) -> Option<[i32; 2]> {
    let i = match hand {
        true if n % 2 == 0 => return None,
        true => n / 2 % parts,
        false => n % parts,
    };
    Some([height * i / parts, height * (i + 1) / parts])
}
/// What a graphics chip has shown to be too much for it. Waking up is over in half
/// a second and does not count. It is not asked again for a minute or so, since
/// everybody sees the frames that such a question costs.
#[derive(Default)]
struct Fatigue {
    late: f32,
    level: f32,
    /// Every other frame of a fast display is enough for now. Sixty that come evenly
    /// look better than ninety that do not.
    tired: bool,
    /// How many times it was asked for more in vain.
    vain: i32,
}
impl Fatigue {
    fn step(&mut self, strain: f32, dt: f32) {
        let late = strain > 0.6;
        self.late = (self.late + if late { dt } else { -dt }).clamp(0., 1.2);
        // Each failure makes the next try come later.
        let rest = 0.008 / (1 << (self.vain - 1).clamp(0, 3)) as f32;
        self.level += if late && self.late > 0.8 {
            dt
        } else {
            -rest * dt
        };
        self.level = self.level.clamp(0., 1.);
        if !self.tired && self.level > 0.4 {
            (self.tired, self.level) = (true, 0.6);
            (self.late, self.vain) = (0., self.vain + 1);
        }
        self.tired &= self.level > 0.3;
    }
}
/// Seconds between two frames that are enough for all the smoke on two screens.
const ROOMY: f32 = 0.0125;
/// The upper or the lower half of a picture. The strip is in the lower one.
fn half(height: i32, lower: bool) -> [i32; 2] {
    let cut = height * 11 / 20;
    if lower { [cut, height] } else { [0, cut] }
}
impl Drop for Twin {
    fn drop(&mut self) {
        unsafe {
            let _ = self.target.SetRoot(None);
        }
    }
}
impl Twin {
    fn open(
        comp: &IDCompositionDevice,
        window: HWND,
        size: [i32; 2],
        map: [f32; 3],
    ) -> Result<Self> {
        unsafe {
            let target = comp.CreateTargetForHwnd(window, true)?;
            let root = comp.CreateVisual()?;
            target.SetRoot(&root)?;
            let mut this = Self {
                window,
                size,
                map,
                target,
                root,
                field: None,
                fresh: true,
                covered: false,
                age: 0.,
                lower: false,
            };
            this.show(comp)?;
            Ok(this)
        }
    }
    fn show(&mut self, comp: &IDCompositionDevice) -> Result<()> {
        if self.field.is_none() {
            let [w, h] = self.size.map(|v| v as u32);
            let (format, alpha) = (DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_IGNORE);
            unsafe {
                let field = comp.CreateSurface(w, h, format, alpha)?;
                self.root.SetContent(&field)?;
                self.field = Some(field);
            }
            self.fresh = true;
        }
        Ok(())
    }
    fn hide(&mut self) {
        self.field = None;
        unsafe {
            let _ = self.root.SetContent(None);
        }
    }
    /// The rows here that show these rows of the desktop.
    fn rows(&self, r: RECT) -> RECT {
        let [k, side, from] = self.map;
        let row = |y: i32| (y as f32 - from) / k;
        let col = |x: i32| (x as f32 - side) / k;
        let w = self.size[0];
        // The desktop may show less of the smoke at its sides than this screen.
        let (left, right) = (col(r.left), col(r.right));
        let left = if r.left == 0 { 0. } else { left };
        RECT {
            left: (left.floor() as i32).clamp(0, w - 1),
            top: (row(r.top).floor() as i32).clamp(0, self.size[1] - 1),
            right: (right.ceil() as i32).clamp(1, w),
            bottom: (row(r.bottom).ceil() as i32).clamp(1, self.size[1]),
        }
    }
    /// `part` are the rows that the desktop shows of the smoke in this frame.
    fn draw(
        &mut self,
        engine: &Engine,
        (shown, part): (Shown, Option<RECT>),
        crowd: bool,
        [dt, beat]: [f32; 2],
        strain: f32,
    ) -> Result<()> {
        self.age += dt;
        if self.covered {
            return Ok(());
        }
        let Some(field) = &self.field else {
            return Ok(());
        };
        let share = share(shown, engine.aside, crowd, [self.age, beat], strain);
        let part = match share {
            _ if self.fresh => None,
            Share::Nothing => return Ok(()),
            Share::Same => part.map(|r| self.rows(r)),
            Share::Half => {
                let [top, bottom] = half(self.size[1], self.lower);
                self.lower = !self.lower;
                Some(RECT {
                    left: 0,
                    top,
                    right: self.size[0],
                    bottom,
                })
            }
            Share::All => None,
        };
        (self.fresh, self.age) = (false, 0.);
        write(field, part, |tex, pt| {
            let at = POINT {
                x: pt.x - part.map_or(0, |r| r.left),
                y: pt.y - part.map_or(0, |r| r.top),
            };
            engine.echo(tex, at, self.size, part, self.map)
        })
    }
}
/// What a small panel says and where: the middle, the top, half of the width of
/// the words, and the height.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tip {
    pub words: String,
    pub at: [f32; 4],
}
impl Tip {
    /// Widest words, in layout units.
    pub const MOST: f32 = 236.;
}
/// Words on the small panel, or on their way out of it.
struct Word {
    text: String,
    /// Half of its width.
    half: f32,
    power: Drift,
}
/// Where the small panel is and what it says.
struct Label {
    body: Mass,
    x: Drift,
    half: Drift,
    rows: [f32; 2],
    want: Option<Tip>,
    words: Vec<Word>,
}
/// The small panel that names what the hand is on. Panel and words are one
/// picture, so that neither can be anywhere without the other.
struct Tag {
    visual: IDCompositionVisual,
    field: IDCompositionSurface,
    size: (u32, u32),
    label: Label,
    /// Pictures of words, which are few and come again and again.
    known: std::collections::HashMap<String, (ViewRef, [f32; 2])>,
    blank: bool,
}
impl Label {
    fn new() -> Self {
        Self {
            body: Mass::quick(),
            x: Drift::default(),
            half: Drift::default(),
            rows: [0.; 2],
            want: None,
            words: vec![],
        }
    }
    /// How strong each of the words is. Two names on top of each other are none:
    /// the new one waits until the old one has gone, and until it has room.
    fn powers(&self, scale: f32) -> Vec<f32> {
        let last = self.words.len().saturating_sub(1);
        let old = |w: &Word| w.power.value.clamp(0., 1.);
        let left = self.words[..last].iter().map(old).fold(0., f32::max);
        let power = |(i, w): (usize, &Word)| {
            let k = old(w) * self.ink();
            if i < last {
                return k * k;
            }
            let room = (self.half.value - w.half) / (Tag::SIDE * scale);
            let free = ((room - 0.55) / 0.35).clamp(0., 1.);
            k * free * (1. - left).powi(3)
        };
        self.words.iter().enumerate().map(power).collect()
    }
    /// They are the last to come and the first to go.
    fn ink(&self) -> f32 {
        let k = ((self.body.reveal.value - 0.66) / 0.3).clamp(0., 1.);
        k * k * (3. - 2. * k)
    }
    fn settled(&self) -> bool {
        self.body.settled()
            && self.x.velocity.abs() < 2.
            && self.half.velocity.abs() < 2.
            && self.words.len() < 2
            && self.words.iter().all(|w| w.power.value > 0.99)
    }
    fn step(&mut self, scale: f32, dt: f32, snap: bool) {
        let mut plate = Plate {
            radius: 10. * scale,
            density: 0.95,
            morph: true,
            ..Default::default()
        };
        if let Some(tip) = &self.want {
            let [x, top, half, high] = tip.at;
            // It forms where it is wanted. Once it is there, it goes along with
            // the hand and takes the size of the next words on the way.
            let cut = snap || self.body.reveal.value < 0.03;
            self.x.sample(x, dt, 34., cut);
            // Room for longer words is there before they are.
            let room = half + Tag::SIDE * scale;
            let rate = if room > self.half.value { 60. } else { 26. };
            self.half.sample(room, dt, rate, cut);
            self.rows = [top, top + high];
            plate.shown = true;
            if self.words.last().is_none_or(|w| w.text != tip.words) {
                // The hand may come back before the old words have gone.
                let old = self.words.iter().position(|w| w.text == tip.words);
                let word = old.map(|i| self.words.remove(i)).unwrap_or(Word {
                    text: tip.words.clone(),
                    half,
                    power: Drift::default(),
                });
                self.words.push(word);
                if self.words.len() > 3 {
                    self.words.remove(0);
                }
            }
            if cut {
                self.words.drain(..self.words.len() - 1);
            }
        }
        let last = self.words.len().saturating_sub(1);
        for (i, w) in self.words.iter_mut().enumerate() {
            let rate = if i == last { 38. } else { 75. };
            w.power
                .sample((i == last) as u8 as f32, dt, rate, snap && i == last);
        }
        let mut i = 0;
        self.words.retain(|w| {
            i += 1;
            i > last || w.power.value > 0.02
        });
        let [top, bottom] = self.rows;
        plate.area = [
            self.x.value - self.half.value,
            top,
            self.x.value + self.half.value,
            bottom,
        ];
        self.body.set(plate.area);
        self.body.follow(&plate, dt, snap);
    }
}
impl Tag {
    /// Room beside the words, and around the panel, in layout units.
    const SIDE: f32 = 12.;
    const ROOM: f32 = MARGIN + 26.;
    fn new(comp: &IDCompositionDevice, root: &IDCompositionVisual, scale: f32) -> Result<Self> {
        let size = [Tip::MOST + 2. * Self::SIDE, 28.];
        let [w, h] = size.map(|v| ((v + 2. * Self::ROOM) * scale).ceil() as u32);
        unsafe {
            let field = comp.CreateSurface(
                w,
                h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let visual = comp.CreateVisual()?;
            visual.SetOffsetX2(-4000.)?;
            visual.SetContent(&field)?;
            stack(root, &visual)?;
            Ok(Self {
                visual,
                field,
                size: (w, h),
                label: Label::new(),
                known: Default::default(),
                blank: true,
            })
        }
    }
    fn draw(&mut self, engine: &Engine) -> Result<()> {
        let label = &self.label;
        let empty = label.body.reveal.value < 0.002;
        if empty && self.blank {
            return Ok(());
        }
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let [top, bottom] = label.rows;
        let corner = [
            (label.x.value - w * 0.5).floor(),
            ((top + bottom - h) * 0.5).floor(),
        ];
        let notes: Vec<_> = label
            .words
            .iter()
            .zip(label.powers(engine.scale))
            .filter_map(|(word, power)| {
                let (view, [w, h]) = self.known.get(&word.text)?;
                let note = Note {
                    view: view.clone(),
                    area: [
                        (label.x.value - w * 0.5).round(),
                        ((top + bottom - h) * 0.5).round(),
                        *w,
                        *h,
                    ],
                };
                Some((note, power))
            })
            .collect();
        let words: Vec<_> = notes.iter().map(|(n, p)| (n, *p)).collect();
        write(&self.field, None, |tex, pt| {
            engine.tag(tex, pt, self.size, corner, &label.body, &words)
        })?;
        unsafe {
            self.visual.SetOffsetX2(corner[0])?;
            self.visual.SetOffsetY2(corner[1])?;
        }
        self.blank = empty;
        Ok(())
    }
}
/// The light on what the hand is on. It never travels: it comes up in the new
/// place while it goes out in the old one, however fast the hand is.
fn light_up(glow: &mut Vec<Mass>, mut want: Plate, dt: f32, snap: bool) {
    want.morph = true;
    if want.shown && !glow.last().is_some_and(|m| m.close(&want.area)) {
        let old = glow.iter().position(|m| m.close(&want.area));
        let next = old.map_or_else(Mass::glint, |i| glow.remove(i));
        glow.push(next);
        if glow.len() > 5 {
            glow.remove(0);
        }
    }
    let last = glow.len().saturating_sub(1);
    for (i, m) in glow.iter_mut().enumerate() {
        let away = Plate::default();
        m.follow(if i == last { &want } else { &away }, dt, snap);
    }
    glow.retain(|m| m.here() || m.reveal.value > 0.003);
}
pub struct Vapor {
    engine: Engine,
    tag: Tag,
    /// Which half of the screen was drawn last, when they take turns.
    turn: Option<bool>,
    /// Seconds since all of the screen was drawn.
    whole: f32,
    /// Which half comes next while the hand is on another screen.
    lower: bool,
    /// Seconds since any of the room was drawn.
    since: f32,
    /// There is a picture of the room that nobody has seen yet.
    ready: bool,
    /// How long a frame lasts when none is late, in seconds.
    pub beat: f32,
    /// How long the last ones took.
    took: f32,
    /// The share of them that came late.
    missed: f32,
    fatigue: Fatigue,
    /// Since when the light around the hand is the same.
    dark: f32,
    /// Around the hand, while a part of the room is drawn as well.
    patch: Option<RECT>,
    /// Which part of a whole picture comes next.
    slice: i32,
    /// Windows wants to save the battery. The hand is followed all the same.
    pub thrift: bool,
    /// Saves power, which slows the room down.
    pub saver: bool,
    root: IDCompositionVisual,
    stations: Vec<Option<Station>>,
    mist: Option<IDCompositionSurface>,
    comp: IDCompositionDevice,
    target: IDCompositionTarget,
    /// The room itself. Given back while windows hide it, as on the other screens.
    field: Option<IDCompositionSurface>,
    ground: IDCompositionVisual,
    /// It is a new one, which wants all of the picture.
    bare: bool,
    /// Windows hide it, and there is none.
    shut: bool,
    /// A panel in the hand, and how much of it there is. No window means the one that
    /// is on its way in.
    pull: Option<(HWND, f32)>,
    ink: Vec<Ink>,
    fades: Vec<Drift>,
    // The one that is open and the one that still disperses.
    sheets: Vec<Sheet>,
    /// Windows that are on their way as smoke.
    flight: Option<flight::Flight>,
    /// The other screens.
    twins: Vec<Twin>,
    last: Instant,
    opened: Instant,
    frames: isize,
    dock_frames: Cell<isize>,
    h: HWND,
}
impl Vapor {
    /// Gives back what the driver kept for shaders and uploads of panels that
    /// are closed now. It takes some again when it needs it.
    pub fn trim(&self) {
        use windows::Win32::Graphics::Dxgi::IDXGIDevice3;
        unsafe {
            for ink in self.ink.iter().chain(self.sheets.iter().map(|s| &s.ink)) {
                ink.uploads.borrow_mut().clear();
            }
            // Surfaces of panels are gone for the compositor after one more commit.
            let _ = self.comp.Commit();
            self.engine.pipe.ctx.ClearState();
            self.engine.pipe.ctx.Flush();
            if let Ok(dev) = self.engine.pipe.dev.cast::<IDXGIDevice3>() {
                dev.Trim();
            }
        }
    }
    /// The smoke comes out of the lamp, or goes into it.
    pub fn breathe(&mut self, there: bool) {
        self.engine.inhales = there;
    }
    /// Night, and then the first light.
    pub fn ignite(&mut self) {
        self.engine.ignite();
    }
    /// Where the light of each scene has been carried to.
    pub fn carried(&mut self, to: [[f32; 2]; SCENES.len()]) {
        self.engine.carried(to);
    }
    /// A hand there would be on the light.
    pub fn shines(&self, at: [f32; 2]) -> bool {
        self.engine.shines(at)
    }
    pub fn grab(&mut self, at: [f32; 2]) -> bool {
        self.engine.grab(at)
    }
    pub fn haul(&mut self, at: [f32; 2]) {
        self.engine.haul(at);
    }
    pub fn drop_light(&mut self, home: bool) -> [[f32; 2]; SCENES.len()] {
        self.engine.drop_light(home)
    }
    /// A window that somebody drags over the desktop, in its pixels.
    pub fn tow(&mut self, area: Option<[f32; 4]>) {
        self.engine.tow(area);
    }
    pub fn towed(&self) -> bool {
        self.engine.towed()
    }
    /// Nothing of it is there yet.
    pub fn hold(&mut self) {
        (self.engine.breath, self.engine.inhales) = (0., true);
    }
    pub fn breathes(&self) -> bool {
        self.engine.breathes()
    }
    /// The screens hang on another graphics chip now.
    pub fn outdone(&self) -> bool {
        self.engine.pipe.outdone()
    }
    pub fn discard_device() {
        // What has been let go of is really gone after one more commit. Without it the
        // compositor keeps the surfaces, and they keep the device.
        if let Some((pipe, comp)) = DEVICE.with_borrow_mut(Option::take) {
            unsafe {
                let _ = comp.Commit();
                let _ = comp.WaitForCommitCompletion();
                pipe.ctx.ClearState();
                pipe.ctx.Flush();
            }
        }
    }
    pub fn new(h: HWND, size: [i32; 2], scale: f32, scene: u8, areas: &[RECT]) -> Result<Self> {
        unsafe {
            let (pipe, comp) = shared()?;
            let target = comp.CreateTargetForHwnd(h, true)?;
            let root = comp.CreateVisual()?;
            let bg = comp.CreateVisual()?;
            let field = comp.CreateSurface(
                size[0] as u32,
                size[1] as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_IGNORE,
            )?;
            bg.SetContent(&field)?;
            stack(&root, &bg)?;
            let ink = areas
                .iter()
                .map(|&area| Ink::new(&pipe.dev, &comp, &root, area))
                .collect::<Result<Vec<_>>>()?;
            let tag = Tag::new(&comp, &root, scale)?;
            target.SetRoot(&root)?;
            let now = Instant::now();
            Ok(Self {
                tag,
                turn: None,
                whole: 0.,
                lower: false,
                beat: 1. / 60.,
                took: 1. / 60.,
                missed: 0.,
                fatigue: Fatigue::default(),
                slice: 0,
                patch: None,
                dark: 0.,
                thrift: false,
                since: 0.,
                ready: false,
                saver: false,
                engine: Engine::new(pipe, size.map(|v| v as f32), scale, scene as usize),
                root,
                stations: vec![],
                mist: None,
                comp,
                target,
                field: Some(field),
                ground: bg,
                bare: true,
                pull: None,
                shut: false,
                fades: vec![Drift::default(); ink.len()],
                ink,
                sheets: vec![],
                flight: None,
                twins: vec![],
                last: now,
                opened: now,
                frames: 0,
                dock_frames: Default::default(),
                h,
            })
        }
    }
    fn dock_surface(&self, image: &mut Layer) -> Result<IDCompositionSurface> {
        unsafe {
            let surface = self.comp.CreateSurface(
                80,
                80,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let _ = windows::Win32::Graphics::Gdi::GdiFlush();
            let pixels = image.output();
            anyhow::ensure!(pixels.len() == 80 * 80, "dock texture");
            write(&surface, None, |dest, pt| {
                let b = D3D11_BOX {
                    left: pt.x as u32,
                    top: pt.y as u32,
                    front: 0,
                    right: pt.x as u32 + 80,
                    bottom: pt.y as u32 + 80,
                    back: 1,
                };
                self.engine.pipe.ctx.UpdateSubresource(
                    dest,
                    0,
                    Some(&b),
                    pixels.as_ptr().cast(),
                    320,
                    0,
                );
                Ok(())
            })?;
            Ok(surface)
        }
    }
    pub fn mount_dock(
        &mut self,
        pinned: Option<&mut [Option<DockArt>]>,
        tasks: &mut [Option<DockArt>],
        mask: &mut Layer,
    ) -> Result<()> {
        if self.mist.is_none() {
            self.mist = Some(self.dock_surface(mask)?);
        }
        // Slots 0..9 are stable. Only replace the window art after a task change.
        unsafe {
            let first = if pinned.is_some() {
                0
            } else {
                self.stations.len().min(9)
            };
            for item in self.stations.drain(first..).flatten() {
                if let Some((color, _)) = item.color {
                    self.root.RemoveVisual(&color.visual)?;
                }
                self.root.RemoveVisual(&item.icon.visual)?;
                self.root.RemoveVisual(&item.mist.visual)?;
            }
            for slot in pinned
                .unwrap_or_default()
                .iter_mut()
                .chain(tasks.iter_mut())
            {
                let Some(layer) = slot else {
                    self.stations.push(None);
                    continue;
                };
                let art = self.dock_surface(&mut layer.image)?;
                let mist = Stamp::mount(&self.comp, &self.root, self.mist.as_ref().unwrap())?;
                let opacity = self.comp.CreateEffectGroup()?;
                opacity.SetOpacity2(0.)?;
                mist.visual.SetEffect(&opacity)?;
                let icon = Stamp::mount(&self.comp, &self.root, &art)?;
                let color = if let Some(raw) = &mut layer.color {
                    let plane = Stamp::mount(&self.comp, &self.root, &self.dock_surface(raw)?)?;
                    let alpha = self.comp.CreateEffectGroup()?;
                    alpha.SetOpacity2(0.)?;
                    plane.visual.SetEffect(&alpha)?;
                    Some((plane, alpha))
                } else {
                    None
                };
                self.stations.push(Some(Station {
                    color,
                    mist,
                    opacity,
                    icon,
                    last: std::cell::Cell::new(([0.; 4], 0.)),
                }));
            }
            let _ = SetPropW(
                self.h,
                w!("Aether.Dock.Visuals"),
                HANDLE(self.stations.iter().flatten().count() as isize),
            );
        }
        Ok(())
    }
    /// Puts an icon in front of the others, as one that is in somebody's hand.
    pub fn lift(&self, slot: usize) -> Result<()> {
        if let Some(Some(item)) = self.stations.get(slot) {
            let color = item.color.as_ref().map(|c| &c.0.visual);
            for visual in [Some(&item.icon.visual), color].into_iter().flatten() {
                unsafe { self.root.RemoveVisual(visual)? };
                stack(&self.root, visual)?;
            }
        }
        Ok(())
    }
    pub fn retained(&self, slot: usize) -> bool {
        self.stations.get(slot).is_some_and(Option::is_some)
    }
    /// `weight`: how dense the smoke is that stays behind it.
    pub fn place(&self, slot: usize, pos: [f32; 4], weight: f32) -> Result<bool> {
        let Some(Some(item)) = self.stations.get(slot) else {
            return Ok(false);
        };
        if item.last.get() == (pos, weight) {
            return Ok(false);
        }
        let [x, y, d, energy] = pos;
        let [size, low, strength] = DockArt::fog(energy, weight);
        item.icon.place(x, y, d)?;
        if strength > 0. {
            item.mist.place(x, y + d * low, d * size)?;
        }
        unsafe {
            item.opacity.SetOpacity2(strength)?;
            if let Some((color, alpha)) = &item.color {
                if energy > 0.25 {
                    color.place(x, y, d)?;
                }
                alpha.SetOpacity2(DockArt::reveal(energy))?;
            }
        }
        item.last.set((pos, weight));
        Ok(true)
    }
    pub fn flush_dock(&self) -> Result<()> {
        unsafe {
            self.comp.Commit()?;
            let count = self.dock_frames.get().wrapping_add(1);
            self.dock_frames.set(count);
            let _ = SetPropW(
                self.h,
                w!("Aether.Dock.CommitUs"),
                HANDLE(self.opened.elapsed().as_micros() as isize),
            );
            let _ = SetPropW(self.h, w!("Aether.Dock.Frames"), HANDLE(count));
        }
        Ok(())
    }
    /// The text of an area stands somewhere else now: it comes back from nothing
    /// instead of jumping.
    pub fn rewrite(&mut self, i: usize) {
        if let Some(f) = self.fades.get_mut(i) {
            *f = Drift::default();
        }
    }
    /// The clock has moved, and its date with it.
    pub fn move_widgets(&mut self, areas: &[RECT]) -> Result<()> {
        for (i, (piece, area)) in self.ink.iter_mut().zip(areas).enumerate().take(1) {
            unsafe {
                piece.visual.SetOffsetX2(area.left as f32)?;
                piece.visual.SetOffsetY2(area.top as f32)?;
            }
            if piece.area != *area {
                self.fades[i] = Drift::default();
            }
            piece.area = *area;
        }
        Ok(())
    }
    /// With `aside` the hand is on another screen that shows this place.
    pub fn touch(&mut self, x: f32, y: f32, aside: bool) {
        self.engine.touch(x, y, aside);
    }
    /// The windows on the other screens: size, and where their pixels lie here.
    pub fn twins(&mut self, list: impl Iterator<Item = (HWND, [i32; 2], [f32; 3])>) {
        let mut old = std::mem::take(&mut self.twins);
        for (window, size, map) in list {
            let known = |t: &Twin| t.window == window && t.size == size;
            match old.iter().position(known) {
                Some(i) => {
                    let mut t = old.swap_remove(i);
                    t.fresh |= t.map != map;
                    t.map = map;
                    self.twins.push(t);
                }
                None => self.twins.extend(Twin::open(&self.comp, window, size, map)),
            }
        }
    }
    /// Windows have been hiding it for a while. Its picture is as large as all the
    /// rest of the smoke, and where the chip has no memory of its own it takes ours.
    pub fn retire(&mut self, window: HWND) {
        if window == self.h {
            (self.field, self.shut, self.bare) = (None, true, false);
            unsafe {
                let _ = self.ground.SetContent(None);
            }
        }
        for t in self.twins.iter_mut().filter(|t| t.window == window) {
            t.hide();
        }
        unsafe {
            let _ = SetPropW(window, w!("Aether.Vapor.Retired"), HANDLE(1));
        }
        self.trim();
    }
    /// The surface of the desktop itself, which may have to be made again.
    fn floorplan(&mut self) -> Result<IDCompositionSurface> {
        if let Some(field) = &self.field {
            return Ok(field.clone());
        }
        let [w, h] = self.engine.size.map(|v| v as u32);
        let (format, alpha) = (DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_IGNORE);
        let field = unsafe { self.comp.CreateSurface(w, h, format, alpha)? };
        unsafe { self.ground.SetContent(&field)? };
        self.field = Some(field.clone());
        self.bare = true;
        Ok(field)
    }
    /// Windows hide all of it, or do so no more.
    pub fn cover(&mut self, window: HWND, covered: bool) {
        if !covered {
            unsafe {
                let _ = RemovePropW(window, w!("Aether.Vapor.Retired"));
            }
        }
        if window == self.h && !covered {
            self.shut = false;
            let _ = self.floorplan();
        }
        for t in self.twins.iter_mut().filter(|t| t.window == window) {
            t.fresh |= t.covered && !covered;
            t.covered = covered;
            if !covered {
                let _ = t.show(&self.comp);
            }
        }
    }
    /// Another screen still waits for its first picture.
    pub fn awaited(&self) -> bool {
        self.bare || self.twins.iter().any(|t| t.fresh && !t.covered)
    }
    pub fn leave(&mut self) {
        self.engine.leave();
    }
    pub fn active(&self) -> bool {
        self.engine.active()
    }
    pub fn lively(&self) -> bool {
        self.engine.lively()
            || self.pull.is_some()
            || self.flight.as_ref().is_some_and(|f| f.moves())
            || !self.tag.label.settled()
            || self.sheets.iter().any(|s| {
                s.turn.value != 0. || !s.body.settled() || s.glow.iter().any(|m| !m.settled())
            })
    }
    /// A panel comes or goes. That is short, and shows every missing frame.
    pub fn moving(&self) -> bool {
        self.pull.is_some()
            || self.flight.as_ref().is_some_and(|f| f.moves())
            || self.sheets.iter().any(|s| s.body.reveal.velocity != 0.)
    }
    /// What the hand is on, if it is on anything that has a name.
    pub fn tip(&mut self, tip: Option<Tip>) {
        self.tag.label.want = tip;
    }
    /// How wide these words are, if there is a picture of them already.
    pub fn says(&self, words: &str) -> Option<f32> {
        self.tag.known.get(words).map(|k| k.1[0])
    }
    pub fn word(&mut self, words: &str, pixels: &[u32], size: (u32, u32)) -> Result<()> {
        if self.tag.known.len() > 40 {
            let tag = &mut self.tag;
            tag.known
                .retain(|k, _| tag.label.words.iter().any(|w| w.text == *k));
        }
        let view = self.engine.pipe.picture(pixels, size)?;
        let size = [size.0 as f32, size.1 as f32];
        self.tag.known.insert(words.to_owned(), (view, size));
        Ok(())
    }
    /// Whether a panel stands anywhere between `from` and `to` at this height.
    pub fn covers(&self, [from, to]: [f32; 2], y: f32) -> bool {
        self.sheets.iter().map(|s| &s.want[0]).any(|p| {
            let [l, t, r, b] = p.area;
            p.shown && l < to && from < r && t < y && y < b
        })
    }
    pub fn owns(&self, window: HWND) -> bool {
        self.sheets.iter().any(|s| s.window == window)
    }
    /// Depth of the cold smoke along the bottom of the screen.
    pub fn floor(&mut self, height: f32) {
        self.engine.level = height;
    }
    /// Something heavy has left. The smoke draws back by this part, then returns.
    pub fn relieve(&mut self, part: f32) {
        self.engine.relief = (self.engine.relief + part).min(0.42);
    }
    pub fn corner(&self, window: HWND) -> Option<[f32; 2]> {
        self.sheets
            .iter()
            .find(|s| s.window == window)
            .map(|s| s.corner)
    }
    /// A panel is open, or the drop at the top is there.
    pub fn has_sheet(&self) -> bool {
        self.flight.is_some()
            || self
                .sheets
                .iter()
                .any(|s| s.want[0].shown || s.body.reveal.value > 0.)
    }
    /// Windows go away as smoke, or places for them gather out of it. `on` is that part
    /// of the desktop on the screen.
    pub fn fly(
        &mut self,
        on: RECT,
        area: [f32; 4],
        ghosts: Vec<Ghost>,
        mouth: [f32; 2],
        out: bool,
    ) -> Result<()> {
        self.flight = None;
        let pipe = &self.engine.pipe;
        let mut flight = flight::Flight::open(pipe, &self.comp, on, area, ghosts, mouth, out)?;
        // It covers the windows before they go, not one frame later.
        flight.draw(pipe, 0.)?;
        unsafe { self.comp.Commit()? };
        self.flight = Some(flight);
        Ok(())
    }
    /// A screen goes under cold smoke, and the places for its windows gather in it.
    /// `floor`: where the strip begins. `below`: the window in the hand lies above that.
    pub fn shroud(
        &mut self,
        on: RECT,
        area: [f32; 4],
        ghosts: Vec<Ghost>,
        ([mouth, hand], floor): ([[f32; 2]; 2], f32),
        below: Option<HWND>,
    ) -> Result<()> {
        self.flight = None;
        let pipe = &self.engine.pipe;
        let mut flight = flight::Flight::open(pipe, &self.comp, on, area, ghosts, mouth, false)?;
        flight.cover(floor, hand, below);
        flight.draw(pipe, 0.)?;
        unsafe { self.comp.Commit()? };
        self.flight = Some(flight);
        Ok(())
    }
    pub fn shrouds(&self) -> bool {
        self.flight.as_ref().is_some_and(|f| f.covers())
    }
    /// The same screen with other places. False when there is no smoke over it.
    pub fn reshape(&mut self, ghosts: Vec<Ghost>) -> bool {
        let pipe = &self.engine.pipe;
        let flight = self.flight.as_mut().filter(|f| f.covers());
        flight.is_some_and(|f| f.shape(pipe, ghosts).is_ok())
    }
    pub fn point(&mut self, hand: [f32; 2], chosen: Option<usize>) {
        if let Some(f) = &mut self.flight {
            f.point(hand, chosen);
        }
    }
    pub fn take_in(&mut self, ghost: Option<Ghost>, to: [f32; 2]) -> bool {
        let pipe = &self.engine.pipe;
        let flight = self.flight.as_mut().filter(|f| f.covers());
        flight.is_some_and(|f| f.take_in(pipe, ghost, to).is_ok())
    }
    /// The window for that place is there, or all of them are.
    pub fn land(&mut self, i: Option<usize>) {
        if let Some(f) = &mut self.flight {
            match i {
                Some(i) => f.land(i),
                None => f.land_all(),
            }
        }
    }
    pub fn flies(&self) -> bool {
        self.flight.is_some()
    }
    pub fn play(&mut self, playing: bool, beat: f32) {
        self.engine.playback = playing as u8 as f32;
        self.engine.beat = beat;
    }
    pub fn burst(&mut self, at: [f32; 2], power: f32, rise: f32) {
        self.engine.burst(at, power, rise);
    }
    pub fn emit(&mut self, source: Option<([f32; 2], f32)>) {
        self.engine.emit(source);
    }
    pub fn change(&mut self, scene: u8, from: [f32; 2]) {
        self.engine.change(scene as usize, from);
    }
    pub fn calm(&mut self, area: [f32; 4]) {
        self.engine.calm(area);
    }
    pub fn digits(&mut self, pixels: &[u32], size: (u32, u32), area: [f32; 4]) -> Result<()> {
        self.engine.digits(pixels, size.0, size.1, area)
    }
    fn area([left, top, right, bottom]: [i32; 4]) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }
    /// What has to be drawn in this frame, or nothing for all of it.
    fn part(&mut self, motion: bool, dt: f32) -> Option<RECT> {
        let [w, h] = self.engine.size.map(|v| v as i32);
        let rows = |[top, bottom]: [i32; 2]| RECT {
            left: 0,
            top,
            right: w,
            bottom,
        };
        let turn = self.turn.take();
        self.patch = None;
        self.whole += dt;
        self.engine.rays = true;
        self.engine.rows = None;
        // Not after a pause, and not in the modes that are slow already.
        if !motion || self.frames < 4 || dt > 0.08 {
            self.whole = 0.;
            return None;
        }
        if !self.engine.active() && !self.lively() && self.engine.playback == 0. {
            // At rest nothing moves by a whole pixel between two frames, so the
            // two halves of the screen take turns. The strip is in the lower one.
            let lower = turn != Some(true);
            self.turn = Some(lower);
            // Light is only worked out for the half that will be shown.
            self.engine.rows = Some(half(h, !lower));
            return Some(rows(half(h, lower)));
        }
        // A fast display shows the hand in every frame and the rest of the room
        // about sixty times a second, or in every other frame while a new scene
        // spreads or the clock gathers.
        let busy = self.engine.busy();
        let parts = self.slices();
        if parts > 1 && !self.engine.aside {
            // One frame is for the hand and the next one for a part of the room. What
            // is drawn now was lit in the last frame, so light is one step ahead.
            let hand = self.engine.band();
            let turn = |n: i32| slice(n, parts, h, hand.is_some());
            self.slice = (self.slice + 1) % (2 * parts);
            let of_hand = hand.map(|[_, top, _, bottom]| [top, bottom]);
            self.engine.rows = turn(self.slice + 1).or(of_hand);
            self.patch = hand.map(Self::area);
            self.whole = 0.;
            return match turn(self.slice) {
                Some(part) => Some(rows(part)),
                None => self.patch.take(),
            };
        }
        let rest = {
            // Far from the hand smoke only drifts, unless the room itself slides.
            let far = (28. + 0.3 * self.engine.slide()).min(52.);
            often(if busy { 84. } else { far }, self.beat, self.strain())
        };
        self.dark += dt;
        let band = self.engine.band();
        let show = self.whole + dt * 0.5 >= 1. / rest || band.is_none();
        if show {
            self.whole = 0.;
        }
        // Between two whole pictures the light is worked out around the hand every
        // time, above it in the first frame and below it in the last one.
        let last = self.whole + dt * 2.5 >= 1. / rest;
        self.engine.rows = band
            .map(|[_, top, _, bottom]| [if show { 0 } else { top }, if last { h } else { bottom }]);
        if !show && let Some(band) = band {
            // The frame that shows all of the smoke does not work out its light as
            // well. That is done by the ones in between.
            // Around the hand that is every other frame of a fast display.
            let fresh = self.beat < ROOMY && self.dark < 1.5 * self.beat;
            self.engine.rays = self.whole + dt * 1.5 < 1. / rest && (last || !fresh);
            if self.engine.rays {
                self.dark = 0.;
            }
            return Some(Self::area(band));
        }
        self.dark = 0.;
        None
    }
    fn strain(&self) -> f32 {
        let now = strain(self.took, self.beat).max(0.5 * self.fatigue.level);
        if self.thrift { 1. } else { now }
    }
    /// In how many parts a whole picture is drawn. A screen with four times the
    /// pixels, or a chip with half the speed, gets the same smoke a part at a time.
    fn slices(&self) -> i32 {
        // Fewer frames come first. This is for a chip that is late even then.
        1 + (((self.fatigue.level - 0.6) / 0.4).max(0.) * 2.99) as i32
    }
    /// The chip cannot follow a fast display.
    pub fn tired(&self) -> bool {
        self.fatigue.tired
    }
    /// The rows of the desktop itself. While the hand is on another screen, that one
    /// has the time for a whole picture and this one for half of it.
    fn mine(&mut self, (shown, part): (Shown, Option<RECT>), beat: f32) -> Option<Option<RECT>> {
        let away = self.engine.aside
            && self.frames > 4
            && beat < ROOMY
            && self.twins.iter().any(|t| !t.covered && !t.fresh);
        match shown {
            Shown::Nothing => None,
            Shown::Band if away => None,
            Shown::All if away => {
                let [w, h] = self.engine.size.map(|v| v as i32);
                let [top, bottom] = half(h, self.lower);
                self.lower = !self.lower;
                Some(Some(RECT {
                    left: 0,
                    top,
                    right: w,
                    bottom,
                }))
            }
            _ => Some(part),
        }
    }
    /// Without `sky` only the panels are drawn: a window hides the rest.
    pub fn draw(&mut self, motion: bool, plates: &[Plate], full: bool, sky: bool) -> Result<()> {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        self.took += (dt.min(0.05) - self.took) * 0.15;
        if motion {
            // One frame in fifteen that comes late is seen, although it hardly changes
            // how long they take on the whole.
            let late = (dt > 1.4 * self.beat) as u8 as f32;
            self.missed += (late - self.missed) * 0.05;
            let worst = strain(self.took, self.beat).max(self.missed * 9.);
            self.fatigue.step(worst, dt.min(0.05));
        }
        let strain = if motion { self.strain() } else { 0. };
        // The cold smoke of the room parts around them.
        let sills = self
            .sheets
            .iter()
            .map(|s| (s.body.sill().0, s.want[0].shown));
        self.engine.sills = sills.collect();
        // While a panel moves or a hand runs along its rows, the room behind it keeps
        // a pace of its own. Its picture is worked out in one frame and shown in the
        // next one, so that no frame has to carry both.
        self.since += dt;
        let moving = self.moving();
        let alive = |s: &Sheet| s.glow.iter().any(|m| !m.settled());
        // With several clouds in the air nobody looks at the wall behind them.
        let crowd = self.sheets.iter().filter(|s| s.drifts()).count() > 1;
        let pace = match (self.saver, moving, self.engine.active() && !crowd) {
            (true, ..) => 30.,
            _ if self.tired() => 30.,
            (_, true, false) => 56.,
            _ => 84.,
        };
        let pace = often(pace, self.beat, strain);
        let apart = motion && self.frames > 4 && (moving || self.sheets.iter().any(alive));
        let left = 1. / pace - self.since;
        let wait = apart && left > dt * 0.5;
        let usual = self.engine.rays;
        if apart {
            self.engine.rays = !self.ready && left <= dt * 1.5;
            self.engine.rows = None;
        }
        self.ready = self.engine.rays || apart && self.ready;
        self.engine.advance(motion, dt, plates, full);
        self.engine.rays = usual;
        // The still picture is drawn once, and all of it.
        let beat = match self.slices() {
            _ if !motion => 1.,
            1 => self.beat,
            // Not one that has time for two pictures, whatever the display says.
            _ => self.beat.min(ROOMY * 0.99),
        };
        let mut shown = (Shown::Nothing, None);
        if sky && !wait || self.frames == 0 || self.awaited() {
            self.ready = false;
            let since = std::mem::take(&mut self.since);
            let field = if self.shut {
                None
            } else {
                Some(self.floorplan()?)
            };
            let mut part = self.part(motion, since);
            if std::mem::take(&mut self.bare) {
                (part, self.turn, self.patch) = (None, None, None);
            }
            shown = match part {
                Some(_) if self.turn.is_some() => (Shown::Half, part),
                Some(_) => (Shown::Band, part),
                None => (Shown::All, part),
            };
            let patch = self.patch.take();
            let parts = self.mine(shown, beat).into_iter().chain(patch.map(Some));
            for part in parts {
                let Some(field) = &field else { break };
                write(field, part, |tex, pt| {
                    let (left, top) = part.map_or((0, 0), |r| (r.left, r.top));
                    let at = POINT {
                        x: pt.x - left,
                        y: pt.y - top,
                    };
                    self.engine.sky(tex, at, part)
                })?;
            }
        }
        if sky {
            for t in &mut self.twins {
                // One that fails keeps its last picture. The desktop finds out by
                // itself when the device is gone.
                let _ = t.draw(&self.engine, shown, moving, [dt, beat], strain);
            }
        }
        let snap = !motion;
        let dt = dt.min(0.1);
        for (i, (ink, fade)) in self.ink.iter().zip(&mut self.fades).enumerate() {
            // Text follows the panel it belongs to, half a beat later.
            let shown = match i {
                0 => full && self.engine.text.reveal.value > 0.4,
                2 => self
                    .engine
                    .plates
                    .get(DOCK)
                    .is_none_or(|p| p.reveal.value > 0.35),
                _ => true,
            };
            let before = fade.value;
            fade.sample(shown as u8 as f32, dt, 13., snap);
            if fade.value != before || self.frames == 0 {
                unsafe { ink.fade.SetOpacity2(fade.value.clamp(0., 1.))? };
            }
        }
        let scale = self.engine.scale;
        let lamp = self.engine.lamp();
        self.tag.label.step(scale, dt, snap);
        self.tag.label.body.shine(&lamp, 2.6, 0.8, dt, snap);
        if sky {
            self.tag.draw(&self.engine)?;
        }
        // Clouds are the most expensive thing on the screen. One of them has every
        // frame for itself, several take turns, and the one that comes has every
        // other turn. Nobody waits for longer than smoke needs to look alive.
        for s in &mut self.sheets {
            s.age += dt;
        }
        let due = |s: &Sheet| s.age * if s.want[0].shown { 2. } else { 1. };
        let next = self.sheets.iter().enumerate().filter(|s| s.1.drifts());
        let next = next.max_by(|a, b| due(a.1).total_cmp(&due(b.1)));
        let next = next.map(|s| s.0);
        for (i, s) in self.sheets.iter_mut().enumerate() {
            let mut plate = s.want[0];
            let held = |(window, _): &(HWND, f32)| match window.0 {
                0 => s.body.reveal.value < 1.,
                _ => *window == s.window,
            };
            // It breathes in the hand, also when that stands still.
            let breath = 0.013 * (lamp.time * 1.9).sin();
            plate.pulled = self.pull.filter(held).map(|p| p.1 + breath);
            s.body.follow(&plate, dt, snap);
            let mut want = s.want[1];
            // Light needs something to shine on.
            want.shown &= s.body.reveal.value > 0.8;
            light_up(&mut s.glow, want, dt, snap);
            for m in &mut s.glow {
                m.shine(&lamp, 4., 0.72, dt, snap);
            }
            // Only what the hand is on shines with all its power.
            let taken = s.want[1].shown as u8 as f32;
            s.body.shine(&lamp, 9., 1. - 0.5 * taken, dt, snap);
            let reach = Self::reach(scale);
            let size = (
                (s.ink.area.right - s.ink.area.left + 2 * reach) as u32,
                (s.ink.area.bottom - s.ink.area.top + 2 * reach) as u32,
            );
            let empty = s.empty();
            let moves = s.body.reveal.value < 1.;
            // The ink changes hands in the very frame in which the smoke takes it.
            let wait = crowd && s.drifts() && !empty && next != Some(i) && s.loose == moves;
            // The drop at the top is mostly away, and costs nothing meanwhile.
            if !(empty && s.blank) && !(wait && s.age + dt * 0.5 < 1. / 45.) {
                (s.age, s.loose) = (0., moves);
                let parts: Vec<_> = [s.body].into_iter().chain(s.glow.iter().copied()).collect();
                let note = s.ink.note(s.corner).filter(|_| moves);
                write(&s.field, None, |tex, pt| {
                    let corner = s.corner.map(|v| v - reach as f32);
                    self.engine
                        .sheet(tex, pt, size, corner, &parts, note.as_ref())
                })?;
            }
            if s.blank != empty {
                s.blank = empty;
                s.cloud.show(s.window, !empty);
            }
            // While the panel moves, the smoke carries what is written on it.
            // Afterwards that lies still over the smoke and costs nothing.
            let rest = if moves && s.ink.twin.is_some() {
                0.
            } else {
                1.
            };
            let way = s.turn.sample(0., dt, 17., snap);
            if way.abs() < 0.002 && s.turn.velocity.abs() < 0.02 {
                s.turn = Drift::default();
            }
            let here = 1. - way.abs().min(1.);
            unsafe {
                s.ink.fade.SetOpacity2(rest * here * here)?;
                let at = reach as f32;
                s.ink.visual.SetOffsetX2(at + way * 26. * scale)?;
                s.ink.visual.SetOffsetY2(at)?;
            }
        }
        if let Some(f) = &mut self.flight {
            // One that fails is only smoke that is missing.
            if f.draw(&self.engine.pipe, dt).is_err() || f.over() {
                self.flight = None;
            }
        }
        unsafe {
            self.comp.Commit()?;
            self.frames += 1;
            let _ = SetPropW(
                self.h,
                w!("Aether.Vapor.CommitUs"),
                HANDLE(self.opened.elapsed().as_micros() as isize),
            );
            let _ = SetPropW(self.h, w!("Aether.Vapor.Frames"), HANDLE(self.frames));
        }
        Ok(())
    }
    /// Extra room a panel window needs on each side for its loose vapour.
    pub fn margin(scale: f32) -> i32 {
        (MARGIN * scale).round() as i32
    }
    /// Room beyond that for smoke that comes or goes.
    pub fn reach(scale: f32) -> i32 {
        (REACH * scale).round() as i32
    }
    pub fn attach(&mut self, window: HWND, size: [i32; 2], corner: [f32; 2]) -> Result<()> {
        self.sheets.retain(|s| s.window != window);
        // The drop at the top, the panel that is open and the ones that leave.
        // Whoever opens panels lets go of them: this is only a last resort.
        if self.sheets.len() > 7
            && let Some(i) = self.sheets.iter().position(|s| !s.want[0].shown)
        {
            self.sheets.remove(i);
        }
        let reach = Self::reach(self.engine.scale);
        let cloud = Cloud::open(window, reach)?;
        unsafe {
            let target = self.comp.CreateTargetForHwnd(cloud.0, true)?;
            let root = self.comp.CreateVisual()?;
            let bg = self.comp.CreateVisual()?;
            let field = self.comp.CreateSurface(
                (size[0] + 2 * reach) as u32,
                (size[1] + 2 * reach) as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            bg.SetContent(&field)?;
            stack(&root, &bg)?;
            let mut ink = Ink::new(
                &self.engine.pipe.dev,
                &self.comp,
                &root,
                RECT {
                    left: 0,
                    top: 0,
                    right: size[0],
                    bottom: size[1],
                },
            )?;
            ink.follow(&self.engine.pipe.dev)?;
            ink.fade.SetOpacity2(0.)?;
            target.SetRoot(&root)?;
            self.sheets.push(Sheet {
                window,
                target,
                _root: root,
                field,
                ink,
                corner,
                body: Mass::brisk(),
                glow: vec![],
                want: Default::default(),
                turn: Drift::default(),
                blank: true,
                loose: false,
                age: 0.,
                cloud,
            });
        }
        Ok(())
    }
    pub fn detach(&mut self, window: HWND) {
        if self.owns(window) {
            self.sheets.retain(|s| s.window != window);
            unsafe {
                let _ = self.comp.Commit();
            }
        }
    }
    /// Shape of the attached panel and of the selection inside it.
    pub fn shape(&mut self, window: HWND, want: [Plate; 2]) -> bool {
        let found = self.sheets.iter_mut().find(|s| s.window == window);
        found.map(|s| s.want = want).is_some()
    }
    /// The hand pulls a panel out of the strip, or pushes it back. Never all of it
    /// before it lets go.
    pub fn pull(&mut self, window: HWND, part: Option<f32>) {
        self.pull = part.map(|k| (window, k.clamp(0.06, 0.985)));
    }
    pub fn turn(&mut self, window: HWND, way: f32) {
        if let Some(s) = self.sheets.iter_mut().find(|s| s.window == window) {
            s.turn = Drift {
                value: way,
                velocity: 0.,
            };
        }
    }
    /// How hard the wind blows. One is a breeze.
    pub fn wind(&mut self, force: f32) {
        self.engine.wind.strength = force;
    }
    /// New ink for a part of a panel. The first time it has to be all of it.
    pub fn sheet_ink(&mut self, window: HWND, part: RECT, dib: Layer) -> Result<()> {
        if let Some(s) = self.sheets.iter().find(|s| s.window == window) {
            s.ink.copy(&self.engine.pipe.ctx, part, dib)?;
        }
        Ok(())
    }
    /// The panel has finished dissolving, or never existed.
    pub fn dispersed(&self, window: HWND) -> bool {
        self.sheets
            .iter()
            .all(|s| s.window != window || s.body.reveal.value < 0.02)
    }
    pub fn overlay(&self, dirty: RECT, paint: impl Fn(RECT) -> Result<Layer>) -> Result<()> {
        for layer in &self.ink {
            let r = layer.area;
            if dirty.right <= r.left
                || dirty.left >= r.right
                || dirty.bottom <= r.top
                || dirty.top >= r.bottom
            {
                continue;
            }
            // DirectComposition requires a complete first draw. Later frames
            // only transfer the damage, including lift and the outgoing halo.
            let r = if layer.ready.get() {
                RECT {
                    left: r.left.max(dirty.left),
                    top: r.top.max(dirty.top),
                    right: r.right.min(dirty.right),
                    bottom: r.bottom.min(dirty.bottom),
                }
            } else {
                r
            };
            layer.copy(&self.engine.pipe.ctx, r, paint(r)?)?;
        }
        unsafe {
            self.comp.Commit()?;
        }
        Ok(())
    }
}
/// The same picture without a window. Time is simulated in equal steps.
pub struct Offscreen {
    steps: u32,
    engine: Engine,
    plates: Vec<Plate>,
    clock: bool,
}
impl Offscreen {
    pub fn new(size: [i32; 2], scale: f32, scene: u8) -> Result<Self> {
        let pipe = Rc::new(Pipeline::new()?);
        eprintln!("Desktop D3D11: {}", pipe.name);
        Ok(Self {
            steps: 0,
            engine: Engine::new(pipe, size.map(|v| v as f32), scale, scene as usize),
            plates: vec![],
            clock: true,
        })
    }
    pub fn scene(&mut self, plates: Vec<Plate>, clock: bool, veil: [f32; 4]) {
        self.plates = plates;
        self.clock = clock;
        self.engine.calm(veil);
    }
    pub fn digits(&mut self, pixels: &[u32], size: (u32, u32), area: [f32; 4]) -> Result<()> {
        self.engine.digits(pixels, size.0, size.1, area)
    }
    pub fn floor(&mut self, height: f32) {
        self.engine.floor = height;
    }
    /// A panel is open there, and cold smoke pours over its edge.
    pub fn sill(&mut self, area: [f32; 4]) {
        self.engine.sills = vec![(area, true)];
    }
    pub fn change(&mut self, scene: u8, from: [f32; 2]) {
        self.engine.change(scene as usize, from);
    }
    pub fn burst(&mut self, at: [f32; 2], power: f32, rise: f32) {
        self.engine.burst(at, power, rise);
    }
    pub fn emit(&mut self, source: Option<([f32; 2], f32)>) {
        self.engine.emit(source);
    }
    pub fn touch(&mut self, x: f32, y: f32) {
        self.engine.touch(x, y, false);
    }
    /// The same moment on another screen.
    pub fn echo(&self, size: [i32; 2], map: [f32; 3]) -> Result<Vec<u32>> {
        let area = (size[0] as u32, size[1] as u32);
        let dev = &self.engine.pipe.dev;
        let out = Texture::new(dev, area, DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        self.engine
            .echo(&out.tex, POINT::default(), size, None, map)?;
        self.engine.read(&out)
    }
    pub fn at(&mut self, time: f64) {
        self.engine.time = time.max(3.);
    }
    /// Some of the smoke is still in the lamp.
    pub fn breath(&mut self, there: f32) {
        self.engine.breath = there;
        self.engine.inhales = false;
    }
    pub fn ignite(&mut self) {
        self.engine.ignite();
    }
    pub fn grab(&mut self, at: [f32; 2]) -> bool {
        self.engine.grab(at)
    }
    pub fn haul(&mut self, at: [f32; 2]) {
        self.engine.haul(at);
    }
    pub fn tow(&mut self, area: Option<[f32; 4]>) {
        self.engine.tow(area);
    }
    /// A moment of windows that leave, as a picture of its own over the desktop.
    pub fn flight(
        &self,
        area: [f32; 4],
        ghosts: Vec<Ghost>,
        mouth: [f32; 2],
        out: bool,
        time: f32,
    ) -> Result<(Vec<u32>, (u32, u32))> {
        let pipe = &self.engine.pipe;
        let mut f = flight::Flight::bare(pipe, area, ghosts, mouth, out)?;
        let tex = Texture::new(&pipe.dev, f.size(), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        for _ in 0..(time * 60.).round() as usize {
            f.step(1. / 60.);
            f.blow(pipe, 1. / 60.)?;
        }
        f.paint(pipe, &tex.tex, POINT::default())?;
        Ok((self.engine.read(&tex)?, f.size()))
    }
    /// A screen under cold smoke with places in it, so many seconds after that began.
    /// `gone`: and so many after the window was let go of.
    pub fn shroud(
        &self,
        area: [f32; 4],
        ghosts: Vec<Ghost>,
        ([mouth, hand], floor): ([[f32; 2]; 2], f32),
        chosen: usize,
        [time, gone]: [f32; 2],
        held: Option<Ghost>,
    ) -> Result<(Vec<u32>, (u32, u32))> {
        let pipe = &self.engine.pipe;
        let n = ghosts.len();
        let at = &ghosts[chosen.min(n - 1)].area;
        let to = [(at[0] + at[2]) * 0.5, (at[1] + at[3]) * 0.5];
        let mut f = flight::Flight::bare(pipe, area, ghosts, mouth, false)?;
        f.cover(floor, hand, None);
        f.point(hand, Some(chosen));
        let tex = Texture::new(&pipe.dev, f.size(), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        let run = |f: &mut flight::Flight, time: f32| -> Result<()> {
            for _ in 0..(time * 60.).round() as usize {
                f.step(1. / 60.);
                f.blow(pipe, 1. / 60.)?;
            }
            Ok(())
        };
        run(&mut f, time)?;
        if gone > 0. {
            f.take_in(pipe, held, to)?;
            for i in 0..n {
                run(&mut f, (gone / n as f32).min(0.045))?;
                f.land(i);
            }
            run(&mut f, gone - (gone / n as f32).min(0.045) * n as f32)?;
        }
        f.paint(pipe, &tex.tex, POINT::default())?;
        Ok((self.engine.read(&tex)?, f.size()))
    }
    pub fn step(&mut self, dt: f32) -> Result<()> {
        self.steps += 1;
        if self.steps.is_multiple_of(10) {
            self.engine.settle()?;
        }
        self.engine.advance(true, dt, &self.plates, self.clock);
        Ok(())
    }
    pub fn picture(&self) -> Result<Vec<u32>> {
        self.engine.picture()
    }
    /// The small panel with its words, and where it lies.
    pub fn tag(&self, tip: &Tip, words: (&[u32], (u32, u32))) -> Result<(Vec<u32>, [i32; 4])> {
        let scale = self.engine.scale;
        let (pixels, (w, h)) = words;
        let [x, top, half, high] = tip.at;
        let half = half + Tag::SIDE * scale;
        let plate = Plate {
            area: [x - half, top, x + half, top + high],
            radius: 10. * scale,
            density: 0.95,
            shown: true,
            ..Default::default()
        };
        let mut body = Mass::quick();
        body.follow(&plate, 0., true);
        body.shine(&self.engine.lamp(), 2.6, 0.8, 0., true);
        let room = Tag::ROOM * scale;
        let corner = [(plate.area[0] - room).floor(), (top - room).floor()];
        let size = [2. * half, high].map(|v| (v + 2. * room).ceil() as u32);
        let size = (size[0], size[1]);
        let note = Note {
            view: self.engine.pipe.picture(pixels, (w, h))?,
            area: [
                (x - w as f32 * 0.5).round(),
                (top + (high - h as f32) * 0.5).round(),
                w as f32,
                h as f32,
            ],
        };
        let out = Texture::new(
            &self.engine.pipe.dev,
            size,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            false,
        )?;
        let at = POINT::default();
        self.engine
            .tag(&out.tex, at, size, corner, &body, &[(&note, 1.)])?;
        let place = [
            corner[0] as i32,
            corner[1] as i32,
            size.0 as i32,
            size.1 as i32,
        ];
        Ok((self.engine.read(&out)?, place))
    }
    /// A panel over the current picture, with its own margin included.
    /// Room around a panel that is on its way.
    pub fn reach(&self) -> i32 {
        Vapor::reach(self.engine.scale)
    }
    /// `ink`: what is written on it, and where that lies on the desktop.
    pub fn sheet(
        &self,
        size: [i32; 2],
        corner: [f32; 2],
        want: [Plate; 2],
        ink: Option<(&[u32], [f32; 4])>,
    ) -> Result<Vec<u32>> {
        let note = match ink {
            Some((pixels, area)) => Some(Note {
                view: self
                    .engine
                    .pipe
                    .picture(pixels, (area[2] as u32, area[3] as u32))?,
                area,
            }),
            None => None,
        };
        let mut parts = [Mass::default(), Mass::glint()];
        let lamp = self.engine.lamp();
        let most = [1. - 0.5 * want[1].shown as u8 as f32, 0.72];
        for ((m, p), most) in parts.iter_mut().zip(&want).zip(most) {
            m.follow(p, 0., true);
            m.shine(&lamp, 9., most, 0., true);
        }
        let number = |key: &str| {
            std::env::args()
                .find_map(|a| a.strip_prefix(key)?.strip_prefix('=')?.parse::<f32>().ok())
        };
        if let Some(n) = number("--reveal") {
            let gone = std::env::args().any(|a| a == "--gone");
            let seed = number("--seed").unwrap_or(5.);
            parts = parts.map(|m| m.at(n, gone, seed));
        }
        let size = (size[0] as u32, size[1] as u32);
        let out = Texture::new(
            &self.engine.pipe.dev,
            size,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            false,
        )?;
        self.engine.sheet(
            &out.tex,
            POINT::default(),
            size,
            corner,
            &parts,
            note.as_ref(),
        )?;
        self.engine.read(&out)
    }
}

impl Drop for Vapor {
    fn drop(&mut self) {
        self.sheets.clear();
        unsafe {
            // Disconnect while the HWND is still valid, before reusing the device.
            let _ = RemovePropW(self.h, w!("Aether.Dock.Visuals"));
            let _ = RemovePropW(self.h, w!("Aether.Dock.Frames"));
            let _ = RemovePropW(self.h, w!("Aether.Dock.CommitUs"));
            let _ = self.target.SetRoot(None);
            let _ = self.comp.Commit();
            self.engine.pipe.ctx.ClearState();
            self.engine.pipe.ctx.Flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How often something is held.
    fn held(it: &impl Interface) -> u32 {
        let raw = it.as_raw();
        unsafe {
            let table = *(raw as *const *const [usize; 3]);
            let add: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 =
                std::mem::transmute((*table)[1]);
            let release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 =
                std::mem::transmute((*table)[2]);
            add(raw);
            release(raw)
        }
    }
    #[test]
    #[ignore = "needs a graphics chip and a session"]
    fn sleep_leaves_nothing_behind() {
        unsafe {
            let class = w!("AetherSleepTest");
            unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
                unsafe { DefWindowProcW(h, m, w, l) }
            }
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                lpszClassName: class,
                ..Default::default()
            });
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                class,
                WS_POPUP,
                0,
                0,
                800,
                500,
                None,
                None,
                None,
                None,
            );
            for _ in 0..3 {
                let mut g = Vapor::new(h, [800, 500], 1., 0, &[]).unwrap();
                for _ in 0..4 {
                    g.draw(true, &[], false, true).unwrap();
                }
                let dev = g.engine.pipe.dev.clone();
                drop(g);
                assert!(held(&dev) > 1);
                Vapor::discard_device();
                assert_eq!(held(&dev), 1);
            }
            let _ = DestroyWindow(h);
        }
    }
    /// The same numbers in every run.
    fn dice(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / 16_777_216.
    }
    /// Runs both screens for three seconds. Says how often each half of the other
    /// one was drawn in a second, and how many frames carried two whole pictures.
    fn two_screens(hz: f32, every: usize, hand: bool, crowd: bool, late: f32) -> (f32, usize) {
        let (beat, mut age, mut drawn, mut heavy) = (1. / hz, 0., 0., 0);
        let frames = (hz * 3.) as usize;
        for i in 0..frames {
            let shown = match i % every {
                0 => Shown::All,
                1 => Shown::Band,
                _ => Shown::Nothing,
            };
            age += beat;
            let share = share(shown, hand, crowd, [age, beat], late);
            if share != Share::Nothing {
                age = 0.;
            }
            drawn += match share {
                Share::All => 1.,
                Share::Half => 0.5,
                _ => 0.,
            };
            heavy += (shown == Shown::All && share != Share::Nothing) as usize;
        }
        (drawn / 3., heavy)
    }
    #[test]
    fn a_weak_chip_gets_smaller_parts_and_a_waking_one_does_not() {
        let mut f = Fatigue::default();
        for _ in 0..200 {
            // Wakes up for half a second, then works for two.
            (0..60).for_each(|_| f.step(1., 1. / 120.));
            (0..240).for_each(|_| f.step(0., 1. / 120.));
        }
        assert!(f.level == 0., "{}", f.level);
        (0..240).for_each(|_| f.step(1., 1. / 120.));
        assert!(f.tired && f.level > 0.5, "{}", f.level);
        // Late even with half of the frames.
        (0..240).for_each(|_| f.step(1., 1. / 60.));
        assert!(f.level > 0.9, "{}", f.level);
        // It stays that way for long, but not for good.
        (0..1200).for_each(|_| f.step(0., 1. / 120.));
        assert!(f.level > 0.8 && f.tired, "{}", f.level);
        (0..18000).for_each(|_| f.step(0., 1. / 120.));
        assert!(f.level == 0. && !f.tired, "{}", f.level);
        // One that fails again is left alone for longer.
        let mut nap = || {
            (0..240).for_each(|_| f.step(1., 1. / 120.));
            let mut n = 0;
            while f.tired {
                f.step(0., 1. / 120.);
                n += 1;
            }
            n
        };
        let (second, third) = (nap(), nap());
        assert!(third > second * 3 / 2, "{second} {third}");
    }
    #[test]
    fn a_room_drawn_in_parts_misses_no_row() {
        for (parts, hand) in [(2, true), (3, true), (2, false), (3, false)] {
            let mut seen = [0; 1081];
            for n in 0..2 * parts {
                match slice(n, parts, 1081, hand) {
                    Some([top, bottom]) => (top..bottom).for_each(|y| seen[y as usize] += 1),
                    None => assert!(hand),
                }
            }
            let each = if hand { 1 } else { 2 };
            assert!(seen.iter().all(|n| *n == each), "{parts} {hand}");
        }
    }
    #[test]
    fn two_screens_share_the_frames() {
        for hz in [100., 120., 144., 165., 240.] {
            for every in [2, 3] {
                for crowd in [false, true] {
                    let (rate, heavy) = two_screens(hz, every, false, crowd, 0.);
                    assert!(heavy == 0, "{hz} {every} {crowd}: {heavy}");
                    // At rest every half is drawn twelve times a second.
                    let least = if crowd { 12. } else { 19. };
                    assert!(rate > least && rate < 42., "{hz} {every} {crowd}: {rate}");
                }
            }
            // The one with the hand on it has every picture.
            assert!(two_screens(hz, 2, true, false, 0.).0 > hz * 0.49);
            // Even where all frames are taken it goes on.
            assert!(two_screens(hz, 1, false, false, 0.).0 > 7.);
        }
        // A slow one draws both.
        assert!(two_screens(60., 1, false, false, 0.).0 > 59.);
        assert!(two_screens(30., 1, false, false, 0.).0 > 29.);
        // At rest they do the same.
        for beat in [1. / 24., 1. / 240.] {
            assert_eq!(
                share(Shown::Half, false, false, [0., beat], 0.),
                Share::Same
            );
        }
        for lower in [false, true] {
            let [top, bottom] = half(1080, lower);
            assert!(top < bottom && (top == 0) != lower && (bottom == 1080) == lower);
        }
        assert_eq!(half(1080, false)[1], half(1080, true)[0]);
        // A chip that is late gets less to do, but nothing stops.
        let (rate, heavy) = two_screens(120., 2, false, false, 1.);
        assert!(rate > 12. && rate < 20. && heavy == 0, "{rate}");
        assert!(strain(1. / 120., 1. / 120.) == 0. && strain(1. / 88., 1. / 120.) > 0.9);
        // No fast display draws all of the room in two frames in a row.
        for hz in [90., 100., 120., 144., 165., 240.] {
            for want in [52., 84.] {
                assert!(1. / often(want, 1. / hz, 0.) > 1.5 / hz, "{hz} {want}");
            }
        }
        assert!(often(84., 1. / 60., 0.) == 84. && often(52., 1. / 165., 0.) == 52.);
    }
    #[test]
    fn light_stays_on_its_row_however_fast_the_hand_is() {
        let row = |i: usize| Plate {
            area: [16., 60. * i as f32, 320., 60. * i as f32 + 52.],
            shown: true,
            ..Default::default()
        };
        for hz in [24., 60., 165.] {
            let (mut glow, mut seed, mut at) = (vec![], 7, 0);
            for frame in 0..(hz * 12.) as usize {
                if dice(&mut seed) < 0.45 {
                    at = (dice(&mut seed) * 9.) as usize;
                }
                let mut want = row(at);
                // Now and then it presses, and now and then it is nowhere.
                if frame % 7 < 2 {
                    let [l, t, r, b] = want.area;
                    want.area = [l + 2., t + 2., r - 2., b - 2.];
                }
                want.shown = frame % 31 > 4;
                light_up(&mut glow, want, 1. / hz, false);
                assert!(glow.len() <= 5);
                for m in &glow {
                    let [l, t, r, b] = m.sill().0;
                    let home = (t / 60.).round() * 60.;
                    assert!((t - home).abs() <= 2.1 && (b - home - 52.).abs() <= 2.1);
                    assert!((l - 16.).abs() <= 2.1 && (r - 320.).abs() <= 2.1);
                }
            }
            for _ in 0..hz as usize {
                light_up(&mut glow, row(3), 1. / hz, false);
            }
            assert!(glow.len() == 1 && glow[0].settled() && glow[0].reveal.value == 1.);
        }
    }
    #[test]
    fn a_name_and_its_panel_are_never_in_two_places() {
        let names = [
            "Aether",
            "Ghi chú",
            "Trình quản lý tác vụ của Windows",
            "PowerShell",
        ];
        for hz in [24., 60., 165.] {
            let (mut label, mut seed, mut at) = (Label::new(), 11, 0);
            let mut last: Option<[f32; 4]> = None;
            for _ in 0..(hz * 20.) as usize {
                if dice(&mut seed) < 0.3 {
                    at = (dice(&mut seed) * 12.) as usize;
                }
                let words = names[at % 4].to_owned();
                let half = words.chars().count() as f32 * 3.6;
                label.want = (dice(&mut seed) > 0.04).then(|| Tip {
                    words: words.clone(),
                    at: [400. + 41. * at as f32, 900., half, 28.],
                });
                label.step(1., 1. / hz, false);
                let area = label.body.sill().0;
                // Where the words are is where the panel is.
                assert!(((area[0] + area[2]) * 0.5 - label.x.value).abs() < 0.01);
                assert!(area[2] - area[0] >= 2. * Tag::SIDE && area[1] == 900.);
                assert!(label.words.len() <= 3);
                // One can read one name or none, and all of it lies on the panel.
                let powers = label.powers(1.);
                for (i, (w, p)) in label.words.iter().zip(&powers).enumerate() {
                    let others = powers.iter().enumerate().filter(|o| o.0 != i);
                    let most = others.fold(0f32, |a, o| a.max(*o.1));
                    assert!(p.min(most) < 0.2, "{powers:?}");
                    let newest = i + 1 == label.words.len();
                    assert!(!newest || *p < 0.01 || label.half.value >= w.half + 6.);
                }
                // As long as one can see it, it never leaps.
                if let Some(old) = last.filter(|_| label.body.reveal.value > 0.1) {
                    let far = (area[0] - old[0]).abs().max((area[2] - old[2]).abs());
                    assert!(
                        far <= 451. * (1. - (-34. / hz as f64).exp() as f32) + 40.,
                        "{far}"
                    );
                }
                last = (label.body.reveal.value > 0.03).then_some(area);
            }
            // At rest there is one name, all of it, inside of its panel.
            for _ in 0..(hz * 2.) as usize {
                label.want = Some(Tip {
                    words: names[2].into(),
                    at: [500., 900., 100., 28.],
                });
                label.step(1., 1. / hz, false);
            }
            assert!(label.settled() && label.words.len() == 1 && label.ink() == 1.);
            assert!((label.half.value - 100. - Tag::SIDE).abs() < 0.1);
        }
    }
}
