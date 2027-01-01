//! Window placement is a local action. Nothing is changed by hover, search
//! or preview. Store only Win32 placement + owner identity, never pixels.
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Left,
    Maximize,
    Right,
    Minimize,
}
use Command::*;
pub const BUTTONS: [Command; 4] = [Left, Maximize, Right, Minimize];
impl Command {
    pub fn label(self) -> &'static str {
        match self {
            Left => "Nửa trái",
            Right => "Nửa phải",
            Maximize => "Phóng to",
            Minimize => "Thu nhỏ",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    pub hwnd: HWND,
    pub(super) pid: u32,
    thread: u32,
}
impl Owner {
    // Synthetic handles are never sent to Win32 by the offscreen exporter.
    pub(super) fn demo(i: usize) -> Self {
        Self {
            hwnd: HWND(-(100 + i as isize)),
            pid: 0,
            thread: 0,
        }
    }
    pub fn inspect(hwnd: HWND) -> Option<Self> {
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if thread == 0
                || pid == 0
                || pid == std::process::id()
                || !IsWindowVisible(hwnd).as_bool()
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
                || GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CHILD.0 != 0
                || hwnd == GetShellWindow()
            {
                return None;
            }
            Some(Self { hwnd, pid, thread })
        }
    }
    pub fn current(self) -> bool {
        Self::inspect(self.hwnd) == Some(self)
    }
}

#[derive(Default)]
pub struct History(Vec<Layout>);

/// So many windows can belong together. A grid is made of six at most.
pub const MOST: usize = 12;
#[derive(Default, Clone)]
pub struct Layout(pub(super) Vec<(Owner, WINDOWPLACEMENT)>);

