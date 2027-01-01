//! Pictures from files: read by the codecs of Windows on a thread of their own, no
//! larger than they are shown, turned the way the camera was held, in the colours
//! that a screen can show.
use super::*;
use rayon::prelude::*;
use windows::Win32::System::Com::*;

/// Dots that are shown, and nothing else. Colours are multiplied by the alpha.
#[derive(Clone, Default)]
pub struct Dots {
    pub size: [usize; 2],
    pub dots: Vec<u32>,
}
#[derive(Default)]
pub struct Shot {
    /// As it lies in the file, turned the right way.
    pub whole: [u32; 2],
    /// From large to small, each half of the one before.
    pub levels: Vec<Dots>,
    /// The pictures of one that moves, with their time in ms.
    pub frames: Vec<(Dots, u32)>,
}
/// More than this is never in memory at once: 48 million dots.
const MOST: f64 = 48e6;

pub fn over(under: u32, dot: u32) -> u32 {
    let a = dot >> 24;
    match a {
        255 => dot,
        0 => under,
        _ => {
            let k = 256 - a;
            let rb = (((under & 0x00ff_00ff) * k) >> 8) & 0x00ff_00ff;
            let ag = ((under >> 8 & 0x00ff_00ff) * k) & 0xff00_ff00;
            dot.wrapping_add(rb | ag)
        }
    }
}
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let u = 256 - t;
    let rb = ((a & 0x00ff_00ff) * u + (b & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
    let ag = ((a >> 8 & 0x00ff_00ff) * u + (b >> 8 & 0x00ff_00ff) * t) & 0xff00_ff00;
    rb | ag
}
impl Dots {
    pub fn half(&self) -> Self {
        let [w, h] = self.size;
        let size = [(w / 2).max(1), (h / 2).max(1)];
        let mut dots = vec![0; size[0] * size[1]];
        let row = |(y, out): (usize, &mut [u32])| {
            let (a, b) = (y * 2 * w, (y * 2 + 1).min(h - 1) * w);
            for (x, o) in out.iter_mut().enumerate() {
                let (l, r) = (x * 2, (x * 2 + 1).min(w - 1));
                let four = [
                    self.dots[a + l],
                    self.dots[a + r],
                    self.dots[b + l],
                    self.dots[b + r],
                ];
                let sum = |s: u32| four.iter().map(|p| p >> s & 0x00ff_00ff).sum::<u32>();
                let part = |s| (sum(s) + 0x0002_0002) >> 2 & 0x00ff_00ff;
                *o = part(0) | part(8) << 8;
            }
        };
        fog::hands().install(|| dots.par_chunks_mut(size[0]).enumerate().for_each(row));
        Self { size, dots }
    }
    /// Lays it on the paper: `k` dots of the screen for one of its own.
    pub fn lay(&self, out: &mut [u32], [w, h]: [usize; 2], clip: [i32; 4], k: f32, at: [f32; 2]) {
        let [sw, sh] = self.size;
        if sw * sh == 0 || k <= 0. {
            return;
        }
        let edge = |v: f32, most: i32| (v.round() as i32).clamp(0, most);
        let x0 = edge(at[0], clip[2]).max(clip[0]).max(0) as usize;
        let x1 = edge(at[0] + sw as f32 * k, clip[2].min(w as i32)) as usize;
        let y0 = edge(at[1], clip[3]).max(clip[1]).max(0) as usize;
        let y1 = edge(at[1] + sh as f32 * k, clip[3].min(h as i32)) as usize;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let same = (k - 1.).abs() < 1e-4;
        // Far in, one sees the dots themselves and not a blur between them.
        let hard = k >= 6.;
        let row = |(n, line): (usize, &mut [u32])| {
            let y = y0 + n;
            let line = &mut line[x0..x1];
            if same || hard {
                let sy = (((y as f32 + 0.5 - at[1].round()) / k) as usize).min(sh - 1);
                let from = &self.dots[sy * sw..(sy + 1) * sw];
                for (i, o) in line.iter_mut().enumerate() {
                    let sx = (((x0 + i) as f32 + 0.5 - at[0].round()) / k) as usize;
                    *o = over(*o, from[sx.min(sw - 1)]);
                }
                return;
            }
            let place = |v: f32, most: usize| {
                let v = (v.max(0.) * 256.) as usize;
                let i = (v >> 8).min(most - 1);
                (i, (i + 1).min(most - 1), (v & 255) as u32)
            };
            let (t, b, ty) = place((y as f32 + 0.5 - at[1]) / k - 0.5, sh);
            let (t, b) = (
                &self.dots[t * sw..(t + 1) * sw],
                &self.dots[b * sw..(b + 1) * sw],
            );
            for (i, o) in line.iter_mut().enumerate() {
                let (l, r, tx) = place(((x0 + i) as f32 + 0.5 - at[0]) / k - 0.5, sw);
                *o = over(*o, mix(mix(t[l], t[r], tx), mix(b[l], b[r], tx), ty));
            }
        };
        let part = &mut out[y0 * w..y1 * w];
        fog::hands().install(|| part.par_chunks_mut(w).enumerate().for_each(row));
    }
}
pub fn begin() -> Result<IWICImagingFactory> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    stage::works()
}
/// The dots of anything that Windows sees as a picture.
pub fn copy(works: &IWICImagingFactory, from: &IWICBitmapSource) -> Result<Dots> {
    unsafe {
        let flat = works.CreateFormatConverter()?;
        flat.Initialize(
            from,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        let (mut w, mut h) = (0, 0);
        flat.GetSize(&mut w, &mut h)?;
        anyhow::ensure!(w as u64 * h as u64 <= 256 << 20, "too large");
        let mut dots = vec![0u32; (w * h) as usize];
        let raw = std::slice::from_raw_parts_mut(dots.as_mut_ptr().cast::<u8>(), dots.len() * 4);
        flat.CopyPixels(std::ptr::null(), w * 4, raw)?;
        Ok(Dots {
            size: [w as usize, h as usize],
            dots,
        })
    }
}
/// A number that stands beside a picture in its file.
fn note(from: &IWICMetadataQueryReader, name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut v = Default::default();
        from.GetMetadataByName(name, &mut v).ok()?;
        u32::try_from(&v).ok()
    }
}
/// Colours of another kind of screen become those of this one. When Windows cannot
/// do it, the picture stays as it is.
fn colours(
    works: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
    from: IWICBitmapSource,
) -> IWICBitmapSource {
    let turn = || -> Result<IWICBitmapSource> {
        unsafe {
            let mut n = 0;
            frame.GetColorContexts(&mut [], &mut n)?;
            anyhow::ensure!((1..8).contains(&n));
            let mut all = vec![];
            for _ in 0..n {
                all.push(Some(works.CreateColorContext()?));
            }
            frame.GetColorContexts(&mut all, &mut n)?;
            let own = all
                .into_iter()
                .flatten()
                .rfind(|c| c.GetType().is_ok_and(|t| t == WICColorContextProfile))
                .context("none")?;
            let screen = works.CreateColorContext()?;
            screen.InitializeFromExifColorSpace(1)?;
            let flat = works.CreateFormatConverter()?;
            flat.Initialize(
                &from,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            let new = works.CreateColorTransformer()?;
            new.Initialize(&flat, &own, &screen, &GUID_WICPixelFormat32bppBGRA)?;
            Ok(new.cast()?)
        }
    };
    turn().unwrap_or(from)
}
/// `room`: how large it is shown at most. Without it, as large as it is.
pub fn read(
    works: &IWICImagingFactory,
    path: &Path,
    turned: u32,
    room: Option<[u32; 2]>,
) -> Result<Shot> {
    unsafe {
        let name = HSTRING::from(path.as_os_str());
        let all = works.CreateDecoderFromFilename(
            &name,
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let count = all.GetFrameCount()?;
        if count > 1
            && all.GetContainerFormat()? == GUID_ContainerFormatGif
            && let Ok(s) = moving(works, &all, count)
        {
            return Ok(s);
        }
        // An icon has itself in many sizes. The largest is shown.
        let mut frame = all.GetFrame(0)?;
        let size = |f: &IWICBitmapFrameDecode| {
            let (mut w, mut h) = (0, 0);
            f.GetSize(&mut w, &mut h).map(|()| [w, h])
        };
        if all.GetContainerFormat()? == GUID_ContainerFormatIco {
            for i in 1..count {
                let other = all.GetFrame(i)?;
                if size(&other)?[0] > size(&frame)?[0] {
                    frame = other;
                }
            }
        }
        let [w, h] = size(&frame)?;
        let held = frame.GetMetadataQueryReader().ok();
        let held = held
            .and_then(|m| note(&m, w!("System.Photo.Orientation")))
            .unwrap_or(1);
        let (turn, flip) = match held {
            2 => (0, true),
            3 => (2, false),
            4 => (2, true),
            5 => (1, true),
            6 => (1, false),
            7 => (3, true),
            8 => (3, false),
            _ => (0, false),
        };
        let turn = (turn + turned) % 4;
        let side = turn % 2 == 1;
        let whole = if side { [h, w] } else { [w, h] };
        let mut k = (MOST / (w as f64 * h as f64)).sqrt().min(1.);
        if let Some([rw, rh]) = room {
            k = k
                .min(rw as f64 / whole[0] as f64)
                .min(rh as f64 / whole[1] as f64);
        }
        let mut from: IWICBitmapSource = frame.cast()?;
        if k < 1. {
            let to = [w, h].map(|n| ((n as f64 * k).round() as u32).max(1));
            let small = works.CreateBitmapScaler()?;
            small.Initialize(&from, to[0], to[1], WICBitmapInterpolationModeFant)?;
            from = small.cast()?;
        }
        from = colours(works, &frame, from);
        if turn > 0 || flip {
            // Turning asks for dots in any order, so they have to be there first.
            let there = works.CreateBitmapFromSource(&from, WICBitmapCacheOnLoad)?;
            let new = works.CreateBitmapFlipRotator()?;
            let how = [
                WICBitmapTransformRotate0,
                WICBitmapTransformRotate90,
                WICBitmapTransformRotate180,
                WICBitmapTransformRotate270,
            ][turn as usize];
            let how = WICBitmapTransformOptions(
                how.0
                    | if flip {
                        WICBitmapTransformFlipHorizontal.0
                    } else {
                        0
                    },
            );
            new.Initialize(&there, how)?;
            from = new.cast()?;
        }
        let mut levels = vec![copy(works, &from)?];
        while room.is_none() && levels[levels.len() - 1].size.iter().all(|n| *n > 900) {
            levels.push(levels[levels.len() - 1].half());
        }
        Ok(Shot {
            whole,
            levels,
            frames: vec![],
        })
    }
}
/// A small film of the old kind: each picture covers a part of the last one.
fn moving(works: &IWICImagingFactory, all: &IWICBitmapDecoder, count: u32) -> Result<Shot> {
    unsafe {
        let about = all.GetMetadataQueryReader()?;
        let w = note(&about, w!("/logscrdesc/Width")).context("width")? as usize;
        let h = note(&about, w!("/logscrdesc/Height")).context("height")? as usize;
        anyhow::ensure!(w * h > 0 && w * h * count as usize <= 60 << 20, "too long");
        let mut paper = vec![0u32; w * h];
        let mut frames = vec![];
        for i in 0..count {
            let f = all.GetFrame(i)?;
            let m = f.GetMetadataQueryReader()?;
            let get = |n| note(&m, n).unwrap_or(0) as usize;
            let (x, y) = (get(w!("/imgdesc/Left")), get(w!("/imgdesc/Top")));
            let (delay, after) = (get(w!("/grctlext/Delay")), get(w!("/grctlext/Disposal")));
            let part = copy(works, &f.cast()?)?;
            let before = (after == 3).then(|| paper.clone());
            for (n, line) in part.dots.chunks(part.size[0].max(1)).enumerate() {
                for (k, dot) in line.iter().enumerate() {
                    if y + n < h && x + k < w && dot >> 24 > 0 {
                        paper[(y + n) * w + x + k] = *dot;
                    }
                }
            }
            let ms = if delay < 2 { 100 } else { delay as u32 * 10 };
            let now = Dots {
                size: [w, h],
                dots: paper.clone(),
            };
            frames.push((now, ms));
            if let Some(b) = before {
                paper = b;
            } else if after == 2 {
                for n in y..(y + part.size[1]).min(h) {
                    paper[n * w + x.min(w)..n * w + (x + part.size[0]).min(w)].fill(0);
                }
            }
        }
        Ok(Shot {
            whole: [w as u32, h as u32],
            levels: vec![],
            frames,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(w: usize, h: usize) -> Dots {
        let dots = (0..w * h)
            .map(|i| 0xff00_0000 | ((i % w * 255 / w) as u32) << 16 | (i / w * 255 / h) as u32)
            .collect();
        Dots { size: [w, h], dots }
    }
    #[test]
    fn a_picture_lies_where_it_belongs() {
        let s = sample(40, 30);
        let mut out = vec![0xff11_1111u32; 100 * 80];
        s.lay(&mut out, [100, 80], [0, 0, 100, 80], 1., [10., 20.]);
        assert_eq!(out[20 * 100 + 10], s.dots[0]);
        assert_eq!(out[49 * 100 + 49], s.dots[29 * 40 + 39]);
        assert_eq!(
            (out[19 * 100 + 10], out[50 * 100 + 49]),
            (0xff11_1111, 0xff11_1111)
        );
        // Partly out of sight, and larger or smaller than it is: no dot outside is touched.
        for k in [0.3, 1.7, 9.] {
            s.lay(&mut out, [100, 80], [5, 5, 95, 75], k, [-20., -7.]);
        }
        assert_eq!(out[0], 0xff11_1111);
        let half = s.half();
        assert!(half.size == [20, 15] && half.dots.iter().all(|d| d >> 24 == 255));
        assert_eq!(over(0xff80_8080, 0), 0xff80_8080);
        assert_eq!(over(0xff00_0000, 0x8040_4040), 0xff40_4040);
    }
    #[test]
    fn a_file_is_read_and_turned() {
        let works = begin().unwrap();
        let file = std::env::temp_dir().join(format!("aether-shot-{}.png", std::process::id()));
        let s = sample(300, 200);
        stage::save(&s.dots, s.size, &file).unwrap();
        let a = read(&works, &file, 0, None).unwrap();
        let b = read(&works, &file, 1, Some([100, 100])).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!((a.whole, &a.levels[0].dots), ([300, 200], &s.dots));
        assert_eq!((b.whole, b.levels[0].size), ([200, 300], [67, 100]));
    }
}
