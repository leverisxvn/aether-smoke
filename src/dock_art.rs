//! Procedural app marks, rasterised once per thread. Artboard uses 64 units.
//! Keep the hit grid fixed as the lens passes over it.
use super::*;
use material::DockArt;
const SOURCE: i32 = 80;

#[derive(Clone, Copy, Default)]
struct Pixel {
    x: f32,
    y: f32,
    rgba: [f32; 4],
}
fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 255) as f32,
        ((hex >> 8) & 255) as f32,
        (hex & 255) as f32,
    ]
}
fn ramp(a: u32, b: u32, u: f32) -> [f32; 3] {
    let a = rgb(a);
    let b = rgb(b);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u.clamp(0., 1.))
}
impl Pixel {
    fn packed(self) -> u32 {
        let [r, g, b, a] = self.rgba.map(|v| v.round().clamp(0., 255.) as u8);
        u32::from_be_bytes([a, r, g, b])
    }
    fn over(&mut self, d: f32, color: [f32; 3], alpha: f32) {
        let a = (0.5 - d * 1.5).clamp(0., 1.) * alpha;
        for (dest, source) in self.rgba.iter_mut().zip(color.into_iter().chain([255.])) {
            *dest += (source - *dest) * a;
        }
    }
    fn fill(&mut self, d: f32, color: u32) {
        self.over(d, rgb(color), 1.);
    }
    fn box_d(&self, left: f32, top: f32, right: f32, bottom: f32, r: f32) -> f32 {
        round_box(
            (left - self.x).max(self.x - right) + r,
            (top - self.y).max(self.y - bottom) + r,
            r,
        )
    }
    fn pane(&mut self, b: [f32; 4], r: f32, top: u32, bottom: u32) {
        let [l, t, x, y] = b;
        let d = self.box_d(l, t, x, y, r);
        let grad = (self.y - t) / (y - t);
        self.over(d, ramp(top, bottom, grad), 1.);
        self.over(
            d.abs() - 0.55,
            rgb(0xffffff),
            0.44 * (1. - grad.clamp(0., 1.)),
        );
    }
    fn disk(&self, x: f32, y: f32, r: f32) -> f32 {
        ((self.x - x).powi(2) + (self.y - y).powi(2)).sqrt() - r
    }
    fn segment(&self, from: [f32; 2], to: [f32; 2], r: f32) -> f32 {
        let dx = to[0] - from[0];
        let dy = to[1] - from[1];
        let t = (((self.x - from[0]) * dx + (self.y - from[1]) * dy) / (dx * dx + dy * dy))
            .clamp(0., 1.);
        self.disk(from[0] + dx * t, from[1] + dy * t, r)
    }
}
fn round_box(a: f32, b: f32, r: f32) -> f32 {
    (a.max(0.).powi(2) + b.max(0.).powi(2)).sqrt() + a.max(b).min(0.) - r
}
// Defaults use package IDs or full paths obtained from Windows.
// Pins use the validated Shelf launch path, never filenames from desktop preferences.
use std::path::{Path, PathBuf};
struct Link {
    target: Option<String>,
    path: PathBuf,
    label: String,
}
pub(super) struct Deck {
    links: Vec<Link>,
    pins: Vec<String>,
    pub art: Vec<Option<DockArt>>,
}
fn windows_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let n =
        unsafe { windows::Win32::System::SystemInformation::GetWindowsDirectoryW(Some(&mut buf)) }
            as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}
