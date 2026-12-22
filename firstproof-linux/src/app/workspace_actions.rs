use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use firstproof_app_core::{LibraryScope, WorkspaceScope};
use firstproof_core::db::{Database, ImportOptions, ImportReport};

use super::actions::{refresh_chrome, report_status, UiHandles};
use crate::catalog::{
    open_and_index_folder_streaming, spawn_metadata_edit_xmp, FolderLoadEvent, IndexedCatalog,
};
use crate::state::{DarkroomAppState, ViewMode};
use crate::widgets::MetadataEditPayload;
use crate::workspace::{resolve_main_library_dir, save_workspace_preferences};

/// Switches between the Main (Home) Library and a pinned Project Session folder,
/// persisting the choice to `$XDG_CONFIG_HOME/firstproof/workspace.json`.
pub(crate) fn select_workspace_scope(
    scope: WorkspaceScope,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (target_dir, portable) = {
        let mut st = state.borrow_mut();
        st.workspace_scope = scope.clone();
        st.workspace_prefs.set_active_scope(&scope);
        if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
    }
        match &scope {
            WorkspaceScope::MainLibrary => {
                let dir = st.main_library_path.clone();
                if !dir.exists() {
                    let _ = std::fs::create_dir_all(&dir);
                }
                (dir, false)
            }
            WorkspaceScope::Session { folder_path } => (PathBuf::from(folder_path), true),
        }
    };
    handles.sidebar.refresh();
    open_folder_async(target_dir, portable, handles, state);
}

/// Registers a folder as a Project Session (or selects it if already open) and indexes it.
pub(crate) fn open_session_folder(
    dir: PathBuf,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let scope = {
        let mut st = state.borrow_mut();
        let next = st
            .workspace_prefs
            .add_session(dir.to_string_lossy().to_string());
        if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
    }
        next
    };
    select_workspace_scope(scope, handles, state);
}

pub(crate) fn remove_session_folder(
    folder_path: &str,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (changed_active, next_scope) = {
        let mut st = state.borrow_mut();
        let prev = st.workspace_scope.clone();
        let next = st.workspace_prefs.remove_session(folder_path, &prev);
        if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
    }
        (next != prev, next)
    };
    if changed_active {
        select_workspace_scope(next_scope, handles, state);
    } else {
        handles.sidebar.refresh();
    }
}

pub(crate) fn prompt_add_session(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let hw_ok = Rc::downgrade(handles);
    let st_ok = Rc::clone(state);
    let hw_err = Rc::downgrade(handles);
    let st_err = Rc::clone(state);
    crate::dialogs::open_folder_dialog(
        &handles.window,
        move |dir| {
            if let Some(h) = hw_ok.upgrade() {
                open_session_folder(dir, &h, &st_ok);
            }
        },
        move |err| {
            if let Some(h) = hw_err.upgrade() {
                report_status(&h, &st_err, &err);
            }
        },
    );
}

pub(crate) fn prompt_choose_main_library(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let hw_ok = Rc::downgrade(handles);
    let st_ok = Rc::clone(state);
    let hw_err = Rc::downgrade(handles);
    let st_err = Rc::clone(state);
    crate::dialogs::open_folder_dialog(
        &handles.window,
        move |dir| {
            if let Some(h) = hw_ok.upgrade() {
                {
                    let mut st = st_ok.borrow_mut();
                    st.workspace_prefs
                        .set_main_library_path(Some(dir.to_string_lossy().to_string()));
                    st.main_library_path = resolve_main_library_dir(&st.workspace_prefs);
                    if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
    }
                }
                select_workspace_scope(WorkspaceScope::MainLibrary, &h, &st_ok);
            }
        },
        move |err| {
            if let Some(h) = hw_err.upgrade() {
                report_status(&h, &st_err, &err);
            }
        },
    );
}

pub(crate) fn persist_filter_prefs(
    raw_only: bool,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let mut st = state.borrow_mut();
    st.workspace_prefs.raw_only = raw_only;
    st.workspace_prefs.hide_derivatives = st.library.filter().hide_derivatives;
    if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
    }
}

