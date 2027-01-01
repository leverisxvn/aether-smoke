//! The other screens. The smoke of the desktop lies there as well, with the same
//! wind: what leaves one screen comes in on the next one. It is worked out once and
//! drawn once more for each of them. Not turned around, although the pictures would
//! meet then: where smoke meets its mirror image, one sees a face.
//! Nothing else lies there. There is one strip, on the screen of the desktop.
use super::*;
use anyhow::Context;
use std::cell::Cell;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

/// Asks the desktop to look at the other screens again.
pub(super) const SETTLE: u32 = WM_APP + 9;
thread_local! {
    /// The desktop comes to the front on purpose, and takes its screens along.
    static RISE: Cell<bool> = const { Cell::new(false) };
}
/// A press on the desktop gives it the keyboard. It never brings it in front of
/// the windows that lie on it.
pub(super) fn stay(l: LPARAM) {
    if !RISE.get() {
        let place = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
        place.flags |= SWP_NOZORDER;
    }
}
pub(super) fn rise(run: impl FnOnce()) {
    RISE.set(true);
    run();
    RISE.set(false);
}
#[derive(Clone, Copy)]
pub(super) struct Screen {
    pub handle: HMONITOR,
    pub area: RECT,
    pub device: [u16; 32],
    pub main: bool,
}
impl Screen {
    fn at(handle: HMONITOR) -> Option<Self> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        unsafe { GetMonitorInfoW(handle, &mut info.monitorInfo) }
            .as_bool()
            .then_some(Self {
                handle,
                area: info.monitorInfo.rcMonitor,
                device: info.szDevice,
                main: info.monitorInfo.dwFlags & 1 != 0,
            })
    }
    /// A number that stays with the screen when it is plugged in elsewhere. It
    /// says nothing about the screen itself.
    fn mark(&self) -> u32 {
        let mut dev = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // 1: the name of the device itself, not of its driver.
        let known =
            unsafe { EnumDisplayDevicesW(PCWSTR(self.device.as_ptr()), 0, &mut dev, 1).as_bool() }
                && dev.DeviceID[0] != 0;
        let name: &[u16] = if known { &dev.DeviceID } else { &self.device };
        mark(name)
    }
}
impl Screen {
    /// What is written down when it is chosen. The main one may be another one
    /// tomorrow, and the strip goes along then.
    fn choice(&self) -> u32 {
        if self.main { 0 } else { self.mark() }
    }
}
fn mark(name: &[u16]) -> u32 {
    let one = |sum: u32, c: &u16| (sum ^ *c as u32).wrapping_mul(16_777_619);
    let name = name.iter().take_while(|c| **c != 0);
    name.fold(2_166_136_261, one).max(1)
}
/// All of them, from left to right.
pub(super) fn screens() -> Vec<Screen> {
    unsafe extern "system" fn visit(m: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> BOOL {
        let list = unsafe { &mut *(to.0 as *mut Vec<Screen>) };
        list.extend(Screen::at(m));
        TRUE
    }
    let mut list: Vec<Screen> = vec![];
    unsafe {
        let to = LPARAM(std::ptr::from_mut(&mut list) as isize);
        let _ = EnumDisplayMonitors(None, None, Some(visit), to);
    }
    list.sort_by_key(|s| (s.area.left, s.area.top));
    list
}
/// The screen of the strip: the chosen one while it is there, or the main one.
pub(super) fn home(choice: u32) -> Option<Screen> {
    let list = screens();
    let chosen = list.iter().find(|s| choice != 0 && s.mark() == choice);
    chosen.or(list.iter().find(|s| s.main)).copied()
}
/// Height above the floor, in layout units, where the air goes around the strip.
/// Without a strip one would wonder what it goes around.
const WAKE: f32 = 74.;
/// Takes the pixels of another screen to the ones of the desktop: a factor, and a
/// shift for each direction. All of the screen lies inside the picture, and the
/// cold smoke lies on its floor.
fn map([w, h]: [i32; 2], other: [i32; 2], scale: f32) -> [f32; 3] {
    let [w, h, ow, oh] = [w, h, other[0], other[1]].map(|v| v as f32);
    let h = h - WAKE * scale;
    let k = (w / ow).min(h / oh);
    [k, (w - k * ow) * 0.5, h - k * oh]
}
/// What another screen shows, for a preview.
pub(super) fn sample(s: &Scene, size: [i32; 2]) -> Result<Vec<u32>> {
    let studio = s.studio.as_ref().context("no renderer")?;
    studio.echo(size, map([s.width, s.height], size, s.scale))
}
pub(super) struct Room {
    window: HWND,
    area: RECT,
    map: [f32; 3],
    /// Drawn by the renderer. The still picture needs a window with a memory.
    glass: bool,
    covered: bool,
    /// How many looks in a row have found nothing of it.
    away: u8,
}
impl Drop for Room {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
impl Room {
    fn size(&self) -> [i32; 2] {
        let r = self.area;
        [r.right - r.left, r.bottom - r.top]
    }
    pub fn is(&self, h: HWND) -> bool {
        self.window == h
    }
    /// Windows leave some of it open.
    pub fn shows(&self) -> bool {
        self.glass && !self.covered
    }
    pub fn twin(&self) -> (HWND, [i32; 2], [f32; 3]) {
        (self.window, self.size(), self.map)
    }
    /// The place on the desktop that is seen there, from 0 to 1.
    fn place(&self, l: LPARAM, [w, h]: [i32; 2]) -> [f32; 2] {
        let [k, left, top] = self.map;
        let (x, y) = (l.0 as i16 as f32, (l.0 >> 16) as i16 as f32);
        [(k * x + left) / w as f32, (k * y + top) / h as f32]
    }
    fn open(area: RECT, map: [f32; 3], glass: bool, desk: HWND) -> Result<Self> {
        unsafe {
            let class = w!("AetherRoom");
            let module = GetModuleHandleW(None)?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: module.into(),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            let window = CreateWindowExW(
                if glass {
                    WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP
                } else {
                    WS_EX_TOOLWINDOW
                },
                class,
                w!("Aether Room"),
                WS_POPUP,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                None,
                None,
                module,
                None,
            );
            ensure!(window.0 != 0, "Aether room");
            let this = Self {
                window,
                area,
                map,
                glass,
                covered: false,
                away: 0,
            };
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            // Right below the desktop: what lies on that lies on this as well.
            rise(|| {
                let _ = SetWindowPos(window, desk, 0, 0, 0, 0, keep);
            });
            Ok(this)
        }
    }
}
/// Whether any of it can be seen between the windows.
fn seen(window: HWND, area: RECT) -> bool {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    // Corners as well: that is where windows leave a gap.
    let spot = |i: i32, n: i32, long: i32| match i {
        0 => 2,
        _ if i == n => long - 3,
        _ => long * i / n,
    };
    (0..35).any(|i| unsafe {
        let at = POINT {
            x: area.left + spot(i % 7, 6, w),
            y: area.top + spot(i / 7, 4, h),
        };
        GetAncestor(WindowFromPoint(at), GA_ROOT) == window
    })
}
/// Asks for a look at once, because windows have changed.
pub(super) const STIR: u32 = WM_APP + 10;
/// Tells the desktop when windows come, go and move, which Windows says to everyone
/// who asks. Nothing of Aether is in those programs for that.
pub(super) struct Watch([HWINEVENTHOOK; 3]);
impl Watch {
    pub fn start() -> Self {
        unsafe extern "system" fn heard(
            _: HWINEVENTHOOK,
            event: u32,
            window: HWND,
            _: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            unsafe {
                let desk = FindWindowW(w!("AetherDesktop"), None);
                let _ = PostMessageW(desk, STIR, WPARAM(event as usize), LPARAM(window.0));
            }
        }
        let what = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        ];
        Self(what.map(|(from, to)| unsafe {
            SetWinEventHook(from, to, None, Some(heard), 0, 0, WINEVENT_OUTOFCONTEXT)
        }))
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        for hook in self.0 {
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
}
/// A window has done something. One that starts to move or to shrink shows what lies
/// behind it right away, so that has to be there by then.
pub(super) fn stir(event: u32, window: HWND) {
    let ahead = matches!(
        event,
        EVENT_SYSTEM_MOVESIZESTART | EVENT_SYSTEM_MINIMIZESTART
    );
    CURRENT.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        (s.toured, s.nodded) = (None, None);
        match event {
            EVENT_SYSTEM_MOVESIZESTART if !s.reduced => s.towed = Some(window),
            EVENT_SYSTEM_MOVESIZEEND => {
                (s.towed, s.towed_at) = (None, None);
                if let Some(g) = &mut s.gpu {
                    g.tow(None);
                }
            }
            _ => {}
        }
        if !ahead {
            return;
        }
        let Some(g) = &mut s.gpu else { return };
        if s.hidden > 0 {
            s.hidden = 0;
            g.cover(s.window, false);
        }
        for r in s.rooms.iter_mut().filter(|r| r.covered) {
            (r.covered, r.away) = (false, 0);
            g.cover(r.window, false);
        }
        let now = Instant::now();
        (s.toured, s.next_vapor) = (Some(now + Duration::from_millis(700)), Some(now));
    });
    if !ahead {
        look();
    }
}
/// After so many looks, about four seconds, the picture is given back.
const PATIENCE: u8 = 6;
/// Opens, moves and closes rooms until there is one on every other screen. Talks
/// to windows of this thread, so nothing may be borrowed here.
pub(super) fn settle(desk: HWND) {
    let now = CURRENT.with_borrow(|s| {
        let s = s.as_ref()?;
        let on = s.parent.is_some() && s.profile.rooms;
        Some((on, s.gpu.is_some() && !s.asleep(), s.taskbar, s.scale))
    });
    let Some((on, glass, taskbar, scale)) = now else {
        return;
    };
    let mut base = RECT::default();
    if unsafe { GetWindowRect(desk, &mut base) }.is_err() {
        return;
    }
    let all = screens();
    if let Some(s) = all.iter().find(|s| s.area == base) {
        crate::system::stand_on(s.handle, s.device);
    }
    let known: Vec<_> = all.iter().map(|s| (s.area == base, s.choice())).collect();
    let mut list: Vec<RECT> = all.iter().map(|s| s.area).collect();
    list.retain(|r| on && *r != base);
    let take = |s: &mut Scene| std::mem::take(&mut s.rooms);
    let old = CURRENT.with_borrow_mut(|s| s.as_mut().map(take).unwrap_or_default());
    let (mut rooms, gone): (Vec<_>, Vec<_>) = old
        .into_iter()
        .partition(|r| r.glass == glass && list.contains(&r.area));
    for area in list {
        let size = |r: RECT| [r.right - r.left, r.bottom - r.top];
        let map = map(size(base), size(area), scale);
        match rooms.iter_mut().find(|r| r.area == area) {
            Some(room) => room.map = map,
            None => rooms.extend(Room::open(area, map, glass, desk)),
        }
    }
    if let Some(taskbar) = taskbar {
        // They come back by themselves when a screen is plugged in.
        taskbar.aside(!on);
    }
    CURRENT.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        if let Some(g) = &mut s.gpu {
            g.twins(rooms.iter().filter(|r| r.glass).map(Room::twin));
            s.next_vapor = Some(Instant::now());
        }
        s.rooms = rooms;
        s.screens = known;
        s.repaint_rooms();
    });
    // New ones lie over the old ones, which go when there is something to see. The
    // renderer has let go of them by now.
    let read = |s: &Scene| s.rooms.iter().map(|r| r.window).collect::<Vec<_>>();
    for window in CURRENT.with_borrow(|s| s.as_ref().map(read).unwrap_or_default()) {
        unsafe {
            let _ = UpdateWindow(window);
        }
    }
    drop(gone);
}
/// Looks now and then whether windows hide them, which then cost nothing.
pub(super) fn look() {
    let due = CURRENT.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        let now = Instant::now();
        if s.gpu.is_none() || s.toured.is_some_and(|t| now < t) {
            return None;
        }
        s.toured = Some(now + Duration::from_millis(700));
        // Kept apart from the scene, because Windows asks the windows themselves.
        Some((std::mem::take(&mut s.rooms), s.window, s.hidden))
    });
    let Some((mut rooms, desk, before)) = due else {
        return;
    };
    let (mut changed, mut old) = (vec![], vec![]);
    let mut note = |window, away: &mut u8, seen: bool| {
        let was = std::mem::replace(away, if seen { 0 } else { away.saturating_add(1) });
        if (was == 0) != seen {
            changed.push((window, !seen));
        }
        if *away == PATIENCE {
            old.push(window);
        }
    };
    for r in &mut rooms {
        let seen = seen(r.window, r.area);
        note(r.window, &mut r.away, seen);
        r.covered = !seen;
    }
    let (mut area, mut hidden) = (RECT::default(), before);
    // While it is unknown it counts as seen.
    let known = unsafe { GetWindowRect(desk, &mut area) }.is_ok();
    note(desk, &mut hidden, !known || seen(desk, area));
    CURRENT.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        (s.rooms, s.hidden) = (rooms, hidden);
        if let Some(g) = &mut s.gpu {
            for (window, covered) in changed {
                g.cover(window, covered);
                s.next_vapor = Some(Instant::now());
            }
            for window in old {
                g.retire(window);
            }
        }
    });
}
/// Brings the desktop in front of all windows, on every screen.
pub(super) fn reveal(desk: HWND) {
    let read = |s: &Scene| s.rooms.iter().map(|r| r.window).collect::<Vec<_>>();
    let rooms = CURRENT.with_borrow(|s| s.as_ref().map(read).unwrap_or_default());
    rise(|| unsafe {
        let _ = SetForegroundWindow(desk);
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(desk, HWND_TOP, 0, 0, 0, 0, keep);
        for room in rooms {
            let _ = SetWindowPos(room, desk, 0, 0, 0, 0, keep);
        }
    });
}
/// Where a window is, without the shadow that Windows counts as a part of it. This
/// asks the compositor and not the program, so nobody has to answer.
fn frame(window: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let size = size_of::<RECT>() as u32;
    let to = std::ptr::from_mut(&mut r).cast();
    unsafe {
        DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, to, size).ok()?;
        (!IsIconic(window).as_bool()).then_some(r)
    }
}
impl Scene {
    /// The window in somebody's hand pushes the smoke. On another screen it does so at
    /// the place that is seen there.
    pub(super) fn follow_window(&mut self, now: Instant) {
        let Some(window) = self.towed else { return };
        let mut desk = RECT::default();
        let known = unsafe { GetWindowRect(self.window, &mut desk) }.is_ok();
        let place = frame(window).filter(|_| known);
        if place.is_none() {
            self.towed = None;
        }
        if place != self.towed_at.map(|t| t.0) {
            self.towed_at = place.map(|r| (r, now));
        }
        // Held without being moved the smoke may rest.
        let still = self
            .towed_at
            .is_none_or(|t| now - t.1 > Duration::from_secs(3));
        let area = place.filter(|_| !still).map(|r| {
            let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            let over = |a: &RECT| a.left <= x && x < a.right && a.top <= y && y < a.bottom;
            let row = |a: &RECT| {
                [
                    r.left - a.left,
                    r.top - a.top,
                    r.right - a.left,
                    r.bottom - a.top,
                ]
            };
            match self.rooms.iter().find(|room| over(&room.area)) {
                Some(room) if !over(&desk) => {
                    let [k, left, top] = room.map;
                    let [a, b, c, d] = row(&room.area).map(|v| v as f32 * k);
                    [a + left, b + top, c + left, d + top]
                }
                _ => row(&desk).map(|v| v as f32),
            }
        });
        if let Some(g) = &mut self.gpu {
            g.tow(area);
        }
    }
    pub(super) fn repaint_rooms(&self) {
        for r in self.rooms.iter().filter(|r| !r.glass) {
            unsafe {
                let _ = InvalidateRect(r.window, None, false);
            }
        }
    }
    /// The still picture as this screen shows it.
    fn paint_room(&self, dc: HDC, h: HWND) {
        let Some(r) = self.rooms.iter().find(|r| r.window == h && !r.glass) else {
            return;
        };
        let [w, h] = r.size();
        if self.asleep() {
            let all = RECT {
                right: w,
                bottom: h,
                ..Default::default()
            };
            unsafe { FillRect(dc, &all, HBRUSH(GetStockObject(BLACK_BRUSH).0)) };
            return;
        }
        let [k, left, top] = r.map;
        let cut = [left, top, k * w as f32, k * h as f32];
        self.still(dc, [0, 0, w, h], cut.map(|v| v.round() as i32));
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // A window that is just being made or closed speaks while the scene is lent.
    let with = |run: &mut dyn FnMut(&mut Scene, [f32; 2])| {
        CURRENT.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut()
                && let Some(s) = slot.as_mut()
                && let Some(r) = s.rooms.iter().find(|r| r.window == h)
            {
                let at = r.place(l, [s.width, s.height]);
                run(s, at);
            }
        })
    };
    unsafe {
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_WINDOWPOSCHANGING => stay(l),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                with(&mut |s, _| s.paint_room(dc, h));
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut track);
                with(&mut |s, at| s.touch(at, true));
                return LRESULT(0);
            }
            0x02a3 => with(&mut |s, _| {
                if let Some(g) = &mut s.gpu {
                    g.leave()
                }
            }),
            WM_LBUTTONDOWN => with(&mut |s, at| s.press(at)),
            WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => with(&mut |s, _| {
                let _ = PostMessageW(s.window, m, w, l);
            }),
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_screen_is_full_of_smoke_and_has_the_same_floor() {
        let desk = [1920, 1080];
        for size in [
            [1920, 1080],
            [1920, 1200],
            [2560, 1440],
            [1280, 1024],
            [3840, 1080],
            [1080, 1920],
        ] {
            let [k, left, top] = map(desk, size, 1.);
            let [right, bottom] = [k * size[0] as f32 + left, k * size[1] as f32 + top];
            assert!(left > -0.01 && top > -0.01, "{size:?}");
            assert!(
                right < 1920.01 && (bottom + WAKE - 1080.).abs() < 0.01,
                "{size:?}"
            );
            // One of the two directions is used up.
            assert!(left < 0.01 || top < 0.01, "{size:?}");
        }
    }
    #[test]
    fn a_screen_keeps_its_number() {
        let wide = |s: &str| s.encode_utf16().chain([0, 7, 7]).collect::<Vec<_>>();
        assert_eq!(
            mark(&wide("A")),
            mark(&"A".encode_utf16().collect::<Vec<_>>())
        );
        assert_ne!(mark(&wide("A")), mark(&wide("B")));
        assert_ne!(mark(&[0]), 0);
    }
}
