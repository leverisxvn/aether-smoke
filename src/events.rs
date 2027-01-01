//! What Aether hears, and what it does about it. One window that nobody sees takes
//! every message, and each kind of message has a function of its own. The strip and
//! the panels draw themselves, nothing here knows what they look like.
use super::*;
use crate::desktop;

/// Something was started or ended, or the dock is another one.
pub(super) const SHELF: u32 = WM_APP + 43;
/// Time to go. The host sends this as well.
const LEAVE: u32 = WM_APP + 32;
/// The screen, the power or a setting of Windows is another one.
const SYSTEM: u32 = WM_APP + 36;
const FLASH: u32 = WM_APP + 37;
/// The host knows which window was in front before one of Aether was.
const FRONT: u32 = WM_APP + 38;
/// Whatever is open goes away.
const CLOSE: u32 = WM_APP + 33;
/// How often it is looked whether something covers the whole screen.
const GLANCE: Duration = Duration::from_millis(360);
const SECOND: Duration = Duration::from_secs(1);

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let later = |msg, w| {
        let _ = unsafe { PostMessageW(hwnd, msg, w, l) };
    };
    match msg {
        _ if inbox::Listener::windows_changed(msg, w) => later(SHELF, w),
        _ if inbox::Listener::flash(msg, w) => later(FLASH, w),
        WM_CLOSE => later(LEAVE, WPARAM(0)),
        WM_ERASEBKGND => return LRESULT(1),
        WM_COPYDATA if letters::drop_in(l) => {
            later(letters::MAIL, WPARAM(0));
            return LRESULT(1);
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_POWERBROADCAST => {
            later(SYSTEM, WPARAM(0));
            return unsafe { DefWindowProcW(hwnd, msg, w, l) };
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}
/// The window behind everything. It lies on the desktop that is shown, but there is
/// nothing of it to see or to press.
fn ear() -> Result<Window> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("AetherBar"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            ensure!(GetLastError() == ERROR_CLASS_ALREADY_EXISTS, "Aether class");
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.lpszClassName,
            w!("Aether"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            instance,
            None,
        );
        ensure!(h.0 != 0, "Aether window");
        let window = Window(h);
        let nothing = CreateRectRgn(0, 0, 0, 0);
        if SetWindowRgn(h, nothing, false) == 0 {
            let _ = DeleteObject(nothing);
        }
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        Ok(window)
    }
}
/// How loud it is, and who tells when that changes.
struct Sound {
    volume: Volume,
    watch: Option<audio_watch::Watch>,
    /// When to read it again.
    due: Option<Instant>,
    /// Another output is in use.
    other: bool,
}
impl Sound {
    fn start(bar: HWND) -> Self {
        Self {
            volume: Volume::default(),
            watch: audio_watch::Watch::start(bar),
            due: Some(Instant::now()),
            other: false,
        }
    }
    fn follow(&mut self, bar: HWND, s: &mut State, now: Instant) {
        if self.due.is_none_or(|t| now < t) {
            return;
        }
        if self.other || self.watch.is_none() {
            // One at a time: the old one has to let go first.
            self.watch = None;
            self.watch = audio_watch::Watch::start(bar);
            (self.volume, self.other) = (Volume::default(), false);
        }
        let level = self.volume.read();
        if level.is_none() {
            self.watch = None;
        }
        s.level = level;
        // Nobody will tell, so it is asked for.
        self.due = self.watch.is_none().then_some(now + 2 * SECOND);
    }
}
pub(super) struct Core {
    // The strip and the panels go before the window that they write to.
    portals: portals::Portals,
    desk: surface::Desktop,
    snip: Option<snip::Snip>,
    sound: Sound,
    desktops: desktop::Watch,
    limits: crate::usage::Watch,
    music: Music,
    bar: HWND,
    pub s: State,
    /// Whether Windows wants things to move.
    motion: bool,
    safe: bool,
    /// The part of the screen that belongs to windows, where the strip is.
    room: RECT,
    moved: bool,
    /// The dock has to look again at what runs.
    stale: bool,
    glance: Instant,
    covered: bool,
    second: Instant,
    power: Instant,
}
impl Core {
    fn motion(&mut self) {
        let mut on = TRUE;
        let _ = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&mut on as *mut BOOL).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        self.motion = on.as_bool() && !self.safe;
    }
    fn show(&mut self, id: usize) {
        self.portals
            .open(id, self.bar, &mut self.s, Some(&self.desk));
    }
    /// Another desktop of Windows is shown. What was open belongs to the last one.
    fn elsewhere(&mut self) {
        self.portals.clear();
        self.s.reset_desktop();
        self.stale = true;
    }
    /// Cuts something out of the screen. The panels are gone before that.
    fn cut(&mut self) {
        self.portals.clear();
        match snip::Snip::start() {
            Ok(editor) => self.snip = Some(editor),
            Err(_) => self.s.notice("Không mở được chụp vùng"),
        }
    }
    /// The editor of the picture hears everything that is meant for it.
    fn cutting(&mut self, msg: &MSG) -> bool {
        let Some(editor) = self.snip.as_mut().filter(|e| e.hwnd() == msg.hwnd) else {
            return false;
        };
        let end = editor.input(msg, self.bar);
        if matches!(end, Ok(None)) {
            return true;
        }
        self.snip = None;
        match end {
            Ok(Some(snip::Outcome::Copied)) => self.s.notice("Đã chép ảnh"),
            Ok(Some(snip::Outcome::Saved(path, true))) => {
                self.s.keep_files(vec![path.to_string_lossy().into_owned()]);
                self.show(portals::HELD);
            }
            Ok(Some(snip::Outcome::Saved(..))) => self.show(portals::SHOTS),
            Err(_) => self.s.notice("Không thể chụp hoặc lưu"),
            _ => {}
        }
        true
    }
    /// A letter on the desktop goes to Start, as in Windows.
    fn typed(&mut self, msg: &MSG) -> bool {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let letter = msg.message == WM_CHAR && msg.wParam.0 > 32 && msg.wParam.0 != 127;
        if !letter || held(VK_CONTROL) || held(VK_MENU) || !self.desk.owns(msg.hwnd) {
            return false;
        }
        self.portals
            .type_into_start(msg.wParam.0 as u32, self.bar, &mut self.s, &self.desk);
        true
    }
    /// Everything that has arrived. False when it is time to go.
    fn hear(&mut self) -> bool {
        let mut msg = MSG::default();
        // A move to another screen closes what is open, so it comes before anything
        // that is asked for after it.
        while !self.moved && unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.message == WM_QUIT {
                return false;
            }
            if self.cutting(&msg)
                || self
                    .portals
                    .message(&msg, &mut self.s, &mut self.sound.volume, Some(&self.desk))
                || self.typed(&msg)
                || self.dropped(&msg)
                || self.desk.steer(&msg)
            {
                continue;
            }
            if let Some(subject) = self.desk.asked(&msg) {
                self.portals
                    .menu(subject, self.bar, &mut self.s, &self.desk);
                continue;
            }
            if self.desk.command(&msg, &mut self.s) {
                self.stale = true;
                continue;
            }
            if msg.hwnd == self.bar && !self.own(&msg) {
                return false;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        true
    }
    /// Files let go on the strip, or on the drop at the top.
    fn dropped(&mut self, msg: &MSG) -> bool {
        if msg.message != WM_DROPFILES {
            return false;
        }
        if self.s.take_drop(msg.wParam) {
            self.show(portals::HELD);
        }
        true
    }
    /// What is meant for the window that nobody sees.
    fn own(&mut self, msg: &MSG) -> bool {
        let now = Instant::now();
        match msg.message {
            LEAVE => return false,
            taskbar::PAGE => self.page(msg.wParam.0, msg.lParam.0, now),
            SHELF => self.stale = true,
            FLASH => self.s.flash(HWND(msg.lParam.0), now),
            FRONT => {
                if let Some(front) = arrange::Owner::inspect(HWND(msg.lParam.0)) {
                    self.s.foreground = Some(front);
                }
            }
            CLOSE => self.portals.clear(),
            letters::MAIL => self.mail(),
            shaping::GRIP => {
                self.s.grip(msg.wParam.0 as u32, HWND(msg.lParam.0), now);
            }
            SYSTEM => self.changed(),
            audio_watch::CHANGE => {
                self.sound.other |= msg.wParam.0 != 0;
                self.sound.due = Some(now);
            }
            _ => {}
        }
        true
    }
    /// Another program has asked for something to be shown.
    fn mail(&mut self) {
        for letter in letters::collect() {
            let letters::Letter::Folder(dir) = letter;
            // What is open already goes there, instead of being closed by a second call.
            if !self.portals.visit(&dir) {
                self.portals.go(Some(dir));
                self.open(portals::FILES);
            }
        }
    }
    fn changed(&mut self) {
        self.s.power();
        if crate::contrast::look() {
            self.portals.clear();
            self.desk.restyle();
        }
        self.motion();
        self.desk.display_change();
        self.moved = true;
    }
    /// Something was asked for by its number: a panel, or a thing to do.
    fn page(&mut self, id: usize, more: isize, now: Instant) {
        match id {
            portals::LISTEN => {
                self.portals.clear();
                self.desk.listen();
            }
            portals::AWAY => self.portals.clear(),
            40..=57 | 60..=64 | 70..=74 | 100..=200 => self.command(id, more, now),
            30..=33 if self.snip.is_some() => {}
            30..=33 => self.show(id),
            _ => self.open(id),
        }
    }
    fn open(&mut self, id: usize) {
        // Whoever asks after a change of the desktop means the new one.
        if self.desktops.poll(self.bar, true) {
            self.elsewhere();
        }
        if !self.desktops.summon(self.bar) || self.snip.take().is_some() && id == 11 {
            return;
        }
        match id {
            11 => self.cut(),
            15 => {
                self.portals.clear();
                self.s.show_desktop();
            }
            16 => {
                self.portals.clear();
                self.desk.refresh(self.s.share);
                self.desk.reveal();
            }
            _ => {
                if id == 14 {
                    self.portals.go(resources::desktop_path());
                }
                self.show(id)
            }
        }
    }
    fn command(&mut self, id: usize, more: isize, now: Instant) {
        let s = &mut self.s;
        match id {
            40 => {
                self.music.request(0);
                self.show(20);
            }
            41..=43 => self.music.request((id - 40) as u8),
            // Another player, back and on, in any order, again and again.
            70..=74 => self.music.request((id - 66) as u8),
            // A place in the song, in parts of a hundred.
            100..=200 => self.music.request((id - 90) as u8),
            44 if s.countdown.left(now).is_none() => s.countdown.start(now, 1500),
            44 => s.countdown.toggle(now),
            45 => s.notice("Không lưu được hồ sơ"),
            46 => s.notice("Không mở được ứng dụng"),
            47 if s.inbox.feed.code(now).is_none() && s.shaping.fresh(now) => s.regret(),
            47 => s.use_code(self.bar, now),
            // An icon of the dock was put somewhere else.
            48 => {
                if let Some(row) = self.desk.row()
                    && let Err(word) = s.shelf.line_up(&row)
                {
                    s.notice(word)
                }
            }
            // An icon of a window was let go high above the dock.
            49 => {
                if let Some(o) = arrange::Owner::inspect(HWND(more)) {
                    s.blow_window(&o);
                }
            }
            50..=54 if id - 50 < s.shelf.paths().count() => s.open_pin(id - 50, false, now),
            50..=54 => s.notice("Không tìm thấy ứng dụng"),
            // A place to work in goes away, or comes back.
            55..=57 => {
                if s.desks.stands(id - 55) {
                    s.stow(id - 55, false);
                } else if s.desks.count(id - 55) > 0 {
                    s.start_desk(id - 55, false, true);
                }
            }
            60 | 61 => {
                let what = ["ms-settings:", "ms-settings:display"][id - 60];
                if !activate(&Action::Open(what.into())) {
                    s.notice("Không mở được cài đặt");
                }
            }
            _ => {
                let level = i16::from(s.level.unwrap_or(0));
                let to = |d: i16| Some((level + d).clamp(0, 100) as u8);
                let to = [None, to(-2), to(2)][id - 62];
                if let Some(n) = self.sound.volume.adjust(to) {
                    s.level = Some(n);
                }
            }
        }
    }
    /// The strip lies on another screen, or this one has another size.
    fn follow_screen(&mut self) {
        if !std::mem::take(&mut self.moved) {
            return;
        }
        let room = surface::room(self.desk.window());
        if room != self.room {
            self.room = room;
            self.portals.moved(self.bar, &mut self.s, Some(&self.desk));
        }
    }
    /// Who had the keyboard last. A panel of Aether does not count.
    fn follow_front(&mut self) {
        let front = unsafe { GetForegroundWindow() };
        let s = &mut self.s;
        if s.foreground.is_none_or(|o| o.hwnd != front) && !surface::ours(front) {
            s.foreground = arrange::Owner::inspect(front);
        }
        if let Some((target, until)) = s.pending_activation {
            if front == target {
                s.pending_activation = None;
            } else if Instant::now() >= until {
                s.pending_activation = None;
                s.notice("Chưa thể chuyển cửa sổ");
            }
        }
    }
    fn follow_desktop(&mut self, now: Instant) {
        let late = self.s.desks.check_at().is_some_and(|t| now >= t);
        if self.desktops.poll(self.bar, self.stale || late) {
            self.elsewhere();
        }
        if std::mem::take(&mut self.stale) {
            self.desk.refresh(self.s.share);
            self.s.shelf.refresh();
        }
    }
    /// What is looked at once a second.
    fn tick(&mut self, now: Instant) {
        if now >= self.power {
            self.s.power();
            self.power = now + 30 * SECOND;
        }
        if now < self.second {
            return;
        }
        self.second = now + SECOND;
        let s = &mut self.s;
        s.info = signals();
        if let Some(usage) = self.limits.poll(now) {
            s.usage = usage;
        }
        let t = crate::usage::now();
        for (i, q) in s.info.quotas.iter_mut().enumerate() {
            *q = q.or(s.usage.headline(i, t));
        }
        s.inbox.tick(&mut s.info, &s.countdown, now);
        if self.music.monitoring() {
            self.music.request(0);
        }
        if let Some(track) = self.music.latest() {
            s.hear_music(track);
        }
    }
    /// One turn: hears, follows what has changed, and waits. False at the end.
    fn turn(&mut self, pace: &crate::Pace) -> Result<bool> {
        self.follow_front();
        if !self.hear() {
            return Ok(false);
        }
        if self.snip.is_some() {
            unsafe {
                MsgWaitForMultipleObjectsEx(None, u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            };
            return Ok(true);
        }
        self.follow_screen();
        let now = Instant::now();
        self.follow_desktop(now);
        if now >= self.glance {
            self.glance = now + GLANCE;
            self.covered = surface::filled(self.desk.window());
        }
        self.s.tick_desk(now);
        self.s.shape(now);
        self.s.inbox.poll_windows(now);
        let motion = self.motion;
        let drawn = self.desk.animate(motion, self.s.power_saver);
        if self.portals.settle(true) {
            surface::tidy();
        }
        let shaping = self.s.shaping.due();
        let mut next = shaping.map_or(self.glance, |t| t.min(self.glance));
        if !self.covered {
            next = next.min(self.look_around(now));
        }
        pace.until(drawn.map_or(next, |t| t.min(next)))?;
        Ok(true)
    }
    /// What nobody needs while something else fills the screen. Says when to go on.
    fn look_around(&mut self, now: Instant) -> Instant {
        let desk = Some(&self.desk);
        self.s.collect_apps();
        self.portals.update(&mut self.s);
        self.portals.attend(self.bar, &mut self.s, desk);
        self.portals.harvest(&mut self.s);
        self.s.refresh(now);
        self.sound.follow(self.bar, &mut self.s, now);
        if self.portals.tuning() {
            self.s.links.hurry(now);
        }
        self.s.links.poll(now);
        if self.s.scales.is_none() {
            self.s.scales = burden::Scales::start();
        }
        self.s.follow(self.desk.asleep(), surface::style().yields);
        self.desk.sync(&self.s, self.portals.speaks());
        self.tick(now);
        self.s.files.rest(now);
        if !self.s.power_saver && !self.desk.asleep() {
            self.s.files.prepare(now);
        }
        let soon = self.s.loader.is_some() || self.s.files.busy();
        let dues = [
            self.s.desks.check_at(),
            soon.then_some(now + Duration::from_millis(20)),
            self.sound.due,
        ];
        let due = dues.into_iter().flatten().min();
        due.map_or(self.second, |t| t.min(self.second))
    }
}
/// The session of one host, until it says that it is over.
fn session(pid: u32) -> Result<()> {
    /// A size of the screen that nobody has said yes to does not outlive this.
    struct Trial;
    impl Drop for Trial {
        fn drop(&mut self) {
            crate::system::end_trial(false);
        }
    }
    let _trial = Trial;
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    let safe = has("--safe-mode");
    let window = ear()?;
    let bar = window.0;
    // Without Explorer somebody has to take the icons of the tray.
    let _guests = has("--login-fallback")
        .then(crate::guests::Host::start)
        .flatten();
    for (flag, rest) in [("--begin", false), ("--begin-rest", true)] {
        if has(flag) {
            crate::startup::begin(rest);
        }
    }
    let mut s = State {
        foreground: arrange::Owner::inspect(unsafe { GetForegroundWindow() }),
        ..Default::default()
    };
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        s.load(&std::path::Path::new(&dir).join("AetherSmoke"), safe);
    }
    if safe {
        s.notice("Aether · Chế độ phục hồi");
    }
    s.power();
    s.find_apps();
    let desk = surface::Desktop::open(bar, pid)?;
    desk.refresh(s.share);
    let _listener = inbox::Listener::new(bar);
    let _hands = shaping::Watch::start(bar);
    let now = Instant::now();
    let mut core = Core {
        portals: Default::default(),
        room: surface::room(desk.window()),
        desk,
        snip: None,
        sound: Sound::start(bar),
        desktops: desktop::Watch::start(),
        limits: Default::default(),
        music: Music::new(),
        bar,
        s,
        motion: true,
        safe,
        moved: false,
        stale: true,
        glance: now,
        covered: false,
        second: now,
        power: now + 30 * SECOND,
    };
    core.motion();
    core.music.request(0);
    if !safe && surface::first() {
        // The room is there first, then what it has to say.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2200));
            let _ = unsafe { PostMessageW(bar, taskbar::PAGE, WPARAM(portals::HELLO), LPARAM(0)) };
        });
    }
    if has("--begin") || !has("--login-fallback") {
        letters::first(bar);
    }
    let pace = crate::Pace::new()?;
    while core.turn(&pace)? {}
    core.s.desks.cancel();
    core.s.leave();
    Ok(())
}
/// What the host starts. Opened by hand it calls the host, which starts it again.
pub fn run() -> Result<()> {
    let parent = std::env::args()
        .find_map(|a| a.strip_prefix("--desktop-session=")?.parse().ok())
        .filter(|_| std::env::args().any(|a| a == "--shell"));
    if let Some(pid) = parent {
        return session(pid);
    }
    // The menu of a folder starts this program. Aether is there most of the time.
    if letters::delivered() {
        return Ok(());
    }
    // For one folder nobody needs a whole desktop. A window is there at once.
    if let Some(f) = letters::asked()
        && crate::suite::open("files", Some(std::path::Path::new(&f)))
    {
        return Ok(());
    }
    let host = std::env::current_exe()?.with_file_name("Aether Shell.exe");
    ensure!(host.is_file(), "Không tìm thấy Aether Shell.exe");
    let folder = std::env::args().filter(|a| a.starts_with("--folder="));
    std::process::Command::new(host).args(folder).spawn()?;
    Ok(())
}
