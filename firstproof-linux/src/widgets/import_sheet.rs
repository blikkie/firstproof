use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use firstproof_app_core::{classify_import_phase, format_import_eta};
use firstproof_core::db::{Database, ImportOptions, ImportReport};
use firstproof_core::trash::TrashTargetSpec;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::import_progress::{format_import_summary, ImportProgressViews};
use crate::devices::DetectedDevice;
use crate::thumb_disk_cache::{migrate_disk_cached_thumbnails, snapshot_disk_cached_thumbnails};
use crate::trash_flow::{
    can_consolidate_source, collect_supported_photo_paths_recursive, gio_trash_path,
    trash_masters_and_sidecars, TrashBatchOutcome,
};

/// Parameters controlling an Import Sheet session.
pub struct ImportSheetParams {
    pub initial_source: Option<PathBuf>,
    pub main_library_dir: PathBuf,
    pub devices: Vec<DetectedDevice>,
    pub thumb_cache_dir: Option<PathBuf>,
    pub thumb_max_dim: u32,
}

/// Completed import result returned to the host window lifecycle handler.
pub struct ImportCompletion {
    pub source_dir: PathBuf,
    pub options: ImportOptions,
    pub report: ImportReport,
    pub duplicate_trash: Option<TrashBatchOutcome>,
    pub cancelled: bool,
    pub backgrounded: bool,
}

enum ImportSheetEvent {
    Progress {
        completed: u32,
        total: u32,
        message: String,
    },
    Finished(Box<Result<ImportCompletion, String>>),
}

/// Validates an optional import subfolder as a single relative path segment (rejecting `/`, `\`, `.`, and `..`).
pub fn validate_subfolder_name(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Subfolder name must be a single folder name without slashes or '..'.".to_string());
    }
    let mut comps = std::path::Path::new(trimmed).components();
    match (comps.next(), comps.next()) {
        (Some(std::path::Component::Normal(_)), None) => Ok(Some(trimmed.to_string())),
        _ => Err("Subfolder name must be a single relative folder name.".to_string()),
    }
}

