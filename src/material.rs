//! What smoke and ink are made of: a picture in memory, the smoke behind an icon, and
//! the threads that shade. The chip itself is in `adapter`.
use anyhow::{Result, ensure};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
};
#[path = "adapter.rs"]
mod adapter;
pub use adapter::{DOCK, Drift, Ghost, Offscreen, Plate, SCENES, Tip, Vapor};

pub(super) fn workers() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(std::thread::available_parallelism().map_or(2, |n| n.get().min(4)))
            .thread_name(|n| format!("Aether raster {n}"))
            .build()
            .expect("raster threads")
    })
}
// Top-down premultiplied DIB. Output and backdrop never share a DC.
// Silver has a second, unmodified logo plane. Other finishes use one.
pub struct DockArt {
    pub image: Layer,
    pub color: Option<Layer>,
}
impl DockArt {
    /// The smoke behind an icon: its size and how low it lies, in sizes of the icon, and
    /// its strength. `energy` comes from the hand, `weight` from what the program weighs:
    /// a heavy one stands in a cloud that is wider than itself.
    pub fn fog(energy: f32, weight: f32) -> [f32; 3] {
        let own = weight * (1. - 0.4 * energy);
        let size = (0.92 + energy * 0.29).max((1.25 + 0.75 * weight) * own.min(1.).powf(0.15));
        [size, 0.06 - 0.10 * own, (energy * 0.50).max(own.powf(0.8))]
    }
    pub fn reveal(energy: f32) -> f32 {
        let x = ((energy - 0.25) / 0.75).clamp(0., 1.);
        x * x * (3. - 2. * x) * 0.86
    }
}
pub struct Layer {
    pub(super) dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    ptr: *mut u32,
    pub(super) w: i32,
    pub(super) h: i32,
}
thread_local! {
    // Only the most recent small overlay can be retained. No frame-sized DIBs.
    static INK_DIB: std::cell::RefCell<Option<Layer>> = const {std::cell::RefCell::new(None)};
}
impl Layer {
    pub(super) fn ink_buffer(w: i32, h: i32) -> Result<Self> {
        if let Some(dib) = INK_DIB.with_borrow_mut(|slot| {
            if slot.as_ref().is_some_and(|l| l.w == w && l.h == h) {
                slot.take()
            } else {
                None
            }
        }) {
            return Ok(dib);
        }
        Self::new(w, h)
    }
    pub(super) fn recycle_ink(self) {
        if self.w as i64 * self.h as i64 <= 96 * 1024 {
            INK_DIB.with_borrow_mut(|slot| *slot = Some(self));
        }
    }
    pub fn new(w: i32, h: i32) -> Result<Self> {
        unsafe {
            let head = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = std::ptr::null_mut();
            let dib = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut ptr, None, 0)?;
            let dc = CreateCompatibleDC(None);
            if dc.0 == 0 {
                let _ = DeleteObject(dib);
                anyhow::bail!("Aether DC");
            }
            let old = SelectObject(dc, dib);
            if old.0 == 0 || ptr.is_null() {
                let _ = DeleteDC(dc);
                let _ = DeleteObject(dib);
                anyhow::bail!("Aether DIB");
            }
            Ok(Self {
                dc,
                dib,
                old,
                ptr: ptr.cast(),
                w,
                h,
            })
        }
    }
    pub fn output(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, (self.w * self.h) as usize) }
    }
    // Keep the original row pitch. Resolving into the top left quarter means
    // no separate composition bitmap and no extra full-screen render pass.
    pub(super) fn resolve_2x(&mut self, transparent: bool) {
        let stride = self.w as usize;
        debug_assert!(self.w % 2 == 0 && self.h % 2 == 0);
        unsafe {
            let _ = GdiFlush();
        }
        let buf = self.output();
        for y in 0..buf.len() / (stride * 2) {
            let src = 2 * y * stride;
            for x in 0..stride / 2 {
                let base = src + 2 * x;
                let taps = [
                    buf[base],
                    buf[base + 1],
                    buf[base + stride],
                    buf[base + stride + 1],
                ];
                buf[y * stride + x] = Self::coverage(taps, transparent);
            }
        }
    }
    /// Text and thin marks on live smoke. GDI leaves alpha at zero, but on
    /// black its brightest channel *is* the coverage of a light glyph, so
    /// grey ink lets the smoke through and edges never carry a dark fringe.
    pub(super) fn resolve_ink(&mut self) {
        let stride = self.w as usize;
        unsafe {
            let _ = GdiFlush();
        }
        for c in self.output() {
            if *c != 0 && *c >> 24 == 0 {
                *c |= (*c & 255).max(*c >> 8 & 255).max(*c >> 16 & 255) << 24;
            }
        }
        let buf = self.output();
        for y in 0..buf.len() / (stride * 2) {
            let src = 2 * y * stride;
            for x in 0..stride / 2 {
                let base = src + 2 * x;
                let taps = [
                    buf[base],
                    buf[base + 1],
                    buf[base + stride],
                    buf[base + stride + 1],
                ];
                buf[y * stride + x] = Self::coverage(taps, false);
            }
        }
    }
    #[inline]
    fn coverage(taps: [u32; 4], transparent: bool) -> u32 {
        // GDI paints BGR, while AlphaBlend already writes premultiplied BGRA.
        // Restore each sample *before* filtering, so the contour keeps coverage.
        let c = taps[0];
        if c == taps[1] && c == taps[2] && c == taps[3] {
            return if transparent && c != 0 && c >> 24 == 0 {
                c | 0xff000000
            } else {
                c
            };
        }
        const MASK: u32 = 0x00ff00ff;
        let mut rb = 0x20002;
        let mut ga = 0x20002;
        for mut c in taps {
            if transparent && c != 0 && c >> 24 == 0 {
                c |= 0xff000000;
            }
            rb += c & MASK;
            ga += (c >> 8) & MASK;
        }
        ((rb >> 2) & MASK) | (((ga >> 2) & MASK) << 8)
    }
    /// Shows it in a window that is made of it alone.
    pub fn present(&self, hwnd: HWND) -> Result<()> {
        let source = POINT::default();
        let size = SIZE {
            cx: self.w,
            cy: self.h,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&size),
                self.dc,
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )?;
        }
        Ok(())
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.dc, self.old);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.dib);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::Layer;
    #[test]
    fn resolves_edges_in_premultiplied_color() {
        assert_eq!(Layer::coverage([0, 0, 0, 0], true), 0);
        assert_eq!(Layer::coverage([0xffffff, 0, 0, 0], true), 0x40404040);
        assert_eq!(Layer::coverage([0x80402010; 4], true), 0x80402010);
        assert_eq!(Layer::coverage([0x00808080; 4], true), 0xff808080);
        assert_eq!(
            Layer::coverage([0x112233, 0x334455, 0x112233, 0x334455], false),
            0x223344
        );
    }
}
