//! What starts along with Windows, switched on and off where Windows itself keeps it,
//! as the Task Manager does. The old value is written down before anything changes, so
//! that all of it can be put back. Aether runs as a normal user, and what belongs to
//! the whole machine is only shown.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::{ERROR_SUCCESS, WIN32_ERROR},
        System::{Registry::*, Services::*, SystemInformation::GetSystemTimeAsFileTime},
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// Of this user, of the machine, of its programs of 32 bits.
    Own,
    Machine,
    Machine32,
    /// The folders of the Start menu.
    Folder,
    Shared,
}
const PLACES: [Place; 5] = [
    Place::Own,
    Place::Machine,
    Place::Machine32,
    Place::Folder,
    Place::Shared,
];
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const ALLOWED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";

/// Tests have a branch of their own and never see what this user has.
fn test() -> Option<String> {
    std::env::var("AETHER_STARTUP_TEST").ok()
}
/// Where keys and folders are: those of Windows, or those of a test.
struct Ground(Option<String>);
impl Ground {
    fn root(&self, shared: bool, path: &str) -> (HKEY, String) {
        match &self.0 {
            Some(t) => {
                let side = if shared { "Machine" } else { "User" };
                (HKEY_CURRENT_USER, format!(r"{t}\{side}\{path}"))
            }
            None if shared => (HKEY_LOCAL_MACHINE, path.into()),
            None => (HKEY_CURRENT_USER, path.into()),
        }
    }
    fn source(&self, place: Place) -> Option<(HKEY, String)> {
        Some(match place {
            Place::Own => self.root(false, RUN),
            Place::Machine => self.root(true, RUN),
            Place::Machine32 => self.root(true, RUN32),
            _ => return None,
        })
    }
    fn switch(&self, place: Place) -> (HKEY, String) {
        let leaf = match place {
            Place::Own | Place::Machine => "Run",
            Place::Machine32 => "Run32",
            Place::Folder | Place::Shared => "StartupFolder",
        };
        let own = matches!(place, Place::Own | Place::Folder);
        self.root(!own, &format!("{ALLOWED}{leaf}"))
    }
    fn folder(&self, place: Place) -> Option<PathBuf> {
        let base = match (place, &self.0) {
            (Place::Folder | Place::Shared, Some(_)) => return None,
            (Place::Folder, None) => "APPDATA",
            (Place::Shared, None) => "ProgramData",
            _ => return None,
        };
        let rest = r"Microsoft\Windows\Start Menu\Programs\Startup";
        Some(PathBuf::from(std::env::var_os(base)?).join(rest))
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
impl Key {
    fn open((root, path): &(HKEY, String)) -> Option<Self> {
        let mut key = HKEY::default();
        let read = KEY_READ | KEY_WOW64_64KEY;
        let done = unsafe { RegOpenKeyExW(*root, &HSTRING::from(path), 0, read, &mut key) };
        (done == ERROR_SUCCESS).then_some(Self(key))
    }
    fn write((root, path): &(HKEY, String)) -> Option<Self> {
        let mut key = HKEY::default();
        let done = unsafe {
            RegCreateKeyExW(
                *root,
                &HSTRING::from(path),
                0,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE | KEY_WOW64_64KEY,
                None,
                &mut key,
                None,
            )
        };
        (done == ERROR_SUCCESS).then_some(Self(key))
    }
    /// Names with their kind and bytes.
    fn values(&self) -> Vec<(String, u32, Vec<u8>)> {
        let mut out = vec![];
        for i in 0..512 {
            let mut name = [0u16; 512];
            let mut data = vec![0u8; 8192];
            let (mut n, mut size, mut kind) = (name.len() as u32, data.len() as u32, 0);
            let done: WIN32_ERROR = unsafe {
                RegEnumValueW(
                    self.0,
                    i,
                    PWSTR(name.as_mut_ptr()),
                    &mut n,
                    None,
                    Some(&mut kind),
                    Some(data.as_mut_ptr()),
                    Some(&mut size),
                )
            };
            if done == windows::Win32::Foundation::ERROR_NO_MORE_ITEMS {
                break;
            }
            if done == ERROR_SUCCESS {
                data.truncate(size as usize);
                out.push((String::from_utf16_lossy(&name[..n as usize]), kind, data));
            }
        }
        out
    }
    fn value(&self, name: &str) -> Option<Vec<u8>> {
        self.values()
            .into_iter()
            .find(|v| v.0.eq_ignore_ascii_case(name))
            .map(|v| v.2)
    }
    fn set(&self, name: &str, data: Option<&[u8]>) -> bool {
        let name = HSTRING::from(name);
        let done = unsafe {
            match data {
                Some(d) => RegSetValueExW(self.0, &name, 0, REG_BINARY, Some(d)),
                None => RegDeleteValueW(self.0, &name),
            }
        };
        done == ERROR_SUCCESS
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub place: Place,
    /// Its name there, and what people call it.
    pub key: String,
    pub name: String,
    /// The program that it belongs to, as the ledger calls it.
    pub app: String,
    pub on: bool,
    /// Why it cannot be changed here.
    pub fixed: Option<&'static str>,
    /// Its program is not there any more.
    pub gone: bool,
    /// What is to be run: a command line, or a file of the Start menu.
    pub line: String,
}
/// What protects the machine, or lets its games start, stays as it is.
const GUARDS: [&str; 6] = [
    "securityhealth",
    "windowsdefender",
    "riot vanguard",
    "vanguard",
    "vgtray",
    "faceit",
];
fn fixed(place: Place, key: &str) -> Option<&'static str> {
    let key = key.to_lowercase();
    if GUARDS.iter().any(|g| key.starts_with(g)) {
        return Some("Giữ để bảo vệ máy và game");
    }
    let shared = matches!(place, Place::Machine | Place::Machine32 | Place::Shared);
    shared.then_some("Cần quyền quản trị")
}
/// An even number at the beginning means yes. Without any it means yes as well.
fn allowed(value: Option<&[u8]>) -> bool {
    value.and_then(|v| v.first()).is_none_or(|n| n & 1 == 0)
}
/// The program in a command line.
pub fn program(line: &str) -> Option<PathBuf> {
    let line = expand(line.trim());
    if let Some(rest) = line.strip_prefix('"') {
        return rest.split('"').next().map(PathBuf::from);
    }
    // Without quotes the name may have blanks in it.
    let low = line.to_ascii_lowercase();
    let end = low.find(".exe").map(|n| n + 4);
    let end = end.or(line.find(' ')).unwrap_or(line.len());
    line.get(..end).map(PathBuf::from)
}
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut parts = text.split('%');
    out.push_str(parts.next().unwrap_or(""));
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(v), Some(rest)) => {
                out.push_str(&v);
                out.push_str(rest);
            }
            (_, rest) => {
                out.push('%');
                out.push_str(name);
                if let Some(rest) = rest {
                    out.push('%');
                    out.push_str(rest);
                }
            }
        }
    }
    out
}
fn text(data: &[u8]) -> String {
    let wide: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&wide)
}
/// Names in there are made for machines: electron.app.Notion, or with a number behind.
fn plain(key: &str) -> String {
    let key = key.strip_suffix(".lnk").unwrap_or(key);
    let key = key.split("_").next().filter(|k| k.len() > 3).unwrap_or(key);
    let dots = key.split('.').count();
    let last = key.rsplit('.').next().unwrap_or(key);
    let name = if dots > 2 && last.len() > 2 {
        last
    } else {
        key
    };
    let mut c = name.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
fn ground() -> Ground {
    Ground(test())
}
/// Everything that Windows starts at the beginning, what is on first.
pub fn list() -> Vec<Item> {
    listed(&ground())
}
fn listed(g: &Ground) -> Vec<Item> {
    let mut out = vec![];
    for place in PLACES {
        let switches = Key::open(&g.switch(place)).map_or(vec![], |k| k.values());
        let state = |key: &str| {
            let one = switches.iter().find(|v| v.0.eq_ignore_ascii_case(key));
            allowed(one.map(|v| v.2.as_slice()))
        };
        let mut add = |key: String, file: Option<PathBuf>, line: String| {
            let path = file.as_deref().unwrap_or(Path::new(""));
            let exe = path.file_name().map(|n| n.to_string_lossy().into_owned());
            let app = crate::ledger::owner(&path.to_string_lossy(), &exe.unwrap_or_default());
            out.push(Item {
                place,
                name: plain(&key),
                on: state(&key),
                fixed: fixed(place, &key),
                // A name alone is looked for by Windows itself.
                gone: path.is_absolute() && !path.exists(),
                line,
                app,
                key,
            });
        };
        if let Some(key) = g.source(place).and_then(|s| Key::open(&s)) {
            for (name, kind, data) in key.values() {
                if !name.is_empty() && (kind == REG_SZ.0 || kind == REG_EXPAND_SZ.0) {
                    let line = text(&data);
                    add(name, program(&line), line);
                }
            }
        }
        let files = g.folder(place).and_then(|f| std::fs::read_dir(f).ok());
        for f in files.into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !name.eq_ignore_ascii_case("desktop.ini") {
                add(name, None, f.path().to_string_lossy().into_owned());
            }
        }
    }
    out.sort_by_key(|i| (!i.on, i.fixed.is_some(), i.name.to_lowercase()));
    out
}

