use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use firstproof_app_core::WorkspaceScope;
use firstproof_core::db::Database;
use firstproof_core::trash::{
    evaluate_folder_for_trash_after_consolidation, plan_trash_targets, DrainedFolderEvaluation,
    TrashTargetSpec,
};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::actions::{refresh_chrome, report_status, UiHandles};
use super::workspace_actions::{remove_session_folder, select_workspace_scope};
use crate::state::{DarkroomAppState, ViewMode};
use crate::trash_flow::{
    format_reclaimed_bytes, gio_trash_path, trash_drained_source_folder, trash_masters_and_sidecars,
};
use crate::widgets::{present_import_sheet, ImportCompletion, ImportSheetParams};

/// Connects the grid toolbar's guarded Trash Rejects action button.
pub(crate) fn wire_reclamation_controls(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let hw = Rc::downgrade(handles);
    let st = Rc::clone(state);
    handles.trash_rejects_btn.connect_clicked(move |_| {
        if let Some(h) = hw.upgrade() {
            prompt_trash_selected_rejects(&h, &st);
        }
    });
}

/// Synchronizes visibility, sensitivity, and label of the grid toolbar's Rejects Trash button.
pub(crate) fn sync_trash_rejects_button(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (visible, can_trash, count) = {
        let st = state.borrow();
        let in_rejects = st.view_mode == ViewMode::Grid && st.library.is_in_rejects_filter();
        if !in_rejects {
            (false, false, 0)
        } else {
            let n = st.library.selected_reject_paths().len();
            (true, st.library.can_trash_selected_rejects(), n)
        }
    };
    handles.trash_rejects_btn.set_visible(visible);
    handles.trash_rejects_btn.set_sensitive(can_trash);
    let label = if count > 0 {
        format!("Move {count} to Trash")
    } else {
        "Move to Trash".to_string()
    };
    handles.trash_rejects_btn.set_label(&label);
    let tip = if count > 0 {
        let word = if count == 1 { "photo" } else { "photos" };
        format!("Move {count} selected rejected {word} and companion .xmp sidecars to Trash")
    } else {
        "Select rejected photos to move to Trash".to_string()
    };
    handles.trash_rejects_btn.set_tooltip_text(Some(&tip));
}

/// Opens the non-destructive Import Sheet with live device & thumbnail-cache context.
pub(crate) fn open_import_sheet(
    initial_source: Option<PathBuf>,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (main_lib, devices, thumb_cache_dir, thumb_max_dim) = {
        let mut st = state.borrow_mut();
        if st.import_in_progress {
            drop(st);
            report_status(handles, state, "An import is already running.");
            return;
        }
        st.import_in_progress = true;
        (
            st.main_library_path.clone(),
            st.devices.clone(),
            st.thumbnails.cache_dir().map(Path::to_path_buf),
            st.thumbnails.max_dim(),
        )
    };
    let (hw_s, st_s, hw_p) = (
        Rc::downgrade(handles),
        Rc::clone(state),
        Rc::downgrade(handles),
    );
    let (hw_d, st_d, hw_c, st_closed) = (
        Rc::downgrade(handles),
        Rc::clone(state),
        Rc::downgrade(handles),
        Rc::clone(state),
    );
    present_import_sheet(
        &handles.window,
        ImportSheetParams {
            initial_source,
            main_library_dir: main_lib,
            devices,
            thumb_cache_dir,
            thumb_max_dim,
        },
        Rc::new(move |msg| {
            if let Some(h) = hw_s.upgrade() {
                report_status(&h, &st_s, &msg);
            }
        }),
        Rc::new(move |task| {
            if let Some(h) = hw_p.upgrade() {
                h.sidebar.set_import_progress(task);
            }
        }),
        Rc::new(move |completion| {
            if let Some(h) = hw_d.upgrade() {
                handle_import_completed(completion, &h, &st_d);
            }
        }),
        Rc::new(move || {
            st_closed.borrow_mut().import_in_progress = false;
            if let Some(h) = hw_c.upgrade() {
                h.sidebar.set_import_progress(None);
            }
        }),
    );
}

