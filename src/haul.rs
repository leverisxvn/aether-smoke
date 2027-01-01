//! Files are carried, renamed and thrown away by Windows itself on a thread of its own,
//! for the shell and for the apps. What is thrown away lies in the Recycle Bin, and
//! Windows asks when two files want one name.
use anyhow::{Result, ensure};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::{Receiver, Sender, channel},
};
use windows::Win32::{
    Foundation::*,
    System::{Com::*, DataExchange::*, Memory::*, Ole::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};
use windows::core::{HRESULT, HSTRING, PCWSTR, implement, w};

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Copy(Vec<PathBuf>, PathBuf),
    Move(Vec<PathBuf>, PathBuf),
    Name(PathBuf, String),
    Folder(PathBuf, String),
    Bin(Vec<PathBuf>),
    Undo,
}
/// What became of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    pub good: usize,
    pub bad: usize,
    /// How many jobs can be taken back.
    pub undo: usize,
    /// Something new, to be shown.
    pub fresh: Option<PathBuf>,
    /// Something went into what lay there already. That cannot be taken apart again.
    pub mixed: bool,
}
/// How to take one thing back.
enum Step {
    Home(IShellItem, PathBuf, String),
    /// To the bin, from where it can still be fetched.
    Bin(IShellItem),
}
/// More of them would only keep memory.
const KEPT: usize = 20;
/// Windows asks before it puts one thing into another. In the tests nobody is there
/// to answer.
const ASK: FILEOPERATION_FLAGS = if cfg!(test) {
    FOF_NOCONFIRMATION
} else {
    FILEOPERATION_FLAGS(0)
};
const MOST: usize = 8000;

type Seen = Rc<RefCell<Vec<(PathBuf, Option<IShellItem>)>>>;
#[implement(IFileOperationProgressSink)]
struct Sink(Seen);
impl Sink {
    fn saw(&self, item: Option<&IShellItem>, how: HRESULT, new: Option<&IShellItem>) {
        if let Some(path) = item.and_then(path_of) {
            let new = new.filter(|_| how.is_ok()).cloned();
            self.0.borrow_mut().push((path, new));
        }
    }
}
type Item<'a> = Option<&'a IShellItem>;
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink {
    fn StartOperations(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Item, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        item: Item,
        _: &PCWSTR,
        how: HRESULT,
        new: Item,
    ) -> windows::core::Result<()> {
        self.saw(item, how, new);
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Item, _: Item, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        item: Item,
        _: Item,
        _: &PCWSTR,
        how: HRESULT,
        new: Item,
    ) -> windows::core::Result<()> {
        self.saw(item, how, new);
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Item, _: Item, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        item: Item,
        _: Item,
        _: &PCWSTR,
        how: HRESULT,
        new: Item,
    ) -> windows::core::Result<()> {
        self.saw(item, how, new);
        Ok(())
    }
    fn PreDeleteItem(&self, _: u32, _: Item) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        item: Item,
        how: HRESULT,
        new: Item,
    ) -> windows::core::Result<()> {
        self.saw(item, how, new);
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Item, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        into: Item,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        how: HRESULT,
        new: Item,
    ) -> windows::core::Result<()> {
        self.saw(into, how, new);
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
}
fn path_of(item: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        text.map(PathBuf::from)
    }
}
fn item(path: &Path) -> Result<IShellItem> {
    Ok(unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)? })
}
/// Windows does what `plan` asks for and says what became of each thing.
fn carry(
    flags: FILEOPERATION_FLAGS,
    plan: impl FnOnce(&IFileOperation) -> Result<()>,
) -> Result<Vec<(PathBuf, Option<IShellItem>)>> {
    let seen = Seen::default();
    unsafe {
        let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        work.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR | flags)?;
        // It has no owner. The panel goes when Windows asks something, and would take
        // the question along.
        let sink: IFileOperationProgressSink = Sink(seen.clone()).into();
        let cookie = work.Advise(&sink)?;
        let done = plan(&work).and_then(|()| Ok(work.PerformOperations()?));
        let _ = work.Unadvise(cookie);
        // When the person says no to one of them the others are done all the same.
        if seen.borrow().is_empty() {
            done?;
        }
    }
    Ok(seen.take())
}
const TO_BIN: FILEOPERATION_FLAGS =
    FILEOPERATION_FLAGS(FOFX_RECYCLEONDELETE.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0);

