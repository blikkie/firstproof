use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use firstproof_core::export::export_photo_file_advanced;
use firstproof_core::raw::extract_metadata_fast;
use firstproof_core::xmp::read_xmp_file;
use firstproof_core::{
    decode_exif_orientation, DemosaicQuality, EditSettings, ExportColorSpace,
    ExportRenderingIntent, RenderTier,
};
use firstproof_engine::is_raw_file_path;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use rayon::prelude::*;

use crate::io::has_adjacent_xmp_sidecar;

/// Handles for the non-blocking bottom Batch Export HUD bar in `window.blp`.
pub struct ExportHudHandles {
    pub revealer: gtk4::Revealer,
    pub label: gtk4::Label,
    pub progress: gtk4::ProgressBar,
    pub cancel_btn: gtk4::Button,
    pub cancel_flag: Rc<RefCell<Option<Arc<AtomicBool>>>>,
}

/// Resolves the `Long Edge` dropdown index + custom spin value into `Option<u32>`.
pub fn resolve_max_dimension(selected_idx: u32, custom_px: f64) -> Option<u32> {
    match selected_idx {
        1 => Some(4096),
        2 => Some(2560),
        3 => Some(2048),
        4 => Some(custom_px.round().clamp(256.0, 16384.0) as u32),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Jpeg,
    Tiff16,
}

impl ExportFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Tiff16 => "tif",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub paths: Vec<PathBuf>,
    pub dest_dir: PathBuf,
    pub format: ExportFormat,
    pub color_space: ExportColorSpace,
    pub rendering_intent: ExportRenderingIntent,
    pub demosaic_quality: DemosaicQuality,
    pub max_dimension: Option<u32>,
    pub jpeg_quality: u8,
    pub ultra_hdr: bool,
    pub active_override: Option<(String, EditSettings)>,
}

enum ExportEvent {
    Progress {
        completed: usize,
        total: usize,
        file_name: String,
    },
    Finished {
        succeeded: usize,
        failed: Vec<String>,
        cancelled: bool,
        dest_dir: PathBuf,
    },
}

/// Resolves the `EditSettings` for archival export or printing without double-decoding RAW negatives.
pub fn resolve_edits_for_io(
    path: &Path,
    active_override: Option<&(String, EditSettings)>,
) -> EditSettings {
    let path_str = path.to_string_lossy();
    if let Some((active_path, edits)) = active_override {
        if active_path == path_str.as_ref() {
            return edits.clone();
        }
    }

    let is_raw = is_raw_file_path(&path_str);
    if has_adjacent_xmp_sidecar(path) {
        if let Ok(xmp) = read_xmp_file(path) {
            let mut edits = xmp.edits;
            if is_raw
                && xmp.as_shot_temperature.is_none()
                && (edits.temperature - 5500.0).abs() < 1e-2
                && edits.tint.abs() < 1e-2
            {
                // Tell `apply_scene_referred_edits_with_tier` to preserve the camera's As-Shot WB.
                edits.temperature = 0.0;
            }
            return edits;
        }
    }

    let mut edits = EditSettings::default();
    if is_raw {
        edits.temperature = 0.0;
    }
    if let Ok(meta) = extract_metadata_fast(path) {
        if let Some(orient) = meta.orientation {
            let ex = decode_exif_orientation(orient);
            edits.rotation = ex.rotation;
            edits.flip_horizontal = ex.flip_horizontal;
            edits.flip_vertical = ex.flip_vertical;
        }
    }
    edits
}

