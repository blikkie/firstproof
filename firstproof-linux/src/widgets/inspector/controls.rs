use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{AppEffect, CanvasPoint};
use firstproof_engine::auto::{
    calculate_white_balance_from_sample, compute_auto_adjustments_from_f16_buffer,
    compute_auto_white_balance_from_f16_buffer, AutoAdjustments,
};
use firstproof_engine::{
    f16_to_f32, slider_spec, srgb_gamma_to_linear, AdjustmentId, SliderSpec, WhiteBalancePreset,
};
use gtk4::{gdk, glib};
use gtk4::prelude::*;

use super::InspectorCallbacks;
use crate::io::{LoadedPhoto, PhotoPixels};
use crate::state::DarkroomAppState;

pub struct SliderRow {
    pub id: AdjustmentId,
    pub scale: gtk4::Scale,
    pub readout: gtk4::Label,
}

/// Computes conservative exposure/contrast/highlight/shadow adjustments from the Linear Rec.2020
/// `<= 256px` histogram proxy buffer without blocking on disk I/O.
pub fn compute_auto_tone_for_photo(photo: &LoadedPhoto) -> AutoAdjustments {
    let (w, h, ref bytes) = photo.histogram_f16;
    compute_auto_adjustments_from_f16_buffer(w, h, bytes)
}

/// Computes Gray-World Auto White Balance from `histogram_f16` and maps relative shifts cleanly
/// back into the photo's Kelvin / Tint camera domain (preventing double WB shift on RAWs).
pub fn compute_auto_wb_for_photo(photo: &LoadedPhoto) -> (f32, f32) {
    let (w, h, ref bytes) = photo.histogram_f16;
    let wb = compute_auto_white_balance_from_f16_buffer(w, h, bytes);
    let temp_spec = slider_spec(AdjustmentId::Temperature);
    let tint_spec = slider_spec(AdjustmentId::Tint);
    let temp = (photo.as_shot_temperature * (wb.temperature / 5500.0))
        .clamp(temp_spec.min as f32, temp_spec.max as f32);
    let tint = (photo.as_shot_tint + wb.tint).clamp(tint_spec.min as f32, tint_spec.max as f32);
    (temp, tint)
}

pub const WB_PRESETS: [WhiteBalancePreset; 10] = [
    WhiteBalancePreset::AsShot,
    WhiteBalancePreset::Auto,
    WhiteBalancePreset::Daylight,
    WhiteBalancePreset::Cloudy,
    WhiteBalancePreset::Shade,
    WhiteBalancePreset::Tungsten,
    WhiteBalancePreset::Fluorescent,
    WhiteBalancePreset::SodiumVapor,
    WhiteBalancePreset::Flash,
    WhiteBalancePreset::Custom,
];

/// Samples a 3x3 pixel patch at normalized UV `[0.0, 1.0]` from `photo.pixels` and computes
/// calibrated Kelvin temperature and tint (mapping relative to camera As-Shot on pre-balanced RAWs).
pub fn sample_photo_wb_at_uv(photo: &LoadedPhoto, uv: CanvasPoint) -> Option<(f32, f32)> {
    let w = photo.width as isize;
    let h = photo.height as isize;
    if w <= 0 || h <= 0 {
        return None;
    }
    let cx = (uv.x.clamp(0.0, 1.0) * (w - 1) as f64).round() as isize;
    let cy = (uv.y.clamp(0.0, 1.0) * (h - 1) as f64).round() as isize;

    let mut sum_r = 0.0f32;
    let mut sum_g = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut count = 0.0f32;

    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = (cx + dx).clamp(0, w - 1) as usize;
            let y = (cy + dy).clamp(0, h - 1) as usize;
            let idx = y * photo.width as usize + x;
            match &*photo.pixels {
                PhotoPixels::RawF16(buf) => {
                    let off = idx * 4;
                    if off + 2 < buf.len() {
                        sum_r += f16_to_f32(buf[off]);
                        sum_g += f16_to_f32(buf[off + 1]);
                        sum_b += f16_to_f32(buf[off + 2]);
                        count += 1.0;
                    }
                }
                PhotoPixels::RasterRgba8(buf) => {
                    let off = idx * 4;
                    if off + 2 < buf.len() {
                        sum_r += srgb_gamma_to_linear(buf[off] as f32 / 255.0);
                        sum_g += srgb_gamma_to_linear(buf[off + 1] as f32 / 255.0);
                        sum_b += srgb_gamma_to_linear(buf[off + 2] as f32 / 255.0);
                        count += 1.0;
                    }
                }
            }
        }
    }
    if count <= 0.0 {
        return None;
    }
    let wb = calculate_white_balance_from_sample(sum_r / count, sum_g / count, sum_b / count);
    let temp_spec = slider_spec(AdjustmentId::Temperature);
    let tint_spec = slider_spec(AdjustmentId::Tint);
    let (temp, tint) = if photo.is_linear_raw {
        (
            photo.as_shot_temperature * (wb.temperature / 5500.0),
            photo.as_shot_tint + wb.tint,
        )
    } else {
        (wb.temperature, wb.tint)
    };
    Some((
        temp.clamp(temp_spec.min as f32, temp_spec.max as f32),
        tint.clamp(tint_spec.min as f32, tint_spec.max as f32),
    ))
}

