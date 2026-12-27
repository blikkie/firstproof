use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use firstproof_app_core::{
    DuplicateCandidate, DuplicateClusterSelection, DuplicateSelectionState,
};
use firstproof_core::db::{Database, DngBatchReport, DuplicateCluster};
use firstproof_core::trash::TrashTargetSpec;
use firstproof_engine::catalog::is_raw_file_path;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::thumb_disk_cache::{migrate_disk_cached_thumbnails, snapshot_disk_cached_thumbnails};
use crate::trash_flow::{dng_transferred_records, trash_masters_and_sidecars};

/// Disentangled DNG conversion telemetry mirroring `DngConversionTelemetryTests.swift`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DngTelemetrySummary {
    pub newly_transcoded: usize,
    pub reconciled_existing: usize,
    pub deleted_originals: usize,
    pub space_reclaimed_bytes: u64,
}

/// Separates newly transcoded DNGs from already-existing reconciled DNGs and deleted originals.
pub fn summarize_dng_batch(report: &DngBatchReport) -> DngTelemetrySummary {
    let newly_transcoded = report.reports.iter().filter(|r| !r.already_existed).count();
    let reconciled_existing = report.reports.iter().filter(|r| r.already_existed).count();
    let deleted_originals = report.reports.iter().filter(|r| r.deleted_original).count();
    DngTelemetrySummary {
        newly_transcoded,
        reconciled_existing,
        deleted_originals,
        space_reclaimed_bytes: report.space_reclaimed_bytes,
    }
}

/// Filters candidate paths to proprietary non-DNG RAW files eligible for DNG conversion.
pub fn filter_convertible_raw_paths(paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter(|p| {
            let ext = Path::new(p)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            ext != "dng" && is_raw_file_path(p)
        })
        .cloned()
        .collect()
}

fn format_bytes_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

enum DngEvent {
    Progress {
        completed: u32,
        total: u32,
        file_name: String,
    },
    Finished {
        result: Result<DngBatchReport, String>,
        cancelled: bool,
    },
}

