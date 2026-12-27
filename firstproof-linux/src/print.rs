use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use firstproof_core::export::export_photo_file_advanced;
use firstproof_core::{
    DemosaicQuality, EditSettings, ExportColorSpace, ExportRenderingIntent, RenderTier,
};
use gtk4::{gio, glib, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::*;

static PRINT_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Single photo job passed to `print_photos_async` / `export_photos_to_pdf_async` (ordered one photo per page).
#[derive(Clone, Debug)]
pub struct PrintTarget {
    pub path: PathBuf,
    pub edits: EditSettings,
    pub known_dimensions: Option<(u32, u32)>,
}

struct RenderedPrintImage {
    width: i32,
    height: i32,
    cairo_rgb24: Vec<u8>,
}

pub use firstproof_app_core::{
    compute_print_fit_rect, ensure_pdf_extension, is_landscape_after_edits,
    suggest_print_pdf_basename, suggest_print_pdf_path,
};

fn default_print_output_dir() -> PathBuf {
    gtk4::glib::user_special_dir(gtk4::glib::UserDirectory::Documents)
        .filter(|d| d.is_dir())
        .unwrap_or_else(gtk4::glib::home_dir)
}

/// Converts packed `RGB8` pixels into native-endian Cairo `Format::Rgb24` bytes (`[x, R, G, B]` in native `u32`).
pub fn rgb8_to_cairo_rgb24(rgb8: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((rgb8.len() / 3) * 4);
    for px in rgb8.as_chunks::<3>().0 {
        let word = 0xFF00_0000u32
            | ((px[0] as u32) << 16)
            | ((px[1] as u32) << 8)
            | (px[2] as u32);
        out.extend_from_slice(&word.to_ne_bytes());
    }
    out
}

/// Opens the native GTK `PrintOperation` dialog immediately and renders each requested archival
/// 16-bit TIFF off the UI thread on demand when GTK requests `draw_page` (`set_defer_drawing`).
pub fn print_photos_async(
    window: &adw::ApplicationWindow,
    targets: Vec<PrintTarget>,
    on_status: Rc<dyn Fn(String)>,
    on_finished: Rc<dyn Fn()>,
) {
    if targets.is_empty() {
        on_status("Select a photo to print.".to_string());
        on_finished();
        return;
    }
    run_print_operation(window, targets, None, on_status, on_finished);
}

/// Opens a native XDG/Dolphin Save File chooser pre-filled with `<stem>.pdf` (or `<stem>_<N>_photos.pdf`)
/// and exports archival pages directly via `GtkPrintOperationAction::Export`.
pub fn export_photos_to_pdf_async(
    window: &adw::ApplicationWindow,
    targets: Vec<PrintTarget>,
    on_status: Rc<dyn Fn(String)>,
    on_finished: Rc<dyn Fn()>,
) {
    if targets.is_empty() {
        on_status("Select a photo to save as PDF.".to_string());
        on_finished();
        return;
    }

    let paths: Vec<PathBuf> = targets.iter().map(|t| t.path.clone()).collect();
    let pdf_basename = suggest_print_pdf_basename(&paths);
    let output_dir = default_print_output_dir();

    let filter = gtk4::FileFilter::new();
    filter.set_name(Some("PDF Documents"));
    filter.add_mime_type("application/pdf");
    filter.add_suffix("pdf");
    let filters = gio::ListStore::new::<gtk4::FileFilter>();
    filters.append(&filter);

    let dialog = gtk4::FileDialog::builder()
        .title("Save Print as PDF")
        .modal(true)
        .accept_label("Save PDF")
        .initial_name(format!("{pdf_basename}.pdf"))
        .initial_folder(&gio::File::for_path(&output_dir))
        .filters(&filters)
        .build();

    let win = window.clone();
    dialog.save(Some(window), gio::Cancellable::NONE, move |res| match res {
        Ok(file) => {
            let Some(path) = file.path() else {
                on_status("Selected PDF destination is not a local filesystem path.".to_string());
                on_finished();
                return;
            };
            let dest_pdf = ensure_pdf_extension(path);
            run_print_operation(&win, targets, Some(dest_pdf), on_status, on_finished);
        }
        Err(err) => {
            if !err.matches(gtk4::DialogError::Dismissed) {
                on_status(format!("Save PDF dialog failed: {err}"));
            }
            on_finished();
        }
    });
}

fn run_print_operation(
    window: &adw::ApplicationWindow,
    targets: Vec<PrintTarget>,
    export_pdf_path: Option<PathBuf>,
    on_status: Rc<dyn Fn(String)>,
    on_finished: Rc<dyn Fn()>,
) {
    let paths: Vec<PathBuf> = targets.iter().map(|t| t.path.clone()).collect();
    let pdf_basename = suggest_print_pdf_basename(&paths);
    let page_count = targets.len() as i32;
    let first = &targets[0];

    let page_setup = gtk4::PageSetup::new();
    let is_landscape = first
        .known_dimensions
        .map(|(w, h)| is_landscape_after_edits(w, h, &first.edits))
        .unwrap_or(true);
    page_setup.set_orientation(if is_landscape {
        gtk4::PageOrientation::Landscape
    } else {
        gtk4::PageOrientation::Portrait
    });

    let op = gtk4::PrintOperation::new();
    op.set_job_name(&pdf_basename);
    op.set_n_pages(page_count);
    op.set_embed_page_setup(true);
    op.set_allow_async(true);
    op.set_show_progress(true);
    op.set_default_page_setup(Some(&page_setup));

    if let Some(ref pdf_path) = export_pdf_path {
        op.set_export_filename(pdf_path);
    } else {
        let output_dir = default_print_output_dir();
        let suggested_pdf = suggest_print_pdf_path(&output_dir, &paths);
        let output_uri = gio::File::for_path(&suggested_pdf).uri();

        let settings = gtk4::PrintSettings::new();
        settings.set(
            gtk4::PRINT_SETTINGS_OUTPUT_DIR.as_str(),
            Some(&output_dir.to_string_lossy()),
        );
        settings.set(
            gtk4::PRINT_SETTINGS_OUTPUT_BASENAME.as_str(),
            Some(&pdf_basename),
        );
        settings.set(
            gtk4::PRINT_SETTINGS_OUTPUT_FILE_FORMAT.as_str(),
            Some("pdf"),
        );
        settings.set(
            gtk4::PRINT_SETTINGS_OUTPUT_URI.as_str(),
            Some(output_uri.as_str()),
        );
        op.set_print_settings(Some(&settings));
    }

    let finished = Rc::new(Cell::new(false));
    let user_cancelled = Rc::new(Cell::new(false));
    let pulse_src: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let active_op: Rc<RefCell<Option<gtk4::PrintOperation>>> =
        Rc::new(RefCell::new(Some(op.clone())));

    let is_pdf = export_pdf_path.is_some();
    let prep_win = adw::Window::builder()
        .title(if is_pdf { "Saving Archival PDF" } else { "Preparing Archival Print" })
        .transient_for(window)
        .modal(true)
        .default_width(380)
        .resizable(false)
        .build();
    let prep_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    prep_box.set_margin_start(18);
    prep_box.set_margin_end(18);
    prep_box.set_margin_top(16);
    prep_box.set_margin_bottom(16);
    let prep_status = gtk4::Label::new(Some(if page_count <= 1 {
        "Preparing archival image…"
    } else {
        "Preparing archival pages…"
    }));
    prep_status.set_xalign(0.0);
    prep_status.set_wrap(true);
    let prep_progress = gtk4::ProgressBar::new();
    prep_progress.set_show_text(page_count > 1);
    let prep_cancel = gtk4::Button::with_label("Cancel");
    prep_cancel.set_halign(gtk4::Align::End);
    prep_box.append(&prep_status);
    prep_box.append(&prep_progress);
    prep_box.append(&prep_cancel);
    prep_win.set_content(Some(&prep_box));

    {
        let uc = Rc::clone(&user_cancelled);
        let op_slot = Rc::clone(&active_op);
        let fin = Rc::clone(&finished);
        let ps_w = prep_status.downgrade();
        let pc_w = prep_cancel.downgrade();
        prep_win.connect_close_request(move |_| {
            if fin.get() {
                glib::Propagation::Proceed
            } else {
                uc.set(true);
                if let Some(b) = pc_w.upgrade() {
                    b.set_sensitive(false);
                    b.set_label("Cancelling…");
                }
                if let Some(l) = ps_w.upgrade() {
                    l.set_text("Cancelling…");
                }
                let active = op_slot.borrow().clone();
                if let Some(active) = active {
                    active.cancel();
                }
                glib::Propagation::Stop
            }
        });
    }
    {
        let uc = Rc::clone(&user_cancelled);
        let op_slot = Rc::clone(&active_op);
        let ps_w = prep_status.downgrade();
        prep_cancel.connect_clicked(move |btn| {
            uc.set(true);
            btn.set_sensitive(false);
            btn.set_label("Cancelling…");
            if let Some(l) = ps_w.upgrade() {
                l.set_text("Cancelling…");
            }
            let active = op_slot.borrow().clone();
            if let Some(active) = active {
                active.cancel();
            }
        });
    }

    let complete_once: Rc<dyn Fn(Result<gtk4::PrintOperationResult, String>)> = {
        let finished = Rc::clone(&finished);
        let uc = Rc::clone(&user_cancelled);
        let pulse = Rc::clone(&pulse_src);
        let prep = prep_win.clone();
        let active_op = Rc::clone(&active_op);
        let on_finished = Rc::clone(&on_finished);
        let job_name = pdf_basename.clone();
        let pdf_opt = export_pdf_path.clone();
        let win_ref = window.clone();
        let on_status = Rc::clone(&on_status);
        Rc::new(move |outcome| {
            *active_op.borrow_mut() = None;
            if let Some(src) = pulse.borrow_mut().take() {
                src.remove();
            }
            if finished.replace(true) {
                return;
            }
            prep.close();
            if uc.get() {
                on_status(if pdf_opt.is_some() {
                    "Save PDF cancelled.".to_string()
                } else {
                    "Print cancelled.".to_string()
                });
            } else {
                match outcome {
                    Ok(res) => report_print_result(res, &job_name, page_count, pdf_opt.as_deref(), &win_ref, &on_status),
                    Err(err) => on_status(err),
                }
            }
            on_finished();
        })
    };

    {
        let prep = prep_win.clone();
        let progress = prep_progress.downgrade();
        let pulse = Rc::clone(&pulse_src);
        let uc = Rc::clone(&user_cancelled);
        let fin = Rc::clone(&finished);
        op.connect_begin_print(move |_op, _ctx| {
            if uc.get() || fin.get() {
                return;
            }
            prep.present();
            if page_count <= 1 && pulse.borrow().is_none() {
                let pb_w = progress.clone();
                let fin_p = Rc::clone(&fin);
                let src = glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
                    if fin_p.get() {
                        return glib::ControlFlow::Break;
                    }
                    if let Some(pb) = pb_w.upgrade() {
                        pb.pulse();
                        glib::ControlFlow::Continue
                    } else {
                        glib::ControlFlow::Break
                    }
                });
                *pulse.borrow_mut() = Some(src);
            }
        });
    }

    let cached_pages: Rc<RefCell<HashMap<i32, (u32, u32, gtk4::cairo::ImageSurface)>>> =
        Rc::new(RefCell::new(HashMap::new()));
    let targets_rc = Rc::new(targets);

    let cache_draw = Rc::clone(&cached_pages);
    let targets_draw = Rc::clone(&targets_rc);
    let status_draw = Rc::clone(&on_status);
    let prep_status_draw = prep_status.downgrade();
    let prep_prog_draw = prep_progress.downgrade();
    let uc_draw = Rc::clone(&user_cancelled);
    op.connect_draw_page(move |op_ref, ctx, page_nr| {
        if uc_draw.get() {
            op_ref.cancel();
            return;
        }
        if let Some((img_w, img_h, ref surf)) = cache_draw.borrow().get(&page_nr) {
            paint_print_surface(ctx, surf, *img_w, *img_h);
            return;
        }
        let Ok(page_idx) = usize::try_from(page_nr) else {
            return;
        };
        let Some(target) = targets_draw.get(page_idx).cloned() else {
            return;
        };

        let file_name = target
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("photo")
            .to_string();
        op_ref.set_defer_drawing();
        let label = if page_count <= 1 {
            format!("Rendering archival print for '{file_name}'…")
        } else {
            format!("Rendering archival print ({}/{}) — {file_name}…", page_idx + 1, page_count)
        };
        if let Some(l) = prep_status_draw.upgrade() {
            l.set_text(&label);
        }
        if page_count > 1 {
            if let Some(pb) = prep_prog_draw.upgrade() {
                let frac = (page_idx as f64) / (page_count.max(1) as f64);
                pb.set_fraction(frac.clamp(0.0, 1.0));
                pb.set_text(Some(&format!("Page {} of {page_count}", page_idx + 1)));
            }
        }
        status_draw(label);

        let op_chk = op_ref.clone();
        let op_done = op_ref.clone();
        let ctx_done = ctx.clone();
        let cache_done = Rc::clone(&cache_draw);
        let status_done = Rc::clone(&status_draw);
        let uc_chk = Rc::clone(&uc_draw);
        let uc_done = Rc::clone(&uc_draw);

        crate::dialogs::spawn_cancellable_worker(
            move || !uc_chk.get() && op_chk.status() != gtk4::PrintStatus::FinishedAborted,
            move || render_archival_print_image(&target.path, &target.edits),
            move |res| {
                if uc_done.get() || op_done.status() == gtk4::PrintStatus::FinishedAborted {
                    return;
                }
                match res {
                    Ok(rendered) => {
                        let stride = rendered.width * 4;
                        let img_w = rendered.width as u32;
                        let img_h = rendered.height as u32;
                        match gtk4::cairo::ImageSurface::create_for_data(
                            rendered.cairo_rgb24,
                            gtk4::cairo::Format::Rgb24,
                            rendered.width,
                            rendered.height,
                            stride,
                        ) {
                            Ok(surf) => {
                                paint_print_surface(&ctx_done, &surf, img_w, img_h);
                                cache_done.borrow_mut().insert(page_nr, (img_w, img_h, surf));
                            }
                            Err(err) => {
                                status_done(format!("Failed allocating print image surface: {err}"));
                                op_done.cancel();
                            }
                        }
                        op_done.draw_page_finish();
                    }
                    Err(err) => {
                        status_done(err);
                        op_done.cancel();
                        op_done.draw_page_finish();
                    }
                }
            },
        );
    });

    let complete_done = Rc::clone(&complete_once);
    op.connect_done(move |_op, res| {
        complete_done(Ok(res));
    });

    let action = if export_pdf_path.is_some() {
        gtk4::PrintOperationAction::Export
    } else {
        gtk4::PrintOperationAction::PrintDialog
    };
    match op.run(action, Some(window)) {
        Ok(gtk4::PrintOperationResult::InProgress) => {}
        Ok(res) => complete_once(Ok(res)),
        Err(err) => complete_once(Err(format!("Print failed: {err}"))),
    }
}