pub(super) fn is_split_toning_id(id: AdjustmentId) -> bool {
    matches!(
        id,
        AdjustmentId::SplitToningShadowHue
            | AdjustmentId::SplitToningShadowSat
            | AdjustmentId::SplitToningHighlightHue
            | AdjustmentId::SplitToningHighlightSat
            | AdjustmentId::SplitToningBalance
    )
}

pub(super) fn is_wb_id(id: AdjustmentId) -> bool {
    matches!(id, AdjustmentId::Temperature | AdjustmentId::Tint)
}

pub(super) fn build_switch_row(parent: &gtk4::Box, label: &str) -> gtk4::Switch {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let lbl = gtk4::Label::new(Some(label));
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);
    lbl.add_css_class("slider-name");
    let sw = gtk4::Switch::new();
    sw.set_valign(gtk4::Align::Center);
    row.append(&lbl);
    row.append(&sw);
    parent.append(&row);
    sw
}

pub fn append_section_heading(parent: &gtk4::Box, heading: &str) {
    let title = gtk4::Label::new(Some(heading));
    title.set_xalign(0.0);
    title.add_css_class("inspector-section-title");
    parent.append(&title);
}

pub(super) fn build_section_header_with_reset(
    heading: &str,
    tooltip: &str,
) -> (gtk4::Box, gtk4::Button) {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let title = gtk4::Label::new(Some(heading));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.add_css_class("inspector-section-title");
    let reset_btn = gtk4::Button::with_label("Reset");
    reset_btn.add_css_class("flat");
    reset_btn.set_tooltip_text(Some(tooltip));
    row.append(&title);
    row.append(&reset_btn);
    (row, reset_btn)
}

pub(super) fn build_wb_header() -> (gtk4::Box, gtk4::ToggleButton, gtk4::DropDown) {
    let col = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let title = gtk4::Label::new(Some("WHITE BALANCE"));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.add_css_class("inspector-section-title");

    let eyedropper = gtk4::ToggleButton::new();
    eyedropper.set_icon_name("color-select-symbolic");
    eyedropper.add_css_class("flat");
    eyedropper.set_tooltip_text(Some("Sample neutral gray from canvas (Esc to cancel)"));

    row.append(&title);
    row.append(&eyedropper);
    col.append(&row);

    let labels: Vec<&str> = WB_PRESETS.iter().map(|p| p.display_name()).collect();
    let dropdown = gtk4::DropDown::from_strings(&labels);
    dropdown.set_tooltip_text(Some("White Balance Preset"));
    col.append(&dropdown);

    (col, eyedropper, dropdown)
}

pub(super) fn build_tone_header() -> (gtk4::Box, gtk4::Button) {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let title = gtk4::Label::new(Some("TONE & EXPOSURE"));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.add_css_class("inspector-section-title");
    let auto_btn = gtk4::Button::with_label("Auto");
    auto_btn.set_tooltip_text(Some(
        "Automatically calculate conservative exposure and contrast (Ctrl+U)",
    ));
    row.append(&title);
    row.append(&auto_btn);
    (row, auto_btn)
}