fn perform(job: Job, past: &mut Vec<Vec<Step>>) -> Done {
    let mut done = Done::default();
    let mut steps = vec![];
    // What lies there already is where it should be.
    let job = match job {
        Job::Move(mut v, into) => {
            v.retain(|p| p.parent().is_none_or(|from| !same(from, &into)));
            if v.is_empty() {
                done.undo = past.len();
                return done;
            }
            Job::Move(v, into)
        }
        job => job,
    };
    let count = match &job {
        Job::Copy(v, _) | Job::Move(v, _) | Job::Bin(v) => v.len(),
        _ => 1,
    };
    let result = match job {
        Job::Undo => {
            let Some(back) = past.pop() else {
                return done;
            };
            let count = back.len();
            let result = carry(FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE, |work| {
                for step in &back {
                    unsafe {
                        match step {
                            Step::Home(it, home, name) => {
                                let name = HSTRING::from(name.as_str());
                                work.MoveItem(it, &item(home)?, &name, None)?
                            }
                            Step::Bin(it) => work.DeleteItem(it, None)?,
                        }
                    }
                }
                Ok(())
            });
            let moved = result.unwrap_or_default();
            done.good = moved.iter().filter(|(_, n)| n.is_some()).count().min(count);
            done.bad = count - done.good;
            done.undo = past.len();
            return done;
        }
        Job::Copy(what, into) | Job::Move(what, into) if what.is_empty() || !into.is_dir() => {
            Err(anyhow::anyhow!("nowhere to go"))
        }
        Job::Copy(what, into) => {
            // Beside itself a copy gets a name of its own.
            let twin = what
                .iter()
                .any(|p| p.parent().is_some_and(|from| same(from, &into)));
            let flags = if twin { FOF_RENAMEONCOLLISION } else { ASK };
            let there = already(&what, &into);
            let seen = carry(flags, |work| {
                let into = item(&into)?;
                for p in &what {
                    unsafe { work.CopyItem(&item(p)?, &into, None, None)? };
                }
                Ok(())
            });
            seen.map(|seen| {
                for (from, new) in seen.into_iter().filter(|(p, _)| what.contains(p)) {
                    let Some(new) = new else { continue };
                    done.good += 1;
                    done.fresh = path_of(&new).or(Some(from));
                    if mixed(&new, &there) {
                        done.mixed = true;
                    } else {
                        steps.push(Step::Bin(new));
                    }
                }
            })
        }
        Job::Move(what, into) => {
            let there = already(&what, &into);
            let seen = carry(ASK, |work| {
                let into = item(&into)?;
                for p in &what {
                    unsafe { work.MoveItem(&item(p)?, &into, None, None)? };
                }
                Ok(())
            });
            seen.map(|seen| {
                for (from, new) in seen.into_iter().filter(|(p, _)| what.contains(p)) {
                    let Some(new) = new else { continue };
                    done.good += 1;
                    done.fresh = path_of(&new);
                    if mixed(&new, &there) {
                        done.mixed = true;
                    } else {
                        steps.extend(home(new, &from));
                    }
                }
            })
        }
        Job::Name(what, name) => {
            // Only other capitals: that is still the same one.
            let goal = what.with_file_name(&name);
            let there = goal.exists() && !same(&goal, &what);
            let there = if there { vec![goal] } else { vec![] };
            let seen = carry(ASK, |work| {
                unsafe { work.RenameItem(&item(&what)?, &HSTRING::from(&name), None)? };
                Ok(())
            });
            seen.map(|seen| {
                if let Some(new) = seen.into_iter().find_map(|(_, n)| n) {
                    done.good = 1;
                    done.fresh = path_of(&new);
                    if mixed(&new, &there) {
                        done.mixed = true;
                    } else {
                        steps.extend(home(new, &what));
                    }
                }
            })
        }
        Job::Folder(into, name) => {
            let seen = carry(FOF_RENAMEONCOLLISION, |work| {
                let name = HSTRING::from(&name);
                unsafe { work.NewItem(&item(&into)?, 0x10, &name, None, None)? };
                Ok(())
            });
            seen.map(|seen| {
                if let Some(new) = seen.into_iter().find_map(|(_, n)| n) {
                    done.fresh = path_of(&new);
                    steps.push(Step::Bin(new));
                }
            })
        }
        Job::Bin(what) => {
            let seen = carry(TO_BIN, |work| {
                for p in &what {
                    unsafe { work.DeleteItem(&item(p)?, None)? };
                }
                Ok(())
            });
            seen.map(|seen| {
                let mut gone = 0;
                for (from, new) in seen.into_iter().filter(|(p, _)| what.contains(p)) {
                    gone += usize::from(!from.exists());
                    steps.extend(new.and_then(|n| home(n, &from)));
                }
                done.good = gone;
            })
        }
    };
    if result.is_ok() {
        done.good = done.good.max(steps.len());
    }
    done.bad = count.saturating_sub(done.good);
    if !steps.is_empty() {
        past.push(steps);
        if past.len() > KEPT {
            past.remove(0);
        }
    }
    done.undo = past.len();
    done
}
/// Names in Windows do not know capitals.
fn same(a: &Path, b: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase();
    low(a) == low(b)
}
/// What lies at the goal before anything is done. A folder that is put into one of these
/// becomes one with it: to take that back would take along what was there before.
fn already(what: &[PathBuf], into: &Path) -> Vec<PathBuf> {
    let goal = |p: &PathBuf| Some(into.join(p.file_name()?));
    what.iter()
        .filter_map(goal)
        .filter(|p| p.exists())
        .collect()
}
fn mixed(new: &IShellItem, there: &[PathBuf]) -> bool {
    path_of(new).is_some_and(|p| there.iter().any(|t| same(t, &p)))
}
fn home(new: IShellItem, from: &Path) -> Option<Step> {
    let name = from.file_name()?.to_str()?.to_owned();
    Some(Step::Home(new, from.parent()?.to_owned(), name))
}

