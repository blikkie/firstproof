use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_engine::color::hsv_to_rgb;
use firstproof_engine::{slider_spec, AdjustmentId, EditSettings};
use gtk4::prelude::*;

use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;

struct ChemicalPreset {
    name: &'static str,
    shadow_hue: f32,
    shadow_sat: f32,
    highlight_hue: f32,
    highlight_sat: f32,
    balance: f32,
}

const CHEMICAL_PRESETS: &[ChemicalPreset] = &[
    ChemicalPreset {
        name: "Off",
        shadow_hue: 215.0,
        shadow_sat: 0.0,
        highlight_hue: 45.0,
        highlight_sat: 0.0,
        balance: 0.0,
    },
    ChemicalPreset {
        name: "Selenium & Warm Silver",
        shadow_hue: 235.0,
        shadow_sat: 28.0,
        highlight_hue: 45.0,
        highlight_sat: 16.0,
        balance: 10.0,
    },
    ChemicalPreset {
        name: "Sulfide Sepia",
        shadow_hue: 35.0,
        shadow_sat: 32.0,
        highlight_hue: 48.0,
        highlight_sat: 18.0,
        balance: -15.0,
    },
    ChemicalPreset {
        name: "Cyanotype & Gold",
        shadow_hue: 210.0,
        shadow_sat: 36.0,
        highlight_hue: 50.0,
        highlight_sat: 14.0,
        balance: 20.0,
    },
    ChemicalPreset {
        name: "Platinum / Palladium",
        shadow_hue: 220.0,
        shadow_sat: 16.0,
        highlight_hue: 40.0,
        highlight_sat: 22.0,
        balance: 5.0,
    },
    ChemicalPreset {
        name: "Photographic Print Stock",
        shadow_hue: 195.0,
        shadow_sat: 22.0,
        highlight_hue: 42.0,
        highlight_sat: 16.0,
        balance: 0.0,
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum WheelKind {
    Shadow,
    Highlight,
}

struct WheelHandle {
    area: gtk4::DrawingArea,
    readout: gtk4::Label,
}

/// Dual HSV Split Toning color wheels (`Shadows` & `Highlights`), chemical presets,
/// and schema-driven `SplitToningBalance` slider.
pub struct SplitToningWidget {
    shadows: WheelHandle,
    highlights: WheelHandle,
    balance_scale: gtk4::Scale,
    balance_readout: gtk4::Label,
    preset_dropdown: gtk4::DropDown,
    syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
}

impl SplitToningWidget {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: &InspectorCallbacks,
    ) -> Rc<Self> {
        let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let title = gtk4::Label::new(Some("SPLIT TONING"));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.add_css_class("inspector-section-title");

        let mut names: Vec<&str> = CHEMICAL_PRESETS.iter().map(|p| p.name).collect();
        names.push("Custom");
        let preset_dropdown = gtk4::DropDown::from_strings(&names);

        let reset_btn = gtk4::Button::with_label("Reset");
        reset_btn.add_css_class("flat");
        hdr.append(&title);
        hdr.append(&preset_dropdown);
        hdr.append(&reset_btn);
        container.append(&hdr);

        let wheels_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        wheels_row.set_halign(gtk4::Align::Center);

        let shadows = build_wheel_column(
            &wheels_row,
            "Shadows",
            WheelKind::Shadow,
            &state,
            callbacks,
        );
        let highlights = build_wheel_column(
            &wheels_row,
            "Highlights",
            WheelKind::Highlight,
            &state,
            callbacks,
        );
        container.append(&wheels_row);

        // Schema-driven SplitToningBalance row
        let spec = slider_spec(AdjustmentId::SplitToningBalance);
        let bal_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let bal_name = gtk4::Label::new(Some(&spec.name));
        bal_name.set_xalign(0.0);
        bal_name.set_hexpand(true);
        bal_name.add_css_class("slider-name");
        let balance_readout = gtk4::Label::new(Some(&spec.format_value(spec.default)));
        balance_readout.add_css_class("slider-readout");
        bal_hdr.append(&bal_name);
        bal_hdr.append(&balance_readout);

        let adj = gtk4::Adjustment::new(
            spec.value_to_normalized(spec.default),
            0.0,
            1.0,
            0.005,
            0.05,
            0.0,
        );
        let balance_scale = gtk4::Scale::new(gtk4::Orientation::Horizontal, Some(&adj));
        balance_scale.set_draw_value(false);
        balance_scale.set_hexpand(true);
        container.append(&bal_hdr);
        container.append(&balance_scale);

        let syncing = Rc::new(Cell::new(false));
        let widget = Rc::new(Self {
            shadows,
            highlights,
            balance_scale: balance_scale.clone(),
            balance_readout: balance_readout.clone(),
            preset_dropdown: preset_dropdown.clone(),
            syncing: Rc::clone(&syncing),
            state: Rc::clone(&state),
        });

        Self::wire_balance_slider(
            &balance_scale,
            &balance_readout,
            &syncing,
            &state,
            callbacks,
        );

        let w_pre = Rc::downgrade(&widget);
        let redraw_p = callbacks.on_redraw.clone();
        let eff_p = callbacks.on_effects.clone();
        let hist_p = callbacks.on_history_ui.clone();
        preset_dropdown.connect_selected_notify(move |dd| {
            let Some(w) = w_pre.upgrade() else {
                return;
            };
            if w.syncing.get() {
                return;
            }
            let idx = dd.selected() as usize;
            let Some(preset) = CHEMICAL_PRESETS.get(idx) else {
                return;
            };
            let effects = {
                let mut st = w.state.borrow_mut();
                let mut next = st.session.edits.clone();
                next.split_toning_shadow_hue = preset.shadow_hue;
                next.split_toning_shadow_sat = preset.shadow_sat;
                next.split_toning_highlight_hue = preset.highlight_hue;
                next.split_toning_highlight_sat = preset.highlight_sat;
                next.split_toning_balance = preset.balance;
                st.session
                    .commit_edits(format!("Split Toning: {}", preset.name), next)
            };
            w.sync_from_current();
            redraw_p();
            if !effects.is_empty() {
                eff_p(effects);
                hist_p();
            }
        });

        let w_rst = Rc::downgrade(&widget);
        let redraw_r = callbacks.on_redraw.clone();
        let eff_r = callbacks.on_effects.clone();
        let hist_r = callbacks.on_history_ui.clone();
        reset_btn.connect_clicked(move |_| {
            let Some(w) = w_rst.upgrade() else {
                return;
            };
            let effects = {
                let mut st = w.state.borrow_mut();
                let mut next = st.session.edits.clone();
                next.split_toning_shadow_hue = 215.0;
                next.split_toning_shadow_sat = 0.0;
                next.split_toning_highlight_hue = 45.0;
                next.split_toning_highlight_sat = 0.0;
                next.split_toning_balance = 0.0;
                st.session.commit_edits("Reset Split Toning", next)
            };
            w.sync_from_current();
            redraw_r();
            if !effects.is_empty() {
                eff_r(effects);
                hist_r();
            }
        });

        widget.sync_from_current();
        widget
    }

    pub fn sync_from_current(&self) {
        let (sh, ss, hh, hs, bal_norm, bal_text, preset_idx) = {
            let st = self.state.borrow();
            let e = &st.session.edits;
            let id = AdjustmentId::SplitToningBalance;
            (
                e.split_toning_shadow_hue,
                e.split_toning_shadow_sat,
                e.split_toning_highlight_hue,
                e.split_toning_highlight_sat,
                st.session.slider_norm(id),
                st.session.slider_readout(id),
                matching_preset_index(e),
            )
        };
        self.shadows
            .readout
            .set_text(&format!("{:.0}\u{00B0} \u{00B7} {:.0}%", sh, ss));
        self.highlights
            .readout
            .set_text(&format!("{:.0}\u{00B0} \u{00B7} {:.0}%", hh, hs));
        self.shadows.area.queue_draw();
        self.highlights.area.queue_draw();

        self.syncing.set(true);
        self.balance_scale.set_value(bal_norm);
        self.balance_readout.set_text(&bal_text);
        self.preset_dropdown.set_selected(preset_idx);
        self.syncing.set(false);
    }

    fn wire_balance_slider(
        scale: &gtk4::Scale,
        readout: &gtk4::Label,
        syncing: &Rc<Cell<bool>>,
        state: &Rc<RefCell<DarkroomAppState>>,
        callbacks: &InspectorCallbacks,
    ) {
        let id = AdjustmentId::SplitToningBalance;
        let eff_c = callbacks.on_effects.clone();
        let hist_c = callbacks.on_history_ui.clone();
        let on_commit: Rc<dyn Fn(Vec<firstproof_app_core::AppEffect>)> = Rc::new(move |eff| {
            eff_c(eff);
            hist_c();
        });
        let (pointer_down, pending_timer, _shift_down, _last_norm) = crate::widgets::inspector::controls::wire_scale_scrub_commit(
            scale,
            id,
            state,
            Rc::clone(&on_commit),
        );

        let st_c = Rc::clone(state);
        let sy_c = Rc::clone(syncing);
        let ro_c = readout.downgrade();
        let redraw_c = callbacks.on_redraw.clone();
        scale.connect_value_changed(move |s| {
            if sy_c.get() {
                return;
            }
            let revert_norm = {
                let st = st_c.borrow();
                st.ignore_scrub_until_release
                    .then(|| st.session.slider_norm(id))
            };
            if let Some(norm) = revert_norm {
                sy_c.set(true);
                s.set_value(norm);
                sy_c.set(false);
                return;
            }
            let res = st_c.borrow_mut().session.update_scrub_norm(id, s.value());
            if let Some(lbl) = ro_c.upgrade() {
                lbl.set_text(&res.formatted);
            }
            redraw_c();
            crate::widgets::inspector::controls::schedule_scale_keyboard_commit(
                &pointer_down,
                &pending_timer,
                &st_c,
                &on_commit,
            );
        });
    }
}

fn build_wheel_column(
    row: &gtk4::Box,
    caption: &str,
    kind: WheelKind,
    state: &Rc<RefCell<DarkroomAppState>>,
    callbacks: &InspectorCallbacks,
) -> WheelHandle {
    let col = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    let aspect = gtk4::AspectFrame::new(0.5, 0.5, 1.0, false);
    let area = gtk4::DrawingArea::new();
    area.set_content_width(114);
    area.set_content_height(114);
    aspect.set_child(Some(&area));
    col.append(&aspect);

    let title_lbl = gtk4::Label::new(Some(caption));
    title_lbl.add_css_class("slider-name");
    let readout = gtk4::Label::new(Some("0\u{00B0} \u{00B7} 0%"));
    readout.add_css_class("slider-readout");
    col.append(&title_lbl);
    col.append(&readout);
    row.append(&col);

    let cached_surface: Rc<RefCell<Option<(i32, gtk4::cairo::ImageSurface)>>> =
        Rc::new(RefCell::new(None));
    let st_draw = Rc::clone(state);
    area.set_draw_func(move |_da, cr, w, h| {
        let size = w.min(h).max(16);
        let (hue, sat) = {
            let st = st_draw.borrow();
            match kind {
                WheelKind::Shadow => (
                    st.session.edits.split_toning_shadow_hue,
                    st.session.edits.split_toning_shadow_sat,
                ),
                WheelKind::Highlight => (
                    st.session.edits.split_toning_highlight_hue,
                    st.session.edits.split_toning_highlight_sat,
                ),
            }
        };
        draw_color_wheel(cr, w as f64, h as f64, size, &cached_surface, hue, sat);
    });

    wire_wheel_gestures(&area, &readout, kind, state, callbacks);
    WheelHandle { area, readout }
}

fn wire_wheel_gestures(
    area: &gtk4::DrawingArea,
    readout: &gtk4::Label,
    kind: WheelKind,
    state: &Rc<RefCell<DarkroomAppState>>,
    callbacks: &InspectorCallbacks,
) {
    struct DragState {
        before_edits: EditSettings,
        start_x: f64,
        start_y: f64,
    }
    let ds: Rc<RefCell<Option<DragState>>> = Rc::new(RefCell::new(None));

    let drag = gtk4::GestureDrag::new();
    let st_b = Rc::clone(state);
    let ds_b = Rc::clone(&ds);
    let da_b = area.downgrade();
    let ro_b = readout.downgrade();
    let redraw_b = callbacks.on_redraw.clone();
    drag.connect_drag_begin(move |g, sx, sy| {
        let (Some(da), Some(ro)) = (da_b.upgrade(), ro_b.upgrade()) else {
            return;
        };
        let before_edits = st_b.borrow().session.edits.clone();
        *ds_b.borrow_mut() = Some(DragState {
            before_edits,
            start_x: sx,
            start_y: sy,
        });
        apply_wheel_xy(kind, &da, &ro, &st_b, sx, sy);
        g.set_state(gtk4::EventSequenceState::Claimed);
        redraw_b();
    });

    let st_u = Rc::clone(state);
    let ds_u = Rc::clone(&ds);
    let da_u = area.downgrade();
    let ro_u = readout.downgrade();
    let redraw_u = callbacks.on_redraw.clone();
    drag.connect_drag_update(move |_g, ox, oy| {
        let (Some(da), Some(ro)) = (da_u.upgrade(), ro_u.upgrade()) else {
            return;
        };
        let Some((sx, sy)) = ds_u.borrow().as_ref().map(|s| (s.start_x, s.start_y)) else {
            return;
        };
        apply_wheel_xy(kind, &da, &ro, &st_u, sx + ox, sy + oy);
        redraw_u();
    });

    let st_e = Rc::clone(state);
    let ds_e = Rc::clone(&ds);
    let da_e = area.downgrade();
    let eff_e = callbacks.on_effects.clone();
    let hist_e = callbacks.on_history_ui.clone();
    let redraw_e = callbacks.on_redraw.clone();
    drag.connect_drag_end(move |_g, _ox, _oy| {
        let Some(sess) = ds_e.borrow_mut().take() else {
            return;
        };
        let effects = {
            let mut st = st_e.borrow_mut();
            let after = st.session.edits.clone();
            st.session.edits = sess.before_edits;
            st.session.commit_edits("Adjust Split Toning", after)
        };
        if let Some(da) = da_e.upgrade() {
            da.queue_draw();
        }
        redraw_e();
        if !effects.is_empty() {
            eff_e(effects);
            hist_e();
        }
    });
    area.add_controller(drag);

    let dbl = gtk4::GestureClick::new();
    dbl.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let st_d = Rc::clone(state);
    let da_d = area.downgrade();
    let ro_d = readout.downgrade();
    let redraw_d = callbacks.on_redraw.clone();
    let eff_d = callbacks.on_effects.clone();
    let hist_d = callbacks.on_history_ui.clone();
    dbl.connect_pressed(move |g, n_press, _, _| {
        if n_press != 2 {
            return;
        }
        g.set_state(gtk4::EventSequenceState::Claimed);
        let (hue, effects) = {
            let mut st = st_d.borrow_mut();
            let mut next = st.session.edits.clone();
            let hue = match kind {
                WheelKind::Shadow => {
                    next.split_toning_shadow_sat = 0.0;
                    next.split_toning_shadow_hue
                }
                WheelKind::Highlight => {
                    next.split_toning_highlight_sat = 0.0;
                    next.split_toning_highlight_hue
                }
            };
            (hue, st.session.commit_edits("Reset Split Toning Wheel", next))
        };
        if let Some(ro) = ro_d.upgrade() {
            ro.set_text(&format!("{hue:.0}\u{00B0} \u{00B7} 0%"));
        }
        if let Some(da) = da_d.upgrade() {
            da.queue_draw();
        }
        redraw_d();
        if !effects.is_empty() {
            eff_d(effects);
            hist_d();
        }
    });
    area.add_controller(dbl);
}

fn apply_wheel_xy(
    kind: WheelKind,
    da: &gtk4::DrawingArea,
    ro: &gtk4::Label,
    st: &Rc<RefCell<DarkroomAppState>>,
    x: f64,
    y: f64,
) {
    let w = da.width().max(1) as f64;
    let h = da.height().max(1) as f64;
    let (hue, sat) = wheel_xy_to_hue_sat(x, y, w, h);
    {
        let mut st_mut = st.borrow_mut();
        match kind {
            WheelKind::Shadow => {
                st_mut.session.edits.split_toning_shadow_hue = hue;
                st_mut.session.edits.split_toning_shadow_sat = sat;
            }
            WheelKind::Highlight => {
                st_mut.session.edits.split_toning_highlight_hue = hue;
                st_mut.session.edits.split_toning_highlight_sat = sat;
            }
        }
    }
    ro.set_text(&format!("{hue:.0}\u{00B0} \u{00B7} {sat:.0}%"));
    da.queue_draw();
}

fn matching_preset_index(e: &EditSettings) -> u32 {
    for (i, p) in CHEMICAL_PRESETS.iter().enumerate() {
        if (e.split_toning_shadow_sat - p.shadow_sat).abs() < 0.2
            && (e.split_toning_highlight_sat - p.highlight_sat).abs() < 0.2
            && (p.shadow_sat == 0.0 || (e.split_toning_shadow_hue - p.shadow_hue).abs() < 1.0)
            && (p.highlight_sat == 0.0
                || (e.split_toning_highlight_hue - p.highlight_hue).abs() < 1.0)
            && (e.split_toning_balance - p.balance).abs() < 0.5
        {
            return i as u32;
        }
    }
    CHEMICAL_PRESETS.len() as u32
}

pub fn wheel_xy_to_hue_sat(x: f64, y: f64, w: f64, h: f64) -> (f32, f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let radius = (w.min(h) * 0.5 - 5.0).max(1.0);
    let dx = x - cx;
    let dy = cy - y;
    let dist = (dx * dx + dy * dy).sqrt().min(radius);
    let sat = ((dist / radius) * 100.0).clamp(0.0, 100.0) as f32;
    let mut deg = dy.atan2(dx).to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    (deg as f32, sat)
}

pub fn hue_sat_to_wheel_xy(hue: f32, sat: f32, w: f64, h: f64) -> (f64, f64) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let radius = (w.min(h) * 0.5 - 5.0).max(1.0);
    let r = (sat.clamp(0.0, 100.0) as f64 / 100.0) * radius;
    let rad = (hue as f64).to_radians();
    (cx + r * rad.cos(), cy - r * rad.sin())
}

