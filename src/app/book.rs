//! Books: the pages of a PDF, drawn by Windows itself and only those that are seen.
use super::shot::Dots;
use super::*;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use windows::{
    Data::Pdf::*,
    Storage::StorageFile,
    Win32::{
        Graphics::{
            Direct2D::Common::D2D_COLOR_F,
            Direct3D::D3D_DRIVER_TYPE_WARP,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        System::WinRT::{Pdf::*, RO_INIT_MULTITHREADED, RoInitialize},
    },
};

const PAGE: Id = 1;
const BAR: Id = 2;
const LESS: Id = 3;
const MORE: Id = 4;
const FIT: Id = 5;
const DARK: Id = 6;
const UP: Id = 7;
const DOWN: Id = 8;
const GAP: f32 = 14.;

enum Told {
    /// How large each page is, in units.
    Pages(Vec<[f32; 2]>),
    Page(usize, u32, Dots),
    Failed(bool),
}
pub struct Book {
    path: PathBuf,
    pages: Vec<[f32; 2]>,
    ask: Option<Sender<(usize, u32)>>,
    hear: Option<Receiver<Told>>,
    have: HashMap<usize, (u32, Dots)>,
    asked: Vec<(usize, u32)>,
    failed: Option<bool>,
    list: Scroll,
    /// 1 is as wide as the window lets it.
    zoom: f32,
    aside: f32,
    grip: Option<([f32; 2], f32, f32)>,
    room: Area,
    /// White on black, for the night.
    dark: bool,
    sized: (u32, Instant),
    demo: bool,
}
/// Draws pages on the processor. Windows would take the largest graphics card for it,
/// wake it up on a laptop and load its driver, for a page that stands still.
struct Quill {
    dev: ID3D11Device,
    context: ID3D11DeviceContext,
    pdf: IPdfRendererNative,
}
impl Quill {
    fn new() -> Result<Self> {
        let (mut dev, mut context) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut context),
            )?;
            let (dev, context) = (dev.context("device")?, context.context("context")?);
            let pdf = PdfCreateRenderer(&dev.cast::<IDXGIDevice>()?)?;
            Ok(Self { dev, context, pdf })
        }
    }
    fn draw(&self, doc: &PdfDocument, i: usize, wide: u32) -> Result<Dots> {
        let page = doc.GetPage(i as u32)?;
        let s = page.Size()?;
        anyhow::ensure!(s.Width > 0. && s.Height > 0., "no size");
        let high = ((wide as f32 * s.Height / s.Width).round() as u32).clamp(1, 16384);
        let paper = |usage, bind: i32, read: i32| -> Result<ID3D11Texture2D> {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: wide,
                Height: high,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: usage,
                BindFlags: bind as u32,
                CPUAccessFlags: read as u32,
                MiscFlags: 0,
            };
            let mut t = None;
            unsafe { self.dev.CreateTexture2D(&desc, None, Some(&mut t))? };
            t.context("texture")
        };
        let page: windows::core::IUnknown = page.cast()?;
        unsafe {
            let to = paper(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0, 0)?;
            let how = PDF_RENDER_PARAMS {
                DestinationWidth: wide,
                DestinationHeight: high,
                BackgroundColor: D2D_COLOR_F {
                    r: 1.,
                    g: 1.,
                    b: 1.,
                    a: 1.,
                },
                IgnoreHighContrast: true.into(),
                ..Default::default()
            };
            self.pdf.RenderPageToSurface(
                &page,
                &to.cast::<IDXGISurface>()?,
                POINT::default(),
                Some(&how),
            )?;
            let near = paper(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0)?;
            self.context.CopyResource(&near, &to);
            let mut at = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&near, 0, D3D11_MAP_READ, 0, Some(&mut at))?;
            let mut dots = Vec::with_capacity((wide * high) as usize);
            for y in 0..high as usize {
                let line = at
                    .pData
                    .cast::<u8>()
                    .add(y * at.RowPitch as usize)
                    .cast::<u32>();
                dots.extend(
                    std::slice::from_raw_parts(line, wide as usize)
                        .iter()
                        .map(|d| d | 0xff00_0000),
                );
            }
            self.context.Unmap(&near, 0);
            Ok(Dots {
                size: [wide as usize, high as usize],
                dots,
            })
        }
    }
}
fn work(path: &Path, todo: &Receiver<(usize, u32)>, tell: &dyn Fn(Told) -> bool) -> Result<()> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
    let doc = match PdfDocument::LoadFromFileAsync(&file)?.get() {
        Ok(d) => d,
        Err(e) => {
            // This is what Windows says of one that is locked.
            tell(Told::Failed(e.code().0 as u32 == 0x8007_052b));
            return Ok(());
        }
    };
    let n = doc.PageCount()?;
    let size = |i| -> Result<[f32; 2]> {
        let s = doc.GetPage(i)?.Size()?;
        Ok([s.Width, s.Height])
    };
    // A long one is shown with its first pages, and the others are measured behind them.
    let mut all = vec![];
    for i in 0..n {
        all.push(size(i).unwrap_or([612., 792.]));
        if i == 11 && n > 24 {
            let mut first = all.clone();
            first.resize(n as usize, all[0]);
            tell(Told::Pages(first));
        }
    }
    tell(Told::Pages(all));
    // What draws is large. It goes when nothing has been asked for a while.
    let mut quill = None;
    loop {
        let next = if quill.is_some() {
            match todo.recv_timeout(Duration::from_millis(1500)) {
                Err(RecvTimeoutError::Timeout) => {
                    quill = None;
                    continue;
                }
                n => n.ok(),
            }
        } else {
            todo.recv().ok()
        };
        let Some(mut one) = next else { break };
        if quill.is_none() {
            quill = Some(Quill::new()?);
        }
        // What was asked for last is what is seen now.
        let mut rest = vec![];
        while let Ok(next) = todo.try_recv() {
            rest.push(std::mem::replace(&mut one, next));
        }
        rest.push(one);
        for (i, wide) in rest.into_iter().rev().take(6) {
            let Some(Ok(d)) = quill.as_ref().map(|q| q.draw(&doc, i, wide)) else {
                continue;
            };
            if !tell(Told::Page(i, wide, d)) {
                return Ok(());
            }
        }
        tell(Told::Page(usize::MAX, 0, Dots::default()));
    }
    Ok(())
}
impl Book {
    pub fn new(path: Option<PathBuf>, demo: bool) -> Self {
        Self {
            path: path.unwrap_or_default(),
            pages: vec![],
            ask: None,
            hear: None,
            have: HashMap::new(),
            asked: vec![],
            failed: None,
            list: Scroll::default(),
            zoom: 1.,
            aside: 0.,
            grip: None,
            room: [0.; 4],
            dark: false,
            sized: (0, Instant::now()),
            demo,
        }
    }
    fn wide(&self) -> f32 {
        ((self.room[2] - 48.).min(900.) * self.zoom).max(120.)
    }
    fn high(&self, i: usize) -> f32 {
        let [w, h] = self.pages[i];
        self.wide() * h / w.max(1.)
    }
    /// Where each page begins, from the top of the first.
    fn tops(&self) -> Vec<f32> {
        let mut y = GAP;
        let mut out = vec![];
        for i in 0..self.pages.len() {
            out.push(y);
            y += self.high(i) + GAP;
        }
        out.push(y);
        out
    }
    fn here(&self) -> usize {
        let mid = self.list.at + self.room[3] * 0.4;
        self.tops()
            .partition_point(|t| *t <= mid)
            .saturating_sub(1)
            .min(self.pages.len().saturating_sub(1))
    }
    fn closer(&mut self, by: f32, at: f32) {
        let old = self.zoom;
        self.zoom = (self.zoom * by).clamp(0.3, 6.);
        if (self.zoom - 1.).abs() < 0.05 {
            self.zoom = 1.;
        }
        let k = self.zoom / old;
        let from = at - self.room[1];
        // The end of it is not known anew before the next picture.
        self.list.at = ((self.list.at + from) * k - from).max(0.);
        self.list.to = self.list.at;
        self.aside *= k;
    }
    fn begin(&mut self, c: &mut Cue) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        let (ask, todo) = channel();
        self.ask = Some(ask);
        let path = self.path.clone();
        self.hear = Some(aside(c.window, move |tell| {
            if work(&path, &todo, tell).is_err() {
                tell(Told::Failed(false));
            }
        }));
    }
    fn turn(&mut self, by: isize) {
        if self.pages.is_empty() {
            return;
        }
        let n = (self.here() as isize + by).clamp(0, self.pages.len() as isize - 1);
        let to = self.tops()[n as usize] - GAP;
        self.list.by(to - self.list.to);
    }
}
impl App for Book {
    fn name(&self) -> String {
        let n = self
            .path
            .file_name()
            .map(|n| crate::words::name(&n.to_string_lossy()));
        n.unwrap_or_else(|| "PDF".into())
    }
    fn size(&self) -> [i32; 2] {
        [920, 860]
    }
    fn start(&mut self, c: &mut Cue) {
        if self.demo {
            self.path = "Kịch bản lần 4.pdf".into();
            self.pages = vec![[595., 842.]; 12];
            let mut paper = Dots {
                size: [900, 1273],
                dots: vec![0xffff_ffff; 900 * 1273],
            };
            for n in 0..34 {
                let long = if n % 7 == 6 { 300 } else { 680 - n * 37 % 60 };
                for y in 0..9 {
                    let from = (130 + n * 30 + y) * 900 + 110;
                    paper.dots[from..from + long].fill(0xff4a_4a4a);
                }
            }
            self.have = (0..3).map(|i| (i, (900, paper.clone()))).collect();
            return;
        }
        self.begin(c);
    }
    fn under(&mut self, out: &mut [u32], size: [usize; 2], p: &Pen) {
        if self.pages.is_empty() {
            return;
        }
        let s = p.scale;
        let [x, y, w, h] = self.room;
        let clip = [x, y, x + w, y + h].map(|v| (v * s).round() as i32);
        let wide = self.wide();
        let tops = self.tops();
        for (i, top) in tops.into_iter().enumerate().take(self.pages.len()) {
            let top = y + top - self.list.at;
            let high = self.high(i);
            if top > y + h || top + high < y {
                continue;
            }
            let left = x + (w - wide) * 0.5 + self.aside;
            let at = [left * s, top * s].map(f32::round);
            match self.have.get(&i) {
                Some((_, d)) => {
                    let k = wide * s / d.size[0] as f32;
                    let k = if (k - 1.).abs() < 0.003 { 1. } else { k };
                    d.lay(out, size, clip, k, at);
                }
                None => {
                    // Paper before anything is written on it.
                    let blank = Dots {
                        size: [1, 1],
                        dots: vec![if self.dark { 0xff16_1616 } else { 0xffd8_d8d8 }],
                    };
                    let clip = [
                        clip[0].max(at[0] as i32),
                        clip[1].max(at[1] as i32),
                        clip[2].min((at[0] + wide * s) as i32),
                        clip[3].min((at[1] + high * s) as i32),
                    ];
                    blank.lay(out, size, clip, (wide.max(high)) * s, at);
                }
            }
        }
    }
    fn draw(&mut self, p: &mut Pen, c: &mut Cue) {
        let [w, h] = p.size;
        self.room = if c.full {
            [0., 0., w, h]
        } else {
            [1., HEAD, w - 2., h - HEAD - 1.]
        };
        let room = self.room;
        p.spot(PAGE, room, Kind::Ground, "");
        if !c.full {
            p.icon("\u{ea90}", [16., 12., 24., 24.], 16., LOUD);
            let name = self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            p.raw(
                &name,
                [48., 8., (w - 480.).max(60.), 32.],
                Face::Text,
                13.,
                LOUD,
                Side::Left,
            );
        }
        if self.pages.is_empty() {
            let words = match self.failed {
                Some(true) => "Tệp này có khóa bằng mật khẩu, Aether chưa mở được",
                Some(false) => "Không đọc được tệp này",
                None if self.path.as_os_str().is_empty() => "Kéo một tệp PDF vào đây",
                None => "",
            };
            p.text(
                words,
                [0., h * 0.44, w, 28.],
                Face::Text,
                14.,
                CALM,
                Side::Middle,
            );
            return;
        }
        let tops = self.tops();
        c.moving |= self.list.step(tops[tops.len() - 1], room[3], c.dt);
        let most = ((self.wide() - room[2]) * 0.5 + 24.).max(0.);
        self.aside = self.aside.clamp(-most, most);
        // Pages in sight and the one behind them are drawn as finely as they are seen.
        let dots = (self.wide() * c.scale).round() as u32;
        if dots != self.sized.0 {
            self.sized = (dots, Instant::now());
        }
        let calm = self.sized.1.elapsed().as_millis() > 140 || self.have.is_empty();
        let seen = |i: usize| tops[i] < self.list.at + room[3] && tops[i + 1] > self.list.at;
        let first = (0..self.pages.len()).find(|i| seen(*i)).unwrap_or(0);
        let last = (first..self.pages.len())
            .take_while(|i| seen(*i))
            .last()
            .unwrap_or(first);
        if !self.demo {
            self.have.retain(|i, _| *i + 2 >= first && *i <= last + 2);
            for i in (first.saturating_sub(1)..=(last + 1).min(self.pages.len() - 1)).rev() {
                let old = self.have.get(&i).is_none_or(|d| d.0 != dots);
                if old && calm && !self.asked.contains(&(i, dots)) {
                    if let Some(ask) = &self.ask {
                        let _ = ask.send((i, dots));
                    }
                    self.asked.push((i, dots));
                }
            }
            if !calm {
                c.after(Duration::from_millis(150));
            }
        }
        self.list.bar(p, BAR, [w - 12., room[1], 10., room[3]]);
        if c.full {
            return;
        }
        let words = format!("{} / {}", self.here() + 1, self.pages.len());
        let zoom = format!("{:.0}%", self.zoom * 100.);
        let mut x = w - 136.;
        for (id, glyph, name, on) in [
            (DARK, "\u{e708}", "Nền tối", self.dark),
            (MORE, "\u{e710}", "Lớn lên", false),
            (FIT, "", "Vừa cửa sổ", false),
            (LESS, "\u{e738}", "Nhỏ lại", false),
            (DOWN, "\u{e70d}", "Trang sau", false),
            (UP, "\u{e70e}", "Trang trước", false),
        ] {
            if id == FIT {
                x -= 50.;
                p.raw(
                    &zoom,
                    [x, 8., 48., 30.],
                    Face::Text,
                    12.,
                    LOUD,
                    Side::Middle,
                );
                p.spot(id, [x, 8., 48., 30.], Kind::Button, name);
            } else {
                x -= 34.;
                p.button(id, [x, 8., 30., 30.], glyph, name, on);
            }
        }
        p.raw(
            &words,
            [x - 92., 8., 84., 30.],
            Face::Text,
            12.,
            CALM,
            Side::Right,
        );
    }
    fn on(&mut self, e: Event, p: &mut Pen, c: &mut Cue) -> bool {
        match e {
            Event::Wake => {
                while let Some(t) = self.hear.as_ref().and_then(|r| r.try_recv().ok()) {
                    match t {
                        Told::Pages(all) => {
                            if self.pages.is_empty() {
                                c.veil(self.room);
                            }
                            self.pages = all;
                        }
                        Told::Page(usize::MAX, ..) => self.asked.clear(),
                        Told::Page(i, wide, mut d) => {
                            if self.dark {
                                night(&mut d);
                            }
                            self.have.insert(i, (wide, d));
                        }
                        Told::Failed(locked) => self.failed = Some(locked),
                    }
                }
            }
            Event::Press { id: BAR, at, .. } => self.list.pull(at, self.room, true),
            Event::Pull { id: BAR, at } => self.list.pull(at, self.room, false),
            Event::Press {
                id: PAGE,
                at,
                again,
                ..
            } => {
                self.grip = Some((at, self.list.at, self.aside));
                if again == 2 {
                    c.full = !c.full;
                }
            }
            Event::Pull { id: PAGE, at } => {
                if let Some((from, top, side)) = self.grip {
                    self.list.jump((top - at[1] + from[1]).max(0.));
                    self.aside = side + at[0] - from[0];
                }
            }
            Event::Click { id, .. } => match id {
                LESS | MORE => self.closer(
                    if id == MORE { 1.2 } else { 1. / 1.2 },
                    self.room[1] + self.room[3] * 0.5,
                ),
                FIT => self.closer(1. / self.zoom, self.room[1]),
                UP | DOWN => self.turn(if id == DOWN { 1 } else { -1 }),
                DARK => {
                    self.dark = !self.dark;
                    self.have.values_mut().for_each(|d| night(&mut d.1));
                    c.veil(self.room);
                }
                _ => return false,
            },
            Event::Wheel { by, at, key } => {
                if key.ctrl {
                    self.closer(1.15f32.powf(by), at[1]);
                } else if key.shift {
                    self.aside += by * 90.;
                } else {
                    self.list.by(-by * 130.);
                }
            }
            Event::Paths { list, .. } => {
                if let Some(one) = list
                    .into_iter()
                    .find(|p| kind(&p.to_string_lossy()) == Sort::Book)
                {
                    *self = Self::new(Some(one), false);
                    self.begin(c);
                }
            }
            Event::Key(k) => match k.code {
                0x26 => self.list.by(-90.),
                0x28 => self.list.by(90.),
                0x25 | 0x21 => self.turn(-1),
                0x27 | 0x22 => self.turn(1),
                0x20 if p.focus.is_none() => self
                    .list
                    .by(self.room[3] * if k.shift { -0.86 } else { 0.86 }),
                0x24 => self.list.by(-1e9),
                0x23 => self.list.by(1e9),
                0xbb | 0x6b => {
                    return self.on(
                        Event::Click {
                            id: MORE,
                            at: [0.; 2],
                            key: k,
                        },
                        p,
                        c,
                    );
                }
                0xbd | 0x6d => {
                    return self.on(
                        Event::Click {
                            id: LESS,
                            at: [0.; 2],
                            key: k,
                        },
                        p,
                        c,
                    );
                }
                0x30 => {
                    return self.on(
                        Event::Click {
                            id: FIT,
                            at: [0.; 2],
                            key: k,
                        },
                        p,
                        c,
                    );
                }
                0x44 => {
                    return self.on(
                        Event::Click {
                            id: DARK,
                            at: [0.; 2],
                            key: k,
                        },
                        p,
                        c,
                    );
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}
/// Paper becomes black and ink white. Doing it twice brings back what was there.
fn night(d: &mut Dots) {
    d.dots.iter_mut().for_each(|p| *p ^= 0x00ff_ffff);
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The smallest book there is: one page with a black square.
    fn small() -> Vec<u8> {
        let ink = "0 0 0 rg 50 50 100 100 re f";
        let parts = [
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R 3 0 R]/Count 2>>".into(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 300]/Contents 4 0 R>>".into(),
            format!("<</Length {}>>stream\n{ink}\nendstream", ink.len()),
        ];
        let mut out = "%PDF-1.4\n".to_string();
        let mut places = vec![];
        for (i, p) in parts.iter().enumerate() {
            places.push(out.len());
            out += &format!("{} 0 obj{p}endobj\n", i + 1);
        }
        let table = out.len();
        out += &format!("xref\n0 {}\n0000000000 65535 f \n", parts.len() + 1);
        for p in places {
            out += &format!("{p:010} 00000 n \n");
        }
        out += &format!(
            "trailer<</Size {}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF",
            parts.len() + 1
        );
        out.into_bytes()
    }
    #[test]
    fn a_page_is_drawn() {
        let file = std::env::temp_dir().join(format!("aether-book-{}.pdf", std::process::id()));
        std::fs::write(&file, small()).unwrap();
        let (ask, todo) = channel();
        ask.send((1, 400)).unwrap();
        drop(ask);
        let got = std::cell::RefCell::new(vec![]);
        let done = work(&file, &todo, &|t| {
            got.borrow_mut().push(t);
            true
        });
        std::fs::remove_file(&file).unwrap();
        done.unwrap();
        let got = got.into_inner();
        let Told::Pages(p) = &got[0] else {
            panic!("no pages")
        };
        assert!(p.len() == 2 && p[0][1] > p[0][0]);
        let Told::Page(1, 400, d) = &got[1] else {
            panic!("no page")
        };
        assert_eq!(d.size, [400, 600]);
        assert_eq!(
            (d.dots[0], d.dots[400 * 400 + 200]),
            (0xffff_ffff, 0xff00_0000)
        );
    }
}