/// Which programs of this login have been opened, one in each line. The last line says
/// that all of them were.
fn begun() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("AetherSmoke/begun"))
}
const ALL: &str = ".";
fn mark(i: &Item) -> String {
    format!("{:?} {}", i.place, i.key.replace(['\r', '\n'], " "))
}
/// What is left to open, after what `said` was opened already.
fn left<'a>(said: &str, list: &'a [Item]) -> Vec<&'a Item> {
    let done: Vec<&str> = said.lines().collect();
    if done.contains(&ALL) {
        return vec![];
    }
    let fresh = |i: &&Item| i.on && !i.gone && !own(i) && !done.contains(&&*mark(i));
    list.iter().filter(fresh).collect()
}
/// Opens what is on, as Explorer does at login. Only for a session without Explorer.
/// With `rest` a second Aether goes on where the first one ended, and opens nothing
/// twice.
pub fn begin(rest: bool) {
    let work = move || {
        use windows::Win32::{
            System::Com::*,
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        // First the desktop, then the others, one after the other.
        std::thread::sleep(std::time::Duration::from_secs(2));
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let book = begun();
        let note = |line: &str| {
            use std::io::Write;
            let file = book.as_ref().and_then(|p| {
                let mut open = std::fs::OpenOptions::new();
                open.create(true).append(true).open(p).ok()
            });
            if let Some(mut file) = file {
                let _ = writeln!(file, "{line}");
            }
        };
        let read = |p: &PathBuf| std::fs::read_to_string(p).ok();
        let said = book.as_ref().filter(|_| rest).and_then(read);
        let list = list();
        for i in left(&said.unwrap_or_default(), &list) {
            // Before it is opened: rather once too few than twice.
            note(&mark(i));
            let (file, rest) = command(i);
            let folder = file.parent().map(HSTRING::from).unwrap_or_default();
            unsafe {
                ShellExecuteW(
                    None,
                    PCWSTR::null(),
                    &HSTRING::from(file.as_path()),
                    &HSTRING::from(rest),
                    &folder,
                    SW_SHOWNORMAL,
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        note(ALL);
        unsafe { CoUninitialize() };
    };
    if !rest && let Some(p) = begun() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::remove_file(p);
    }
    let _ = std::thread::Builder::new()
        .name("Startup".into())
        .spawn(work);
}
/// Aether itself runs already.
fn own(i: &Item) -> bool {
    let line = i.line.to_lowercase();
    [
        "aether shell.exe",
        "aether bar.exe",
        "aether smoke desktop.lnk",
    ]
    .iter()
    .any(|n| line.contains(n))
}
/// The program and what comes after it.
fn command(i: &Item) -> (PathBuf, String) {
    if matches!(i.place, Place::Folder | Place::Shared) {
        return (PathBuf::from(&i.line), String::new());
    }
    let line = expand(i.line.trim());
    let file = program(&line).unwrap_or_default();
    let name = file.to_string_lossy();
    let quoted = if line.starts_with('"') { 2 } else { 0 };
    let rest = line.get(name.len() + quoted..).unwrap_or("").trim();
    (file.clone(), rest.to_owned())
}

/// One change, with what was there before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub at: u64,
    pub place: Place,
    pub key: String,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}
fn book() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("AetherSmoke/undo-v1.json"))
}
fn read(file: &Path) -> Option<Vec<Change>> {
    match std::fs::read(file) {
        Ok(raw) => serde_json::from_slice(&raw).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(vec![]),
        Err(_) => None,
    }
}
fn write(file: &Path, all: &[Change]) -> bool {
    let save = || -> std::io::Result<()> {
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
        let part = file.with_extension("part");
        std::fs::write(&part, serde_json::to_vec_pretty(all)?)?;
        std::fs::rename(&part, file)
    };
    save().is_ok()
}
/// How many changes can be taken back.
pub fn changes() -> usize {
    book().and_then(|f| read(&f)).map_or(0, |c| c.len())
}
pub fn set(item: &Item, on: bool) -> Result<(), &'static str> {
    let book = book().ok_or("Không có chỗ ghi sổ hoàn tác")?;
    set_in(&ground(), &book, item, on)
}
fn set_in(g: &Ground, book: &Path, item: &Item, on: bool) -> Result<(), &'static str> {
    // Asked again, since a list may be old or made by somebody else.
    if let Some(why) = fixed(item.place, &item.key) {
        return Err(why);
    }
    let key = Key::write(&g.switch(item.place)).ok_or("Windows không cho đổi")?;
    let now = unsafe { GetSystemTimeAsFileTime() };
    let mut value = vec![if on { 2 } else { 3 }, 0, 0, 0];
    let time = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
    value.extend(if on { [0; 8] } else { time.to_le_bytes() });
    let before = key.value(&item.key);
    let mut all = read(book).ok_or("Sổ hoàn tác bị hỏng nên không đổi")?;
    let old = all
        .iter()
        .position(|c| c.place == item.place && c.key == item.key);
    // If somebody else has changed it since then, that is where it goes back to.
    let first = match old.map(|i| all.remove(i)) {
        Some(c) if before.as_deref() == Some(&c.after) => c.before,
        _ => before,
    };
    all.push(Change {
        at: time,
        place: item.place,
        key: item.key.clone(),
        before: first,
        after: value.clone(),
    });
    // First the book, then the change. The other way round one could get lost.
    if !write(book, &all) {
        return Err("Không ghi được sổ hoàn tác nên không đổi");
    }
    if key.set(&item.key, Some(&value)) {
        Ok(())
    } else {
        Err("Windows không cho đổi")
    }
}
/// Puts everything back as it was. What somebody else has changed since stays.
/// Returns how many are back and how many are not.
pub fn undo() -> (usize, usize) {
    book().map_or((0, 0), |b| undo_in(&ground(), &b))
}
fn undo_in(g: &Ground, book: &Path) -> (usize, usize) {
    let Some(all) = read(book) else { return (0, 0) };
    let (mut back, mut other, mut left) = (0, 0, vec![]);
    for c in all {
        let Some(key) = Key::write(&g.switch(c.place)) else {
            left.push(c);
            continue;
        };
        let now = key.value(&c.key);
        if now == c.before {
            back += 1;
        } else if now.as_ref() != Some(&c.after) {
            other += 1;
        } else if key.set(&c.key, c.before.as_deref()) {
            back += 1;
        } else {
            left.push(c);
        }
    }
    other += left.len();
    write(book, &left);
    (back, other)
}

