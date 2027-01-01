//! The pictures that were cut out of the screen and saved here.
use super::*;
use std::{
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};
pub(super) fn folder() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("AetherSmoke")
            .join("Captures"),
    )
}
/// A picture that fills `size`, with what does not fit cut off on both sides. Every
/// point is the mean of what lies behind it, so that small letters turn to grey and
/// not to dust.
pub(super) fn thumbnail(path: &Path, size: [usize; 2]) -> Option<Vec<u32>> {
    let [tw, th] = size;
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 135_000_000 || tw == 0 || th == 0 {
        return None;
    }
    let mut reader = png::Decoder::new(BufReader::new(fs::File::open(path).ok()?))
        .read_info()
        .ok()?;
    let info = reader.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if info.interlaced
        || info.color_type != png::ColorType::Rgb
        || info.bit_depth != png::BitDepth::Eight
        || w * h > 33_554_432
        || w > 32767
        || h > 32767
    {
        return None;
    }
    // The part of it that has the shape of the place.
    let (cw, ch) = if w * th > h * tw {
        ((h * tw / th).max(1), h)
    } else {
        (w, (w * th / tw).max(1))
    };
    let (left, top) = ((w - cw) / 2, (h - ch) / 2);
    let span = |i: usize, whole: usize, n: usize| {
        let from = i * whole / n;
        from..((i + 1) * whole / n).max(from + 1)
    };
    let mut sums = vec![[0u32; 4]; tw * th];
    let mut first = 0;
    for y in 0..top + ch {
        let row = reader.next_row().ok()??;
        let Some(y) = y.checked_sub(top) else {
            continue;
        };
        while first < th && span(first, ch, th).end <= y {
            first += 1;
        }
        // One line of a small picture may belong to several.
        for ty in (first..th).take_while(|&t| span(t, ch, th).start <= y) {
            for (tx, sum) in sums[ty * tw..][..tw].iter_mut().enumerate() {
                let from = span(tx, cw, tw);
                let part = row
                    .data()
                    .get(3 * (left + from.start)..3 * (left + from.end))?;
                for rgb in part.as_chunks::<3>().0 {
                    for (s, v) in sum.iter_mut().zip(rgb) {
                        *s += u32::from(*v);
                    }
                    sum[3] += 1;
                }
            }
        }
    }
    let point = |[r, g, b, n]: &[u32; 4]| {
        let n = (*n).max(1);
        0xff00_0000 | (r / n) << 16 | (g / n) << 8 | (b / n)
    };
    Some(sums.iter().map(point).collect())
}
pub(super) fn entries(dir: &Path) -> Vec<Entry> {
    let Ok(read) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut names = std::collections::BTreeSet::new();
    for item in read.flatten() {
        let Some(name) = item.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.len() != 30
            || !name.starts_with("Aether-")
            || !name.ends_with(".png")
            || !name.is_ascii()
            || !name[7..26].bytes().all(|b| b.is_ascii_digit() || b == b'-')
            || !item.file_type().is_ok_and(|f| f.is_file())
        {
            continue;
        }
        names.insert(name);
        if names.len() > 128 {
            names.pop_first();
        }
    }
    names
        .into_iter()
        .rev()
        .filter_map(|n| {
            let path = dir.join(&n).to_str()?.to_string();
            if !resources::local(&path) {
                return None;
            }
            let name = format!(
                "{}/{}/{}    {}:{}:{}.{}",
                &n[13..15],
                &n[11..13],
                &n[7..11],
                &n[16..18],
                &n[18..20],
                &n[20..22],
                &n[23..26]
            );
            Some(Entry::new(name, "Ảnh chụp", Action::Resource(path)))
        })
        .collect()
}
