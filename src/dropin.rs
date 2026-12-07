//! Drop target for the file list. While dragging it forwards to the shell drop
//! target of the folder under the cursor (a folder row, or the current folder),
//! so the cursor and default effect match Explorer. A left-button drop of files
//! that would copy or move is done by Hyas itself (`View::dropped`), so it
//! lands in the undo history; links, right-button drops (the shell's menu) and
//! virtual items still go to the shell.

use std::cell::RefCell;
use std::path::PathBuf;

use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::System::Com::{CoCreateInstance, IDataObject, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::{IDropTarget, IDropTarget_Impl, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};

const MK_BUTTONS: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(MK_LBUTTON.0 | MK_RBUTTON.0 | MK_MBUTTON.0);
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};

/// Callbacks into the view (kept as plain fns so this module stays UI-agnostic).
pub struct View {
    /// Folder that should receive a drop at this screen point, and the row to highlight.
    pub target_at: Box<dyn Fn(POINT) -> (PathBuf, Option<usize>)>,
    pub highlight: Box<dyn Fn(Option<usize>)>,
    /// Copy (false) or move (true) these files into the folder. Must not do the
    /// work inside the call: the drag source is blocked until `Drop` returns.
    pub dropped: Box<dyn Fn(Vec<PathBuf>, PathBuf, bool)>,
    pub owner: HWND,
    pub list: HWND,
}

#[derive(Default)]
struct State {
    data: Option<IDataObject>,
    /// The folder under the cursor and its shell drop target.
    target: Option<(PathBuf, IDropTarget)>,
    /// Dragged with the right button: the shell shows its Copy/Move/Link menu.
    right: bool,
}

#[implement(IDropTarget)]
pub struct ListDrop {
    view: View,
    helper: Option<IDropTargetHelper>,
    state: RefCell<State>,
}

impl ListDrop {
    pub fn create(view: View) -> IDropTarget {
        // SAFETY: plain COM creation; the helper only draws the drag image.
        let helper = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok() };
        ListDrop { view, helper, state: RefCell::default() }.into()
    }
}

impl ListDrop_Impl {
    /// Move the forwarding to the folder under `pt`; returns the effect it allows.
    fn retarget(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let screen = POINT { x: pt.x, y: pt.y };
        let (path, row) = (self.view.target_at)(screen);
        (self.view.highlight)(row);
        let mut state = self.state.borrow_mut();
        if keys.0 & MK_BUTTONS.0 != 0 {
            state.right = keys.0 & MK_RBUTTON.0 != 0; // Drop itself arrives with the buttons up
        }
        let same = state.target.as_ref().is_some_and(|(p, _)| *p == path);
        // SAFETY: COM calls on live drop targets with the caller's out-pointer.
        unsafe {
            if let (true, Some((_, target))) = (same, &state.target) {
                return target.DragOver(keys, *pt, effect);
            }
            if let Some((_, old)) = state.target.take() {
                let _ = old.DragLeave();
            }
            if path.as_os_str().is_empty() {
                *effect = DROPEFFECT_NONE; // nothing droppable here (e.g. between tabs)
                return Ok(());
            }
            let allowed = *effect;
            match (crate::shellops::drop_target(self.view.owner, &path), state.data.clone()) {
                (Ok(target), Some(data)) => {
                    *effect = allowed;
                    if target.DragEnter(&data, keys, *pt, effect).is_err() {
                        *effect = DROPEFFECT_NONE;
                    }
                    state.target = Some((path, target));
                }
                _ => *effect = DROPEFFECT_NONE,
            }
        }
        Ok(())
    }
}

