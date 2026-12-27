use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use firstproof_app_core::{LibraryScope, WorkspaceScope};

use super::actions::{apply_batch_status, open_photo_async, refresh_chrome, UiHandles};
use super::workspace_actions::open_session_folder;
use crate::catalog::{remove_paths_from_album_on_disk, spawn_persist_album_sequence};
use crate::state::{DarkroomAppState, ViewMode};
use crate::widgets::grid::GridCallbacks;

/// Removes the clicked photo (or current multi-selection containing it) from the active Manual Album
/// off the GTK main thread, refreshing UI on completion if the folder generation still matches.
pub(crate) fn remove_from_active_album(
    clicked_path: &str,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (root, portable, album_id, album_name, targets, req_id) = {
        let st = state.borrow();
        let LibraryScope::ManualAlbum { name: album_name } = st.library.scope().clone() else {
            return;
        };
        let Some(album_id) = st
            .albums
            .iter()
            .find(|a| a.name == album_name)
            .map(|a| a.id)
        else {
            return;
        };
        let Some(root) = st.folder_root.clone() else {
            return;
        };
        let mut targets = st.library.selected_paths();
        if !targets.iter().any(|p| p == clicked_path) {
            targets = vec![clicked_path.to_string()];
        }
        (
            root,
            !matches!(st.workspace_scope, WorkspaceScope::MainLibrary),
            album_id,
            album_name,
            targets,
            st.folder_request_id,
        )
    };

    let hw = Rc::downgrade(handles);
    let st_chk = Rc::clone(state);
    let st_done = Rc::clone(state);
    let targets_bg = targets.clone();
    crate::dialogs::spawn_cancellable_worker(
        move || st_chk.borrow().folder_request_id == req_id,
        move || remove_paths_from_album_on_disk(&root, portable, album_id, &targets_bg),
        move |res| {
            let Some(h) = hw.upgrade() else {
                return;
            };
            match res {
                Ok((_removed, updated_albums)) => {
                    {
                        let mut st = st_done.borrow_mut();
                        st.albums = updated_albums;
                        st.library.remove_album_membership(&targets, &album_name);
                    }
                    h.grid.sync_from_library();
                    h.sidebar.refresh();
                    refresh_chrome(&h, &st_done);
                }
                Err(err) => {
                    eprintln!("firstproof-linux: remove from album failed: {err}");
                }
            }
        },
    );
}

/// Handles an external file or folder dropped onto the Contact Sheet Grid from a file manager.
pub(crate) fn handle_external_drop(
    path: PathBuf,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    if path.is_dir() {
        open_session_folder(path, handles, state);
    } else if path.is_file() && crate::io::is_supported_photo_path(&path) {
        open_photo_async(path, true, ViewMode::Detail, handles, state);
    }
}

/// Builds the full `GridCallbacks` table cleanly outside `app/mod.rs`.
pub(crate) fn build_grid_callbacks(
    slot: &Rc<RefCell<Option<Rc<UiHandles>>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
) -> GridCallbacks {
    let weak_act = Rc::downgrade(slot);
    let st_act = Rc::clone(state);
    let weak_sel = Rc::downgrade(slot);
    let st_sel = Rc::clone(state);
    let weak_reord = Rc::downgrade(slot);
    let st_reord = Rc::clone(state);
    let weak_st = Rc::downgrade(slot);
    let st_st = Rc::clone(state);
    let weak_rm = Rc::downgrade(slot);
    let st_rm = Rc::clone(state);
    let weak_trash = Rc::downgrade(slot);
    let st_trash = Rc::clone(state);
    let weak_drop = Rc::downgrade(slot);
    let st_drop = Rc::clone(state);

    GridCallbacks {
        on_activate_photo: Rc::new(move |path| {
            if let Some(cell) = weak_act.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    open_photo_async(PathBuf::from(path), false, ViewMode::Detail, h, &st_act);
                }
            }
        }),
        on_selection_changed: Rc::new(move || {
            if let Some(cell) = weak_sel.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    h.grid.refresh_all_bound();
                    refresh_chrome(h, &st_sel);
                }
            }
        }),
        on_album_reordered: Rc::new(move |album_name, entries| {
            {
                let st = st_reord.borrow();
                if let Some(root) = st.folder_root.clone() {
                    let portable = !matches!(st.workspace_scope, WorkspaceScope::MainLibrary);
                    spawn_persist_album_sequence(
                        root,
                        portable,
                        st.albums.clone(),
                        album_name,
                        entries,
                    );
                }
            }
            if let Some(cell) = weak_reord.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    h.grid.sync_from_library();
                    h.sidebar.refresh();
                }
            }
        }),
        on_set_status: Rc::new(move |path, status| {
            st_st.borrow_mut().library.select_single(&path);
            if let Some(cell) = weak_st.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    apply_batch_status(status, h, &st_st);
                }
            }
        }),
        on_remove_from_album: Rc::new(move |path| {
            if let Some(cell) = weak_rm.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    remove_from_active_album(&path, h, &st_rm);
                }
            }
        }),
        on_trash_selected_rejects: Rc::new(move || {
            if let Some(cell) = weak_trash.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    super::reclamation::prompt_trash_selected_rejects(h, &st_trash);
                }
            }
        }),
        on_drop_external: Rc::new(move |path| {
            if let Some(cell) = weak_drop.upgrade() {
                if let Some(h) = cell.borrow().as_ref() {
                    handle_external_drop(path, h, &st_drop);
                }
            }
        }),
    }
}