/// Computes a collision-free output path under `dest_dir` with extension `ext`.
pub fn resolve_unique_export_path(dest_dir: &Path, src_path: &Path, ext: &str) -> PathBuf {
    let stem = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("export");
    let clean_ext = ext.trim_start_matches('.');
    let first = dest_dir.join(format!("{stem}.{clean_ext}"));
    if !first.exists() {
        return first;
    }
    for n in 1u32..10_000 {
        let candidate = dest_dir.join(format!("{stem}_{n}.{clean_ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dest_dir.join(format!("{stem}_export.{clean_ext}"))
}

/// Presents a native modal Archival Export dialog; upon choosing a destination folder, closes
/// immediately and runs the bounded Rayon export queue in the non-blocking bottom HUD.
pub fn open_export_dialog(
    window: &adw::ApplicationWindow,
    target_paths: Vec<PathBuf>,
    active_override: Option<(String, EditSettings)>,
    hud: &ExportHudHandles,
    on_status: Rc<dyn Fn(String)>,
) {
    if target_paths.is_empty() {
        on_status("Select a photo to export.".to_string());
        return;
    }
    if hud.cancel_flag.borrow().is_some() {
        on_status("An export batch is already running.".to_string());
        return;
    }

    let dialog = adw::Window::builder()
        .title("Export Archival Copy")
        .transient_for(window)
        .modal(true)
        .default_width(420)
        .resizable(false)
        .build();

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_start(18);
    outer.set_margin_end(18);
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);

    let count_lbl = gtk4::Label::new(Some(&if target_paths.len() == 1 {
        let name = target_paths[0]
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("photo");
        format!("Exporting 1 photo: {name}")
    } else {
        format!("Exporting {} selected photos", target_paths.len())
    }));
    count_lbl.set_xalign(0.0);
    count_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    count_lbl.add_css_class("slider-readout");
    outer.append(&count_lbl);

    let grid = gtk4::Grid::builder()
        .row_spacing(10)
        .column_spacing(12)
        .build();

    let format_dd = gtk4::DropDown::from_strings(&[
        "JPEG (8-bit, ICC)",
        "TIFF (16-bit Archival)",
    ]);
    let cs_dd = gtk4::DropDown::from_strings(&["sRGB", "Display P3"]);
    let intent_dd = gtk4::DropDown::from_strings(&["Relative Colorimetric", "Perceptual"]);
    let demosaic_dd =
        gtk4::DropDown::from_strings(&["Archival RCD (Recommended)", "Standard"]);
    let size_dd = gtk4::DropDown::from_strings(&[
        "Original Size",
        "4096 px",
        "2560 px",
        "2048 px",
        "Custom…",
    ]);
    let custom_size_spin = gtk4::SpinButton::with_range(256.0, 16384.0, 64.0);
    custom_size_spin.set_value(1920.0);
    custom_size_spin.set_visible(false);
    let size_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    size_box.append(&size_dd);
    size_box.append(&custom_size_spin);
    let quality_spin = gtk4::SpinButton::with_range(60.0, 100.0, 1.0);
    quality_spin.set_value(95.0);
    let ultra_hdr_switch = gtk4::Switch::new();
    ultra_hdr_switch.set_halign(gtk4::Align::Start);

    let rows: [(&str, &gtk4::Widget); 7] = [
        ("Format", format_dd.upcast_ref::<gtk4::Widget>()),
        ("Color Space", cs_dd.upcast_ref::<gtk4::Widget>()),
        ("Rendering Intent", intent_dd.upcast_ref::<gtk4::Widget>()),
        ("Demosaicing", demosaic_dd.upcast_ref::<gtk4::Widget>()),
        ("Long Edge", size_box.upcast_ref::<gtk4::Widget>()),
        ("JPEG Quality", quality_spin.upcast_ref::<gtk4::Widget>()),
        ("Ultra HDR Gain Map", ultra_hdr_switch.upcast_ref::<gtk4::Widget>()),
    ];
    for (r, (lbl_text, widget)) in rows.into_iter().enumerate() {
        let lbl = gtk4::Label::new(Some(lbl_text));
        lbl.set_xalign(0.0);
        lbl.set_hexpand(true);
        grid.attach(&lbl, 0, r as i32, 1, 1);
        grid.attach(widget, 1, r as i32, 1, 1);
    }
    outer.append(&grid);

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let export_btn = gtk4::Button::with_label("Choose Folder & Export...");
    export_btn.add_css_class("suggested-action");
    btn_row.append(&cancel_btn);
    btn_row.append(&export_btn);
    outer.append(&btn_row);

    dialog.set_content(Some(&outer));

    let qs_tog = quality_spin.clone();
    let uh_tog = ultra_hdr_switch.clone();
    format_dd.connect_selected_notify(move |dd| {
        let is_jpeg = dd.selected() == 0;
        qs_tog.set_sensitive(is_jpeg);
        uh_tog.set_sensitive(is_jpeg);
    });
    let cs_tog = custom_size_spin.clone();
    size_dd.connect_selected_notify(move |dd| {
        cs_tog.set_visible(dd.selected() == 4);
    });

    let dlg_cancel = dialog.downgrade();
    cancel_btn.connect_clicked(move |_| {
        if let Some(d) = dlg_cancel.upgrade() {
            d.close();
        }
    });

    let win_exp = window.clone();
    let dlg_exp = dialog.downgrade();
    let hud_rev = hud.revealer.clone();
    let hud_lbl = hud.label.clone();
    let hud_pb = hud.progress.clone();
    let hud_cancel_slot = Rc::clone(&hud.cancel_flag);
    export_btn.clone().connect_clicked(move |_btn| {
        let chooser = gtk4::FileDialog::builder()
            .title("Select Export Destination Folder")
            .modal(true)
            .accept_label("Export Here")
            .build();

        let format = if format_dd.selected() == 1 {
            ExportFormat::Tiff16
        } else {
            ExportFormat::Jpeg
        };
        let color_space = if cs_dd.selected() == 1 {
            ExportColorSpace::DisplayP3
        } else {
            ExportColorSpace::Srgb
        };
        let rendering_intent = if intent_dd.selected() == 1 {
            ExportRenderingIntent::Perceptual
        } else {
            ExportRenderingIntent::RelativeColorimetric
        };
        let demosaic_quality = if demosaic_dd.selected() == 1 {
            DemosaicQuality::Standard
        } else {
            DemosaicQuality::Archival
        };
        custom_size_spin.update();
        let max_dimension = resolve_max_dimension(size_dd.selected(), custom_size_spin.value());
        let jpeg_quality = quality_spin.value().round().clamp(60.0, 100.0) as u8;
        let ultra_hdr = format == ExportFormat::Jpeg && ultra_hdr_switch.is_active();

        let target_paths = target_paths.clone();
        let active_override = active_override.clone();
        let on_status_done = Rc::clone(&on_status);
        let win_run = win_exp.clone();
        let dlg_run = dlg_exp.clone();
        let rev_run = hud_rev.clone();
        let lbl_run = hud_lbl.clone();
        let pb_run = hud_pb.clone();
        let cs_slot = Rc::clone(&hud_cancel_slot);

        let parent_win: gtk4::Window = dlg_exp
            .upgrade()
            .map(|d| d.upcast())
            .unwrap_or_else(|| win_exp.clone().upcast());
        chooser.select_folder(Some(&parent_win), gio::Cancellable::NONE, move |res| {
            let Ok(file) = res else {
                return;
            };
            let Some(dest_dir) = file.path() else {
                on_status_done("Selected export destination is not a local folder.".to_string());
                return;
            };

            let req = ExportRequest {
                paths: target_paths.clone(),
                dest_dir,
                format,
                color_space,
                rendering_intent,
                demosaic_quality,
                max_dimension,
                jpeg_quality,
                ultra_hdr,
                active_override: active_override.clone(),
            };
            if let Some(d) = dlg_run.upgrade() {
                d.close();
            }
            if cs_slot.borrow().is_some() {
                on_status_done("An export batch is already running.".to_string());
                return;
            }
            let cancel_flag = Arc::new(AtomicBool::new(false));
            *cs_slot.borrow_mut() = Some(Arc::clone(&cancel_flag));
            rev_run.set_reveal_child(true);
            lbl_run.set_text(&format!("Exporting {} archival file(s)…", req.paths.len()));
            pb_run.set_fraction(0.0);
            pb_run.set_text(Some(&format!("0/{}", req.paths.len())));

            run_export_worker(
                req,
                cancel_flag,
                rev_run.clone(),
                lbl_run.clone(),
                pb_run.clone(),
                Rc::clone(&cs_slot),
                win_run.clone(),
                on_status_done.clone(),
            );
        });
    });

    dialog.present();
}

fn reserve_unique_export_paths(dest_dir: &Path, srcs: &[PathBuf], ext: &str) -> Vec<(PathBuf, PathBuf)> {
    let mut reserved: HashSet<PathBuf> = HashSet::new();
    let mut pairs = Vec::with_capacity(srcs.len());
    let clean_ext = ext.trim_start_matches('.');
    for src in srcs {
        let stem = src
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("export");
        let first = dest_dir.join(format!("{stem}.{clean_ext}"));
        let chosen = if !first.exists() && !reserved.contains(&first) {
            first
        } else {
            let mut found = dest_dir.join(format!("{stem}_export.{clean_ext}"));
            for n in 1u32..10_000 {
                let candidate = dest_dir.join(format!("{stem}_{n}.{clean_ext}"));
                if !candidate.exists() && !reserved.contains(&candidate) {
                    found = candidate;
                    break;
                }
            }
            found
        };
        reserved.insert(chosen.clone());
        pairs.push((src.clone(), chosen));
    }
    pairs
}

/// Summary returned after executing a bounded parallel Rayon export batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportBatchOutcome {
    pub succeeded: usize,
    pub failed: Vec<String>,
    pub cancelled: bool,
}

/// Executes a bounded parallel Rayon export batch over pre-reserved unique output paths.
pub fn execute_export_batch(
    req: &ExportRequest,
    cancel_flag: &AtomicBool,
    on_progress: impl Fn(usize, usize, String) + Sync,
) -> ExportBatchOutcome {
    let total = req.paths.len();
    let ext = req.format.ext();
    let jobs = reserve_unique_export_paths(&req.dest_dir, &req.paths, ext);

    let completed = AtomicUsize::new(0);
    let succeeded = AtomicUsize::new(0);
    let failed: Mutex<Vec<String>> = Mutex::new(Vec::new());

    let threads = std::thread::available_parallelism()
        .map(|n| (n.get() / 2).clamp(1, 4))
        .unwrap_or(2);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build();

    let run_jobs = || {
        jobs.par_iter().for_each(|(src, out_path)| {
            if cancel_flag.load(Ordering::Relaxed) {
                return;
            }
            let fname = src
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("photo")
                .to_string();
            let edits = resolve_edits_for_io(src, req.active_override.as_ref());
            let lens_coeffs = crate::io::resolve_lens_coefficients_for_export(src, &edits);
            match export_photo_file_advanced(
                src,
                out_path,
                &edits,
                lens_coeffs.as_ref(),
                req.jpeg_quality,
                req.max_dimension,
                req.color_space,
                req.rendering_intent,
                req.ultra_hdr,
                req.demosaic_quality,
                RenderTier::ArchivalExport,
            ) {
                Ok(()) => {
                    succeeded.fetch_add(1, Ordering::Relaxed);
                }
                Err(err) => {
                    if let Ok(mut list) = failed.lock() {
                        list.push(format!("{fname}: {err}"));
                    }
                }
            }
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            on_progress(done, total, fname);
        });
    };
    match pool {
        Ok(p) => p.install(run_jobs),
        Err(err) => {
            eprintln!("firstproof-linux: Rayon pool init failed ({err}); using global pool.");
            run_jobs();
        }
    }

    let cancelled = cancel_flag.load(Ordering::Relaxed) && completed.load(Ordering::Relaxed) < total;
    ExportBatchOutcome {
        succeeded: succeeded.load(Ordering::Relaxed),
        failed: failed.into_inner().unwrap_or_default(),
        cancelled,
    }
}

fn run_export_worker(
    req: ExportRequest,
    cancel_flag: Arc<AtomicBool>,
    hud_revealer: gtk4::Revealer,
    hud_label: gtk4::Label,
    hud_progress: gtk4::ProgressBar,
    cancel_slot: Rc<RefCell<Option<Arc<AtomicBool>>>>,
    window: adw::ApplicationWindow,
    on_status: Rc<dyn Fn(String)>,
) {
    let flag_bg = Arc::clone(&cancel_flag);
    crate::dialogs::spawn_cancellable_stream(
        || true,
        move |tx| {
            let outcome = execute_export_batch(&req, &flag_bg, |completed, total, file_name| {
                let _ = tx.send(ExportEvent::Progress {
                    completed,
                    total,
                    file_name,
                });
            });
            let _ = tx.send(ExportEvent::Finished {
                succeeded: outcome.succeeded,
                failed: outcome.failed,
                cancelled: outcome.cancelled,
                dest_dir: req.dest_dir,
            });
        },
        move |ev| match ev {
            ExportEvent::Progress {
                completed,
                total,
                file_name,
            } => {
                let frac = (completed as f64) / (total.max(1) as f64);
                hud_progress.set_fraction(frac.clamp(0.0, 1.0));
                hud_progress.set_text(Some(&format!("{completed}/{total}")));
                hud_label.set_text(&format!("Processed {file_name} ({completed}/{total})"));
            }
            ExportEvent::Finished {
                succeeded,
                failed,
                cancelled,
                dest_dir,
            } => {
                *cancel_slot.borrow_mut() = None;
                hud_revealer.set_reveal_child(false);
                let summary = if cancelled {
                    format!("Export cancelled ({succeeded} written before cancel).")
                } else if failed.is_empty() {
                    format!("Exported {succeeded} archival file(s) to '{}'.", dest_dir.display())
                } else {
                    for msg in &failed {
                        eprintln!("firstproof-linux: export error: {msg}");
                    }
                    format!(
                        "Exported {succeeded} file(s); {} failed ({}).",
                        failed.len(),
                        failed[0]
                    )
                };
                if let Some(app) = window.application() {
                    let title = if cancelled {
                        "Export Cancelled"
                    } else if failed.is_empty() {
                        "Export Complete"
                    } else {
                        "Export Finished With Errors"
                    };
                    let notif = gio::Notification::new(title);
                    notif.set_body(Some(&summary));
                    app.send_notification(Some("export-status"), &notif);
                }
                on_status(summary);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn resolves_unique_export_path_without_overwriting() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_export_path_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let src = PathBuf::from("/tmp/DSC0001.ARW");
        let p0 = resolve_unique_export_path(&dir, &src, "jpg");
        assert_eq!(p0.file_name().and_then(|s| s.to_str()), Some("DSC0001.jpg"));

        fs::write(&p0, b"existing").unwrap();
        let p1 = resolve_unique_export_path(&dir, &src, ".tif");
        assert_eq!(p1.file_name().and_then(|s| s.to_str()), Some("DSC0001.tif"));

        fs::write(dir.join("DSC0001.tif"), b"existing").unwrap();
        let p2 = resolve_unique_export_path(&dir, &src, "tif");
        assert_eq!(p2.file_name().and_then(|s| s.to_str()), Some("DSC0001_1.tif"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_preset_and_custom_max_dimensions() {
        assert_eq!(resolve_max_dimension(0, 1920.0), None);
        assert_eq!(resolve_max_dimension(1, 1920.0), Some(4096));
        assert_eq!(resolve_max_dimension(2, 1920.0), Some(2560));
        assert_eq!(resolve_max_dimension(3, 1920.0), Some(2048));
        assert_eq!(resolve_max_dimension(4, 1600.4), Some(1600));
        assert_eq!(resolve_max_dimension(4, 10.0), Some(256));
        assert_eq!(resolve_max_dimension(4, 50000.0), Some(16384));
    }

    #[test]
    fn reserve_unique_export_paths_avoids_parallel_stem_collisions() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_export_reserve_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        fs::write(dir.join("DSC0001.jpg"), b"existing").unwrap();
        let srcs = vec![
            PathBuf::from("/a/DSC0001.ARW"),
            PathBuf::from("/b/DSC0001.CR2"),
            PathBuf::from("/c/DSC0001.NEF"),
        ];
        let pairs = reserve_unique_export_paths(&dir, &srcs, "jpg");
        assert_eq!(pairs[0].1.file_name().and_then(|s| s.to_str()), Some("DSC0001_1.jpg"));
        assert_eq!(pairs[1].1.file_name().and_then(|s| s.to_str()), Some("DSC0001_2.jpg"));
        assert_eq!(pairs[2].1.file_name().and_then(|s| s.to_str()), Some("DSC0001_3.jpg"));

        let _ = fs::remove_dir_all(&dir);
    }
}
