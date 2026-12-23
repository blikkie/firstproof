use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_engine::{compute_ev_histogram_from_f16_buffer, EvHistogramRecord};
use gtk4::prelude::*;

use crate::state::DarkroomAppState;

/// Live Sensitometric EV Zone Histogram & Sensor Clipping HUD (`-8.0 EV` .. `+4.0 EV`).
pub struct EvHistogramWidget {
    header_label: gtk4::Label,
    toggle_btn: gtk4::Button,
    body_box: gtk4::Box,
    shadow_badge: gtk4::ToggleButton,
    rolloff_badge: gtk4::Label,
    clip_badge: gtk4::ToggleButton,
    canvas: gtk4::DrawingArea,
    latest: Rc<RefCell<Option<EvHistogramRecord>>>,
    syncing_badges: Rc<Cell<bool>>,
    visible: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
}

impl EvHistogramWidget {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        on_toggle_clipping: Rc<dyn Fn(bool)>,
    ) -> Rc<Self> {
        let card = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        card.add_css_class("instrument-surface");

        // Header row: title / hover Zone readout + collapse button
        let header_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let header_label = gtk4::Label::new(Some("HISTOGRAM (EV)"));
        header_label.set_xalign(0.0);
        header_label.set_hexpand(true);
        header_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        header_label.add_css_class("inspector-section-title");

        let toggle_btn = gtk4::Button::from_icon_name("pan-up-symbolic");
        toggle_btn.add_css_class("flat");
        toggle_btn.set_tooltip_text(Some("Hide Histogram (H)"));
        header_row.append(&header_label);
        header_row.append(&toggle_btn);
        card.append(&header_row);

        let body_box = gtk4::Box::new(gtk4::Orientation::Vertical, 5);

        // Telemetry clipping pills (Shadow & Clip toggle viewport clipping overlay)
        let badge_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let shadow_badge = make_toggle_badge(
            "Shadow 0.0%",
            "Toggle Highlight & Shadow Clipping Overlay (J)",
        );
        let rolloff_badge = make_badge("Roll-off 0.0%");
        let clip_badge = make_toggle_badge(
            "Clip 0.0%",
            "Toggle Highlight & Shadow Clipping Overlay (J)",
        );
        badge_row.append(&shadow_badge);
        badge_row.append(&rolloff_badge);
        badge_row.append(&clip_badge);
        body_box.append(&badge_row);

        // Plot canvas
        let canvas = gtk4::DrawingArea::new();
        canvas.set_content_height(76);
        canvas.set_hexpand(true);
        body_box.append(&canvas);

        // EV scale footer labels
        let scale_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        for (text, expand) in [("-8", true), ("-4", true), ("0 EV", true), ("+4", false)] {
            let lbl = gtk4::Label::new(Some(text));
            lbl.add_css_class("slider-readout");
            lbl.set_xalign(if text == "+4" { 1.0 } else { 0.0 });
            lbl.set_hexpand(expand);
            scale_row.append(&lbl);
        }
        body_box.append(&scale_row);

        // Ansel Adams Zone caption footer
        let zone_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        for (text, align, expand) in [
            ("Zone 0 (Dmax)", 0.0, true),
            ("Zone V (Grey)", 0.5, true),
            ("Zone VIII+ (White)", 1.0, false),
        ] {
            let lbl = gtk4::Label::new(Some(text));
            lbl.add_css_class("slider-readout");
            lbl.set_xalign(align);
            lbl.set_hexpand(expand);
            zone_row.append(&lbl);
        }
        body_box.append(&zone_row);
        card.append(&body_box);
        container.append(&card);

        let latest: Rc<RefCell<Option<EvHistogramRecord>>> = Rc::new(RefCell::new(None));
        let hover_frac: Rc<Cell<Option<f64>>> = Rc::new(Cell::new(None));
        let syncing_badges = Rc::new(Cell::new(false));
        let visible = Rc::new(Cell::new(true));

        let latest_draw = Rc::clone(&latest);
        let hf_draw = Rc::clone(&hover_frac);
        canvas.set_draw_func(move |_area, cr, width, height| {
            draw_histogram(
                cr,
                width as f64,
                height as f64,
                latest_draw.borrow().as_ref(),
                hf_draw.get(),
            );
        });

        let motion = gtk4::EventControllerMotion::new();
        let hl_move = header_label.downgrade();
        let canvas_w = canvas.downgrade();
        let hf_move = Rc::clone(&hover_frac);
        motion.connect_motion(move |_ctrl, x, _y| {
            let Some(lbl) = hl_move.upgrade() else {
                return;
            };
            let Some(c) = canvas_w.upgrade() else {
                return;
            };
            let w = c.width().max(1) as f64;
            let frac = (x / w).clamp(0.0, 1.0);
            hf_move.set(Some(frac));
            let (zone, ev, desc) = ev_zone_readout(frac);
            lbl.set_text(&format!("{zone} · {ev} · {desc}"));
            c.queue_draw();
        });
        let hl_leave = header_label.downgrade();
        let canvas_lv = canvas.downgrade();
        let hf_leave = Rc::clone(&hover_frac);
        motion.connect_leave(move |_| {
            hf_leave.set(None);
            if let Some(lbl) = hl_leave.upgrade() {
                lbl.set_text("HISTOGRAM (EV)");
            }
            if let Some(c) = canvas_lv.upgrade() {
                c.queue_draw();
            }
        });
        canvas.add_controller(motion);

        for badge in [&shadow_badge, &clip_badge] {
            let sy = Rc::clone(&syncing_badges);
            let cb = Rc::clone(&on_toggle_clipping);
            badge.connect_toggled(move |b| {
                if sy.get() {
                    return;
                }
                cb(b.is_active());
            });
        }

        let widget = Rc::new(Self {
            header_label,
            toggle_btn: toggle_btn.clone(),
            body_box,
            shadow_badge,
            rolloff_badge,
            clip_badge,
            canvas,
            latest,
            syncing_badges,
            visible,
            state,
        });

        let weak = Rc::downgrade(&widget);
        toggle_btn.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.toggle_visible();
            }
        });

        widget.refresh();
        widget
    }

    pub fn toggle_visible(&self) {
        let next = !self.visible.get();
        self.visible.set(next);
        self.body_box.set_visible(next);
        self.toggle_btn.set_icon_name(if next {
            "pan-up-symbolic"
        } else {
            "pan-down-symbolic"
        });
        self.toggle_btn.set_tooltip_text(Some(if next {
            "Hide Histogram (H)"
        } else {
            "Show Histogram (H)"
        }));
        if !next {
            self.header_label.set_text("HISTOGRAM (EV)");
        } else {
            self.refresh();
        }
    }

    /// Recomputes the EV histogram from the precomputed `<256px` Linear Rec.2020 proxy buffer.
    pub fn refresh(&self) {
        if !self.visible.get() {
            return;
        }
        let (record_opt, clipping_active) = {
            let st = self.state.borrow();
            let rec = st.active_photo.as_ref().and_then(|photo| {
                let (pw, ph, ref bytes) = photo.histogram_f16;
                if st.session.is_showing_original {
                    compute_ev_histogram_from_f16_buffer(
                        pw, ph, bytes, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false,
                        false, false, 0.0, 0.0, 0.0,
                    )
                } else {
                    let e = &st.session.edits;
                    let (vk1, vk2, vk3) = photo
                        .lens_coefficients
                        .as_ref()
                        .filter(|c| c.has_vignetting && c.vignetting.len() >= 3)
                        .map(|c| (c.vignetting[0], c.vignetting[1], c.vignetting[2]))
                        .unwrap_or((0.0, 0.0, 0.0));
                    compute_ev_histogram_from_f16_buffer(
                        pw,
                        ph,
                        bytes,
                        e.exposure,
                        e.contrast,
                        e.highlights,
                        e.shadows,
                        e.whites,
                        e.blacks,
                        e.crop_left,
                        e.crop_top,
                        e.crop_right,
                        e.crop_bottom,
                        e.lens_correction_enabled,
                        e.tca_correction_enabled,
                        e.vignetting_correction_enabled,
                        vk1,
                        vk2,
                        vk3,
                    )
                }
            });
            (rec, st.clipping_overlay_active)
        };

        self.syncing_badges.set(true);
        self.shadow_badge.set_active(clipping_active);
        self.clip_badge.set_active(clipping_active);
        self.syncing_badges.set(false);

        if let Some(ref rec) = record_opt {
            update_toggle_badge(&self.shadow_badge, "Shadow", rec.shadow_clip_percent);
            update_badge(&self.rolloff_badge, "Roll-off", rec.display_rolloff_percent, false);
            update_toggle_badge(&self.clip_badge, "Clip", rec.sensor_clip_percent);
        } else {
            update_toggle_badge(&self.shadow_badge, "Shadow", 0.0);
            update_badge(&self.rolloff_badge, "Roll-off", 0.0, false);
            update_toggle_badge(&self.clip_badge, "Clip", 0.0);
        }

        *self.latest.borrow_mut() = record_opt;
        self.canvas.queue_draw();
    }
}