/// The thread, and the way to it.
struct Porter {
    jobs: Sender<Job>,
    done: Receiver<Done>,
    busy: usize,
    undo: usize,
}
thread_local! {
    /// It outlives the panel, so that a mistake can be taken back later as well.
    static ONE: RefCell<Option<Porter>> = const { RefCell::new(None) };
}
impl Porter {
    /// `bar` wakes up at the end of each job.
    fn start(bar: HWND) -> Self {
        let (jobs, take) = channel::<Job>();
        let (tell, done) = channel();
        let bar = bar.0;
        let _ = std::thread::Builder::new()
            .name("Porter".into())
            .spawn(move || unsafe {
                let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let mut past = vec![];
                while let Ok(job) = take.recv() {
                    if tell.send(perform(job, &mut past)).is_err() {
                        break;
                    }
                    let _ = PostMessageW(HWND(bar), WM_NULL, WPARAM(0), LPARAM(0));
                }
                drop(past);
                if ready.is_ok() {
                    CoUninitialize();
                }
            });
        Self {
            jobs,
            done,
            busy: 0,
            undo: 0,
        }
    }
}
pub fn give(job: Job, bar: HWND) -> bool {
    ONE.with_borrow_mut(|one| {
        let one = one.get_or_insert_with(|| Porter::start(bar));
        let taken = one.jobs.send(job).is_ok();
        one.busy += usize::from(taken);
        taken
    })
}
pub fn collect() -> Option<Done> {
    ONE.with_borrow_mut(|one| {
        let one = one.as_mut()?;
        let end = one.done.try_recv().ok()?;
        one.busy = one.busy.saturating_sub(1);
        one.undo = end.undo;
        Some(end)
    })
}
/// Whether something is on its way, and whether something can be taken back.
pub fn state() -> (bool, bool) {
    ONE.with_borrow(|one| {
        one.as_ref()
            .map_or((false, false), |p| (p.busy > 0, p.undo > 0))
    })
}

/// Characters that Windows does not take in a name.
pub fn allowed(ch: char) -> bool {
    !ch.is_control() && !"\\/:*?\"<>|".contains(ch)
}
/// A name of a file in two parts. Only the first one is there to be changed.
pub fn parts(path: &Path, folder: bool) -> (String, String) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match name.rfind('.').filter(|i| *i > 0 && !folder) {
        Some(i) => (name[..i].to_owned(), name[i..].to_owned()),
        None => (name.into_owned(), String::new()),
    }
}

