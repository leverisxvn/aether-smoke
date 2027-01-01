//! Pictures of files as Windows knows them: the icon of a program, a small view of a
//! photo or a film. They are asked for on one thread, a few at a time.
use super::*;
use std::sync::mpsc::*;
use windows::Win32::{Graphics::Gdi::*, System::Com::*, UI::Shell::*};

pub struct Art {
    ask: Sender<(PathBuf, u32)>,
    hear: Receiver<(PathBuf, Option<Picture>)>,
    have: std::collections::HashMap<PathBuf, (Option<Picture>, u32)>,
    turn: u32,
}
/// More of them are let go again, those that were not seen for longest first.
const KEPT: usize = 260;
impl Art {
    pub fn new(window: HWND) -> Self {
        let (ask, todo) = channel::<(PathBuf, u32)>();
        let hear = aside(window, move |tell| unsafe {
            let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            while let Ok((path, n)) = todo.recv() {
                let found = view(&path, n);
                if !tell((path, found)) {
                    break;
                }
            }
            if ready.is_ok() {
                CoUninitialize();
            }
        });
        Self {
            ask,
            hear,
            have: Default::default(),
            turn: 0,
        }
    }
    /// True when something new has come.
    pub fn collect(&mut self) -> bool {
        let mut news = false;
        while let Ok((path, found)) = self.hear.try_recv() {
            news = true;
            self.have.insert(path, (found, self.turn));
        }
        self.turn += 1;
        if self.have.len() > KEPT {
            let mut ages: Vec<u32> = self.have.values().map(|v| v.1).collect();
            ages.sort_unstable();
            let old = ages[ages.len() - KEPT * 3 / 4];
            self.have.retain(|_, v| v.1 >= old);
        }
        news
    }
    pub fn get(&mut self, path: &Path, n: u32) -> Option<&mut Picture> {
        let turn = self.turn;
        if !self.have.contains_key(path) {
            self.have.insert(path.into(), (None, turn));
            let _ = self.ask.send((path.into(), n));
        }
        let one = self.have.get_mut(path)?;
        one.1 = turn;
        one.0.as_mut()
    }
    pub fn forget(&mut self) {
        self.have.clear();
    }
}
fn view(path: &Path, n: u32) -> Option<Picture> {
    unsafe {
        let from: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let size = SIZE {
            cx: n as i32,
            cy: n as i32,
        };
        let map = from
            .GetImage(size, SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK)
            .ok()?;
        let out = dots(map);
        DeleteObject(map);
        out
    }
}
/// The dots of a bitmap of Windows, the first line at the top.
pub fn dots(map: HBITMAP) -> Option<Picture> {
    unsafe {
        let mut about = BITMAP::default();
        GetObjectW(
            map,
            std::mem::size_of::<BITMAP>() as i32,
            Some((&raw mut about).cast()),
        );
        let (w, h) = (about.bmWidth, about.bmHeight.abs());
        if w <= 0 || h <= 0 || w as i64 * h as i64 > 4 << 20 {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut out = vec![0u32; (w * h) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(
            dc,
            map,
            0,
            h as u32,
            Some(out.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        // Some come without any alpha. Those are meant to be opaque.
        if out.iter().all(|p| p >> 24 == 0) {
            out.iter_mut().for_each(|p| *p |= 0xff00_0000);
        }
        // And some have not been multiplied by it yet.
        if out
            .iter()
            .any(|p| (p >> 16 & 255).max(p >> 8 & 255).max(p & 255) > p >> 24)
        {
            for p in &mut out {
                let a = *p >> 24;
                let part = |s: u32| (*p >> s & 255) * a / 255;
                *p = a << 24 | part(16) << 16 | part(8) << 8 | part(0);
            }
        }
        Some(Picture::new([w as u32, h as u32], out))
    }
}
