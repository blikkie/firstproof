use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use firstproof_app_core::WorkspaceScope;
use firstproof_core::db::Database;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;

use super::actions::{
    open_photo_async, process_effects, refresh_chrome, report_status, switch_view_mode, UiHandles,
};
use super::workspace_actions::{
    prompt_choose_main_library, select_workspace_scope,
};
use crate::debug_ipc::handlers::{capture_canvas_from_photo, sample_viewport_from_photo};
use crate::debug_ipc::{
    handle_ipc_command, resolve_socket_path, start_server_at, DebugIpcServer, IpcCommandOutcome,
};
use crate::devices::DetectedDevice;
use crate::state::DarkroomAppState;
use crate::widgets::{
    present_about_dialog, present_cull_duplicates_dialog, present_dng_convert_dialog,
    present_preferences_dialog, PreferencesCallbacks,
};
use crate::workspace::save_workspace_preferences;

/// Starts the Unix domain socket Debug IPC server and polls incoming requests on the GTK main loop.
pub(crate) fn start_debug_ipc_pump(
    handles_slot: &Rc<RefCell<Option<Rc<UiHandles>>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    server_slot: &Rc<RefCell<Option<DebugIpcServer>>>,
) {
    let sock_path = resolve_socket_path();
    let (server, rx) = match start_server_at(sock_path.clone()) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!(
                "firstproof-linux: failed binding Debug IPC socket '{}': {err}",
                sock_path.display()
            );
            return;
        }
    };
    eprintln!(
        "firstproof-linux: Debug IPC listening on '{}'",
        server.socket_path().display()
    );
    *server_slot.borrow_mut() = Some(server);

    let weak_slot = Rc::downgrade(handles_slot);
    let st_ipc = Rc::clone(state);
    let srv_drop = Rc::clone(server_slot);
    if let Some(h) = handles_slot.borrow().as_ref() {
        h.window.connect_close_request(move |_| {
            let _ = srv_drop.borrow_mut().take();
            glib::Propagation::Proceed
        });
    }
    glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        let Some(slot) = weak_slot.upgrade() else {
            return glib::ControlFlow::Break;
        };
        loop {
            match rx.try_recv() {
                Ok(req) => {
                    let (reply, outcome) = match req.payload {
                        Ok(json) => {
                            let mut st = st_ipc.borrow_mut();
                            handle_ipc_command(&mut st, &json)
                        }
                        Err(msg) => (
                            serde_json::json!({ "status": "error", "message": msg }).to_string() + "\n",
                            IpcCommandOutcome::None,
                        ),
                    };
                    match outcome {
                        IpcCommandOutcome::CaptureCanvasBg { photo, edits, out_path } => {
                            let reply_tx = req.reply;
                            std::thread::spawn(move || {
                                let json = capture_canvas_from_photo(&photo, &edits, &out_path);
                                let _ = reply_tx.send(format!("{json}\n"));
                            });
                            continue;
                        }
                        IpcCommandOutcome::SampleViewportBg { photo, edits, points } => {
                            let reply_tx = req.reply;
                            std::thread::spawn(move || {
                                let json = sample_viewport_from_photo(&photo, &edits, &points);
                                let _ = reply_tx.send(format!("{json}\n"));
                            });
                            continue;
                        }
                        IpcCommandOutcome::RefreshDevelop(effects) => {
                            let thumb_path = if effects.is_empty() {
                                None
                            } else {
                                process_effects(&st_ipc, &effects)
                            };
                            if let Some(h) = slot.borrow().as_ref() {
                                h.inspector.sync_from_current();
                                h.inspector.refresh_histogram();
                                if let Some(p) = thumb_path {
                                    h.grid.refresh_tile_for_path(&p);
                                }
                                h.viewport.queue_redraw();
                                refresh_chrome(h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::SwitchMode(mode) => {
                            if let Some(h) = slot.borrow().as_ref() {
                                switch_view_mode(mode, h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::OpenPhoto(path) => {
                            if let Some(h) = slot.borrow().as_ref() {
                                open_photo_async(path, false, crate::state::ViewMode::Detail, h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::None => {}
                    }
                    let _ = req.reply.send(reply);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

/// Applies persisted window dimensions and maximized state before the window is presented.
pub(crate) fn restore_window_geometry(
    window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (size, maximized) = {
        let st = state.borrow();
        (
            st.workspace_prefs.restored_window_size(),
            st.workspace_prefs.window_maximized,
        )
    };
    if let Some((w, h)) = size {
        window.set_default_size(w, h);
    }
    if maximized {
        window.maximize();
    }
}

/// Registers primary-menu `win.*` actions and connects graceful shutdown flushing.
pub(crate) fn wire_window_lifecycle(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let register = |name: &str, cb: Box<dyn Fn()>| {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| cb());
        handles.window.add_action(&action);
    };

    {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        register(
            "import-folder",
            Box::new(move || {
                if let Some(h) = hw.upgrade() {
                    prompt_import_folder(&h, &st);
                }
            }),
        );
    }
    {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        register(
            "export-portable",
            Box::new(move || {
                if let Some(h) = hw.upgrade() {
                    prompt_export_portable_package(&h, &st);
                }
            }),
        );
    }
    {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        register(
            "convert-dng",
            Box::new(move || {
                if let Some(h) = hw.upgrade() {
                    prompt_convert_dng(&h, &st);
                }
            }),
        );
    }
    {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        register(
            "cull-duplicates",
            Box::new(move || {
                if let Some(h) = hw.upgrade() {
                    prompt_cull_duplicates(&h, &st);
                }
            }),
        );
    }
    {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        handles.camera_card_banner.connect_button_clicked(move |_| {
            if let Some(h) = hw.upgrade() {
                let target = h.camera_card_target.borrow().clone();
                open_import_sheet(target, &h, &st);
            }
        });
    }
    {
        let win = handles.window.downgrade();
        register(
            "toggle-fullscreen",
            Box::new(move || {
                if let Some(w) = win.upgrade() {
                    toggle_fullscreen(&w);
                }
            }),
        );
    }
    {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        register(
            "preferences",
            Box::new(move || {
                if let Some(h) = hw.upgrade() {
                    open_preferences(&h, &st);
                }
            }),
        );
    }
    {
        let win = handles.window.downgrade();
        register(
            "about",
            Box::new(move || {
                if let Some(w) = win.upgrade() {
                    present_about_dialog(&w);
                }
            }),
        );
    }
    super::reclamation::wire_reclamation_controls(handles, state);

    let hw_close = Rc::downgrade(handles);
    let st_close = Rc::clone(state);
    handles.window.connect_close_request(move |win| {
        if let Some(h) = hw_close.upgrade() {
            h.metadata_sidebar.flush_pending_save();
        }
        if !firstproof_core::persist_queue::flush_persist_queue(std::time::Duration::from_secs(2)) {
            eprintln!("firstproof-linux: background persistence queue did not flush before exit");
        }
        let maximized = win.is_maximized();
        let fullscreen = win.is_fullscreen();
        let (w, h) = if !maximized && !fullscreen && win.width() >= 640 && win.height() >= 480 {
            (win.width(), win.height())
        } else {
            (0, 0)
        };
        let db = {
            let mut st = st_close.borrow_mut();
            st.workspace_prefs.set_window_geometry(w, h, maximized);
            if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
                eprintln!("firstproof-linux: failed to save window geometry: {err}");
            }
            st.db.take()
        };
        if let Some(db) = db {
            db.checkpoint_and_close();
        }
        glib::Propagation::Proceed
    });
}

/// Toggles fullscreen mode on the main application window.
pub(crate) fn toggle_fullscreen(window: &adw::ApplicationWindow) {
    if window.is_fullscreen() {
        window.unfullscreen();
    } else {
        window.fullscreen();
    }
}

/// Opens the native libadwaita Preferences dialog.
pub(crate) fn open_preferences(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (main_lib, raw_only, hide_deriv, cache_dir) = {
        let st = state.borrow();
        (
            st.main_library_path.to_string_lossy().to_string(),
            st.workspace_prefs.raw_only,
            st.workspace_prefs.hide_derivatives,
            st.thumbnails.cache_dir().map(|p| p.to_path_buf()),
        )
    };

    let hw_lib = Rc::downgrade(handles);
    let st_lib = Rc::clone(state);
    let hw_flt = Rc::downgrade(handles);
    let st_flt = Rc::clone(state);
    let hw_clr = Rc::downgrade(handles);
    let st_clr = Rc::clone(state);

    present_preferences_dialog(
        &handles.window,
        &main_lib,
        raw_only,
        hide_deriv,
        cache_dir,
        PreferencesCallbacks {
            on_choose_library: Box::new(move || {
                if let Some(h) = hw_lib.upgrade() {
                    prompt_choose_main_library(&h, &st_lib);
                }
            }),
            on_filters_changed: Box::new(move |raw, hide| {
                {
                    let mut st = st_flt.borrow_mut();
                    st.workspace_prefs.raw_only = raw;
                    st.workspace_prefs.hide_derivatives = hide;
                    if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
                        eprintln!("firstproof-linux: failed to save workspace preferences: {err}");
                    }
                    let mut filter = st.library.filter().clone();
                    filter.raw_only = raw;
                    filter.hide_derivatives = hide;
                    st.library.set_filter(filter);
                }
                if let Some(h) = hw_flt.upgrade() {
                    h.sidebar.refresh();
                    h.grid.sync_from_library();
                    refresh_chrome(&h, &st_flt);
                }
            }),
            on_cache_cleared: Box::new(move |res| {
                let should_clear_memory = res.is_ok();
                if should_clear_memory {
                    let mode = {
                        let mut st = st_clr.borrow_mut();
                        st.thumbnails.clear();
                        st.view_mode
                    };
                    if let Some(h) = hw_clr.upgrade() {
                        h.grid.refresh_all_bound();
                        h.grid.reconcile_viewport_thumbnails(mode, true);
                    }
                }
                if let Some(h) = hw_clr.upgrade() {
                    match res {
                        Ok(summary) if summary.failed == 0 => report_status(
                            &h,
                            &st_clr,
                            &format!(
                                "Cleared thumbnail cache ({} entries removed).",
                                summary.removed
                            ),
                        ),
                        Ok(summary) => {
                            let detail = summary
                                .first_error
                                .as_deref()
                                .unwrap_or("permission denied");
                            eprintln!(
                                "firstproof-linux: thumbnail cache partial clear ({} failed): {detail}",
                                summary.failed
                            );
                            report_status(
                                &h,
                                &st_clr,
                                &format!(
                                    "Cleared {} cache entries ({} failed: {detail}).",
                                    summary.removed, summary.failed
                                ),
                            );
                        }
                        Err(err) => {
                            eprintln!("firstproof-linux: thumbnail cache clear failed: {err}");
                            report_status(
                                &h,
                                &st_clr,
                                &format!("Thumbnail cache clear failed: {err}"),
                            );
                        }
                    }
                }
            }),
        },
    );
}

/// Updates the top Camera Card Detected banner from live `udisks2` mount events.
pub(crate) fn update_camera_card_banner(handles: &Rc<UiHandles>, devices: &[DetectedDevice]) {
    if let Some(card) = devices.iter().find(|d| d.has_dcim) {
        handles
            .camera_card_banner
            .set_title(&format!("Camera card detected: {}", card.name));
        handles.camera_card_banner.set_revealed(true);
        *handles.camera_card_target.borrow_mut() = Some(card.open_target.clone());
    } else {
        handles.camera_card_banner.set_revealed(false);
        *handles.camera_card_target.borrow_mut() = None;
    }
}

/// Opens the non-destructive Import Sheet (`Ctrl+Shift+I` or Camera Card banner).
pub(crate) fn prompt_import_folder(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    open_import_sheet(None, handles, state);
}

pub(crate) fn open_import_sheet(
    initial_source: Option<PathBuf>,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    super::reclamation::open_import_sheet(initial_source, handles, state);
}

fn prompt_convert_dng(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let (catalog_folder, target_paths, thumb_cache_dir, thumb_max_dim) = {
        let st = state.borrow();
        let Some(folder) = st.folder_root.clone() else {
            drop(st);
            report_status(handles, state, "Open a library or folder to convert RAW files.");
            return;
        };
        let mut targets: Vec<String> = st.library.selected_paths();
        if targets.is_empty() {
            if let Some(active) = st.library.active_path() {
                targets.push(active.to_string());
            } else if let Some(ref photo) = st.active_photo {
                targets.push(photo.path.to_string_lossy().to_string());
            }
        }
        (
            folder,
            targets,
            st.thumbnails.cache_dir().map(|p| p.to_path_buf()),
            st.thumbnails.max_dim(),
        )
    };
    let hw_s = Rc::downgrade(handles);
    let st_s = Rc::clone(state);
    let hw_d = Rc::downgrade(handles);
    let st_d = Rc::clone(state);
    present_dng_convert_dialog(
        &handles.window,
        catalog_folder,
        target_paths,
        thumb_cache_dir,
        thumb_max_dim,
        Rc::new(move |msg| {
            if let Some(h) = hw_s.upgrade() {
                report_status(&h, &st_s, &msg);
            }
        }),
        Rc::new(move || {
            if let Some(h) = hw_d.upgrade() {
                let scope = st_d.borrow().workspace_scope.clone();
                select_workspace_scope(scope, &h, &st_d);
            }
        }),
    );
}

fn prompt_cull_duplicates(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let catalog_path = {
        let st = state.borrow();
        let Some(ref root) = st.folder_root else {
            drop(st);
            report_status(handles, state, "Open a library or folder to scan for duplicates.");
            return;
        };
        let is_portable = matches!(st.workspace_scope, WorkspaceScope::Session { .. });
        Database::resolve_catalog_path(root, is_portable)
    };
    let hw_s = Rc::downgrade(handles);
    let st_s = Rc::clone(state);
    let hw_d = Rc::downgrade(handles);
    let st_d = Rc::clone(state);
    present_cull_duplicates_dialog(
        &handles.window,
        catalog_path,
        Rc::new(move |msg| {
            if let Some(h) = hw_s.upgrade() {
                report_status(&h, &st_s, &msg);
            }
        }),
        Rc::new(move || {
            if let Some(h) = hw_d.upgrade() {
                let scope = st_d.borrow().workspace_scope.clone();
                select_workspace_scope(scope, &h, &st_d);
            }
        }),
    );
}

/// Exports selected (or active / visible) photos plus sidecars and a dedicated catalog DB
/// into a self-contained portable package folder off the GTK main thread.
pub(crate) fn prompt_export_portable_package(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (paths, source_catalog_path, thumb_cache_dir, thumb_max_dim) = {
        let st = state.borrow();
        let mut targets: Vec<String> = st.library.selected_paths();
        if targets.is_empty() {
            if let Some(active) = st.library.active_path() {
                targets.push(active.to_string());
            } else if let Some(ref photo) = st.active_photo {
                targets.push(photo.path.to_string_lossy().to_string());
            }
        }
        let is_portable = matches!(st.workspace_scope, WorkspaceScope::Session { .. });
        let catalog_path = st
            .folder_root
            .as_ref()
            .map(|root| Database::resolve_catalog_path(root, is_portable));
        (
            targets,
            catalog_path,
            st.thumbnails.cache_dir().map(|p| p.to_path_buf()),
            st.thumbnails.max_dim(),
        )
    };

    if paths.is_empty() {
        report_status(
            handles,
            state,
            "Select one or more photos to export as a portable package.",
        );
        return;
    }

    let dialog = gtk4::FileDialog::builder()
        .title("Export Portable Package")
        .modal(true)
        .accept_label("Export")
        .build();

    let hw = Rc::downgrade(handles);
    let st_cb = Rc::clone(state);
    let hw_err = Rc::downgrade(handles);
    let st_err = Rc::clone(state);
    dialog.select_folder(Some(&handles.window), gio::Cancellable::NONE, move |res| {
        match res {
            Ok(file) => {
                let Some(dest_dir) = file.path() else {
                    if let Some(h) = hw_err.upgrade() {
                        report_status(
                            &h,
                            &st_err,
                            "Selected export destination is not a local filesystem path.",
                        );
                    }
                    return;
                };
                // Guard against exporting directly onto any source photo's parent directory.
                let dest_canon = std::fs::canonicalize(&dest_dir).unwrap_or_else(|_| dest_dir.clone());
                let collides_with_source = paths.iter().any(|src| {
                    std::path::Path::new(src).parent().is_some_and(|parent| {
                        let parent_canon =
                            std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
                        parent_canon == dest_canon
                    })
                });
                if collides_with_source {
                    if let Some(h) = hw_err.upgrade() {
                        report_status(
                            &h,
                            &st_err,
                            "Choose a separate destination folder so source files are not overwritten.",
                        );
                    }
                    return;
                }
                if let Some(h) = hw.upgrade() {
                    let count = paths.len();
                    report_status(
                        &h,
                        &st_cb,
                        &format!(
                            "Exporting {count} photo(s) to portable package '{}'…",
                            dest_dir.display()
                        ),
                    );
                }
                let hw_done = hw.clone();
                let st_done = Rc::clone(&st_cb);
                let cache_dir_opt = thumb_cache_dir.clone();
                crate::dialogs::spawn_cancellable_worker(
                    || true,
                    move || {
                        let thumb_snapshots = cache_dir_opt.as_deref().map(|cache_dir| {
                            crate::thumb_disk_cache::snapshot_disk_cached_thumbnails(
                                cache_dir,
                                &paths,
                                thumb_max_dim,
                            )
                        });
                        let db = match source_catalog_path {
                            Some(ref p) if p.is_file() => Database::open(p)
                                .map_err(|e| format!("Failed opening source catalog: {e}"))?,
                            _ => Database::open_in_memory()
                                .map_err(|e| format!("Failed initializing package catalog: {e}"))?,
                        };
                        let stats = db.export_portable_package(&paths, &dest_dir, false)?;
                        if let (Some(cache_dir), Some(snapshots)) =
                            (cache_dir_opt.as_deref(), thumb_snapshots.as_ref())
                        {
                            crate::thumb_disk_cache::migrate_disk_cached_thumbnails(
                                cache_dir,
                                &stats.transferred_photos,
                                snapshots,
                                thumb_max_dim,
                            );
                        }
                        Ok(stats)
                    },
                    move |result| {
                        let Some(h) = hw_done.upgrade() else {
                            return;
                        };
                        match result {
                            Ok(stats) => {
                                let msg = if stats.error_count == 0 {
                                    format!(
                                        "Exported {} photo(s) to portable package.",
                                        stats.exported_count
                                    )
                                } else {
                                    for msg in &stats.error_messages {
                                        eprintln!("firstproof-linux: portable export error: {msg}");
                                    }
                                    let first = stats
                                        .error_messages
                                        .first()
                                        .map(|m| format!(": {m}"))
                                        .unwrap_or_default();
                                    format!(
                                        "Exported {} photo(s) ({} failed{first}).",
                                        stats.exported_count, stats.error_count
                                    )
                                };
                                report_status(&h, &st_done, &msg);
                            }
                            Err(err) => {
                                report_status(
                                    &h,
                                    &st_done,
                                    &format!("Portable package export failed: {err}"),
                                );
                            }
                        }
                    },
                );
            }
            Err(err) => {
                if !err.matches(gtk4::DialogError::Dismissed) {
                    if let Some(h) = hw_err.upgrade() {
                        report_status(&h, &st_err, &format!("Export folder chooser failed: {err}"));
                    }
                }
            }
        }
    });
}
