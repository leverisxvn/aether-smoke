//! A desk stores rectangles and a user-protected launch receipt, never raw titles or arguments.
use super::*;
#[path = "reopen.rs"]
pub(crate) mod reopen;
pub(super) use reopen::Launch;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use windows::{Win32::System::Threading::*, core::PWSTR};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub(in super::super) struct Key {
    pub(in super::super) exe: String,
    class: String,
    pub(in super::super) caption: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app_id: Option<String>,
}
impl Key {
    /// A program by its file alone, before it has a window.
    pub(in super::super) fn at(exe: String) -> Self {
        Self {
            exe: exe.to_lowercase(),
            class: String::new(),
            caption: 0,
            app_id: None,
        }
    }
    /// A program of the Store by its name there. Its file is written in the
    /// manifest of its package.
    pub(in super::super) fn package(id: &str) -> Option<Self> {
        use windows::{Win32::Storage::Packaging::Appx::*, core::HSTRING};
        let (family, app) = id.split_once('!')?;
        let mut buf = [0u16; 4096];
        let mut len = buf.len() as u32;
        let mut names = [PWSTR::null(); 16];
        let mut count = names.len() as u32;
        let text = |v: &[u16]| String::from_utf16_lossy(v);
        unsafe {
            GetPackagesByPackageFamily(
                &HSTRING::from(family),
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
                let full = windows::core::PCWSTR(name.0);
                if name.is_null()
                    || GetPackagePathByFullName(full, &mut n, PWSTR(out.as_mut_ptr())).is_err()
                    || n <= 1
                    || n as usize > out.len()
                {
                    continue;
                }
                let dir = PathBuf::from(text(&out[..(n - 1) as usize]));
                let sheet = dir.join("AppxManifest.xml");
                if fs::metadata(&sheet).ok()?.len() > 1 << 20 {
                    continue;
                }
                let Some(exe) = fs::read_to_string(sheet)
                    .ok()
                    .and_then(|s| executable(&s, app))
                else {
                    continue;
                };
                let mut key = Self::at(dir.join(exe).to_str()?.replace('/', "\\"));
                key.app_id = Some(id.to_owned());
                return Some(key);
            }
        }
        None
    }
    /// One of the apps of Aether, by its name.
    pub(in super::super) fn own(face: &str) -> Option<Self> {
        crate::suite::which(face)?;
        let mut key = Self::at(crate::suite::exe()?.to_str()?.into());
        key.app_id = Some(face.into());
        Some(key)
    }
    pub(in super::super) fn store(&self) -> bool {
        self.app_id.is_some()
    }
    /// What a launcher shows for it: a name in the Store, or a file.
    pub(in super::super) fn face(&self) -> String {
        match &self.app_id {
            Some(id) if id.starts_with(crate::suite::OWN) => id.clone(),
            Some(id) => format!("{}{id}", crate::actions::STORE),
            None => self.exe.clone(),
        }
    }
    pub(in super::super) fn read(o: Owner) -> Option<Self> {
        if !o.current() {
            return None;
        }
        let mut class = [0u16; 256];
        let mut title = [0u16; 1024];
        let mut exe = [0u16; 2048];
        unsafe {
            let cn = GetClassNameW(o.hwnd, &mut class);
            let tn = GetWindowTextW(o.hwnd, &mut title);
            if cn <= 0 || tn <= 0 {
                return None;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, o.pid).ok()?;
            let mut len = exe.len() as u32;
            let result = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_FORMAT(0),
                PWSTR(exe.as_mut_ptr()),
                &mut len,
            );
            let mut id = [0u16; 256];
            let mut size = id.len() as u32;
            let app_id = if windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId(
                process,
                &mut size,
                PWSTR(id.as_mut_ptr()),
            ) == ERROR_SUCCESS
                && size > 1
                && size <= 256
            {
                String::from_utf16(&id[..size as usize - 1]).ok()
            } else {
                None
            };
            let _ = CloseHandle(process);
            result.ok()?;
            if !o.current() {
                return None;
            }
            let exe = String::from_utf16(&exe[..len as usize])
                .ok()?
                .to_lowercase();
            // One process of Windows holds the windows of many of its programs.
            let app_id = app_id.or_else(|| {
                exe.ends_with(r"\applicationframehost.exe")
                    .then(|| tenant(o.hwnd))
                    .flatten()
            });
            // One program of Aether has windows of several apps.
            let app_id = app_id.or_else(|| {
                exe.ends_with(r"\aether app.exe")
                    .then(|| crate::suite::of(o.hwnd).map(crate::suite::face))
                    .flatten()
            });
            // Non-secret disambiguator for two windows of the same application.
            let caption = title[..tn as usize]
                .iter()
                .fold(0xcbf29ce484222325u64, |h, &c| {
                    (h ^ c as u64).wrapping_mul(0x100000001b3)
                });
            Some(Self {
                exe,
                class: String::from_utf16(&class[..cn as usize]).ok()?,
                caption,
                app_id,
            })
        }
    }
    fn app(&self, b: &Self) -> bool {
        self.program(b) && self.class == b.class
    }
    pub(in super::super) fn program(&self, b: &Self) -> bool {
        match (&self.app_id, &b.app_id) {
            (Some(a), Some(b)) => a == b,
            _ => self.exe == b.exe,
        }
    }
}