/// Restores the last active session or existing Main Library on initial window launch.
pub(crate) fn restore_startup_workspace(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (scope, main_dir) = {
        let st = state.borrow();
        (st.workspace_scope.clone(), st.main_library_path.clone())
    };
    match scope {
        WorkspaceScope::Session { ref folder_path } if Path::new(folder_path).is_dir() => {
            select_workspace_scope(scope, handles, state);
        }
        WorkspaceScope::Session { folder_path } => {
            if main_dir.is_dir() {
                select_workspace_scope(WorkspaceScope::MainLibrary, handles, state);
            } else {
                {
                    let mut st = state.borrow_mut();
                    st.workspace_scope = WorkspaceScope::MainLibrary;
                    st.workspace_prefs
                        .set_active_scope(&WorkspaceScope::MainLibrary);
                    if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
    }
                }
                handles.sidebar.refresh();
                report_status(
                    handles,
                    state,
                    &format!("Previous session '{folder_path}' is unavailable; switched to Main Library."),
                );
            }
        }
        WorkspaceScope::MainLibrary if main_dir.is_dir() => {
            select_workspace_scope(WorkspaceScope::MainLibrary, handles, state);
        }
        WorkspaceScope::MainLibrary => {}
    }
}

enum ImportEvent {
    Progress { completed: u32, total: u32, msg: String },
    Finished(Result<ImportReport, String>),
}

/// Non-destructively imports photos from `source_dir` into the Main Library off the UI thread.
pub(crate) fn import_folder_to_main_library(
    source_dir: PathBuf,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let main_dir = {
        let mut st = state.borrow_mut();
        if st.import_in_progress {
            return;
        }
        st.import_in_progress = true;
        st.main_library_path.clone()
    };

    report_status(
        handles,
        state,
        &format!("Importing '{}' into Main Library...", source_dir.display()),
    );
    let hw = Rc::downgrade(handles);
    let st_ev = Rc::clone(state);
    crate::dialogs::spawn_cancellable_stream(
        || true,
        move |tx| {
            let src_catalog_path = Database::resolve_catalog_path(&source_dir, true);
            let src_db_res = if src_catalog_path.is_file() {
                Database::open(&src_catalog_path)
            } else {
                Database::open_in_memory()
            };
            let res = src_db_res
                .map_err(|e| format!("Failed opening source catalog: {e}"))
                .and_then(|src_db| {
                    let src = source_dir.to_string_lossy().to_string();
                    let cb = |completed: u32, total: u32, msg: &str| {
                        let _ = tx.send(ImportEvent::Progress {
                            completed,
                            total,
                            msg: msg.to_string(),
                        });
                    };
                    src_db.import_to_library(&[src], &main_dir, &ImportOptions::default(), Some(&cb))
                });
            let _ = tx.send(ImportEvent::Finished(res));
        },
        move |ev| {
            let Some(h) = hw.upgrade() else {
                return;
            };
            match ev {
                ImportEvent::Progress {
                    completed,
                    total,
                    msg,
                } => {
                    let label = if total > 0 {
                        format!("Importing ({completed}/{total}) — {msg}")
                    } else {
                        msg
                    };
                    report_status(&h, &st_ev, &label);
                }
                ImportEvent::Finished(res) => {
                    st_ev.borrow_mut().import_in_progress = false;
                    match res {
                        Ok(report) => {
                            let msg = format!(
                                "Imported {} photos ({} skipped)",
                                report.imported_count, report.skipped_duplicates
                            );
                            report_status(&h, &st_ev, &msg);
                            if matches!(st_ev.borrow().workspace_scope, WorkspaceScope::MainLibrary)
                            {
                                select_workspace_scope(WorkspaceScope::MainLibrary, &h, &st_ev);
                            }
                        }
                        Err(err) => report_status(&h, &st_ev, &format!("Import failed: {err}")),
                    }
                }
            }
        },
    );
}

