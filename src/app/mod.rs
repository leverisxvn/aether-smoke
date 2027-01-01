//! The apps of Aether: one small program, one window for each thing that is opened.
//! Files, the machine, papers, pictures, films and recordings, all of the same smoke.
pub use anyhow::{Context, Result};
pub use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub use windows::{
    Win32::{Foundation::*, Graphics::Imaging::*},
    core::{HSTRING, Interface, PCWSTR, w},
};
mod art;
mod book;
mod cinema;
mod clip;
mod count;
mod dir;
mod files;
mod fog;
mod hold;
mod ink;
mod list;
mod look;
mod notes;
mod pen;
mod play;
mod record;
mod reel;
mod serve;
mod shot;
mod stage;
#[allow(dead_code)]
mod sum;
mod tasks;
mod text;
mod zip;

pub use art::Art;
pub use list::Scroll;
pub use pen::*;
pub use stage::*;

/// A folder of Aether for what an app has to remember.
pub fn home() -> Option<PathBuf> {
    let dir = Path::new(&std::env::var_os("LOCALAPPDATA")?).join("AetherSmoke\\apps");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}
/// First it is written beside the old one, then it takes its place. Whatever happens
/// in between, one of the two is whole.
pub fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut near = path.as_os_str().to_owned();
    near.push(format!(".{}.tmp", std::process::id()));
    let near = PathBuf::from(near);
    let write = || {
        use std::io::Write;
        let mut f = std::fs::File::create(&near)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&near, path)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&near);
    })
}
pub fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}
pub fn option(name: &str) -> Option<String> {
    std::env::args().find_map(|a| Some(a.strip_prefix(name)?.strip_prefix('=')?.to_owned()))
}
/// A thread that hands over what it has found and wakes the window.
pub fn aside<T: Send + 'static>(
    window: HWND,
    work: impl FnOnce(&dyn Fn(T) -> bool) + Send + 'static,
) -> std::sync::mpsc::Receiver<T> {
    let (tell, hear) = std::sync::mpsc::channel();
    let window = window.0;
    let _ = std::thread::Builder::new()
        .stack_size(512 << 10)
        .spawn(move || {
            work(&move |found| {
                let sent = tell.send(found).is_ok();
                stage::wake(HWND(window));
                sent
            });
            // The other end is gone now, and that is news as well.
            stage::wake(HWND(window));
        });
    hear
}
/// What a file is, as far as its name tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Picture,
    Film,
    Sound,
    Paper,
    Book,
    Pack,
    Program,
    Other,
}
pub fn kind(name: &str) -> Sort {
    let end = name
        .rsplit_once('.')
        .map_or("", |e| e.1)
        .to_ascii_lowercase();
    match end.as_str() {
        "png" | "jpg" | "jpeg" | "jfif" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "ico"
        | "heic" | "heif" | "avif" | "jxr" | "dng" | "cr2" | "nef" | "arw" => Sort::Picture,
        "mp4" | "mkv" | "mov" | "avi" | "wmv" | "webm" | "m4v" | "mts" | "m2ts" | "3gp" | "mpg" => {
            Sort::Film
        }
        "mp3" | "flac" | "wav" | "m4a" | "aac" | "ogg" | "opus" | "wma" => Sort::Sound,
        "txt" | "md" | "log" | "ini" | "cfg" | "conf" | "json" | "xml" | "yml" | "yaml"
        | "toml" | "csv" | "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "css" | "html" | "htm"
        | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "go" | "sh" | "sql" | "srt" | "vtt"
        | "lua" | "hlsl" | "glsl" | "gitignore" | "lock" => Sort::Paper,
        "pdf" => Sort::Book,
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "cab" | "iso" => Sort::Pack,
        "exe" | "lnk" | "msi" | "url" | "appref-ms" | "scr" => Sort::Program,
        _ => Sort::Other,
    }
}
/// Today the hour, this year the day, and otherwise all of it.
pub fn when(t: std::time::SystemTime) -> String {
    use windows::Win32::System::Time::*;
    let at = |t: std::time::SystemTime| -> Option<SYSTEMTIME> {
        let n = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as u64 / 100
            + 116_444_736_000_000_000;
        let raw = FILETIME {
            dwLowDateTime: n as u32,
            dwHighDateTime: (n >> 32) as u32,
        };
        let (mut there, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        unsafe {
            FileTimeToSystemTime(&raw, &mut there).ok()?;
            SystemTimeToTzSpecificLocalTime(None, &there, &mut here).ok()?;
        }
        Some(here)
    };
    let (Some(t), Some(now)) = (at(t), at(std::time::SystemTime::now())) else {
        return String::new();
    };
    if (t.wYear, t.wMonth, t.wDay) == (now.wYear, now.wMonth, now.wDay) {
        format!("{:02}:{:02}", t.wHour, t.wMinute)
    } else if t.wYear == now.wYear {
        format!(
            "{:02}/{:02} {:02}:{:02}",
            t.wDay, t.wMonth, t.wHour, t.wMinute
        )
    } else {
        format!("{:02}/{:02}/{}", t.wDay, t.wMonth, t.wYear)
    }
}
pub fn main() -> Result<()> {
    use windows::Win32::System::Ole::OleInitialize;
    let mut args = std::env::args().skip(1).filter(|a| !a.starts_with("--"));
    let what = args.next().unwrap_or_default();
    let path = args.next().map(PathBuf::from);
    let demo = flag("--demo");
    unsafe { OleInitialize(None)? };
    let app: Box<dyn App> = match what.as_str() {
        "files" | "" => Box::new(files::Files::new(path, demo)),
        "book" => Box::new(book::Book::new(path, demo)),
        "look" => Box::new(look::Look::new(path, demo)),
        "notes" => Box::new(notes::Notes::new(path, demo)),
        "play" => Box::new(play::Play::new(path, demo)),
        "record" => Box::new(record::Record::new(demo)),
        "sum" => Box::new(count::Count::new(demo)),
        "tasks" => Box::new(tasks::Tasks::new(path, demo)),
        other => anyhow::bail!("no app of this name: {other}"),
    };
    if let Some(to) = option("--portrait") {
        let size = option("--size").unwrap_or("1080x700".into());
        let (w, h) = size.split_once('x').context("size")?;
        let scale: f32 = option("--scale").map_or(Ok(1.25), |s| s.parse())?;
        let size = [w.parse::<f32>()?, h.parse::<f32>()?].map(|n| (n * scale) as usize);
        return stage::portrait(
            app,
            Path::new(&to),
            size,
            scale,
            &option("--then").unwrap_or_default(),
        );
    }
    stage::run(if what.is_empty() { "files" } else { &what }, app)
}
