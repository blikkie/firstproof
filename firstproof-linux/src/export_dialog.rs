use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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

use crate::io::has_adjacent_xmp_sidecar;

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

/// Presents a native modal Archival Export dialog and executes the selected queue off the UI thread.
pub fn open_export_dialog(
    window: &adw::ApplicationWindow,
    target_paths: Vec<PathBuf>,
    active_override: Option<(String, EditSettings)>,
    on_status: Rc<dyn Fn(String)>,
) {
    if target_paths.is_empty() {
        on_status("Select a photo to export.".to_string());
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
    let size_dd =
        gtk4::DropDown::from_strings(&["Original Size", "4096 px", "2560 px", "2048 px"]);
    let quality_spin = gtk4::SpinButton::with_range(60.0, 100.0, 1.0);
    quality_spin.set_value(95.0);
    let ultra_hdr_switch = gtk4::Switch::new();
    ultra_hdr_switch.set_halign(gtk4::Align::Start);

    let rows: [(&str, &gtk4::Widget); 7] = [
        ("Format", format_dd.upcast_ref::<gtk4::Widget>()),
        ("Color Space", cs_dd.upcast_ref::<gtk4::Widget>()),
        ("Rendering Intent", intent_dd.upcast_ref::<gtk4::Widget>()),
        ("Demosaicing", demosaic_dd.upcast_ref::<gtk4::Widget>()),
        ("Long Edge", size_dd.upcast_ref::<gtk4::Widget>()),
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

    let progress_bar = gtk4::ProgressBar::new();
    progress_bar.set_show_text(true);
    progress_bar.set_visible(false);
    outer.append(&progress_bar);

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

    let cancelled: Rc<RefCell<Option<Arc<AtomicBool>>>> = Rc::new(RefCell::new(None));
    let cancel_flag_slot = Rc::clone(&cancelled);
    let dlg_cancel = dialog.downgrade();
    cancel_btn.connect_clicked(move |_| {
        if let Some(ref flag) = *cancel_flag_slot.borrow() {
            flag.store(true, Ordering::Relaxed);
        } else if let Some(d) = dlg_cancel.upgrade() {
            d.close();
        }
    });
    let cancel_close_slot = Rc::clone(&cancelled);
    dialog.connect_close_request(move |_| {
        if let Some(ref flag) = *cancel_close_slot.borrow() {
            flag.store(true, Ordering::Relaxed);
        }
        gtk4::glib::Propagation::Proceed
    });

    let win_exp = window.clone();
    let dlg_exp = dialog.downgrade();
    let cancel_slot = Rc::clone(&cancelled);
    export_btn.clone().connect_clicked(move |btn| {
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
        let max_dimension = match size_dd.selected() {
            1 => Some(4096),
            2 => Some(2560),
            3 => Some(2048),
            _ => None,
        };
        let jpeg_quality = quality_spin.value().round().clamp(60.0, 100.0) as u8;
        let ultra_hdr = format == ExportFormat::Jpeg && ultra_hdr_switch.is_active();

        let target_paths = target_paths.clone();
        let active_override = active_override.clone();
        let on_status_done = Rc::clone(&on_status);
        let win_run = win_exp.clone();
        let dlg_run = dlg_exp.clone();
        let pb = progress_bar.clone();
        let btn_run = btn.clone();
        let cs_slot = Rc::clone(&cancel_slot);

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
            btn_run.set_sensitive(false);
            pb.set_visible(true);
            pb.set_fraction(0.0);
            pb.set_text(Some("Starting archival export..."));
            let cancel_flag = Arc::new(AtomicBool::new(false));
            *cs_slot.borrow_mut() = Some(Arc::clone(&cancel_flag));

            run_export_worker(req, cancel_flag, pb, dlg_run.clone(), win_run.clone(), on_status_done.clone());
        });
    });

    dialog.present();
}

fn run_export_worker(
    req: ExportRequest,
    cancel_flag: Arc<AtomicBool>,
    progress_bar: gtk4::ProgressBar,
    dialog: gtk4::glib::WeakRef<adw::Window>,
    window: adw::ApplicationWindow,
    on_status: Rc<dyn Fn(String)>,
) {
    let flag_bg = Arc::clone(&cancel_flag);
    crate::dialogs::spawn_cancellable_stream(
        || true,
        move |tx| {
            let total = req.paths.len();
            let mut succeeded = 0usize;
            let mut failed = Vec::new();
            let ext = req.format.ext();

            for (idx, src) in req.paths.iter().enumerate() {
                if flag_bg.load(Ordering::Relaxed) {
                    let _ = tx.send(ExportEvent::Finished {
                        succeeded,
                        failed,
                        cancelled: true,
                        dest_dir: req.dest_dir.clone(),
                    });
                    return;
                }
                let fname = src
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("photo")
                    .to_string();
                let _ = tx.send(ExportEvent::Progress {
                    completed: idx,
                    total,
                    file_name: fname.clone(),
                });

                let out_path = resolve_unique_export_path(&req.dest_dir, src, ext);
                let edits = resolve_edits_for_io(src, req.active_override.as_ref());
                let lens_coeffs = crate::io::resolve_lens_coefficients_for_export(src, &edits);
                match export_photo_file_advanced(
                    src,
                    &out_path,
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
                    Ok(()) => succeeded += 1,
                    Err(err) => failed.push(format!("{fname}: {err}")),
                }
            }

            let _ = tx.send(ExportEvent::Finished {
                succeeded,
                failed,
                cancelled: false,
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
                progress_bar.set_fraction(frac);
                progress_bar.set_text(Some(&format!(
                    "Exporting ({}/{}) — {}",
                    completed + 1,
                    total,
                    file_name
                )));
                on_status(format!("Exporting {}/{}: {}", completed + 1, total, file_name));
            }
            ExportEvent::Finished {
                succeeded,
                failed,
                cancelled,
                dest_dir,
            } => {
                if let Some(d) = dialog.upgrade() {
                    d.close();
                }
                let summary = if cancelled {
                    format!("Export cancelled ({succeeded} written before cancel).")
                } else if failed.is_empty() {
                    format!("Exported {succeeded} archival file(s) to '{}'.", dest_dir.display())
                } else {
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
}
