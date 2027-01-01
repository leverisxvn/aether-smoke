//! Who decides how windows share a screen: the hand. A window that is dragged onto the
//! strip brings up cold smoke with places in it. Along the strip the hand chooses how
//! many there are, above it which one is meant. Let go, and every window is in its
//! place before the smoke is gone. After that a gap between two of them can be pulled.
//! Nothing of this happens inside other programs, they are only told where to be.
use super::*;
use arrange::{Layout, Owner};
use plans::{Field, Habits, Plan};
use std::sync::mpsc::{Receiver, channel};
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;

/// A window of some program was taken in a hand, or let go of.
pub(super) const GRIP: u32 = WM_APP + 46;
/// So long the hand has to stay on the strip, or it was only on its way.
const DWELL: Duration = Duration::from_millis(140);
/// How often a hand that holds something is looked for, and one that chooses.
const IDLE: Duration = Duration::from_millis(24);
const BUSY: Duration = Duration::from_millis(8);
/// A move that Windows knows nothing of any more is over after that.
const LOST: Duration = Duration::from_millis(700);
/// Programs need that long to draw themselves in another size.
const SETTLE: Duration = Duration::from_millis(110);
/// The places melt one after the other.
const PACE: Duration = Duration::from_millis(45);
/// Nobody waits longer than that for a program that does not answer.
const LATE: Duration = Duration::from_millis(600);
/// So long the strip offers to take it back.
const REGRET: Duration = Duration::from_secs(9);
/// Without a hand the places are shown for that long before anything moves.
const SHOWN: Duration = Duration::from_millis(520);