fn make_toggle_badge(label: &str, tooltip: &str) -> gtk4::ToggleButton {
    let btn = gtk4::ToggleButton::with_label(label);
    btn.add_css_class("hist-badge");
    btn.set_hexpand(true);
    btn.set_tooltip_text(Some(tooltip));
    btn
}

fn update_toggle_badge(btn: &gtk4::ToggleButton, name: &str, pct: f32) {
    btn.set_label(&format!("{name} {pct:.1}%"));
    if pct > 0.05 {
        btn.add_css_class("hist-badge-warn");
    } else {
        btn.remove_css_class("hist-badge-warn");
    }
}

fn make_badge(label: &str) -> gtk4::Label {
    let lbl = gtk4::Label::new(Some(label));
    lbl.add_css_class("hist-badge");
    lbl.set_hexpand(true);
    lbl
}

fn update_badge(lbl: &gtk4::Label, name: &str, pct: f32, warn_when_nonzero: bool) {
    lbl.set_text(&format!("{name} {pct:.1}%"));
    if warn_when_nonzero && pct >= 0.5 {
        lbl.add_css_class("hist-badge-warn");
    } else {
        lbl.remove_css_class("hist-badge-warn");
    }
}

/// Maps normalized horizontal fraction `[0.0, 1.0]` across `-8.0 EV`..`+4.0 EV` into an Ansel Adams Zone readout.
pub fn ev_zone_readout(frac: f64) -> (&'static str, String, &'static str) {
    let ev = -8.0 + frac.clamp(0.0, 1.0) * 12.0;
    let ev_str = if ev >= 0.0 {
        format!("+{ev:.1} EV")
    } else {
        format!("{ev:.1} EV")
    };
    let (zone, desc) = if ev < -4.5 {
        ("Zone 0", "Shadow Floor")
    } else if ev < -3.5 {
        ("Zone I", "Near Black")
    } else if ev < -2.5 {
        ("Zone II", "Deep Shadow")
    } else if ev < -1.5 {
        ("Zone III", "Textured Shadow")
    } else if ev < -0.5 {
        ("Zone IV", "Open Shadow")
    } else if ev < 0.5 {
        ("Zone V", "18% Middle Grey")
    } else if ev < 1.5 {
        ("Zone VI", "Average Skin")
    } else if ev < 2.5 {
        ("Zone VII", "Textured Highlight")
    } else if ev < 3.5 {
        ("Zone VIII", "AgX Shoulder")
    } else {
        ("Zone IX+", "Specular Peak")
    };
    (zone, ev_str, desc)
}