/// Persists IPTC metadata edits to SQLite, in-memory `LibrarySession`, and FIFO XMP sidecar queue.
pub(crate) fn save_iptc_metadata(
    path: String,
    payload: MetadataEditPayload,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    {
        let mut st = state.borrow_mut();
        if let Some(ref db) = st.db {
            if let Err(err) = db.update_photo_metadata(
                &path,
                payload.title.as_deref(),
                payload.description.as_deref(),
                payload.creator.as_deref(),
                payload.copyright.as_deref(),
                payload.keywords.as_deref(),
            ) {
                eprintln!("firstproof-linux: SQLite metadata update failed: {err}");
            }
            st.iptc_overrides.remove(&path);
        } else {
            st.iptc_overrides.insert(path.clone(), payload.clone());
        }
        st.library
            .set_photo_keywords(&path, payload.keywords.clone());
    }
    spawn_metadata_edit_xmp(path, payload);
    handles.culling_inspector.refresh_forced();
    handles.sidebar.refresh();
    refresh_chrome(handles, state);
    report_status(handles, state, "Saved IPTC metadata.");
}

pub(crate) fn open_folder_async(
    dir: PathBuf,
    portable: bool,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    handles.metadata_sidebar.flush_pending_save();
    let req_id = {
        let mut st = state.borrow_mut();
        st.folder_request_id = st.folder_request_id.wrapping_add(1);
        st.folder_request_id
    };

    report_status(handles, state, &format!("Indexing '{}'...", dir.display()));
    let hw_ev = Rc::downgrade(handles);
    let st_chk = Rc::clone(state);
    let st_ev = Rc::clone(state);
    let dir_cl = dir.clone();
    let dir_sub = dir.clone();
    let had_initial = Rc::new(Cell::new(false));

    crate::dialogs::spawn_cancellable_stream(
        move || st_chk.borrow().folder_request_id == req_id,
        move |tx| open_and_index_folder_streaming(&dir_cl, portable, &tx),
        move |event| {
            let Some(h) = hw_ev.upgrade() else {
                return;
            };
            match event {
                FolderLoadEvent::InitialSnapshot(cat) => {
                    had_initial.set(true);
                    apply_indexed_catalog(cat, &dir_sub, true, false, &h, &st_ev);
                }
                FolderLoadEvent::Progress {
                    completed,
                    total,
                    phase,
                } => {
                    let msg = if total > 0 {
                        format!("{phase} ({completed}/{total})...")
                    } else {
                        format!("{phase}...")
                    };
                    report_status(&h, &st_ev, &msg);
                }
                FolderLoadEvent::Finished(cat) => {
                    let reset_view = !had_initial.get();
                    apply_indexed_catalog(cat, &dir_sub, reset_view, true, &h, &st_ev);
                }
                FolderLoadEvent::Error(err) => report_status(&h, &st_ev, &err),
            }
        },
    );
}

fn apply_indexed_catalog(
    cat: IndexedCatalog,
    dir: &Path,
    reset_view_and_thumbs: bool,
    is_final: bool,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let is_empty = cat.items.is_empty();
    let first_path = cat.items.first().map(|i| i.path.clone());
    {
        let mut st = state.borrow_mut();
        if reset_view_and_thumbs {
            st.thumbnails.clear();
            st.photo_cache.clear();
            st.iptc_overrides.clear();
            st.library.set_scope(LibraryScope::AllPhotos);
        }
        st.db = cat.db;
        st.folder_root = Some(cat.folder_root);
        st.albums = cat.albums;
        st.smart_albums = cat.smart_albums;
        st.library.set_photos(cat.items);
        if reset_view_and_thumbs || st.library.active_path().is_none() {
            if let Some(ref p) = first_path {
                st.library.select_single(p);
            }
        }
        if is_empty {
            st.view_mode = ViewMode::Empty;
        } else if reset_view_and_thumbs {
            st.view_mode = ViewMode::Grid;
        }
    }

    if is_final {
        if is_empty {
            report_status(
                handles,
                state,
                &format!("No supported RAW or image files found in '{}'.", dir.display()),
            );
        } else {
            handles.window_title.set_subtitle(&dir.to_string_lossy());
        }
    }
    handles.grid.sync_from_library();
    handles.sidebar.refresh();
    refresh_chrome(handles, state);
    if !is_empty
        && reset_view_and_thumbs
        && !crate::shortcuts::is_text_input_focused(&handles.window)
    {
        handles.grid.focus_grid();
    }
}

