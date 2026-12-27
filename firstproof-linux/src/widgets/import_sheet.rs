use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use firstproof_core::db::{Database, ImportOptions, ImportReport};
use firstproof_core::trash::TrashTargetSpec;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::devices::DetectedDevice;
use crate::thumb_disk_cache::{migrate_disk_cached_thumbnails, snapshot_disk_cached_thumbnails};
use crate::trash_flow::{
    can_consolidate_source, collect_supported_photo_paths_recursive, format_reclaimed_bytes,
    gio_trash_path, trash_masters_and_sidecars, TrashBatchOutcome,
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

/// Presents the non-destructive Import Sheet modal with full `ImportOptions` controls
/// and live streaming progress from `Database::import_to_library`.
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
        .default_width(480)
        .resizable(false)
        .build();

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_start(18);
    outer.set_margin_end(18);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);

    let paths_group = adw::PreferencesGroup::builder()
        .title("Locations")
        .build();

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

    let dest_row = adw::ActionRow::builder()
        .title("Destination Library")
        .subtitle(main_library_dir.to_string_lossy().as_ref())
        .subtitle_selectable(true)
        .use_markup(false)
        .build();
    paths_group.add(&dest_row);
    outer.append(&paths_group);

    let subfolder_entry = gtk4::Entry::builder()
        .placeholder_text("Optional subfolder (e.g. 2026-04-Kyoto)")
        .build();
    outer.append(&subfolder_entry);

    let options_group = adw::PreferencesGroup::builder()
        .title("Options")
        .build();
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

    let elig_gen = Rc::new(std::cell::Cell::new(0u64));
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
        let move_w = move_row.downgrade();
        let skip_w = skip_dup_row.downgrade();
        let check_w = checksum_row.downgrade();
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

    let progress_bar = gtk4::ProgressBar::new();
    progress_bar.set_show_text(true);
    progress_bar.set_visible(false);
    outer.append(&progress_bar);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let import_btn = gtk4::Button::with_label("Import");
    import_btn.add_css_class("suggested-action");
    import_btn.set_sensitive(initial_source.as_ref().is_some_and(|p| p.is_dir()));
    btn_row.append(&cancel_btn);
    btn_row.append(&import_btn);
    outer.append(&btn_row);

    dialog.set_content(Some(&outer));

    let importing = Rc::new(std::cell::Cell::new(false));
    {
        let imp_close = Rc::clone(&importing);
        let status_close = Rc::clone(&on_status);
        let closed_cb = Rc::clone(&on_closed);
        dialog.connect_close_request(move |_| {
            if imp_close.get() {
                status_close("Import is still running; wait for completion.".to_string());
                gtk4::glib::Propagation::Stop
            } else {
                closed_cb();
                gtk4::glib::Propagation::Proceed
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
                match res {
                    Ok(file) => {
                        if let Some(path) = file.path() {
                            if let Some(r) = row_inner.upgrade() {
                                r.set_subtitle(&path.to_string_lossy());
                            }
                            if let Some(b) = imp_inner.upgrade() {
                                b.set_sensitive(path.is_dir());
                            }
                            elig_inner(Some(&path));
                            *src_inner.borrow_mut() = Some(path);
                        } else {
                            status_inner(
                                "Selected import source is not a local filesystem path."
                                    .to_string(),
                            );
                        }
                    }
                    Err(err) => {
                        if !err.matches(gtk4::DialogError::Dismissed) {
                            status_inner(format!("Import folder chooser failed: {err}"));
                        }
                    }
                }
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
        let dlg_weak = dialog.downgrade();
        let src_slot = Rc::clone(&source_state);
        let imp_flag = Rc::clone(&importing);
        let pb_weak = progress_bar.downgrade();
        let btn_imp_weak = import_btn.downgrade();
        let btn_choose_weak = choose_btn.downgrade();
        let btn_cancel_weak = cancel_btn.downgrade();
        let entry_weak = subfolder_entry.downgrade();
        let opts_weak = options_group.downgrade();
        let status_cb = Rc::clone(&on_status);
        let prog_cb = Rc::clone(&on_progress);
        let done_cb = Rc::clone(&on_finished);
        let cache_dir_opt = thumb_cache_dir.clone();
        import_btn.connect_clicked(move |_| {
            if imp_flag.get() {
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

            imp_flag.set(true);
            if let Some(b) = btn_imp_weak.upgrade() {
                b.set_sensitive(false);
            }
            if let Some(b) = btn_choose_weak.upgrade() {
                b.set_sensitive(false);
            }
            if let Some(b) = btn_cancel_weak.upgrade() {
                b.set_sensitive(false);
            }
            if let Some(e) = entry_weak.upgrade() {
                e.set_sensitive(false);
            }
            if let Some(g) = opts_weak.upgrade() {
                g.set_sensitive(false);
            }
            if let Some(pb) = pb_weak.upgrade() {
                pb.set_visible(true);
                pb.set_fraction(0.0);
                pb.set_text(Some("Scanning source folder…"));
            }
            prog_cb(Some(super::ProgressTask {
                label: "Scanning".to_string(),
                completed: 0,
                total: 0,
                detail: source_dir.file_name().map(|n| n.to_string_lossy().to_string()),
            }));

            let dest_dir = main_library_dir.clone();
            let pb_ev = pb_weak.clone();
            let dlg_ev = dlg_weak.clone();
            let imp_ev = Rc::clone(&imp_flag);
            let btn_imp_ev = btn_imp_weak.clone();
            let btn_choose_ev = btn_choose_weak.clone();
            let btn_cancel_ev = btn_cancel_weak.clone();
            let entry_ev = entry_weak.clone();
            let opts_ev = opts_weak.clone();
            let status_ev = Rc::clone(&status_cb);
            let prog_ev = Rc::clone(&prog_cb);
            let done_ev = Rc::clone(&done_cb);

            let worker_cache_dir = cache_dir_opt.clone();
            let worker_source_dir = source_dir.clone();
            let worker_options = options.clone();
            crate::dialogs::spawn_cancellable_stream(
                || true,
                move |tx| {
                    let thumb_snapshots = worker_cache_dir.as_deref().map(|cache_dir| {
                        let candidates = collect_supported_photo_paths_recursive(&worker_source_dir);
                        snapshot_disk_cached_thumbnails(cache_dir, &candidates, thumb_max_dim)
                    });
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
                            src_db.import_to_library(&[src], &dest_dir, &worker_options, Some(&cb))
                        })
                        .map(|report| {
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
                            let duplicate_trash = worker_options.consolidate_duplicates.then(|| {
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
                        if let Some(pb) = pb_ev.upgrade() {
                            let frac = (completed as f64) / (total.max(1) as f64);
                            pb.set_fraction(frac.clamp(0.0, 1.0));
                            let label = if total > 0 {
                                format!("({completed}/{total}) {message}")
                            } else {
                                message.clone()
                            };
                            pb.set_text(Some(&label));
                        }
                        prog_ev(Some(super::ProgressTask {
                            label: "Importing".to_string(),
                            completed: completed as usize,
                            total: total as usize,
                            detail: (!message.is_empty()).then_some(message),
                        }));
                    }
                    ImportSheetEvent::Finished(boxed_res) => {
                        imp_ev.set(false);
                        match *boxed_res {
                            Ok(completion) => {
                                let report = &completion.report;
                                for msg in &report.error_messages {
                                    eprintln!("firstproof-linux: import error: {msg}");
                                }
                                let mut summary = format!(
                                    "Imported {} photo(s) ({} skipped",
                                    report.imported_count, report.skipped_duplicates
                                );
                                if report.dng_converted_count > 0 {
                                    summary.push_str(&format!(
                                        ", {} converted to DNG",
                                        report.dng_converted_count
                                    ));
                                }
                                if let Some(ref trash) = completion.duplicate_trash {
                                    if !trash.trashed_master_paths.is_empty() {
                                        summary.push_str(&format!(
                                            ", {} duplicate(s) trashed ({} reclaimed)",
                                            trash.trashed_master_paths.len(),
                                            format_reclaimed_bytes(trash.reclaimed_bytes)
                                        ));
                                    }
                                    if !trash.failed_paths.is_empty() {
                                        summary.push_str(&format!(
                                            ", {} duplicate trash failed",
                                            trash.failed_paths.len()
                                        ));
                                    }
                                }
                                if report.error_count > 0 {
                                    let first = report
                                        .error_messages
                                        .first()
                                        .map(|m| format!(": {m}"))
                                        .unwrap_or_default();
                                    summary.push_str(&format!(
                                        ", {} failed{first}",
                                        report.error_count
                                    ));
                                }
                                summary.push_str(").");
                                if let Some(d) = dlg_ev.upgrade() {
                                    d.close();
                                }
                                status_ev(summary);
                                done_ev(completion);
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: import failed: {err}");
                                if let Some(b) = btn_imp_ev.upgrade() {
                                    b.set_sensitive(true);
                                }
                                if let Some(b) = btn_choose_ev.upgrade() {
                                    b.set_sensitive(true);
                                }
                                if let Some(b) = btn_cancel_ev.upgrade() {
                                    b.set_sensitive(true);
                                }
                                if let Some(e) = entry_ev.upgrade() {
                                    e.set_sensitive(true);
                                }
                                if let Some(g) = opts_ev.upgrade() {
                                    g.set_sensitive(true);
                                }
                                if let Some(pb) = pb_ev.upgrade() {
                                    pb.set_text(Some("Import failed"));
                                }
                                prog_ev(None);
                                status_ev(format!("Import failed: {err}"));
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