fn is_session_active(state: &Rc<RefCell<DarkroomAppState>>, source_str: &str) -> bool {
    matches!(
        &state.borrow().workspace_scope,
        WorkspaceScope::Session { folder_path } if folder_path == source_str
    )
}

/// Removes trashed photo paths from `LibrarySession`, caches, and active viewer state.
pub(crate) fn apply_trashed_photos_removal(
    trashed_paths: &[String],
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    if trashed_paths.is_empty() {
        return;
    }
    let subtitle_update = {
        let mut st = state.borrow_mut();
        st.library.remove_trashed_paths(trashed_paths);
        for p in trashed_paths {
            st.thumbnails.invalidate_path(p);
            st.photo_cache.invalidate(p);
            st.iptc_overrides.remove(p);
        }
        let active_was_trashed = st
            .active_photo
            .as_ref()
            .is_some_and(|p| trashed_paths.iter().any(|t| t == &p.path.to_string_lossy()));
        if active_was_trashed {
            st.active_photo = None;
            st.pending_gpu_upload = false;
        }
        if st.library.sidebar_counts().total == 0 {
            st.view_mode = ViewMode::Empty;
            Some("Pure capture. Honest color.".to_string())
        } else if active_was_trashed {
            if st.view_mode == ViewMode::Detail {
                st.view_mode = ViewMode::Grid;
            }
            st.folder_root.as_ref().map(|p| p.to_string_lossy().into_owned())
        } else {
            None
        }
    };
    if let Some(sub) = subtitle_update {
        handles.window_title.set_subtitle(&sub);
    }
    handles.grid.sync_from_library();
    handles.sidebar.refresh();
    refresh_chrome(handles, state);
}