fn placement(owner: Owner) -> Option<WINDOWPLACEMENT> {
    let mut value = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if owner.current()
        && crate::desktop::allowed(owner.hwnd)
        && unsafe { GetWindowPlacement(owner.hwnd, &mut value) }.is_ok()
    {
        Some(value)
    } else {
        None
    }
}
impl Layout {
    pub(super) fn member(&self, n: usize) -> Option<Owner> {
        self.0.get(n).map(|m| m.0)
    }
    #[cfg(test)]
    pub(super) fn demo(owners: &[Owner]) -> Self {
        let member = |o: &Owner| (*o, WINDOWPLACEMENT::default());
        Self(owners.iter().map(member).collect())
    }
    pub fn capture(windows: &[Owner]) -> Option<Self> {
        if windows.is_empty() || windows.len() > MOST {
            return None;
        }
        windows
            .iter()
            .map(|&o| Some((o, placement(o)?)))
            .collect::<Option<Vec<_>>>()
            .map(Self)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
}
// WINDOWPLACEMENT uses workspace coordinates for normal top-level windows.
// Keep the monitor's signed origin and subtract the taskbar/toolbar inset.
fn half(info: &MONITORINFO, right: bool) -> RECT {
    let m = info.rcMonitor;
    let work = info.rcWork;
    let width = work.right - work.left;
    let mid = m.left + width / 2;
    RECT {
        left: if right { mid } else { m.left },
        right: if right { m.left + width } else { mid },
        top: m.top,
        bottom: m.top + work.bottom - work.top,
    }
}
fn submit(owner: Owner, mut placement: WINDOWPLACEMENT) -> bool {
    placement.flags |= WPF_ASYNCWINDOWPLACEMENT;
    owner.current()
        && crate::desktop::allowed(owner.hwnd)
        && unsafe { SetWindowPlacement(owner.hwnd, &placement).is_ok() }
}
/// Whether it is on the screen, and can be sent away and come back.
pub(super) fn stands(owner: Owner) -> bool {
    owner.current() && unsafe { !IsIconic(owner.hwnd).as_bool() }
}
/// Whether it can have another size.
pub(super) fn bends(owner: Owner) -> bool {
    unsafe { GetWindowLongW(owner.hwnd, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 }
}
/// How much a window is larger than what is seen of it, on each side.
fn rims(h: HWND) -> [i32; 4] {
    let mut all = RECT::default();
    let whole = unsafe { !IsZoomed(h).as_bool() && GetWindowRect(h, &mut all).is_ok() };
    if let Some(r) = super::ghosts::frame(h).filter(|_| whole) {
        return [
            r.left - all.left,
            r.top - all.top,
            all.right - r.right,
            all.bottom - r.bottom,
        ];
    }
    // As long as it fills the screen it does not say. This is what most of them have.
    let rim = 7 * unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) } as i32 / 96;
    [rim, 0, rim, rim]
}
fn around(owner: Owner, to: RECT) -> RECT {
    let [l, t, r, b] = rims(owner.hwnd);
    let mut to = to;
    if !bends(owner)
        && let Some(own) = super::ghosts::frame(owner.hwnd)
    {
        // One that keeps its size lies in the middle of its place.
        let (w, h) = (own.right - own.left, own.bottom - own.top);
        to.left += (to.right - to.left - w) / 2;
        to.top += ((to.bottom - to.top - h) / 2).max(0);
        (to.right, to.bottom) = (to.left + w, to.top + h);
    }
    RECT {
        left: to.left - l,
        top: to.top - t,
        right: to.right + r,
        bottom: to.bottom + b,
    }
}
/// What puts windows exactly there, as they are seen.
pub(super) fn fitted(list: &[(Owner, RECT)]) -> Layout {
    let one = |&(owner, to): &(Owner, RECT)| {
        let mut p = placement(owner)?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let screen = MonitorFromRect(&to, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(screen, &mut info).ok().ok()?;
        }
        // A placement counts from the corner of the work area.
        let dx = info.rcWork.left - info.rcMonitor.left;
        let dy = info.rcWork.top - info.rcMonitor.top;
        let r = around(owner, to);
        p.rcNormalPosition = RECT {
            left: r.left - dx,
            top: r.top - dy,
            right: r.right - dx,
            bottom: r.bottom - dy,
        };
        p.showCmd = SW_SHOWNOACTIVATE.0 as u32;
        p.flags = WINDOWPLACEMENT_FLAGS(0);
        Some((owner, p))
    };
    Layout(list.iter().filter_map(one).collect())
}
/// Moves a window that stands there already, without a step to undo.
pub(super) fn shift(owner: Owner, to: RECT) {
    let r = around(owner, to);
    let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    if owner.current() {
        unsafe {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let _ = SetWindowPos(owner.hwnd, None, r.left, r.top, w, h, how);
        }
    }
}
/// Whether it will go when it is told to. A program that runs as administrator does not
/// listen, and one without that button does not mean to.
pub(super) fn goes(owner: Owner) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};
    let small = unsafe { GetWindowLongW(owner.hwnd, GWL_STYLE) } as u32 & WS_MINIMIZEBOX.0 != 0;
    let ours = || match unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, owner.pid) } {
        Ok(h) => unsafe { CloseHandle(h) }.is_ok(),
        Err(_) => false,
    };
    small && stands(owner) && ours()
}
/// Windows plays its own little film when a window goes. Not under smoke.
pub(super) fn hush(windows: &[HWND], quiet: bool) {
    use windows::Win32::Graphics::Dwm::*;
    let value = BOOL::from(quiet);
    for &h in windows {
        let from = std::ptr::from_ref(&value).cast();
        unsafe {
            let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, from, 4);
        }
    }
}
/// Where a window with this placement is seen on the screen, without its shadow.
/// None for one that would be put away again.
pub(super) fn seen_at(p: &WINDOWPLACEMENT) -> Option<RECT> {
    let show = SHOW_WINDOW_CMD(p.showCmd as i32);
    if [SW_SHOWMINIMIZED, SW_MINIMIZE, SW_SHOWMINNOACTIVE].contains(&show) {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let r = p.rcNormalPosition;
    let dpi = unsafe {
        let screen = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(screen, &mut info).as_bool() {
            return None;
        }
        let (mut x, mut y) = (96, 96);
        use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        let _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        x as i32
    };
    if show == SW_SHOWMAXIMIZED {
        return Some(info.rcWork);
    }
    // A placement counts from the corner of the work area.
    let dx = info.rcWork.left - info.rcMonitor.left;
    let dy = info.rcWork.top - info.rcMonitor.top;
    let rim = 7 * dpi / 96;
    let out = RECT {
        left: r.left + dx + rim,
        top: r.top + dy,
        right: r.right + dx - rim,
        bottom: r.bottom + dy - rim,
    };
    (out.right - out.left > 40 && out.bottom - out.top > 24).then_some(out)
}
/// Puts windows away and keeps where they were, so that nothing is lost. The front
/// one is the last in the list, and will be the last to come back.
pub(super) fn put_away(windows: &[Owner]) -> Layout {
    let mut kept = Layout::default();
    for &owner in windows.iter().rev() {
        if goes(owner)
            && let Some(pos) = placement(owner)
        {
            let mut next = pos;
            next.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
            if submit(owner, next) {
                kept.0.push((owner, pos))
            }
        }
    }
    kept
}
impl Layout {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn show_desktop(&mut self, windows: &[Owner]) {
        if !self.0.is_empty() {
            for (owner, pos) in self.0.drain(..) {
                if owner.current() && unsafe { IsIconic(owner.hwnd).as_bool() } {
                    submit(owner, pos);
                }
            }
            return;
        }
        *self = put_away(windows);
    }
}
impl History {
    /// This is how it was before what comes now.
    pub(super) fn mark(&mut self, was: Layout) {
        if !was.is_empty() {
            self.record(was);
        }
    }
    /// A window was in somebody's hand before the last step. Where it was then counts.
    pub(super) fn amend(&mut self, was: &Layout) {
        let Some(last) = self.0.last_mut() else {
            return;
        };
        for m in &mut last.0 {
            if let Some(old) = was.0.iter().find(|w| w.0 == m.0) {
                m.1 = old.1;
            }
        }
    }
    pub fn available(&self) -> bool {
        !self.0.is_empty()
    }
    fn record(&mut self, step: Layout) {
        if self.0.len() >= 12 {
            self.0.remove(0);
        }
        self.0.push(step);
    }
    pub fn undo(&mut self) -> bool {
        while let Some(mut changes) = self.0.pop() {
            let mut applied = false;
            changes.0.retain(|&(owner, pos)| {
                if !owner.current() {
                    return false;
                }
                if !submit(owner, pos) {
                    return true;
                }
                applied = true;
                false
            });
            if !changes.is_empty() {
                self.0.push(changes);
                return false;
            }
            if applied {
                return true;
            }
        }
        false
    }
    // Only accepted requests enter the undo group. A stale window may
    // disappear at any time, so a partial restore must remain reversible.
    pub fn restore(&mut self, layout: &Layout) -> usize {
        self.follow(layout, false)
    }
    /// `more`: belongs to the step before it, and is undone together with that.
    pub fn follow(&mut self, layout: &Layout, more: bool) -> usize {
        let mut previous = Layout::default();
        for &(owner, next) in &layout.0 {
            if let Some(saved) = placement(owner)
                && submit(owner, next)
            {
                previous.0.push((owner, saved));
            }
        }
        let applied = previous.len();
        match self.0.last_mut().filter(|_| more) {
            Some(last) => last.0.extend(previous.0),
            None if applied > 0 => self.record(previous),
            None => {}
        }
        applied
    }
    pub fn apply(&mut self, owner: Owner, command: Command) -> bool {
        if !owner.current() {
            return false;
        }
        let hwnd = owner.hwnd;
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let mut saved = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(hwnd, &mut saved).is_err() {
                return false;
            }
            let mut next = saved;
            next.flags = WINDOWPLACEMENT_FLAGS(0);
            next.showCmd = match command {
                Left | Right if style & WS_THICKFRAME.0 != 0 => {
                    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut info = MONITORINFO {
                        cbSize: size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if !GetMonitorInfoW(mon, &mut info).as_bool() {
                        return false;
                    }
                    next.rcNormalPosition = half(&info, command == Right);
                    SW_SHOWNOACTIVATE.0 as u32
                }
                Maximize if style & WS_MAXIMIZEBOX.0 != 0 => SW_SHOWMAXIMIZED.0 as u32,
                Minimize if style & WS_MINIMIZEBOX.0 != 0 => SW_SHOWMINNOACTIVE.0 as u32,
                _ => return false,
            };
            if !submit(owner, next) {
                return false;
            }
            self.record(Layout(vec![(owner, saved)]));
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_monitor_and_taskbar_offset_are_in_workspace_coordinates() {
        let monitor = MONITORINFO {
            rcMonitor: RECT {
                left: -1921,
                top: -302,
                right: 0,
                bottom: 780,
            },
            rcWork: RECT {
                left: -1851,
                top: -263,
                right: 0,
                bottom: 780,
            },
            ..Default::default()
        };
        let a = half(&monitor, false);
        let b = half(&monitor, true);
        assert_eq!((a.left, a.top, a.bottom), (-1921, -302, 741));
        assert_eq!(a.right, b.left);
        assert_eq!(b.right, -70);
        assert_eq!((b.right - b.left) - (a.right - a.left), 1);
    }
    #[test]
    #[ignore = "helper process for real_window_placement"]
    fn child_window() {
        use windows::core::{HSTRING, w};
        let Ok(title) = std::env::var("AETHER_PLACEMENT_TEST") else {
            return;
        };
        unsafe {
            let h = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                &HSTRING::from(title),
                WS_OVERLAPPEDWINDOW,
                95,
                113,
                513,
                323,
                None,
                None,
                None,
                None,
            );
            assert_ne!(h.0, 0);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let second = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                &HSTRING::from(format!(
                    "{} sibling",
                    std::env::var("AETHER_PLACEMENT_TEST").unwrap()
                )),
                WS_OVERLAPPEDWINDOW,
                315,
                254,
                427,
                289,
                None,
                None,
                None,
                None,
            );
            assert_ne!(second.0, 0);
            let _ = ShowWindow(second, SW_SHOWNOACTIVATE);
            let mut msg = MSG::default();
            while IsWindow(h).as_bool() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }

    fn placement_for_test(o: Owner) -> RECT {
        placement(o).unwrap().rcNormalPosition
    }
    #[test]
    #[ignore = "creates a visible fixture on an unlocked desktop"]
    fn real_window_placement() {
        use std::{thread::sleep, time::Duration};
        use windows::core::{HSTRING, w};
        let title = format!("Aether placement test {}", std::process::id());
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "shell::arrange::tests::child_window",
            ])
            .env("AETHER_PLACEMENT_TEST", &title)
            .spawn()
            .unwrap();
        let result = std::panic::catch_unwind(|| unsafe {
            let find = || {
                Owner::inspect(FindWindowW(w!("STATIC"), &HSTRING::from(&title)))
                    .filter(|o| o.pid == child.id())
            };
            let owner = (0..200)
                .find_map(|_| {
                    sleep(Duration::from_millis(10));
                    find()
                })
                .expect("private test window");
            let placement = || {
                let mut p = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                GetWindowPlacement(owner.hwnd, &mut p).unwrap();
                p
            };
            let initial = placement();
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            assert!(
                GetMonitorInfoW(
                    MonitorFromWindow(owner.hwnd, MONITOR_DEFAULTTONEAREST),
                    &mut info
                )
                .as_bool()
            );
            let mut journal = History::default();
            let check = |cmd: u32, r: Option<RECT>| {
                for _ in 0..120 {
                    sleep(Duration::from_millis(10));
                    let p = placement();
                    if p.showCmd == cmd && r.is_none_or(|want| want == p.rcNormalPosition) {
                        return;
                    }
                }
                let p = placement();
                panic!(
                    "expected {cmd} {r:?}, got {} {:?}",
                    p.showCmd, p.rcNormalPosition
                );
            };
            for action in [Left, Right, Maximize, Minimize] {
                assert!(journal.apply(owner, action));
                match action {
                    Left | Right => check(1, Some(half(&info, action == Right))),
                    Maximize => check(3, None),
                    Minimize => check(2, None),
                }
                println!("Applied {action:?} to fixture");
            }
            for (cmd, r) in [
                (3, None),
                (1, Some(half(&info, true))),
                (1, Some(half(&info, false))),
                (1, Some(initial.rcNormalPosition)),
            ] {
                assert!(journal.undo());
                check(cmd, r);
            }
            assert!(!journal.available());
            assert!(journal.apply(owner, Minimize));
            check(2, None);
            assert!(journal.apply(owner, Left));
            check(1, Some(half(&info, false)));
            assert!(journal.undo());
            check(2, None);
            assert!(journal.undo());
            check(1, Some(initial.rcNormalPosition));
            println!("Six placements and six reverse steps verified on the fixture HWND.");
            use super::super::{Action, Entry, State};
            let sibling = Owner::inspect(FindWindowW(
                w!("STATIC"),
                &HSTRING::from(format!("{title} sibling")),
            ))
            .filter(|o| o.pid == child.id())
            .unwrap();
            let original = placement_for_test(sibling);
            let mut state = State {
                owners: vec![owner, sibling],
                windows: vec![
                    Entry::new("Tài liệu", "Cửa sổ", Action::Window(owner.hwnd)),
                    Entry::new("Thiết kế", "Cửa sổ", Action::Window(sibling.hwnd)),
                ],
                ..Default::default()
            };
            for (q, o) in [("win: tai lieu", owner), ("win: ke thiet", sibling)] {
                let rows = state.context_results(q);
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].action, Action::Window(o.hwnd));
                state.mark_window(o);
            }
            assert_eq!(state.desks.members.len(), 2);
            let fixture = std::env::temp_dir().join(format!(
                "AetherLayoutTest-{}-{}",
                std::process::id(),
                child.id()
            ));
            state.desks.load(fixture.clone());
            state.desk(1, false);
            assert_eq!(state.desks.count(1), 2);
            state.desk(1, true);
            let path = fixture.join("desk-2-v1.json");
            assert!(!std::fs::read_to_string(&path).unwrap().contains(&title));
            state.desks = Default::default();
            state.desks.load(fixture.clone());
            state.desks.reconnect(&[sibling, owner]);
            assert_eq!(state.desk_title(1, 0), Some("Tài liệu"));
            assert_eq!(state.desk_title(1, 1), Some("Thiết kế"));
            println!("PASS: re-opened persisted slot with reversed enumeration order.");
            // The saved slot survives a restart. The transient checkboxes
            // do not. Reselect before exercising a new tile action.
            assert!(state.desks.members.is_empty());
            state.mark_window(owner);
            state.mark_window(sibling);
            let mut pair = Layout::capture(&state.desks.members).unwrap();
            for (m, second) in pair.0.iter_mut().zip([false, true]) {
                m.1.rcNormalPosition = half(&info, second);
                m.1.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            }
            assert_eq!(state.history.restore(&pair), 2);
            let check_second = |r: RECT| {
                for _ in 0..100 {
                    sleep(Duration::from_millis(10));
                    if placement_for_test(sibling) == r {
                        return;
                    }
                }
                panic!("wrong placement of sibling");
            };
            let left = half(&info, false);
            let right = half(&info, true);
            check(1, Some(left));
            check_second(right);
            assert_eq!(
                state.context_results("ws: 2")[0].action,
                Action::Workspace(1)
            );
            state.desk(1, false);
            check(1, Some(initial.rcNormalPosition));
            check_second(original);
            assert!(state.history.undo());
            check(1, Some(left));
            check_second(right);
            assert!(state.history.undo());
            check(1, Some(initial.rcNormalPosition));
            check_second(original);
            assert!(!state.history.available());
            state.history.apply(owner, Right);
            check(1, Some(right));
            let _ = PostMessageW(sibling.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            for _ in 0..100 {
                if !sibling.current() {
                    break;
                }
                sleep(Duration::from_millis(10));
            }
            assert!(!sibling.current());
            state.desks.reconnect(&[owner]);
            state.desk(1, false);
            check(1, Some(initial.rcNormalPosition));
            assert_eq!(state.toast.unwrap().0, "Khôi phục một phần");
            assert!(state.history.undo());
            check(1, Some(right));
            println!(
                "PASS: filtered selection, save, tile, search, restore, grouped undo and partial restore after close."
            );
            assert!(state.desks.forget(1));
            assert!(!path.exists());
            std::fs::remove_dir(fixture).unwrap();
            let _ = PostMessageW(owner.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        });
        let _ = child.kill();
        let _ = child.wait();
        if let Err(panic) = result {
            std::panic::resume_unwind(panic)
        }
    }
    #[test]
    fn stale_window_and_empty_undo_do_nothing() {
        let mut h = History::default();
        assert!(!h.undo());
        let gone = Owner {
            hwnd: HWND(0),
            pid: 1,
            thread: 1,
        };
        assert!(!h.apply(gone, Left));
        assert!(!h.available());
    }
}