/// Opens the off-thread Archival Export modal for the active selection (or active Detail frame).
pub(crate) fn prompt_export_selected(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (paths, active_override) = {
        let st = state.borrow();
        let mut selected: Vec<PathBuf> = st
            .library
            .selected_paths()
            .into_iter()
            .map(PathBuf::from)
            .collect();
        if selected.is_empty() {
            if let Some(active) = st.library.active_path() {
                selected.push(PathBuf::from(active));
            } else if let Some(ref photo) = st.active_photo {
                selected.push(photo.path.clone());
            }
        }
        let ov = st
            .active_photo
            .as_ref()
            .map(|p| (p.path.to_string_lossy().to_string(), st.session.edits.clone()));
        (selected, ov)
    };
    let hw = Rc::downgrade(handles);
    let st_cb = Rc::clone(state);
    let on_status: Rc<dyn Fn(String)> = Rc::new(move |msg| {
        if let Some(h) = hw.upgrade() {
            report_status(&h, &st_cb, &msg);
        }
    });
    crate::export_dialog::open_export_dialog(&handles.window, paths, active_override, on_status);
}

/// Opens the native `GtkPrintOperation` dialog immediately and renders each archival page on draw.
pub(crate) fn prompt_print_active(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    prompt_print_or_pdf(false, handles, state);
}

/// Opens a native XDG/Dolphin Save File chooser for PDF output and exports via `GtkPrintOperationAction::Export`.
pub(crate) fn prompt_print_pdf_active(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    prompt_print_or_pdf(true, handles, state);
}

fn prompt_print_or_pdf(
    save_as_pdf: bool,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let targets: Vec<crate::print::PrintTarget> = {
        let mut st = state.borrow_mut();
        if st.print_in_progress {
            return;
        }
        let active_override = st
            .active_photo
            .as_ref()
            .map(|p| (p.path.to_string_lossy().to_string(), st.session.edits.clone()));
        let active_dims = st.active_photo.as_ref().map(|p| {
            (
                p.path.to_string_lossy().to_string(),
                (p.width.max(1), p.height.max(1)),
            )
        });

        let mut selected: Vec<PathBuf> = if st.view_mode == ViewMode::Detail {
            st.active_photo
                .as_ref()
                .map(|p| vec![p.path.clone()])
                .or_else(|| st.library.active_path().map(|p| vec![PathBuf::from(p)]))
                .unwrap_or_default()
        } else {
            let mut paths: Vec<PathBuf> = st
                .library
                .selected_paths()
                .into_iter()
                .map(PathBuf::from)
                .collect();
            if paths.is_empty() {
                if let Some(active) = st.library.active_path() {
                    paths.push(PathBuf::from(active));
                } else if let Some(ref photo) = st.active_photo {
                    paths.push(photo.path.clone());
                }
            }
            paths
        };

        let built: Vec<crate::print::PrintTarget> = selected
            .drain(..)
            .map(|p| {
                let p_str = p.to_string_lossy();
                let edits = crate::export_dialog::resolve_edits_for_io(&p, active_override.as_ref());
                let known_dimensions = active_dims
                    .as_ref()
                    .and_then(|(ap, d)| (ap == p_str.as_ref()).then_some(*d));
                crate::print::PrintTarget {
                    path: p,
                    edits,
                    known_dimensions,
                }
            })
            .collect();

        if !built.is_empty() {
            st.print_in_progress = true;
        }
        built
    };

    if targets.is_empty() {
        let msg = if save_as_pdf {
            "Select a photo to save as PDF."
        } else {
            "Select a photo to print."
        };
        report_status(handles, state, msg);
        return;
    }
    refresh_chrome(handles, state);

    let hw = Rc::downgrade(handles);
    let st_cb = Rc::clone(state);
    let on_status: Rc<dyn Fn(String)> = Rc::new(move |msg| {
        if let Some(h) = hw.upgrade() {
            report_status(&h, &st_cb, &msg);
        }
    });
    let hw_fin = Rc::downgrade(handles);
    let st_fin = Rc::clone(state);
    let on_finished: Rc<dyn Fn()> = Rc::new(move || {
        st_fin.borrow_mut().print_in_progress = false;
        if let Some(h) = hw_fin.upgrade() {
            refresh_chrome(&h, &st_fin);
        }
    });
    if save_as_pdf {
        crate::print::export_photos_to_pdf_async(&handles.window, targets, on_status, on_finished);
    } else {
        crate::print::print_photos_async(&handles.window, targets, on_status, on_finished);
    }
}
