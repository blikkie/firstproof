use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use firstproof_core::db::{Database, ExportPackageStats};
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::thumb_disk_cache::{migrate_disk_cached_thumbnails, snapshot_disk_cached_thumbnails};

/// Inputs for the Portable Package Export modal (`Copy` vs `Move` with progress and Cancel).
pub struct PortablePackageParams {
    pub paths: Vec<String>,
    pub source_catalog_path: Option<PathBuf>,
    pub thumb_cache_dir: Option<PathBuf>,
    pub thumb_max_dim: u32,
}

enum PackageEvent {
    Progress {
        completed: u32,
        total: u32,
        file_name: String,
    },
    Finished {
        result: Result<ExportPackageStats, String>,
        moved: bool,
        cancelled: bool,
    },
}

/// Returns `true` if `dest_dir` resolves to the parent directory of any source photo.
pub fn destination_collides_with_source(dest_dir: &Path, source_paths: &[String]) -> bool {
    let dest_canon = std::fs::canonicalize(dest_dir).unwrap_or_else(|_| dest_dir.to_path_buf());
    let mut seen_parents = std::collections::HashSet::new();
    source_paths.iter().any(|src| {
        Path::new(src).parent().is_some_and(|parent| {
            seen_parents.insert(parent) && {
                let parent_canon =
                    std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
                parent_canon == dest_canon
            }
        })
    })
}

