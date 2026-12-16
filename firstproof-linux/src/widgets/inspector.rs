use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{AppEffect, DarkroomSession};
use firstproof_engine::{
    all_slider_specs, slider_spec, AdjustmentId, EditSettings, SliderCategory, SliderSpec,
};
use gtk4::prelude::*;

use super::color_wheels::SplitToningWidget;
use super::histogram::EvHistogramWidget;
use super::tone_curve::ToneCurveWidget;
use crate::state::DarkroomAppState;

struct SliderRow {
    id: AdjustmentId,
    scale: gtk4::Scale,
    readout: gtk4::Label,
}

/// Callback invoked whenever sliders scrub or commit edits to redraw/persist XMP.
pub struct InspectorCallbacks {
    pub on_redraw: Rc<dyn Fn()>,
    pub on_effects: Rc<dyn Fn(Vec<AppEffect>)>,
    pub on_history_ui: Rc<dyn Fn()>,
}

/// Schema-driven Develop Inspector consuming `all_slider_specs()` on unified `[0.0, 1.0]` ranges.
pub struct InspectorPanel {
    rows: Vec<SliderRow>,
    histogram: Rc<EvHistogramWidget>,
    tone_curve: Rc<ToneCurveWidget>,
    split_toning: Rc<SplitToningWidget>,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
}

fn is_split_toning_id(id: AdjustmentId) -> bool {
    matches!(
        id,
        AdjustmentId::SplitToningShadowHue
            | AdjustmentId::SplitToningShadowSat
            | AdjustmentId::SplitToningHighlightHue
            | AdjustmentId::SplitToningHighlightSat
            | AdjustmentId::SplitToningBalance
    )
}

