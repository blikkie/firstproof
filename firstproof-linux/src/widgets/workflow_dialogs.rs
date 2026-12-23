use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use firstproof_core::db::{Database, DngBatchReport, DuplicateCluster};
use firstproof_engine::catalog::is_raw_file_path;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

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
    Finished(Result<DngBatchReport, String>),
}

/// Presents the Batch Convert to Archival DNG modal and runs conversion off the UI thread.
pub fn present_dng_convert_dialog(
    window: &adw::ApplicationWindow,
    catalog_folder: PathBuf,
    target_paths: Vec<String>,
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
    {
        let run_close = Rc::clone(&running);
        let status_close = Rc::clone(&on_status);
        dialog.connect_close_request(move |_| {
            if run_close.get() {
                status_close("DNG conversion is still running; wait for completion.".to_string());
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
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
        let dlg_weak = dialog.downgrade();
        let pb_weak = progress_bar.downgrade();
        let btn_weak = convert_btn.downgrade();
        let cancel_weak = cancel_btn.downgrade();
        let group_weak = group.downgrade();
        let run_flag = Rc::clone(&running);
        let status_cb = Rc::clone(&on_status);
        let done_cb = Rc::clone(&on_completed);
        convert_btn.connect_clicked(move |_| {
            if run_flag.get() {
                return;
            }
            run_flag.set(true);
            let delete_original = delete_row.is_active();
            if let Some(b) = btn_weak.upgrade() {
                b.set_sensitive(false);
            }
            if let Some(b) = cancel_weak.upgrade() {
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
                    let cb = |completed: u32, total: u32, name: &str| {
                        let _ = tx.send(DngEvent::Progress {
                            completed,
                            total,
                            file_name: name.to_string(),
                        });
                    };
                    let res = Database::batch_convert_catalog_to_dng(
                        &folder,
                        &paths,
                        delete_original,
                        Some(&cb),
                    );
                    let _ = tx.send(DngEvent::Finished(res));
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
                    DngEvent::Finished(res) => {
                        run_ev.set(false);
                        match res {
                            Ok(report) => {
                                for msg in &report.error_messages {
                                    eprintln!("firstproof-linux: DNG conversion error: {msg}");
                                }
                                let t = summarize_dng_batch(&report);
                                let mut summary = format!(
                                    "DNG complete: {} transcoded",
                                    t.newly_transcoded
                                );
                                if t.reconciled_existing > 0 {
                                    summary.push_str(&format!(
                                        ", {} reconciled",
                                        t.reconciled_existing
                                    ));
                                }
                                if t.deleted_originals > 0 {
                                    summary.push_str(&format!(
                                        ", {} originals removed ({} reclaimed)",
                                        t.deleted_originals,
                                        format_bytes_mb(t.space_reclaimed_bytes)
                                    ));
                                }
                                if report.failed_count > 0 {
                                    let first = report
                                        .error_messages
                                        .first()
                                        .map(|m| format!(": {m}"))
                                        .unwrap_or_default();
                                    summary.push_str(&format!(
                                        ", {} failed{first}",
                                        report.failed_count
                                    ));
                                }
                                summary.push('.');
                                if let Some(d) = dlg_ev.upgrade() {
                                    d.close();
                                }
                                status_ev(summary);
                                done_ev();
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: DNG batch failed: {err}");
                                if let Some(b) = btn_ev.upgrade() {
                                    b.set_sensitive(true);
                                }
                                if let Some(b) = cancel_ev.upgrade() {
                                    b.set_sensitive(true);
                                }
                                if let Some(g) = group_ev.upgrade() {
                                    g.set_sensitive(true);
                                }
                                if let Some(pb) = pb_ev.upgrade() {
                                    pb.set_text(Some("DNG conversion failed"));
                                }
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

fn show_duplicate_clusters_modal(
    window: &adw::ApplicationWindow,
    catalog_path: PathBuf,
    clusters: Vec<DuplicateCluster>,
    on_status: Rc<dyn Fn(String)>,
    on_completed: Rc<dyn Fn()>,
) {
    let dup_paths: Vec<String> = clusters
        .iter()
        .flat_map(|c| c.duplicates.iter().map(|d| d.file_path.clone()))
        .collect();
    let total_bytes: u64 = clusters
        .iter()
        .flat_map(|c| c.duplicates.iter())
        .map(|d| d.file_size.max(0) as u64)
        .sum();

    let dialog = adw::Window::builder()
        .title("Cull Duplicate Captures")
        .transient_for(window)
        .modal(true)
        .default_width(520)
        .default_height(420)
        .build();

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_start(18);
    outer.set_margin_end(18);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);

    let summary_lbl = gtk4::Label::new(Some(&format!(
        "Found {} cluster(s) with {} duplicate file(s) ({} reclaimable). Master originals are kept.",
        clusters.len(),
        dup_paths.len(),
        format_bytes_mb(total_bytes)
    )));
    summary_lbl.set_xalign(0.0);
    summary_lbl.set_wrap(true);
    outer.append(&summary_lbl);

    let scroll = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    for cluster in &clusters {
        let trash_names: Vec<&str> = cluster
            .duplicates
            .iter()
            .map(|d| d.file_name.as_str())
            .collect();
        let row = adw::ActionRow::builder()
            .title(format!("Keep: {}", cluster.original.file_name))
            .subtitle(format!("Trash: {}", trash_names.join(", ")))
            .use_markup(false)
            .build();
        list.append(&row);
    }
    scroll.set_child(Some(&list));
    outer.append(&scroll);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let trash_btn = gtk4::Button::with_label("Move Duplicates to Trash");
    trash_btn.add_css_class("destructive-action");
    btn_row.append(&cancel_btn);
    btn_row.append(&trash_btn);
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
        let status_cb = Rc::clone(&on_status);
        let done_cb = Rc::clone(&on_completed);
        trash_btn.connect_clicked(move |_| {
            if let Some(b) = btn_weak.upgrade() {
                b.set_sensitive(false);
                b.set_label("Moving to Trash…");
            }
            let paths = dup_paths.clone();
            let cat_path = catalog_path.clone();
            let dlg_done = dlg_weak.clone();
            let status_done = Rc::clone(&status_cb);
            let done_done = Rc::clone(&done_cb);

            crate::dialogs::spawn_cancellable_worker(
                || true,
                move || {
                    let db = Database::open(&cat_path)
                        .map_err(|e| format!("Failed opening catalog: {e}"))?;
                    let mut trashed = 0usize;
                    let mut failed = 0usize;
                    let mut first_error: Option<String> = None;
                    for path_str in &paths {
                        let file_path = Path::new(path_str);
                        match gio::File::for_path(file_path).trash(gio::Cancellable::NONE) {
                            Ok(()) => {
                                // Move adjacent XMP sidecars (lower and uppercase) to Trash if present.
                                for sidecar in [
                                    file_path.with_extension("xmp"),
                                    file_path.with_extension("XMP"),
                                    PathBuf::from(format!("{path_str}.xmp")),
                                    PathBuf::from(format!("{path_str}.XMP")),
                                ] {
                                    if sidecar.is_file() {
                                        if let Err(err) = gio::File::for_path(&sidecar)
                                            .trash(gio::Cancellable::NONE)
                                        {
                                            eprintln!(
                                                "firstproof-linux: failed trashing sidecar '{}': {err}",
                                                sidecar.display()
                                            );
                                        }
                                    }
                                }
                                if let Err(err) = db.delete_photo(path_str) {
                                    failed += 1;
                                    let msg = format!(
                                        "Trashed file but failed removing catalog row: {err}"
                                    );
                                    eprintln!("firstproof-linux: {msg} ({path_str})");
                                    if first_error.is_none() {
                                        first_error = Some(msg);
                                    }
                                }
                                trashed += 1;
                            }
                            Err(err) => {
                                failed += 1;
                                eprintln!(
                                    "firstproof-linux: failed trashing '{path_str}': {err}"
                                );
                                if first_error.is_none() {
                                    first_error = Some(err.to_string());
                                }
                            }
                        }
                    }
                    Ok((trashed, failed, first_error))
                },
                move |res| {
                    if let Some(d) = dlg_done.upgrade() {
                        d.close();
                    }
                    match res {
                        Ok((trashed, 0, _)) => {
                            status_done(format!("Moved {trashed} duplicate file(s) to Trash."));
                            done_done();
                        }
                        Ok((trashed, failed, first_err)) => {
                            let detail = first_err.as_deref().unwrap_or("unknown error");
                            status_done(format!(
                                "Moved {trashed} duplicate(s) to Trash ({failed} failed: {detail})."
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
mod tests {
    use super::*;
    use firstproof_core::dng::DngConvertReport;

    fn make_item_report(
        source: &str,
        dng: &str,
        already_existed: bool,
        deleted_original: bool,
    ) -> DngConvertReport {
        DngConvertReport {
            source_path: PathBuf::from(source),
            dng_path: PathBuf::from(dng),
            source_size_bytes: 20_000_000,
            dng_size_bytes: 16_000_000,
            compression_ratio: 20.0,
            source_cfa_sha256: String::new(),
            disk_cfa_sha256: String::new(),
            verification_passed: true,
            deleted_original,
            already_existed,
            elapsed_ms: 250.0,
            sidecars_migrated: Vec::new(),
        }
    }

    #[test]
    fn pure_transcoding_batch_classifies_all_as_newly_transcoded() {
        let report = DngBatchReport {
            total_requested: 3,
            converted_count: 3,
            reconciled_existing_count: 0,
            skipped_count: 0,
            failed_count: 0,
            total_source_bytes: 60_000_000,
            total_dng_bytes: 48_000_000,
            space_reclaimed_bytes: 0,
            reports: vec![
                make_item_report("/tmp/raw1.cr2", "/tmp/raw1.dng", false, false),
                make_item_report("/tmp/raw2.cr2", "/tmp/raw2.dng", false, false),
                make_item_report("/tmp/raw3.cr2", "/tmp/raw3.dng", false, false),
            ],
            error_messages: Vec::new(),
        };
        let t = summarize_dng_batch(&report);
        assert_eq!(t.newly_transcoded, 3);
        assert_eq!(t.reconciled_existing, 0);
        assert_eq!(t.deleted_originals, 0);
    }

    #[test]
    fn reconciled_existing_dngs_are_never_reported_as_newly_transcoded() {
        let report = DngBatchReport {
            total_requested: 2,
            converted_count: 2,
            reconciled_existing_count: 2,
            skipped_count: 0,
            failed_count: 0,
            total_source_bytes: 40_000_000,
            total_dng_bytes: 32_000_000,
            space_reclaimed_bytes: 40_000_000,
            reports: vec![
                make_item_report("/tmp/raw1.cr2", "/tmp/raw1.dng", true, true),
                make_item_report("/tmp/raw2.cr2", "/tmp/raw2.dng", true, true),
            ],
            error_messages: Vec::new(),
        };
        let t = summarize_dng_batch(&report);
        assert_eq!(t.newly_transcoded, 0);
        assert_eq!(t.reconciled_existing, 2);
        assert_eq!(t.deleted_originals, 2);
    }

    #[test]
    fn mixed_batch_calculates_independent_tallies() {
        let report = DngBatchReport {
            total_requested: 3,
            converted_count: 3,
            reconciled_existing_count: 1,
            skipped_count: 0,
            failed_count: 0,
            total_source_bytes: 60_000_000,
            total_dng_bytes: 48_000_000,
            space_reclaimed_bytes: 40_000_000,
            reports: vec![
                make_item_report("/tmp/raw1.cr2", "/tmp/raw1.dng", false, true),
                make_item_report("/tmp/raw2.cr2", "/tmp/raw2.dng", false, false),
                make_item_report("/tmp/raw3.cr2", "/tmp/raw3.dng", true, true),
            ],
            error_messages: Vec::new(),
        };
        let t = summarize_dng_batch(&report);
        assert_eq!(t.newly_transcoded, 2);
        assert_eq!(t.reconciled_existing, 1);
        assert_eq!(t.deleted_originals, 2);
    }

    #[test]
    fn filters_proprietary_raws_excluding_dng_and_rasters() {
        let inputs = vec![
            "/a/photo1.CR2".to_string(),
            "/a/photo2.dng".to_string(),
            "/a/photo3.DNG".to_string(),
            "/a/photo4.arw".to_string(),
            "/a/photo5.jpg".to_string(),
        ];
        assert_eq!(
            filter_convertible_raw_paths(&inputs),
            vec!["/a/photo1.CR2".to_string(), "/a/photo4.arw".to_string()]
        );
    }
}
