//! The two wishes of a person who sees less that Windows passes on: high contrast, and
//! larger text. In high contrast there is no smoke. Everything lies on one solid ground,
//! has an outline, and wears the colours that were chosen in Windows.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows::{
    Win32::{
        Graphics::Gdi::{
            COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor,
            SYS_COLOR_INDEX,
        },
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::w,
};

static ON: AtomicBool = AtomicBool::new(false);
/// In percent.
static TEXT: AtomicU32 = AtomicU32::new(100);
/// Panels and the strip grow as a whole, so there is an end to it.
const LARGEST: u32 = 160;

/// Colours are 0xRRGGBB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub ground: u32,
    pub text: u32,
    /// What is chosen, and the text on it.
    pub mark: u32,
    pub on_mark: u32,
}
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}
/// How much larger everything is to be, 1 and up.
pub fn text() -> f32 {
    TEXT.load(Ordering::Relaxed) as f32 / 100.
}
pub fn colors() -> Colors {
    // Two of the themes that come with Windows, for tests and pictures.
    let sample = |light: bool| match light {
        true => [0xfffaef, 0x3d3d3d, 0x903909, 0xfff5e3],
        false => [0x202020, 0xffffff, 0x8ee3f0, 0x263b50],
    };
    let flag = |a: String| match a.as_str() {
        "--high-contrast" => Some(sample(false)),
        "--high-contrast-light" => Some(sample(true)),
        _ => None,
    };
    if let Some([ground, text, mark, on_mark]) = std::env::args().find_map(flag) {
        return Colors {
            ground,
            text,
            mark,
            on_mark,
        };
    }
    // Windows keeps red in the lowest byte.
    let color = |i: SYS_COLOR_INDEX| {
        let c = unsafe { GetSysColor(i) };
        (c & 255) << 16 | c & 0xff00 | c >> 16 & 255
    };
    Colors {
        ground: color(COLOR_WINDOW),
        text: color(COLOR_WINDOWTEXT),
        mark: color(COLOR_HIGHLIGHT),
        on_mark: color(COLOR_HIGHLIGHTTEXT),
    }
}
/// The same for GDI, which wants it the way Windows keeps it.
pub fn gdi(rgb: u32) -> u32 {
    (rgb & 255) << 16 | rgb & 0xff00 | rgb >> 16 & 255
}
/// A picture for the documents looks the same on every computer.
fn picture() -> bool {
    std::env::args().any(|a| a.ends_with("-preview"))
}
fn wanted() -> bool {
    // For tests and pictures, which must not change the Windows of this user.
    if std::env::args().any(|a| a.starts_with("--high-contrast")) {
        return true;
    }
    if picture() {
        return false;
    }
    let mut now = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let known = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            now.cbSize,
            Some(std::ptr::from_mut(&mut now).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    known.is_ok() && now.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0
}
fn factor() -> u32 {
    let given = std::env::args().find_map(|a| a.strip_prefix("--text-scale=")?.parse().ok());
    let (mut n, mut size) = (100u32, 4u32);
    if given.is_none() && !picture() {
        let known = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Accessibility"),
                w!("TextScaleFactor"),
                RRF_RT_REG_DWORD,
                None,
                Some(std::ptr::from_mut(&mut n).cast()),
                Some(&mut size),
            )
        };
        if known.is_err() {
            n = 100;
        }
    }
    given.unwrap_or(n).clamp(100, LARGEST)
}
/// Asks Windows again. True when something is different now.
pub fn look() -> bool {
    let (on, text) = (wanted(), factor());
    let before = ON.swap(on, Ordering::Relaxed);
    TEXT.swap(text, Ordering::Relaxed) != text || before != on
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_colour_survives_the_way_to_gdi_and_back() {
        for c in [0, 0xffffff, 0x1aebff, 0x123456] {
            assert_eq!(gdi(gdi(c)), c);
        }
        assert_eq!(gdi(0x1aebff), 0xffeb1a);
    }
}
/// What a pane of a panel becomes in high contrast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pane {
    Full(u32),
    /// Only its outline, the ground inside.
    Line(u32),
}
fn dark(color: u32) -> bool {
    (color >> 16 & 255) + (color >> 8 & 255) + (color & 255) < 0x180
}
impl Colors {
    /// Dark ink only stands on what is chosen.
    pub fn ink(&self, color: u32) -> u32 {
        if dark(color) { self.on_mark } else { self.text }
    }
    pub fn pane(&self, [w, h]: [i32; 2], color: u32, alpha: f32) -> Pane {
        let small = w.max(h) <= 26 || w.min(h) <= 8;
        match (dark(color), alpha >= 0.5) {
            (true, _) => Pane::Full(self.on_mark),
            (_, true) if small => Pane::Full(self.text),
            (_, true) => Pane::Full(self.mark),
            _ if w.min(h) <= 2 => Pane::Full(self.text),
            _ => Pane::Line(self.text),
        }
    }
}
