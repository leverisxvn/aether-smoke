//! Three explicit, reversible layouts. The disk catalog is separate from live Win32 bindings.
#[path = "desk_store.rs"]
pub(crate) mod desk_store;
use super::*;
use arrange::{Layout, Owner};

#[derive(Default)]
struct WebProgress {
    browsers: Vec<&'static str>,
    current: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
impl WebProgress {
    fn label(&self, save: bool) -> Option<String> {
        let index = self.current.load(std::sync::atomic::Ordering::Relaxed);
        let browser = self.browsers.get(index.checked_sub(1)?)?;
        let verb = if save { "Lưu" } else { "Mở" };
        Some(format!(
            "{verb} {browser}   {index}/{}",
            self.browsers.len()
        ))
    }
}

struct Pending {
    web: WebProgress,
    checkpoint: bool,
    slot: usize,
    check: Instant,
    deadline: Instant,
    worker: Option<std::thread::JoinHandle<(usize, bool)>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    failed: bool,
    /// Its windows, one by one.
    rows: Vec<Coming>,
    /// None is put in its place before that, while smoke still gathers.
    hold: Instant,
}
/// A window on its way back.
#[derive(Clone, Copy)]
struct Coming {
    /// The smoke that stands where it will be.
    ghost: Option<usize>,
    /// Since when it is there. A splash window is gone before long.
    since: Option<Instant>,
    placed: bool,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
#[derive(Default)]
pub(super) struct Desks {
    store: desk_store::Store,
    pending: Option<Pending>,
    pub slots: [Option<Layout>; 3],
    pub members: Vec<Owner>,
    /// How the windows were when a place was put away, which is newer than what was
    /// kept, and lost with this session.
    away: [Layout; 3],
    /// Windows that go without the film of Windows, until then.
    hushed: Option<(Instant, Vec<HWND>)>,
    /// What was put away just now, to be kept for another day once its smoke is gone.
    keep: Option<(usize, Layout)>,
}
/// So long smoke gathers before the first window comes out of it, and the next ones
/// follow, see `flight.rs`.
const GATHER: Duration = Duration::from_millis(500);
const PACE: Duration = Duration::from_millis(75);
/// A window of a program that was just started has settled after that.
const SETTLED: Duration = Duration::from_millis(500);
impl Desks {
    pub fn label(&self, i: usize) -> String {
        self.store
            .label(i)
            .map(str::to_owned)
            .unwrap_or_else(|| crate::words::say(&format!("Bàn {}", i + 1)).into_owned())
    }
    pub fn outline(&self, i: usize, j: usize) -> Option<[f32; 4]> {
        if let Some(rect) = self.store.outline(i, j) {
            return Some(rect);
        }
        // In the exporter, use the synthetic layout's explicit rectangles.
        let r = self.slots.get(i)?.as_ref()?.0.get(j)?.1.rcNormalPosition;
        if r.right <= r.left || r.bottom <= r.top {
            return None;
        }
        Some([
            r.left as f32 / 1920.,
            r.top as f32 / 1080.,
            (r.right - r.left) as f32 / 1920.,
            (r.bottom - r.top) as f32 / 1080.,
        ])
    }
    /// What a launcher shows for one of its windows.
    pub fn face(&self, i: usize, j: usize) -> Option<String> {
        self.store.face(i, j)
    }
    pub fn on_its_way(&self, i: usize) -> bool {
        self.pending.as_ref().is_some_and(|p| p.slot == i)
    }
    /// Whether a browser belongs to it that can keep its tabs.
    pub fn web(&self, i: usize) -> bool {
        !self.store.routes(i).is_empty()
    }
    pub fn cancel(&mut self) -> bool {
        let had = self.pending.take().is_some();
        if had {
            surface::landed(None);
        }
        had
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn check_at(&self) -> Option<Instant> {
        let hushed = self.hushed.as_ref().map(|h| h.0);
        let pending = self.pending.as_ref().map(|p| p.check);
        [hushed, pending].into_iter().flatten().min()
    }
    /// Whether all windows of a place are open and on the screen.
    pub fn stands(&self, i: usize) -> bool {
        let n = self.count(i);
        let live = self.slots.get(i).and_then(Option::as_ref);
        n > 0 && live.is_some_and(|l| l.len() == n && l.0.iter().all(|m| arrange::stands(m.0)))
    }
    pub(super) fn hush(&mut self, mut windows: Vec<HWND>) {
        arrange::hush(&windows, true);
        windows.extend(self.hushed.take().into_iter().flat_map(|h| h.1));
        self.hushed = Some((Instant::now() + Duration::from_millis(1200), windows));
    }
    fn speak(&mut self) {
        if let Some((_, windows)) = self.hushed.take() {
            arrange::hush(&windows, false);
        }
    }
    pub fn progress(&self, i: usize) -> Option<String> {
        let pending = self.pending.as_ref().filter(|p| p.slot == i)?;
        if pending.worker.is_some()
            && let Some(label) = pending.web.label(pending.checkpoint)
        {
            return Some(label);
        }
        if pending.checkpoint {
            return Some("Đang lưu các phiên web".into());
        }
        Some(format!(
            "Đang mở {} trong {}",
            self.slots[i].as_ref().map_or(0, Layout::len),
            self.count(i)
        ))
    }
    pub fn load(&mut self, dir: std::path::PathBuf) {
        self.store.load(dir)
    }
    pub fn reconnect(&mut self, owners: &[Owner]) {
        self.store.rebind(owners, &mut self.slots)
    }
    pub fn forget(&mut self, i: usize) -> bool {
        if self.pending.as_ref().is_some_and(|p| p.slot == i) {
            self.cancel();
        }
        if self.store.save(i, None).is_err() {
            return false;
        }
        self.slots[i] = None;
        self.away[i] = Layout::default();
        true
    }
    pub fn count(&self, i: usize) -> usize {
        if self.store.count(i) > 0 {
            return self.store.count(i);
        }
        self.slots
            .get(i)
            .and_then(Option::as_ref)
            .map_or(0, Layout::len)
    }
}
impl State {
    pub(super) fn desk_title(&self, i: usize, j: usize) -> Option<&str> {
        let member = if self.desks.store.count(i) > 0 {
            self.desks.store.member(i, j)?
        } else {
            self.desks.slots.get(i)?.as_ref()?.member(j)?
        };
        self.owners.iter().find(|&&o| o == member)?;
        self.windows
            .iter()
            .find_map(|e| (e.action == Action::Window(member.hwnd)).then_some(e.name.as_str()))
    }
    pub(super) fn contents(&self, i: usize) -> Vec<String> {
        self.desks.store.items(i)
    }
    /// Files, folders and addresses that belong to a desk.
    pub(super) fn give(&mut self, i: usize, items: Vec<String>) {
        if self.desks.busy() {
            self.notice("Đang mở bàn");
            return;
        }
        let done = self.desks.store.change(i, items, None);
        self.notice(match done {
            Ok(()) => [
                "Đã thêm vào bàn 1",
                "Đã thêm vào bàn 2",
                "Đã thêm vào bàn 3",
            ][i],
            Err(_) => "Kiểm tra bàn và giới hạn 32 mục",
        });
    }
    pub(super) fn desk_entries(&self) -> Vec<(Entry, String)> {
        self.desks
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, _)| {
                let n = self.desks.count(i);
                if n == 0 {
                    return None;
                }
                let live = (0..n).filter(|j| self.desk_title(i, *j).is_some()).count();
                let count = if live < n {
                    format!("{live}/{n}")
                } else {
                    n.to_string()
                };
                let mut titles = (0..n)
                    .filter_map(|j| {
                        self.desk_title(i, j)
                            .or_else(|| self.desks.store.executable(i, j))
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let routes = self.desks.store.routes(i);
                let contents = self.contents(i);
                for r in &routes {
                    titles.push_str(&format!(" {} {}", r.browser, r.profile));
                }
                for p in &contents {
                    titles.push(' ');
                    titles.push_str(p)
                }
                Some((
                    Entry::new(
                        {
                            let m = contents.len();
                            if let Some(profile) = routes.first() {
                                let browser = if profile.browser == "edge" {
                                    "Edge"
                                } else {
                                    "Chrome"
                                };
                                let more = if routes.len() > 1 {
                                    format!(" +{}", routes.len() - 1)
                                } else {
                                    String::new()
                                };
                                format!(
                                    "{} · {browser} {}{more}",
                                    self.desks.label(i),
                                    profile.profile
                                )
                            } else if m > 0 {
                                format!(
                                    "{}   ·   {count} cửa sổ   ·   {m} mục",
                                    self.desks.label(i)
                                )
                            } else {
                                format!("{}   ·   {count} cửa sổ", self.desks.label(i))
                            }
                        },
                        "Không gian làm việc",
                        Action::Workspace(i),
                    ),
                    titles,
                ))
            })
            .collect()
    }
    pub(super) fn context_results(&self, query: &str) -> Vec<Entry> {
        let mut related = Vec::new();
        if let Some(front) = self.foreground.filter(|o| self.owners.contains(o)) {
            for (i, layout) in self.desks.slots.iter().enumerate() {
                if let Some(l) = layout
                    && l.0.iter().any(|(o, _)| *o == front)
                {
                    related.push(Action::Workspace(i));
                    for (o, _) in &l.0 {
                        let item = Action::Window(o.hwnd);
                        if *o != front && !related.contains(&item) {
                            related.push(item)
                        }
                    }
                }
            }
        }
        let alerts = self.inbox.entries();
        // A notification belongs to a desk only when Windows supplies an
        // exact application identifier. Never guess from a title or payload.
        if query.contains(':') {
            for entry in &alerts {
                if let Action::Alert(id)=entry.action &&
                    let Some(note)=self.inbox.note(id) &&
                    let Some(native)=self.inbox.feed.find(note.source) &&
                    related.iter().any(|a|matches!(a,Action::Workspace(slot) if self.desks.store.contains_app(*slot,&native.app_id))){
                    related.push(entry.action.clone())
                }
            }
        }
        let ctx = Context {
            related: &related,
            unread: self.inbox.unread(),
            timer_paused: self
                .countdown
                .left(Instant::now())
                .filter(|&n| n > 0)
                .map(|_| self.countdown.held.is_some()),
            recent: &self.recent,
            alerts: &alerts,
        };
        let mut found = contextual(query, &self.windows, &self.apps, &self.desk_entries(), ctx);
        let q = query.trim();
        let scope = q.split_once(':');
        if let Some(("here" | "đây" | "day" | "nay" | "này", text)) = scope {
            let mut extra = vec![];
            for item in related {
                if let Action::Workspace(i) = item {
                    for path in self.contents(i) {
                        if !extra
                            .iter()
                            .any(|r: &Entry| r.action == Action::Resource(path.clone()))
                        {
                            extra.push(resources::entry(path))
                        }
                    }
                }
            }
            found.extend(filter_titles(text, &extra));
        }
        found
    }
    pub(super) fn marked(&self, owner: Owner) -> Option<usize> {
        self.desks.members.iter().position(|&o| o == owner)
    }
    /// Counts a window among those that are meant together, or no longer.
    pub(super) fn mark_window(&mut self, owner: Owner) {
        self.desks.members.retain(|o| o.current());
        if let Some(at) = self.marked(owner) {
            self.desks.members.remove(at);
        } else if self.desks.members.len() < arrange::MOST && owner.current() {
            self.desks.members.push(owner);
        } else {
            self.notice("Chọn tối đa 12 cửa sổ");
        }
    }
    /// All of them, or none when they are all meant already.
    pub(super) fn mark_all(&mut self) {
        self.refresh_windows();
        let all: Vec<_> = self.owners.iter().copied().take(arrange::MOST).collect();
        let done = self.desks.members.len() == all.len();
        self.desks.members = if done { vec![] } else { all };
    }
    /// Puts the windows of a place away, as they are. Nothing is lost. `close`: those
    /// that can be opened again give their memory back.
    pub(super) fn stow(&mut self, i: usize, close: bool) -> bool {
        if self.desks.busy() {
            self.notice("Esc để dừng tác vụ");
            return false;
        }
        self.refresh_windows();
        let members: Vec<_> = (0..self.desks.count(i))
            .filter_map(|j| Some((j, self.desks.store.member(i, j)?)))
            .collect();
        if members.is_empty() {
            self.notice("Không gian này không còn cửa sổ nào mở");
            return false;
        }
        if close && members.len() == self.desks.count(i) {
            // What is open in them by now shall come back, not what was then.
            let all: Vec<_> = members.iter().map(|m| m.1).collect();
            let kept = Layout::capture(&all).filter(|_| all.iter().all(|o| arrange::stands(*o)));
            if let Some(kept) = kept
                && self.desks.store.save(i, Some(&kept)).is_ok()
            {
                let _ = self.desks.store.authorize(i);
            }
        }
        // The front one first, as Windows counts them.
        let ours = |o: &&Owner| members.iter().any(|m| m.1 == **o);
        let list: Vec<_> = self.owners.iter().filter(ours).copied().collect();
        self.smoke(&list, 35);
        let (mut go, mut stay) = (vec![], vec![]);
        for o in &list {
            let j = members.iter().find(|m| m.1 == *o).map(|m| m.0);
            let again = |j| self.desks.store.known(i, j) && self.desks.store.kin(i, j).len() == 1;
            if close && j.is_some_and(again) && self.parts(o) {
                go.push(o.hwnd);
            } else {
                stay.push(*o);
            }
        }
        self.desks.away[i] = arrange::put_away(&stay);
        let away = &self.desks.away[i].0;
        let kept = members
            .iter()
            .map(|m| away.iter().find(|a| a.0 == m.1).copied());
        let kept: Option<Vec<_>> = kept.collect();
        if let Some(kept) = kept.filter(|k| k.len() == self.desks.count(i)) {
            self.desks.keep = Some((i, Layout(kept)));
            self.desks.hush(vec![]);
        }
        for &h in &go {
            // The way its own cross does it. It can still ask, or refuse.
            unsafe {
                let _ = PostMessageW(h, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
            }
        }
        self.notice(match (go.len(), stay.len()) {
            (0, _) if close => "Không cửa sổ nào đóng được an toàn, đã cất",
            (_, 0) => "Đã đóng và nhớ chỗ",
            (0, _) => "Đã cất. Bấm lại để gọi về",
            _ => "Đã đóng những gì mở lại được",
        });
        true
    }
    /// These windows go up in smoke, from the front one to the last.
    pub(super) fn smoke(&mut self, list: &[Owner], kind: usize) {
        let there: Vec<_> = list.iter().copied().filter(|o| arrange::goes(*o)).collect();
        let plain = |o: &Owner| self.share || self.plays(o);
        if surface::smoky() && surface::fly(ghosts::seen(&there, plain), kind, true) {
            self.desks.hush(there.iter().map(|o| o.hwnd).collect());
        }
    }
    /// Smoke gathers where the windows of a place will be. What stands for which.
    fn gather(&mut self, i: usize) -> Vec<Coming> {
        let now = Instant::now();
        let n = self.desks.count(i);
        let smoky = surface::smoky();
        let (mut list, mut out) = (vec![], vec![]);
        for j in 0..n {
            let live = self.desks.store.member(i, j);
            let there = live.is_some_and(arrange::stands);
            let mut ghost = None;
            if smoky
                && !there
                && let Some(area) = self.goal(i, j).as_ref().and_then(arrange::seen_at)
            {
                let icon = match (live, self.desks.store.face(i, j)) {
                    (Some(o), _) => portals::task_icon(o),
                    (_, Some(path)) => portals::app_icon(path),
                    _ => None,
                };
                ghost = Some(list.len());
                list.push((area, icon.and_then(|i| i.face(64))));
            }
            out.push(Coming {
                ghost,
                since: live.and(now.checked_sub(SETTLED)),
                placed: false,
            });
        }
        if !surface::fly(list, 35, false) {
            out.iter_mut().for_each(|c| c.ghost = None);
        }
        out
    }
    /// Where a window of a place belongs: where it was last, or where it was kept.
    fn goal(&self, i: usize, j: usize) -> Option<WINDOWPLACEMENT> {
        let live = self.desks.store.member(i, j);
        let away = &self.desks.away[i].0;
        let last = live.and_then(|o| away.iter().find(|m| m.0 == o));
        last.map(|m| m.1).or_else(|| self.desks.store.place(i, j))
    }
    pub(super) fn name_desk(&mut self, i: usize, name: &str) {
        let done = self.desks.store.rename(i, name).is_ok();
        self.notice(if done {
            "Đã đặt tên bàn"
        } else {
            "Chưa đổi được tên"
        });
    }
    pub(super) fn refresh_windows(&mut self) {
        self.windows = windows_now();
        self.owners = self
            .windows
            .iter()
            .filter_map(|e| match e.action {
                Action::Window(h) => Owner::inspect(h),
                _ => None,
            })
            .collect();
        self.desks.members.retain(|o| self.owners.contains(o));
        self.desks.reconnect(&self.owners);
    }
    pub(super) fn start_desk(&mut self, i: usize, save: bool, launch: bool) {
        self.workspace_job(i, save, launch, false)
    }
    pub(super) fn checkpoint(&mut self, i: usize) {
        self.workspace_job(i, false, false, true)
    }
    fn workspace_job(&mut self, i: usize, save: bool, launch: bool, checkpoint: bool) {
        if i >= 3 {
            return;
        }
        if self.desks.busy() {
            self.notice("Esc để dừng tác vụ");
            return;
        }
        if save || self.desks.count(i) == 0 {
            self.desk(i, save);
            return;
        }
        // Revalidate at activation time, including apps opened since search.
        self.refresh_windows();
        let jobs = if launch {
            self.desks.store.missing(i)
        } else {
            Vec::new()
        };
        let items = if launch { self.contents(i) } else { vec![] };
        let profiles = if launch || checkpoint {
            self.desks.store.routes(i)
        } else {
            vec![]
        };
        if checkpoint && profiles.is_empty() {
            self.notice("Chưa liên kết trình duyệt");
            return;
        }
        #[cfg(feature = "sessions")]
        let root = self.desks.store.root.clone();
        let now = Instant::now();
        let mut rows = if checkpoint { vec![] } else { self.gather(i) };
        let hold = match rows.iter().any(|r| r.ghost.is_some()) {
            true => now + GATHER,
            false => now,
        };
        if jobs.is_empty() && items.is_empty() && profiles.is_empty() {
            // Nobody waits for what is not going to come.
            rows.iter_mut().for_each(|r| r.placed = r.since.is_none());
            self.toast = None;
            self.desks.pending = Some(Pending {
                web: Default::default(),
                checkpoint,
                slot: i,
                check: hold,
                deadline: hold + PACE * self.desks.count(i) as u32,
                stop: Default::default(),
                worker: None,
                failed: false,
                rows,
                hold,
            });
            self.tick_desk(now);
            return;
        }
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel = stop.clone();
        let web = WebProgress {
            browsers: profiles
                .iter()
                .map(|r| {
                    if r.browser == "edge" {
                        "Edge"
                    } else {
                        "Chrome"
                    }
                })
                .collect(),
            ..Default::default()
        };
        #[cfg(feature = "sessions")]
        let progress = web.current.clone();
        #[cfg(not(feature = "sessions"))]
        let timeout = Duration::from_secs(12);
        #[cfg(feature = "sessions")]
        let timeout = Duration::from_secs(
            12 + if profiles.is_empty() {
                0
            } else {
                crate::browser::IN_FLIGHT_SECS
            } + profiles
                .iter()
                .map(crate::browser::budget_secs)
                .sum::<u64>(),
        );
        let worker = std::thread::Builder::new()
            .name("Aether workspace".into())
            .spawn(move || {
                let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let mut started = 0;
                for job in jobs {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    started += job.run() as usize;
                }
                let mut failed = false;
                let folders = if items
                    .iter()
                    .any(|s| !resources::web(s) && std::path::Path::new(s).is_dir())
                {
                    resources::explorer()
                } else {
                    vec![]
                };
                for item in items {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    if folders.iter().any(|(_, p)| p.eq_ignore_ascii_case(&item)) {
                        continue;
                    }
                    if resources::open(&item) {
                        started += 1
                    } else {
                        failed = true
                    }
                }
                #[cfg(feature = "sessions")]
                if !profiles.is_empty()
                    && let Some(dir) = root
                {
                    if crate::browser::request(&dir, &profiles, &cancel, checkpoint, &progress) {
                        started += 1
                    } else {
                        failed = true
                    }
                }
                if init.is_ok() {
                    unsafe { CoUninitialize() }
                }
                (started, failed)
            });
        if let Ok(worker) = worker {
            self.toast = None;
            self.desks.pending = Some(Pending {
                web,
                checkpoint,
                slot: i,
                check: now + Duration::from_millis(175),
                deadline: now + timeout,
                stop,
                worker: Some(worker),
                failed: false,
                rows,
                hold,
            });
        } else if checkpoint {
            self.notice("Chưa lưu được phiên web");
        } else {
            self.desk(i, false);
        }
    }
    pub(super) fn tick_desk(&mut self, now: Instant) -> bool {
        if self.desks.check_at().is_none_or(|t| t > now) {
            return false;
        }
        if self.desks.hushed.as_ref().is_some_and(|h| h.0 <= now) {
            self.desks.speak();
            // The next session finds it as it was left, too.
            if let Some((i, kept)) = self.desks.keep.take().filter(|_| !self.desks.busy())
                && self.desks.store.save(i, Some(&kept)).is_ok()
            {
                self.refresh_windows();
                let _ = self.desks.store.authorize(i);
            }
        }
        let Some(mut p) = self.desks.pending.take_if(|p| p.check <= now) else {
            return false;
        };
        if p.worker.as_ref().is_some_and(|t| t.is_finished()) {
            let (started, failed) = p.worker.take().unwrap().join().unwrap_or((0, true));
            p.failed = failed;
            if started == 0 {
                p.deadline = now
            }
        }
        if p.checkpoint {
            if p.worker.is_none() || now >= p.deadline {
                self.notice(if p.failed || p.worker.is_some() {
                    "Có phiên web chưa lưu được"
                } else {
                    "Đã lưu các phiên web"
                });
            } else {
                p.check = now + Duration::from_millis(150);
                self.desks.pending = Some(p);
            }
            return true;
        }
        self.refresh_windows();
        let i = p.slot;
        let over = now >= p.deadline;
        let here = |s: &Self, j: usize| s.desks.store.member(i, j);
        for (j, row) in p.rows.iter_mut().enumerate() {
            row.since = here(self, j).and(row.since.or(Some(now)));
        }
        // Each one is put in its place once, as soon as it is there to stay. Of several
        // windows of one program nobody knows which is which before all are there.
        let settled = |r: &Coming| r.since.is_some_and(|t| now - t >= SETTLED);
        let ready = |j: usize| {
            let kin = self.desks.store.kin(i, j);
            let turn = p.hold + PACE * p.rows[j].ghost.unwrap_or(0) as u32;
            now >= turn
                && settled(&p.rows[j])
                && (over || kin.iter().all(|n| p.rows[*n].since.is_some()))
        };
        let mut next = Layout::default();
        let mut came = vec![];
        for (j, row) in p.rows.iter().enumerate() {
            if !row.placed
                && ready(j)
                && let (Some(o), Some(to)) = (here(self, j), self.goal(i, j))
            {
                next.0.push((o, to));
                came.push(j);
            }
        }
        if !next.is_empty() {
            let more = p.rows.iter().any(|r| r.placed && r.since.is_some());
            // The order of the last time, from the back to the front.
            let away = &self.desks.away[i].0;
            next.0.sort_by_key(|m| away.iter().position(|a| a.0 == m.0));
            let quiet = came.iter().any(|j| p.rows[*j].ghost.is_some());
            if quiet {
                self.desks.hush(next.0.iter().map(|m| m.0.hwnd).collect());
            }
            self.history.follow(&next, more);
            for j in came {
                p.rows[j].placed = true;
                if let Some(ghost) = p.rows[j].ghost {
                    surface::landed(Some(ghost));
                }
            }
        }
        let all = p.rows.iter().all(|r| r.placed);
        if over || all && p.worker.is_none() {
            surface::landed(None);
            let n = p.rows.iter().filter(|r| r.placed && r.since.is_some());
            let (n, expected) = (n.count(), p.rows.len());
            self.desks.away[i] = Layout::default();
            self.notice(if p.failed || p.worker.is_some() {
                "Có mục chưa mở được"
            } else if n == 0 {
                "Chưa khớp cửa sổ"
            } else if n < expected {
                "Khôi phục một phần"
            } else {
                "Đã gọi về"
            });
        } else {
            // While smoke stands there every one has its turn.
            let turns = p.hold + PACE * p.rows.len() as u32;
            let step = if now < turns { 15 } else { 120 };
            p.check = p.hold.max(now + Duration::from_millis(step));
            self.desks.pending = Some(p);
        }
        true
    }
    pub(super) fn desk(&mut self, i: usize, save: bool) {
        if i >= 3 {
            return;
        }
        if save || self.desks.count(i) == 0 {
            self.desks.members.retain(|o| o.current());
            let Some(layout) = Layout::capture(&self.desks.members) else {
                self.notice("Chọn 1–12 cửa sổ");
                return;
            };
            if self.desks.store.save(i, Some(&layout)).is_err() {
                self.notice("Chưa lưu được bàn");
                return;
            }
            self.desks.slots[i] = Some(layout);
            self.desks.away[i] = Layout::default();
            // Whoever keeps a place wants its programs back as well, not only their
            // windows. What cannot be started again stays a window that is waited for.
            self.refresh_windows();
            let _ = self.desks.store.authorize(i);
            self.notice(["Đã lưu bàn 1", "Đã lưu bàn 2", "Đã lưu bàn 3"][i]);
        } else if let Some(layout) = &self.desks.slots[i] {
            let expected = self.desks.count(i);
            let n = self.history.restore(layout);
            self.notice(if n == 0 {
                "Chưa khớp cửa sổ"
            } else if n < expected {
                "Khôi phục một phần"
            } else {
                "Đã gửi · Ctrl Z"
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_progress_is_per_job_and_one_based() {
        let job = WebProgress {
            browsers: vec!["Edge", "Chrome", "Edge", "Chrome"],
            ..Default::default()
        };
        assert_eq!(job.label(true), None);
        job.current.store(1, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(job.label(true).as_deref(), Some("Lưu Edge   1/4"));
        job.current.store(4, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(job.label(false).as_deref(), Some("Mở Chrome   4/4"));
        assert_eq!(WebProgress::default().label(false), None);
    }
    #[test]
    fn changing_desktop_cancels_a_pending_layout() {
        let mut s = State::default();
        s.desks.members.push(Owner::demo(1));
        let now = Instant::now();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        s.desks.pending = Some(Pending {
            web: Default::default(),
            checkpoint: false,
            slot: 0,
            check: now,
            deadline: now,
            worker: None,
            stop: stop.clone(),
            failed: false,
            rows: vec![],
            hold: now,
        });
        s.reset_desktop();
        assert!(stop.load(std::sync::atomic::Ordering::Relaxed));
        assert!(s.desks.members.is_empty() && !s.desks.busy());
    }
    #[test]
    #[ignore = "uses disposable Explorer folder"]
    fn roundtrip_explorer() {
        let Ok(path) = std::env::var("AETHER_FIXTURE_FOLDER") else {
            return;
        };
        let root = std::path::PathBuf::from(&path);
        assert!(
            root.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("AetherFixture-")
        );
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() }
        let find = || {
            resources::explorer()
                .into_iter()
                .find(|(_, p)| p.eq_ignore_ascii_case(&path))
        };
        let mut state = State::default();
        state.desks.load(root.clone());
        if !root.join("desk-1-v1.json").exists() {
            let owner = Owner::inspect(find().unwrap().0).unwrap();
            let layout = Layout::capture(&[owner]).unwrap();
            state.desks.store.save(0, Some(&layout)).unwrap();
            assert_eq!(state.contents(0), vec![path.clone()]);
        } else {
            assert!(find().is_none());
            assert_eq!(state.contents(0), vec![path.clone()]);
            assert!(state.desks.store.missing(0).is_empty());
            state.start_desk(0, false, true);
            for _ in 0..100 {
                if find().is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            assert!(find().is_some());
            state.desks.cancel();
            state.desks.store.save(0, None).unwrap();
        }
        unsafe { CoUninitialize() }
    }
    #[test]
    fn contextual_search_uses_front_window_and_respects_exact_scopes() {
        let owners: Vec<_> = (0..3).map(Owner::demo).collect();
        let mut state = State {
            foreground: Some(owners[0]),
            windows: vec![
                Entry::new("Bản ghi cá nhân", "Cửa sổ", Action::Window(owners[2].hwnd)),
                Entry::new("Tài liệu dự án", "Cửa sổ", Action::Window(owners[0].hwnd)),
                Entry::new("Bản ghi dự án", "Cửa sổ", Action::Window(owners[1].hwnd)),
            ],
            owners,
            ..Default::default()
        };
        state.desks.slots[0] = Some(Layout::demo(&state.owners[..2]));
        let rows = state.context_results("here:");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].action, Action::Workspace(0));
        assert_eq!(rows[1].action, state.windows[2].action);
        let rows = state.context_results("win: ban ghi");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].action, state.windows[2].action);
        let rows = state.context_results("win: ban ghi ca nhan");
        assert_eq!(rows[0].action, state.windows[0].action);
        state
            .inbox
            .push("Đã kết thúc", inbox::Source::Clock, Instant::now());
        state.countdown.start(Instant::now(), 300);
        let rows = state.context_results("");
        assert_eq!(rows[0].action, Action::Inbox);
        assert_eq!(rows[1].action, Action::ToggleTimer(false));
        let rows = state.context_results("tb: ket thuc");
        assert_eq!(rows.len(), 1);
        assert!(matches!(rows[0].action, Action::Alert(_)));
        let rows = state.context_results("> tam dung");
        assert_eq!(rows[0].action, Action::ToggleTimer(false));
        let rows = state.context_results("7*9");
        assert_eq!(rows[0].action, Action::Copy("63".into()));
        state.foreground = None;
        let rows = state.context_results("here:");
        assert!(rows.is_empty());
    }
}