/// Presents the Copy-vs-Move Portable Package Export modal with live progress and in-flight Cancel.
pub fn present_portable_package_dialog(
    window: &adw::ApplicationWindow,
    params: PortablePackageParams,
    on_status: Rc<dyn Fn(String)>,
    on_moved: Rc<dyn Fn()>,
) {
    if params.paths.is_empty() {
        on_status("Select one or more photos to export as a portable package.".to_string());
        return;
    }

    let dialog = adw::Window::builder()
        .title("Export Portable Package")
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

    let intro = gtk4::Label::new(Some(&format!(
        "Package {} selected photo(s) with companion sidecars and a dedicated .firstproof/catalog.db.",
        params.paths.len()
    )));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    outer.append(&intro);

    let dest_group = adw::PreferencesGroup::new();
    let dest_row = adw::ActionRow::builder()
        .title("Destination Folder")
        .subtitle("No folder selected")
        .use_markup(false)
        .build();
    let choose_btn = gtk4::Button::with_label("Choose…");
    choose_btn.set_valign(gtk4::Align::Center);
    dest_row.add_suffix(&choose_btn);
    dest_group.add(&dest_row);
    outer.append(&dest_group);

    let mode_group = adw::PreferencesGroup::builder()
        .title("Transfer Mode")
        .build();
    let copy_radio = gtk4::CheckButton::new();
    copy_radio.set_active(true);
    copy_radio.set_valign(gtk4::Align::Center);
    let copy_row = adw::ActionRow::builder()
        .title("Copy to Portable Package")
        .subtitle("Keeps original files and records in the current library.")
        .activatable_widget(&copy_radio)
        .build();
    copy_row.add_prefix(&copy_radio);

    let move_radio = gtk4::CheckButton::builder().group(&copy_radio).build();
    move_radio.set_valign(gtk4::Align::Center);
    let move_row = adw::ActionRow::builder()
        .title("Move to Portable Package")
        .subtitle("Removes source files and catalog rows from the current library.")
        .activatable_widget(&move_radio)
        .build();
    move_row.add_prefix(&move_radio);

    mode_group.add(&copy_row);
    mode_group.add(&move_row);
    outer.append(&mode_group);

    let error_lbl = gtk4::Label::new(None);
    error_lbl.set_xalign(0.0);
    error_lbl.set_wrap(true);
    error_lbl.add_css_class("error");
    error_lbl.set_visible(false);
    outer.append(&error_lbl);

    let progress_bar = gtk4::ProgressBar::new();
    progress_bar.set_show_text(true);
    progress_bar.set_visible(false);
    outer.append(&progress_bar);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let export_btn = gtk4::Button::with_label("Copy to Package");
    export_btn.add_css_class("suggested-action");
    export_btn.set_sensitive(false);
    btn_row.append(&cancel_btn);
    btn_row.append(&export_btn);
    outer.append(&btn_row);

    dialog.set_content(Some(&outer));

    let chosen_dest: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
    let running = Rc::new(Cell::new(false));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let flag_destroy = Arc::clone(&cancel_flag);
        dialog.connect_destroy(move |_| {
            flag_destroy.store(true, Ordering::Relaxed);
        });
    }

    {
        let exp_w = export_btn.downgrade();
        move_radio.connect_toggled(move |rb| {
            if let Some(btn) = exp_w.upgrade() {
                if rb.is_active() {
                    btn.set_label("Move to Package");
                } else {
                    btn.set_label("Copy to Package");
                }
            }
        });
    }

    {
        let dlg_w = dialog.downgrade();
        let dest_slot = Rc::clone(&chosen_dest);
        let row_w = dest_row.downgrade();
        let exp_w = export_btn.downgrade();
        let err_w = error_lbl.downgrade();
        let src_paths = params.paths.clone();
        choose_btn.connect_clicked(move |_| {
            let Some(dlg) = dlg_w.upgrade() else { return };
            let chooser = gtk4::FileDialog::builder()
                .title("Choose Package Destination")
                .modal(true)
                .accept_label("Select")
                .build();
            let dest_ok = Rc::clone(&dest_slot);
            let row_ok = row_w.clone();
            let exp_ok = exp_w.clone();
            let err_ok = err_w.clone();
            let err_fail = err_w.clone();
            let srcs = src_paths.clone();
            chooser.select_folder(Some(&dlg), gio::Cancellable::NONE, move |res| {
                crate::dialogs::handle_dialog_result(
                    res,
                    move |folder| {
                        if destination_collides_with_source(&folder, &srcs) {
                            *dest_ok.borrow_mut() = None;
                            if let Some(e) = err_ok.upgrade() {
                                e.set_text("Choose a separate destination folder so source files are not overwritten.");
                                e.set_visible(true);
                            }
                            if let Some(r) = row_ok.upgrade() {
                                r.set_subtitle("Invalid destination folder");
                            }
                            if let Some(b) = exp_ok.upgrade() {
                                b.set_sensitive(false);
                            }
                            return;
                        }
                        *dest_ok.borrow_mut() = Some(folder.clone());
                        if let Some(e) = err_ok.upgrade() {
                            e.set_visible(false);
                        }
                        if let Some(r) = row_ok.upgrade() {
                            r.set_subtitle(&folder.to_string_lossy());
                        }
                        if let Some(b) = exp_ok.upgrade() {
                            b.set_sensitive(true);
                        }
                    },
                    move |msg| {
                        if let Some(e) = err_fail.upgrade() {
                            e.set_text(&msg);
                            e.set_visible(true);
                        }
                    },
                );
            });
        });
    }

    {
        let run_c = Rc::clone(&running);
        let flag_c = Arc::clone(&cancel_flag);
        let btn_c = cancel_btn.downgrade();
        let pb_c = progress_bar.downgrade();
        dialog.connect_close_request(move |_| {
            if run_c.get() {
                flag_c.store(true, Ordering::Relaxed);
                if let Some(b) = btn_c.upgrade() {
                    b.set_sensitive(false);
                    b.set_label("Cancelling…");
                }
                if let Some(pb) = pb_c.upgrade() {
                    pb.set_text(Some("Cancelling after current file…"));
                }
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
    }

    {
        let dlg_w = dialog.downgrade();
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
            } else if let Some(d) = dlg_w.upgrade() {
                d.close();
            }
        });
    }

    {
        let dlg_w = dialog.downgrade();
        let pb_w = progress_bar.downgrade();
        let exp_w = export_btn.downgrade();
        let can_w = cancel_btn.downgrade();
        let dg_w = dest_group.downgrade();
        let mg_w = mode_group.downgrade();
        let err_w = error_lbl.downgrade();
        let dest_slot = Rc::clone(&chosen_dest);
        let run_flag = Rc::clone(&running);
        let cancel_worker = Arc::clone(&cancel_flag);
        let status_cb = Rc::clone(&on_status);
        let moved_cb = Rc::clone(&on_moved);
        let src_paths = params.paths;
        let src_catalog = params.source_catalog_path;
        let cache_dir = params.thumb_cache_dir;
        let max_dim = params.thumb_max_dim;

        export_btn.connect_clicked(move |_| {
            if run_flag.get() {
                return;
            }
            let Some(dest_dir) = dest_slot.borrow().clone() else {
                return;
            };
            let move_files = move_radio.is_active();
            run_flag.set(true);
            cancel_worker.store(false, Ordering::Relaxed);
            if let Some(e) = err_w.upgrade() {
                e.set_visible(false);
            }
            if let Some(b) = exp_w.upgrade() {
                b.set_sensitive(false);
            }
            if let Some(g) = dg_w.upgrade() {
                g.set_sensitive(false);
            }
            if let Some(g) = mg_w.upgrade() {
                g.set_sensitive(false);
            }
            if let Some(pb) = pb_w.upgrade() {
                pb.set_visible(true);
                pb.set_fraction(0.0);
                pb.set_text(Some("Preparing portable package…"));
            }

            let paths = src_paths.clone();
            let cat_opt = src_catalog.clone();
            let cache_opt = cache_dir.clone();
            let cancel_bg = Arc::clone(&cancel_worker);

            let dlg_ev = dlg_w.clone();
            let pb_ev = pb_w.clone();
            let exp_ev = exp_w.clone();
            let can_ev = can_w.clone();
            let dg_ev = dg_w.clone();
            let mg_ev = mg_w.clone();
            let err_ev = err_w.clone();
            let run_ev = Rc::clone(&run_flag);
            let status_ev = Rc::clone(&status_cb);
            let moved_ev = Rc::clone(&moved_cb);

            crate::dialogs::spawn_cancellable_stream(
                || true,
                move |tx| {
                    let thumb_snapshots = cache_opt.as_deref().map(|dir| {
                        snapshot_disk_cached_thumbnails(dir, &paths, max_dim)
                    });
                    let db_res = match cat_opt {
                        Some(ref p) if p.is_file() => Database::open(p)
                            .map_err(|e| format!("Failed opening source catalog: {e}")),
                        _ => Database::open_in_memory()
                            .map_err(|e| format!("Failed initializing package catalog: {e}")),
                    };
                    let result = db_res.and_then(|db| {
                        let cb = |completed: u32, total: u32, file_name: &str| {
                            let _ = tx.send(PackageEvent::Progress {
                                completed,
                                total,
                                file_name: file_name.to_string(),
                            });
                        };
                        let stats = db.export_portable_package_with_progress(
                            &paths,
                            &dest_dir,
                            move_files,
                            Some(&cb),
                            Some(&cancel_bg),
                        )?;
                        if let (Some(dir), Some(snaps)) =
                            (cache_opt.as_deref(), thumb_snapshots.as_ref())
                        {
                            migrate_disk_cached_thumbnails(
                                dir,
                                &stats.transferred_photos,
                                snaps,
                                max_dim,
                            );
                        }
                        Ok(stats)
                    });
                    let cancelled = cancel_bg.load(Ordering::Relaxed);
                    let _ = tx.send(PackageEvent::Finished {
                        result,
                        moved: move_files,
                        cancelled,
                    });
                },
                move |ev| match ev {
                    PackageEvent::Progress {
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
                    PackageEvent::Finished {
                        result,
                        moved,
                        cancelled,
                    } => {
                        run_ev.set(false);
                        match result {
                            Ok(stats) => {
                                let verb = if moved { "Moved" } else { "Exported" };
                                let prefix = if cancelled {
                                    "Package export cancelled"
                                } else {
                                    verb
                                };
                                let msg = if stats.error_count == 0 {
                                    if cancelled {
                                        format!(
                                            "{prefix}: {} photo(s) {} before cancellation.",
                                            stats.exported_count,
                                            if moved { "moved" } else { "copied" }
                                        )
                                    } else {
                                        format!(
                                            "{prefix} {} photo(s) to portable package.",
                                            stats.exported_count
                                        )
                                    }
                                } else {
                                    for m in &stats.error_messages {
                                        eprintln!("firstproof-linux: portable export error: {m}");
                                    }
                                    let first = stats
                                        .error_messages
                                        .first()
                                        .map(|m| format!(": {m}"))
                                        .unwrap_or_default();
                                    format!(
                                        "{prefix} {} photo(s) ({} failed{first}).",
                                        stats.exported_count, stats.error_count
                                    )
                                };
                                if let Some(d) = dlg_ev.upgrade() {
                                    d.close();
                                }
                                status_ev(msg);
                                if moved && stats.exported_count > 0 {
                                    moved_ev();
                                }
                            }
                            Err(err) => {
                                if let Some(b) = exp_ev.upgrade() {
                                    b.set_sensitive(true);
                                }
                                if let Some(b) = can_ev.upgrade() {
                                    b.set_sensitive(true);
                                    b.set_label("Cancel");
                                }
                                if let Some(g) = dg_ev.upgrade() {
                                    g.set_sensitive(true);
                                }
                                if let Some(g) = mg_ev.upgrade() {
                                    g.set_sensitive(true);
                                }
                                if let Some(pb) = pb_ev.upgrade() {
                                    pb.set_text(Some("Package export failed"));
                                }
                                if let Some(e) = err_ev.upgrade() {
                                    e.set_text(&err);
                                    e.set_visible(true);
                                }
                                status_ev(format!("Portable package export failed: {err}"));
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
    fn destination_collision_detects_source_parent_directory() {
        let srcs = vec!["/tmp/shoot/IMG_001.CR2".to_string()];
        assert!(destination_collides_with_source(Path::new("/tmp/shoot"), &srcs));
        assert!(!destination_collides_with_source(Path::new("/tmp/package"), &srcs));
    }
}