/// Presents the Batch Convert to Archival DNG modal and runs conversion off the UI thread.
pub fn present_dng_convert_dialog(
    window: &adw::ApplicationWindow,
    catalog_folder: PathBuf,
    target_paths: Vec<String>,
    thumb_cache_dir: Option<PathBuf>,
    thumb_max_dim: u32,
    on_status: Rc<dyn Fn(String)>,
    on_completed: Rc<dyn Fn()>,
) {
    let candidates = filter_convertible_raw_paths(&target_paths);
    if candidates.is_empty() {
        on_status("No convertible proprietary RAW files selected.".to_string());
        return;
    }

    let dialog = adw::Window::builder()
        .title("Convert to Archival DNG")
        .transient_for(window)
        .modal(true)
        .default_width(440)
        .resizable(false)
        .build();

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_start(18);
    outer.set_margin_end(18);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);

    let intro = gtk4::Label::new(Some(&format!(
        "{} proprietary RAW file(s) ready for verified DNG conversion.",
        candidates.len()
    )));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    outer.append(&intro);

    let group = adw::PreferencesGroup::new();
    let delete_row = adw::SwitchRow::builder()
        .title("Delete original RAW after verified conversion")
        .subtitle("Only removes the source file after checksum verification passes.")
        .active(false)
        .build();
    group.add(&delete_row);
    outer.append(&group);

    let progress_bar = gtk4::ProgressBar::new();
    progress_bar.set_show_text(true);
    progress_bar.set_visible(false);
    outer.append(&progress_bar);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let convert_btn = gtk4::Button::with_label("Convert");
    convert_btn.add_css_class("suggested-action");
    btn_row.append(&cancel_btn);
    btn_row.append(&convert_btn);
    outer.append(&btn_row);

    dialog.set_content(Some(&outer));

    let running = Rc::new(Cell::new(false));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let flag_destroy = Arc::clone(&cancel_flag);
        dialog.connect_destroy(move |_| {
            flag_destroy.store(true, Ordering::Relaxed);
        });
    }
    {
        let run_close = Rc::clone(&running);
        let flag_close = Arc::clone(&cancel_flag);
        let cancel_w = cancel_btn.downgrade();
        let pb_w = progress_bar.downgrade();
        dialog.connect_close_request(move |_| {
            if run_close.get() {
                flag_close.store(true, Ordering::Relaxed);
                if let Some(b) = cancel_w.upgrade() {
                    b.set_sensitive(false);
                    b.set_label("Cancelling…");
                }
                if let Some(pb) = pb_w.upgrade() {
                    pb.set_text(Some("Cancelling after current file…"));
                }
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
    }
    {
        let dlg_weak = dialog.downgrade();
        let run_c = Rc::clone(&running);
        let flag_c = Arc::clone(&cancel_flag);
        let pb_c = progress_bar.downgrade();
        cancel_btn.connect_clicked(move |btn| {
            if run_c.get() {
                flag_c.store(true, Ordering::Relaxed);
                btn.set_sensitive(false);
                btn.set_label("Cancelling…");
                if let Some(pb) = pb_c.upgrade() {
                    pb.set_text(Some("Cancelling after current file…"));
                }
            } else if let Some(d) = dlg_weak.upgrade() {
                d.close();
            }
        });
    }

    {
        let dlg_weak = dialog.downgrade();
        let pb_weak = progress_bar.downgrade();
        let btn_weak = convert_btn.downgrade();
        let cancel_weak = cancel_btn.downgrade();
        let group_weak = group.downgrade();
        let run_flag = Rc::clone(&running);
        let cancel_worker = Arc::clone(&cancel_flag);
        let status_cb = Rc::clone(&on_status);
        let done_cb = Rc::clone(&on_completed);
        convert_btn.connect_clicked(move |_| {
            if run_flag.get() {
                return;
            }
            run_flag.set(true);
            cancel_worker.store(false, Ordering::Relaxed);
            let delete_original = delete_row.is_active();
            if let Some(b) = btn_weak.upgrade() {
                b.set_sensitive(false);
            }
            if let Some(g) = group_weak.upgrade() {
                g.set_sensitive(false);
            }
            if let Some(pb) = pb_weak.upgrade() {
                pb.set_visible(true);
                pb.set_fraction(0.0);
                pb.set_text(Some("Starting DNG conversion…"));
            }

            let folder = catalog_folder.clone();
            let paths = candidates.clone();
            let worker_cache_dir = thumb_cache_dir.clone();
            let cancel_bg = Arc::clone(&cancel_worker);
            let pb_ev = pb_weak.clone();
            let dlg_ev = dlg_weak.clone();
            let btn_ev = btn_weak.clone();
            let cancel_ev = cancel_weak.clone();
            let group_ev = group_weak.clone();
            let run_ev = Rc::clone(&run_flag);
            let status_ev = Rc::clone(&status_cb);
            let done_ev = Rc::clone(&done_cb);

            crate::dialogs::spawn_cancellable_stream(
                || true,
                move |tx| {
                    let thumb_snapshots = worker_cache_dir.as_deref().map(|cache_dir| {
                        snapshot_disk_cached_thumbnails(cache_dir, &paths, thumb_max_dim)
                    });
                    let cb = |completed: u32, total: u32, name: &str| {
                        let _ = tx.send(DngEvent::Progress {
                            completed,
                            total,
                            file_name: name.to_string(),
                        });
                    };
                    let res = Database::batch_convert_catalog_to_dng_cancellable(
                        &folder,
                        &paths,
                        delete_original,
                        Some(&cb),
                        Some(&cancel_bg),
                    );
                    if let (Ok(ref report), Some(cache_dir), Some(snapshots)) = (
                        &res,
                        worker_cache_dir.as_deref(),
                        thumb_snapshots.as_ref(),
                    ) {
                        let pairs = dng_transferred_records(report);
                        migrate_disk_cached_thumbnails(cache_dir, &pairs, snapshots, thumb_max_dim);
                    }
                    let cancelled = cancel_bg.load(Ordering::Relaxed);
                    let _ = tx.send(DngEvent::Finished {
                        result: res,
                        cancelled,
                    });
                },
                move |ev| match ev {
                    DngEvent::Progress {
                        completed,
                        total,
                        file_name,
                    } => {
                        if let Some(pb) = pb_ev.upgrade() {
                            let frac = (completed as f64) / (total.max(1) as f64);
                            pb.set_fraction(frac.clamp(0.0, 1.0));
                            pb.set_text(Some(&format!("({completed}/{total}) {file_name}")));
                        }
                    }
                    DngEvent::Finished { result: res, cancelled } => {
                        run_ev.set(false);
                        match res {
                            Ok(report) => {
                                for msg in &report.error_messages {
                                    eprintln!("firstproof-linux: DNG conversion error: {msg}");
                                }
                                let t = summarize_dng_batch(&report);
                                let mut summary = if cancelled {
                                    format!("DNG cancelled: {} transcoded", t.newly_transcoded)
                                } else {
                                    format!("DNG complete: {} transcoded", t.newly_transcoded)
                                };
                                if t.reconciled_existing > 0 {
                                    summary.push_str(&format!(", {} reconciled", t.reconciled_existing));
                                }
                                if t.deleted_originals > 0 {
                                    summary.push_str(&format!(
                                        ", {} originals removed ({} reclaimed)",
                                        t.deleted_originals,
                                        format_bytes_mb(t.space_reclaimed_bytes)
                                    ));
                                }
                                if report.failed_count > 0 {
                                    let first = report.error_messages.first().map(|m| format!(": {m}")).unwrap_or_default();
                                    summary.push_str(&format!(", {} failed{first}", report.failed_count));
                                }
                                summary.push('.');
                                if let Some(d) = dlg_ev.upgrade() {
                                    d.close();
                                }
                                status_ev(summary);
                                if report.converted_count > 0 {
                                    done_ev();
                                }
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: DNG batch failed: {err}");
                                if let Some(b) = btn_ev.upgrade() { b.set_sensitive(true); }
                                if let Some(b) = cancel_ev.upgrade() {
                                    b.set_sensitive(true);
                                    b.set_label("Cancel");
                                }
                                if let Some(g) = group_ev.upgrade() { g.set_sensitive(true); }
                                if let Some(pb) = pb_ev.upgrade() { pb.set_text(Some("DNG conversion failed")); }
                                status_ev(format!("DNG conversion failed: {err}"));
                            }
                        }
                    }
                },
            );
        });
    }

    dialog.present();
}

/// Scans the active catalog for duplicate captures off-thread and offers FreeDesktop Trash culling.
pub fn present_cull_duplicates_dialog(
    window: &adw::ApplicationWindow,
    catalog_path: PathBuf,
    on_status: Rc<dyn Fn(String)>,
    on_completed: Rc<dyn Fn()>,
) {
    on_status("Scanning catalog for duplicate captures…".to_string());
    let win_weak = window.downgrade();
    let cat_for_trash = catalog_path.clone();
    let status_scan = Rc::clone(&on_status);
    let done_cb = Rc::clone(&on_completed);

    crate::dialogs::spawn_cancellable_worker(
        || true,
        move || {
            let db = Database::open(&catalog_path)
                .map_err(|e| format!("Failed opening catalog: {e}"))?;
            let photos = db
                .get_all_photos()
                .map_err(|e| format!("Failed reading catalog photos: {e}"))?;
            Ok(Database::find_duplicate_clusters_in_memory(photos))
        },
        move |res| match res {
            Ok(clusters) if clusters.is_empty() => {
                status_scan("No duplicate photos found in this catalog.".to_string());
            }
            Ok(clusters) => {
                let Some(win) = win_weak.upgrade() else {
                    return;
                };
                show_duplicate_clusters_modal(
                    &win,
                    cat_for_trash.clone(),
                    clusters,
                    Rc::clone(&status_scan),
                    Rc::clone(&done_cb),
                );
            }
            Err(err) => {
                eprintln!("firstproof-linux: duplicate scan failed: {err}");
                status_scan(format!("Duplicate scan failed: {err}"));
            }
        },
    );
}

/// Summary returned after trashing duplicate captures and updating SQLite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CullDuplicatesOutcome {
    pub trashed: usize,
    pub failed: usize,
    pub first_error: Option<String>,
}

/// Moves duplicate captures and companion sidecars planned by `firstproof_core::trash::plan_trash_targets`
/// via `trash_fn`, then deletes their corresponding rows from the SQLite catalog.
pub fn execute_cull_duplicates<F>(
    catalog_path: &Path,
    duplicate_paths: &[String],
    trash_fn: F,
) -> Result<CullDuplicatesOutcome, String>
where
    F: Fn(&Path) -> Result<(), String>,
{
    let db = Database::open(catalog_path).map_err(|e| format!("Failed opening catalog: {e}"))?;
    let specs: Vec<TrashTargetSpec> = duplicate_paths
        .iter()
        .map(|master_path| TrashTargetSpec {
            master_path: master_path.clone(),
            extra_sidecar_paths: Vec::new(),
        })
        .collect();
    let batch = trash_masters_and_sidecars(&specs, trash_fn);
    let mut trashed = 0usize;
    let mut failed = batch.failed_paths.len();
    let mut first_error = batch.error_messages.into_iter().next();

    for path_str in &batch.trashed_master_paths {
        if let Err(err) = db.delete_photo(path_str) {
            failed += 1;
            let msg = format!("Trashed file but failed removing catalog row: {err}");
            eprintln!("firstproof-linux: {msg} ({path_str})");
            if first_error.is_none() {
                first_error = Some(msg);
            }
        }
        trashed += 1;
    }

    Ok(CullDuplicatesOutcome {
        trashed,
        failed,
        first_error,
    })
}

fn show_duplicate_clusters_modal(
    window: &adw::ApplicationWindow,
    catalog_path: PathBuf,
    clusters: Vec<DuplicateCluster>,
    on_status: Rc<dyn Fn(String)>,
    on_completed: Rc<dyn Fn()>,
) {
    let sel_state = Rc::new(RefCell::new(DuplicateSelectionState::new(
        clusters
            .iter()
            .map(|c| DuplicateClusterSelection {
                original_path: c.original.file_path.clone(),
                keep_all: false,
                duplicates: c
                    .duplicates
                    .iter()
                    .map(|d| DuplicateCandidate {
                        path: d.file_path.clone(),
                        size_bytes: d.file_size.max(0) as u64,
                        keep: false,
                    })
                    .collect(),
            })
            .collect(),
    )));
    let cluster_count = clusters.len();
    let is_syncing = Rc::new(Cell::new(false));

    let dialog = adw::Window::builder()
        .title("Cull Duplicate Captures")
        .transient_for(window)
        .modal(true)
        .default_width(560)
        .default_height(460)
        .build();

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_start(18);
    outer.set_margin_end(18);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);

    let summary_lbl = gtk4::Label::new(None);
    summary_lbl.set_xalign(0.0);
    summary_lbl.set_wrap(true);
    outer.append(&summary_lbl);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let trash_btn = gtk4::Button::new();
    trash_btn.add_css_class("destructive-action");
    btn_row.append(&cancel_btn);
    btn_row.append(&trash_btn);

    let refresh_summary: Rc<dyn Fn()> = {
        let sel_r = Rc::clone(&sel_state);
        let lbl_w = summary_lbl.downgrade();
        let btn_w = trash_btn.downgrade();
        Rc::new(move || {
            let (queued, bytes) = {
                let s = sel_r.borrow();
                (s.queued_count(), s.reclaimable_bytes())
            };
            if let Some(l) = lbl_w.upgrade() {
                if queued > 0 {
                    l.set_text(&format!(
                        "{cluster_count} cluster(s): {queued} duplicate file(s) queued for Trash ({} reclaimable). Check Keep to exempt.",
                        format_bytes_mb(bytes)
                    ));
                } else {
                    l.set_text("All duplicate files are marked Keep (nothing queued for Trash).");
                }
            }
            if let Some(b) = btn_w.upgrade() {
                b.set_sensitive(queued > 0);
                b.set_label(&if queued > 0 {
                    format!("Move {queued} to Trash")
                } else {
                    "Move to Trash".to_string()
                });
            }
        })
    };

    let scroll = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();

    for (c_idx, cluster) in clusters.iter().enumerate() {
        let keep_all_cb = gtk4::CheckButton::with_label("Keep all");
        keep_all_cb.set_valign(gtk4::Align::Center);
        let header_row = adw::ActionRow::builder()
            .title(format!("Original: {}", cluster.original.file_name))
            .subtitle(format!("{} duplicate(s)", cluster.duplicates.len()))
            .use_markup(false)
            .activatable_widget(&keep_all_cb)
            .build();
        header_row.add_suffix(&keep_all_cb);
        list.append(&header_row);

        let child_cbs: Rc<RefCell<Vec<gtk4::CheckButton>>> = Rc::new(RefCell::new(Vec::new()));
        for (d_idx, dup) in cluster.duplicates.iter().enumerate() {
            let dup_cb = gtk4::CheckButton::with_label("Keep");
            dup_cb.set_valign(gtk4::Align::Center);
            let dup_row = adw::ActionRow::builder()
                .title(format!("  {}", dup.file_name))
                .subtitle(format_bytes_mb(dup.file_size.max(0) as u64))
                .use_markup(false)
                .activatable_widget(&dup_cb)
                .build();
            dup_row.add_prefix(&dup_cb);
            list.append(&dup_row);
            child_cbs.borrow_mut().push(dup_cb.clone());

            let sel_d = Rc::clone(&sel_state);
            let sync_d = Rc::clone(&is_syncing);
            let parent_w = keep_all_cb.downgrade();
            let refresh_d = Rc::clone(&refresh_summary);
            dup_cb.connect_toggled(move |cb| {
                if sync_d.get() {
                    return;
                }
                let parent_kept = {
                    let mut s = sel_d.borrow_mut();
                    s.set_duplicate_kept(c_idx, d_idx, cb.is_active());
                    s.clusters[c_idx].keep_all
                };
                if let Some(pcb) = parent_w.upgrade() {
                    sync_d.set(true);
                    pcb.set_active(parent_kept);
                    sync_d.set(false);
                }
                refresh_d();
            });
        }

        let sel_c = Rc::clone(&sel_state);
        let sync_c = Rc::clone(&is_syncing);
        let children_c = Rc::clone(&child_cbs);
        let refresh_c = Rc::clone(&refresh_summary);
        keep_all_cb.connect_toggled(move |cb| {
            if sync_c.get() {
                return;
            }
            let kept = cb.is_active();
            sel_c.borrow_mut().set_cluster_kept(c_idx, kept);
            let targets: Vec<gtk4::CheckButton> = children_c.borrow().clone();
            sync_c.set(true);
            for child in targets {
                child.set_active(kept);
            }
            sync_c.set(false);
            refresh_c();
        });
    }

    refresh_summary();
    scroll.set_child(Some(&list));
    outer.append(&scroll);
    outer.append(&btn_row);
    dialog.set_content(Some(&outer));

    {
        let dlg_weak = dialog.downgrade();
        cancel_btn.connect_clicked(move |_| {
            if let Some(d) = dlg_weak.upgrade() {
                d.close();
            }
        });
    }

    {
        let dlg_weak = dialog.downgrade();
        let btn_weak = trash_btn.downgrade();
        let sel_go = Rc::clone(&sel_state);
        let status_cb = Rc::clone(&on_status);
        let done_cb = Rc::clone(&on_completed);
        trash_btn.connect_clicked(move |_| {
            let paths = sel_go.borrow().trash_paths();
            if paths.is_empty() {
                return;
            }
            if let Some(b) = btn_weak.upgrade() {
                b.set_sensitive(false);
                b.set_label("Moving to Trash…");
            }
            let cat_path = catalog_path.clone();
            let dlg_done = dlg_weak.clone();
            let status_done = Rc::clone(&status_cb);
            let done_done = Rc::clone(&done_cb);

            crate::dialogs::spawn_cancellable_worker(
                || true,
                move || {
                    execute_cull_duplicates(&cat_path, &paths, |p| {
                        gio::File::for_path(p)
                            .trash(gio::Cancellable::NONE)
                            .map_err(|e| e.to_string())
                    })
                },
                move |res| {
                    if let Some(d) = dlg_done.upgrade() {
                        d.close();
                    }
                    match res {
                        Ok(out) if out.failed == 0 => {
                            status_done(format!("Moved {} duplicate file(s) to Trash.", out.trashed));
                            done_done();
                        }
                        Ok(out) => {
                            let detail = out.first_error.as_deref().unwrap_or("unknown error");
                            status_done(format!(
                                "Moved {} duplicate(s) to Trash ({} failed: {detail}).",
                                out.trashed, out.failed
                            ));
                            done_done();
                        }
                        Err(err) => {
                            status_done(format!("Cull duplicates failed: {err}"));
                        }
                    }
                },
            );
        });
    }

    dialog.present();
}

#[cfg(test)]
#[path = "workflow_dialogs_tests.rs"]
mod tests;
