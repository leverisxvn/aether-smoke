//! The tray of a session without Explorer. Programs send their icon to whoever has the
//! window class of the taskbar, so Aether takes that place on a thread of its own.
//! What arrives comes from any program, so nothing in it is trusted.
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicU32, AtomicU64, Ordering},
    mpsc,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

/// The picture of an icon, as a copy of our own.
#[derive(Debug)]
pub struct Face(HICON);
impl Face {
    /// One that Windows brings along, for a preview.
    pub fn sample(name: windows::core::PCWSTR) -> Option<Self> {
        let icon = unsafe { LoadIconW(None, name).and_then(|h| CopyIcon(h)) };
        icon.ok().map(Self)
    }
    /// Another copy, for somebody who draws it on another thread.
    pub fn copy(&self) -> Option<HICON> {
        unsafe { CopyIcon(self.0) }.ok()
    }
}
impl Drop for Face {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.0) };
    }
}
#[derive(Clone, Debug)]
pub struct Guest {
    /// Stays the same as long as the icon is there.
    pub serial: u64,
    pub name: String,
    pub face: Option<Arc<Face>>,
    window: u32,
    id: u32,
    guid: Option<[u8; 16]>,
    message: u32,
    version: u32,
    hidden: bool,
}
/// What a program wants to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub serial: u64,
    pub title: String,
    pub text: String,
}
#[derive(Default)]
struct Hall {
    list: Mutex<Vec<Guest>>,
    calls: Mutex<Vec<Call>>,
    stamp: AtomicU32,
    next: AtomicU64,
    window: Mutex<isize>,
}
static HALL: OnceLock<Hall> = OnceLock::new();
fn hall() -> &'static Hall {
    HALL.get_or_init(Hall::default)
}

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const VERSION: u32 = 4;
/// The order of a program, as Windows packs it: handles have 32 bits in there.
#[derive(Debug, Default, PartialEq)]
struct Order {
    what: u32,
    window: u32,
    id: u32,
    flags: u32,
    message: u32,
    icon: u32,
    tip: String,
    state: [u32; 2],
    text: String,
    version: u32,
    title: String,
    guid: [u8; 16],
}
fn parse(data: &[u8]) -> Option<Order> {
    let word = |at: usize| {
        let four = data.get(at..at + 4)?;
        Some(u32::from_le_bytes(four.try_into().ok()?))
    };
    let words = |at: usize, n: usize| {
        let raw = data.get(at..at + n * 2).unwrap_or_default();
        let wide: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|c| *c != 0)
            .collect();
        String::from_utf16_lossy(&wide)
    };
    if word(0)? != 0x3475_3423 {
        return None;
    }
    // Old programs send less than all of it.
    let known = (word(8)? as usize + 8).min(data.len());
    let later = |at: usize| if at < known { word(at) } else { None }.unwrap_or(0);
    let mut guid = [0; 16];
    if known >= 960
        && let Some(raw) = data.get(944..960)
    {
        guid.copy_from_slice(raw);
    }
    Some(Order {
        what: word(4)?,
        window: word(12)?,
        id: word(16)?,
        flags: word(20)?,
        message: word(24)?,
        icon: word(28)?,
        tip: words(32, if known >= 288 { 128 } else { 64 }),
        state: [later(288), later(292)],
        text: if known > 296 {
            words(296, 256)
        } else {
            String::new()
        },
        version: later(808),
        title: if known > 812 {
            words(812, 64)
        } else {
            String::new()
        },
        guid,
    })
}
impl Order {
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    fn is(&self, g: &Guest) -> bool {
        match (g.guid, self.has(0x20)) {
            (Some(known), true) => known == self.guid,
            (None, false) => (g.window, g.id) == (self.window, self.id),
            _ => false,
        }
    }
}
/// One line, without what does not belong into one.
fn line(text: &str) -> String {
    let clean = |c: char| if c.is_control() { ' ' } else { c };
    let text: String = text.chars().map(clean).collect();
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ")
}
fn program(window: u32) -> String {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(window as i32 as isize), Some(&mut pid)) };
    let path = crate::ledger::image(pid).unwrap_or_default();
    let name = std::path::Path::new(&path);
    let name = name.file_stem().map(|n| n.to_string_lossy().into_owned());
    name.unwrap_or_else(|| "Ứng dụng".into())
}
fn receive(hall: &Hall, o: &Order) -> bool {
    let Ok(mut list) = hall.list.lock() else {
        return false;
    };
    let at = list.iter().position(|g| o.is(g));
    let done = match (o.what, at) {
        (ADD, None) => {
            // A window that is not there, or somebody who never stops.
            if !unsafe { IsWindow(HWND(o.window as i32 as isize)) }.as_bool() || list.len() >= 96 {
                return false;
            }
            list.push(Guest {
                serial: hall.next.fetch_add(1, Ordering::Relaxed) + 1,
                name: program(o.window),
                face: None,
                window: o.window,
                id: o.id,
                guid: o.has(0x20).then_some(o.guid),
                message: 0,
                version: 0,
                hidden: false,
            });
            let last = list.len() - 1;
            change(hall, &mut list[last], o);
            true
        }
        (MODIFY, Some(i)) => {
            change(hall, &mut list[i], o);
            true
        }
        (DELETE, Some(i)) => {
            list.remove(i);
            true
        }
        (VERSION, Some(i)) => {
            list[i].version = o.version;
            true
        }
        _ => false,
    };
    if done {
        hall.stamp.fetch_add(1, Ordering::Release);
    }
    done
}
fn change(hall: &Hall, g: &mut Guest, o: &Order) {
    // With a number of its own an icon may move to another window.
    g.window = o.window;
    if o.has(1) {
        g.message = o.message;
    }
    if o.has(2) {
        let icon = unsafe { CopyIcon(HICON(o.icon as i32 as isize)) };
        g.face = icon.ok().map(|h| Arc::new(Face(h)));
    }
    if o.has(4) {
        let tip = line(&o.tip);
        g.name = if tip.is_empty() {
            program(o.window)
        } else {
            tip
        };
    }
    if o.has(8) && o.state[1] & 1 != 0 {
        g.hidden = o.state[0] & 1 != 0;
    }
    let text = line(&o.text);
    if o.has(0x10)
        && !text.is_empty()
        && let Ok(mut calls) = hall.calls.lock()
        && calls.len() < 16
    {
        let title = line(&o.title);
        let title = if title.is_empty() {
            program(o.window)
        } else {
            title
        };
        calls.push(Call {
            serial: g.serial,
            title,
            text,
        });
    }
}
/// The icons that are to be seen.
pub fn list() -> Vec<Guest> {
    let list = hall().list.lock();
    list.map_or(vec![], |l| {
        l.iter().filter(|g| !g.hidden).cloned().collect()
    })
}
/// Another number whenever something has changed.
pub fn stamp() -> u32 {
    hall().stamp.load(Ordering::Acquire)
}
/// Whether Aether has the tray of this session.
pub fn here() -> bool {
    hall().window.lock().is_ok_and(|w| *w != 0)
}
pub fn calls() -> Vec<Call> {
    hall()
        .calls
        .lock()
        .map_or(vec![], |mut c| std::mem::take(&mut c))
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Left,
    /// The second press of two.
    Twice,
    Right,
    /// On what it has said.
    Answer,
}
/// What a program is told about a press, from its first message to the last.
fn events(press: Press, version: u32) -> &'static [u32] {
    let new = version >= 3;
    match press {
        Press::Left if new => &[WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_USER],
        Press::Left => &[WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP],
        Press::Twice => &[WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        Press::Right if new => &[WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        Press::Right => &[WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP],
        Press::Answer => &[WM_USER + 5],
    }
}
fn packed(event: u32, version: u32, id: u32, at: POINT) -> (WPARAM, LPARAM) {
    if version >= 4 {
        let place = (at.x as u16 as u32) | (at.y as u16 as u32) << 16;
        let what = (event & 0xffff) | (id & 0xffff) << 16;
        (WPARAM(place as usize), LPARAM(what as isize))
    } else {
        (WPARAM(id as usize), LPARAM(event as isize))
    }
}
pub fn press(serial: u64, press: Press) -> bool {
    let known = hall().list.lock().ok();
    let known = known.and_then(|l| l.iter().find(|g| g.serial == serial).cloned());
    let Some(g) = known.filter(|g| g.message != 0) else {
        return false;
    };
    let window = HWND(g.window as i32 as isize);
    let mut at = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut at);
        // Its menu closes by itself only if it may come to the front.
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        events(press, g.version).iter().all(|e| {
            let (w, l) = packed(*e, g.version, g.id, at);
            PostMessageW(window, g.message, w, l).is_ok()
        })
    }
}
/// Where the tray is, for programs that put something next to their icon.
fn place(data: &[u8]) -> isize {
    let what = data.get(4..8).map_or(0, |b| b[0]);
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let pack = |x: i32, y: i32| ((y as u16 as isize) << 16) | x as u16 as isize;
    match what {
        1 => pack(w - 96, h - 56),
        2 => pack(32, 32),
        _ => 0,
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_NCCREATE => {
                let _ = SetPropW(h, w!("Aether.Guests"), HANDLE(1));
            }
            WM_COPYDATA if l.0 != 0 => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.lpData.is_null() || c.cbData > 4096 {
                    return LRESULT(0);
                }
                let data = std::slice::from_raw_parts(c.lpData.cast::<u8>(), c.cbData as usize);
                return LRESULT(match c.dwData {
                    1 => parse(data).is_some_and(|o| receive(hall(), &o)) as isize,
                    3 => place(data),
                    _ => 0,
                });
            }
            // Those who left without a word.
            WM_TIMER => {
                if let Ok(mut list) = hall().list.lock() {
                    let n = list.len();
                    list.retain(|g| IsWindow(HWND(g.window as i32 as isize)).as_bool());
                    if list.len() != n {
                        hall().stamp.fetch_add(1, Ordering::Release);
                    }
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}
/// Holds the place until it is dropped.
pub struct Host(Option<std::thread::JoinHandle<()>>);
impl Host {
    pub fn start() -> Option<Self> {
        let (send, ready) = mpsc::channel();
        let work = move || unsafe {
            let Ok(module) = GetModuleHandleW(None) else {
                return;
            };
            let class = w!("Shell_TrayWnd");
            RegisterClassW(&WNDCLASSW {
                hInstance: module.into(),
                lpfnWndProc: Some(proc),
                lpszClassName: class,
                ..Default::default()
            });
            // Never shown. It is looked for by its class.
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                None,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                module,
                None,
            );
            if h.0 == 0 {
                return;
            }
            let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
            if let Ok(mut w) = hall().window.lock() {
                *w = h.0;
            }
            SetTimer(h, 1, 4000, None);
            let _ = send.send(());
            // Programs that are there already send their icon again.
            let again = RegisterWindowMessageW(w!("TaskbarCreated"));
            let _ = SendNotifyMessageW(HWND_BROADCAST, again, WPARAM(0), LPARAM(0));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                DispatchMessageW(&msg);
            }
        };
        let thread = std::thread::Builder::new().name("Tray".into()).spawn(work);
        let thread = thread.ok()?;
        ready.recv().ok()?;
        Some(Self(Some(thread)))
    }
}
/// Gives the place back, so that Explorer can have it.
pub fn close() {
    let window = hall()
        .window
        .lock()
        .map_or(0, |mut w| std::mem::take(&mut w));
    if window != 0 {
        let _ = unsafe { PostMessageW(HWND(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    if let Ok(mut list) = hall().list.lock() {
        list.clear();
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        close();
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn raw(what: u32, flags: u32) -> Vec<u8> {
        let mut d = vec![0u8; 964];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x3475_3423);
        put(4, what);
        put(8, 956);
        put(12, 77);
        put(16, 5);
        put(20, flags);
        put(24, 1234);
        put(808, 4);
        for (at, text) in [
            (32, "Nhạc\r\nđang phát"),
            (296, "Xong rồi"),
            (812, "Tải về"),
        ] {
            for (i, c) in text.encode_utf16().enumerate() {
                d[at + 2 * i..at + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
            }
        }
        d
    }
    #[test]
    fn orders_are_read_whatever_their_length() {
        let o = parse(&raw(ADD, 0x17)).unwrap();
        assert_eq!((o.window, o.id, o.message, o.version), (77, 5, 1234, 4));
        assert_eq!(
            (line(&o.tip), &*o.text, &*o.title),
            ("Nhạc đang phát".into(), "Xong rồi", "Tải về")
        );
        // Cut anywhere it is refused or read, never more than that.
        let all = raw(ADD, 0x37);
        for n in 0..all.len() {
            let _ = parse(&all[..n]);
        }
        let mut other = all.clone();
        other[0] = 1;
        assert_eq!(parse(&other), None);
        let mut huge = all;
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&huge).is_some());
    }
    #[test]
    fn an_icon_lives_as_long_as_it_is_told() {
        let hall = Hall::default();
        let mut o = parse(&raw(ADD, 7)).unwrap();
        // Nobody has such a window.
        o.window = 0;
        assert!(!receive(&hall, &o));
        let desk = unsafe { GetDesktopWindow() }.0 as u32;
        o.window = desk;
        assert!(receive(&hall, &o) && !receive(&hall, &o));
        o.what = MODIFY;
        o.flags = 0x18;
        o.state = [1, 1];
        assert!(receive(&hall, &o));
        let g = hall.list.lock().unwrap()[0].clone();
        assert!(g.hidden && g.name == "Nhạc đang phát" && g.serial == 1);
        let call = hall.calls.lock().unwrap()[0].clone();
        assert_eq!(
            (&*call.title, &*call.text, call.serial),
            ("Tải về", "Xong rồi", 1)
        );
        // The same number at another window is another icon.
        o.what = DELETE;
        o.id = 6;
        assert!(!receive(&hall, &o));
        o.id = 5;
        assert!(receive(&hall, &o) && hall.list.lock().unwrap().is_empty());
        assert_eq!(hall.stamp.load(Ordering::Relaxed), 3);
    }
    #[test]
    fn a_press_is_told_as_the_program_wants_it() {
        let at = POINT { x: -5, y: 40 };
        assert_eq!(packed(0x202, 0, 9, at), (WPARAM(9), LPARAM(0x202)));
        assert_eq!(
            packed(0x202, 4, 9, at),
            (WPARAM(0x0028_fffb), LPARAM(0x0009_0202))
        );
        assert_eq!(events(Press::Right, 0).last(), Some(&WM_RBUTTONUP));
        assert_eq!(events(Press::Right, 4).last(), Some(&WM_CONTEXTMENU));
        assert_eq!(events(Press::Left, 4).last(), Some(&WM_USER));
    }
}