fn draw_color_wheel(
    cr: &gtk4::cairo::Context,
    w: f64,
    h: f64,
    size: i32,
    cache: &Rc<RefCell<Option<(i32, gtk4::cairo::ImageSurface)>>>,
    hue: f32,
    sat: f32,
) {
    let mut cache_mut = cache.borrow_mut();
    let needs_rebuild = cache_mut.as_ref().is_none_or(|(s, _)| *s != size);
    if needs_rebuild {
        let s = size as usize;
        let mut pixels = vec![0u8; s * s * 4];
        let half = s as f32 * 0.5;
        let radius = (half - 5.0).max(1.0);
        for py in 0..s {
            for px in 0..s {
                let dx = px as f32 + 0.5 - half;
                let dy = half - (py as f32 + 0.5);
                let dist = (dx * dx + dy * dy).sqrt();
                let idx = (py * s + px) * 4;
                if dist <= radius {
                    let mut deg = dy.atan2(dx).to_degrees();
                    if deg < 0.0 {
                        deg += 360.0;
                    }
                    let sat_n = (dist / radius).clamp(0.0, 1.0);
                    let (fr, fg, fb) = hsv_to_rgb(deg, sat_n, 0.85);
                    let edge_alpha = (radius - dist).clamp(0.0, 1.0);
                    let a = (edge_alpha * 255.0).round() as u32;
                    let r = ((fr * edge_alpha) * 255.0).round() as u32;
                    let g = ((fg * edge_alpha) * 255.0).round() as u32;
                    let b = ((fb * edge_alpha) * 255.0).round() as u32;
                    let packed = (a << 24) | (r << 16) | (g << 8) | b;
                    pixels[idx..idx + 4].copy_from_slice(&packed.to_ne_bytes());
                }
            }
        }
        if let Ok(surf) = gtk4::cairo::ImageSurface::create_for_data(
            pixels,
            gtk4::cairo::Format::ARgb32,
            size,
            size,
            size * 4,
        ) {
            *cache_mut = Some((size, surf));
        }
    }

    if let Some((_, ref surf)) = *cache_mut {
        let ox = (w - size as f64) * 0.5;
        let oy = (h - size as f64) * 0.5;
        let _ = cr.set_source_surface(surf, ox, oy);
        let _ = cr.paint();
    }

    let (px, py) = hue_sat_to_wheel_xy(hue, sat, w, h);
    cr.arc(w * 0.5, h * 0.5, 2.5, 0.0, std::f64::consts::TAU);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.45);
    let _ = cr.fill();

    cr.arc(px, py, 5.0, 0.0, std::f64::consts::TAU);
    cr.set_source_rgb(0.10, 0.10, 0.10);
    let _ = cr.fill_preserve();
    cr.set_line_width(1.8);
    cr.set_source_rgb(0.96, 0.96, 0.96);
    let _ = cr.stroke();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_xy_and_hue_sat_roundtrip() {
        let (x, y) = hue_sat_to_wheel_xy(135.0, 60.0, 120.0, 120.0);
        let (h, s) = wheel_xy_to_hue_sat(x, y, 120.0, 120.0);
        assert!((h - 135.0).abs() < 0.25);
        assert!((s - 60.0).abs() < 0.25);

        let (_h_clamped, s_clamped) = wheel_xy_to_hue_sat(400.0, 400.0, 120.0, 120.0);
        assert!((s_clamped - 100.0).abs() < 1e-4);
    }
}