fn render_archival_print_image(
    photo_path: &Path,
    edits: &EditSettings,
) -> Result<RenderedPrintImage, String> {
    let seq = PRINT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_tif = std::env::temp_dir().join(format!(
        "firstproof_print_{}_{}.tif",
        std::process::id(),
        seq
    ));
    let lens_coeffs = crate::io::resolve_lens_coefficients_for_export(photo_path, edits);
    let res = export_photo_file_advanced(
        photo_path,
        &tmp_tif,
        edits,
        lens_coeffs.as_ref(),
        100,
        Some(4800),
        ExportColorSpace::Srgb,
        ExportRenderingIntent::RelativeColorimetric,
        false,
        DemosaicQuality::Archival,
        RenderTier::ArchivalExport,
    );
    if let Err(err) = res {
        let _ = std::fs::remove_file(&tmp_tif);
        return Err(format!("Print render failed: {err}"));
    }
    let img_res = image::open(&tmp_tif)
        .map(|dyn_img| dyn_img.to_rgb8())
        .map_err(|e| format!("Failed reading rendered print TIFF: {e}"));
    let _ = std::fs::remove_file(&tmp_tif);
    let img = img_res?;
    let (w, h) = img.dimensions();
    let cairo_rgb24 = rgb8_to_cairo_rgb24(img.as_raw());
    Ok(RenderedPrintImage {
        width: w as i32,
        height: h as i32,
        cairo_rgb24,
    })
}

