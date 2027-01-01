//! Files in the hand: over the folders of a panel, or on the way to another program.
use super::*;
pub(super) use crate::haul::*;
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::Win32::System::{Ole::*, SystemServices::*};
use windows::Win32::UI::Shell::*;
use windows::core::implement;

/// A folder that is in sight while something is dragged, and how it lights up.
pub(super) struct Zone {
    pub at: RECT,
    pub dir: PathBuf,
    pub plates: [material::Plate; 2],
}
type Landing = Rc<Cell<Option<(usize, bool)>>>;
#[implement(IDropTarget)]
struct Yard {
    window: HWND,
    zones: Rc<Vec<Zone>>,
    /// The drive that the files are on.
    root: Option<PathBuf>,
    over: Cell<Option<usize>>,
    landing: Landing,
}
impl Yard {
    fn look(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL) -> DROPEFFECT {
        let mut at = POINT { x: pt.x, y: pt.y };
        let known = unsafe { ScreenToClient(self.window, &mut at) }.as_bool();
        let over = self
            .zones
            .iter()
            .position(|z| known && unsafe { PtInRect(&z.at, at) }.as_bool());
        if over != self.over.replace(over)
            && let Some(z) = over.and_then(|i| self.zones.get(i))
        {
            let [body, spot] = z.plates;
            surface::shape(self.window, body, spot);
        }
        let Some(z) = over.and_then(|i| self.zones.get(i)) else {
            return DROPEFFECT_NONE;
        };
        let same = self.root.as_deref() == root(&z.dir).as_deref();
        if same && keys.0 & MK_CONTROL.0 == 0 {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        }
    }
}
fn root(path: &Path) -> Option<PathBuf> {
    path.ancestors().last().map(Path::to_owned)
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Yard {
    fn DragEnter(
        &self,
        _: Option<&IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe { *effect = self.look(keys, pt) };
        Ok(())
    }
    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe { *effect = self.look(keys, pt) };
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        self.over.set(None);
        Ok(())
    }
    fn Drop(
        &self,
        _: Option<&IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let how = self.look(keys, pt);
        if let Some(i) = self.over.get() {
            self.landing.set(Some((i, how == DROPEFFECT_MOVE)));
        }
        // The porter does it. Nobody else has to.
        unsafe { *effect = DROPEFFECT_NONE };
        Ok(())
    }
}
/// Lets the person carry files to another program, or to one of the folders in
/// sight. That is what is given back then: which one, and whether to move them.
pub(super) fn drag(window: HWND, paths: &[PathBuf], zones: Vec<Zone>) -> Option<Job> {
    if !paths.iter().all(|p| drawer::valid(p)) {
        return None;
    }
    let zones = Rc::new(zones);
    let landing = Landing::default();
    let yard: IDropTarget = Yard {
        window,
        zones: zones.clone(),
        root: root(paths.first()?),
        over: Cell::new(None),
        landing: landing.clone(),
    }
    .into();
    let _ = with_drag_data(paths, |data| {
        unsafe {
            RegisterDragDrop(window, &yard)?;
            let every = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
            let done = SHDoDragDrop(window, data, None, every);
            let _ = RevokeDragDrop(window);
            done?;
        }
        Ok(())
    });
    let (i, moved) = landing.get()?;
    let into = zones.get(i)?.dir.clone();
    let paths = paths.to_vec();
    Some(if moved {
        Job::Move(paths, into)
    } else {
        Job::Copy(paths, into)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// In a window station of its own, whose clipboard is not the one of the person.
    /// The whole process goes there, so this one runs alone.
    #[test]
    #[ignore = "changes the window station of the process"]
    fn the_clipboard_carries_files_like_explorer() {
        use windows::Win32::System::StationsAndDesktops::*;
        let home = unsafe { GetProcessWindowStation().unwrap() };
        unsafe {
            let own = CreateWindowStationW(None, 0, 0x37f, None).unwrap();
            SetProcessWindowStation(own).unwrap();
        }
        assert!(!offered() && taken(HWND(0)).is_none());
        let files = [r"C:\Ảnh\đêm.png", r"C:\Tài liệu"].map(PathBuf::from);
        for cut in [false, true] {
            offer(HWND(0), &files, cut).unwrap();
            assert!(offered());
            assert_eq!(taken(HWND(0)), Some((files.to_vec(), cut)));
        }
        settle(HWND(0));
        assert!(!offered());
        unsafe { SetProcessWindowStation(home).unwrap() };
    }
    #[test]
    fn a_name_keeps_its_ending() {
        let two = |p: &str, folder| parts(Path::new(p), folder);
        let is = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(two(r"C:\x\a.tar.gz", false), is("a.tar", ".gz"));
        assert_eq!(two(r"C:\x\bản 1.0", true), is("bản 1.0", ""));
        assert_eq!(two(r"C:\x\.gitignore", false), is(".gitignore", ""));
        assert!(allowed('ữ') && !allowed('?') && !allowed('\n'));
    }
}