/// Wires reliable scrub begin/commit handling onto a `gtk4::Scale`.
///
/// `GtkScale` owns an internal `GtkGestureDrag` that claims pointer sequences on press, which
/// denies external `GtkGestureClick` controllers before release. `EventControllerLegacy` in
/// `Capture` phase observes raw press/release without claiming or being denied, and a 220ms
/// debounced fallback commits keyboard/scroll-wheel changes cleanly.
pub fn wire_scale_scrub_commit(
    scale: &gtk4::Scale,
    id: AdjustmentId,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_commit: Rc<dyn Fn(Vec<AppEffect>)>,
) -> (
    Rc<Cell<bool>>,
    Rc<RefCell<Option<glib::SourceId>>>,
    Rc<Cell<bool>>,
    Rc<Cell<f64>>,
) {
    let pointer_down = Rc::new(Cell::new(false));
    let shift_down = Rc::new(Cell::new(false));
    let last_norm = Rc::new(Cell::new(scale.value()));
    let pending_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));

    let legacy = gtk4::EventControllerLegacy::new();
    legacy.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let st_ev = Rc::clone(state);
    let pd_ev = Rc::clone(&pointer_down);
    let sd_ev = Rc::clone(&shift_down);
    let ln_ev = Rc::clone(&last_norm);
    let scale_ev = scale.downgrade();
    let pt_ev = Rc::clone(&pending_timer);
    let commit_ev = Rc::clone(&on_commit);
    legacy.connect_event(move |_ctrl, event| {
        sd_ev.set(event.modifier_state().contains(gdk::ModifierType::SHIFT_MASK));
        match event.event_type() {
            gdk::EventType::ButtonPress | gdk::EventType::TouchBegin => {
                pd_ev.set(true);
                if let Some(s) = scale_ev.upgrade() {
                    ln_ev.set(s.value());
                }
                if let Some(src) = pt_ev.borrow_mut().take() {
                    src.remove();
                }
                let mut st = st_ev.borrow_mut();
                st.ignore_scrub_until_release = false;
                st.session.begin_scrub(id);
            }
            gdk::EventType::ButtonRelease
            | gdk::EventType::TouchEnd
            | gdk::EventType::TouchCancel => {
                pd_ev.set(false);
                if let Some(src) = pt_ev.borrow_mut().take() {
                    src.remove();
                }
                let st_idle = Rc::clone(&st_ev);
                let pd_idle = Rc::clone(&pd_ev);
                let commit_idle = Rc::clone(&commit_ev);
                glib::idle_add_local_once(move || {
                    if pd_idle.get() {
                        return;
                    }
                    let effects = {
                        let mut st = st_idle.borrow_mut();
                        if st.ignore_scrub_until_release {
                            st.ignore_scrub_until_release = false;
                            return;
                        }
                        st.session.commit_scrub()
                    };
                    if !effects.is_empty() {
                        commit_idle(effects);
                    }
                });
            }
            _ => {}
        }
        glib::Propagation::Proceed
    });
    scale.add_controller(legacy);
    (pointer_down, pending_timer, shift_down, last_norm)
}

pub fn schedule_scale_keyboard_commit(
    pointer_down: &Rc<Cell<bool>>,
    pending_timer: &Rc<RefCell<Option<glib::SourceId>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_commit: &Rc<dyn Fn(Vec<AppEffect>)>,
) {
    if pointer_down.get() {
        return;
    }
    if let Some(src) = pending_timer.borrow_mut().take() {
        src.remove();
    }
    let st_t = Rc::clone(state);
    let pd_t = Rc::clone(pointer_down);
    let pt_t = Rc::clone(pending_timer);
    let commit_t = Rc::clone(on_commit);
    let src = glib::timeout_add_local_once(std::time::Duration::from_millis(220), move || {
        pt_t.borrow_mut().take();
        if pd_t.get() {
            return;
        }
        let effects = st_t.borrow_mut().session.commit_scrub();
        if !effects.is_empty() {
            commit_t(effects);
        }
    });
    *pending_timer.borrow_mut() = Some(src);
}

