//! The right button: what it was pressed on, and what can be done with that.
//! The board only shows it. Everything that acts on a program or on a window of
//! somebody else is here, in one place.
use super::*;
use crate::actions::STORE;
use boards::{About, Item};
use std::path::{Path, PathBuf};
use workspace::desk_store::Key;

#[derive(Clone)]
pub(in super::super) enum Subject {
    Desktop,
    Window(arrange::Owner, String),
    /// A program that stands in the dock, by number.
    Pin(usize),
    /// Its name, and its shortcut, file or name in the Store.
    Program(String, String),
    /// A file, or a folder when the second part is true.
    File(PathBuf, bool),
    /// A network that Windows knows, by name, and whether it is in use.
    Net(String, bool),
    /// What is paired: number, name, and whether it plays now, if it can.
    Gadget(usize, crate::system::Gadget),
    /// Words that are kept, a place to work in, and a message.
    Words(String),
    Desk(usize),
    Note(u64),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Deed {
    Open,
    /// One more window of a program that may be open already.
    Another,
    Admin,
    Pin,
    Where,
    Close,
    /// All windows of the program, and it can be called back.
    Blow,
    /// Left, whole, right, away: the numbers of `arrange::BUTTONS`.
    Place(u8),
    Screen,
    Undo,
    /// One of the windows of a program of the dock.
    Front(u8),
    With,
    Keep,
    Path,
    /// The panel does these itself.
    Copy,
    Cut,
    Name,
    Throw,
    /// A network or a device: use it or not, or have Windows forget it.
    Link,
    Forget,
    /// Kept when the machine is turned off, too. For a place to work in: the windows
    /// that are open now, instead of those it had.
    Save,
    /// Files of the tray that belong to a place from now on.
    Give,
    /// A place is put away: all of its windows, or those that can be opened again are
    /// closed instead.
    Away,
    Part,
    /// Keep the tabs of its browsers.
    Web,
    /// A message: once more in ten minutes, or every one of them as read.
    Later,
    Seen,
}
/// Something that Windows may take its time for, or ask the person about.
fn apart(work: impl FnOnce() + Send + 'static) {
    use windows::Win32::System::Com::*;
    let _ = std::thread::Builder::new()
        .name("Errand".into())
        .spawn(move || unsafe {
            let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            work();
            if ready.is_ok() {
                CoUninitialize();
            }
        });
}
/// The program behind a shortcut. Its arguments would be lost in the dock, and
/// an installer's shortcut names a picture instead of the program.
fn behind(link: &str) -> Option<String> {
    use windows::Win32::System::Com::*;
    let mut path = [0u16; 1024];
    let mut words = [0u16; 1024];
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = shell.cast().ok()?;
        file.Load(&HSTRING::from(link), STGM_READ).ok()?;
        shell.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
        shell.GetArguments(&mut words).ok()?;
    }
    let text = |v: &[u16]| {
        let n = v.iter().position(|c| *c == 0).unwrap_or(v.len());
        String::from_utf16_lossy(&v[..n])
    };
    let path = text(&path);
    let installer = path.to_ascii_lowercase().contains(r"\installer\{");
    (text(&words).trim().is_empty() && !installer && !path.is_empty()).then_some(path)
}
fn key(subject: &Subject, s: &State) -> Option<Key> {
    match subject {
        Subject::Window(o, _) => Key::read(*o),
        Subject::Pin(i) => s.shelf.key(*i).cloned(),
        Subject::Program(_, path) => match path.strip_prefix(STORE) {
            Some(id) => Key::package(id),
            None if path.starts_with(crate::suite::OWN) => Key::own(path),
            None if path.to_ascii_lowercase().ends_with(".lnk") => behind(path).map(Key::at),
            None => Some(Key::at(path.clone())),
        },
        _ => None,
    }
}
/// The file of a program, for the folder it lies in.
fn file(subject: &Subject, s: &State) -> Option<PathBuf> {
    let path = match subject {
        Subject::File(path, _) => return Some(path.clone()),
        Subject::Program(_, path)
            if path.starts_with(STORE) || path.starts_with(crate::suite::OWN) =>
        {
            return None;
        }
        Subject::Program(_, path) if path.to_ascii_lowercase().ends_with(".lnk") => {
            behind(path).unwrap_or_else(|| path.clone())
        }
        Subject::Program(_, path) => path.clone(),
        _ => {
            let key = key(subject, s)?;
            if key.store() {
                return None;
            }
            key.exe
        }
    };
    Some(path.into()).filter(|p: &PathBuf| p.is_file())
}
fn title(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}
/// What the menu, or the page in Start and in Files, says about it.
pub(super) fn about(subject: &Subject, s: &State) -> About {
    let item = |glyph, name: &str, deed| Item(glyph, name.to_owned(), deed);
    let pin = || {
        Some(match s.shelf.holds(&key(subject, s)?)? {
            true => item("\u{e77a}", "Bỏ khỏi dock", Deed::Pin),
            false => item("\u{e718}", "Ghim vào dock", Deed::Pin),
        })
    };
    let place = || file(subject, s).map(|_| item("\u{e838}", "Nơi chứa", Deed::Where));
    let admin = || {
        let own = file(subject, s)?;
        let runs = own.extension()?.eq_ignore_ascii_case("exe");
        runs.then(|| item("\u{e7ef}", "Quyền quản trị", Deed::Admin))
    };
    let mut out = About::default();
    match subject {
        Subject::Desktop => out.desk = true,
        Subject::Window(o, name) => {
            out.title = if s.share {
                "Cửa sổ".into()
            } else {
                name.clone()
            };
            out.places = true;
            out.sign = "\u{e737}";
            let pin = pin();
            if pin.is_some() {
                out.items
                    .push(item("\u{e8a7}", "Mở thêm cửa sổ", Deed::Another));
            }
            out.items.extend(pin);
            if displays::multiple() && o.current() {
                out.items
                    .push(item("\u{e7f4}", "Sang màn hình kia", Deed::Screen));
            }
            if s.weighs(o) {
                out.items.push(item("\u{e9ca}", "Thổi đi", Deed::Blow));
            }
            out.items.push(item("\u{e8bb}", "Đóng", Deed::Close));
        }
        Subject::Pin(i) => {
            out.title = s.shelf.name(*i);
            let open: Vec<_> = s.shelf.windows(*i).filter(|o| o.current()).collect();
            for (n, o) in open.iter().enumerate().take(4) {
                let name = if s.share {
                    format!("Cửa sổ {}", n + 1)
                } else {
                    caption(*o)
                };
                out.items.push(Item("\u{e7c4}", name, Deed::Front(n as u8)));
            }
            let word = if open.is_empty() {
                "Mở"
            } else {
                "Mở thêm cửa sổ"
            };
            out.items.push(item("\u{e8a7}", word, Deed::Another));
            out.items.extend(admin());
            out.items.extend(place());
            out.items.extend(pin());
            if open.first().is_some_and(|o| s.weighs(o)) {
                out.items.push(item("\u{e9ca}", "Thổi đi", Deed::Blow));
            }
        }
        Subject::Program(name, _) => {
            out.title.clone_from(name);
            out.items.push(item("\u{e8a7}", "Mở", Deed::Open));
            out.items.extend(admin());
            out.items.extend(pin());
            out.items.extend(place());
        }
        Subject::Net(name, on) => {
            out.title = if s.share {
                "Mạng".into()
            } else {
                name.clone()
            };
            out.sign = "\u{e701}";
            out.items.push(match on {
                true => item("\u{eb5e}", "Ngắt", Deed::Link),
                false => item("\u{e701}", "Nối", Deed::Link),
            });
            out.items.push(item("\u{e74d}", "Quên mạng", Deed::Forget));
        }
        Subject::Gadget(_, g) => {
            out.title = if s.share {
                "Thiết bị".into()
            } else {
                g.name.clone()
            };
            out.sign = if g.sound { "\u{e7f6}" } else { "\u{e702}" };
            if g.sound {
                let word = if g.on { "Ngắt" } else { "Nối" };
                out.items.push(item("\u{e702}", word, Deed::Link));
            }
            out.items
                .push(item("\u{e74d}", "Bỏ ghép đôi", Deed::Forget));
        }
        Subject::Words(text) => {
            out.title = match s.share {
                true => "Mục đã ẩn".into(),
                false => super::cut(text.trim().lines().next().unwrap_or_default(), 60),
            };
            out.sign = "\u{e8c8}";
            let row = s.clips.iter().find(|e| e.name == *text);
            let kind = row.map_or("", |e| e.kind);
            out.items.push(item("\u{e8c8}", "Chép", Deed::Copy));
            if resources::parse(text).is_some() {
                out.items.push(item("\u{e8a7}", "Mở", Deed::Open));
            }
            let word = if kind.is_empty() || !row.is_some_and(pinned) {
                "Ghim"
            } else {
                "Bỏ ghim"
            };
            out.items.push(item("\u{e718}", word, Deed::Pin));
            if kind != pins::SAVED {
                out.items
                    .push(item("\u{e74e}", "Giữ cả khi tắt máy", Deed::Save));
            }
            out.items.push(item("\u{e74d}", "Bỏ", Deed::Throw));
        }
        Subject::Desk(i) => {
            out.title = s.desks.label(*i);
            out.sign = "\u{e8a9}";
            if s.desks.stands(*i) {
                out.items.push(item("\u{e896}", "Cất", Deed::Away));
                out.items
                    .push(item("\u{e7e8}", "Cất và đóng để trả RAM", Deed::Part));
            }
            out.items.push(item("\u{e8a7}", "Gọi lại", Deed::Open));
            out.items.push(item("\u{e74e}", "Lưu đè", Deed::Save));
            out.items.push(item("\u{e8ac}", "Đổi tên", Deed::Name));
            if s.stash.count() > 0 {
                out.items
                    .push(item("\u{e7b8}", "Thêm tệp trong khay", Deed::Give));
            }
            if s.desks.web(*i) {
                out.items
                    .push(item("\u{e774}", "Lưu các phiên web", Deed::Web));
            }
            out.items.push(item("\u{e74d}", "Bỏ", Deed::Throw));
        }
        Subject::Note(id) => {
            let note = s.inbox.note(*id);
            out.title = match note.filter(|_| !s.share) {
                Some(n) => super::cut(n.text.lines().next().unwrap_or_default(), 60),
                None => "Thông báo".into(),
            };
            out.sign = "\u{ea8f}";
            out.items.push(item("\u{e8a7}", "Mở", Deed::Open));
            out.items
                .push(item("\u{e823}", "Nhắc lại sau 10 phút", Deed::Later));
            out.items.push(item("\u{e74d}", "Bỏ", Deed::Throw));
            out.items.push(item("\u{e73e}", "Đã đọc hết", Deed::Seen));
        }
        Subject::File(path, folder) => {
            out.title = if s.share { "Tệp".into() } else { title(path) };
            out.items.push(item("\u{e8a7}", "Mở", Deed::Open));
            if !folder {
                out.items.push(item("\u{e7ac}", "Mở bằng", Deed::With));
            }
            out.items.push(item("\u{e8c8}", "Chép", Deed::Copy));
            out.items.push(item("\u{e8c6}", "Cắt", Deed::Cut));
            out.items.push(item("\u{e8ac}", "Đổi tên", Deed::Name));
            out.items
                .push(item("\u{e74d}", "Bỏ vào thùng rác", Deed::Throw));
            out.items
                .push(item("\u{e7b8}", "Giữ trong khay", Deed::Keep));
            out.items
                .push(item("\u{e71b}", "Chép đường dẫn", Deed::Path));
            out.items
                .push(item("\u{e838}", "Hiện trong Explorer", Deed::Where));
        }
    }
    out
}
fn caption(o: arrange::Owner) -> String {
    let mut text = [0u16; 256];
    let n = unsafe { GetWindowTextW(o.hwnd, &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..n])
}
/// Shows a file in the folder it lies in, already chosen.
fn reveal(path: PathBuf) {
    if crate::suite::open("files", Some(&path)) {
        return;
    }
    apart(move || unsafe {
        let mut list = std::ptr::null_mut();
        let name = HSTRING::from(path.as_os_str());
        if SHParseDisplayName(&name, None, &mut list, 0, None).is_ok() {
            let _ = SHOpenFolderAndSelectItems(list, None, 0);
            windows::Win32::System::Com::CoTaskMemFree(Some(list.cast()));
        }
    });
}
/// Windows shows its own question for both of these.
fn verb(verb: &'static str, path: PathBuf) {
    apart(move || unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from(verb),
            &HSTRING::from(path.as_os_str()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    });
}
/// False when it could not be done, with the reason in the dock.
pub(super) fn perform(subject: &Subject, deed: Deed, bar: HWND, s: &mut State) -> bool {
    let owner = match (subject, deed) {
        (Subject::Pin(i), Deed::Blow) => s.shelf.windows(*i).find(|o| o.current()),
        (Subject::Window(o, _), _) => Some(*o),
        (Subject::Pin(i), Deed::Front(n)) => {
            let mut open = s.shelf.windows(*i).filter(|o| o.current());
            open.nth(n as usize)
        }
        _ => None,
    };
    let owner = owner.filter(|o| o.current() && crate::desktop::allowed(o.hwnd));
    let done = match deed {
        Deed::Undo => s.history.undo(),
        // The panel has a line to the settings of Windows. This has none.
        Deed::Link | Deed::Forget => false,
        Deed::Copy | Deed::Cut | Deed::Name | Deed::Throw => false,
        Deed::Save | Deed::Give | Deed::Later | Deed::Seen | Deed::Web => false,
        Deed::Away | Deed::Part => false,
        Deed::Place(n) => {
            let cmd = arrange::BUTTONS[n as usize % 4];
            owner.is_some_and(|o| s.history.apply(o, cmd))
        }
        Deed::Screen => match owner {
            Some(o) => {
                let word = displays::transfer(&mut s.history, o, true);
                s.notice(word);
                return true;
            }
            None => false,
        },
        // The way the taskbar asks. The program may still say no.
        Deed::Close => owner.is_some_and(|o| unsafe {
            PostMessageW(o.hwnd, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)).is_ok()
        }),
        // It says itself what has become of it.
        Deed::Blow => {
            return owner.is_some_and(|o| s.blow_window(&o));
        }
        Deed::Front(_) => owner.is_some_and(|o| activate(&Action::Window(o.hwnd))),
        Deed::Pin => {
            let word = match key(subject, s) {
                Some(key) => s.shelf.toggle(key),
                None => Err("Không nhận diện được"),
            };
            s.notice(word.unwrap_or_else(|e| e));
            return word.is_ok();
        }
        Deed::Another => {
            let launch = key(subject, s).and_then(|k| s.shelf.launch(&k));
            launch.is_some_and(|l| l.run())
        }
        Deed::Open => match subject {
            Subject::Program(_, path) => open(path, s),
            Subject::File(path, _) => path.to_str().is_some_and(resources::open),
            _ => false,
        },
        Deed::Admin => file(subject, s).is_some_and(|p| {
            verb("runas", p);
            true
        }),
        Deed::With => file(subject, s).is_some_and(|p| {
            verb("openas", p);
            true
        }),
        Deed::Where => file(subject, s).is_some_and(|p| {
            reveal(p);
            true
        }),
        Deed::Keep => {
            let path = file(subject, s).and_then(|p| p.to_str().map(str::to_owned));
            let Some(path) = path else { return false };
            s.keep_files(vec![path]);
            return true;
        }
        Deed::Path => {
            let path = file(subject, s).and_then(|p| p.to_str().map(str::to_owned));
            let done = path.is_some_and(|p| copy(bar, &p).is_ok());
            if done {
                s.notice("Đã chép đường dẫn");
            }
            done
        }
    };
    if !done {
        s.notice("Không làm được việc này");
    }
    done
}
/// Opens a program and remembers that it was used.
pub(super) fn open(path: &str, s: &mut State) -> bool {
    let action = Action::Open(path.to_owned());
    if !activate(&action) {
        return false;
    }
    s.recent.retain(|a| *a != action);
    s.recent.insert(0, action);
    s.recent.truncate(6);
    true
}
/// The picture of one of the apps of Aether, sharp at every size.
pub(in super::super) fn own_art(i: usize, size: i32) -> Result<Layer> {
    ensure!((1..=256).contains(&size), "icon size");
    let mut layer = Layer::new(size, size)?;
    (layer.output()).copy_from_slice(&crate::emblem::app(i, size as usize));
    Ok(layer)
}
/// The picture of a program of the Store, which has no file with an icon in it.
pub(in super::super) fn store_art(path: &str, size: i32) -> Result<Layer> {
    ensure!((1..=256).contains(&size), "icon size");
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let side = size.max(48);
        let picture = item.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)?;
        let made = (|| {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let raw =
                factory.CreateBitmapFromHBITMAP(picture, None, WICBitmapUsePremultipliedAlpha)?;
            scaled_art(&factory, &raw.cast()?, size)
        })();
        let _ = DeleteObject(picture);
        made
    }
}
/// What Windows calls a program of the Store.
pub(in super::super) fn store_name(path: &str) -> Option<String> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = name.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(name.0.cast()));
        text
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_program_can_be_opened_but_not_lost() {
        let s = State::default();
        let root = std::env::var("SystemRoot").unwrap();
        let path = format!(r"{root}\System32\charmap.exe");
        let it = Subject::Program("Bản đồ ký tự".into(), path);
        let about = about(&it, &s);
        assert_eq!(about.title, "Bản đồ ký tự");
        assert_eq!(about.items[0].2, Deed::Open);
        // Without a place to keep them nothing can be pinned.
        assert!(about.items.iter().all(|i| i.2 != Deed::Pin));
        assert!(about.items.iter().any(|i| i.2 == Deed::Admin));
        // A page of the Store has neither a folder nor a way to more rights.
        let it = Subject::Program("Mẫu".into(), format!("{STORE}Fixture_1!App"));
        let about = super::about(&it, &s);
        assert_eq!(about.items.len(), 1);
    }
    #[test]
    fn a_window_that_is_gone_is_left_alone() {
        let mut s = State::default();
        let it = Subject::Window(arrange::Owner::demo(1), "Cũ".into());
        for deed in [Deed::Close, Deed::Place(0), Deed::Pin, Deed::Another] {
            assert!(!perform(&it, deed, HWND(0), &mut s), "{deed:?}");
        }
        assert!(!s.history.available());
        s.share = true;
        assert_eq!(about(&it, &s).title, "Cửa sổ");
    }
}