impl IDropTarget_Impl for ListDrop_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        {
            let mut state = self.state.borrow_mut();
            state.data = data.cloned();
        }
        let result = self.retarget(keys, pt, effect);
        if let (Some(helper), Some(data)) = (&self.helper, data.as_ref()) {
            // SAFETY: helper draws the shell drag image over our list.
            unsafe {
                let _ = helper.DragEnter(self.view.list, data, &POINT { x: pt.x, y: pt.y }, *effect);
            }
        }
        result
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let result = self.retarget(keys, pt, effect);
        if let Some(helper) = &self.helper {
            // SAFETY: as above.
            unsafe {
                let _ = helper.DragOver(&POINT { x: pt.x, y: pt.y }, *effect);
            }
        }
        result
    }

    fn DragLeave(&self) -> Result<()> {
        (self.view.highlight)(None);
        let mut state = self.state.borrow_mut();
        state.data = None;
        // SAFETY: as above.
        unsafe {
            if let Some((_, target)) = state.target.take() {
                let _ = target.DragLeave();
            }
            if let Some(helper) = &self.helper {
                let _ = helper.DragLeave();
            }
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<'_, IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let _ = self.retarget(keys, pt, effect);
        (self.view.highlight)(None);
        let (target, right) = {
            let mut state = self.state.borrow_mut();
            state.data = None;
            (state.target.take(), state.right)
        };
        // SAFETY: as above; the folder drop target performs the operation.
        unsafe {
            if let Some(helper) = &self.helper {
                let _ = helper.Drop(data.as_ref(), &POINT { x: pt.x, y: pt.y }, *effect);
            }
            // The effect the shell picked (same drive: move, else copy; Ctrl/Shift override).
            let mv = (*effect).0 & DROPEFFECT_MOVE.0 != 0;
            let own = !right && (mv || (*effect).0 & DROPEFFECT_COPY.0 != 0);
            let files = match data.as_ref() {
                Some(data) if own => crate::shellops::dropped_files(data),
                _ => Vec::new(),
            };
            if let (false, Some((path, target))) = (files.is_empty(), &target) {
                let _ = target.DragLeave();
                (self.view.dropped)(files, path.clone(), mv);
                // A move is done by us later; reporting MOVE could make the source delete the originals first.
                *effect = if mv { DROPEFFECT_NONE } else { DROPEFFECT_COPY };
                return Ok(());
            }
            match (target, data.as_ref()) {
                (Some((_, target)), Some(data)) => target.Drop(data, keys, *pt, effect),
                _ => {
                    *effect = DROPEFFECT_NONE;
                    Ok(())
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // reason: tests set up and remove temp files
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON};

    type Seen = Rc<RefCell<Vec<(Vec<PathBuf>, PathBuf, bool)>>>;

    /// Drags `name` from `src` onto `dest` through the real shell drop target.
    fn drop_file(src: &std::path::Path, name: &str, dest: &std::path::Path, ctrl: bool) -> (Seen, DROPEFFECT) {
        let seen = Seen::default();
        let (dest, log) = (dest.to_path_buf(), seen.clone());
        let target = ListDrop::create(View {
            target_at: Box::new(move |_| (dest.clone(), None)),
            highlight: Box::new(|_| {}),
            dropped: Box::new(move |f, d, mv| log.borrow_mut().push((f, d, mv))),
            owner: HWND::default(),
            list: HWND::default(),
        });
        let data: IDataObject = crate::shellops::items(HWND::default(), src, &[name.to_owned()]).unwrap();
        let held = MODIFIERKEYS_FLAGS(MK_LBUTTON.0 | if ctrl { MK_CONTROL.0 } else { 0 });
        let up = MODIFIERKEYS_FLAGS(if ctrl { MK_CONTROL.0 } else { 0 });
        let pt = POINTL::default();
        let mut effect = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
        // SAFETY: plain COM calls on our own drop target.
        unsafe {
            target.DragEnter(&data, held, pt, &mut effect).unwrap();
            target.DragOver(held, pt, &mut effect).unwrap();
            let mut effect = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
            target.Drop(&data, up, pt, &mut effect).unwrap();
            (seen, effect)
        }
    }

    #[test]
    fn left_drops_of_files_are_done_by_hyas() {
        // SAFETY: COM/OLE for this test thread.
        unsafe { windows::Win32::System::Ole::OleInitialize(None).unwrap() };
        let root = std::env::temp_dir().join(format!("hyas-drop-{}", std::process::id()));
        let (src, dest) = (root.join("src"), root.join("dest"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(src.join("a.txt"), b"x").unwrap();

        // Same drive: the shell's default is move; the source is told NONE so it deletes nothing.
        let (seen, effect) = drop_file(&src, "a.txt", &dest, false);
        assert_eq!(*seen.borrow(), vec![(vec![src.join("a.txt")], dest.clone(), true)]);
        assert_eq!(effect, DROPEFFECT_NONE);

        // Ctrl: copy.
        let (seen, effect) = drop_file(&src, "a.txt", &dest, true);
        assert_eq!(*seen.borrow(), vec![(vec![src.join("a.txt")], dest.clone(), false)]);
        assert_eq!(effect, DROPEFFECT_COPY);

        // Nothing was moved or copied by the shell behind our back.
        assert!(src.join("a.txt").exists() && !dest.join("a.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