pub fn build_slider_row(
    container: &gtk4::Box,
    spec: &SliderSpec,
    is_syncing: &Rc<Cell<bool>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    callbacks: &InspectorCallbacks,
) -> SliderRow {
    let id = spec.id;
    let default_norm = spec.value_to_normalized(spec.default);

    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let name_lbl = gtk4::Label::new(Some(&spec.name));
    name_lbl.set_xalign(0.0);
    name_lbl.set_hexpand(true);
    name_lbl.add_css_class("slider-name");
    name_lbl.set_tooltip_text(Some("Double-click name to reset"));

    let readout = gtk4::Label::new(Some(&spec.format_value(spec.default)));
    readout.set_xalign(1.0);
    readout.add_css_class("slider-readout");
    header.append(&name_lbl);
    header.append(&readout);

    let adj = gtk4::Adjustment::new(default_norm, 0.0, 1.0, 0.005, 0.05, 0.0);
    let scale = gtk4::Scale::new(gtk4::Orientation::Horizontal, Some(&adj));
    scale.set_draw_value(false);
    scale.set_hexpand(true);

    let cb_effects = callbacks.on_effects.clone();
    let cb_hist = callbacks.on_history_ui.clone();
    let on_commit: Rc<dyn Fn(Vec<AppEffect>)> = Rc::new(move |effects| {
        cb_effects(effects);
        cb_hist();
    });
    let (pointer_down, pending_timer, shift_down, last_norm) =
        wire_scale_scrub_commit(&scale, id, state, Rc::clone(&on_commit));

    let label_reset = gtk4::GestureClick::new();
    let st_lreset = Rc::clone(state);
    let scale_lreset = scale.downgrade();
    let readout_lreset = readout.downgrade();
    let syncing_lreset = Rc::clone(is_syncing);
    let cb_lredraw = callbacks.on_redraw.clone();
    let cb_leffects = callbacks.on_effects.clone();
    let cb_lhist = callbacks.on_history_ui.clone();
    label_reset.connect_pressed(move |_g, n_press, _x, _y| {
        if n_press != 2 {
            return;
        }
        let (effects, norm, text) = {
            let mut st = st_lreset.borrow_mut();
            let eff = st.session.reset_slider(id);
            (eff, st.session.slider_norm(id), st.session.slider_readout(id))
        };
        syncing_lreset.set(true);
        if let Some(s) = scale_lreset.upgrade() {
            s.set_value(norm);
        }
        syncing_lreset.set(false);
        if let Some(lbl) = readout_lreset.upgrade() {
            lbl.set_text(&text);
        }
        cb_lredraw();
        if !effects.is_empty() {
            cb_leffects(effects);
            cb_lhist();
        }
    });
    name_lbl.add_controller(label_reset);

    let st_chg = Rc::clone(state);
    let syncing_chg = Rc::clone(is_syncing);
    let readout_chg = readout.downgrade();
    let cb_redraw = callbacks.on_redraw.clone();
    scale.connect_value_changed(move |s| {
        if syncing_chg.get() {
            return;
        }
        let revert_norm = {
            let st = st_chg.borrow();
            st.ignore_scrub_until_release
                .then(|| st.session.slider_norm(id))
        };
        if let Some(norm) = revert_norm {
            syncing_chg.set(true);
            s.set_value(norm);
            syncing_chg.set(false);
            return;
        }
        let norm = s.value();
        let effective_norm = if pointer_down.get() && shift_down.get() {
            let prev = last_norm.get();
            (prev + (norm - prev) * 0.2).clamp(0.0, 1.0)
        } else if !shift_down.get() && (norm - default_norm).abs() < 0.015 {
            default_norm
        } else {
            norm
        };
        if (effective_norm - norm).abs() > 1e-6 {
            syncing_chg.set(true);
            s.set_value(effective_norm);
            syncing_chg.set(false);
        }
        last_norm.set(effective_norm);
        let result = st_chg.borrow_mut().session.update_scrub_norm(id, effective_norm);
        if let Some(lbl) = readout_chg.upgrade() {
            lbl.set_text(&result.formatted);
        }
        cb_redraw();
        schedule_scale_keyboard_commit(&pointer_down, &pending_timer, &st_chg, &on_commit);
    });

    let row_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    row_box.append(&header);
    row_box.append(&scale);
    container.append(&row_box);

    let _ = slider_spec(id);
    SliderRow { id, scale, readout }
}

