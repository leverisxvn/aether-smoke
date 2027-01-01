//! What windows look like when they go up in smoke. A picture is taken at the very
//! moment, lives in memory until its smoke is gone, and is never written down. Games
//! and windows that do not want to be looked at are plain smoke instead.
use super::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};

/// Premultiplied pixels and their size.
pub type Face = (Vec<u32>, (u32, u32));
/// One of them: where it is on the screen, and what it shows.
pub type Ghost = (RECT, Option<Face>);
/// More than that nobody can tell apart in the air.
const MOST: usize = 8;
/// So long a hand waits for something to happen.
const PATIENCE: Duration = Duration::from_millis(170);

/// Where a window is seen, without the shadow that Windows counts as a part of it.
pub(super) fn frame(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let size = size_of::<RECT>() as u32;
    unsafe {
        if IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
            return None;
        }
        let to = std::ptr::from_mut(&mut r).cast();
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, to, size).ok()?;
    }
    (r.right - r.left >= 40 && r.bottom - r.top >= 24).then_some(r)
}
/// Whether it may be looked at, and will answer.
pub(super) fn willing(h: HWND) -> bool {
    let mut asks = 0u32;
    unsafe {
        !IsHungAppWindow(h).as_bool()
            && (GetWindowDisplayAffinity(h, &mut asks).is_err() || asks == 0)
    }
}
pub(super) fn face(h: HWND, seen: RECT) -> Option<Face> {
    let mut all = RECT::default();
    unsafe { GetWindowRect(h, &mut all).ok()? };
    let (w, high) = (all.right - all.left, all.bottom - all.top);
    if w < 40 || high < 24 || w as i64 * high as i64 > 34_000_000 {
        return None;
    }
    let mut layer = material::Layer::new(w, high).ok()?;
    // Asks the compositor for its picture, which also has what a chip has drawn.
    let whole = PRINT_WINDOW_FLAGS(2);
    unsafe {
        if !PrintWindow(h, layer.dc, whole).as_bool() {
            return None;
        }
        let _ = GdiFlush();
    }
    let (x, y) = ((seen.left - all.left).max(0), (seen.top - all.top).max(0));
    let size = [
        (seen.right - seen.left).min(w - x),
        (seen.bottom - seen.top).min(high - y),
    ];
    let round = if unsafe { IsZoomed(h).as_bool() } {
        0.
    } else {
        8. * unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) } as f32 / 96.
    };
    cut(layer.output(), w as usize, [x, y], size, round)
}
/// A part of a picture, solid but for its corners. None when nothing is on it.
fn cut(all: &[u32], row: usize, [x, y]: [i32; 2], [w, h]: [i32; 2], round: f32) -> Option<Face> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut out = Vec::with_capacity((w * h) as usize);
    for line in all.chunks_exact(row).skip(y as usize).take(h as usize) {
        let part = &line[x as usize..(x + w) as usize];
        out.extend(part.iter().map(|p| p | 0xff00_0000));
    }
    // What will not be shown comes back black.
    if out.iter().step_by(97).all(|p| p & 0xff_ffff == 0) {
        return None;
    }
    let n = round.ceil() as i32;
    for j in 0..n.min(h) {
        for i in 0..n.min(w) {
            let (dx, dy) = (round - i as f32 - 0.5, round - j as f32 - 0.5);
            let k = (round - dx.hypot(dy) + 0.5).clamp(0., 1.);
            for (i, j) in [
                (i, j),
                (w - 1 - i, j),
                (i, h - 1 - j),
                (w - 1 - i, h - 1 - j),
            ] {
                let p = &mut out[(j * w + i) as usize];
                let part = |s: u32| (((*p >> s & 255) as f32 * k) as u32) << s;
                *p = part(0) | part(8) | part(16) | part(24);
            }
        }
    }
    Some((out, (w as u32, h as u32)))
}
/// `a` hides `b`.
fn hides(a: &RECT, b: &RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}
/// Those of them that are seen, the ones in the back first, with their pictures. All
/// of them are asked at once, and nobody waits for one that does not answer.
/// `plain`: is not looked at.
pub fn seen(owners: &[arrange::Owner], plain: impl Fn(&arrange::Owner) -> bool) -> Vec<Ghost> {
    let mut list: Vec<(HWND, RECT, bool)> = vec![];
    for o in owners.iter().filter(|o| o.current()) {
        let Some(r) = frame(o.hwnd) else { continue };
        if crate::desktop::allowed(o.hwnd) && !list.iter().any(|(_, a, _)| hides(a, &r)) {
            list.push((o.hwnd, r, willing(o.hwnd) && !plain(o)));
        }
    }
    list.truncate(MOST);
    list.reverse();
    let (send, answers) = std::sync::mpsc::channel();
    for (i, &(h, r, _)) in list.iter().enumerate().filter(|(_, l)| l.2) {
        let send = send.clone();
        let work = move || {
            let _ = send.send((i, face(h, r)));
        };
        let _ = std::thread::Builder::new().name("Ghost".into()).spawn(work);
    }
    drop(send);
    let mut out: Vec<Ghost> = list.iter().map(|l| (l.1, None)).collect();
    let end = Instant::now() + PATIENCE;
    while let Ok((i, f)) = answers.recv_timeout(end.saturating_duration_since(Instant::now())) {
        out[i].1 = f;
    }
    out
}
/// Four windows that never were, for pictures of the smoke.
pub(super) fn sample([w, h]: [f32; 2]) -> Vec<Ghost> {
    let place = |l: f32, t: f32, r: f32, b: f32| RECT {
        left: (l * w) as i32,
        top: (t * h) as i32,
        right: (r * w) as i32,
        bottom: (b * h) as i32,
    };
    let rows = [
        (place(0.05, 0.08, 0.42, 0.56), [0xf4f4f4, 0x2c2c2c], 27),
        (place(0.30, 0.34, 0.66, 0.86), [0x101214, 0xc8ccd0], 21),
        (place(0.62, 0.07, 0.95, 0.50), [0xe8e4dc, 0x4a6a8a], 34),
        (place(0.70, 0.46, 0.96, 0.84), [0x20242c, 0x8fb0d8], 24),
    ];
    let paint = |(r, [ground, ink], step): (RECT, [u32; 2], i32)| {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut all = vec![0u32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let bar = y < 36;
                let line = (y - 60).div_euclid(step);
                let long = w * (40 + (line * 37 + step).rem_euclid(52)) / 100;
                let word = (x / 9 + line * 5) % 7 != 0;
                let on = !bar && y > 60 && (y - 60).rem_euclid(step) < step / 3;
                let on = on && x > 34 && x < long && word && y < h - 30;
                all[(y * w + x) as usize] = match (bar, on) {
                    (true, _) => ground ^ 0x0c0c0c,
                    (_, true) => ink,
                    _ => ground,
                };
            }
        }
        (r, cut(&all, w as usize, [0, 0], [w, h], 10.))
    };
    rows.map(paint).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_is_cut_to_what_is_seen_and_an_empty_one_is_none() {
        let row = 12;
        let all: Vec<u32> = (0..row * 10).map(|i| i as u32 + 1).collect();
        let (pixels, size) = cut(&all, row, [2, 3], [8, 6], 0.).unwrap();
        assert_eq!(size, (8, 6));
        assert_eq!(pixels[0], 0xff00_0000 | (3 * row + 2 + 1) as u32);
        assert_eq!(*pixels.last().unwrap() & 0xffffff, (8 * row + 9 + 1) as u32);
        assert!(cut(&vec![0; row * 10], row, [0, 0], [8, 8], 0.).is_none());
        assert!(cut(&all, row, [0, 0], [0, 8], 0.).is_none());
        // Corners go, and nothing in them is brighter than it is solid.
        let white = vec![0xffffff; 400];
        let (pixels, _) = cut(&white, 20, [0, 0], [20, 20], 8.).unwrap();
        for i in [0, 19, 380, 399] {
            assert_eq!(pixels[i], 0);
        }
        assert_eq!(pixels[210], u32::MAX);
        assert!(pixels.iter().all(|p| p >> 24 >= p & 255));
    }
    #[test]
    fn a_window_behind_another_one_is_not_asked() {
        let r = |l, t, r, b| RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        };
        assert!(hides(&r(0, 0, 100, 100), &r(10, 10, 90, 90)));
        assert!(!hides(&r(0, 0, 100, 100), &r(10, 10, 110, 90)));
    }
}