/// Windows that lie next to each other, each in a cell of the plan.
struct Set {
    plan: Plan,
    crew: Vec<Option<Owner>>,
}
impl Set {
    fn cell(&self, o: Owner) -> Option<usize> {
        self.crew.iter().position(|c| *c == Some(o))
    }
    /// Nobody has moved them since.
    fn holds(&self) -> bool {
        let cells = self.plan.cells();
        let same = |(c, r): (&Option<Owner>, &RECT)| {
            c.is_none_or(|o| ghosts::frame(o.hwnd).is_some_and(|f| close(&f, r)))
        };
        self.crew.iter().zip(&cells).all(same)
    }
}
struct Drag {
    owner: Owner,
    /// How it was before.
    was: Layout,
    from: Option<RECT>,
    touched: Option<Instant>,
    /// When Windows was last seen moving it.
    seen: Instant,
    /// Its cell, when it lies in one.
    cell: Option<usize>,
    pulled: bool,
    /// Escape gives everything back.
    over: bool,
}
/// The choice, while it is made.
struct Stage {
    screen: Screen,
    plans: Vec<Plan>,
    at: usize,
    /// All windows that could take part, the one in the hand first, then as they lie.
    crew: Vec<Owner>,
    rects: Vec<RECT>,
    faces: Vec<Option<ghosts::Face>>,
    held: bool,
    /// The cell under the hand. None: it is still on the strip.
    pick: Option<usize>,
    seats: Vec<usize>,
    /// What the window in the hand shows. It is asked for ahead.
    look: Option<Receiver<ghosts::Face>>,
    smoky: bool,
    /// When it happens by itself, because no hand holds anything.
    go: Option<Instant>,
}
/// Everybody has been told. The smoke goes where a window has come.
struct Landing {
    set: Set,
    order: Vec<usize>,
    since: Instant,
    tries: u8,
    smoky: bool,
}
#[derive(Default)]
pub(super) struct Shaping {
    habits: Habits,
    file: Option<std::path::PathBuf>,
    drag: Option<Drag>,
    stage: Option<Stage>,
    landing: Option<Landing>,
    set: Option<Set>,
    due: Option<Instant>,
    /// Until then it can be taken back on the strip.
    fresh: Option<Instant>,
}
impl Shaping {
    pub fn load(&mut self, file: std::path::PathBuf) {
        self.habits = Habits::load(&file);
        self.file = Some(file);
    }
    pub fn due(&self) -> Option<Instant> {
        self.due
    }
    /// Something has just been arranged, by the hand or by a pull on a gap.
    pub fn fresh(&self, now: Instant) -> bool {
        self.fresh.is_some_and(|t| now < t)
    }
    /// Which plans this many windows can have on the screen of `near`.
    pub fn open(&self, windows: usize, near: HWND) -> Vec<usize> {
        let Some(screen) = Screen::of(near) else {
            return vec![];
        };
        let all = Plan::choices(windows.min(plans::MOST), screen.field, &self.habits);
        all.iter().map(Plan::form).collect()
    }
    fn keep(&mut self, plan: &Plan) {
        if let Some(file) = &self.file {
            let _ = self.habits.keep(plan, file);
        }
    }
}
#[derive(Clone, Copy)]
struct Screen {
    whole: RECT,
    field: Field,
    /// Where the hand counts as being on the strip.
    zone: i32,
}
impl Screen {
    fn at(p: POINT) -> Option<Self> {
        Self::new(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) })
    }
    fn of(h: HWND) -> Option<Self> {
        Self::new(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY) })
    }
    fn new(monitor: HMONITOR) -> Option<Self> {
        use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut x, mut y) = (96, 96);
        unsafe {
            GetMonitorInfoW(monitor, &mut info).ok().ok()?;
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        }
        let scale = x as f32 / 96.;
        let strip = info.rcMonitor.bottom - info.rcWork.bottom;
        let deep = strip.clamp((40. * scale) as i32, (96. * scale) as i32);
        Some(Self {
            whole: info.rcMonitor,
            field: Field {
                area: info.rcWork,
                scale,
            },
            zone: info.rcMonitor.bottom - deep,
        })
    }
    fn has(&self, p: POINT) -> bool {
        let r = &self.whole;
        r.left <= p.x && p.x < r.right && r.top <= p.y && p.y < r.bottom
    }
    fn on_strip(&self, p: POINT) -> bool {
        self.has(p) && p.y >= self.zone
    }
}
fn close(a: &RECT, b: &RECT) -> bool {
    let d = [
        a.left - b.left,
        a.top - b.top,
        a.right - b.right,
        a.bottom - b.bottom,
    ];
    d.iter().all(|v| v.abs() <= 3)
}
/// A window that goes somewhere takes two opposite sides along. One that is pulled to
/// another size leaves one of them where it is.
fn travels(from: &RECT, now: &RECT) -> bool {
    let both = |a: i32, b: i32| a.signum() == b.signum() && a.abs() >= 4 && b.abs() >= 4;
    both(now.left - from.left, now.right - from.right)
        || both(now.top - from.top, now.bottom - from.bottom)
}
/// Where the hand is. In a test it is the title of the window, or the mouse of whoever
/// sits there would take part.
fn hand(owner: Owner) -> Option<POINT> {
    if std::env::var_os("AETHER_REPLAY_POINTER").is_some() {
        let r = ghosts::frame(owner.hwnd)?;
        return Some(POINT {
            x: (r.left + r.right) / 2,
            y: r.top + 12,
        });
    }
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.is_ok().then_some(p)
}
/// Whether Windows still moves it for somebody. Its last word can get lost, and then
/// the smoke would lie over the screen for good.
fn moving(owner: Owner) -> bool {
    if std::env::var_os("AETHER_REPLAY_POINTER").is_some() {
        return true;
    }
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let thread = GetWindowThreadProcessId(owner.hwnd, None);
        GetGUIThreadInfo(thread, &mut info).is_ok() && info.flags.contains(GUI_INMOVESIZE)
    }
}
fn escapes() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}
impl Stage {
    fn plan(&self) -> &Plan {
        &self.plans[self.at]
    }
    /// Who goes where, from what is known now.
    fn seat(&mut self) {
        let cells = self.plan().cells();
        let held = self.held.then(|| (0, self.pick.unwrap_or(0)));
        self.seats = plans::seat(&cells, &self.rects, held);
    }
    fn chosen(&self) -> Option<usize> {
        self.held.then(|| self.pick.unwrap_or(0))
    }
    /// Follows the hand. True when something else is meant now.
    fn follow(&mut self, p: POINT) -> bool {
        let before = (self.at, self.pick);
        if self.screen.on_strip(p) {
            let area = &self.screen.whole;
            self.at = plans::stop(p.x, area, self.plans.len(), Some(self.at));
            self.pick = None;
        } else {
            self.pick = Some(self.plan().under(p));
        }
        let changed = before != (self.at, self.pick);
        if changed {
            self.seat();
        }
        changed
    }
    /// Brings the smoke up to date.
    fn show(&mut self, p: POINT, below: Option<HWND>) {
        let cells = self.plan().cells().into_iter();
        let cells = cells.zip(&self.seats);
        let list = cells.map(|(r, w)| (r, self.faces.get(*w).cloned().flatten()));
        let floor = self.screen.field.area.bottom;
        let floor = floor.min(self.screen.whole.bottom - 1);
        self.smoky = surface::shroud(self.screen.whole, floor, list.collect(), p, below);
        surface::point(p, self.chosen());
    }
    fn places(&self) -> Vec<(Owner, RECT)> {
        let cells = self.plan().cells().into_iter().zip(&self.seats);
        let one = |(r, w): (RECT, &usize)| Some((*self.crew.get(*w)?, r));
        cells.filter_map(one).collect()
    }
}
impl State {
    /// A window was taken in a hand, or let go of.
    pub(super) fn grip(&mut self, event: u32, window: HWND, now: Instant) {
        if event == EVENT_SYSTEM_MOVESIZEEND {
            let mine = |d: &Drag| d.owner.hwnd == window;
            if self.shaping.drag.as_ref().is_some_and(mine) {
                self.let_go(now);
            }
            return;
        }
        self.leave();
        let Some(owner) = Owner::inspect(window).filter(|o| arrange::goes(*o)) else {
            return;
        };
        let Some(was) = Layout::capture(&[owner]).filter(|_| !self.plays(&owner)) else {
            return;
        };
        let s = &mut self.shaping;
        if s.set.as_ref().is_some_and(|set| !set.holds()) {
            s.set = None;
        }
        s.drag = Some(Drag {
            owner,
            was,
            from: ghosts::frame(window),
            touched: None,
            seen: now,
            cell: s.set.as_ref().and_then(|set| set.cell(owner)),
            pulled: false,
            over: false,
        });
        s.due = Some(now);
    }
    /// The hand is empty again.
    fn let_go(&mut self, now: Instant) {
        let Some(d) = self.shaping.drag.take() else {
            return;
        };
        let frame = ghosts::frame(d.owner.hwnd);
        if let Some(mut stage) = self.shaping.stage.take() {
            let p = hand(d.owner).filter(|p| stage.screen.has(*p));
            // Windows puts it back to where it came from after Escape.
            let back = frame == d.from || d.over || escapes();
            match p {
                Some(p) if !back && d.owner.current() => {
                    if stage.follow(p) {
                        stage.show(p, Some(d.owner.hwnd));
                    }
                    self.settle(stage, Some(&d), now);
                }
                _ => surface::landed(None),
            }
            return;
        }
        let s = &mut self.shaping;
        let Some(cell) = d.cell else { return };
        if !d.pulled {
            // It has left the others.
            if let Some(set) = s.set.as_mut().filter(|_| frame != d.from) {
                set.crew[cell] = None;
            }
            return;
        }
        if let Some(set) = s.set.take() {
            s.keep(&set.plan);
            arrange::shift(d.owner, set.plan.cells()[cell]);
            self.shaping.landing = Some(Landing {
                order: vec![],
                set,
                since: now,
                tries: 0,
                smoky: false,
            });
            self.shaping.due = Some(now + SETTLE);
        }
    }
    /// What was about to happen does not.
    pub(super) fn leave(&mut self) {
        let s = &mut self.shaping;
        if s.stage.take().is_some() || s.landing.take().is_some_and(|l| l.smoky) {
            surface::landed(None);
        }
        s.drag = None;
        s.due = None;
    }
    /// One look at what is going on.
    pub(super) fn shape(&mut self, now: Instant) {
        if self.shaping.due.is_none_or(|t| now < t) {
            return;
        }
        self.shaping.due = None;
        if self.shaping.landing.is_some() {
            self.shaping.due = self.land(now);
        } else if let Some(d) = self.shaping.drag.take() {
            self.carry(d, now);
        } else if let Some(stage) = self.shaping.stage.take() {
            match stage.go {
                Some(t) if now < t => {
                    (self.shaping.stage, self.shaping.due) = (Some(stage), Some(t))
                }
                _ => self.settle(stage, None, now),
            }
        }
    }
    /// Something is in the hand.
    fn carry(&mut self, mut d: Drag, now: Instant) {
        let (Some(p), Some(frame)) = (hand(d.owner), ghosts::frame(d.owner.hwnd)) else {
            return self.leave();
        };
        if moving(d.owner) {
            d.seen = now;
        } else if now - d.seen > LOST {
            return self.leave();
        }
        let mut wait = IDLE;
        // Down to a screen that stands below this one: it was only on its way.
        if self.shaping.stage.take_if(|s| !s.screen.has(p)).is_some() {
            surface::landed(None);
            d.touched = None;
        }
        if let Some(stage) = &mut self.shaping.stage {
            d.over |= escapes();
            if stage.follow(p) {
                stage.show(p, Some(d.owner.hwnd));
            }
            surface::point(p, stage.chosen());
            wait = BUSY;
        } else if d.from.is_some_and(|f| travels(&f, &frame)) {
            let screen = Screen::at(p).filter(|s| s.on_strip(p));
            let since = screen.and(d.touched.or(Some(now)));
            d.touched = since;
            if let Some(screen) = screen
                && since.is_some_and(|t| now - t >= DWELL)
            {
                self.begin(screen, Some((&d, p)), None, None, now);
            }
        } else if let Some(cell) = d.cell {
            wait = BUSY * 2;
            self.stretch(&mut d, cell, frame);
        }
        self.shaping.drag = Some(d);
        self.shaping.due = Some(now + wait);
    }
    /// The side of a window is pulled, and the ones next to it make room or take it.
    fn stretch(&mut self, d: &mut Drag, cell: usize, frame: RECT) {
        let Some(set) = &mut self.shaping.set else {
            return;
        };
        let old = set.plan.cells();
        if close(&old[cell], &frame) || !set.plan.pull(cell, frame) {
            return;
        }
        if !std::mem::replace(&mut d.pulled, true) {
            let others: Vec<_> = set.crew.iter().flatten().copied().collect();
            let others: Vec<_> = others.into_iter().filter(|o| *o != d.owner).collect();
            let mut all = Layout::capture(&others).unwrap_or_default();
            all.0.extend(d.was.0.iter().copied());
            self.history.mark(all);
            self.shaping.fresh = Some(Instant::now() + REGRET);
        }
        for (i, (now, was)) in set.plan.cells().into_iter().zip(old).enumerate() {
            if let Some(o) = set.crew[i].filter(|_| i != cell && now != was) {
                arrange::shift(o, now);
            }
        }
    }
    /// The choice begins. `only`: these windows and no others. `form`: this plan.
    fn begin(
        &mut self,
        screen: Screen,
        held: Option<(&Drag, POINT)>,
        only: Option<Vec<Owner>>,
        form: Option<usize>,
        now: Instant,
    ) -> bool {
        self.refresh_windows();
        let first = held.map(|h| h.0.owner);
        let here = |o: &Owner| {
            let r = ghosts::frame(o.hwnd)?;
            let mid = POINT {
                x: (r.left + r.right) / 2,
                y: (r.top + r.bottom) / 2,
            };
            Some((mid, r))
        };
        let mut crew: Vec<_> = first.into_iter().collect();
        for &o in only.as_ref().unwrap_or(&self.owners) {
            let there = || here(&o).is_some_and(|h| only.is_some() || screen.has(h.0));
            let able = arrange::bends(o) && arrange::goes(o) && !self.plays(&o);
            if first != Some(o) && able && crate::desktop::allowed(o.hwnd) && there() {
                crew.push(o);
            }
        }
        let mut plans = Plan::choices(crew.len(), screen.field, &self.shaping.habits);
        plans.retain(|p| form.is_none_or(|f| p.form() == f));
        if plans.is_empty() {
            return false;
        }
        crew.truncate(plans::MOST);
        let rects = crew
            .iter()
            .map(|o| here(o).map_or(screen.field.area, |h| h.1));
        let icon = |o: &Owner| portals::task_icon(*o).and_then(|i| i.face(64));
        let p = held.map_or(
            POINT {
                x: (screen.whole.left + screen.whole.right) / 2,
                y: screen.whole.bottom,
            },
            |h| h.1,
        );
        let mut stage = Stage {
            at: plans::stop(p.x, &screen.whole, plans.len(), None),
            screen,
            plans,
            rects: rects.collect(),
            faces: crew.iter().map(icon).collect(),
            crew,
            held: held.is_some(),
            pick: None,
            seats: vec![],
            look: None,
            smoky: false,
            go: None,
        };
        stage.seat();
        stage.show(p, first.map(|o| o.hwnd));
        if let Some(o) = first.filter(|_| stage.smoky && !self.share) {
            let (send, look) = channel();
            stage.look = Some(look);
            let work = move || {
                if let Some(r) = ghosts::frame(o.hwnd).filter(|_| ghosts::willing(o.hwnd))
                    && let Some(face) = ghosts::face(o.hwnd, r)
                {
                    let _ = send.send(face);
                }
            };
            let _ = std::thread::Builder::new().name("Ghost".into()).spawn(work);
        }
        if held.is_none() {
            stage.go = Some(if stage.smoky { now + SHOWN } else { now });
        }
        (self.shaping.stage, self.shaping.due) = (Some(stage), Some(now));
        true
    }
    /// The windows are told where to be, under the smoke.
    fn settle(&mut self, mut stage: Stage, held: Option<&Drag>, now: Instant) {
        let places = stage.places();
        let chosen = stage.chosen().unwrap_or(0);
        let cells = stage.plan().cells();
        if stage.smoky {
            let ghost = held.and_then(|d| {
                let face = stage.look.take().and_then(|l| l.try_recv().ok());
                Some((ghosts::frame(d.owner.hwnd)?, face))
            });
            stage.smoky = surface::take_in(ghost, cells[chosen]);
        }
        let windows: Vec<_> = places.iter().map(|p| p.0).collect();
        self.desks.hush(windows.iter().map(|o| o.hwnd).collect());
        let done = self.history.restore(&arrange::fitted(&places));
        if done == 0 {
            surface::landed(None);
            self.notice("Không thể sắp xếp");
            return;
        }
        if let Some(d) = held {
            self.history.amend(&d.was);
        }
        // Near the hand first.
        let mid = |r: &RECT| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let (x, y) = mid(&cells[chosen]);
        let mut order: Vec<_> = (0..cells.len()).collect();
        order.sort_by_key(|i| {
            let (a, b) = mid(&cells[*i]);
            (a - x).abs() + (b - y).abs()
        });
        let crew = cells.iter().map(|c| {
            let who = places.iter().find(|p| p.1 == *c);
            who.map(|p| p.0)
        });
        let set = Set {
            crew: crew.collect(),
            plan: stage.plan().clone(),
        };
        self.shaping.set = None;
        self.shaping.landing = Some(Landing {
            set,
            order,
            since: now,
            tries: 0,
            smoky: stage.smoky,
        });
        self.shaping.due = Some(now + SETTLE);
        self.shaping.fresh = Some(now + REGRET);
        if done < windows.len() {
            self.notice("Đã xếp một phần");
        }
    }
    /// Taken back, from the strip.
    pub(super) fn regret(&mut self) {
        self.leave();
        self.shaping.fresh = None;
        self.shaping.set = None;
        if !self.history.undo() {
            self.notice("Chưa có gì để hoàn tác");
        }
    }
    /// Windows arrive. One that cannot be that small gets its room from the others. Says
    /// when to look again.
    fn land(&mut self, now: Instant) -> Option<Instant> {
        let mut l = self.shaping.landing.take()?;
        let cells = l.set.plan.cells();
        let seen = l.set.crew.iter().map(|c| ghosts::frame(c.as_ref()?.hwnd));
        let seen: Vec<_> = seen.collect();
        let there = |i: usize| match (l.set.crew[i], seen[i]) {
            (Some(o), Some(r)) => close(&r, &cells[i]) || !arrange::bends(o),
            _ => true,
        };
        let late = now - l.since >= LATE;
        if l.tries < 3 && !(0..cells.len()).all(there) {
            l.tries += 1;
            let needs = seen
                .iter()
                .zip(&cells)
                .enumerate()
                .filter_map(|(i, (r, c))| {
                    let r = r.filter(|_| l.tries > 1)?;
                    let size = [r.right - r.left, r.bottom - r.top];
                    let more = size[0] > c.right - c.left + 3 || size[1] > c.bottom - c.top + 3;
                    more.then_some((i, size))
                });
            let needs: Vec<_> = needs.collect();
            l.set.plan.yield_to(&needs);
            for (o, c) in l.set.crew.iter().zip(l.set.plan.cells()) {
                if let Some(o) = o.filter(|o| arrange::bends(*o)) {
                    arrange::shift(o, c);
                }
            }
            self.shaping.landing = Some(l);
            return Some(now + SETTLE / 2);
        }
        // Those that are there come out of the smoke, one after the other.
        let next = l.order.iter().position(|i| late || there(*i));
        if let Some(at) = next {
            let i = l.order.remove(at);
            if l.smoky {
                surface::landed(Some(i));
            }
        }
        if l.order.is_empty() {
            if l.smoky {
                surface::landed(None);
            }
            self.shaping.set = Some(l.set);
            return None;
        }
        let wait = if next.is_some() { PACE } else { BUSY * 2 };
        self.shaping.landing = Some(l);
        Some(now + wait)
    }
    /// Arranged from a panel: the windows that were chosen there, or the ones in front.
    pub(super) fn arrange(&mut self, form: usize, near: HWND, now: Instant) {
        self.leave();
        self.desks.members.retain(|o| o.current());
        let only = self.desks.members.clone();
        let only = (!only.is_empty()).then_some(only);
        let screen = Screen::of(near);
        let done = screen.is_some_and(|s| self.begin(s, None, only, Some(form), now));
        if !done {
            self.notice("Chưa đủ cửa sổ cho bố cục này");
        }
    }
}
/// Tells the core about hands on windows, which Windows says to everyone who asks.
pub(super) struct Watch(HWINEVENTHOOK);
impl Watch {
    pub fn start(bar: HWND) -> Self {
        use windows::Win32::UI::Accessibility::SetWinEventHook;
        unsafe extern "system" fn heard(
            _: HWINEVENTHOOK,
            event: u32,
            window: HWND,
            _: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            let bar = HWND(BAR.get());
            let _ = unsafe { PostMessageW(bar, GRIP, WPARAM(event as usize), LPARAM(window.0)) };
        }
        BAR.set(bar.0);
        let (from, to) = (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND);
        let how = WINEVENT_OUTOFCONTEXT;
        Self(unsafe { SetWinEventHook(from, to, None, Some(heard), 0, 0, how) })
    }
}
thread_local! {
    static BAR: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}
