//! Words on the clipboard of Windows.
use super::*;
use windows::Win32::System::{DataExchange::*, Memory::*};

const WORDS: u32 = 13;
struct Open;
impl Open {
    fn now() -> Option<Self> {
        // Another program may hold it for a moment.
        (0..8).find_map(|i| unsafe {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(6));
            }
            OpenClipboard(None).ok().map(|_| Open)
        })
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
pub fn put(s: &str) {
    let wide: Vec<u16> = s
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain([0])
        .collect();
    let Some(_open) = Open::now() else { return };
    unsafe {
        let _ = EmptyClipboard();
        let Ok(place) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) else {
            return;
        };
        let to = GlobalLock(place).cast::<u16>();
        if to.is_null() {
            let _ = GlobalFree(place);
            return;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
        let _ = GlobalUnlock(place);
        if SetClipboardData(WORDS, HANDLE(place.0 as isize)).is_err() {
            let _ = GlobalFree(place);
        }
    }
}
pub fn text() -> Option<String> {
    let _open = Open::now()?;
    unsafe {
        let place = HGLOBAL(GetClipboardData(WORDS).ok()?.0 as *mut _);
        let from = GlobalLock(place).cast::<u16>();
        if from.is_null() {
            return None;
        }
        let most = GlobalSize(place) / 2;
        let all = std::slice::from_raw_parts(from, most);
        let end = all.iter().position(|c| *c == 0).unwrap_or(most);
        let words = String::from_utf16_lossy(&all[..end]);
        let _ = GlobalUnlock(place);
        Some(words)
    }
}