fn paint_print_surface(
    ctx: &gtk4::PrintContext,
    surface: &gtk4::cairo::ImageSurface,
    img_w: u32,
    img_h: u32,
) {
    let cr = ctx.cairo_context();
    let (x, y, draw_w, draw_h) = compute_print_fit_rect(ctx.width(), ctx.height(), img_w, img_h);
    let sx = draw_w / (img_w.max(1) as f64);
    let sy = draw_h / (img_h.max(1) as f64);
    let _ = cr.save();
    cr.translate(x, y);
    cr.scale(sx, sy);
    if cr.set_source_surface(surface, 0.0, 0.0).is_ok() {
        let _ = cr.paint();
    }
    let _ = cr.restore();
}

fn report_print_result(
    res: gtk4::PrintOperationResult,
    job_name: &str,
    page_count: i32,
    pdf_path: Option<&Path>,
    window: &adw::ApplicationWindow,
    on_status: &Rc<dyn Fn(String)>,
) {
    match res {
        gtk4::PrintOperationResult::Apply => {
            if let Some(dest) = pdf_path {
                let msg = format!("Saved PDF to '{}'.", dest.display());
                if let Some(app) = window.application() {
                    let notif = gio::Notification::new("PDF Saved");
                    notif.set_body(Some(&msg));
                    app.send_notification(Some("print-pdf-status"), &notif);
                }
                on_status(msg);
            } else if page_count <= 1 {
                on_status(format!("Sent '{job_name}' to print queue."));
            } else {
                on_status(format!("Sent {page_count} photos ('{job_name}') to print queue."));
            }
        }
        gtk4::PrintOperationResult::Cancel => {
            on_status("Print cancelled.".to_string());
        }
        _ => {
            on_status("Print dialog closed.".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_centered_aspect_fit_rect_and_cairo_rgb24_pixels() {
        let (x, y, w, h) = compute_print_fit_rect(600.0, 800.0, 3000, 2000);
        assert!((w - 600.0).abs() < 1e-6);
        assert!((h - 400.0).abs() < 1e-6);
        assert!((x - 0.0).abs() < 1e-6);
        assert!((y - 200.0).abs() < 1e-6);

        let (x2, y2, w2, h2) = compute_print_fit_rect(800.0, 600.0, 2000, 3000);
        assert!((h2 - 600.0).abs() < 1e-6);
        assert!((w2 - 400.0).abs() < 1e-6);
        assert!((x2 - 200.0).abs() < 1e-6);
        assert!((y2 - 0.0).abs() < 1e-6);

        let raw = rgb8_to_cairo_rgb24(&[0x12, 0x34, 0x56]);
        assert_eq!(raw.len(), 4);
        let decoded = u32::from_ne_bytes([raw[0], raw[1], raw[2], raw[3]]);
        assert_eq!(decoded & 0x00FF_FFFF, 0x0012_3456);
    }

    #[test]
    fn infers_print_orientation_from_dimensions_crop_and_rotation() {
        let edits = EditSettings::default();
        assert!(is_landscape_after_edits(6000, 4000, &edits));
        assert!(!is_landscape_after_edits(4000, 6000, &edits));

        let mut rotated = edits.clone();
        rotated.rotation = 90;
        assert!(!is_landscape_after_edits(6000, 4000, &rotated));

        let mut vertical_crop = edits;
        vertical_crop.crop_left = 0.25;
        vertical_crop.crop_right = 0.65;
        assert!(!is_landscape_after_edits(6000, 4000, &vertical_crop));
    }

    #[test]
    fn suggests_stem_based_pdf_basenames_and_extensions() {
        assert_eq!(suggest_print_pdf_basename(&[]), "firstproof_print");
        assert_eq!(
            suggest_print_pdf_basename(&[PathBuf::from("/photos/2026/DSC01234.ARW")]),
            "DSC01234"
        );
        assert_eq!(
            suggest_print_pdf_basename(&[
                PathBuf::from("/photos/2026/DSC01234.ARW"),
                PathBuf::from("/photos/2026/DSC01235.ARW"),
                PathBuf::from("/photos/2026/DSC01236.ARW"),
            ]),
            "DSC01234_3_photos"
        );

        let dir = Path::new("/tmp");
        let single_pdf = suggest_print_pdf_path(dir, &[PathBuf::from("/photos/My Shot.DNG")]);
        assert_eq!(single_pdf, PathBuf::from("/tmp/My Shot.pdf"));
        assert_eq!(
            gio::File::for_path(&single_pdf).uri(),
            "file:///tmp/My%20Shot.pdf"
        );

        let multi_pdf = suggest_print_pdf_path(
            dir,
            &[
                PathBuf::from("/photos/DSC01234.ARW"),
                PathBuf::from("/photos/DSC01235.ARW"),
            ],
        );
        assert_eq!(multi_pdf, PathBuf::from("/tmp/DSC01234_2_photos.pdf"));

        assert_eq!(
            ensure_pdf_extension(PathBuf::from("/tmp/out.pdf")),
            PathBuf::from("/tmp/out.pdf")
        );
        assert_eq!(
            ensure_pdf_extension(PathBuf::from("/tmp/OUT.PDF")),
            PathBuf::from("/tmp/OUT.PDF")
        );
        assert_eq!(
            ensure_pdf_extension(PathBuf::from("/tmp/DSC01234")),
            PathBuf::from("/tmp/DSC01234.pdf")
        );
        assert_eq!(
            ensure_pdf_extension(PathBuf::from("/tmp/2026.05.shoot")),
            PathBuf::from("/tmp/2026.05.shoot.pdf")
        );
    }
}