impl InspectorPanel {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: InspectorCallbacks,
    ) -> Rc<Self> {
        let is_syncing = Rc::new(Cell::new(false));
        let mut rows = Vec::new();

        // Sensitometric EV Zone Histogram at top of Develop Inspector
        let histogram = EvHistogramWidget::build(container, Rc::clone(&state));

        // Compact Geometry & Reset Action Bar
        let actions_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let rot_ccw_btn = gtk4::Button::from_icon_name("object-rotate-left-symbolic");
        rot_ccw_btn.set_tooltip_text(Some("Rotate 90\u{00B0} Left ([)"));
        let rot_cw_btn = gtk4::Button::from_icon_name("object-rotate-right-symbolic");
        rot_cw_btn.set_tooltip_text(Some("Rotate 90\u{00B0} Right (])"));
        let flip_h_btn = gtk4::Button::from_icon_name("object-flip-horizontal-symbolic");
        flip_h_btn.set_tooltip_text(Some("Flip Horizontal"));
        let reset_all_btn = gtk4::Button::with_label("Reset All");
        reset_all_btn.set_hexpand(true);
        reset_all_btn.set_halign(gtk4::Align::End);

        actions_row.append(&rot_ccw_btn);
        actions_row.append(&rot_cw_btn);
        actions_row.append(&flip_h_btn);
        actions_row.append(&reset_all_btn);
        container.append(&actions_row);

        Self::wire_geometry_actions(&rot_ccw_btn, &rot_cw_btn, &flip_h_btn, &state, &callbacks);

        let all_specs = all_slider_specs();
        let categories = [
            (SliderCategory::Light, "LIGHT"),
            (SliderCategory::Color, "COLOR"),
            (SliderCategory::Emulsion, "EMULSION & PRINT"),
            (SliderCategory::Detail, "DETAIL"),
            (SliderCategory::OpticsGeometry, "OPTICS & GEOMETRY"),
        ];

        let mut tone_curve_slot: Option<Rc<ToneCurveWidget>> = None;
        let mut split_toning_slot: Option<Rc<SplitToningWidget>> = None;

        for (category, heading) in categories {
            let matching: Vec<&SliderSpec> = all_specs
                .iter()
                .filter(|s| s.category == category && !is_split_toning_id(s.id))
                .collect();
            if matching.is_empty() {
                continue;
            }

            let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
            container.append(&sep);

            let title = gtk4::Label::new(Some(heading));
            title.set_xalign(0.0);
            title.add_css_class("inspector-section-title");
            container.append(&title);

            for spec in matching {
                let row = Self::build_slider_row(
                    container,
                    spec,
                    &is_syncing,
                    &state,
                    &callbacks,
                );
                rows.push(row);
            }

            if category == SliderCategory::Light {
                tone_curve_slot =
                    Some(ToneCurveWidget::build(container, Rc::clone(&state), &callbacks));
            } else if category == SliderCategory::Color {
                split_toning_slot = Some(SplitToningWidget::build(
                    container,
                    Rc::clone(&state),
                    &callbacks,
                ));
            }
        }

        let tone_curve = tone_curve_slot.expect("ToneCurveWidget mounted after Light");
        let split_toning = split_toning_slot.expect("SplitToningWidget mounted after Color");

        let panel = Rc::new(Self {
            rows,
            histogram,
            tone_curve,
            split_toning,
            is_syncing,
            state,
        });

        let pw = Rc::downgrade(&panel);
        let st_ra = Rc::clone(&panel.state);
        let redraw_ra = callbacks.on_redraw.clone();
        let eff_ra = callbacks.on_effects.clone();
        let hist_ra = callbacks.on_history_ui.clone();
        reset_all_btn.connect_clicked(move |_| {
            let effects = {
                let mut st = st_ra.borrow_mut();
                let mut reset = EditSettings::default();
                reset.temperature = st.session.as_shot_temperature;
                reset.tint = st.session.as_shot_tint;
                st.session.commit_edits("Reset All Edits", reset)
            };
            if let Some(p) = pw.upgrade() {
                p.sync_from_current();
            }
            redraw_ra();
            if !effects.is_empty() {
                eff_ra(effects);
                hist_ra();
            }
        });

        panel
    }

    pub fn refresh_histogram(&self) {
        self.histogram.refresh();
    }

    pub fn toggle_histogram(&self) {
        self.histogram.toggle_visible();
    }

    pub fn sync_from_current(&self) {
        let values: Vec<(f64, String)> = {
            let st = self.state.borrow();
            self.rows
                .iter()
                .map(|row| {
                    (
                        st.session.slider_norm(row.id),
                        st.session.slider_readout(row.id),
                    )
                })
                .collect()
        };
        self.is_syncing.set(true);
        for (row, (norm, readout)) in self.rows.iter().zip(values) {
            row.scale.set_value(norm);
            row.readout.set_text(&readout);
        }
        self.is_syncing.set(false);
        self.tone_curve.queue_redraw();
        self.split_toning.sync_from_current();
        self.histogram.refresh();
    }

    pub fn sync_from_session(&self, session: &DarkroomSession) {
        self.is_syncing.set(true);
        for row in &self.rows {
            row.scale.set_value(session.slider_norm(row.id));
            row.readout.set_text(&session.slider_readout(row.id));
        }
        self.is_syncing.set(false);
        self.tone_curve.queue_redraw();
        self.split_toning.sync_from_current();
        self.histogram.refresh();
    }

    fn build_slider_row(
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

        // Scrub coalescing via Capture-phase click controller on the Scale.
        let scrub_click = gtk4::GestureClick::new();
        scrub_click.set_propagation_phase(gtk4::PropagationPhase::Capture);

        let st_begin = Rc::clone(state);
        scrub_click.connect_pressed(move |_g, _n, _x, _y| {
            st_begin.borrow_mut().session.begin_scrub(id);
        });

        let st_end = Rc::clone(state);
        let cb_effects = callbacks.on_effects.clone();
        let cb_hist = callbacks.on_history_ui.clone();
        scrub_click.connect_released(move |_g, _n, _x, _y| {
            let effects = st_end.borrow_mut().session.commit_scrub();
            if !effects.is_empty() {
                cb_effects(effects);
                cb_hist();
            }
        });

        let st_seq_end = Rc::clone(state);
        let cb_seq_effects = callbacks.on_effects.clone();
        let cb_seq_hist = callbacks.on_history_ui.clone();
        scrub_click.connect_end(move |_g, _seq| {
            let effects = st_seq_end.borrow_mut().session.commit_scrub();
            if !effects.is_empty() {
                cb_seq_effects(effects);
                cb_seq_hist();
            }
        });
        scale.add_controller(scrub_click);

        // Double-click slider label to reset that control to As Shot / Default.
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
            let norm = s.value();
            let result = st_chg.borrow_mut().session.update_scrub_norm(id, norm);
            if let Some(lbl) = readout_chg.upgrade() {
                lbl.set_text(&result.formatted);
            }
            cb_redraw();
        });

        let row_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        row_box.append(&header);
        row_box.append(&scale);
        container.append(&row_box);

        let _ = slider_spec(id); // guarantees schema linkage
        SliderRow { id, scale, readout }
    }

    fn wire_geometry_actions(
        rot_ccw: &gtk4::Button,
        rot_cw: &gtk4::Button,
        flip_h: &gtk4::Button,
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

        let st_fh = Rc::clone(state);
        let redraw_fh = callbacks.on_redraw.clone();
        let eff_fh = callbacks.on_effects.clone();
        let hist_fh = callbacks.on_history_ui.clone();
        flip_h.connect_clicked(move |_| {
            let effects = {
                let mut st = st_fh.borrow_mut();
                let mut next = st.session.edits.clone();
                next.flip_horizontal = !next.flip_horizontal;
                st.session.commit_edits("Flip Horizontal", next)
            };
            redraw_fh();
            if !effects.is_empty() {
                eff_fh(effects);
                hist_fh();
            }
        });
    }
}