// Look up the current user's registered package. Updates may move the
// package directory. Only retain a candidate with a matching transparent icon.
fn registered(app: &str, stem: &str) -> Option<(String, PathBuf)> {
    use windows::{
        Win32::Storage::Packaging::Appx::*,
        core::{HSTRING, PWSTR},
    };
    let family = format!("Microsoft.{app}_8wekyb3d8bbwe");
    let mut buf = [0u16; 4096];
    let mut len = buf.len() as u32;
    let mut names = [PWSTR::null(); 16];
    let mut count = names.len() as u32;
    unsafe {
        GetPackagesByPackageFamily(
            &HSTRING::from(&family),
            &mut count,
            Some(names.as_mut_ptr()),
            &mut len,
            PWSTR(buf.as_mut_ptr()),
        )
        .ok()
        .ok()?;
        for name in names.iter().take(count as usize) {
            let mut out = [0u16; 1024];
            let mut n = out.len() as u32;
            if name.is_null()
                || GetPackagePathByFullName(
                    windows::core::PCWSTR(name.0),
                    &mut n,
                    PWSTR(out.as_mut_ptr()),
                )
                .is_err()
                || n <= 1
                || n as usize > out.len()
            {
                continue;
            }
            let dir = PathBuf::from(String::from_utf16_lossy(&out[..(n - 1) as usize]));
            for dim in [80, 96, 256, 64] {
                let path = dir.join(format!("{stem}.targetsize-{dim}_altform-unplated.png"));
                if path.is_file() {
                    return Some((format!(r"shell:AppsFolder\{family}!App"), path));
                }
            }
        }
    }
    None
}
pub(super) fn launch(path: String) -> bool {
    if let Some(id) = path.strip_prefix(r"shell:AppsFolder\") {
        use windows::Win32::{System::Com::*, UI::Shell::*};
        unsafe {
            if let Ok(manager) = CoCreateInstance::<_, IApplicationActivationManager>(
                &ApplicationActivationManager,
                None,
                CLSCTX_LOCAL_SERVER,
            ) && manager
                .ActivateApplication(
                    &windows::core::HSTRING::from(id),
                    windows::core::PCWSTR::null(),
                    AO_NONE,
                )
                .is_ok()
            {
                return true;
            }
        }
    }
    activate(&Action::Open(path))
}
impl Deck {
    pub fn load(style: u8, pins: Vec<String>) -> Self {
        let mut links = Vec::new();
        if let Some(root) = windows_dir() {
            for face in pins.iter().take(5) {
                links.push(Link {
                    label: shelf::face_name(face).unwrap_or_default(),
                    path: PathBuf::from(face),
                    target: None,
                });
            }
            // Aether brings what is opened by itself most often. The others wait in Start.
            let own = crate::suite::exe().is_some();
            for face in [
                "aether:notes",
                "aether:tasks",
                "aether:record",
                "aether:sum",
            ] {
                if own && links.len() < 5 && !pins.iter().any(|p| p == face) {
                    links.push(Link {
                        label: shelf::face_name(face).unwrap_or_default(),
                        path: PathBuf::from(face),
                        target: None,
                    });
                }
            }
            let sys = root.join("System32");
            for (name, app, logo, old) in [
                (
                    "Notepad",
                    "WindowsNotepad",
                    r"Assets\NotepadAppList",
                    "notepad.exe",
                ),
                (
                    "Calculator",
                    "WindowsCalculator",
                    r"Assets\CalculatorAppList",
                    "calc.exe",
                ),
                ("Paint", "Paint", r"Assets\PaintAppList", "mspaint.exe"),
                (
                    "Terminal",
                    "WindowsTerminal",
                    r"Images\Square44x44Logo",
                    "cmd.exe",
                ),
                (
                    "Snipping Tool",
                    "ScreenSketch",
                    r"Assets\SnippingToolAppList",
                    "SnippingTool.exe",
                ),
                ("Task Manager", "", "", "Taskmgr.exe"),
                ("Command Prompt", "", "", "cmd.exe"),
                (
                    "PowerShell",
                    "",
                    "",
                    r"WindowsPowerShell\v1.0\powershell.exe",
                ),
                ("Remote Desktop", "", "", "mstsc.exe"),
                ("Character Map", "", "", "charmap.exe"),
            ] {
                if links.len() >= 5 {
                    break;
                }
                // One program for one thing. Paint has none, and none is needed here.
                const OURS: [&str; 5] = [
                    "Notepad",
                    "Calculator",
                    "Paint",
                    "Snipping Tool",
                    "Task Manager",
                ];
                if own && OURS.contains(&name) {
                    continue;
                }
                if links.iter().any(|v| {
                    v.label.eq_ignore_ascii_case(name)
                        || v.path
                            .file_name()
                            .is_some_and(|n| n.eq_ignore_ascii_case(std::ffi::OsStr::new(old)))
                }) {
                    continue;
                }
                if !app.is_empty()
                    && let Some((target, path)) = registered(app, logo)
                {
                    // A pin may carry the name it has in another language.
                    let same = |v: &Link| v.path.as_os_str().eq_ignore_ascii_case(&target);
                    if links.iter().any(same) {
                        continue;
                    }
                    links.push(Link {
                        target: Some(target),
                        path,
                        label: name.into(),
                    });
                } else if sys.join(old).is_file() {
                    links.push(Link {
                        target: None,
                        path: sys.join(old),
                        label: name.into(),
                    });
                }
            }
        }
        let mut deck = Self {
            links,
            pins,
            art: vec![],
        };
        deck.bake(style);
        deck
    }
    pub fn bake(&mut self, style: u8) {
        // The folder on the strip opens a panel of Aether, not Explorer.
        let folder = match crate::suite::exe() {
            Some(_) => Some(PathBuf::from("aether:files")),
            None => windows_dir().map(|p| p.join("explorer.exe")),
        };
        let control = windows_dir().map(|p| p.join(r"ImmersiveControlPanel\SystemSettings.exe"));
        self.art = (0..9)
            .map(|id| {
                let source = match id {
                    1 => folder.as_deref(),
                    2..=6 => self.links.get(id - 2).map(|v| v.path.as_path()),
                    8 => control.as_deref(),
                    _ => None,
                };
                artwork(id, style, source).ok()
            })
            .collect();
    }
    pub fn matches(&self, faces: impl Iterator<Item = String>) -> bool {
        self.pins.iter().cloned().eq(faces)
    }
    pub fn name(&self, i: usize) -> &str {
        self.links.get(i).map_or("Ứng dụng", |v| v.label.as_str())
    }
    pub fn click(&self, i: usize) -> Option<String> {
        if i < self.pins.len() {
            return None;
        }
        let link = self.links.get(i)?;
        link.target
            .clone()
            .or_else(|| link.path.to_str().map(str::to_owned))
    }
    /// How many of them have a place, pinned or not.
    pub fn len(&self) -> usize {
        self.links.len()
    }
    /// Puts one of them somewhere else in the row. What it takes to find them in
    /// this order again is returned: those that have to be pinned from now on.
    pub fn shift(&mut self, from: usize, to: usize) -> Vec<String> {
        let link = self.links.remove(from);
        self.links.insert(to, link);
        // The first two pictures are the logo and the folder.
        let art = self.art.remove(from + 2);
        self.art.insert(to + 2, art);
        // The ones Windows brings along follow behind the pins, in their own order.
        let more = (from >= self.pins.len()) as usize;
        let need = (self.pins.len() + more).max(to + 1);
        let face = |l: &Link| match &l.target {
            Some(target) => target.clone(),
            None => l.path.to_string_lossy().into_owned(),
        };
        self.pins = self.links.iter().take(need).map(face).collect();
        self.pins.clone()
    }
    pub fn draw(&self, dc: HDC, id: usize, r: RECT, energy: f32) -> bool {
        self.art[id]
            .as_ref()
            .is_some_and(|art| draw_task(dc, art, r, energy))
    }
}
fn mark(id: usize, x: f32, y: f32) -> u32 {
    let mut p = Pixel {
        x,
        y,
        ..Default::default()
    };
    let steel = ramp(0xffffff, 0xafafaf, y / 58.);
    match id {
        7 => {
            let d = p.disk(27., 27., 16.).abs() - 3.1;
            let line = p.segment([39., 39.], [53., 53.], 3.5);
            p.over(d.min(line), steel, 1.);
            p.over(
                p.disk(27., 27., 13.),
                ramp(0xe4e4e4, 0xababab, (x + y) / 65.),
                0.15,
            );
        }
        1 => {
            p.pane([4., 12., 30., 33.], 5., 0xffd568, 0xcb7115);
            p.pane([4., 18., 60., 53.], 6., 0xffea90, 0xffb432);
            p.pane([15., 39., 49., 53.], 4., 0x4dbeff, 0x1b68d3);
        }
        _ => {
            for (cy, k) in [(16., 38.), (32., 24.), (48., 43.)] {
                p.over(p.segment([12., cy], [52., cy], 3.), steel, 0.85);
                p.fill(p.disk(k, cy, 7.), 0x202020);
                p.over(p.disk(k, cy, 5.3), steel, 1.);
            }
        }
    }
    p.packed()
}
/// Icons fill their squares in many ways: one is a full tile, the next a thin
/// strip in the middle. Drawn at one size they look like many. This gives them
/// the same weight for the eye and puts the middle of what is there, not of the
/// empty square around it, on the line of the dock.
fn weigh(size: i32, draw: impl Fn(i32) -> Result<Layer>) -> Result<Layer> {
    const AREA: f32 = 0.80;
    const MOST: f32 = 0.96;
    let mut first = draw(size)?;
    let n = size as usize;
    let (mut l, mut t, mut r, mut b, mut sum) = (n, n, 0, 0, 0u32);
    for (i, c) in first.output().iter().enumerate() {
        let a = c >> 24;
        sum += a;
        if a > 48 {
            let (x, y) = (i % n, i / n);
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
        }
    }
    if r <= l || b <= t {
        return Ok(first);
    }
    let long = (r - l).max(b - t) as f32 / n as f32;
    let heavy = (sum as f32 / 255.).sqrt() / n as f32;
    let k = (AREA / heavy).min(MOST / long).clamp(0.6, 1.5);
    let side = ((size as f32 * k).round() as i32).clamp(1, 256);
    let mut scaled = draw(side)?;
    let k = side as f32 / size as f32;
    let shift = |a: usize, b: usize| (n as f32 * 0.5 - (a + b) as f32 * 0.5 * k).round() as i32;
    let (dx, dy) = (shift(l, r), shift(t, b));
    let mut out = Layer::new(size, size)?;
    let from = scaled.output();
    for (i, dest) in out.output().iter_mut().enumerate() {
        let (x, y) = ((i % n) as i32 - dx, (i / n) as i32 - dy);
        *dest = if (0..side).contains(&x) && (0..side).contains(&y) {
            from[(y * side + x) as usize]
        } else {
            0
        };
    }
    Ok(out)
}
fn artwork(id: usize, style: u8, path: Option<&Path>) -> Result<DockArt> {
    let inset = if style == 1 { 11 } else { 0 };
    let n = SOURCE - inset * 2;
    let img = if let Some(icon) = path.and_then(|p| {
        if let Some(face) = p.to_str().filter(|p| p.starts_with(crate::actions::STORE)) {
            weigh(n, |n| portals::store_art(face, n)).ok()
        } else if let Some(i) = p.to_str().and_then(crate::suite::which) {
            weigh(n, |n| portals::own_art(i, n)).ok()
        } else if p.extension().is_some_and(|ext| ext == "png") {
            weigh(n, |n| portals::package_art(p, n)).ok()
        } else {
            let icon = portals::file_icon(p)?;
            weigh(n, |n| icon.resample(n)).ok()
        }
    }) {
        icon
    } else {
        if id == 0 {
            // On its own plate in the style of tiles, the mark stands alone.
            let own = weigh(n, |n| {
                let mut layer = Layer::new(n, n)?;
                layer
                    .output()
                    .copy_from_slice(&crate::emblem::icon(n as usize, style != 1));
                Ok(layer)
            })?;
            return finish(own, style & 1);
        }
        let mut layer = Layer::new(n, n)?;
        for (i, c) in layer.output().iter_mut().enumerate() {
            let q = |k: i32| (k as f32 + 0.5) * 64. / n as f32;
            *c = mark(id, q(i as i32 % n), q(i as i32 / n));
        }
        layer
    };
    finish(img, style)
}
pub(super) fn task(icon: &portals::Icon, style: u8) -> Result<DockArt> {
    let img = weigh(if style == 1 { 58 } else { SOURCE }, |n| icon.resample(n))?;
    finish(img, style)
}
pub(super) fn draw_task(dc: HDC, art: &DockArt, r: RECT, energy: f32) -> bool {
    if !blend(dc, &art.image, r, 0, SOURCE, SOURCE, 255) {
        return false;
    }
    if let Some(color) = &art.color
        && energy > 0.25
    {
        return blend(
            dc,
            color,
            r,
            0,
            SOURCE,
            SOURCE,
            (DockArt::reveal(energy) * 255.).round() as u8,
        );
    }
    true
}
/// The metal that a premultiplied colour turns into at a place in the icon.
fn silver([a, r, g, b]: [f32; 4], u: f32, v: f32) -> [f32; 3] {
    let l = (0.23 * r + 0.66 * g + 0.11 * b) / a;
    let spec = (1. - ((u * 0.42 + v - 0.70) * 5.).abs()).clamp(0., 1.);
    let metal = ramp(
        0x353535,
        0xfafafa,
        (l * 1.04 + 0.036 + spec * 0.13 - 0.11 * v).clamp(0., 1.),
    );
    std::array::from_fn(|i| 0.95 * metal[i] + 0.05 * [r, g, b][i] * 255. / a)
}
/// The same finish for an icon of any size.
pub(in super::super) fn to_silver(pixels: &mut [u32], n: usize) {
    for (i, dest) in pixels
        .iter_mut()
        .enumerate()
        .filter(|(_, c)| **c >> 24 != 0)
    {
        let mut p = Pixel::default();
        let c = dest.to_be_bytes().map(f32::from);
        let at = |k: usize| (k as f32 + 0.5) / n as f32;
        p.over(-1., silver(c, at(i % n), at(i / n)), c[0] / 255.);
        *dest = p.packed();
    }
}
fn finish(mut img: Layer, style: u8) -> Result<DockArt> {
    let inset = if style == 1 { 11 } else { 0 };
    let n = SOURCE - inset * 2;
    if style == 0 {
        return Ok(DockArt {
            image: img,
            color: None,
        });
    }
    let mut result = Layer::new(SOURCE, SOURCE)?;
    let pixels = img.output();
    let at = |x: i32, y: i32| {
        if x < inset || y < inset || x >= n + inset || y >= n + inset {
            return 0u32;
        }
        pixels[((y - inset) * n + x - inset) as usize]
    };
    for (i, dest) in result.output().iter_mut().enumerate() {
        let x = i as i32 % SOURCE;
        let y = i as i32 / SOURCE;
        let (u, v) = (
            (x as f32 + 0.5) / SOURCE as f32,
            (y as f32 + 0.5) / SOURCE as f32,
        );
        let [a, r, g, b] = at(x, y).to_be_bytes().map(f32::from);
        let mut p = Pixel {
            x: u * 64.,
            y: v * 64.,
            ..Default::default()
        };
        if style == 1 {
            let (hi, lo) = (0x565656, 0x1d1d1d);
            let s = (u - 0.5).abs();
            let t = (v - 0.5).abs();
            let d = ((s.powf(4.2) + t.powf(4.2)).powf(1. / 4.2) - 0.473) * 64.;
            p.over(d, ramp(hi, lo, (v * 0.91 + u * 0.19).clamp(0., 1.)), 1.);
            p.over((d + 1.).abs() - 0.85, rgb(0xffffff), 0.68 * (1. - v));
            p.over((d + 1.3).abs() - 1., rgb(0x0d0d0d), v * v * 0.43);
            p.over(d.max((v + 0.15 * u - 0.45) * 32.), rgb(0xffffff), 0.10);
            let below = (at(x, y - 3) >> 24) as f32 / 255.;
            p.over(-1., rgb(0x161616), below * 0.32);
            if a > 0. {
                p.over(-1., [r, g, b].map(|c| c * 255. / a), a / 255.);
            }
        } else if a > 0. {
            p.over(-1., silver([a, r, g, b], u, v), a / 255.);
        }
        *dest = p.packed();
    }
    Ok(DockArt {
        image: result,
        color: (style == 2).then_some(img),
    })
}
thread_local! {
    static RAIL:RefCell<Option<(i32,u8,Layer)>>=const{RefCell::new(None)};
}
fn blend(dc: HDC, source: &Layer, r: RECT, start: i32, w: i32, h: i32, alpha: u8) -> bool {
    unsafe {
        GdiAlphaBlend(
            dc,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            source.dc,
            start,
            0,
            w,
            h,
            BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: 1,
            },
        )
        .as_bool()
    }
}
// Stretch only the constant centre column. The side caps, rim and shadow
// have identical physical coverage on a partial repaint and a full repaint.
fn material(h: i32, style: u8) -> Result<Layer> {
    let mut tile = Layer::new(h + 1, h)?;
    for (i, dest) in tile.output().iter_mut().enumerate() {
        let x = i as i32 % (h + 1);
        let y = i as i32 / (h + 1);
        let scale = 62. / h as f32;
        let x = ((x - h / 2).abs() as f32) * scale;
        let y = (y as f32 + 0.5) * scale - 5.;
        // Twenty units of the strip, in the units of this tile.
        let curve = 20. * 50. / 44.;
        let distance = |y: f32| round_box(x - 31. + curve, (y - 25.).abs() - 25. + curve, curve);
        let d = distance(y);
        let mut p = Pixel::default();
        p.over(
            -1.,
            rgb(0x030303),
            0.40 * (-distance(y - 2.).max(0.) * 0.46).exp(),
        );
        let edge = 0.5 - d / scale;
        let mut color = ramp(0x3f3f3f, 0x181818, (y / 38.).clamp(0., 1.).sqrt());
        let glow = 12. * (-0.11 * (50. - y).abs()).exp();
        for c in &mut color {
            *c += glow;
        }
        let alpha = [0.78, 0.89, 0.78][style as usize];
        p.over(-1., color, alpha * edge.clamp(0., 1.));
        p.over(
            -1.,
            rgb(0xcfcfcf),
            (0.26 + 0.17 * (1. - y / 50.))
                * (0.5 + (0.47 - (d + 0.47).abs()) / scale).clamp(0., 1.),
        );
        *dest = p.packed();
    }
    Ok(tile)
}
pub(super) fn rail(dc: HDC, mut r: RECT, style: u8) -> bool {
    let units = (r.bottom - r.top) as f32 / 50.;
    r.top -= (5. * units).round() as i32;
    r.bottom += (7. * units).round() as i32;
    let h = r.bottom - r.top;
    let a = h / 2;
    RAIL.with_borrow_mut(|slot| {
        if slot
            .as_ref()
            .is_none_or(|(height, mode, _)| *height != h || *mode != style)
        {
            *slot = material(h, style).ok().map(|layer| (h, style, layer));
        }
        let Some((_, _, tile)) = slot else {
            return false;
        };
        let l = r.left + a;
        let right = r.right - (h - a);
        for (left, right, start, w) in [
            (r.left, l, 0, a),
            (l, right, a, 1),
            (right, r.right, a + 1, h - a),
        ] {
            let part = RECT { left, right, ..r };
            if unsafe { RectVisible(dc, &part).as_bool() }
                && !blend(dc, tile, part, start, w, h, 255)
            {
                return false;
            }
        }
        true
    })
}

