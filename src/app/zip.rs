//! Zips. Everything is cut into pieces of a megabyte, and all threads press them at
//! once; in the file they lie one after the other as if one had done it alone.
use super::*;
use flate2::{Compress, Compression, FlushCompress, Status, read::DeflateDecoder};
use rayon::prelude::*;
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

const PIECE: usize = 1 << 20;
const BIG: u64 = 0xffff_ffff;

#[derive(Clone, Debug, Default)]
struct Entry {
    name: String,
    path: PathBuf,
    folder: bool,
    time: u32,
    crc: u32,
    raw: u64,
    /// As it was when the folder was read.
    size: u64,
    packed: u64,
    at: u64,
    /// 0 as it is, 8 pressed.
    how: u16,
    /// Too large for the old numbers.
    wide: bool,
    locked: bool,
}
/// The old way to write a time: two seconds, minutes, hours, and the day since 1980.
fn stamp(t: i64) -> u32 {
    use windows::Win32::System::Time::*;
    let raw = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let (mut there, mut s) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&raw, &mut there).is_err()
            || SystemTimeToTzSpecificLocalTime(None, &there, &mut s).is_err()
            || s.wYear < 1980
        {
            return 0x0021_0000;
        }
    }
    let day = (s.wYear as u32 - 1980) << 9 | (s.wMonth as u32) << 5 | s.wDay as u32;
    day << 16 | (s.wHour as u32) << 11 | (s.wMinute as u32) << 5 | (s.wSecond as u32 / 2)
}
fn walk(dir: &Path, base: &str, out: &mut Vec<Entry>) -> std::io::Result<()> {
    let mut deeper = vec![];
    dir::each(dir, |f| {
        if f.door() {
            return;
        }
        let name = String::from_utf16_lossy(f.name);
        let one = Entry {
            path: dir.join(&name),
            name: format!("{base}{name}{}", if f.folder() { "/" } else { "" }),
            folder: f.folder(),
            time: stamp(f.time),
            raw: f.size,
            ..Default::default()
        };
        if one.folder {
            deeper.push((one.path.clone(), one.name.clone()));
        }
        out.push(one);
    })?;
    for (d, n) in deeper {
        walk(&d, &n, out)?;
    }
    Ok(())
}
struct Piece {
    entry: usize,
    /// Which megabyte of the file.
    at: u64,
    from: Option<Arc<File>>,
    raw: Vec<u8>,
    packed: Vec<u8>,
    crc: crc32fast::Hasher,
    last: bool,
}
/// Reads one piece. A file that changes in the meantime is told, not packed in halves.
fn fetch(p: &mut Piece, e: &Entry) -> Result<()> {
    use std::os::windows::fs::FileExt;
    if e.folder {
        return Ok(());
    }
    let from = match p.from.take() {
        Some(f) => f,
        None => Arc::new(File::open(&e.path)?),
    };
    let whole = if p.last {
        e.size - p.at * PIECE as u64
    } else {
        PIECE as u64
    } as usize;
    // One more than there should be, to see whether it grew.
    p.raw = vec![0; whole + p.last as usize];
    let mut n = 0;
    while n < p.raw.len() {
        match from.seek_read(&mut p.raw[n..], p.at * PIECE as u64 + n as u64)? {
            0 => break,
            more => n += more,
        }
    }
    anyhow::ensure!(n == whole, "it changed while it was read");
    p.raw.truncate(n);
    Ok(())
}
fn press(p: &mut Piece) {
    p.crc.update(&p.raw);
    let mut c = Compress::new(Compression::new(5), false);
    p.packed = Vec::with_capacity(p.raw.len() / 2 + 64);
    let how = if p.last {
        FlushCompress::Finish
    } else {
        FlushCompress::Sync
    };
    loop {
        let done = c.total_in() as usize;
        match c.compress_vec(&p.raw[done..], &mut p.packed, how) {
            Ok(Status::StreamEnd) => break,
            Ok(_)
                if !p.last
                    && c.total_in() as usize == p.raw.len()
                    && p.packed.len() < p.packed.capacity() =>
            {
                break;
            }
            Ok(_) => p.packed.reserve(p.raw.len() / 2 + 64),
            Err(_) => break,
        }
    }
}
fn two(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}
fn four(v: u32) -> [u8; 4] {
    v.to_le_bytes()
}
fn heading(e: &Entry, central: bool) -> Vec<u8> {
    // The heading before a file is written twice and must be as long both times.
    let wide = e.wide || central && e.at >= BIG;
    let mut out = vec![];
    out.extend(if central {
        *b"PK\x01\x02"
    } else {
        *b"PK\x03\x04"
    });
    let need = if wide { 45 } else { 20 };
    if central {
        out.extend(two(need));
    }
    out.extend(two(need));
    // The name is UTF-8.
    out.extend(two(0x0800));
    out.extend(two(e.how));
    out.extend(four(e.time));
    out.extend(four(e.crc));
    let small = |v: u64| if wide { u32::MAX } else { v as u32 };
    out.extend(four(small(e.packed)));
    out.extend(four(small(e.raw)));
    out.extend(two(e.name.len() as u16));
    let mut extra = vec![];
    if wide {
        extra.extend(two(1));
        extra.extend(two(if central { 24 } else { 16 }));
        extra.extend(e.raw.to_le_bytes());
        extra.extend(e.packed.to_le_bytes());
        if central {
            extra.extend(e.at.to_le_bytes());
        }
    }
    out.extend(two(extra.len() as u16));
    if central {
        out.extend([0; 6]);
        out.extend(four(if e.folder { 0x10 } else { 0x20 }));
        out.extend(four(small(e.at)));
    }
    out.extend(e.name.as_bytes());
    out.extend(extra);
    out
}
/// How much lies in all of these.
pub fn heft(list: &[PathBuf]) -> u64 {
    let one = |p: &PathBuf| match std::fs::metadata(p) {
        Ok(m) if m.is_dir() => dir::crew(|| dir::weight(p, &|| false)),
        Ok(m) => m.len(),
        Err(_) => 0,
    };
    list.iter().map(one).sum()
}
/// All of these into a new zip beside them. It has its name only when it is whole.
pub fn close(
    list: &[PathBuf],
    done: &AtomicU64,
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<PathBuf> {
    let first = list.first().context("nothing")?;
    let dir = first.parent().context("parent")?;
    let name = match list {
        [one] if one.is_dir() => one.file_name(),
        [one] => one.file_stem(),
        _ => dir.file_name(),
    };
    let stem = name.map_or("Aether".into(), |n| n.to_string_lossy().into_owned());
    let near = free(dir, &format!(".{stem}.{}", std::process::id()), ".tmp");
    let run = || {
        dir::crew(|| pack(list, &near, done, stop))?;
        let to = free(dir, &stem, ".zip");
        std::fs::rename(&near, &to)?;
        Ok(to)
    };
    run().inspect_err(|_| {
        let _ = std::fs::remove_file(&near);
    })
}
/// Packs these files and folders. `done` counts the bytes that have been read.
pub fn pack(
    list: &[PathBuf],
    to: &Path,
    done: &AtomicU64,
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<()> {
    let mut all = vec![];
    for p in list {
        let m = std::fs::symlink_metadata(p)?;
        use std::os::windows::fs::MetadataExt;
        let name = p
            .file_name()
            .context("name")?
            .to_string_lossy()
            .into_owned();
        all.push(Entry {
            path: p.clone(),
            name: if m.is_dir() {
                format!("{name}/")
            } else {
                name.clone()
            },
            folder: m.is_dir(),
            time: stamp(m.last_write_time() as i64),
            raw: if m.is_dir() { 0 } else { m.len() },
            ..Default::default()
        });
        if m.is_dir() {
            walk(p, &format!("{name}/"), &mut all)?;
        }
    }
    for e in &mut all {
        // What has been pressed once does not get smaller.
        let hard = matches!(
            kind(&e.name),
            Sort::Film | Sort::Sound | Sort::Pack | Sort::Picture
        ) && !e.name.to_lowercase().ends_with(".bmp");
        e.how = if e.folder || hard || e.raw == 0 { 0 } else { 8 };
        (e.size, e.raw) = (e.raw, 0);
        e.wide = e.size > BIG - (64 << 20);
    }
    let mut out = BufWriter::with_capacity(
        PIECE,
        File::options().write(true).create_new(true).open(to)?,
    );
    let mut place = 0u64;
    // So many pieces are in memory at once.
    let most = rayon::current_num_threads() * 3;
    let (mut entry, mut at) = (0, 0u64);
    let mut open: Option<Arc<File>> = None;
    let mut begun = false;
    let mut sums: Vec<crc32fast::Hasher> = all.iter().map(|_| crc32fast::Hasher::new()).collect();
    let mut patch = vec![];
    while entry < all.len() {
        let mut pieces: Vec<Piece> = vec![];
        // Small files count less: more of them are taken at once.
        let mut room = most as f32;
        while room > 0. && entry < all.len() {
            let e = &all[entry];
            let last = (at + 1) * PIECE as u64 >= e.size;
            if at == 0 && !last {
                open = Some(Arc::new(File::open(&e.path)?));
            }
            pieces.push(Piece {
                entry,
                at,
                from: open.clone(),
                raw: vec![],
                packed: vec![],
                crc: Default::default(),
                last,
            });
            room -= if at == 0 && last {
                (e.size as f32 / PIECE as f32).max(0.05)
            } else {
                1.
            };
            if last {
                (open, entry, at) = (None, entry + 1, 0);
            } else {
                at += 1;
            }
        }
        anyhow::ensure!(!stop(), "stopped");
        pieces.par_iter_mut().try_for_each(|p| -> Result<()> {
            fetch(p, &all[p.entry])?;
            done.fetch_add(p.raw.len() as u64, Relaxed);
            if all[p.entry].how == 8 {
                press(p);
            } else {
                p.crc.update(&p.raw);
            }
            Ok(())
        })?;
        for p in pieces {
            let e = &mut all[p.entry];
            if !begun {
                e.at = place;
                let head = heading(e, false);
                out.write_all(&head)?;
                place += head.len() as u64;
                begun = true;
            }
            let bytes = if e.how == 8 { &p.packed } else { &p.raw };
            out.write_all(bytes)?;
            place += bytes.len() as u64;
            e.packed += bytes.len() as u64;
            e.raw += p.raw.len() as u64;
            sums[p.entry].combine(&p.crc);
            if p.last {
                anyhow::ensure!(e.wide || e.packed < BIG, "too large");
                e.crc = sums[p.entry].clone().finalize();
                patch.push(p.entry);
                begun = false;
            }
        }
    }
    let start = place;
    for e in &all {
        let head = heading(e, true);
        out.write_all(&head)?;
        place += head.len() as u64;
    }
    let long = place - start;
    let n = all.len() as u64;
    if n >= 0xffff || start >= BIG || long >= BIG {
        out.write_all(b"PK\x06\x06")?;
        out.write_all(&44u64.to_le_bytes())?;
        out.write_all(&[45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0])?;
        for v in [n, n, long, start] {
            out.write_all(&v.to_le_bytes())?;
        }
        out.write_all(b"PK\x06\x07\0\0\0\0")?;
        out.write_all(&place.to_le_bytes())?;
        out.write_all(&four(1))?;
    }
    out.write_all(b"PK\x05\x06\0\0\0\0")?;
    let few = (n.min(0xffff)) as u16;
    out.write_all(&[two(few), two(few)].concat())?;
    out.write_all(&four(long.min(BIG) as u32))?;
    out.write_all(&four(start.min(BIG) as u32))?;
    out.write_all(&[0, 0])?;
    out.flush()?;
    // Now that all sums are known they are written into the headings.
    let mut f = out.into_inner().map_err(|e| anyhow::anyhow!("{e}"))?;
    for i in patch.into_iter().filter(|i| !all[*i].folder) {
        let e = &all[i];
        f.seek(SeekFrom::Start(e.at))?;
        f.write_all(&heading(e, false))?;
    }
    f.sync_all()?;
    Ok(())
}
fn num(b: &[u8], at: usize, n: usize) -> u64 {
    b.get(at..at + n)
        .map_or(0, |b| b.iter().rev().fold(0, |v, b| v << 8 | *b as u64))
}
fn list(f: &mut File) -> Result<Vec<Entry>> {
    let long = f.seek(SeekFrom::End(0))?;
    let from = long.saturating_sub(66_000);
    f.seek(SeekFrom::Start(from))?;
    let mut tail = vec![];
    f.read_to_end(&mut tail)?;
    let end = tail
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .context("no zip")?;
    let (mut n, mut size, mut start) = (
        num(&tail, end + 10, 2),
        num(&tail, end + 12, 4),
        num(&tail, end + 16, 4),
    );
    if (n == 0xffff || size == BIG || start == BIG)
        && end >= 20
        && &tail[end - 20..end - 16] == b"PK\x06\x07"
    {
        f.seek(SeekFrom::Start(num(&tail, end - 12, 8)))?;
        let mut head = [0; 56];
        f.read_exact(&mut head)?;
        anyhow::ensure!(&head[..4] == b"PK\x06\x06", "zip64");
        (n, size, start) = (num(&head, 32, 8), num(&head, 40, 8), num(&head, 48, 8));
    }
    anyhow::ensure!(size <= 1 << 30 && start + size <= long, "bad list");
    f.seek(SeekFrom::Start(start))?;
    let mut raw = vec![0; size as usize];
    f.read_exact(&mut raw)?;
    let mut all = vec![];
    let mut b = &raw[..];
    for _ in 0..n {
        anyhow::ensure!(b.len() >= 46 && &b[..4] == b"PK\x01\x02", "bad entry");
        let [name, extra, note] = [28, 30, 32].map(|at| num(b, at, 2) as usize);
        let whole = 46 + name + extra + note;
        anyhow::ensure!(b.len() >= whole, "bad entry");
        let text = &b[46..46 + name];
        let mut e = Entry {
            name: match std::str::from_utf8(text) {
                Ok(s) => s.into(),
                Err(_) => old(text),
            },
            locked: num(b, 8, 2) & 1 != 0,
            how: num(b, 10, 2) as u16,
            time: num(b, 12, 4) as u32,
            crc: num(b, 16, 4) as u32,
            packed: num(b, 20, 4),
            raw: num(b, 24, 4),
            at: num(b, 42, 4),
            ..Default::default()
        };
        let mut x = &b[46 + name..46 + name + extra];
        while x.len() >= 4 {
            let (id, n) = (num(x, 0, 2), num(x, 2, 2) as usize);
            if id == 1 {
                let mut at = 4;
                for v in [&mut e.raw, &mut e.packed, &mut e.at] {
                    if *v == BIG {
                        *v = num(x, at, 8);
                        at += 8;
                    }
                }
            }
            x = x.get(4 + n..).unwrap_or(&[]);
        }
        e.name = e.name.replace('\\', "/");
        e.folder = e.name.ends_with('/');
        all.push(e);
        b = &b[whole..];
    }
    Ok(all)
}
/// Names from the time before UTF-8, in the letters of this Windows.
fn old(b: &[u8]) -> String {
    use windows::Win32::Globalization::*;
    let mut out = vec![0u16; b.len() * 2 + 2];
    let n = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            b,
            Some(&mut out),
        )
    };
    String::from_utf16_lossy(&out[..n.max(0) as usize])
}
/// Where a name leads below `into`. A zip can lie: nothing gets out of the folder.
fn safe(into: &Path, name: &str) -> Option<PathBuf> {
    let mut to = into.to_path_buf();
    let mut any = false;
    for part in name.split('/').filter(|p| !p.is_empty() && *p != ".") {
        let clean = part.trim_end_matches([' ', '.']);
        if part == ".." || clean.is_empty() || !clean.chars().all(crate::haul::allowed) {
            return None;
        }
        to.push(clean);
        any = true;
    }
    any.then_some(to)
}
pub fn unpack(
    from: &Path,
    into: &Path,
    done: &AtomicU64,
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<()> {
    let all = list(&mut File::open(from)?)?;
    anyhow::ensure!(
        all.iter().all(|e| !e.locked && matches!(e.how, 0 | 8)),
        "another kind of zip"
    );
    let places: Vec<(PathBuf, &Entry)> = all
        .iter()
        .map(|e| Some((safe(into, &e.name)?, e)))
        .collect::<Option<_>>()
        .context("a name leads outside")?;
    let whole: u64 = all.iter().map(|e| e.raw).sum();
    let mut free = 0;
    unsafe {
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        GetDiskFreeSpaceExW(
            &HSTRING::from(into.as_os_str()),
            Some(&mut free),
            None,
            None,
        )?;
    }
    anyhow::ensure!(whole < free.saturating_sub(256 << 20), "no room");
    // Where it came from stays with everything that was in it. Windows warns by that.
    let zone = |p: &Path| {
        let mut n = p.as_os_str().to_owned();
        n.push(":Zone.Identifier");
        PathBuf::from(n)
    };
    let mark = std::fs::read(zone(from)).ok();
    for (p, e) in &places {
        std::fs::create_dir_all(if e.folder {
            p
        } else {
            p.parent().context("parent")?
        })?;
    }
    places
        .par_iter()
        .filter(|p| !p.1.folder)
        .try_for_each(|(to, e)| -> Result<()> {
            anyhow::ensure!(!stop(), "stopped");
            let mut f = File::open(from)?;
            f.seek(SeekFrom::Start(e.at))?;
            let mut head = [0; 30];
            f.read_exact(&mut head)?;
            anyhow::ensure!(&head[..4] == b"PK\x03\x04", "bad heading");
            f.seek(SeekFrom::Current(
                (num(&head, 26, 2) + num(&head, 28, 2)) as i64,
            ))?;
            let body = BufReader::with_capacity(128 << 10, f.take(e.packed));
            let mut body: Box<dyn Read> = if e.how == 8 {
                Box::new(DeflateDecoder::new(body))
            } else {
                Box::new(body)
            };
            let mut out = File::options().write(true).create_new(true).open(to)?;
            let (mut crc, mut n) = (crc32fast::Hasher::new(), 0);
            let mut part = vec![0; 256 << 10];
            loop {
                let got = body.read(&mut part)?;
                if got == 0 {
                    break;
                }
                n += got as u64;
                // It says how large it will be. More than that is a trap.
                anyhow::ensure!(n <= e.raw && !stop(), "more than it said");
                crc.update(&part[..got]);
                out.write_all(&part[..got])?;
                done.fetch_add(got as u64, Relaxed);
            }
            anyhow::ensure!(n == e.raw && crc.finalize() == e.crc, "broken");
            drop(out);
            if let Some(m) = &mark {
                let _ = std::fs::write(zone(to), m);
            }
            Ok(())
        })
}
/// Everything that is no zip. To Windows a pack is a folder: what lies in it is copied out.
/// (Its tar.exe would do as well, but it leaves out every name that is not English.)
fn other(from: &Path, into: &Path) -> Result<()> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let run = || unsafe {
        let item = |p: &Path| {
            SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(p.as_os_str()), None)
        };
        let (pack, to) = (item(from)?, item(into)?);
        let all: IEnumShellItems = pack.BindToHandler(None, &BHID_EnumItems)?;
        let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        work.SetOperationFlags(FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT)?;
        let mut n = 0;
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(one)] = one else { break };
            work.CopyItem(&one, &to, None, None)?;
            n += 1;
        }
        anyhow::ensure!(n > 0, "empty");
        work.PerformOperations()?;
        anyhow::ensure!(!work.GetAnyOperationsAborted()?.as_bool(), "stopped");
        Ok(())
    };
    unsafe {
        let there = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let done = run();
        if there {
            CoUninitialize();
        }
        done
    }
}
/// A name that nobody has here yet.
pub fn free(dir: &Path, stem: &str, end: &str) -> PathBuf {
    (1..)
        .map(|n| {
            dir.join(if n == 1 {
                format!("{stem}{end}")
            } else {
                format!("{stem} ({n}){end}")
            })
        })
        .find(|p| !p.exists())
        .unwrap_or_default()
}
/// Into a new folder beside it, which is gone again when it did not work.
pub fn open(from: &Path, done: &AtomicU64, stop: &(dyn Fn() -> bool + Sync)) -> Result<PathBuf> {
    let stem = from.file_stem().context("name")?.to_string_lossy();
    let stem = stem.strip_suffix(".tar").unwrap_or(&stem);
    let into = free(from.parent().context("parent")?, stem, "");
    std::fs::create_dir(&into)?;
    let zip = from
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let good = if zip {
        dir::crew(|| unpack(from, &into, done, stop))
    } else {
        other(from, &into)
    };
    match good {
        Ok(()) => Ok(into),
        Err(e) => {
            // It was made here a moment ago and holds nothing but what came out of the pack.
            let _ = std::fs::remove_dir_all(&into);
            Err(e)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn there(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aether-zip-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn tree(d: &Path) -> Vec<(String, Vec<u8>)> {
        let mut out = vec![];
        walk(d, "", &mut out).unwrap();
        let mut all: Vec<_> = out
            .into_iter()
            .map(|e| {
                (
                    e.name.clone(),
                    if e.folder {
                        vec![]
                    } else {
                        std::fs::read(e.path).unwrap()
                    },
                )
            })
            .collect();
        all.sort();
        all
    }
    #[test]
    fn what_goes_in_comes_out() {
        let d = there("round");
        let from = d.join("Dự án");
        std::fs::create_dir_all(from.join("trống")).unwrap();
        std::fs::create_dir_all(from.join("Ảnh chụp/sâu")).unwrap();
        let mut seed = 1u32;
        let noise: Vec<u8> = (0..3 * PIECE + 77)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if i % 3 == 0 { (seed >> 24) as u8 } else { b'a' }
            })
            .collect();
        std::fs::write(from.join("lớn.dat"), &noise).unwrap();
        std::fs::write(from.join("Ảnh chụp/sâu/đúng một mảnh.txt"), &noise[..PIECE]).unwrap();
        std::fs::write(from.join("Ảnh chụp/film.mp4"), &noise[..5000]).unwrap();
        std::fs::write(from.join("rỗng.txt"), b"").unwrap();
        for i in 0..90 {
            std::fs::write(
                from.join(format!("nhỏ {i}.md")),
                format!("dòng {i}\n").repeat(i),
            )
            .unwrap();
        }
        let zip = close(std::slice::from_ref(&from), &Default::default(), &|| false).unwrap();
        assert!(zip.ends_with("Dự án.zip") && std::fs::read_dir(&d).unwrap().count() == 2);
        std::fs::write(
            d.join("Dự án.zip:Zone.Identifier"),
            "[ZoneTransfer]\r\nZoneId=3\r\n",
        )
        .unwrap();
        let into = open(&zip, &Default::default(), &|| false).unwrap();
        let (a, b) = (tree(&from), tree(&into.join("Dự án")));
        let mark = std::fs::read_to_string(into.join("Dự án/lớn.dat:Zone.Identifier"));
        // Windows itself can read what was written here.
        let own = d.join("windows");
        std::fs::create_dir(&own).unwrap();
        other(&zip, &own).unwrap();
        let c = tree(&own.join("Dự án"));
        let small = std::fs::metadata(&zip).unwrap().len();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(a.len(), 97);
        assert!(a == b, "the same files with the same bytes");
        assert!(a == c, "and Windows says so as well");
        assert!(
            mark.unwrap().contains("ZoneId=3"),
            "where it came from is still known"
        );
        assert!(into.ends_with("Dự án (2)") && small < noise.len() as u64);
    }
    #[test]
    #[ignore = "writes 48 MB into the folder for temporary files"]
    fn how_quick_it_is() {
        let d = there("quick");
        let from = d.join("a");
        std::fs::create_dir_all(&from).unwrap();
        let begun = Instant::now();
        let line = "một dòng chữ không giống dòng khác lắm ".repeat(4);
        (0..1500).into_par_iter().for_each(|i| {
            let mut s = String::new();
            while s.len() < 32 << 10 {
                s.push_str(&line);
                s.push_str(&(i * 7919 + s.len()).to_string());
            }
            std::fs::write(from.join(format!("{i}.txt")), s).unwrap();
        });
        println!("written in {:?}", begun.elapsed());
        let t = Instant::now();
        let zip = close(std::slice::from_ref(&from), &Default::default(), &|| false).unwrap();
        let packed = t.elapsed();
        let t = Instant::now();
        std::fs::remove_file(
            close(std::slice::from_ref(&from), &Default::default(), &|| false).unwrap(),
        )
        .unwrap();
        println!("packed again in {:?}", t.elapsed());
        let t = Instant::now();
        let into = open(&zip, &Default::default(), &|| false).unwrap();
        println!(
            "1500 files, 48 MB: packed {packed:?}, unpacked {:?}, {} KB",
            t.elapsed(),
            std::fs::metadata(&zip).unwrap().len() >> 10
        );
        assert!(into.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn another_pack_keeps_its_names() {
        // The smallest tar there is: a heading, one block and the end.
        let d = there("tar");
        let mut raw = vec![0u8; 512 * 4];
        raw[..16].copy_from_slice(b"D\xe1\xbb\xb1 \xc3\xa1n/m\xe1\xbb\x99t.t");
        for (at, s) in [
            (100, "0000644"),
            (108, "0000000"),
            (116, "0000000"),
            (124, "00000000005"),
            (136, "00000000000"),
            (148, "        "),
            (156, "0"),
            (257, "ustar"),
            (263, "00"),
        ] {
            raw[at..at + s.len()].copy_from_slice(s.as_bytes());
        }
        let sum: u32 = raw[..512].iter().map(|b| *b as u32).sum();
        raw[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        raw[512..517].copy_from_slice(b"chao!");
        std::fs::write(d.join("gói.tar"), raw).unwrap();
        let into = open(&d.join("gói.tar"), &Default::default(), &|| false);
        let text = into
            .as_ref()
            .ok()
            .and_then(|i| std::fs::read(i.join("Dự án/một.t")).ok());
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(text.as_deref(), Some(&b"chao!"[..]));
    }
    #[test]
    fn a_zip_cannot_reach_outside() {
        let d = Path::new(r"C:\x");
        for bad in ["../a", "a/../../b", "c:/windows/a", "a:b", "/", ".."] {
            assert_eq!(safe(d, bad), None, "{bad}");
        }
        assert_eq!(safe(d, "/a/./b.txt"), Some(r"C:\x\a\b.txt".into()));
        let t = there("lie");
        let zip = t.join("a.zip");
        std::fs::write(&zip, b"PK\x05\x06 not really").unwrap();
        assert!(open(&zip, &Default::default(), &|| false).is_err());
        assert!(!t.join("a").exists(), "nothing is left behind");
        std::fs::remove_dir_all(&t).unwrap();
    }
}