fn draw_histogram(
    cr: &gtk4::cairo::Context,
    w: f64,
    h: f64,
    record: Option<&EvHistogramRecord>,
    hover_frac: Option<f64>,
) {
    cr.set_source_rgb(0.07, 0.07, 0.07);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    // Subtle vertical EV markers at -6, -4, -2, 0, +2 EV
    cr.set_line_width(1.0);
    for ev in [-6.0, -4.0, -2.0, 0.0, 2.0] {
        let x = ((ev + 8.0) / 12.0) * w;
        if ev == 0.0 {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
        }
        cr.move_to(x, 0.0);
        cr.line_to(x, h);
        let _ = cr.stroke();
    }

    let Some(rec) = record else {
        return;
    };

    draw_channel_area(cr, w, h, &rec.bins_r, (0.90, 0.25, 0.25, 0.28), false);
    draw_channel_area(cr, w, h, &rec.bins_g, (0.25, 0.82, 0.36, 0.24), false);
    draw_channel_area(cr, w, h, &rec.bins_b, (0.28, 0.54, 0.94, 0.28), false);
    draw_channel_area(cr, w, h, &rec.bins_luminance, (0.86, 0.86, 0.86, 0.30), true);

    if let Some(frac) = hover_frac {
        let x = frac.clamp(0.0, 1.0) * w;
        cr.set_line_width(1.0);
        cr.set_dash(&[3.0, 3.0], 0.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.65);
        cr.move_to(x, 0.0);
        cr.line_to(x, h);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
    }
}