pub(super) fn mist() -> Option<Layer> {
    let mut layer = Layer::new(80, 80).ok()?;
    for (i, v) in layer.output().iter_mut().enumerate() {
        let x = (i % 80) as f32 / 40. - 1.;
        let y = (i / 80) as f32 / 40. - 1.;
        let mut trans = 1.;
        let mut light = 0.;
        for j in 0..6 {
            let z = (j as f32 - 2.5) / 3.;
            let n = turbulence(x * 3. + y, y * 2.7 - z * 0.37, z);
            // Folds of a finer kind, pulled along by the wide ones.
            let fine = turbulence(x * 6.5 + n * 1.6, y * 5. - n * 1.2, z + 3.7);
            let r2 = (x + 0.34 * n).powi(2) + (y + 0.22 * n).powi(2) + z * z * 0.37;
            let body = (0.44 + 0.34 * n + 0.42 * fine).clamp(0., 1.);
            let alpha = (-r2 * 2.6).exp() * (1. - x * x) * (1. - y * y) * body * 0.9;
            light += trans * alpha * (178. + n * 50. + fine * 40. - y * 50.);
            trans *= 1. - alpha;
        }
        let a = (255. * (1. - trans)) as u32;
        *v = (a << 24) | ((light as u32).min(a) * 0x010101);
    }
    Some(layer)
}
pub(super) fn haze(dc: HDC, x: i32, y: i32, d: i32, (energy, weight): (f32, f32)) {
    thread_local! {static HAZE:Option<Layer>=mist();}
    HAZE.with(|cloud| {
        if let Some(img) = cloud {
            let [size, low, strength] = DockArt::fog(energy, weight);
            let width = (d as f32 * size).round() as i32;
            unsafe {
                let _ = GdiAlphaBlend(
                    dc,
                    x - width / 2,
                    y + (low * d as f32) as i32 - width / 2,
                    width,
                    width,
                    img.dc,
                    0,
                    0,
                    80,
                    80,
                    BLENDFUNCTION {
                        BlendOp: 0,
                        BlendFlags: 0,
                        SourceConstantAlpha: (strength * 255.) as u8,
                        AlphaFormat: 1,
                    },
                );
            }
        }
    });
}
pub(super) fn influence(spot: Option<i32>, r: RECT) -> f32 {
    let Some(x) = spot else { return 0. };
    let d = (2 * x - r.left - r.right).abs() as f32 / (2. * (r.right - r.left).max(1) as f32);
    let v = (1. - (d / 1.75).powi(2)).max(0.);
    v * v
}
/// Grows at once and settles softly, without a corner in its motion.
pub(super) fn advance(d: &mut material::Drift, target: f32, dt: f32) {
    let rate = if target > d.value { 46. } else { 30. };
    d.sample(target, dt, rate, false);
    if (d.value - target).abs() < 0.003 && d.velocity.abs() < 0.12 {
        d.sample(target, dt, rate, true);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stations_share_the_lens_at_the_seam() {
        let a = RECT {
            left: 0,
            right: 46,
            ..Default::default()
        };
        let b = RECT {
            left: 46,
            right: 92,
            ..Default::default()
        };
        assert_eq!(influence(None, a), 0.);
        assert_eq!(influence(Some(23), a), 1.);
        assert_eq!(influence(Some(46), a), influence(Some(46), b));
        assert!(influence(Some(46), a) > 0.8);
        assert_eq!(influence(Some(110), a), 0.);
        for hz in [60, 90, 120, 144, 165, 240] {
            let mut v = material::Drift::default();
            for _ in 0..hz / 10 {
                advance(&mut v, 1., 1. / hz as f32);
            }
            assert!((0.93..0.97).contains(&v.value), "{hz} {}", v.value);
            // It has some weight: it may drift on for a moment, never past its
            // full size, and then it comes down without a second bounce.
            let mut before = v.value;
            for i in 0..hz / 2 {
                advance(&mut v, 0., 1. / hz as f32);
                assert!((0. ..=1.).contains(&v.value), "{hz} {i} {}", v.value);
                assert!(v.value < before || v.value == 0. || i < hz / 50);
                before = v.value;
            }
            assert_eq!(v.value, 0.);
        }
    }
    #[test]
    fn a_tile_and_a_strip_weigh_the_same() -> Result<()> {
        // A full square and a wide thin one, both far from the middle.
        let shape = |w: f32, h: f32, at: [f32; 2]| {
            move |n: i32| -> Result<Layer> {
                let mut layer = Layer::new(n, n)?;
                for (i, c) in layer.output().iter_mut().enumerate() {
                    let u = [
                        (i as i32 % n) as f32 / n as f32,
                        (i as i32 / n) as f32 / n as f32,
                    ];
                    let hit =
                        u[0] >= at[0] && u[0] < at[0] + w && u[1] >= at[1] && u[1] < at[1] + h;
                    *c = if hit { 0xffffffff } else { 0 };
                }
                Ok(layer)
            }
        };
        let look = |mut l: Layer| {
            let at: Vec<_> = (0..6400).filter(|i| l.output()[*i] != 0).collect();
            let x = at.iter().map(|i| i % 80).sum::<usize>() as f32 / at.len() as f32;
            let y = at.iter().map(|i| i / 80).sum::<usize>() as f32 / at.len() as f32;
            ((at.len() as f32).sqrt(), x, y)
        };
        let tile = look(weigh(80, shape(1., 1., [0., 0.]))?);
        let strip = look(weigh(80, shape(0.8, 0.5, [0.2, 0.1]))?);
        for (_, x, y) in [tile, strip] {
            assert!((x - 39.5).abs() < 1.1 && (y - 39.5).abs() < 1.1, "{x} {y}");
        }
        assert!(
            (tile.0 - 64.).abs() < 2. && strip.0 > 54.,
            "{tile:?} {strip:?}"
        );
        Ok(())
    }
    #[test]
    fn every_finish_is_premultiplied() -> Result<()> {
        for style in 0..=2 {
            for id in [0, 1, 7, 8] {
                let mut art = artwork(id, style, None)?;
                let mut filled = 0;
                // The mark of the shell has no colours to give back.
                assert_eq!(art.color.is_some(), style == 2 && id != 0);
                for c in art.image.output() {
                    let [a, r, g, b] = c.to_be_bytes();
                    assert!(a >= r.max(g).max(b));
                    if a > 120 {
                        filled += 1;
                    }
                }
                assert!((450..6200).contains(&filled), "{style} {id} {filled}");
            }
        }
        Ok(())
    }
}