/// A service of Windows or of a program: whether it runs, and what is lost without it.
#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: &'static str,
    pub loses: &'static str,
    pub runs: bool,
}
const SERVICES: [(&str, &str, &str); 6] = [
    ("WSearch", "Tìm kiếm", "Tìm tệp trong Windows chậm hơn"),
    ("Spooler", "Máy in", "Không in được, kể cả ra PDF"),
    (
        "Bonjour Service",
        "Bonjour",
        "iTunes và AirPlay không thấy thiết bị",
    ),
    (
        "UltraViewService",
        "UltraViewer",
        "Người khác không vào máy từ xa được",
    ),
    ("WSLService", "WSL", "Linux và Docker không chạy"),
    (
        "DiagTrack",
        "Chẩn đoán",
        "Microsoft không nhận dữ liệu chẩn đoán",
    ),
];
/// Those that this machine has.
pub fn services() -> Vec<Service> {
    unsafe {
        let Ok(all) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) else {
            return vec![];
        };
        let look = |(id, name, loses): (&str, &'static str, &'static str)| {
            let one = OpenServiceW(all, &HSTRING::from(id), SERVICE_QUERY_STATUS).ok()?;
            let mut state = SERVICE_STATUS::default();
            let known = QueryServiceStatus(one, &mut state).is_ok();
            let _ = CloseServiceHandle(one);
            known.then_some(Service {
                name,
                loses,
                runs: state.dwCurrentState == SERVICE_RUNNING,
            })
        };
        let out = SERVICES.into_iter().filter_map(look).collect();
        let _ = CloseServiceHandle(all);
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A branch of the registry and a folder that nobody else uses, gone at the end.
    struct Yard(String, PathBuf);
    impl Yard {
        fn new(name: &str) -> Self {
            let id = format!("{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(format!("aether-startup-{id}"));
            std::fs::create_dir_all(&dir).unwrap();
            Self(format!(r"Software\AetherSmokeTest\{id}"), dir)
        }
        fn ground(&self) -> Ground {
            Ground(Some(self.0.clone()))
        }
        fn run(&self, place: Place, name: &str, line: &str) {
            let key = Key::write(&self.ground().source(place).unwrap()).unwrap();
            let wide: Vec<u8> = line
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            let done =
                unsafe { RegSetValueExW(key.0, &HSTRING::from(name), 0, REG_SZ, Some(&wide)) };
            assert_eq!(done, ERROR_SUCCESS);
        }
    }
    impl Drop for Yard {
        fn drop(&mut self) {
            assert!(self.0.starts_with(r"Software\AetherSmokeTest\"));
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(self.0.as_str())) };
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }
    #[test]
    fn a_second_aether_opens_only_what_the_first_one_did_not() {
        let item = |key: &str, on| Item {
            place: Place::Own,
            key: key.into(),
            name: key.into(),
            app: String::new(),
            on,
            fixed: None,
            gone: false,
            line: format!(r"C:\{key}.exe"),
        };
        let list = [item("One", true), item("Two", true), item("Off", false)];
        let names = |said: &str| {
            let left = left(said, &list);
            left.iter().map(|i| i.key.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(""), ["One", "Two"]);
        assert_eq!(names(&mark(&list[0])), ["Two"]);
        // It was through. What was switched on since then waits for the next login.
        assert!(names(&format!("{}\n.\n", mark(&list[0]))).is_empty());
    }
    #[test]
    fn everything_goes_back_to_what_it_was() {
        let yard = Yard::new("back");
        let g = yard.ground();
        let book = yard.1.join("undo.json");
        yard.run(Place::Own, "Alpha", r#""C:\Nowhere\Alpha.exe" --quiet"#);
        yard.run(Place::Own, "Beta", r"C:\Nowhere\Be ta.exe /min");
        // One was off already, with the time somebody did that.
        let old = [3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
        let switches = Key::write(&g.switch(Place::Own)).unwrap();
        assert!(switches.set("Beta", Some(&old)));
        let get = |name: &str| listed(&g).into_iter().find(|i| i.key == name).unwrap();
        assert!(get("Alpha").on && get("Alpha").gone && !get("Beta").on);
        set_in(&g, &book, &get("Alpha"), false).unwrap();
        set_in(&g, &book, &get("Beta"), true).unwrap();
        assert!(!get("Alpha").on && get("Beta").on);
        // There and back several times is still one change.
        for on in [true, false, true, false] {
            set_in(&g, &book, &get("Alpha"), on).unwrap();
        }
        assert_eq!(read(&book).unwrap().len(), 2);
        assert_eq!(undo_in(&g, &book), (2, 0));
        assert_eq!(switches.value("Alpha"), None);
        assert_eq!(switches.value("Beta").unwrap(), old);
        assert!(read(&book).unwrap().is_empty());
        // What Windows or somebody else has decided since then stays.
        set_in(&g, &book, &get("Alpha"), false).unwrap();
        let other = [6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(switches.set("Alpha", Some(&other)));
        assert_eq!(undo_in(&g, &book), (0, 1));
        assert_eq!(switches.value("Alpha").unwrap(), other);
    }
    #[test]
    fn what_protects_the_machine_is_not_touched() {
        let yard = Yard::new("guard");
        let g = yard.ground();
        let book = yard.1.join("undo.json");
        yard.run(Place::Machine, "Gamma", r"C:\Nowhere\Gamma.exe");
        yard.run(Place::Own, "FACEIT", r"C:\Nowhere\FACEIT.exe");
        yard.run(Place::Own, "Delta", r"C:\Nowhere\Delta.exe");
        for i in listed(&g).iter().filter(|i| i.key != "Delta") {
            assert!(set_in(&g, &book, i, false).is_err());
        }
        assert!(listed(&g).iter().all(|i| i.on) && !book.exists());
        // Without a book nothing is changed.
        std::fs::write(&book, b"broken").unwrap();
        let delta = listed(&g).into_iter().find(|i| i.key == "Delta").unwrap();
        assert!(set_in(&g, &book, &delta, false).is_err());
        assert!(listed(&g).iter().all(|i| i.on));
    }
    #[test]
    fn a_command_line_is_split() {
        let of = |line: &str| {
            command(&Item {
                place: Place::Own,
                key: String::new(),
                name: String::new(),
                app: String::new(),
                on: true,
                fixed: None,
                gone: false,
                line: line.into(),
            })
        };
        let one = (PathBuf::from(r"C:\a b\c.exe"), "-x \"y z\"".to_owned());
        assert_eq!(of(r#""C:\a b\c.exe" -x "y z""#), one);
        assert_eq!(of(r#"C:\a b\c.exe  -x "y z""#), one);
        assert_eq!(of(r"C:\c.exe").1, "");
    }
    #[test]
    fn names_and_lines_are_read() {
        assert_eq!(plain("electron.app.Notion"), "Notion");
        assert_eq!(
            plain("MicrosoftEdgeAutoLaunch_91B3"),
            "MicrosoftEdgeAutoLaunch"
        );
        assert_eq!(plain("Wangle.AI Media"), "Wangle.AI Media");
        assert_eq!(plain("Telegram.lnk"), "Telegram");
        assert_eq!(
            program(r#""C:\a b\c.exe" -x"#).unwrap(),
            Path::new(r"C:\a b\c.exe")
        );
        assert_eq!(
            program(r"C:\a b\c.EXE -x").unwrap(),
            Path::new(r"C:\a b\c.EXE")
        );
        assert!(allowed(None) && allowed(Some(&[6])) && !allowed(Some(&[1])));
        assert!(expand("%SystemRoot%\\x").ends_with("\\x") && expand("5% x") == "5% x");
    }
}