struct Opened;
impl Drop for Opened {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
fn effect() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
}
/// Files on the clipboard, the way Explorer leaves and takes them.
pub fn offer(owner: HWND, paths: &[PathBuf], cut: bool) -> Result<()> {
    ensure!(!paths.is_empty() && paths.len() <= MOST, "number of files");
    let paths: Vec<_> = paths.iter().filter_map(|p| p.to_str()).collect();
    let list: Vec<u8> = drop_payload(&paths)
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let how = if cut {
        DROPEFFECT_MOVE
    } else {
        DROPEFFECT_COPY | DROPEFFECT_LINK
    };
    let how = how.0;
    unsafe {
        OpenClipboard(owner)?;
        let _open = Opened;
        EmptyClipboard()?;
        for (kind, data) in [(15, &list[..]), (effect(), &how.to_le_bytes()[..])] {
            let memory = GlobalAlloc(GMEM_MOVEABLE, data.len())?;
            let at = GlobalLock(memory).cast::<u8>();
            ensure!(!at.is_null(), "clipboard memory");
            std::ptr::copy_nonoverlapping(data.as_ptr(), at, data.len());
            let _ = GlobalUnlock(memory);
            // From here it belongs to Windows.
            SetClipboardData(kind, HANDLE(memory.0 as isize))?;
        }
    }
    Ok(())
}
/// True while there are files on the clipboard.
pub fn offered() -> bool {
    unsafe { IsClipboardFormatAvailable(15).is_ok() }
}
/// What lies on the clipboard, and whether it was cut.
pub fn taken(owner: HWND) -> Option<(Vec<PathBuf>, bool)> {
    unsafe {
        OpenClipboard(owner).ok()?;
        let _open = Opened;
        let drop = HDROP(GetClipboardData(15).ok()?.0);
        let count = DragQueryFileW(drop, u32::MAX, None) as usize;
        let mut paths = Vec::with_capacity(count.min(MOST));
        for i in 0..count.min(MOST) as u32 {
            let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            let n = DragQueryFileW(drop, i, Some(&mut name)) as usize;
            paths.push(PathBuf::from(String::from_utf16_lossy(&name[..n])));
        }
        let mut cut = false;
        if let Ok(data) = GetClipboardData(effect()) {
            let memory = HGLOBAL(data.0 as *mut _);
            let at = GlobalLock(memory).cast::<u32>();
            if !at.is_null() && GlobalSize(memory) >= 4 {
                cut = at.read_unaligned() & 3 == 2;
            }
            let _ = GlobalUnlock(memory);
        }
        (!paths.is_empty()).then_some((paths, cut))
    }
}
/// What was cut has arrived, so it cannot be pasted once more.
pub fn settle(owner: HWND) {
    unsafe {
        if OpenClipboard(owner).is_ok() {
            let _open = Opened;
            let _ = EmptyClipboard();
        }
    }
}
/// The shell's own way to say which files are meant, for as long as `f` runs.
pub fn with_drag_data(paths: &[PathBuf], f: impl FnOnce(&IDataObject) -> Result<()>) -> Result<()> {
    use windows::Win32::{
        System::Ole::{OleInitialize, OleUninitialize},
        UI::Shell::{BHID_DataObject, ILCreateFromPathW, SHCreateShellItemArrayFromIDLists},
    };
    ensure!(!paths.is_empty() && paths.len() <= 8000, "selection");
    struct Ole;
    impl Drop for Ole {
        fn drop(&mut self) {
            unsafe { OleUninitialize() }
        }
    }
    unsafe {
        OleInitialize(None)?;
        let _ole = Ole;
        let mut ids = vec![];
        for path in paths {
            if !(path.is_absolute() && path.to_str().is_some_and(|s| !s.contains('\0'))) {
                break;
            }
            let id = ILCreateFromPathW(&HSTRING::from(path.as_os_str()));
            if id.is_null() {
                break;
            }
            ids.push(id.cast_const());
        }
        let array = if ids.len() == paths.len() {
            Some(SHCreateShellItemArrayFromIDLists(&ids))
        } else {
            None
        };
        for id in ids {
            CoTaskMemFree(Some(id.cast()));
        }
        let array = array.ok_or_else(|| anyhow::anyhow!("invalid path"))??;
        let data: IDataObject = array.BindToHandler(None, &BHID_DataObject)?;
        f(&data)
    }
}

