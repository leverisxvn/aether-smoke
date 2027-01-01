//! What a folder holds, read on a thread of its own, and the places one goes to
//! most. Opening is left to the same careful path as everywhere in the shell.
use super::*;
use std::{
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Item {
    pub name: String,
    pub folder: bool,
    pub note: String,
    path: PathBuf,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    pub glyph: &'static str,
    pub name: String,
    /// How full a drive is, and what is left of it.
    pub room: Option<(u8, String)>,
    pub path: PathBuf,
}
pub(super) type Read = (PathBuf, Option<Vec<Item>>);
#[derive(Default)]
pub(super) struct Browser {
    pub places: Vec<Place>,
    pub dir: PathBuf,
    pub items: Vec<Item>,
    /// None while it is read, false when Windows does not let us.
    pub ready: Option<bool>,
    pub work: Option<Receiver<Read>>,
    /// When something in it was changed last, as far as is known here.
    pub stamp: Option<std::time::SystemTime>,
}
thread_local! {
    /// Where the person was the last time.
    static LAST: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}
/// Where the panel opens the next time.
pub(super) fn begin(dir: Option<PathBuf>) {
    if dir.is_some() {
        LAST.set(dir);
    }
}
fn places() -> Vec<Place> {
    let names = [
        ("\u{e7f4}", "Màn hình"),
        ("\u{e8a5}", "Tài liệu"),
        ("\u{e896}", "Tải về"),
        ("\u{e8b9}", "Ảnh"),
        ("\u{e8d6}", "Nhạc"),
        ("\u{e714}", "Video"),
    ];
    let mut out: Vec<_> = resources::known()
        .into_iter()
        .zip(names)
        .filter_map(|(path, (glyph, name))| {
            Some(Place {
                glyph,
                name: name.into(),
                room: None,
                path: path?,
            })
        })
        .collect();
    for letter in 'C'..='Z' {
        let root = format!("{letter}:\\");
        if !resources::local(&root) {
            continue;
        }
        let (mut free, mut all) = (0u64, 0u64);
        let name = HSTRING::from(root.as_str());
        let read = unsafe { GetDiskFreeSpaceExW(&name, Some(&mut free), Some(&mut all), None) };
        let room = (read.is_ok() && all > 0).then(|| {
            let used = ((all - free.min(all)) as f64 * 100. / all as f64).round() as u8;
            (used, crate::vitals::bytes(free))
        });
        out.push(Place {
            glyph: "\u{eda2}",
            name: format!("Ổ {letter}"),
            room,
            path: root.into(),
        });
    }
    out
}
fn changed(dir: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(dir).ok()?.modified().ok()
}
fn date(t: std::time::SystemTime) -> String {
    use windows::Win32::{Foundation::FILETIME, Storage::FileSystem::FileTimeToLocalFileTime};
    let since = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let ticks = since.as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    let raw = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut local, mut t) = (FILETIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToLocalFileTime(&raw, &mut local).is_err()
            || windows::Win32::System::Time::FileTimeToSystemTime(&local, &mut t).is_err()
        {
            return String::new();
        }
    }
    format!("{:02}/{:02}/{}", t.wDay, t.wMonth, t.wYear)
}
fn read(dir: &Path) -> Option<Vec<Item>> {
    let rows = drawer::list(Some(dir)).ok()?;
    let item = |(e, size, time): (Entry, u64, Option<std::time::SystemTime>)| {
        let Action::Resource(path) = e.action else {
            return None;
        };
        let folder = e.kind == "Thư mục";
        let day = time.map(date).unwrap_or_default();
        Some(Item {
            note: if folder {
                day
            } else {
                format!("{}   {day}", crate::vitals::bytes(size))
            },
            name: e.name,
            folder,
            path: path.into(),
        })
    };
    Some(rows.into_iter().filter_map(item).collect())
}
impl Item {
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// For a preview.
    pub fn sample(name: &str, folder: bool, note: &str, path: PathBuf) -> Self {
        Self {
            name: name.into(),
            folder,
            note: note.into(),
            path,
        }
    }
}
impl Browser {
    pub fn start() -> Self {
        let places = places();
        // The live test works in a folder of its own.
        let test = std::env::var_os("AETHER_FILES_AT").map(PathBuf::from);
        let last = LAST.with_borrow(Clone::clone).or(test);
        let last = last.filter(|p| p.is_dir());
        let first = || places.first().map(|p| p.path.clone());
        let dir = last.or_else(first).unwrap_or_else(|| "C:\\".into());
        Self {
            places,
            dir,
            ..Default::default()
        }
    }
    /// Reads a folder. The window hears of it when that is done.
    pub fn visit(&mut self, dir: PathBuf, window: HWND) {
        LAST.set(Some(dir.clone()));
        self.dir = dir;
        self.items.clear();
        self.ready = None;
        self.again(window);
    }
    /// Somebody else has changed something in the folder.
    pub fn stale(&self) -> bool {
        self.work.is_none() && self.ready == Some(true) && self.stamp != changed(&self.dir)
    }
    /// Reads the same folder once more. What is known of it stays until then.
    pub fn again(&mut self, window: HWND) {
        let dir = self.dir.clone();
        self.stamp = changed(&dir);
        let (send, work) = std::sync::mpsc::channel();
        self.work = Some(work);
        let window = window.0;
        let _ = std::thread::Builder::new()
            .name("Folder".into())
            .spawn(move || {
                let items = read(&dir);
                let _ = send.send((dir, items));
                unsafe {
                    let _ = PostMessageW(HWND(window), AGAIN, WPARAM(1), LPARAM(0));
                }
            });
    }
    /// True once a folder has been read.
    pub fn collect(&mut self) -> bool {
        let Some((dir, items)) = self.work.as_ref().and_then(|w| w.try_recv().ok()) else {
            return false;
        };
        self.work = None;
        if dir != self.dir {
            return false;
        }
        self.ready = Some(items.is_some());
        self.items = items.unwrap_or_default();
        true
    }
    /// The place whose folder this is, or that it lies in.
    pub fn place(&self) -> Option<usize> {
        let inside = |p: &Place| {
            self.dir
                .starts_with(&p.path)
                .then(|| p.path.as_os_str().len())
        };
        let places = self.places.iter().enumerate();
        places
            .filter_map(|(i, p)| Some((inside(p)?, i)))
            .max()
            .map(|(_, i)| i)
    }
    pub fn title(&self) -> String {
        let named = self.places.iter().find(|p| p.path == self.dir);
        let last = || {
            self.dir
                .file_name()
                .map(|n| crate::words::name(&n.to_string_lossy()))
        };
        named
            .map(|p| p.name.clone())
            .or_else(last)
            .unwrap_or_default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folder_is_read_with_folders_first_and_places_are_told_apart() {
        let dir = std::env::temp_dir().join(format!("aether-folders-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Zeta")).unwrap();
        std::fs::write(dir.join("a.txt"), vec![0; 2048]).unwrap();
        let mut b = Browser::start();
        b.visit(dir.clone(), HWND(0));
        assert_eq!(b.ready, None);
        let end = Instant::now() + Duration::from_secs(5);
        while !b.collect() {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(b.ready, Some(true));
        let names: Vec<_> = b.items.iter().map(|i| (&*i.name, i.folder)).collect();
        assert_eq!(names, [("Zeta", true), ("a.txt", false)]);
        assert!(b.items[1].note.starts_with("2"), "{}", b.items[1].note);
        let place = |path: &str| Place {
            glyph: "",
            name: path.into(),
            room: None,
            path: path.into(),
        };
        b.places = vec![place("C:\\"), place("C:\\Users"), place("D:\\")];
        b.dir = "C:\\Users\\a".into();
        assert_eq!(b.place(), Some(1));
        b.dir = "D:\\".into();
        assert_eq!((b.place(), &*b.title()), (Some(2), "D:\\"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