/// Presents the non-destructive Import Sheet modal with options, dedicated progress view
/// (`Run in Background` + `Cancel`), and factual completion summary.
pub fn present_import_sheet(
    window: &adw::ApplicationWindow,
    params: ImportSheetParams,
    on_status: Rc<dyn Fn(String)>,
    on_progress: Rc<dyn Fn(Option<super::ProgressTask>)>,
    on_finished: Rc<dyn Fn(ImportCompletion)>,
    on_closed: Rc<dyn Fn()>,
) {
    let ImportSheetParams {
        initial_source,
        main_library_dir,
        devices,
        thumb_cache_dir,
        thumb_max_dim,
    } = params;

    let dialog = adw::Window::builder()
        .title("Import Photos to Library")
        .transient_for(window)
        .modal(true)
        .default_width(500)
        .resizable(false)
        .build();

    let stack = gtk4::Stack::new();
    stack.set_vhomogeneous(false);
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);

    // Page 1: Options
    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_start(18);
    outer.set_margin_end(18);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);

    let paths_group = adw::PreferencesGroup::builder().title("Locations").build();
    let source_state: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(initial_source.clone()));
    let initial_src_text = initial_source
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "No folder selected".to_string());
    let src_row = adw::ActionRow::builder()
        .title("Source Folder")
        .subtitle(&initial_src_text)
        .subtitle_selectable(true)
        .use_markup(false)
        .build();
    let choose_btn = gtk4::Button::builder()
        .label("Choose…")
        .valign(gtk4::Align::Center)
        .build();
    src_row.add_suffix(&choose_btn);
    paths_group.add(&src_row);
    paths_group.add(
        &adw::ActionRow::builder()
            .title("Destination Library")
            .subtitle(main_library_dir.to_string_lossy().as_ref())
            .subtitle_selectable(true)
            .use_markup(false)
            .build(),
    );
    outer.append(&paths_group);

    let subfolder_entry = gtk4::Entry::builder()
        .placeholder_text("Optional subfolder (e.g. 2026-04-Kyoto)")
        .build();
    outer.append(&subfolder_entry);

    let options_group = adw::PreferencesGroup::builder().title("Options").build();
    let defaults = ImportOptions::default();
    let move_row = adw::SwitchRow::builder()
        .title("Move files instead of copying")
        .active(defaults.move_files)
        .build();
    let sidecars_row = adw::SwitchRow::builder()
        .title("Consolidate XMP &amp; Takeout sidecars")
        .active(defaults.consolidate_sidecars)
        .build();
    let raw_over_jpeg_row = adw::SwitchRow::builder()
        .title("Prefer RAW over companion JPEG")
        .active(defaults.deduplicate_raw_over_jpeg)
        .build();
    let skip_dup_row = adw::SwitchRow::builder()
        .title("Skip existing duplicates")
        .active(defaults.skip_duplicates)
        .build();
    let checksum_row = adw::SwitchRow::builder()
        .title("Verify file checksums")
        .active(defaults.verify_checksum)
        .build();
    let dng_row = adw::SwitchRow::builder()
        .title("Convert proprietary RAW to Archival DNG")
        .active(defaults.convert_to_dng)
        .build();
    let consolidate_row = adw::SwitchRow::builder()
        .title("Consolidate duplicates into Main Library")
        .subtitle("Move unique originals after SHA-256 verification and move verified duplicates to Trash")
        .use_markup(false)
        .sensitive(false)
        .active(false)
        .build();

    let elig_gen = Rc::new(Cell::new(0u64));
    let sync_consolidate_eligibility = {
        let cons_w = consolidate_row.downgrade();
        let lib_dir = main_library_dir.clone();
        let devs = devices.clone();
        let gen_slot = Rc::clone(&elig_gen);
        Rc::new(move |src: Option<&std::path::Path>| {
            let gen = gen_slot.get().wrapping_add(1);
            gen_slot.set(gen);
            if let Some(row) = cons_w.upgrade() {
                row.set_sensitive(false);
                row.set_active(false);
            }
            let Some(src_path) = src.map(PathBuf::from) else {
                return;
            };
            let lib_bg = lib_dir.clone();
            let devs_bg = devs.clone();
            let cons_done = cons_w.clone();
            let gen_chk = Rc::clone(&gen_slot);
            crate::dialogs::spawn_cancellable_worker(
                move || gen_chk.get() == gen,
                move || Ok(can_consolidate_source(Some(&src_path), &lib_bg, &devs_bg)),
                move |res| {
                    if let (Ok(eligible), Some(row)) = (res, cons_done.upgrade()) {
                        row.set_sensitive(eligible);
                        if !eligible {
                            row.set_active(false);
                        }
                    }
                },
            );
        })
    };
    sync_consolidate_eligibility(initial_source.as_deref());

    {
        let (move_w, skip_w, check_w) = (
            move_row.downgrade(),
            skip_dup_row.downgrade(),
            checksum_row.downgrade(),
        );
        consolidate_row.connect_active_notify(move |row| {
            let active = row.is_active();
            for weak in [&move_w, &skip_w, &check_w] {
                if let Some(r) = weak.upgrade() {
                    if active {
                        r.set_active(true);
                    }
                    r.set_sensitive(!active);
                }
            }
        });
    }
    for row in [
        &move_row,
        &sidecars_row,
        &raw_over_jpeg_row,
        &skip_dup_row,
        &checksum_row,
        &dng_row,
        &consolidate_row,
    ] {
        options_group.add(row);
    }
    outer.append(&options_group);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let import_btn = gtk4::Button::with_label("Import");
    import_btn.add_css_class("suggested-action");
    import_btn.set_sensitive(initial_source.as_ref().is_some_and(|p| p.is_dir()));
    btn_row.append(&cancel_btn);
    btn_row.append(&import_btn);
    outer.append(&btn_row);

    let views = Rc::new(ImportProgressViews::build());
    stack.add_named(&outer, Some("options"));
    stack.add_named(&views.progress_page, Some("progress"));
    stack.add_named(&views.done_page, Some("done"));
    stack.set_visible_child_name("options");
    dialog.set_content(Some(&stack));

    let import_started = Rc::new(Cell::new(false));
    let finished = Rc::new(Cell::new(false));
    let backgrounded = Rc::new(Cell::new(false));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let pulse_src: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));

    let stop_pulse: Rc<dyn Fn()> = {
        let p = Rc::clone(&pulse_src);
        Rc::new(move || {
            let src = p.borrow_mut().take();
            if let Some(src) = src {
                src.remove();
            }
        })
    };

    {
        let stop_d = Rc::clone(&stop_pulse);
        dialog.connect_destroy(move |_| stop_d());
    }

    {
        let started_c = Rc::clone(&import_started);
        let fin_c = Rc::clone(&finished);
        let bg_c = Rc::clone(&backgrounded);
        let flag_close = Arc::clone(&cancel_flag);
        let closed_cb = Rc::clone(&on_closed);
        let status_cb = Rc::clone(&on_status);
        let stop_c = Rc::clone(&stop_pulse);
        dialog.connect_close_request(move |_| {
            stop_c();
            if started_c.get() && !fin_c.get() {
                if !bg_c.replace(true) {
                    let msg = if flag_close.load(Ordering::Relaxed) {
                        "Stopping import in background…"
                    } else {
                        "Import continuing in background."
                    };
                    status_cb(msg.to_string());
                }
            } else if !started_c.get() {
                closed_cb();
            }
            glib::Propagation::Proceed
        });
    }

    {
        let dlg_w = dialog.downgrade();
        let bg_c = Rc::clone(&backgrounded);
        let status_cb = Rc::clone(&on_status);
        let stop_c = Rc::clone(&stop_pulse);
        views.bg_btn.connect_clicked(move |_| {
            if !bg_c.replace(true) {
                status_cb("Import continuing in background.".to_string());
            }
            stop_c();
            if let Some(d) = dlg_w.upgrade() {
                d.close();
            }
        });
    }

    {
        let flag_c = Arc::clone(&cancel_flag);
        let views_c = Rc::clone(&views);
        views.cancel_btn.connect_clicked(move |_| {
            flag_c.store(true, Ordering::Relaxed);
            views_c.show_cancelling();
        });
    }

    {
        let dlg_w = dialog.downgrade();
        views.done_btn.connect_clicked(move |_| {
            if let Some(d) = dlg_w.upgrade() {
                d.close();
            }
        });
    }

    {
        let dlg_weak = dialog.downgrade();
        let src_slot = Rc::clone(&source_state);
        let row_weak = src_row.downgrade();
        let imp_weak = import_btn.downgrade();
        let elig_cb = Rc::clone(&sync_consolidate_eligibility);
        let status_cb = Rc::clone(&on_status);
        choose_btn.connect_clicked(move |_| {
            let chooser = gtk4::FileDialog::builder()
                .title("Select Folder to Import")
                .modal(true)
                .accept_label("Select")
                .build();
            let parent = dlg_weak.upgrade();
            let src_inner = Rc::clone(&src_slot);
            let row_inner = row_weak.clone();
            let imp_inner = imp_weak.clone();
            let elig_inner = Rc::clone(&elig_cb);
            let status_inner = Rc::clone(&status_cb);
            chooser.select_folder(parent.as_ref(), gio::Cancellable::NONE, move |res| {
                let status_err = Rc::clone(&status_inner);
                crate::dialogs::handle_dialog_result(
                    res,
                    move |path| {
                        if let Some(r) = row_inner.upgrade() {
                            r.set_subtitle(&path.to_string_lossy());
                        }
                        if let Some(b) = imp_inner.upgrade() {
                            b.set_sensitive(path.is_dir());
                        }
                        elig_inner(Some(&path));
                        *src_inner.borrow_mut() = Some(path);
                    },
                    move |msg| status_err(msg),
                );
            });
        });
    }

    {
        let dlg_weak = dialog.downgrade();
        cancel_btn.connect_clicked(move |_| {
            if let Some(d) = dlg_weak.upgrade() {
                d.close();
            }
        });
    }

    {
        let src_slot = Rc::clone(&source_state);
        let started_flag = Rc::clone(&import_started);
        let fin_flag = Rc::clone(&finished);
        let bg_flag = Rc::clone(&backgrounded);
        let cancel_worker = Arc::clone(&cancel_flag);
        let stack_w = stack.downgrade();
        let views_run = Rc::clone(&views);
        let pulse_slot = Rc::clone(&pulse_src);
        let stop_fn = Rc::clone(&stop_pulse);
        let status_cb = Rc::clone(&on_status);
        let prog_cb = Rc::clone(&on_progress);
        let done_cb = Rc::clone(&on_finished);
        let closed_cb = Rc::clone(&on_closed);
        let cache_dir_opt = thumb_cache_dir.clone();
        let app_notif_outer = window.application();

        import_btn.connect_clicked(move |_| {
            if started_flag.get() {
                return;
            }
            let Some(source_dir) = src_slot.borrow().clone() else {
                return;
            };
            if !source_dir.is_dir() {
                status_cb(format!(
                    "Import source folder is unavailable: '{}'.",
                    source_dir.display()
                ));
                return;
            }
            let subfolder_name = match validate_subfolder_name(&subfolder_entry.text()) {
                Ok(v) => v,
                Err(msg) => {
                    status_cb(msg);
                    return;
                }
            };
            let consolidate_active = consolidate_row.is_active() && consolidate_row.is_sensitive();
            let options = ImportOptions {
                move_files: move_row.is_active() || consolidate_active,
                consolidate_sidecars: sidecars_row.is_active(),
                deduplicate_raw_over_jpeg: raw_over_jpeg_row.is_active(),
                skip_duplicates: skip_dup_row.is_active() || consolidate_active,
                verify_checksum: checksum_row.is_active() || consolidate_active,
                subfolder_name,
                convert_to_dng: dng_row.is_active(),
                consolidate_duplicates: consolidate_active,
            };

            started_flag.set(true);
            fin_flag.set(false);
            cancel_worker.store(false, Ordering::Relaxed);
            views_run.update_progress("Scanning source folder", 0, 0, "", None);
            if let Some(s) = stack_w.upgrade() {
                s.set_visible_child_name("progress");
            }
            prog_cb(Some(super::ProgressTask {
                label: "Scanning".to_string(),
                completed: 0,
                total: 0,
                detail: source_dir.file_name().map(|n| n.to_string_lossy().to_string()),
            }));

            let views_p = Rc::downgrade(&views_run);
            let fin_p = Rc::clone(&fin_flag);
            let bg_p = Rc::clone(&bg_flag);
            *pulse_slot.borrow_mut() = Some(glib::timeout_add_local(
                std::time::Duration::from_millis(80),
                move || {
                    if fin_p.get() || bg_p.get() {
                        return glib::ControlFlow::Break;
                    }
                    if let Some(v) = views_p.upgrade() {
                        v.tick_pulse();
                        glib::ControlFlow::Continue
                    } else {
                        glib::ControlFlow::Break
                    }
                },
            ));

            let dest_dir = main_library_dir.clone();
            let worker_cache_dir = cache_dir_opt.clone();
            let worker_source_dir = source_dir.clone();
            let worker_options = options.clone();
            let cancel_bg = Arc::clone(&cancel_worker);

            let phase_state: Rc<RefCell<(&'static str, Instant)>> =
                Rc::new(RefCell::new(("Scanning source folder", Instant::now())));
            let stack_ev = stack_w.clone();
            let views_ev = Rc::clone(&views_run);
            let fin_ev = Rc::clone(&fin_flag);
            let bg_ev = Rc::clone(&bg_flag);
            let started_ev = Rc::clone(&started_flag);
            let stop_ev = Rc::clone(&stop_fn);
            let status_ev = Rc::clone(&status_cb);
            let prog_ev = Rc::clone(&prog_cb);
            let done_ev = Rc::clone(&done_cb);
            let closed_ev = Rc::clone(&closed_cb);
            let cancel_ev = Arc::clone(&cancel_worker);
            let app_notif = app_notif_outer.clone();

            crate::dialogs::spawn_cancellable_stream(
                || true,
                move |tx| {
                    let has_cached_thumbs = worker_cache_dir
                        .as_deref()
                        .is_some_and(|dir| std::fs::read_dir(dir).is_ok_and(|mut it| it.next().is_some()));
                    let thumb_snapshots = if has_cached_thumbs && !cancel_bg.load(Ordering::Relaxed) {
                        let _ = tx.send(ImportSheetEvent::Progress {
                            completed: 0,
                            total: 0,
                            message: "thumbs:Preparing thumbnail cache…".to_string(),
                        });
                        worker_cache_dir.as_deref().map(|cache_dir| {
                            let candidates = collect_supported_photo_paths_recursive(&worker_source_dir);
                            snapshot_disk_cached_thumbnails(cache_dir, &candidates, thumb_max_dim)
                        })
                    } else {
                        None
                    };
                    let src_catalog_path = Database::resolve_catalog_path(&worker_source_dir, true);
                    let src_db_res = if src_catalog_path.is_file() {
                        Database::open(&src_catalog_path)
                    } else {
                        Database::open_in_memory()
                    };
                    let res = src_db_res
                        .map_err(|e| format!("Failed opening source catalog: {e}"))
                        .and_then(|src_db| {
                            let src = worker_source_dir.to_string_lossy().to_string();
                            let cb = |completed: u32, total: u32, msg: &str| {
                                let _ = tx.send(ImportSheetEvent::Progress {
                                    completed,
                                    total,
                                    message: msg.to_string(),
                                });
                            };
                            src_db.import_to_library_cancellable(
                                &[src],
                                &dest_dir,
                                &worker_options,
                                Some(&cb),
                                Some(&cancel_bg),
                            )
                        })
                        .map(|report| {
                            let cancelled = cancel_bg.load(Ordering::Relaxed);
                            if let (Some(cache_dir), Some(snapshots)) =
                                (worker_cache_dir.as_deref(), thumb_snapshots.as_ref())
                            {
                                migrate_disk_cached_thumbnails(
                                    cache_dir,
                                    &report.transferred_photos,
                                    snapshots,
                                    thumb_max_dim,
                                );
                            }
                            let duplicate_trash = (worker_options.consolidate_duplicates && !cancelled)
                                .then(|| {
                                    let specs: Vec<TrashTargetSpec> = report
                                        .verified_duplicate_targets
                                        .iter()
                                        .map(|t| TrashTargetSpec {
                                            master_path: t.master_path.clone(),
                                            extra_sidecar_paths: t.extra_sidecar_paths.clone(),
                                        })
                                        .collect();
                                    trash_masters_and_sidecars(&specs, gio_trash_path)
                                });
                            ImportCompletion {
                                source_dir: worker_source_dir,
                                options: worker_options,
                                report,
                                duplicate_trash,
                                cancelled,
                                backgrounded: false,
                            }
                        });
                    let _ = tx.send(ImportSheetEvent::Finished(Box::new(res)));
                },
                move |ev| match ev {
                    ImportSheetEvent::Progress {
                        completed,
                        total,
                        message,
                    } => {
                        let (phase_label, detail) = classify_import_phase(&message);
                        let elapsed = {
                            let mut ps = phase_state.borrow_mut();
                            if ps.0 != phase_label {
                                *ps = (phase_label, Instant::now());
                            }
                            ps.1.elapsed().as_secs_f64()
                        };
                        let eta = (!cancel_ev.load(Ordering::Relaxed))
                            .then(|| format_import_eta(completed, total, elapsed))
                            .flatten();
                        if !bg_ev.get() && !cancel_ev.load(Ordering::Relaxed) {
                            views_ev.update_progress(
                                phase_label,
                                completed,
                                total,
                                &detail,
                                eta.as_deref(),
                            );
                        }
                        prog_ev(Some(super::ProgressTask {
                            label: if cancel_ev.load(Ordering::Relaxed) {
                                "Cancelling".to_string()
                            } else {
                                phase_label.to_string()
                            },
                            completed: completed as usize,
                            total: total as usize,
                            detail: (!detail.is_empty()).then_some(detail),
                        }));
                    }
                    ImportSheetEvent::Finished(boxed_res) => {
                        fin_ev.set(true);
                        stop_ev();
                        let was_bg = bg_ev.get();
                        match *boxed_res {
                            Ok(mut completion) => {
                                completion.backgrounded = was_bg;
                                for msg in &completion.report.error_messages {
                                    eprintln!("firstproof-linux: import error: {msg}");
                                }
                                let summary = format_import_summary(&completion);
                                let heading = if completion.cancelled {
                                    "Import Cancelled"
                                } else {
                                    "Import Complete"
                                };
                                status_ev(summary.clone());
                                if !was_bg {
                                    views_ev.show_done(heading, &summary);
                                    if let Some(s) = stack_ev.upgrade() {
                                        s.set_visible_child_name("done");
                                    }
                                }
                                done_ev(completion);
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: import failed: {err}");
                                started_ev.set(false);
                                prog_ev(None);
                                status_ev(format!("Import failed: {err}"));
                                if was_bg {
                                    if let Some(ref app) = app_notif {
                                        let notif = gio::Notification::new("Import Failed");
                                        notif.set_body(Some(&err));
                                        app.send_notification(Some("import-status"), &notif);
                                    }
                                    closed_ev();
                                } else {
                                    views_ev.show_done("Import Failed", &err);
                                    if let Some(s) = stack_ev.upgrade() {
                                        s.set_visible_child_name("done");
                                    }
                                    closed_ev();
                                }
                            }
                        }
                    }
                },
            );
        });
    }

    dialog.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_single_relative_subfolder_names() {
        assert_eq!(validate_subfolder_name("").unwrap(), None);
        assert_eq!(validate_subfolder_name("   ").unwrap(), None);
        assert_eq!(
            validate_subfolder_name("2026-04-Kyoto").unwrap(),
            Some("2026-04-Kyoto".to_string())
        );
        assert!(validate_subfolder_name("..").is_err());
        assert!(validate_subfolder_name(".").is_err());
        assert!(validate_subfolder_name("../escape").is_err());
        assert!(validate_subfolder_name("/tmp/abs").is_err());
        assert!(validate_subfolder_name("a/b").is_err());
        assert!(validate_subfolder_name("a\\b").is_err());
    }
}