// CF_HDROP stores an offset to a double-NUL terminated UTF-16 path list.
pub fn drop_payload(paths: &[&str]) -> Vec<u16> {
    let mut data = vec![0u16; 10];
    data[0] = 20;
    data[8] = 1;
    for p in paths {
        data.extend(p.encode_utf16());
        data.push(0);
    }
    data.push(0);
    data
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Everything that the tests throw away is taken out of the bin again.
    fn empty(item: &IShellItem) {
        let path = path_of(item).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("$R"), "{name}");
        let note = path.with_file_name(name.replacen("$R", "$I", 1));
        if path.is_dir() {
            std::fs::remove_dir_all(&path).unwrap();
        } else {
            std::fs::remove_file(&path).unwrap();
        }
        let _ = std::fs::remove_file(note);
    }
    #[test]
    fn files_are_carried_and_everything_can_be_taken_back() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = std::env::temp_dir().join(format!("aether-porter-{}", std::process::id()));
        let there = dir.join("Đích");
        std::fs::create_dir_all(&there).unwrap();
        let (a, b) = (dir.join("a.txt"), dir.join("Thư mục b"));
        std::fs::write(&a, "a").unwrap();
        std::fs::create_dir(&b).unwrap();
        std::fs::write(b.join("trong.txt"), "b").unwrap();
        let mut past = vec![];
        let mut run = |job| perform(job, &mut past);
        // There and back.
        let end = run(Job::Move(vec![a.clone(), b.clone()], there.clone()));
        assert_eq!((end.good, end.bad, end.undo), (2, 0, 1));
        assert!(there.join("Thư mục b/trong.txt").exists() && !a.exists() && !b.exists());
        let end = run(Job::Undo);
        assert_eq!((end.good, end.bad, end.undo), (2, 0, 0));
        assert!(a.exists() && b.join("trong.txt").exists());
        // To where it is.
        let end = run(Job::Move(vec![a.clone()], dir.clone()));
        assert_eq!((end.good, end.bad, end.undo), (0, 0, 0));
        // Another name.
        let end = run(Job::Name(a.clone(), "Tên khác.txt".into()));
        assert_eq!((end.good, end.fresh), (1, Some(dir.join("Tên khác.txt"))));
        run(Job::Undo);
        assert!(a.exists() && !dir.join("Tên khác.txt").exists());
        // Into the bin and out of it again.
        let end = run(Job::Bin(vec![a.clone(), b.clone()]));
        assert_eq!((end.good, end.bad, end.undo), (2, 0, 1));
        assert!(!a.exists() && !b.exists());
        let end = run(Job::Undo);
        assert_eq!((end.good, end.bad), (2, 0));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(b.join("trong.txt")).unwrap(), "b");
        // A copy beside itself, and a new folder: both only have the way to the bin.
        let end = run(Job::Copy(vec![a.clone()], dir.clone()));
        assert_eq!((end.good, end.bad), (1, 0));
        let twin = end.fresh.unwrap();
        assert!(twin.exists() && twin != a);
        let end = run(Job::Folder(dir.clone(), "Mới".into()));
        assert_eq!(end.fresh, Some(dir.join("Mới")));
        assert!(dir.join("Mới").is_dir());
        // Into a folder of the same name. What was there before must not go along when
        // the last thing is taken back.
        let old = there.join("Thư mục b");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("có sẵn.txt"), "cũ").unwrap();
        let end = run(Job::Copy(vec![b.clone()], there.clone()));
        assert_eq!((end.good, end.bad, end.mixed, end.undo), (1, 0, true, 2));
        assert!(old.join("có sẵn.txt").exists() && old.join("trong.txt").exists());
        std::fs::remove_file(old.join("trong.txt")).unwrap();
        let end = run(Job::Move(vec![b.clone()], there.clone()));
        assert_eq!((end.good, end.bad, end.mixed, end.undo), (1, 0, true, 2));
        assert!(old.join("có sẵn.txt").exists() && old.join("trong.txt").exists());
        // Other capitals only: the same file, and the way back is there.
        let end = run(Job::Name(a.clone(), "A.TXT".into()));
        assert_eq!((end.good, end.mixed, end.undo), (1, false, 3));
        let end = run(Job::Undo);
        assert_eq!((end.good, end.bad, end.undo), (1, 0, 2));
        // Nothing there, nothing done.
        let end = run(Job::Bin(vec![dir.join("không có")]));
        assert_eq!((end.good, end.bad), (0, 1));
        let steps: Vec<_> = past.drain(..).flatten().collect();
        assert_eq!(steps.len(), 2);
        let seen = carry(TO_BIN, |work| {
            for step in &steps {
                let Step::Bin(it) = step else { unreachable!() };
                unsafe { work.DeleteItem(it, None)? };
            }
            Ok(())
        })
        .unwrap();
        assert!(!twin.exists() && !dir.join("Mới").exists());
        for (_, gone) in seen {
            empty(&gone.unwrap());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