/// The program that a window belongs to, as the window itself says.
fn tenant(h: HWND) -> Option<String> {
    use windows::Win32::UI::Shell::PropertiesSystem::*;
    const ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 5,
    };
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let value = store.GetValue(&ID).ok()?;
        let text = windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc(&value)
            .ok()?;
        let id = text.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(text.0.cast()));
        id.filter(|id| id.contains('!') && id.len() < 256)
    }
}
/// The file of one program in the manifest of its package. Only the two
/// attributes that are needed are looked for.
fn executable(sheet: &str, app: &str) -> Option<String> {
    let value = |tag: &str, name: &str| {
        let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        let rest = &tag[from..];
        Some(rest[..rest.find('"')?].to_owned())
    };
    sheet.split("<Application").skip(1).find_map(|part| {
        // The list of programs starts with the same letters.
        if !part.starts_with(char::is_whitespace) {
            return None;
        }
        let tag: String = part[..part.find('>')?]
            .split_whitespace()
            .flat_map(|w| [" ", w])
            .collect();
        (value(&tag, "Id")? == app).then(|| value(&tag, "Executable"))?
    })
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    key: Key,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    token: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    contents: Vec<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    bounds: [i32; 4],
    work: [i32; 4],
    show: u32,
}
use super::super::displays::{remap, work};
impl Record {
    fn capture(o: Owner, p: WINDOWPLACEMENT) -> Option<Self> {
        let r = p.rcNormalPosition;
        let work = work(unsafe { MonitorFromWindow(o.hwnd, MONITOR_DEFAULTTONEAREST) })?;
        let key = Key::read(o)?;
        let item = Self {
            contents: vec![],
            token: reopen::receipt(&key).unwrap_or_default(),
            key,
            name: String::new(),
            bounds: [r.left, r.top, r.right, r.bottom],
            work,
            show: p.showCmd,
        };
        item.valid().then_some(item)
    }
    fn valid(&self) -> bool {
        let [l, t, r, b] = self.bounds;
        self.name.chars().count() <= 24
            && !self.name.chars().any(char::is_control)
            && self.contents.len() <= 32768
            && self.token.len() <= 32768
            && !self.key.exe.is_empty()
            && self.key.exe.len() <= 8192
            && !self.key.class.is_empty()
            && self.key.class.len() <= 1024
            && self
                .bounds
                .iter()
                .chain(&self.work)
                .all(|v| (-131072..=131072).contains(v))
            && r > l
            && b > t
            && self.work[2] > 0
            && self.work[3] > 0
            && (1..=3).contains(&self.show)
    }
    fn position(&self) -> Option<WINDOWPLACEMENT> {
        let [x, y, w, h] = self.work;
        let [left, top, right, bottom] = self.bounds;
        let next = work(unsafe {
            MonitorFromPoint(
                POINT {
                    x: x + w / 2,
                    y: y + h / 2,
                },
                MONITOR_DEFAULTTONEAREST,
            )
        })?;
        let [nx, ny, nw, nh] = next;
        let rect =
            if next == self.work && left < nx + nw && right > nx && top < ny + nh && bottom > ny {
                RECT {
                    left,
                    top,
                    right,
                    bottom,
                }
            } else {
                remap(
                    RECT {
                        left,
                        top,
                        right,
                        bottom,
                    },
                    self.work,
                    next,
                )
            };
        Some(WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            showCmd: match self.show {
                2 => SW_SHOWMINNOACTIVE.0 as u32,
                3 => SW_SHOWMAXIMIZED.0 as u32,
                _ => SW_SHOWNOACTIVATE.0 as u32,
            },
            rcNormalPosition: rect,
            ptMinPosition: POINT { x: -1, y: -1 },
            ptMaxPosition: POINT { x: -1, y: -1 },
            ..Default::default()
        })
    }
}
#[derive(Default)]
pub(super) struct Store {
    pub(super) root: Option<PathBuf>,
    running: Vec<Key>,
    saved: [Vec<Record>; 3],
    bound: [Vec<Option<Owner>>; 3],
}
const MAX: u64 = 448 * 1024;
fn path(root: &Path, i: usize) -> PathBuf {
    root.join(format!("desk-{}-v1.json", i + 1))
}
impl Store {
    pub fn load(&mut self, root: PathBuf) {
        if self.root.is_some() {
            return;
        }
        for (i, slot) in self.saved.iter_mut().enumerate() {
            let Ok(file) = fs::File::open(path(&root, i)) else {
                continue;
            };
            let mut bytes = Vec::new();
            if file.take(MAX + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX {
                continue;
            }
            if let Ok(records) = serde_json::from_slice::<Vec<Record>>(&bytes)
                && (1..=arrange::MOST).contains(&records.len())
                && records.iter().all(Record::valid)
            {
                *slot = records;
            }
        }
        self.root = Some(root);
    }
    pub fn count(&self, i: usize) -> usize {
        self.saved.get(i).map_or(0, Vec::len)
    }
    pub fn member(&self, i: usize, j: usize) -> Option<Owner> {
        self.bound.get(i)?.get(j).copied().flatten()
    }
    pub fn label(&self, i: usize) -> Option<&str> {
        self.saved
            .get(i)?
            .first()
            .map(|r| r.name.as_str())
            .filter(|s| !s.is_empty())
    }
    pub fn contains_app(&self, slot: usize, id: &str) -> bool {
        !id.is_empty()
            && self.saved.get(slot).is_some_and(|rows| {
                rows.iter().any(|r| {
                    r.key
                        .app_id
                        .as_ref()
                        .is_some_and(|a| a.eq_ignore_ascii_case(id))
                })
            })
    }
    pub fn outline(&self, slot: usize, j: usize) -> Option<[f32; 4]> {
        let r = self.saved.get(slot)?.get(j)?;
        if r.show == 3 {
            return Some([0., 0., 1., 1.]);
        }
        if r.show == 2 {
            return Some([0.05, 0.82, 0.43, 0.18]);
        }
        let [x, y, w, h] = r.work;
        let [l, t, right, bottom] = r.bounds;
        let axis = |lo: i32, hi: i32, start: i32, span: i32| {
            let size = ((hi - lo) as f32 / span as f32).clamp(0.18, 1.);
            let pos = ((lo - start) as f32 / span as f32).clamp(0., 1. - size);
            (pos, size)
        };
        let (left, width) = axis(l, right, x, w);
        let (top, height) = axis(t, bottom, y, h);
        Some([left, top, width, height])
    }
    pub fn face(&self, i: usize, j: usize) -> Option<String> {
        Some(self.saved.get(i)?.get(j)?.key.face())
    }
    pub fn executable(&self, i: usize, j: usize) -> Option<&str> {
        Path::new(&self.saved.get(i)?.get(j)?.key.exe)
            .file_stem()?
            .to_str()
    }
    pub fn launchable(&self, i: usize, j: usize) -> bool {
        self.saved
            .get(i)
            .and_then(|d| d.get(j))
            .is_some_and(|r| !r.token.is_empty() && !self.running.iter().any(|k| k.program(&r.key)))
    }
    /// Whether its program can be started again when the window is closed.
    pub fn known(&self, i: usize, j: usize) -> bool {
        let row = self.saved.get(i).and_then(|d| d.get(j));
        row.is_some_and(|r| !r.token.is_empty())
    }
    /// How many windows of this place are of the same program as that one.
    pub fn kin(&self, i: usize, j: usize) -> Vec<usize> {
        let Some(rows) = self.saved.get(i).filter(|r| j < r.len()) else {
            return vec![j];
        };
        let same = |n: &usize| rows[*n].key.program(&rows[j].key);
        (0..rows.len()).filter(same).collect()
    }
    pub fn place(&self, i: usize, j: usize) -> Option<WINDOWPLACEMENT> {
        self.saved.get(i)?.get(j)?.position()
    }
    pub fn missing(&self, i: usize) -> Vec<Launch> {
        let routes = self.routes(i);
        self.missing_except(i, &routes)
    }
    pub fn routes(&self, i: usize) -> Vec<crate::browser_link::Route> {
        if !cfg!(feature = "sessions") {
            return Vec::new();
        }
        self.root
            .as_ref()
            .map(|p| crate::browser_link::routes(p, i + 1))
            .unwrap_or_default()
    }
    fn missing_except(&self, i: usize, profiles: &[crate::browser_link::Route]) -> Vec<Launch> {
        let mut result = Vec::new();
        for (j, r) in self.saved[i].iter().enumerate() {
            if profiles.iter().any(|p| {
                self.executable(i, j)
                    == Some(if p.browser == "chrome" {
                        "chrome"
                    } else {
                        "msedge"
                    })
            }) {
                continue;
            }
            if self.member(i, j).is_none()
                && self.launchable(i, j)
                && let Some(launch) = reopen::decode(&r.key, &r.token)
                && !result.contains(&launch)
            {
                result.push(launch)
            }
        }
        result
    }
    // Upgrade only from a complete, unambiguous set of live bindings. The
    // rectangles and show state must never change during authorization.
    pub fn authorize(&mut self, i: usize) -> Result<usize> {
        let mut rows = self.saved[i].clone();
        ensure!(!rows.is_empty(), "No desk");
        let mut count = 0;
        for (j, row) in rows.iter_mut().enumerate() {
            let key = self
                .member(i, j)
                .and_then(Key::read)
                .ok_or_else(|| anyhow::anyhow!("Unbound member"))?;
            ensure!(row.key.app(&key), "Application changed");
            row.token = reopen::receipt(&key).unwrap_or_default();
            count += usize::from(!row.token.is_empty());
            row.key = key;
        }
        ensure!(count > 0, "No supported applications");
        let (manual, auto) = self
            .read_items(i)
            .ok_or_else(|| anyhow::anyhow!("Unreadable content"))?;
        Self::encode(i, &mut rows[0], &manual, &auto)?;
        self.persist(i, &rows)?;
        self.saved[i] = rows;
        Ok(count)
    }
    pub fn rename(&mut self, i: usize, title: &str) -> Result<()> {
        let mut rows = self.saved[i].clone();
        ensure!(!rows.is_empty(), "No layout");
        rows[0].name = title
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(24)
            .collect();
        self.persist(i, &rows)?;
        self.saved[i] = rows;
        Ok(())
    }
    fn read_items(&self, i: usize) -> Option<(Vec<String>, Vec<String>)> {
        let row = self.saved.get(i)?.first()?;
        if row.contents.is_empty() {
            return Some(Default::default());
        }
        let (sealed, sum) = row.contents.split_last_chunk::<4>()?;
        if crc32fast::hash(sealed) != u32::from_le_bytes(*sum) {
            return None;
        }
        let bytes = reopen::protect(sealed, false)?;
        let (tag, slot, key, manual, auto): (String, usize, Key, Vec<String>, Vec<String>) =
            serde_json::from_slice(&bytes).ok()?;
        (tag == "Aether.Items.1" && slot == i && key == row.key && manual.len() + auto.len() <= 32)
            .then_some((manual, auto))
    }
    fn encode(i: usize, row: &mut Record, manual: &[String], auto: &[String]) -> Result<()> {
        ensure!(manual.len() + auto.len() <= 32, "Too many items");
        if manual.is_empty() && auto.is_empty() {
            row.contents.clear();
            return Ok(());
        }
        let data = serde_json::to_vec(&("Aether.Items.1", i, &row.key, manual, auto))?;
        ensure!(data.len() <= 30000, "Too large");
        row.contents =
            reopen::protect(&data, true).ok_or_else(|| anyhow::anyhow!("Protection failed"))?;
        row.contents
            .extend_from_slice(&crc32fast::hash(&row.contents).to_le_bytes());
        Ok(())
    }
    pub fn items(&self, i: usize) -> Vec<String> {
        let (mut a, b) = self.read_items(i).unwrap_or_default();
        for v in b {
            if !a.contains(&v) {
                a.push(v)
            }
        }
        a
    }
    pub fn change(&mut self, i: usize, add: Vec<String>, remove: Option<&str>) -> Result<()> {
        let (mut a, mut b) = self
            .read_items(i)
            .ok_or_else(|| anyhow::anyhow!("Missing desk"))?;
        if let Some(path) = remove {
            a.retain(|s| s != path);
            b.retain(|s| s != path)
        }
        for path in add {
            ensure!(resources::kind(&path).is_some(), "Invalid resource");
            if !a.contains(&path) && !b.contains(&path) {
                a.push(path)
            }
        }
        let mut rows = self.saved[i].clone();
        Self::encode(i, &mut rows[0], &a, &b)?;
        self.persist(i, &rows)?;
        self.saved[i] = rows;
        Ok(())
    }
    fn persist(&self, i: usize, rows: &[Record]) -> Result<()> {
        let dir = self
            .root
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("No folder"))?;
        let dest = path(dir, i);
        let bytes = serde_json::to_vec(rows)?;
        ensure!(bytes.len() as u64 <= MAX, "layout size");
        fs::create_dir_all(dir)?;
        let temp = dest.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = fs::File::create_new(&temp)?;
        let result = (|| -> std::io::Result<()> {
            f.write_all(&bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&temp, &dest)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result?;
        Ok(())
    }
    pub fn save(&mut self, i: usize, l: Option<&Layout>) -> Result<()> {
        let Some(dir) = self.root.as_deref() else {
            return Ok(());
        };
        let dest = path(dir, i);
        if let Some(l) = l {
            let mut rows =
                l.0.iter()
                    .map(|&(o, p)| Record::capture(o, p))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| anyhow::anyhow!("window identity unavailable"))?;
            let manual = if self.saved[i].is_empty() {
                vec![]
            } else {
                self.read_items(i)
                    .ok_or_else(|| anyhow::anyhow!("Unreadable content"))?
                    .0
            };
            let mut folders = vec![];
            if rows.iter().any(|r| r.key.class == "CabinetWClass") {
                for (hwnd, path) in resources::explorer() {
                    if l.0.iter().any(|(o, _)| o.hwnd == hwnd) && !folders.contains(&path) {
                        folders.push(path)
                    }
                }
            }
            for ((o, _), row) in l.0.iter().zip(&rows) {
                if let Some(doc) = resources::office(o.hwnd, &row.key.class)
                    && o.current()
                    && !folders.contains(&doc)
                {
                    folders.push(doc)
                }
            }
            Self::encode(i, &mut rows[0], &manual, &folders)?;
            if let Some(first) = rows.first_mut() {
                first.name = self.label(i).unwrap_or_default().to_owned()
            }
            self.persist(i, &rows)?;
            self.saved[i] = rows;
            self.bound[i] = l.0.iter().map(|v| Some(v.0)).collect();
        } else {
            match fs::remove_file(dest) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
            for route in crate::browser_link::routes(dir, i + 1) {
                for suffix in ["json", "request", "reply"] {
                    let _ = fs::remove_file(route.path(dir, suffix));
                }
            }
            self.saved[i].clear();
            self.bound[i].clear();
        }
        Ok(())
    }
    pub fn rebind(&mut self, owners: &[Owner], slots: &mut [Option<Layout>; 3]) {
        if self.saved.iter().all(Vec::is_empty) {
            return;
        }
        let candidates: Vec<_> = owners
            .iter()
            .filter_map(|&o| Some((o, Key::read(o)?)))
            .collect();
        self.running = candidates.iter().map(|(_, k)| k.clone()).collect();
        for (i, slot) in slots.iter_mut().enumerate() {
            if self.saved[i].is_empty() {
                continue;
            }
            self.bound[i] = bind(&self.saved[i], &candidates, &self.bound[i]);
            *slot = Some(Layout(
                self.bound[i]
                    .iter()
                    .zip(&self.saved[i])
                    .filter_map(|(&o, r)| Some((o?, r.position()?)))
                    .collect(),
            ));
        }
    }
}
// Still-live owners win. Otherwise require a unique match in both directions.
// A changed title is accepted only for a single saved and single live instance.
fn bind(
    rows: &[Record],
    candidates: &[(Owner, Key)],
    previous: &[Option<Owner>],
) -> Vec<Option<Owner>> {
    let specific = |k: &Key| matches!(k.class.as_str(), "CabinetWClass" | "OpusApp" | "XLMAIN");
    let mut out = vec![None; rows.len()];
    for (i, r) in rows.iter().enumerate() {
        if let Some(Some(o)) = previous.get(i)
            && candidates.iter().any(|(h, k)| {
                h == o && k.app(&r.key) && (!specific(&r.key) || k.caption == r.key.caption)
            })
        {
            out[i] = Some(*o)
        }
    }
    for exact in [true, false] {
        for (i, r) in rows.iter().enumerate() {
            if out[i].is_some() || (!exact && specific(&r.key)) {
                continue;
            }
            let same = |k: &Key| {
                if exact {
                    k.app(&r.key) && k.caption == r.key.caption
                } else {
                    k.app(&r.key)
                }
            };
            if rows.iter().filter(|s| same(&s.key)).count() != 1 {
                continue;
            }
            let mut found = candidates.iter().filter(|(_, k)| same(k));
            if let Some(&(o, _)) = found.next()
                && found.next().is_none()
                && !out.contains(&Some(o))
            {
                out[i] = Some(o)
            }
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_links_only_surface_in_sessions_build() {
        let root = std::env::temp_dir().join(format!("aether_routes_{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let r = crate::browser_link::Route {
            id: "b".repeat(32),
            browser: "edge".into(),
            profile: "Default".into(),
            desk: 1,
        };
        let file = r.path(&root, "json");
        fs::write(&file, serde_json::to_vec(&r).unwrap()).unwrap();
        let mut store = Store::default();
        store.load(root.clone());
        assert_eq!(
            store.routes(0).len(),
            usize::from(cfg!(feature = "sessions"))
        );
        assert!(file.exists());
        fs::remove_file(file).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn migration_preserves_positions_and_matches_only_known_packages() {
        let key = Key {
            exe: "app.exe".into(),
            class: "A".into(),
            caption: 42,
            app_id: Some("Studio!Bar".into()),
        };
        let mut data = Store::default();
        data.saved[1].push(Record {
            key,
            contents: vec![],
            token: Vec::new(),
            bounds: [-1920, 0, -960, 540],
            work: [-1920, 0, 1920, 1080],
            show: 1,
            name: String::new(),
        });
        assert_eq!(data.outline(1, 0), Some([0., 0., 0.5, 0.5]));
        assert!(data.contains_app(1, "studio!bar"));
        assert!(!data.contains_app(1, "studio"));
        assert!(!data.contains_app(0, "Studio!Bar"));
        assert!(data.missing(1).is_empty());
        assert!(data.authorize(1).is_err());
        assert_eq!(data.saved[1][0].bounds, [-1920, 0, -960, 540]);
    }
    #[test]
    fn encrypted_resources_survive_restart_and_reject_replay() {
        let root = std::env::temp_dir().join(format!(
            "aether-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&root).unwrap();
        let doc = root.join("Bản thảo 27.txt");
        fs::write(&doc, b"sample").unwrap();
        let mut data = Store::default();
        data.load(root.clone());
        data.saved[0].push(Record {
            key: Key {
                exe: "test".into(),
                class: "fixture".into(),
                caption: 1,
                app_id: None,
            },
            contents: vec![],
            token: vec![],
            name: String::new(),
            bounds: [0, 0, 100, 100],
            work: [0, 0, 500, 500],
            show: 1,
        });
        let items = vec![
            doc.to_str().unwrap().to_string(),
            root.to_str().unwrap().to_string(),
            "https://example.test/path?a=1#p".into(),
            "https://example.test/b".into(),
        ];
        data.change(0, items.clone(), None).unwrap();
        data.change(0, items.clone(), None).unwrap();
        let bytes = fs::read_to_string(path(&root, 0)).unwrap();
        assert!(!bytes.contains("example.test") && !bytes.contains("Bản thảo"));
        let mut second = Store::default();
        second.load(root.clone());
        assert_eq!(second.items(0), items);
        let mut bar = State::default();
        bar.desks.load(root.clone());
        let front = Owner::demo(0);
        bar.desks.slots[0] = Some(Layout::demo(&[front]));
        bar.foreground = Some(front);
        bar.owners.push(front);
        assert!(
            bar.context_results("here: ban thao")
                .iter()
                .any(|r| r.action == Action::Resource(items[0].clone()))
        );
        let found = bar.context_results("ws: ban thao");
        assert_eq!(found[0].action, Action::Workspace(0));
        second.saved[1] = second.saved[0].clone();
        assert!(second.items(1).is_empty());
        fs::remove_file(doc).unwrap();
        assert!(!resources::open(&items[0]));
        second.change(0, vec![], Some(&items[0])).unwrap();
        assert_eq!(second.items(0), items[1..]);
        second.saved[0][0].contents[12] ^= 12;
        assert!(second.items(0).is_empty());
        fs::remove_file(path(&root, 0)).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn same_app_collision_and_partial_reconnect() {
        let row = |n| Record {
            contents: vec![],
            token: Vec::new(),
            name: String::new(),
            key: Key {
                app_id: None,
                exe: "x".into(),
                class: "editor".into(),
                caption: n,
            },
            bounds: [0, 0, 80, 70],
            work: [0, 0, 80, 70],
            show: 1,
        };
        let a = Owner::demo(0);
        let b = Owner::demo(1);
        let run = |r: &[Record], c: &[(Owner, Key)]| {
            bind(r, c, &[])
                .iter()
                .map(|o| o.map(|o| o.hwnd))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            run(&[row(1), row(2)], &[(b, row(2).key), (a, row(1).key)]),
            [Some(a.hwnd), Some(b.hwnd)]
        );
        assert_eq!(
            run(&[row(1), row(2)], &[(b, row(2).key)]),
            [None, Some(b.hwnd)]
        );
        assert_eq!(run(&[row(1)], &[(b, row(1).key), (a, row(1).key)]), [None]);
        assert_eq!(run(&[row(1)], &[(a, row(4).key)]), [Some(a.hwnd)]);
        assert!(
            !Record {
                bounds: [i32::MIN, 0, 0, 0],
                ..row(1)
            }
            .valid()
        );
    }
}