pub(super) fn wire_geometry_actions(
    rot_ccw: &gtk4::Button,
    rot_cw: &gtk4::Button,
    flip_h: &gtk4::Button,
    flip_v: &gtk4::Button,
    state: &Rc<RefCell<DarkroomAppState>>,
    callbacks: &InspectorCallbacks,
) {
    let apply_rotation = |delta_deg: i32, btn: &gtk4::Button| {
        let st_r = Rc::clone(state);
        let redraw = callbacks.on_redraw.clone();
        let eff_cb = callbacks.on_effects.clone();
        let hist_cb = callbacks.on_history_ui.clone();
        btn.connect_clicked(move |_| {
            let effects = {
                let mut st = st_r.borrow_mut();
                let mut next = st.session.edits.clone();
                next.rotation = (next.rotation + delta_deg).rem_euclid(360);
                let label = if delta_deg < 0 { "Rotate Left" } else { "Rotate Right" };
                st.session.commit_edits(label, next)
            };
            redraw();
            if !effects.is_empty() {
                eff_cb(effects);
                hist_cb();
            }
        });
    };
    apply_rotation(-90, rot_ccw);
    apply_rotation(90, rot_cw);

    let wire_flip = |horizontal: bool, btn: &gtk4::Button| {
        let st_f = Rc::clone(state);
        let redraw = callbacks.on_redraw.clone();
        let eff_cb = callbacks.on_effects.clone();
        let hist_cb = callbacks.on_history_ui.clone();
        btn.connect_clicked(move |_| {
            let effects = {
                let mut st = st_f.borrow_mut();
                let mut next = st.session.edits.clone();
                if horizontal {
                    next.flip_horizontal = !next.flip_horizontal;
                } else {
                    next.flip_vertical = !next.flip_vertical;
                }
                let label = if horizontal { "Flip Horizontal" } else { "Flip Vertical" };
                st.session.commit_edits(label, next)
            };
            redraw();
            if !effects.is_empty() {
                eff_cb(effects);
                hist_cb();
            }
        });
    };
    wire_flip(true, flip_h);
    wire_flip(false, flip_v);
}

pub(super) fn wire_section_reset(
    btn: &gtk4::Button,
    state: &Rc<RefCell<DarkroomAppState>>,
    callbacks: &InspectorCallbacks,
    on_sync: Rc<dyn Fn()>,
    label: &'static str,
    reset_fn: fn(&mut firstproof_engine::EditSettings),
) {
    let st = Rc::clone(state);
    let redraw = Rc::clone(&callbacks.on_redraw);
    let eff_cb = Rc::clone(&callbacks.on_effects);
    let hist_cb = Rc::clone(&callbacks.on_history_ui);
    btn.connect_clicked(move |_| {
        let effects = {
            let mut s = st.borrow_mut();
            if s.active_photo.is_none() {
                return;
            }
            let mut next = s.session.edits.clone();
            reset_fn(&mut next);
            s.session.commit_edits(label, next)
        };
        on_sync();
        redraw();
        if !effects.is_empty() {
            eff_cb(effects);
            hist_cb();
        }
    });
}

