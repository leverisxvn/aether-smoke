//! What records the screen. The pictures never leave the graphics card: Windows hands
//! over each new one, the video unit of the card cuts, scales and colours it for the
//! encoder in a single step without any shader, and the encoder of the card writes it.
//! A screen that stands still costs next to nothing.
//!
//! The file is made of fragments while it is written. If the machine stops in the
//! middle, everything up to the last seconds is still there. At the end it is put in
//! order, without encoding anything again.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
    mpsc::Receiver,
};
use windows::{
    Foundation::TypedEventHandler,
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
            Gdi::*,
        },
        Media::{Audio::*, MediaFoundation::*},
        System::{
            Com::*,
            Performance::*,
            Threading::*,
            WinRT::{
                Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop,
                RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
            },
        },
    },
};

/// One second, in the counting of Windows.
const SECOND: i64 = 10_000_000;
const HERTZ: i64 = 48_000;
/// Sound may come this much later than it was.
const LATE: i64 = SECOND / 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Screen(isize),
    Window(isize),
    /// A part of a screen: left, top, width and height in its own dots.
    Part(isize, [i32; 4]),
}
#[derive(Clone, Copy, Debug)]
pub struct Wish {
    pub source: Source,
    pub rate: u32,
    pub hand: bool,
    pub sound: bool,
    pub voice: bool,
}
#[derive(Default)]
pub struct State {
    pub stop: AtomicBool,
    pub rest: AtomicBool,
    /// How loud the machine and the voice were just now, of a thousand.
    pub loud: [AtomicU32; 2],
    /// What has been recorded so far.
    pub long: AtomicU64,
    pub frames: AtomicU64,
}
pub enum News {
    On,
    /// The file, or why there is none.
    Done(Result<PathBuf>),
}
pub struct Reel {
    pub state: Arc<State>,
    pub hear: Receiver<News>,
}
impl Reel {
    pub fn start(window: HWND, wish: Wish, to: PathBuf) -> Self {
        let state = Arc::new(State::default());
        let s = state.clone();
        let hear = aside(window, move |tell| {
            // Drivers want a large stack, more than the threads beside a window have.
            let (say, on) = std::sync::mpsc::channel();
            let work = move || {
                let near = to.with_extension("part.mp4");
                let done = catch(wish, &near, &s, &|| {
                    let _ = say.send(());
                });
                if done.is_err() && s.frames.load(Relaxed) == 0 {
                    // It was called off, or never began. Nothing of it is worth keeping.
                    let _ = std::fs::remove_file(&near);
                }
                done.and_then(|()| finish(&near, &to))
            };
            let own = std::thread::Builder::new().stack_size(4 << 20).spawn(work);
            while on.recv().is_ok() {
                tell(News::On);
            }
            let done = own
                .map_err(anyhow::Error::from)
                .and_then(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("panic"))));
            tell(News::Done(done));
        });
        Self { state, hear }
    }
}
fn clock() -> i64 {
    static TICKS: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let per = *TICKS.get_or_init(|| {
        let mut n = 0;
        let _ = unsafe { QueryPerformanceFrequency(&mut n) };
        n.max(1)
    });
    let mut n = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut n) };
    (n as i128 * SECOND as i128 / per as i128) as i64
}
/// The graphics card that shows this screen: a picture from there need not travel.
fn card(screen: HMONITOR) -> Option<IDXGIAdapter1> {
    unsafe {
        let all: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        (0..).map_while(|i| all.EnumAdapters1(i).ok()).find(|a| {
            (0..).map_while(|i| a.EnumOutputs(i).ok()).any(|o| {
                let mut d = DXGI_OUTPUT_DESC::default();
                o.GetDesc(&mut d).is_ok() && d.Monitor == screen
            })
        })
    }
}
/// Sound of the machine or of the microphone, always 48 kHz with two sides.
struct Ear {
    client: IAudioClient,
    catch: IAudioCaptureClient,
    /// Where the next sound belongs.
    next: Option<i64>,
}
impl Ear {
    fn new(machine: bool) -> Result<Self> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let one =
                all.GetDefaultAudioEndpoint(if machine { eRender } else { eCapture }, eConsole)?;
            let client: IAudioClient = one.Activate(CLSCTX_ALL, None)?;
            let how = WAVEFORMATEX {
                // Numbers with a point.
                wFormatTag: 3,
                nChannels: 2,
                nSamplesPerSec: HERTZ as u32,
                nAvgBytesPerSec: HERTZ as u32 * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            let echo = if machine {
                AUDCLNT_STREAMFLAGS_LOOPBACK
            } else {
                0
            };
            let flags =
                echo | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, SECOND / 2, 0, &how, None)?;
            let catch = client.GetService()?;
            client.Start()?;
            Ok(Self {
                client,
                catch,
                next: None,
            })
        }
    }
    /// Hands over what has come since: when it was heard, and the sound.
    fn read(&mut self, mut f: impl FnMut(&mut Option<i64>, i64, &[f32])) -> Result<()> {
        unsafe {
            while self.catch.GetNextPacketSize()? > 0 {
                let (mut at, mut n, mut flags, mut when) = (std::ptr::null_mut(), 0, 0, 0);
                self.catch
                    .GetBuffer(&mut at, &mut n, &mut flags, None, Some(&mut when))?;
                // What is marked as silent has nothing in it that means anything.
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !at.is_null() {
                    f(
                        &mut self.next,
                        when as i64,
                        std::slice::from_raw_parts(at.cast::<f32>(), n as usize * 2),
                    );
                } else {
                    self.next = None;
                }
                self.catch.ReleaseBuffer(n)?;
            }
        }
        Ok(())
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}
/// Puts sounds where they belong in time. Where nothing was heard there is silence.
#[derive(Default)]
struct Mix {
    /// How much of it has been given away, in samples of one side.
    sent: i64,
    room: Vec<f32>,
}
impl Mix {
    fn add(&mut self, next: &mut Option<i64>, at: i64, sound: &[f32]) {
        // Packets follow one another. Only after a gap does the clock count again.
        let at = next.filter(|n| (n - at).abs() < HERTZ / 100).unwrap_or(at);
        *next = Some(at + sound.len() as i64 / 2);
        let from = (at - self.sent) * 2;
        let skip = (-from).max(0) as usize;
        let Some(sound) = sound.get(skip..) else {
            return;
        };
        let from = from.max(0) as usize;
        if self.room.len() < from + sound.len() {
            self.room.resize(from + sound.len(), 0.);
        }
        for (a, b) in self.room[from..].iter_mut().zip(sound) {
            *a += b;
        }
    }
    /// Everything up to here.
    fn take(&mut self, to: i64) -> Vec<i16> {
        let n = ((to - self.sent).max(0) * 2) as usize;
        if self.room.len() < n {
            self.room.resize(n, 0.);
        }
        self.sent += n as i64 / 2;
        // Two loud sounds together bend instead of breaking.
        let bend = |v: f32| {
            if v.abs() < 0.8 {
                v
            } else {
                v.signum() * (0.8 + 0.2 * ((v.abs() - 0.8) * 5.).tanh())
            }
        };
        self.room
            .drain(..n)
            .map(|v| (bend(v) * 32767.) as i16)
            .collect()
    }
}
/// The video unit and the encoder of one graphics card, and the file they write.
struct Press {
    dev: ID3D11Device,
    video: ID3D11VideoDevice,
    context: ID3D11VideoContext1,
    parts: ID3D11VideoProcessorEnumerator,
    unit: ID3D11VideoProcessor,
    pool: IMFVideoSampleAllocatorEx,
    writer: IMFSinkWriter,
    size: [i32; 2],
    each: i64,
    /// The newest picture and its time. It is written when it is known how long it stays.
    last: Option<(IMFSample, i64)>,
    sound: Option<u32>,
    _manager: IMFDXGIDeviceManager,
}
/// How many dots the film has. The encoder wants even numbers, and not too many.
fn fit([w, h]: [i32; 2]) -> [i32; 2] {
    let k = (4096. / w as f32).min(4096. / h as f32).min(1.);
    [w, h].map(|n| ((n as f32 * k).round() as i32 & !1).max(64))
}
impl Press {
    fn new(
        card: Option<IDXGIAdapter1>,
        from: [i32; 2],
        rate: u32,
        sound: bool,
        to: &Path,
    ) -> Result<Self> {
        let size = fit(from);
        let [w, h] = size.map(|n| n as u32);
        unsafe {
            let (mut dev, mut context) = (None, None);
            let card = card.map(|c| c.cast::<IDXGIAdapter>()).transpose()?;
            D3D11CreateDevice(
                card.as_ref(),
                if card.is_some() {
                    D3D_DRIVER_TYPE_UNKNOWN
                } else {
                    D3D_DRIVER_TYPE_HARDWARE
                },
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut context),
            )?;
            let (dev, context) = (dev.context("device")?, context.context("context")?);
            let _ = dev
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true);
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("manager")?;
            (Interface::vtable(&manager).ResetDevice)(
                Interface::as_raw(&manager),
                Interface::as_raw(&dev),
                token,
            )
            .ok()?;
            // From the colours of a screen to those of a film, on the video unit.
            let video: ID3D11VideoDevice = dev.cast()?;
            let pace = DXGI_RATIONAL {
                Numerator: rate,
                Denominator: 1,
            };
            let parts =
                video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                    InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                    InputFrameRate: pace,
                    InputWidth: from[0] as u32,
                    InputHeight: from[1] as u32,
                    OutputFrameRate: pace,
                    OutputWidth: w,
                    OutputHeight: h,
                    Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                })?;
            let unit = video.CreateVideoProcessor(&parts, 0)?;
            let context: ID3D11VideoContext1 = context.cast()?;
            context.VideoProcessorSetStreamColorSpace1(
                &unit,
                0,
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
            );
            context.VideoProcessorSetOutputColorSpace1(
                &unit,
                DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
            );
            // Nothing that a driver finds beautiful by itself.
            context.VideoProcessorSetStreamAutoProcessingMode(&unit, 0, false);
            let black = D3D11_VIDEO_COLOR {
                Anonymous: D3D11_VIDEO_COLOR_0 {
                    RGBA: D3D11_VIDEO_COLOR_RGBA {
                        R: 0.,
                        G: 0.,
                        B: 0.,
                        A: 1.,
                    },
                },
            };
            context.VideoProcessorSetOutputBackgroundColor(&unit, false, &black);
            // The file.
            let kind =
                |main: &windows::core::GUID, sub: &windows::core::GUID| -> Result<IMFMediaType> {
                    let t = MFCreateMediaType()?;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, main)?;
                    t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                    Ok(t)
                };
            let film = |sub: &windows::core::GUID| -> Result<IMFMediaType> {
                let t = kind(&MFMediaType_Video, sub)?;
                let two = |a: u32, b: u32| (a as u64) << 32 | b as u64;
                t.SetUINT64(&MF_MT_FRAME_SIZE, two(w, h))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, two(rate, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, two(1, 1))?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let how = {
                let mut a = None;
                MFCreateAttributes(&mut a, 4)?;
                a.context("attributes")?
            };
            how.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &manager)?;
            how.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            how.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            how.SetGUID(
                &MF_TRANSCODE_CONTAINERTYPE,
                &MFTranscodeContainerType_FMPEG4,
            )?;
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(to.as_os_str()), None, &how)?;
            let bits = (w as f64 * h as f64 * rate as f64 * 0.085).clamp(2e6, 6e7) as u32;
            let out = film(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
            // The high profile: smaller at the same beauty.
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, 100)?;
            let n = writer.AddStream(&out).context("film stream")?;
            let raw = film(&MFVideoFormat_NV12)?;
            let mut wish = None;
            MFCreateAttributes(&mut wish, 3)?;
            let wish = wish.context("attributes")?;
            wish.SetUINT32(
                &CODECAPI_AVEncCommonRateControlMode,
                eAVEncCommonRateControlMode_UnconstrainedVBR.0 as u32,
            )?;
            wish.SetUINT32(&CODECAPI_AVEncCommonMeanBitRate, bits)?;
            wish.SetUINT32(&CODECAPI_AVEncMPVGOPSize, rate * 2)?;
            if writer.SetInputMediaType(n, &raw, &wish).is_err() {
                writer
                    .SetInputMediaType(n, &raw, None)
                    .context("film input")?;
            }
            let sound = if sound {
                let t = |sub: &windows::core::GUID, bytes: u32| -> Result<IMFMediaType> {
                    let t = kind(&MFMediaType_Audio, sub)?;
                    t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, HERTZ as u32)?;
                    t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?;
                    Ok(t)
                };
                let n = writer
                    .AddStream(&t(&MFAudioFormat_AAC, 24_000)?)
                    .context("sound stream")?;
                let raw = t(&MFAudioFormat_PCM, HERTZ as u32 * 4)?;
                raw.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                writer
                    .SetInputMediaType(n, &raw, None)
                    .context("sound input")?;
                Some(n)
            } else {
                None
            };
            writer.BeginWriting().context("begin")?;
            // Pictures for the encoder, which come back when it has read them.
            let mut pool: Option<IMFVideoSampleAllocatorEx> = None;
            MFCreateVideoSampleAllocatorEx(
                &IMFVideoSampleAllocatorEx::IID,
                (&raw mut pool).cast(),
            )?;
            let pool = pool.context("pool")?;
            pool.SetDirectXManager(&manager)?;
            let mut how = None;
            MFCreateAttributes(&mut how, 2)?;
            let how = how.context("attributes")?;
            how.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
            how.SetUINT32(
                &MF_SA_D3D11_BINDFLAGS,
                (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0) as u32,
            )?;
            pool.InitializeSampleAllocatorEx(4, 16, &how, &raw)
                .context("pool of pictures")?;
            Ok(Self {
                dev,
                video,
                context,
                parts,
                unit,
                pool,
                writer,
                size,
                each: SECOND / rate as i64,
                last: None,
                sound,
                _manager: manager,
            })
        }
    }
    /// Takes this part of a picture into the film, at this time. False when the encoder
    /// has not caught up: then this one is left out.
    fn frame(&mut self, from: &ID3D11Texture2D, part: RECT, at: i64) -> Result<bool> {
        unsafe {
            let Ok(sample) = self.pool.AllocateSample() else {
                return Ok(false);
            };
            let buffer = sample.GetBufferByIndex(0)?;
            let place: IMFDXGIBuffer = buffer.cast()?;
            let mut to: Option<ID3D11Texture2D> = None;
            place.GetResource(&ID3D11Texture2D::IID, (&raw mut to).cast())?;
            let to = to.context("texture")?;
            let slice = place.GetSubresourceIndex()?;
            let mut view = None;
            let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2DARRAY,
                Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                    Texture2DArray: D3D11_TEX2D_ARRAY_VPOV {
                        MipSlice: 0,
                        FirstArraySlice: slice,
                        ArraySize: 1,
                    },
                },
            };
            self.video
                .CreateVideoProcessorOutputView(&to, &self.parts, &desc, Some(&mut view))
                .context("output view")?;
            let mut seen = None;
            let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPIV {
                        MipSlice: 0,
                        ArraySlice: 0,
                    },
                },
            };
            self.video
                .CreateVideoProcessorInputView(from, &self.parts, &desc, Some(&mut seen))
                .context("input view")?;
            // A window that has another shape by now stands in the middle.
            let [w, h] = self.size.map(|n| n as f32);
            let (pw, ph) = (
                (part.right - part.left).max(1) as f32,
                (part.bottom - part.top).max(1) as f32,
            );
            let k = (w / pw).min(h / ph);
            let (tw, th) = ((pw * k).round().min(w), (ph * k).round().min(h));
            let (tw, th) = (
                if w - tw < 3. { w } else { tw },
                if h - th < 3. { h } else { th },
            );
            let (x, y) = (((w - tw) / 2.) as i32, ((h - th) / 2.) as i32);
            let there = RECT {
                left: x,
                top: y,
                right: x + tw as i32,
                bottom: y + th as i32,
            };
            self.context
                .VideoProcessorSetStreamSourceRect(&self.unit, 0, true, Some(&part));
            self.context
                .VideoProcessorSetStreamDestRect(&self.unit, 0, true, Some(&there));
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: TRUE,
                pInputSurface: std::mem::ManuallyDrop::new(seen),
                ..Default::default()
            };
            let done = self.context.VideoProcessorBlt(
                &self.unit,
                view.as_ref().context("view")?,
                0,
                std::slice::from_ref(&stream),
            );
            std::mem::ManuallyDrop::drop(&mut stream.pInputSurface);
            done.context("video unit")?;
            // A fresh buffer says that nothing is in it.
            buffer.SetCurrentLength(buffer.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
            sample.SetSampleTime(at)?;
            self.pass(at)?;
            self.last = Some((sample, at));
            Ok(true)
        }
    }
    /// Writes the picture that has been waiting. It stayed until now.
    fn pass(&mut self, now: i64) -> Result<()> {
        let Some((sample, at)) = self.last.take() else {
            return Ok(());
        };
        unsafe {
            sample.SetSampleDuration((now - at).max(1))?;
            self.writer.WriteSample(0, &sample).context("picture")?;
        }
        Ok(())
    }
    /// The last picture once more: nothing has moved since, but time has passed.
    fn again(&mut self, at: i64) -> Result<()> {
        let Some((old, _)) = self.last.as_ref().filter(|l| at > l.1) else {
            return Ok(());
        };
        let more = unsafe {
            let sample = MFCreateSample()?;
            sample.AddBuffer(&old.GetBufferByIndex(0)?)?;
            sample.SetSampleTime(at)?;
            sample
        };
        self.pass(at)?;
        self.last = Some((more, at));
        Ok(())
    }
    fn hear(&self, from: i64, sound: &[i16]) -> Result<()> {
        let Some(n) = self.sound.filter(|_| !sound.is_empty()) else {
            return Ok(());
        };
        unsafe {
            let bytes = size_of_val(sound);
            let buffer = MFCreateMemoryBuffer(bytes as u32)?;
            let mut at = std::ptr::null_mut();
            buffer.Lock(&mut at, None, None)?;
            std::ptr::copy_nonoverlapping(sound.as_ptr().cast::<u8>(), at, bytes);
            buffer.Unlock()?;
            buffer.SetCurrentLength(bytes as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(from * SECOND / HERTZ)?;
            sample.SetSampleDuration(sound.len() as i64 / 2 * SECOND / HERTZ)?;
            self.writer.WriteSample(n, &sample).context("sound")?;
        }
        Ok(())
    }
    fn end(mut self) -> Result<()> {
        if let Some(at) = self.last.as_ref().map(|l| l.1) {
            self.pass(at + self.each)?;
        }
        unsafe { self.writer.Finalize()? };
        Ok(())
    }
}
/// COM and Media Foundation for as long as one works with them.
struct Works;
impl Works {
    fn on() -> Result<Self> {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        }
        Ok(Self)
    }
}
impl Drop for Works {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            RoUninitialize();
        }
    }
}
struct Bell(HANDLE);
impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Windows leaves 16.7 ms between two pictures. On a screen of 144 or 165 Hz that is
/// three of its own, and 60 become 55. Newer ones let one ask for less, by a door that
/// the library does not know yet.
fn hurry(session: &GraphicsCaptureSession, least: i64) {
    const DOOR: windows::core::GUID =
        windows::core::GUID::from_u128(0x67c0ea62_1f85_5061_925a_239be0ac09cb);
    type Put = unsafe extern "system" fn(*mut std::ffi::c_void, i64) -> windows::core::HRESULT;
    unsafe {
        let mut raw = std::ptr::null_mut();
        if session.query(&DOOR, &mut raw).is_ok() && !raw.is_null() {
            let door = windows::core::IUnknown::from_raw(raw);
            // Six of every such object, the one that asks, and then this one.
            let put: Put =
                std::mem::transmute(*(*raw.cast::<*const *const std::ffi::c_void>()).add(7));
            let _ = put(door.as_raw(), least);
        }
    }
}
fn catch(wish: Wish, to: &Path, state: &Arc<State>, on: &dyn Fn()) -> Result<()> {
    let _works = Works::on()?;
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let door: IGraphicsCaptureItemInterop = windows::core::factory::<GraphicsCaptureItem, _>()?;
        let (item, screen): (GraphicsCaptureItem, _) = match wish.source {
            Source::Window(h) => (
                door.CreateForWindow(HWND(h))?,
                MonitorFromWindow(HWND(h), MONITOR_DEFAULTTONEAREST),
            ),
            Source::Screen(m) | Source::Part(m, _) => {
                (door.CreateForMonitor(HMONITOR(m))?, HMONITOR(m))
            }
        };
        let mut whole = item.Size()?;
        let cut = |s: windows::Graphics::SizeInt32| match wish.source {
            Source::Part(_, [x, y, w, h]) => {
                let (x, y) = (x.clamp(0, s.Width - 2), y.clamp(0, s.Height - 2));
                RECT {
                    left: x,
                    top: y,
                    right: (x + w).min(s.Width),
                    bottom: (y + h).min(s.Height),
                }
            }
            _ => RECT {
                left: 0,
                top: 0,
                right: s.Width,
                bottom: s.Height,
            },
        };
        let first = cut(whole);
        let size = [first.right - first.left, first.bottom - first.top];
        anyhow::ensure!(size[0] >= 16 && size[1] >= 16, "too small");
        let mut ears = [
            wish.sound.then(|| Ear::new(true)),
            wish.voice.then(|| Ear::new(false)),
        ]
        .map(|e| {
            e.and_then(|e| {
                e.inspect_err(|e| crate::journal::once(&format!("reel sound: {e:#}")))
                    .ok()
            })
        });
        let sounds = ears.iter().any(Option::is_some);
        let mut press = Press::new(card(screen), size, wish.rate, sounds, to)?;
        let dev: IDirect3DDevice =
            CreateDirect3D11DeviceFromDXGIDevice(&press.dev.cast::<IDXGIDevice>()?)?.cast()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &dev,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            whole,
        )?;
        let bell = Arc::new(Bell(CreateEventW(None, false, false, None)?));
        let rings = bell.clone();
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| SetEvent(rings.0)))?;
        let (gone, rings) = (state.clone(), bell.clone());
        item.Closed(&TypedEventHandler::new(move |_, _| {
            gone.stop.store(true, Relaxed);
            SetEvent(rings.0)
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(wish.hand);
        let _ = session.SetIsBorderRequired(false);
        hurry(&session, press.each / 2);
        session.StartCapture()?;
        let mut begun = clock();
        // Time starts with the first picture, and stands still while it rests.
        let (mut base, mut rests): (Option<i64>, Option<i64>) = (None, None);
        let mut mix = Mix::default();
        let mut held: Option<Direct3D11CaptureFrame> = None;
        let mut due = 0;
        loop {
            let ms = match (&held, sounds) {
                _ if rests.is_some() => 30,
                (Some(_), _) => ((due - press.each / 2 - clock()) / 10_000).clamp(0, 20) as u32 + 1,
                (None, true) => 20,
                (None, false) => 250,
            };
            WaitForSingleObject(bell.0, ms);
            // Of several only the newest counts.
            while let Ok(f) = pool.TryGetNextFrame() {
                #[cfg(test)]
                tests::CAME
                    .lock()
                    .unwrap()
                    .push(f.SystemRelativeTime()?.Duration);
                held = Some(f);
            }
            let (now, stop) = (clock(), state.stop.load(Relaxed));
            anyhow::ensure!(
                base.is_some() || rests.is_some() || now - begun < 5 * SECOND || stop,
                "no picture came"
            );
            let rest = state.rest.load(Relaxed) && !stop;
            if rest && rests.is_none() {
                rests = Some(now);
                if let Some(b) = base {
                    press.again(now - b)?;
                }
            } else if !rest && let Some(since) = rests.take() {
                base = base.map(|b| b + now - since);
                begun = now;
            }
            if rest {
                // The newest picture is kept: if nothing moves afterwards, it is the one to go on with.
                for e in ears.iter_mut().flatten() {
                    e.read(|next, _, _| *next = None)?;
                }
                continue;
            }
            if held.is_some()
                // Half a picture too early is right on time: waiting is not exact enough.
                && (now >= due - press.each / 2 || stop)
                && let Some(f) = held.take()
            {
                let now_size = f.ContentSize()?;
                let from: ID3D11Texture2D = f
                    .Surface()?
                    .cast::<IDirect3DDxgiInterfaceAccess>()?
                    .GetInterface()?;
                // One from before the rest counts from the end of it.
                let when = f.SystemRelativeTime()?.Duration.max(begun);
                let b = *base.get_or_insert_with(|| {
                    on();
                    when
                });
                let at = (when - b).max(press.last.as_ref().map_or(0, |l| l.1 + press.each / 4));
                let mut part = cut(now_size);
                (part.right, part.bottom) =
                    (part.right.min(whole.Width), part.bottom.min(whole.Height));
                if press.frame(&from, part, at)? {
                    state.frames.fetch_add(1, Relaxed);
                }
                // Screens have their own rhythm. The places in the film are counted on, so that
                // sixty stay sixty on every one of them.
                due = if (when - due).abs() < 2 * press.each {
                    due + press.each
                } else {
                    when + press.each
                };
                if now_size != whole {
                    whole = now_size;
                    drop((f, from));
                    pool.Recreate(&dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, whole)?;
                }
            }
            let Some(b) = base else {
                if stop {
                    anyhow::bail!("stopped before it began");
                }
                for e in ears.iter_mut().flatten() {
                    e.read(|next, _, _| *next = None)?;
                }
                continue;
            };
            let long = now - b;
            state.long.store(long.max(0) as u64, Relaxed);
            for (n, e) in ears.iter_mut().enumerate() {
                let Some(ear) = e else { continue };
                let mut loud = 0f32;
                let read = ear.read(|next, when, sound| {
                    loud = sound.iter().fold(loud, |a, b| a.max(b.abs()));
                    mix.add(next, (when - b) * HERTZ / SECOND, sound);
                });
                state.loud[n].store((loud.min(1.) * 1000.) as u32, Relaxed);
                // Headphones were pulled out. The film goes on, and so does the other ear.
                if read.is_err() {
                    *e = Ear::new(n == 0).ok();
                }
            }
            if stop {
                press.again(long)?;
                let from = mix.sent;
                press.hear(from, &mix.take(long * HERTZ / SECOND))?;
                break;
            }
            let ready = (long - LATE) * HERTZ / SECOND;
            if sounds && ready - mix.sent > HERTZ / 10 {
                let from = mix.sent;
                press.hear(from, &mix.take(ready))?;
            }
            // Twice in a second there is a picture, even if nothing moves.
            if press.last.as_ref().is_some_and(|l| long - l.1 > SECOND / 2) {
                press.again(long)?;
            }
        }
        let _ = session.Close();
        let _ = pool.Close();
        press.end()
    }
}
/// The same pictures and sounds, in a file of the usual order: every program can cut it.
pub fn settle(from: &Path, to: &Path) -> Result<()> {
    let _works = Works::on()?;
    unsafe {
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(from.as_os_str()), None)?;
        let mut how = None;
        MFCreateAttributes(&mut how, 2)?;
        let how = how.context("attributes")?;
        how.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
        how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(to.as_os_str()), None, &how)?;
        let mut streams = vec![];
        for i in 0..8 {
            let Ok(kind) = reader.GetNativeMediaType(i, 0) else {
                break;
            };
            reader.SetStreamSelection(i, true)?;
            reader.SetCurrentMediaType(i, None, &kind)?;
            let n = writer.AddStream(&kind)?;
            writer.SetInputMediaType(n, &kind, None)?;
            streams.push(n);
        }
        anyhow::ensure!(!streams.is_empty(), "nothing in it");
        writer.BeginWriting()?;
        let (mut open, mut count) = (streams.len(), 0);
        while open > 0 {
            let (mut i, mut flags, mut sample) = (0, 0, None);
            let any = MF_SOURCE_READER_ANY_STREAM.0 as u32;
            reader.ReadSample(
                any,
                0,
                Some(&mut i),
                Some(&mut flags),
                None,
                Some(&mut sample),
            )?;
            if let Some(s) = sample {
                writer.WriteSample(*streams.get(i as usize).context("stream")?, &s)?;
                count += 1;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                open -= 1;
            }
        }
        anyhow::ensure!(count > 0, "nothing in it");
        writer.Finalize()?;
    }
    Ok(())
}
fn finish(near: &Path, to: &Path) -> Result<PathBuf> {
    match settle(near, to) {
        Ok(()) => {
            let _ = std::fs::remove_file(near);
            Ok(to.into())
        }
        Err(e) => {
            // What was recorded counts more than its order.
            crate::journal::once(&format!("reel settle: {e:#}"));
            let _ = std::fs::remove_file(to);
            std::fs::rename(near, to)?;
            Ok(to.into())
        }
    }
}
/// Recordings that a stop of the machine has cut off are put in order.
pub fn rescue(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let near = e.path();
        let name = near.to_string_lossy();
        let Some(stem) = name.strip_suffix(".part.mp4") else {
            continue;
        };
        // Whoever still writes to it keeps it for himself.
        use std::os::windows::fs::OpenOptionsExt;
        if std::fs::File::options()
            .write(true)
            .share_mode(0)
            .open(&near)
            .is_err()
        {
            continue;
        }
        if let Ok(p) = finish(&near, Path::new(&format!("{stem}.mp4"))) {
            out.push(p);
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    pub static CAME: std::sync::Mutex<Vec<i64>> = std::sync::Mutex::new(vec![]);
    /// How long each stream is, how many pictures, and the colour in the middle of one.
    fn look(p: &Path) -> Result<(Vec<f64>, usize, [u8; 3])> {
        let _works = Works::on()?;
        unsafe {
            let mut how = None;
            MFCreateAttributes(&mut how, 1)?;
            let how = how.context("attributes")?;
            how.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), &how)?;
            let (mut long, mut count, mut colour) = (vec![], 0, [0; 3]);
            for i in 0..2 {
                let Ok(kind) = reader.GetNativeMediaType(i, 0) else {
                    break;
                };
                let film = kind.GetMajorType()? == MFMediaType_Video;
                if film {
                    let t = MFCreateMediaType()?;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                    t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                    reader.SetCurrentMediaType(i, None, &t)?;
                }
                let mut end = 0;
                loop {
                    let (mut flags, mut at, mut sample) = (0, 0, None);
                    reader.ReadSample(
                        i,
                        0,
                        None,
                        Some(&mut flags),
                        Some(&mut at),
                        Some(&mut sample),
                    )?;
                    if let Some(s) = sample {
                        end = at + s.GetSampleDuration().unwrap_or(0);
                        if film {
                            count += 1;
                            let b = s.ConvertToContiguousBuffer()?;
                            let (mut raw, mut n) = (std::ptr::null_mut(), 0);
                            b.Lock(&mut raw, None, Some(&mut n))?;
                            let dots = std::slice::from_raw_parts(raw, n as usize);
                            let mid = dots.len() / 2 / 4 * 4 + 160 * 4;
                            colour = [dots[mid + 2], dots[mid + 1], dots[mid]];
                            b.Unlock()?;
                        }
                    }
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        break;
                    }
                }
                long.push(end as f64 / SECOND as f64);
            }
            Ok((long, count, colour))
        }
    }
    #[test]
    fn sounds_lie_where_they_belong() {
        let mut m = Mix::default();
        let (mut a, mut b) = (None, None);
        m.add(&mut a, 100, &[0.25; 200]);
        // A packet that comes a little too early still follows the last one.
        m.add(&mut a, 190, &[0.25; 200]);
        m.add(&mut b, 150, &[0.25; 20]);
        let s = m.take(400);
        assert_eq!(s.len(), 800);
        let at = |i: usize| (s[i * 2] as f32 / 32767. * 100.).round() as i32;
        assert_eq!(
            [at(99), at(100), at(155), at(299), at(300)],
            [0, 25, 50, 25, 0]
        );
        assert_eq!(
            m.take(500).iter().filter(|v| **v != 0).count(),
            0,
            "silence is a sound as well"
        );
        m.take(1500);
        m.add(&mut b, 1480, &[1.; 200]);
        let s = m.take(1600);
        assert!(
            s[0] > 30_000 && s[2 * 90] == 0 && m.sent == 1600,
            "what came too late begins where it can"
        );
        assert_eq!(fit([1921, 1081]), [1920, 1080]);
        assert_eq!(fit([5120, 1440]), [4096, 1152]);
    }
    /// Pictures of this test alone go through the video unit and the encoder.
    #[test]
    fn a_film_is_written_and_put_in_order() {
        let dir = std::env::temp_dir().join(format!("aether-reel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let near = dir.join("a.part.mp4");
        let run = || -> Result<()> {
            let _works = Works::on()?;
            let mut press = Press::new(None, [641, 361], 30, true, &near)?;
            let grey = |v: [u8; 3]| -> Result<ID3D11Texture2D> {
                let dots = vec![u32::from_be_bytes([255, v[0], v[1], v[2]]); 641 * 361];
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: 641,
                    Height: 361,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                    ..Default::default()
                };
                let data = D3D11_SUBRESOURCE_DATA {
                    pSysMem: dots.as_ptr().cast(),
                    SysMemPitch: 641 * 4,
                    ..Default::default()
                };
                let mut t = None;
                unsafe {
                    press
                        .dev
                        .CreateTexture2D(&desc, Some(&data), Some(&mut t))?
                };
                t.context("texture")
            };
            let all = [grey([20, 20, 20])?, grey([200, 40, 90])?];
            let part = RECT {
                left: 0,
                top: 0,
                right: 641,
                bottom: 361,
            };
            let mut mix = Mix::default();
            for i in 0..45i64 {
                // The encoder is quicker than the screen, but not without an end.
                while !press.frame(&all[(i > 20) as usize], part, i * SECOND / 30)? {
                    std::thread::sleep(Duration::from_millis(2));
                }
                let from = mix.sent;
                press.hear(from, &mix.take(i * HERTZ / 30))?;
            }
            press.again(2 * SECOND)?;
            let from = mix.sent;
            press.hear(from, &mix.take(2 * HERTZ))?;
            press.end()
        };
        if let Err(e) = run() {
            std::fs::remove_dir_all(&dir).unwrap();
            panic!("{e:#}");
        }
        // As if the machine had stopped: the end of the file is missing.
        let raw = std::fs::read(&near).unwrap();
        std::fs::write(dir.join("b.part.mp4"), &raw[..raw.len() * 7 / 10]).unwrap();
        let saved = rescue(&dir);
        let whole = look(&dir.join("a.mp4"));
        let cut = look(&dir.join("b.mp4"));
        let left = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        println!("whole {whole:?}, cut {cut:?}, of {} KB", raw.len() >> 10);
        let (long, count, colour) = whole.unwrap();
        assert_eq!((saved.len(), left, count), (2, 2, 46));
        assert!(
            long.len() == 2 && long.iter().all(|l| (l - 2.03).abs() < 0.12),
            "{long:?}"
        );
        for (a, b) in colour.iter().zip([200u8, 40, 90]) {
            assert!(a.abs_diff(b) < 9, "the colours stay: {colour:?}");
        }
    }
    /// For the test of the real windows: a film to play, made of nothing but this.
    #[test]
    #[ignore]
    fn a_film_to_play() {
        let to = PathBuf::from(std::env::var_os("AETHER_FILM").unwrap());
        let near = to.with_extension("part.mp4");
        let _works = Works::on().unwrap();
        let mut press = Press::new(None, [1280, 720], 60, false, &near).unwrap();
        for i in 0..900i64 {
            let dots: Vec<u32> = (0..1280 * 720i64)
                .map(|n| {
                    let (x, y) = (n % 1280, n / 1280);
                    let v = ((x + i * 6) / 80 + y / 80) % 2 * 120 + 40 + (y * 60 / 720);
                    0xff00_0000 | (v as u32) << 16 | (v as u32) << 8 | v as u32
                })
                .collect();
            let desc = D3D11_TEXTURE2D_DESC {
                Width: 1280,
                Height: 720,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let data = D3D11_SUBRESOURCE_DATA {
                pSysMem: dots.as_ptr().cast(),
                SysMemPitch: 5120,
                ..Default::default()
            };
            let mut t = None;
            unsafe {
                press
                    .dev
                    .CreateTexture2D(&desc, Some(&data), Some(&mut t))
                    .unwrap()
            };
            let part = RECT {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 720,
            };
            while !press
                .frame(t.as_ref().unwrap(), part, i * SECOND / 60)
                .unwrap()
            {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        press.end().unwrap();
        finish(&near, &to).unwrap();
    }
    #[test]
    #[ignore]
    fn what_a_file_holds() {
        println!(
            "{:?}",
            look(&PathBuf::from(std::env::var_os("AETHER_FILM").unwrap()))
        );
    }
    /// A window of this test, below all others, that never takes the keyboard. Half of
    /// it moves, the other half is half clear.
    fn window(end: Arc<AtomicBool>) -> (std::thread::JoinHandle<()>, HWND) {
        use windows::Win32::{Graphics::Dwm::*, UI::WindowsAndMessaging::*};
        let (say, hear) = std::sync::mpsc::channel();
        let run = std::thread::spawn(move || unsafe {
            unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
                unsafe { DefWindowProcW(h, m, wp, l) }
            }
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                lpszClassName: w!("AetherReelTest"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let style = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let h = CreateWindowExW(
                style,
                w!("AetherReelTest"),
                w!("Aether"),
                WS_POPUP,
                40,
                40,
                480,
                270,
                None,
                None,
                None,
                None,
            );
            stage::clear(h, true);
            stage::present(h, &pattern(0), [480, 270]);
            SetWindowPos(
                h,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE,
            )
            .unwrap();
            say.send(h.0).unwrap();
            let (mut m, mut i) = (MSG::default(), 0);
            while !end.load(Relaxed) {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                i += 1;
                stage::present(h, &pattern(i), [480, 270]);
                let _ = DwmFlush();
            }
            DestroyWindow(h).unwrap();
        });
        (run, HWND(hear.recv().unwrap()))
    }
    fn pattern(i: usize) -> Vec<u32> {
        let dot = |n: usize| {
            if n % 480 >= 240 {
                return 0x8040_4040;
            }
            let v = if ((n % 480 + i * 3) / 30).is_multiple_of(2) {
                210
            } else {
                30u32
            };
            0xff00_0000 | (v * 0x0001_0101)
        };
        (0..480 * 270).map(dot).collect()
    }
    /// Seen for a few seconds on the real desktop: windows of another desktop are not
    /// given to anybody. Without sound, which would be that of the person.
    #[test]
    #[ignore = "shows a small window below all others"]
    fn a_window_is_recorded_and_stays_clear() {
        let end = Arc::new(AtomicBool::new(false));
        let (run, h) = window(end.clone());
        let to = std::env::temp_dir().join(format!("aether-reel-{}.part.mp4", std::process::id()));
        let state = Arc::new(State::default());
        // As the app does it: everything is ready before the count is over.
        state.rest.store(true, Relaxed);
        let hand = state.clone();
        let steer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            hand.rest.store(false, Relaxed);
            std::thread::sleep(Duration::from_millis(1500));
            hand.rest.store(true, Relaxed);
            std::thread::sleep(Duration::from_millis(1000));
            hand.rest.store(false, Relaxed);
            std::thread::sleep(Duration::from_millis(1500));
            hand.stop.store(true, Relaxed);
        });
        let wish = Wish {
            source: Source::Window(h.0),
            rate: 60,
            hand: false,
            sound: false,
            voice: false,
        };
        let began = Instant::now();
        let first = std::sync::Mutex::new(None);
        let ready = catch(wish, &to, &state, &|| {
            *first.lock().unwrap() = Some(began.elapsed())
        });
        let all = began.elapsed();
        steer.join().unwrap();
        let clear = catch_dots(h);
        end.store(true, Relaxed);
        run.join().unwrap();
        ready.unwrap();
        let done = finish(&to, &to.with_file_name("aether-reel-done.mp4")).unwrap();
        let seen = look(&done);
        let kb = std::fs::metadata(&done).unwrap().len() >> 10;
        std::fs::remove_file(&done).unwrap();
        let _ = std::fs::remove_file(&to);
        let came = CAME.lock().unwrap().clone();
        let mut gaps: Vec<i64> = came.windows(2).map(|w| (w[1] - w[0]) / 1000).collect();
        gaps.sort_unstable();
        println!(
            "Ok, the screen: {} Hz, {} came, gaps in tenths of a ms: {:?}",
            rhythm(),
            came.len(),
            [0, 10, 50, 90, 99].map(|p| gaps[gaps.len() * p / 100])
        );
        println!(
            "{seen:?} {kb} KB, first picture after {:?}, all {all:?}, taken {}",
            first.lock().unwrap(),
            state.frames.load(Relaxed)
        );
        let (long, count, _) = seen.unwrap();
        println!(
            "dots of the clear half {:08x}, of the solid half {:08x}",
            clear[0], clear[1]
        );
        assert!(
            (long[0] - 3.).abs() < 0.35,
            "the rest is not in it: {long:?}"
        );
        assert!(count as f64 / long[0] > 56., "{count} pictures");
        assert_eq!(clear[0] >> 24, 0x80, "a window keeps how clear it is");
        assert_eq!(clear[1] >> 24, 0xff);
    }
    fn rhythm() -> u32 {
        let mut m = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        unsafe {
            let _ = EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut m);
        }
        m.dmDisplayFrequency
    }
    /// Only how much comes, never what it is.
    #[test]
    #[ignore = "opens the sound of the machine"]
    fn the_ear_opens() {
        let _works = Works::on().unwrap();
        let mut ear = Ear::new(true).unwrap();
        let (began, mut n, mut first) = (clock(), 0, None);
        while clock() - began < SECOND {
            ear.read(|_, when, sound| {
                n += sound.len() / 2;
                first.get_or_insert(when - began);
            })
            .unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        println!(
            "{n} samples of a side in a second, the first {:?} after it began",
            first.map(|f| f / 10_000)
        );
        assert!(n == 0 || (40_000..56_000).contains(&n));
    }
    /// One dot of each half, as Windows hands the window over.
    fn catch_dots(window: HWND) -> [u32; 2] {
        let _works = Works::on().unwrap();
        unsafe {
            let door: IGraphicsCaptureItemInterop =
                windows::core::factory::<GraphicsCaptureItem, _>().unwrap();
            let item: GraphicsCaptureItem = door.CreateForWindow(window).unwrap();
            let size = item.Size().unwrap();
            let (mut dev, mut context) = (None, None);
            let (kind, how) = (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT);
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                how,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut context),
            )
            .unwrap();
            let (dev, context) = (dev.unwrap(), context.unwrap());
            let door: IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>().unwrap())
                    .unwrap()
                    .cast()
                    .unwrap();
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &door,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )
            .unwrap();
            let session = pool.CreateCaptureSession(&item).unwrap();
            session.StartCapture().unwrap();
            let f = loop {
                if let Ok(f) = pool.TryGetNextFrame() {
                    break f;
                }
                std::thread::sleep(Duration::from_millis(2));
            };
            let from: ID3D11Texture2D = f
                .Surface()
                .unwrap()
                .cast::<IDirect3DDxgiInterfaceAccess>()
                .unwrap()
                .GetInterface()
                .unwrap();
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            from.GetDesc(&mut desc);
            (
                desc.Usage,
                desc.BindFlags,
                desc.CPUAccessFlags,
                desc.MiscFlags,
            ) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
            let mut near = None;
            dev.CreateTexture2D(&desc, None, Some(&mut near)).unwrap();
            let near = near.unwrap();
            context.CopyResource(&near, &from);
            let mut at = D3D11_MAPPED_SUBRESOURCE::default();
            context
                .Map(&near, 0, D3D11_MAP_READ, 0, Some(&mut at))
                .unwrap();
            let line = at
                .pData
                .cast::<u8>()
                .add(135 * at.RowPitch as usize)
                .cast::<u32>();
            [*line.add(360), *line.add(100)]
        }
    }
}