impl Drop for Watch {
    fn drop(&mut self) {
        use windows::Win32::UI::Accessibility::UnhookWinEvent;
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }
    #[test]
    fn a_window_that_is_pulled_is_not_one_that_goes_somewhere() {
        let from = rect(100, 100, 900, 700);
        assert!(travels(&from, &rect(100, 500, 900, 1100)));
        assert!(travels(&from, &rect(300, 100, 1100, 700)));
        // Dragged off the top, where it filled the screen, it has another size.
        assert!(travels(
            &rect(0, 0, 1920, 1140),
            &rect(500, 1150, 1300, 1700)
        ));
        for pulled in [
            rect(100, 100, 900, 1100),
            rect(100, 100, 1500, 1100),
            rect(20, 100, 900, 700),
            rect(20, 40, 900, 700),
            from,
        ] {
            assert!(!travels(&from, &pulled), "{pulled:?}");
        }
    }
    #[test]
    fn the_strip_chooses_how_many_and_the_screen_which_one() {
        let whole = rect(0, 0, 1920, 1200);
        let field = Field {
            area: rect(0, 0, 1920, 1140),
            scale: 1.25,
        };
        let screen = Screen {
            whole,
            field,
            zone: 1140,
        };
        let plans = Plan::choices(4, field, &Habits::default());
        let last = plans.len() - 1;
        let mut s = Stage {
            screen,
            plans,
            at: 0,
            crew: (0..4).map(Owner::demo).collect(),
            rects: vec![field.area; 4],
            faces: vec![None; 4],
            held: true,
            pick: None,
            seats: vec![],
            look: None,
            smoky: false,
            go: None,
        };
        s.seat();
        assert!(s.follow(POINT { x: 1900, y: 1190 }));
        assert_eq!((s.at, s.pick, s.chosen()), (last, None, Some(0)));
        assert_eq!(s.seats, [0, 1, 2, 3]);
        // Up from the strip into the last of four places: the others move up.
        assert!(s.follow(POINT { x: 1500, y: 900 }));
        assert_eq!((s.at, s.pick), (last, Some(3)));
        assert_eq!(s.seats[3], 0);
        assert_eq!(s.places().len(), 4);
        assert!(!s.follow(POINT { x: 1510, y: 905 }));
        // Back on the strip and to the left: one alone.
        assert!(s.follow(POINT { x: 5, y: 1199 }));
        assert_eq!((s.at, s.seats.len(), s.places().len()), (0, 1, 1));
        assert!(!screen.on_strip(POINT { x: 5, y: 1100 }));
        assert!(!screen.on_strip(POINT { x: 2500, y: 1199 }));
    }
}
