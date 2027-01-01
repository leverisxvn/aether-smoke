//! What lies in a folder, read the quickest way that Windows has for everybody: one
//! question brings a thousand names with their sizes and times, not one question each.
use super::*;
use rayon::prelude::*;
use windows::Win32::Storage::FileSystem::*;

#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    pub name: &'a [u16],
    pub size: u64,
    /// In the counting of Windows, hundreds of ns since 1601.
    pub time: i64,
    pub marks: u32,
    tag: u32,
}
impl Found<'_> {
    pub fn folder(&self) -> bool {
        self.marks & 0x10 != 0
    }
    /// A door to somewhere else. What is behind it does not lie here. A file that waits
    /// in the cloud has such a mark as well, but it is no door.
    pub fn door(&self) -> bool {
        self.marks & 0x400 != 0 && self.tag & 0x2000_0000 != 0
    }
    /// Only its name is here, the rest is still in the cloud.
    pub fn far(&self) -> bool {
        self.marks & 0x40_0000 != 0
    }
}
/// As much as one answer can hold. Aligned, since numbers lie in it.
const ROOM: usize = 128 << 10;
thread_local! {
    static PAPER: std::cell::Cell<Vec<u64>> = const { std::cell::Cell::new(vec![]) };
}
/// A way that may be longer than 260 letters.
pub fn long(path: &Path) -> HSTRING {
    let s = path.as_os_str().to_string_lossy();
    if s.len() < 240 || s.starts_with(r"\\?\") || !path.is_absolute() {
        return HSTRING::from(path.as_os_str());
    }
    HSTRING::from(match s.strip_prefix(r"\\") {
        Some(far) => format!(r"\\?\UNC\{far}"),
        None => format!(r"\\?\{s}"),
    })
}
pub fn each(path: &Path, mut f: impl FnMut(Found)) -> std::io::Result<()> {
    let mut paper = PAPER.take();
    paper.resize(ROOM / 8, 0);
    let mut run = || -> windows::core::Result<()> {
        unsafe {
            let h = CreateFileW(
                &long(path),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )?;
            let mut end = Ok(());
            loop {
                if let Err(e) = GetFileInformationByHandleEx(
                    h,
                    FileFullDirectoryInfo,
                    paper.as_mut_ptr().cast(),
                    ROOM as u32,
                ) {
                    // No more of them is no fault.
                    if e.code() != ERROR_NO_MORE_FILES.to_hresult() {
                        end = Err(e);
                    }
                    break;
                }
                let mut at = 0;
                loop {
                    let one = paper
                        .as_ptr()
                        .cast::<u8>()
                        .add(at)
                        .cast::<FILE_FULL_DIR_INFO>();
                    let name = std::slice::from_raw_parts(
                        (&raw const (*one).FileName).cast::<u16>(),
                        (*one).FileNameLength as usize / 2,
                    );
                    if !matches!(name, [46] | [46, 46]) {
                        f(Found {
                            name,
                            size: (*one).EndOfFile as u64,
                            time: (*one).LastWriteTime,
                            marks: (*one).FileAttributes,
                            // With such a mark this field says what kind of door it is.
                            tag: (*one).EaSize,
                        });
                    }
                    if (*one).NextEntryOffset == 0 {
                        break;
                    }
                    at += (*one).NextEntryOffset as usize;
                }
            }
            let _ = CloseHandle(h);
            end
        }
    };
    let done = run().map_err(|e| std::io::Error::from_raw_os_error(e.code().0 & 0xffff));
    PAPER.set(paper);
    // An old server may not know this question.
    match done {
        Err(e) if matches!(e.raw_os_error(), Some(1 | 50 | 87 | 124)) => plainly(path, f),
        other => other,
    }
}
fn plainly(path: &Path, mut f: impl FnMut(Found)) -> std::io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    for e in std::fs::read_dir(path)?.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let name: Vec<u16> = e.file_name().encode_wide().collect();
        f(Found {
            name: &name,
            size: m.file_size(),
            time: m.last_write_time() as i64,
            marks: m.file_attributes(),
            tag: u32::MAX,
        });
    }
    Ok(())
}
/// Hands for work on the disk. They come for one job and are gone after it, and they
/// let everybody else go first.
pub fn crew<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    use windows::Win32::System::Threading::*;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(
            std::thread::available_parallelism()
                .map_or(4, |n| n.get())
                .clamp(4, 32),
        )
        // Folders lie deep in folders. This much is only promised, not taken.
        .stack_size(4 << 20)
        .start_handler(|_| unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        })
        .build();
    match pool {
        Ok(p) => p.install(work),
        Err(_) => work(),
    }
}
/// All that lies in a folder and below it.
pub fn weight(dir: &Path, stop: &(dyn Fn() -> bool + Sync)) -> u64 {
    let (mut sum, mut deeper) = (0, vec![]);
    let _ = each(dir, |f| {
        if f.door() {
        } else if f.folder() {
            deeper.push(dir.join(String::from_utf16_lossy(f.name)));
        } else if !f.far() {
            sum += f.size;
        }
    });
    if stop() {
        return sum;
    }
    match &deeper[..] {
        [] => sum,
        [one] => sum + weight(one, stop),
        all => sum + all.par_iter().map(|d| weight(d, stop)).sum::<u64>(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn names(dir: &Path) -> Vec<(String, u64, bool)> {
        let mut out = vec![];
        each(dir, |f| {
            out.push((String::from_utf16_lossy(f.name), f.size, f.folder()))
        })
        .unwrap();
        out.sort();
        out
    }
    #[test]
    fn it_finds_what_the_slow_way_finds() {
        let dir = std::env::temp_dir().join(format!("aether-dir-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("trong/rất sâu")).unwrap();
        // More than one answer can hold.
        for i in 0..1500 {
            std::fs::write(
                dir.join(format!("một cái tên khá dài để đầy trang {i}.txt")),
                vec![0; i % 7],
            )
            .unwrap();
        }
        std::fs::write(dir.join("trong/rất sâu/x"), [0; 100]).unwrap();
        let mut slow: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    e.metadata().unwrap(),
                )
            })
            .map(|(n, m)| (n, if m.is_dir() { 0 } else { m.len() }, m.is_dir()))
            .collect();
        slow.sort();
        let quick = names(&dir);
        let all: u64 = slow.iter().map(|s| s.1).sum();
        let sum = weight(&dir, &|| false);
        let none = each(&dir.join("không có"), |_| {});
        let mut old = vec![];
        plainly(&dir, |f| {
            old.push((
                String::from_utf16_lossy(f.name),
                if f.folder() { 0 } else { f.size },
                f.folder(),
            ))
        })
        .unwrap();
        old.sort();
        // A name of more than 260 letters.
        let far = dir
            .join("a".repeat(120))
            .join("b".repeat(120))
            .join("c".repeat(60));
        std::fs::create_dir_all(PathBuf::from(format!(r"\\?\{}", far.display()))).unwrap();
        let deep = each(&far, |_| {});
        std::fs::remove_dir_all(PathBuf::from(format!(r"\\?\{}", dir.display()))).unwrap();
        assert!(quick == slow && old == slow);
        assert_eq!(sum, all + 100);
        assert_eq!(none.unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert!(deep.is_ok());
    }
    /// Only counts and times come out of this, no names.
    #[test]
    #[ignore = "reads all folders of this user twice"]
    fn how_quick_it_is() {
        fn one(dir: &Path) -> (u64, u64) {
            let Ok(all) = std::fs::read_dir(dir) else {
                return (0, 0);
            };
            use std::os::windows::fs::MetadataExt;
            let (mut n, mut sum, mut deeper) = (0, 0, vec![]);
            for e in all.flatten() {
                let Ok(m) = e.metadata() else { continue };
                n += 1;
                if m.file_attributes() & 0x400 != 0 {
                } else if m.is_dir() {
                    deeper.push(e.path());
                } else {
                    sum += m.len();
                }
            }
            let below: Vec<_> = deeper.par_iter().map(|d| one(d)).collect();
            below.iter().fold((n, sum), |a, b| (a.0 + b.0, a.1 + b.1))
        }
        let home = PathBuf::from(std::env::var("USERPROFILE").unwrap());
        // The first round only warms what Windows remembers.
        weight(&home, &|| false);
        for _ in 0..2 {
            let t = Instant::now();
            let (n, a) = crew(|| one(&home));
            let slow = t.elapsed();
            let t = Instant::now();
            let b = crew(|| weight(&home, &|| false));
            let quick = t.elapsed();
            println!(
                "{n} files: plain {slow:?}, quick {quick:?}, same within {:.2}%",
                (a as f64 / b as f64 - 1.) * 100.
            );
        }
    }
}
