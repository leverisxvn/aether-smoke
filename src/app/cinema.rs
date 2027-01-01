//! What plays a film: Windows decodes it on the graphics card and hands every picture
//! straight to the screen. This program only says where it lies, and when. For sound
//! alone no graphics driver is loaded at all.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering::Relaxed},
};
use windows::{
    Win32::{
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
        Media::{Audio::*, MediaFoundation::*},
        System::Com::*,
    },
    core::{BSTR, implement},
};

/// What the player has told since it was last asked.
pub const READY: u32 = 1;
pub const FRAME: u32 = 2;
pub const ENDED: u32 = 4;
pub const FAILED: u32 = 8;
pub const OTHER: u32 = 16;

#[implement(IMFMediaEngineNotify)]
struct Ear {
    told: Arc<AtomicU32>,
    window: isize,
}
impl IMFMediaEngineNotify_Impl for Ear {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> windows::core::Result<()> {
        let bit = match MF_MEDIA_ENGINE_EVENT(event as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA | MF_MEDIA_ENGINE_EVENT_FORMATCHANGE => READY,
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => FRAME,
            MF_MEDIA_ENGINE_EVENT_ENDED => ENDED,
            MF_MEDIA_ENGINE_EVENT_ERROR => FAILED,
            MF_MEDIA_ENGINE_EVENT_PLAYING
            | MF_MEDIA_ENGINE_EVENT_PAUSE
            | MF_MEDIA_ENGINE_EVENT_SEEKED => OTHER,
            _ => return Ok(()),
        };
        self.told.fetch_or(bit, Relaxed);
        stage::wake(HWND(self.window));
        Ok(())
    }
}
/// The layers of the window: the film, and above it what the pen has drawn.
struct Layers {
    context: ID3D11DeviceContext,
    comp: IDCompositionDesktopDevice,
    _target: IDCompositionTarget,
    film: IDCompositionVisual2,
    top: IDCompositionVisual2,
    paper: Option<(IDCompositionSurface, [usize; 2])>,
}
pub struct Cinema {
    pub engine: IMFMediaEngineEx,
    layers: Option<Layers>,
    told: Arc<AtomicU32>,
    place: [i32; 4],
    meter: Option<Endpoints::IAudioMeterInformation>,
}
impl Layers {
    fn new(window: HWND) -> Result<(Self, IMFDXGIDeviceManager)> {
        unsafe {
            let (mut dev, mut context) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut context),
            )?;
            let (dev, context) = (dev.context("device")?, context.context("context")?);
            // Threads of Windows draw with it as well.
            let _ = dev
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true);
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("manager")?;
            // The bindings want a device of the old kind here. Windows takes this one.
            let raw = Interface::as_raw(&dev);
            (Interface::vtable(&manager).ResetDevice)(Interface::as_raw(&manager), raw, token)
                .ok()?;
            let comp: IDCompositionDesktopDevice =
                DCompositionCreateDevice2(&dev.cast::<IDXGIDevice>()?)?;
            let target = comp.CreateTargetForHwnd(window, true)?;
            let (root, film, top) = (
                comp.CreateVisual()?,
                comp.CreateVisual()?,
                comp.CreateVisual()?,
            );
            root.AddVisual(&film, true, None)?;
            root.AddVisual(&top, true, &film)?;
            target.SetRoot(&root)?;
            comp.Commit()?;
            let new = Self {
                context,
                comp,
                _target: target,
                film,
                top,
                paper: None,
            };
            Ok((new, manager))
        }
    }
    fn show(&mut self, dots: &[u32], [w, h]: [usize; 2]) -> Result<()> {
        unsafe {
            if self.paper.as_ref().is_none_or(|p| p.1 != [w, h]) {
                let new = self.comp.CreateSurface(
                    w as u32,
                    h as u32,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )?;
                self.top.SetContent(&new)?;
                self.paper = Some((new, [w, h]));
            }
            let Some((paper, _)) = &self.paper else {
                return Ok(());
            };
            let mut at = POINT::default();
            let to: ID3D11Texture2D = paper.BeginDraw(None, &mut at)?;
            let part = D3D11_BOX {
                left: at.x as u32,
                top: at.y as u32,
                front: 0,
                right: at.x as u32 + w as u32,
                bottom: at.y as u32 + h as u32,
                back: 1,
            };
            self.context.UpdateSubresource(
                &to,
                0,
                Some(&part),
                dots.as_ptr().cast(),
                w as u32 * 4,
                0,
            );
            paper.EndDraw()?;
            self.comp.Commit()?;
        }
        Ok(())
    }
}
impl Cinema {
    pub fn new(window: HWND, film: bool) -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let told = Arc::new(AtomicU32::new(0));
            let mut how = None;
            MFCreateAttributes(&mut how, 4)?;
            let how = how.context("attributes")?;
            let ear: IMFMediaEngineNotify = Ear {
                told: told.clone(),
                window: window.0,
            }
            .into();
            how.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ear)?;
            let mut layers = None;
            if film {
                let (new, manager) = Layers::new(window)?;
                how.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
                how.SetUINT32(
                    &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                    DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
                )?;
                layers = Some(new);
            }
            let maker: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let flags = if film { 0 } else { MF_MEDIA_ENGINE_AUDIOONLY.0 };
            let engine: IMFMediaEngineEx = maker.CreateInstance(flags as u32, &how)?.cast()?;
            if film {
                engine.EnableWindowlessSwapchainMode(true)?;
            }
            Ok(Self {
                engine,
                layers,
                told,
                place: [0; 4],
                meter: None,
            })
        }
    }
    pub fn open(&mut self, path: &Path) -> Result<()> {
        let name = HSTRING::from(path.as_os_str());
        unsafe {
            let from = MFCreateFile(
                MF_ACCESSMODE_READ,
                MF_OPENMODE_FAIL_IF_NOT_EXIST,
                MF_FILEFLAGS_NONE,
                &name,
            )?;
            // By its bytes, so that no sign in a name can be taken for a part of an address.
            let end = path
                .extension()
                .map_or(String::new(), |e| format!("film.{}", e.to_string_lossy()));
            self.engine
                .SetSourceFromByteStream(&from, &BSTR::from(end))?;
        }
        self.place = [0; 4];
        Ok(())
    }
    pub fn news(&self) -> u32 {
        self.told.swap(0, Relaxed)
    }
    /// The film hands over a new layer whenever it has another size.
    pub fn hang(&mut self) -> Result<()> {
        let Some(l) = &self.layers else { return Ok(()) };
        unsafe {
            let handle = self.engine.GetVideoSwapchainHandle()?;
            if handle.is_invalid() {
                return Ok(());
            }
            let layer = l.comp.CreateSurfaceFromHandle(handle)?;
            l.film.SetContent(&layer)?;
            l.comp.Commit()?;
        }
        self.place = [0; 4];
        Ok(())
    }
    /// Left, top, width and height in dots of the window.
    pub fn lay(&mut self, place: [i32; 4]) {
        let Some(l) = self
            .layers
            .as_ref()
            .filter(|_| place != self.place && place[2] > 0)
        else {
            return;
        };
        self.place = place;
        let to = RECT {
            left: 0,
            top: 0,
            right: place[2],
            bottom: place[3],
        };
        let black = MFARGB {
            rgbAlpha: 255,
            ..Default::default()
        };
        unsafe {
            let _ = self.engine.UpdateVideoStream(None, Some(&to), Some(&black));
            let _ = l.film.SetOffsetX2(place[0] as f32);
            let _ = l.film.SetOffsetY2(place[1] as f32);
            let _ = l.comp.Commit();
        }
    }
    pub fn show(&mut self, dots: &[u32], size: [usize; 2]) -> bool {
        self.layers
            .as_mut()
            .is_some_and(|l| l.show(dots, size).is_ok())
    }
    pub fn size(&self) -> Option<[f32; 2]> {
        let (mut w, mut h) = (0, 0);
        let has = unsafe { self.engine.HasVideo().as_bool() };
        // A film can be made of dots that are not square.
        unsafe {
            self.engine
                .GetVideoAspectRatio(Some(&mut w), Some(&mut h))
                .ok()?
        };
        (has && w > 0 && h > 0).then_some([w as f32, h as f32])
    }
    pub fn long(&self) -> f64 {
        let v = unsafe { self.engine.GetDuration() };
        if v.is_finite() { v } else { 0. }
    }
    pub fn time(&self) -> f64 {
        unsafe { self.engine.GetCurrentTime() }
    }
    pub fn plays(&self) -> bool {
        unsafe { !self.engine.IsPaused().as_bool() && !self.engine.IsEnded().as_bool() }
    }
    /// `rough` while a hand pulls: the nearest whole picture is enough then.
    pub fn seek(&self, to: f64, rough: bool) {
        let how = if rough {
            MF_MEDIA_ENGINE_SEEK_MODE_APPROXIMATE
        } else {
            MF_MEDIA_ENGINE_SEEK_MODE_NORMAL
        };
        let to = to.clamp(0., (self.long() - 0.05).max(0.));
        let _ = unsafe { self.engine.SetCurrentTimeEx(to, how) };
    }
    /// How loud this program is right now, from 0 to 1.
    pub fn loud(&mut self) -> f32 {
        if self.meter.is_none() {
            self.meter = unsafe {
                CoCreateInstance::<_, IMMDeviceEnumerator>(
                    &MMDeviceEnumerator,
                    None,
                    CLSCTX_INPROC_SERVER,
                )
                .and_then(|e| e.GetDefaultAudioEndpoint(eRender, eConsole))
                .and_then(|d| d.Activate::<IAudioSessionManager>(CLSCTX_ALL, None))
                .and_then(|m| m.GetAudioSessionControl(None, 0))
                .and_then(|s| s.cast())
                .ok()
            };
        }
        self.meter
            .as_ref()
            .and_then(|m| unsafe { m.GetPeakValue().ok() })
            .unwrap_or(0.)
    }
}
impl Drop for Cinema {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Shutdown();
        }
    }
}