/// Evaluates Rejects filter guardrails, plans byte totals off-thread, confirms via
/// `adw::AlertDialog`, and trashes selected rejected photos + companion sidecars.
pub(crate) fn prompt_trash_selected_rejects(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (specs, catalog_path, req_id) = {
        let st = state.borrow();
        if !st.library.is_in_rejects_filter() {
            return;
        }
        let targets = st.library.selected_reject_paths();
        if targets.is_empty() {
            return;
        }
        let catalog_path = st.folder_root.as_ref().map(|root| {
            let is_portable = matches!(st.workspace_scope, WorkspaceScope::Session { .. });
            Database::resolve_catalog_path(root, is_portable)
        });
        let specs = targets
            .into_iter()
            .map(|master_path| TrashTargetSpec {
                master_path,
                extra_sidecar_paths: Vec::new(),
            })
            .collect::<Vec<_>>();
        (specs, catalog_path, st.folder_request_id)
    };

    let hw = Rc::downgrade(handles);
    let st_chk = Rc::clone(state);
    let st_ui = Rc::clone(state);
    let specs_bg = specs.clone();
    crate::dialogs::spawn_cancellable_worker(
        move || st_chk.borrow().folder_request_id == req_id,
        move || {
            let planned = plan_trash_targets(&specs_bg);
            let mut total_bytes = 0u64;
            for item in &planned {
                total_bytes = total_bytes.saturating_add(item.master_size_bytes);
                for sc in &item.sidecar_paths {
                    if let Ok(m) = std::fs::metadata(sc) {
                        if m.is_file() {
                            total_bytes = total_bytes.saturating_add(m.len());
                        }
                    }
                }
            }
            Ok((planned.len(), total_bytes))
        },
        move |res| {
            let Ok((count, total_bytes)) = res else {
                return;
            };
            let Some(h) = hw.upgrade() else {
                return;
            };
            if !st_ui.borrow().library.is_in_rejects_filter() || count == 0 {
                return;
            }
            let word = if count == 1 { "Photo" } else { "Photos" };
            let file_word = if count == 1 { "file" } else { "files" };
            let heading = format!("Move {count} Rejected {word} to Trash?");
            let body = format!(
                "Moves {count} {file_word} ({}) and any companion .xmp sidecars to the Trash and removes them from the catalog.",
                format_reclaimed_bytes(total_bytes)
            );
            let dialog = adw::AlertDialog::builder()
                .heading(heading)
                .body(body)
                .build();
            dialog.add_responses(&[("cancel", "Cancel"), ("trash", "Move to Trash")]);
            dialog.set_default_response(Some("cancel"));
            dialog.set_response_appearance("trash", adw::ResponseAppearance::Destructive);

            let hw_resp = Rc::downgrade(&h);
            let st_resp = Rc::clone(&st_ui);
            let specs_exec = specs.clone();
            let cat_exec = catalog_path.clone();
            dialog.connect_response(None, move |_dlg, resp| {
                if resp != "trash" {
                    return;
                }
                let hw_done = hw_resp.clone();
                let st_done = Rc::clone(&st_resp);
                let specs_work = specs_exec.clone();
                let cat_work = cat_exec.clone();
                crate::dialogs::spawn_cancellable_worker(
                    || true,
                    move || {
                        let outcome = trash_masters_and_sidecars(&specs_work, gio_trash_path);
                        let db_err = if !outcome.trashed_master_paths.is_empty() {
                            if let Some(ref cat_path) = cat_work {
                                match Database::open(cat_path) {
                                    Ok(db) => db
                                        .delete_photos(&outcome.trashed_master_paths)
                                        .err()
                                        .map(|e| e.to_string()),
                                    Err(e) => Some(e.to_string()),
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        Ok((outcome, db_err))
                    },
                    move |res| {
                        let Ok((outcome, db_err)) = res else {
                            return;
                        };
                        let Some(h) = hw_done.upgrade() else {
                            return;
                        };
                        if !outcome.trashed_master_paths.is_empty() {
                            apply_trashed_photos_removal(&outcome.trashed_master_paths, &h, &st_done);
                        }
                        let trashed_n = outcome.trashed_master_paths.len();
                        let mut msg = if outcome.failed_paths.is_empty() {
                            format!(
                                "Moved {trashed_n} rejected photo(s) to Trash ({} reclaimed).",
                                format_reclaimed_bytes(outcome.reclaimed_bytes)
                            )
                        } else {
                            let first = outcome
                                .error_messages
                                .first()
                                .map(String::as_str)
                                .unwrap_or("unknown error");
                            format!(
                                "Moved {trashed_n} rejected photo(s) to Trash ({} failed: {first}).",
                                outcome.failed_paths.len()
                            )
                        };
                        if let Some(err) = db_err {
                            msg.push_str(&format!(" Catalog cleanup failed: {err}"));
                        }
                        report_status(&h, &st_done, &msg);
                    },
                );
            });
            dialog.present(Some(&h.window));
        },
    );
}

enum PostConsolidationAction {
    PromptTrashFolder,
    StatusOnly(String),
}

/// Handles `ImportCompletion`: refreshes views, prunes source catalog entries, and prompts
/// to move a fully drained source session folder to Trash when safe.
pub(crate) fn handle_import_completed(
    completion: ImportCompletion,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    state.borrow_mut().import_in_progress = false;
    handles.sidebar.set_import_progress(None);
    if completion.backgrounded {
        if let Some(app) = handles.window.application() {
            let title = if completion.cancelled {
                "Import Cancelled"
            } else {
                "Import Complete"
            };
            let notif = gtk4::gio::Notification::new(title);
            notif.set_body(Some(&format!(
                "{} photo(s) imported.",
                completion.report.imported_count
            )));
            app.send_notification(Some("import-status"), &notif);
        }
    }

    let is_main_active = matches!(state.borrow().workspace_scope, WorkspaceScope::MainLibrary);
    if !completion.options.consolidate_duplicates || completion.cancelled {
        if completion.report.imported_count > 0 {
            if is_main_active {
                select_workspace_scope(WorkspaceScope::MainLibrary, handles, state);
            } else if completion.options.move_files {
                let source_str = completion.source_dir.to_string_lossy().to_string();
                if is_session_active(state, &source_str) {
                    select_workspace_scope(
                        WorkspaceScope::Session {
                            folder_path: source_str,
                        },
                        handles,
                        state,
                    );
                }
            }
        }
        return;
    }

    let source_dir = completion.source_dir;
    let source_str = source_dir.to_string_lossy().to_string();
    let is_active_session = matches!(
        &state.borrow().workspace_scope,
        WorkspaceScope::Session { folder_path } if folder_path == &source_str
    );
    let trashed_paths = completion
        .duplicate_trash
        .as_ref()
        .map(|t| t.trashed_master_paths.clone())
        .unwrap_or_default();
    let dup_failed = completion
        .duplicate_trash
        .as_ref()
        .is_some_and(|t| !t.failed_paths.is_empty());

    if is_active_session && !trashed_paths.is_empty() {
        apply_trashed_photos_removal(&trashed_paths, handles, state);
    }
    if is_main_active {
        select_workspace_scope(WorkspaceScope::MainLibrary, handles, state);
    }

    let main_lib = state.borrow().main_library_path.clone();
    let clean_import = completion.report.error_count == 0 && !dup_failed;
    let hw = Rc::downgrade(handles);
    let st_eval = Rc::clone(state);
    let src_bg = source_dir.clone();
    let pruned_bg = trashed_paths.clone();

    crate::dialogs::spawn_cancellable_worker(
        || true,
        move || {
            if !clean_import {
                let _ = Database::prune_catalog_paths(&src_bg, &pruned_bg);
                return Ok(PostConsolidationAction::StatusOnly(
                    "Consolidation finished with errors; source folder kept intact.".to_string(),
                ));
            }
            match evaluate_folder_for_trash_after_consolidation(&src_bg, &main_lib) {
                DrainedFolderEvaluation::SafeToTrash => Ok(PostConsolidationAction::PromptTrashFolder),
                DrainedFolderEvaluation::HasRemainingFiles { count, sample_names } => {
                    let _ = Database::prune_catalog_paths(&src_bg, &pruned_bg);
                    let suffix = if sample_names.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", sample_names.join(", "))
                    };
                    let word = if count == 1 { "file remains" } else { "files remain" };
                    Ok(PostConsolidationAction::StatusOnly(format!(
                        "Source folder kept intact because {count} other {word}{suffix}."
                    )))
                }
                DrainedFolderEvaluation::UnsafeProtectedRoot { reason } => {
                    let _ = Database::prune_catalog_paths(&src_bg, &pruned_bg);
                    Ok(PostConsolidationAction::StatusOnly(format!(
                        "Duplicates moved to Trash; source folder kept intact ({reason})."
                    )))
                }
            }
        },
        move |res| {
            let Some(h) = hw.upgrade() else {
                return;
            };
            let Ok(action) = res else {
                return;
            };
            match action {
                PostConsolidationAction::StatusOnly(msg) => {
                    if is_session_active(&st_eval, &source_str) {
                        select_workspace_scope(
                            WorkspaceScope::Session {
                                folder_path: source_str.clone(),
                            },
                            &h,
                            &st_eval,
                        );
                    }
                    report_status(&h, &st_eval, &msg);
                }
                PostConsolidationAction::PromptTrashFolder => {
                    present_drained_folder_dialog(
                        &source_dir,
                        &trashed_paths,
                        &h,
                        &st_eval,
                    );
                }
            }
        },
    );
}

fn present_drained_folder_dialog(
    source_dir: &Path,
    trashed_paths: &[String],
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let folder_name = source_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| source_dir.to_string_lossy().into_owned());
    let heading = format!("Move \"{folder_name}\" to Trash?");
    let body = "All supported photos from this folder were verified in your Main Library. Move the drained source folder to Trash?";
    let dialog = adw::AlertDialog::builder()
        .heading(heading)
        .body(body)
        .build();
    dialog.add_responses(&[("keep", "Keep Folder"), ("trash", "Move to Trash")]);
    dialog.set_default_response(Some("keep"));
    dialog.set_response_appearance("trash", adw::ResponseAppearance::Destructive);

    let hw = Rc::downgrade(handles);
    let st_cb = Rc::clone(state);
    let src_dir = source_dir.to_path_buf();
    let src_str = source_dir.to_string_lossy().to_string();
    let pruned = trashed_paths.to_vec();
    dialog.connect_response(None, move |_dlg, resp| {
        let Some(h) = hw.upgrade() else {
            return;
        };
        if resp != "trash" {
            let src_keep = src_dir.clone();
            let pruned_keep = pruned.clone();
            let hw_keep = Rc::downgrade(&h);
            let st_keep = Rc::clone(&st_cb);
            let src_str_keep = src_str.clone();
            crate::dialogs::spawn_cancellable_worker(
                || true,
                move || Database::prune_catalog_paths(&src_keep, &pruned_keep),
                move |_| {
                    if let Some(h) = hw_keep.upgrade() {
                        if is_session_active(&st_keep, &src_str_keep) {
                            select_workspace_scope(
                                WorkspaceScope::Session {
                                    folder_path: src_str_keep.clone(),
                                },
                                &h,
                                &st_keep,
                            );
                        }
                    }
                },
            );
            return;
        }

        let active_now = is_session_active(&st_cb, &src_str);
        if active_now {
            h.metadata_sidebar.flush_pending_save();
        }
        let (db_to_close, main_lib) = {
            let mut st = st_cb.borrow_mut();
            let db = if active_now { st.db.take() } else { None };
            (db, st.main_library_path.clone())
        };
        let src_work = src_dir.clone();
        let pruned_work = pruned.clone();
        let src_str_done = src_str.clone();
        let name_done = folder_name.clone();
        let hw_done = Rc::downgrade(&h);
        let st_done = Rc::clone(&st_cb);
        crate::dialogs::spawn_cancellable_worker(
            || true,
            move || {
                if let Some(db) = db_to_close {
                    db.checkpoint_and_close();
                }
                match trash_drained_source_folder(&src_work, &main_lib, gio_trash_path) {
                    Ok(DrainedFolderEvaluation::SafeToTrash) => {
                        Ok(DrainedFolderEvaluation::SafeToTrash)
                    }
                    other => {
                        let _ = Database::prune_catalog_paths(&src_work, &pruned_work);
                        other
                    }
                }
            },
            move |res| {
                let Some(h) = hw_done.upgrade() else {
                    return;
                };
                match res {
                    Ok(DrainedFolderEvaluation::SafeToTrash) => {
                        remove_session_folder(&src_str_done, &h, &st_done);
                        report_status(
                            &h,
                            &st_done,
                            &format!("Moved drained folder \"{name_done}\" to Trash."),
                        );
                    }
                    Ok(DrainedFolderEvaluation::HasRemainingFiles { count, sample_names }) => {
                        if is_session_active(&st_done, &src_str_done) {
                            select_workspace_scope(
                                WorkspaceScope::Session {
                                    folder_path: src_str_done.clone(),
                                },
                                &h,
                                &st_done,
                            );
                        }
                        let suffix = if sample_names.is_empty() {
                            String::new()
                        } else {
                            format!(" ({})", sample_names.join(", "))
                        };
                        report_status(
                            &h,
                            &st_done,
                            &format!("Source folder kept intact ({count} remaining file(s){suffix})."),
                        );
                    }
                    Ok(DrainedFolderEvaluation::UnsafeProtectedRoot { reason }) => {
                        if is_session_active(&st_done, &src_str_done) {
                            select_workspace_scope(
                                WorkspaceScope::Session {
                                    folder_path: src_str_done.clone(),
                                },
                                &h,
                                &st_done,
                            );
                        }
                        report_status(
                            &h,
                            &st_done,
                            &format!("Source folder kept intact ({reason})."),
                        );
                    }
                    Err(err) => {
                        if is_session_active(&st_done, &src_str_done) {
                            select_workspace_scope(
                                WorkspaceScope::Session {
                                    folder_path: src_str_done.clone(),
                                },
                                &h,
                                &st_done,
                            );
                        }
                        report_status(
                            &h,
                            &st_done,
                            &format!("Failed moving \"{name_done}\" to Trash: {err}"),
                        );
                    }
                }
            },
        );
    });
    dialog.present(Some(&handles.window));
}
