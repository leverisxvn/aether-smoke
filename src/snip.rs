//! Region capture. Keep only the selected pixels, never a virtual-desktop snapshot.
use super::*;
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};
use windows::{
    Win32::System::{DataExchange::*, Memory::*},
    core::{HSTRING, w},
};
type Pt = (i32, i32);
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
impl Area {
    fn between(a: Pt, b: Pt) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs(),
            h: (a.1 - b.1).abs(),
        }
    }
    fn clamp(self, p: Pt) -> Pt {
        (
            p.0.clamp(self.x, self.x + self.w),
            p.1.clamp(self.y, self.y + self.h),
        )
    }
    fn valid(self) -> bool {
        self.w > 0 && self.h > 0 && (self.w as i64 * self.h as i64) <= 33_554_432
    }
    fn contains(self, p: Pt) -> bool {
        (self.x..self.x + self.w).contains(&p.0) && (self.y..self.y + self.h).contains(&p.1)
    }
    fn rect(self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
    fn local(self, origin: Self) -> Self {
        Self {
            x: self.x - origin.x,
            y: self.y - origin.y,
            ..self
        }
    }
}
struct Frame {
    area: Area,
    data: Layer,
    masks: Vec<Area>,
}
impl Frame {
    fn take(area: Area, source: HDC, at: Pt) -> Result<Self> {
        ensure!(area.valid(), "region size");
        let mut data = Layer::new(area.w, area.h)?;
        unsafe {
            BitBlt(
                data.dc,
                0,
                0,
                area.w,
                area.h,
                source,
                at.0,
                at.1,
                SRCCOPY | CAPTUREBLT,
            )?;
            GdiFlush().ok()?;
        }
        for p in data.output() {
            *p |= 0xff000000;
        }
        Ok(Self {
            area,
            data,
            masks: vec![],
        })
    }
    fn capture(area: Area, fixture: bool) -> Result<Self> {
        ensure!(area.valid(), "region size");
        if fixture {
            let mut sample = Layer::new(area.w, area.h)?;
            for (i, p) in sample.output().iter_mut().enumerate() {
                *p = 0xff000080
                    | (((i as u32 % area.w as u32) & 255) << 16)
                    | (((i as u32 / area.w as u32) & 255) << 8);
            }
            return Self::take(area, sample.dc, (0, 0));
        }
        unsafe {
            let screen = GetDC(None);
            ensure!(screen.0 != 0, "desktop DC");
            let image = Self::take(area, screen, (area.x, area.y));
            let _ = ReleaseDC(None, screen);
            image
        }
    }
    fn flatten(&mut self) {
        let w = self.area.w as usize;
        let data = self.data.output();
        for b in &self.masks {
            let a = b.local(self.area);
            for y in a.y..a.y + a.h {
                let start = y as usize * w + a.x as usize;
                data[start..start + a.w as usize].fill(0xff000000);
            }
        }
    }
    fn encode(&mut self, out: impl Write) -> Result<()> {
        self.flatten();
        let b = self.area;
        let mut encoder = png::Encoder::new(out, b.w as u32, b.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header()?;
        let mut stream = writer.stream_writer_with_size(65536)?;
        let mut row = vec![0u8; b.w as usize * 3];
        for pixels in self.data.output().chunks_exact(b.w as usize) {
            for (dst, p) in row.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
                dst.copy_from_slice(&[(*p >> 16) as u8, (*p >> 8) as u8, *p as u8]);
            }
            stream.write_all(&row)?;
        }
        stream.finish()?;
        writer.finish()?;
        Ok(())
    }
    fn save(&mut self, root: &Path) -> Result<PathBuf> {
        fs::create_dir_all(root)?;
        let t = unsafe { GetLocalTime() };
        let name = format!(
            "Aether-{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        );
        let path = root.join(format!("{name}.png"));
        let tmp = path.with_extension(format!("{}.part", std::process::id()));
        let file = fs::File::create_new(&tmp)?;
        let result = (|| -> Result<()> {
            let mut out = BufWriter::new(file);
            self.encode(&mut out)?;
            out.flush()?;
            drop(out);
            // Never replace an existing screenshot.
            unsafe {
                windows::Win32::Storage::FileSystem::MoveFileW(
                    &HSTRING::from(tmp.as_os_str()),
                    &HSTRING::from(path.as_os_str()),
                )?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        Ok(path)
    }
    fn dib(&mut self) -> Result<HGLOBAL> {
        self.flatten();
        let a = self.area;
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: a.w,
            biHeight: a.h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: (a.w * a.h * 4) as u32,
            ..Default::default()
        };
        unsafe {
            let mem = GlobalAlloc(
                GMEM_MOVEABLE,
                header.biSize as usize + header.biSizeImage as usize,
            )?;
            let ptr = GlobalLock(mem).cast::<BITMAPINFOHEADER>();
            if ptr.is_null() {
                let _ = GlobalFree(mem);
                anyhow::bail!("clipboard allocation");
            }
            ptr.write(header);
            let payload = ptr.add(1).cast::<u32>();
            let w = a.w as usize;
            for (n, row) in self.data.output().chunks_exact(w).rev().enumerate() {
                std::ptr::copy_nonoverlapping(row.as_ptr(), payload.add(n * w), w);
            }
            let _ = GlobalUnlock(mem);
            Ok(mem)
        }
    }
    fn copy(&mut self, owner: HWND) -> Result<()> {
        let mem = self.dib()?;
        unsafe {
            if let Err(err) = OpenClipboard(owner) {
                let _ = GlobalFree(mem);
                return Err(err.into());
            }
            let result = EmptyClipboard().and_then(|_| SetClipboardData(8, HANDLE(mem.0 as isize)));
            let _ = CloseClipboard();
            if let Err(err) = result {
                let _ = GlobalFree(mem);
                return Err(err.into());
            }
        }
        Ok(())
    }
}
const CANCEL: u32 = WM_APP + 45;
const LOST: u32 = WM_APP + 46;
unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if matches!(
            m,
            WM_KILLFOCUS | WM_CANCELMODE | WM_DISPLAYCHANGE | WM_CLOSE | WM_CAPTURECHANGED
        ) {
            let _ = PostMessageW(
                h,
                if m == WM_CAPTURECHANGED { LOST } else { CANCEL },
                WPARAM(0),
                LPARAM(0),
            );
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}
fn popup(bounds: Area, main: bool) -> Result<Window> {
    unsafe {
        let class = WNDCLASSW {
            hInstance: GetModuleHandleW(None)?.into(),
            lpfnWndProc: Some(procedure),
            lpszClassName: if main {
                w!("AetherSnip")
            } else {
                w!("AetherSnipSurface")
            },
            hCursor: LoadCursorW(None, IDC_CROSS)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        ensure!(
            RegisterClassW(&class) != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS,
            "capture class"
        );
        let style = WS_EX_LAYERED
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | if main {
                WINDOW_EX_STYLE(0)
            } else {
                WS_EX_TRANSPARENT | WS_EX_NOACTIVATE
            };
        let h = CreateWindowExW(
            style,
            class.lpszClassName,
            w!("Aether · Chụp vùng"),
            WS_POPUP,
            bounds.x,
            bounds.y,
            bounds.w,
            bounds.h,
            None,
            None,
            class.hInstance,
            None,
        );
        ensure!(h.0 != 0, "capture window");
        Ok(Window(h))
    }
}
fn show(h: HWND, a: Area) -> Result<()> {
    unsafe {
        SetWindowPos(
            h,
            HWND_TOPMOST,
            a.x,
            a.y,
            a.w,
            a.h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
    }
    Ok(())
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Copy,
    Save,
    Stash,
    Undo,
    Reset,
    Cancel,
}
const BUTTONS: [(Button, &str, i32); 6] = [
    (Button::Copy, "Chép", 84),
    (Button::Save, "Lưu PNG", 94),
    (Button::Stash, "+ Khay", 86),
    (Button::Undo, "Hoàn tác", 93),
    (Button::Reset, "Chọn lại", 87),
    (Button::Cancel, "Esc", 54),
];
pub(super) enum Outcome {
    Cancel,
    Copied,
    Saved(PathBuf, bool),
}
struct Review {
    frame: Frame,
    _image: Window,
    covers: Vec<Window>,
}
pub(super) struct Snip {
    shade: Window,
    bounds: Area,
    palette: Window,
    hot: Option<Button>,
    buttons: Vec<(Button, Area)>,
    pressed: Option<Button>,
    anchor: Option<Pt>,
    last: Option<Area>,
    review: Option<Review>,
    draft: Option<Window>,
    fixture: bool,
    palette_hidden: bool,
}
impl Snip {
    pub fn start() -> Result<Self> {
        unsafe {
            let bounds = Area {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            };
            ensure!(
                bounds.w > 0 && bounds.h > 0 && bounds.w <= 32767 && bounds.h <= 32767,
                "virtual display bounds"
            );
            let shade = popup(bounds, true)?;
            let palette = popup(Area::default(), false)?;
            SetLayeredWindowAttributes(shade.0, COLORREF(0), 105, LWA_ALPHA)?;
            let _ = ShowWindow(shade.0, SW_SHOW);
            let _ = SetForegroundWindow(shade.0);
            let _ = SetFocus(shade.0);
            let mut s = Self {
                shade,
                bounds,
                palette,
                hot: None,
                buttons: Vec::new(),
                pressed: None,
                anchor: None,
                last: None,
                review: None,
                draft: None,
                palette_hidden: false,
                fixture: std::env::args().any(|arg| arg == "--snip-fixture"),
            };
            s.toolbar()?;
            Ok(s)
        }
    }
    pub fn hwnd(&self) -> HWND {
        self.shade.0
    }
    fn toolbar(&mut self) -> Result<()> {
        if self.palette_hidden {
            self.buttons.clear();
            unsafe {
                let _ = ShowWindow(self.palette.0, SW_HIDE);
            }
            return Ok(());
        }
        unsafe {
            let mut pt = POINT::default();
            // Non-input desktops may deny cursor queries. Use the primary monitor then.
            let _ = GetCursorPos(&mut pt);
            let selected = self.review.as_ref().map(|r| r.frame.area);
            if let Some(r) = selected {
                pt = POINT {
                    x: r.x + r.w / 2,
                    y: r.y + r.h / 2,
                };
            }
            let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let work = info.rcWork;
            let mut dx = 96;
            let mut dy = 96;
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let scale = (dx as f32 / 96.)
                .min((work.right - work.left - 8) as f32 / 676.)
                .max(0.5);
            let px = |x: i32| (x as f32 * scale).round() as i32;
            let width = px(if selected.is_some() { 670 } else { 466 });
            let height = px(52);
            let y = selected
                .map_or(work.top + px(24), |r| {
                    let below = r.y + r.h + px(12);
                    if below + height <= work.bottom {
                        below
                    } else {
                        r.y - height - px(12)
                    }
                })
                .clamp(work.top, (work.bottom - height).max(work.top));
            let x = (pt.x - width / 2).clamp(work.left, (work.right - width).max(work.left));
            let bar = Area {
                x,
                y,
                w: width,
                h: height,
            };

            self.buttons.clear();
            let mut layer = Layer::new(width, height)?;
            let dc = layer.dc;
            let font = CreateFontW(
                -px(15),
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                w!("Segoe UI"),
            );
            let old = SelectObject(dc, font);
            let _ = SetBkMode(dc, TRANSPARENT);
            let _ = SetTextColor(dc, COLORREF(0xf7f7f7));
            for (n, p) in layer.output().iter_mut().enumerate() {
                let v = 62 - 33 * (n as u32 / width as u32) / height as u32;
                *p = v * 0x010101;
            }
            let text = |a: Area, label: &str| {
                DrawTextW(
                    dc,
                    &mut crate::words::say(label).encode_utf16().collect::<Vec<_>>(),
                    &mut a.rect(),
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            };
            if let Some(r) = selected {
                text(
                    Area {
                        x: 0,
                        y: 0,
                        w: px(157),
                        h: height,
                    },
                    &format!("{} × {}", r.w, r.h),
                );
                let mut left = 158;
                for (cmd, label, w) in BUTTONS {
                    let b = Area {
                        x: px(left),
                        y: 0,
                        w: px(w),
                        h: height,
                    };
                    self.buttons.push((cmd, Area { x: b.x + x, y, ..b }));
                    let _ = FillRect(
                        dc,
                        &RECT {
                            left: b.x,
                            top: px(14),
                            right: b.x + 1,
                            bottom: height - px(14),
                        },
                        HBRUSH(GetStockObject(GRAY_BRUSH).0),
                    );
                    if self.hot == Some(cmd) {
                        let rect = RECT {
                            left: b.x + px(4),
                            top: px(6),
                            right: b.x + b.w - px(4),
                            bottom: height - px(6),
                        };
                        let brush = CreateSolidBrush(COLORREF(if self.pressed == Some(cmd) {
                            0x777777
                        } else {
                            0x555555
                        }));
                        let _ = FillRect(dc, &rect, brush);
                        let _ = DeleteObject(brush);
                    }
                    text(b, label);
                    left += w;
                }
            } else {
                text(
                    Area {
                        x: 0,
                        y: 0,
                        w: width,
                        h: height,
                    },
                    "Kéo để chọn vùng    ·    Kéo tiếp để che    ·    Esc hủy",
                );
            }
            let _ = SelectObject(dc, old);
            let _ = DeleteObject(font);
            GdiFlush().ok()?;
            let radius = height / 2;
            for (n, p) in layer.output().iter_mut().enumerate() {
                let u = n as i32 % width;
                let v = n as i32 / width;
                let d = (u - u.clamp(radius, width - radius)).pow(2) + (v - radius).pow(2);
                *p = if d > radius * radius {
                    0
                } else if d > (radius - 1).pow(2) || v == 0 || v == height - 1 {
                    0xff969696
                } else {
                    *p | 0xff000000
                };
            }
            layer.present(self.palette.0)?;
            show(self.palette.0, bar)
        }
    }
    fn button(&self, p: Pt) -> Option<Button> {
        self.buttons
            .iter()
            .find(|(_, b)| b.contains(p))
            .map(|v| v.0)
    }
    fn draw_drag(&mut self, r: Area) -> Result<()> {
        unsafe {
            let h = self.hwnd();
            if self.review.is_some() {
                if r.w > 0 && r.h > 0 {
                    let mask = if let Some(mask) = self.draft.take() {
                        mask
                    } else {
                        popup(r, false)?
                    };
                    SetLayeredWindowAttributes(mask.0, COLORREF(0), 240, LWA_ALPHA)?;
                    show(mask.0, r)?;
                    self.draft = Some(mask);
                } else {
                    self.draft = None;
                }
            } else {
                let dc = GetDC(h);
                if let Some(old) = self.last {
                    FrameRect(
                        dc,
                        &old.local(self.bounds).rect(),
                        HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    );
                }
                FrameRect(
                    dc,
                    &r.local(self.bounds).rect(),
                    HBRUSH(GetStockObject(WHITE_BRUSH).0),
                );
                let _ = ReleaseDC(h, dc);
            }
            self.last = Some(r);
        }
        Ok(())
    }
    fn freeze(&mut self, r: Area) -> Result<()> {
        unsafe {
            ensure!(r.valid(), "region size");
            SetLayeredWindowAttributes(self.hwnd(), COLORREF(0), 0, LWA_ALPHA)?;
            DwmFlush()?;
            let frame = Frame::capture(r, self.fixture)?;
            SetLayeredWindowAttributes(self.hwnd(), COLORREF(0), 105, LWA_ALPHA)?;
            let _ = InvalidateRect(self.hwnd(), None, true);
            let image = popup(r, false)?;
            frame.data.present(image.0)?;
            show(image.0, r)?;
            self.review = Some(Review {
                frame,
                _image: image,
                covers: Vec::new(),
            });
            self.toolbar()
        }
    }
}

impl Snip {
    fn action(&mut self, button: Button, owner: HWND) -> Result<Option<Outcome>> {
        if button == Button::Cancel {
            return Ok(Some(Outcome::Cancel));
        }
        let Some(review) = &mut self.review else {
            return Ok(None);
        };
        match button {
            Button::Cancel => unreachable!(),
            Button::Reset => {
                self.review = None;
                self.palette_hidden = false;
                self.toolbar()?;
            }
            Button::Undo => {
                review.frame.masks.pop();
                review.covers.pop();
            }
            Button::Copy => {
                if self.fixture {
                    let data = review.frame.dib()?;
                    unsafe {
                        let _ = GlobalFree(data);
                    }
                } else {
                    review.frame.copy(owner)?;
                }
                return Ok(Some(Outcome::Copied));
            }
            Button::Save | Button::Stash => {
                let dir = shots::folder().ok_or_else(|| anyhow::anyhow!("data directory"))?;
                let file = review.frame.save(&dir)?;
                return Ok(Some(Outcome::Saved(file, button == Button::Stash)));
            }
        }
        Ok(None)
    }
    pub fn input(&mut self, msg: &MSG, owner: HWND) -> Result<Option<Outcome>> {
        let h = self.hwnd();
        let p = self.bounds.clamp((
            self.bounds.x + msg.lParam.0 as i16 as i32,
            self.bounds.y + (msg.lParam.0 >> 16) as i16 as i32,
        ));
        let area = self.review.as_ref().map_or(self.bounds, |r| r.frame.area);
        match msg.message {
            CANCEL | WM_RBUTTONDOWN | WM_CLOSE => return Ok(Some(Outcome::Cancel)),
            LOST if (self.anchor.is_some() || self.pressed.is_some())
                && unsafe { GetCapture() } != h =>
            {
                return Ok(Some(Outcome::Cancel));
            }
            WM_KEYDOWN => {
                if msg.wParam.0 == 27 {
                    return Ok(Some(Outcome::Cancel));
                }
                if self.anchor.is_some() || self.pressed.is_some() || msg.lParam.0 & (1 << 30) != 0
                {
                    return Ok(None);
                }
                if msg.wParam.0 == 32 && self.review.is_some() {
                    self.palette_hidden = !self.palette_hidden;
                    self.hot = None;
                    self.toolbar()?;
                    return Ok(None);
                }
                let cmd = match msg.wParam.0 {
                    13 | 67 => Button::Copy,
                    83 => Button::Save,
                    89 => Button::Stash,
                    8 | 90 => Button::Undo,
                    82 => Button::Reset,
                    _ => return Ok(None),
                };
                return self.action(cmd, owner);
            }
            WM_LBUTTONDOWN => {
                if self.anchor.is_some() {
                    return Ok(None);
                }
                if let Some(cmd) = self.button(p) {
                    self.pressed = Some(cmd);
                    self.hot = Some(cmd);
                    self.toolbar()?;
                } else if area.contains(p) {
                    unsafe {
                        let _ = ShowWindow(self.palette.0, SW_HIDE);
                    }
                    self.hot = None;
                    self.anchor = Some(p);
                    self.last = None;
                } else {
                    return Ok(None);
                }
                unsafe {
                    SetCapture(h);
                }
            }
            WM_MOUSEMOVE => {
                if let Some(a) = self.anchor {
                    self.draw_drag(Area::between(a, area.clamp(p)))?;
                } else {
                    let hot = self.button(p);
                    if hot != self.hot {
                        self.hot = hot;
                        self.toolbar()?;
                    }
                }
            }
            WM_LBUTTONUP => {
                if unsafe { GetCapture() } != h {
                    return Ok(None);
                }
                unsafe {
                    let _ = ReleaseCapture();
                }
                if let Some(b) = self.pressed.take() {
                    self.toolbar()?;
                    if self.button(p) == Some(b) {
                        return self.action(b, owner);
                    }
                } else if let Some(a) = self.anchor.take() {
                    let r = Area::between(a, area.clamp(p));
                    self.last = None;
                    if let Some(rev) = &mut self.review {
                        self.draft = None;
                        if r.valid() {
                            ensure!(rev.covers.len() < 64, "redaction limit");
                            let mask = popup(r, false)?;
                            unsafe {
                                SetLayeredWindowAttributes(mask.0, COLORREF(0), 255, LWA_ALPHA)?;
                            }
                            show(mask.0, r)?;
                            rev.covers.push(mask);
                            rev.frame.masks.push(r);
                        }
                        self.toolbar()?;
                    } else if r.w >= 2 && r.h >= 2 {
                        self.freeze(r)?;
                    } else {
                        unsafe {
                            let _ = InvalidateRect(h, None, true);
                        }
                        self.toolbar()?;
                    }
                }
            }
            _ => unsafe {
                DispatchMessageW(msg);
            },
        }
        Ok(None)
    }
}
impl Drop for Snip {
    fn drop(&mut self) {
        unsafe {
            if GetCapture() == self.hwnd() {
                let _ = ReleaseCapture();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_mixed_monitor_and_bottom_up_redaction() -> Result<()> {
        let region = Area::between((2, -20), (-3, -23));
        assert_eq!(
            region,
            Area {
                x: -3,
                y: -23,
                w: 5,
                h: 3
            }
        );
        assert!(!Area::between((0, 0), (16384, 8192)).valid());
        assert_eq!(region.clamp((-100, 70)), (-3, -20));
        let mut img = Frame::capture(region, true)?;
        img.masks.push(Area::between((-2, -22), (1, -20)));
        let mem = img.dib()?;
        unsafe {
            let header = GlobalLock(mem).cast::<BITMAPINFOHEADER>();
            assert!(!header.is_null());
            assert_eq!((*header).biHeight, 3);
            assert_eq!((*header).biWidth, 5);
            assert_eq!((*header).biSizeImage, 60);
            let pixels = std::slice::from_raw_parts(header.add(1).cast::<u32>(), 15);
            for i in 0..15 {
                let x = i % 5;
                let y = 2 - i / 5;
                let expected = if (1..4).contains(&x) && y > 0 {
                    0xff000000
                } else {
                    0xff000080 | (x << 16) | (y << 8)
                };
                assert_eq!(pixels[i as usize], expected);
            }
            let _ = GlobalUnlock(mem);
            let _ = GlobalFree(mem);
        }
        Ok(())
    }
    #[test]
    fn masked_png_thumbnail_and_history() -> Result<()> {
        let root = std::env::temp_dir().join(format!("AetherGalleryTest-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mut img = Frame::capture(
            Area {
                x: -480,
                y: -100,
                w: 720,
                h: 400,
            },
            true,
        )?;
        img.masks.push(Area {
            x: -480,
            y: -100,
            w: 40,
            h: 30,
        });
        let path = img.save(&root)?;
        // Two points by two become one, and a square keeps the middle.
        let half = shots::thumbnail(&path, [360, 200]).expect("saved preview");
        assert_eq!(half.len(), 360 * 200);
        assert_eq!(half[0], 0xff000000);
        assert_eq!(half[20], 0xff280080);
        let square = shots::thumbnail(&path, [40, 40]).expect("square preview");
        assert_eq!(square.len(), 1600);
        assert_ne!(square[0], 0xff000000);
        // A picture smaller than its place is made larger.
        assert_eq!(
            shots::thumbnail(&path, [900, 500]).map(|p| p.len()),
            Some(450_000)
        );
        let entries = shots::entries(&root);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].action,
            Action::Resource(path.to_string_lossy().into_owned())
        );
        fs::write(&path, b"incomplete")?;
        assert!(shots::thumbnail(&path, [40, 40]).is_none());
        fs::remove_file(&path)?;
        fs::remove_dir(&root)?;
        Ok(())
    }
}