fn draw_channel_area(
    cr: &gtk4::cairo::Context,
    w: f64,
    h: f64,
    bins: &[f32],
    rgba: (f64, f64, f64, f64),
    stroke_top: bool,
) {
    if bins.is_empty() {
        return;
    }
    let last_idx = (bins.len() - 1).max(1) as f64;
    let pad_top = 4.0;
    let usable_h = (h - pad_top).max(1.0);

    cr.move_to(0.0, h);
    for (i, &val) in bins.iter().enumerate() {
        let x = (i as f64 / last_idx) * w;
        let y = h - (val.clamp(0.0, 1.0) as f64) * usable_h;
        cr.line_to(x, y);
    }
    cr.line_to(w, h);
    cr.close_path();
    cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
    let _ = cr.fill();

    if stroke_top {
        cr.move_to(0.0, h - (bins[0].clamp(0.0, 1.0) as f64) * usable_h);
        for (i, &val) in bins.iter().enumerate().skip(1) {
            let x = (i as f64 / last_idx) * w;
            let y = h - (val.clamp(0.0, 1.0) as f64) * usable_h;
            cr.line_to(x, y);
        }
        cr.set_line_width(1.1);
        cr.set_source_rgba(0.90, 0.90, 0.90, 0.72);
        let _ = cr.stroke();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ev_zone_readout_maps_extremes_and_middle_grey() {
        let (z_low, ev_low, _) = ev_zone_readout(0.0);
        assert_eq!(z_low, "Zone 0");
        assert_eq!(ev_low, "-8.0 EV");

        let (z_mid, ev_mid, desc_mid) = ev_zone_readout(8.0 / 12.0);
        assert_eq!(z_mid, "Zone V");
        assert_eq!(ev_mid, "+0.0 EV");
        assert_eq!(desc_mid, "18% Middle Grey");

        let (z_hi, ev_hi, _) = ev_zone_readout(1.0);
        assert_eq!(z_hi, "Zone IX+");
        assert_eq!(ev_hi, "+4.0 EV");
    }

    /// Shared half-float encoder from `firstproof-engine` for synthetic linear Rec.2020 buffers.
    fn make_f16_buf(width: u32, height: u32, mut pixel_rgb: impl FnMut(u32, u32) -> [f32; 3]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity((width * height * 8) as usize);
        for y in 0..height {
            for x in 0..width {
                let [r, g, b] = pixel_rgb(x, y);
                for c in [r, g, b, 1.0] {
                    bytes.extend_from_slice(&firstproof_engine::f32_to_f16(c).to_le_bytes());
                }
            }
        }
        bytes
    }

    fn peak_bin(bins: &[f32]) -> usize {
        bins.iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    #[test]
    fn middle_grey_centers_in_zone_v() {
        let buf = make_f16_buf(16, 16, |_, _| [0.18, 0.18, 0.18]);
        let hist = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .expect("histogram computed");
        let peak = peak_bin(&hist.bins_luminance);
        // 0.0 EV sits at bin 80 out of 120 (-8.0 .. +4.0 EV, 10 bins/EV).
        assert!((peak as i32 - 80).abs() <= 1, "expected peak near bin 80, got {peak}");
        assert!(hist.shadow_clip_percent < 0.01);
        assert!(hist.sensor_clip_percent < 0.01);
    }

    #[test]
    fn exposure_compensation_shifts_ev_peak_by_integer_stops() {
        let buf = make_f16_buf(16, 16, |_, _| [0.18, 0.18, 0.18]);
        let base = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        let plus1 = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        let minus1 = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        let b0 = peak_bin(&base.bins_luminance) as i32;
        assert!((peak_bin(&plus1.bins_luminance) as i32 - (b0 + 10)).abs() <= 1);
        assert!((peak_bin(&minus1.bins_luminance) as i32 - (b0 - 10)).abs() <= 1);
    }

    #[test]
    fn tone_recovery_contrast_alters_histogram_distribution() {
        let buf = make_f16_buf(16, 16, |x, _| {
            let v = if x < 8 { 0.06 } else { 0.45 };
            [v, v, v]
        });
        let neutral = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        let contrasted = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        assert_ne!(neutral.bins_luminance, contrasted.bins_luminance);
    }

    #[test]
    fn crop_window_isolates_histogram_sampling() {
        // Left half crushed black, right half saturated white.
        let buf = make_f16_buf(16, 16, |x, _| {
            if x < 8 { [0.0, 0.0, 0.0] } else { [1.5, 1.5, 1.5] }
        });
        let left_only = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.45, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        assert!(left_only.shadow_clip_percent > 99.0);
        assert!(left_only.sensor_clip_percent < 0.01);

        let right_only = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.55, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        assert!(right_only.sensor_clip_percent > 99.0);
        assert!(right_only.shadow_clip_percent < 0.01);
    }

    #[test]
    fn shadow_and_highlight_clipping_telemetry_disentanglement() {
        // 25% shadow clip, 25% middle grey, 25% display roll-off (0.85, unclipped), 25% sensor clip.
        let buf = make_f16_buf(16, 16, |x, _| {
            if x < 4 {
                [0.0, 0.0, 0.0]
            } else if x < 8 {
                [0.18, 0.18, 0.18]
            } else if x < 12 {
                [0.85, 0.85, 0.85]
            } else {
                [1.2, 1.2, 1.2]
            }
        });
        let hist = compute_ev_histogram_from_f16_buffer(
            16, 16, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .unwrap();
        assert!((hist.shadow_clip_percent - 25.0).abs() < 1.0);
        assert!((hist.display_rolloff_percent - 50.0).abs() < 1.0);
        assert!((hist.sensor_clip_percent - 25.0).abs() < 1.0);
    }

    #[test]
    fn vignetting_correction_lifts_peripheral_shadow_floor() {
        let buf = make_f16_buf(32, 32, |_, _| [0.10, 0.10, 0.10]);
        let off = compute_ev_histogram_from_f16_buffer(
            32, 32, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            -0.5, 0.0, 0.0,
        )
        .unwrap();
        let on = compute_ev_histogram_from_f16_buffer(
            32, 32, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, true,
            -0.5, 0.0, 0.0,
        )
        .unwrap();
        assert_ne!(off.bins_luminance, on.bins_luminance);
    }
}