pub(super) fn summarize_lens_status(
    photo: Option<&LoadedPhoto>,
) -> (String, (bool, bool, bool), Option<String>) {
    let label = photo
        .and_then(|p| p.lens_coefficients.as_ref())
        .and_then(|c| c.matched_model.as_deref())
        .map(|m| format!("Profile: {m}"))
        .unwrap_or_else(|| {
            let detected = photo
                .and_then(|p| p.exif.lens_model.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            match detected {
                Some(lens) => format!("{lens} \u{2014} No Lensfun profile"),
                None => "No Lensfun profile found".to_string(),
            }
        });
    let caps = photo
        .and_then(|p| p.lens_coefficients.as_ref())
        .map(|c| (c.has_distortion, c.has_tca, c.has_vignetting))
        .unwrap_or((false, false, false));
    let caps_text = photo
        .and_then(|p| p.lens_coefficients.as_ref())
        .and_then(|c| {
            c.matched_model.as_ref()?;
            let dist = if c.has_distortion {
                c.distortion_model.to_uppercase()
            } else {
                "None".to_string()
            };
            let tca = if c.has_tca { "Calibrated" } else { "Uncalibrated" };
            let vig = if c.has_vignetting { "Calibrated" } else { "Uncalibrated" };
            Some(format!("Distortion: {dist} · TCA: {tca} · Vignetting: {vig}"))
        });
    (label, caps, caps_text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{build_histogram_f16_proxy, PhotoPixels};
    use firstproof_engine::{f32_to_f16, EditSettings};
    use std::path::PathBuf;
    use std::sync::Arc;

    fn synthetic_photo_with_lums(val: f32, as_shot_temp: f32, as_shot_tint: f32) -> LoadedPhoto {
        let v = f32_to_f16(val);
        let one = f32_to_f16(1.0);
        let pixels = Arc::new(PhotoPixels::RawF16([v, v, v, one].repeat(16 * 16)));
        let histogram_f16 = build_histogram_f16_proxy(16, 16, &pixels);
        LoadedPhoto {
            path: PathBuf::from("/tmp/auto_test.arw"),
            file_name: "auto_test.arw".to_string(),
            width: 16,
            height: 16,
            is_linear_raw: true,
            pixels,
            edits: EditSettings {
                temperature: as_shot_temp,
                tint: as_shot_tint,
                ..EditSettings::default()
            },
            as_shot_temperature: as_shot_temp,
            as_shot_tint,
            rating: 0,
            status: "None".to_string(),
            exif: Default::default(),
            lens_coefficients: None,
            histogram_f16,
            xmp_byte_size: None,
        }
    }

    #[test]
    fn auto_wb_preserves_neutral_as_shot_tungsten_and_auto_tone_lifts_underexposed() {
        let neutral_tungsten = synthetic_photo_with_lums(0.18, 3200.0, -8.0);
        let (temp, tint) = compute_auto_wb_for_photo(&neutral_tungsten);
        assert!(
            (temp - 3200.0).abs() < 25.0,
            "Neutral tungsten RAW should not double-shift WB: got {temp}"
        );
        assert!((tint - (-8.0)).abs() < 1.0);

        let dark = synthetic_photo_with_lums(0.03, 5500.0, 0.0);
        let adj = compute_auto_tone_for_photo(&dark);
        assert!(
            adj.exposure > 0.25,
            "Underexposed grey frame should receive positive EV lift: got {}",
            adj.exposure
        );
    }

    #[test]
    fn sample_photo_wb_at_uv_handles_raw_f16_and_raster_rgba8() {
        let mut raw = synthetic_photo_with_lums(0.18, 3200.0, -5.0);
        raw.width = 4;
        raw.height = 4;
        let f16_val = f32_to_f16(0.18);
        raw.pixels = Arc::new(PhotoPixels::RawF16(vec![f16_val; 4 * 4 * 4]));
        let (temp, tint) = sample_photo_wb_at_uv(&raw, CanvasPoint { x: 0.5, y: 0.5 })
            .expect("samples neutral RAW patch");
        assert!((temp - 3200.0).abs() < 25.0, "got {temp}");
        assert!((tint - (-5.0)).abs() < 1.0, "got {tint}");

        let mut raster = synthetic_photo_with_lums(0.5, 5500.0, 0.0);
        raster.is_linear_raw = false;
        raster.width = 4;
        raster.height = 4;
        raster.pixels = Arc::new(PhotoPixels::RasterRgba8(vec![128; 4 * 4 * 4]));
        let (r_temp, r_tint) = sample_photo_wb_at_uv(&raster, CanvasPoint { x: 0.5, y: 0.5 })
            .expect("samples neutral raster patch");
        assert!((r_temp - 5500.0).abs() < 25.0, "got {r_temp}");
        assert!(r_tint.abs() < 1.0, "got {r_tint}");
    }
}
