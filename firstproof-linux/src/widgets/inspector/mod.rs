pub mod controls;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::AppEffect;
use firstproof_engine::{all_slider_specs, AdjustmentId, EditSettings, SliderCategory};
use gtk4::glib;
use gtk4::prelude::*;

use self::controls::{
    append_section_heading, build_section_header_with_reset, build_slider_row, build_switch_row,
    build_tone_header, build_wb_header, is_split_toning_id, is_wb_id, summarize_lens_status,
    wire_geometry_actions, wire_section_reset, WB_PRESETS,
};
pub use self::controls::{
    compute_auto_tone_for_photo, compute_auto_wb_for_photo, sample_photo_wb_at_uv, SliderRow,
};
use super::color_wheels::SplitToningWidget;
use super::emulsion_panel::EmulsionPanel;
use super::histogram::EvHistogramWidget;
use super::history_panel::{HistoryPanel, HistoryPanelCallbacks};
use super::lut_picker::LutPickerWidget;
use super::photo_header_card::{PhotoHeaderCard, PhotoHeaderData};
use super::soft_proof_panel::SoftProofPanel;
use super::tone_curve::ToneCurveWidget;
use crate::state::DarkroomAppState;

/// Callback invoked whenever sliders scrub or commit edits to redraw/persist XMP.
pub struct InspectorCallbacks {
    pub on_redraw: Rc<dyn Fn()>,
    pub on_effects: Rc<dyn Fn(Vec<AppEffect>)>,
    pub on_history_ui: Rc<dyn Fn()>,
}

/// Organized 4-tab Detail Develop Inspector (`Develop`, `Optics`, `Emulsion`, `Detail`)
/// paired with a persistent EXIF header card, EV histogram, Auto-Tone/WB, and History panel.
pub struct InspectorPanel {
    header_card: Rc<PhotoHeaderCard>,
    last_header_path: RefCell<Option<String>>,
    wb_eyedropper_btn: gtk4::ToggleButton,
    wb_preset_dd: gtk4::DropDown,
    rows: Vec<SliderRow>,
    constrain_switch: gtk4::Switch,
    lens_profile_label: gtk4::Label,
    lens_caps_label: gtk4::Label,
    lens_distortion_switch: gtk4::Switch,
    lens_tca_switch: gtk4::Switch,
    lens_vignetting_switch: gtk4::Switch,
    histogram: Rc<EvHistogramWidget>,
    lut_picker: Rc<LutPickerWidget>,
    tone_curve: Rc<ToneCurveWidget>,
    split_toning: Rc<SplitToningWidget>,
    emulsion_panel: Rc<EmulsionPanel>,
    soft_proof: Rc<SoftProofPanel>,
    history: Rc<HistoryPanel>,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: InspectorCallbacks,
}

impl InspectorPanel {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: InspectorCallbacks,
    ) -> Rc<Self> {
        let is_syncing = Rc::new(Cell::new(false));
        let mut rows = Vec::new();

        // 1. Persistent EXIF & Filename Header Card
        let header_card = PhotoHeaderCard::build(container);
        header_card.update(None);

        // 2. Sensitometric EV Zone Histogram (with interactive clipping overlay toggle)
        let st_clip = Rc::clone(&state);
        let cb_redraw_clip = Rc::clone(&callbacks.on_redraw);
        let cb_hist_clip = Rc::clone(&callbacks.on_history_ui);
        let histogram = EvHistogramWidget::build(
            container,
            Rc::clone(&state),
            Rc::new(move |active| {
                st_clip.borrow_mut().clipping_overlay_active = active;
                cb_redraw_clip();
                cb_hist_clip();
            }),
        );

        // 3. Segmented 4-Tab Workspace Picker + Reset All
        let stack = gtk4::Stack::new();
        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        stack.set_vhomogeneous(false);

        let develop_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        let optics_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        let emulsion_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        let detail_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);

        stack.add_named(&develop_box, Some("develop"));
        stack.add_named(&optics_box, Some("optics"));
        stack.add_named(&emulsion_box, Some("emulsion"));
        stack.add_named(&detail_box, Some("detail"));

        let tab_bar_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let tabs_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        tabs_box.add_css_class("linked");
        tabs_box.set_hexpand(true);

        let mut tab_group: Option<gtk4::ToggleButton> = None;
        for (idx, (page_id, label)) in [
            ("develop", "Develop"),
            ("optics", "Optics"),
            ("emulsion", "Emulsion"),
            ("detail", "Detail"),
        ]
        .iter()
        .enumerate()
        {
            let btn = gtk4::ToggleButton::with_label(label);
            btn.add_css_class("inspector-tab-btn");
            btn.set_hexpand(true);
            if let Some(ref first) = tab_group {
                btn.set_group(Some(first));
            } else {
                btn.set_active(true);
                tab_group = Some(btn.clone());
            }
            let st_stack = stack.downgrade();
            let pid = (*page_id).to_string();
            btn.connect_toggled(move |b| {
                if b.is_active() {
                    if let Some(s) = st_stack.upgrade() {
                        s.set_visible_child_name(&pid);
                    }
                }
            });
            if idx == 0 {
                stack.set_visible_child_name("develop");
            }
            tabs_box.append(&btn);
        }

        let reset_all_btn = gtk4::Button::from_icon_name("view-refresh-symbolic");
        reset_all_btn.set_tooltip_text(Some("Reset All Edits to As-Shot (Ctrl+Shift+R)"));
        tab_bar_row.append(&tabs_box);
        tab_bar_row.append(&reset_all_btn);
        container.append(&tab_bar_row);
        container.append(&stack);

        let all_specs = all_slider_specs();

        // --- TAB 1: DEVELOP ---
        let (wb_hdr, wb_eyedropper_btn, wb_preset_dd) = build_wb_header();
        develop_box.append(&wb_hdr);
        for spec in all_specs.iter().filter(|s| is_wb_id(s.id)) {
            rows.push(build_slider_row(
                &develop_box,
                spec,
                &is_syncing,
                &state,
                &callbacks,
            ));
        }

        develop_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let (tone_hdr, auto_tone_btn) = build_tone_header();
        develop_box.append(&tone_hdr);
        for spec in all_specs
            .iter()
            .filter(|s| s.category == SliderCategory::Light)
        {
            rows.push(build_slider_row(
                &develop_box,
                spec,
                &is_syncing,
                &state,
                &callbacks,
            ));
        }
        let tone_curve = ToneCurveWidget::build(&develop_box, Rc::clone(&state), &callbacks);

        develop_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        append_section_heading(&develop_box, "COLOR & PRESENCE");
        for spec in all_specs.iter().filter(|s| {
            s.category == SliderCategory::Color
                && !is_wb_id(s.id)
                && !is_split_toning_id(s.id)
                && s.id != AdjustmentId::LutIntensity
        }) {
            rows.push(build_slider_row(
                &develop_box,
                spec,
                &is_syncing,
                &state,
                &callbacks,
            ));
        }
        let split_toning = SplitToningWidget::build(&develop_box, Rc::clone(&state), &callbacks);

        // --- TAB 2: OPTICS & GEOMETRY ---
        append_section_heading(&optics_box, "ORIENTATION");
        let orient_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let rot_ccw_btn = gtk4::Button::from_icon_name("object-rotate-left-symbolic");
        rot_ccw_btn.set_tooltip_text(Some("Rotate 90\u{00B0} Left ([)"));
        rot_ccw_btn.set_hexpand(true);
        let rot_cw_btn = gtk4::Button::from_icon_name("object-rotate-right-symbolic");
        rot_cw_btn.set_tooltip_text(Some("Rotate 90\u{00B0} Right (])"));
        rot_cw_btn.set_hexpand(true);
        let flip_h_btn = gtk4::Button::from_icon_name("object-flip-horizontal-symbolic");
        flip_h_btn.set_tooltip_text(Some("Flip Horizontal"));
        flip_h_btn.set_hexpand(true);
        let flip_v_btn = gtk4::Button::from_icon_name("object-flip-vertical-symbolic");
        flip_v_btn.set_tooltip_text(Some("Flip Vertical"));
        flip_v_btn.set_hexpand(true);
        orient_row.append(&rot_ccw_btn);
        orient_row.append(&rot_cw_btn);
        orient_row.append(&flip_h_btn);
        orient_row.append(&flip_v_btn);
        optics_box.append(&orient_row);

        wire_geometry_actions(
            &rot_ccw_btn,
            &rot_cw_btn,
            &flip_h_btn,
            &flip_v_btn,
            &state,
            &callbacks,
        );

        optics_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let (persp_hdr, reset_geom_btn) = build_section_header_with_reset(
            "PERSPECTIVE & STRAIGHTEN",
            "Reset Perspective & Straighten",
        );
        optics_box.append(&persp_hdr);
        for spec in all_specs
            .iter()
            .filter(|s| s.category == SliderCategory::OpticsGeometry)
        {
            rows.push(build_slider_row(
                &optics_box,
                spec,
                &is_syncing,
                &state,
                &callbacks,
            ));
        }
        let constrain_switch = build_switch_row(&optics_box, "Constrain Crop");

        optics_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        append_section_heading(&optics_box, "LENS CALIBRATION");
        let lens_profile_label = gtk4::Label::new(Some("No Lensfun profile found"));
        lens_profile_label.set_xalign(0.0);
        lens_profile_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        lens_profile_label.add_css_class("slider-readout");
        optics_box.append(&lens_profile_label);
        let lens_caps_label = gtk4::Label::new(None);
        lens_caps_label.set_xalign(0.0);
        lens_caps_label.set_wrap(true);
        lens_caps_label.add_css_class("slider-readout");
        lens_caps_label.set_visible(false);
        optics_box.append(&lens_caps_label);
        let lens_distortion_switch = build_switch_row(&optics_box, "Distortion Correction");
        let lens_tca_switch = build_switch_row(&optics_box, "Chromatic Aberration (TCA)");
        let lens_vignetting_switch = build_switch_row(&optics_box, "Vignetting Correction");
        let lens_attr = gtk4::Label::new(Some("Lens data: Lensfun (CC-BY-SA 3.0)"));
        lens_attr.set_xalign(0.0);
        lens_attr.add_css_class("slider-readout");
        optics_box.append(&lens_attr);

        // --- TAB 3: EMULSION ---
        let emulsion_panel = EmulsionPanel::build(&emulsion_box, Rc::clone(&state), &callbacks);
        emulsion_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let lut_picker = LutPickerWidget::build(&emulsion_box, Rc::clone(&state), &callbacks);
        emulsion_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let soft_proof = SoftProofPanel::build(&emulsion_box, Rc::clone(&state), &callbacks);

        // --- TAB 4: DETAIL ---
        let (detail_hdr, reset_detail_btn) =
            build_section_header_with_reset("DETAIL & SHARPENING", "Reset Detail & Sharpening");
        detail_box.append(&detail_hdr);
        for spec in all_specs
            .iter()
            .filter(|s| s.category == SliderCategory::Detail)
        {
            rows.push(build_slider_row(
                &detail_box,
                spec,
                &is_syncing,
                &state,
                &callbacks,
            ));
        }

        // 4. Collapsible History Time-Travel Panel
        let cb_effects_hist = callbacks.on_effects.clone();
        let cb_redraw_hist = callbacks.on_redraw.clone();
        let sync_cell: Rc<RefCell<Option<std::rc::Weak<Self>>>> = Rc::new(RefCell::new(None));
        let sync_ref = Rc::clone(&sync_cell);
        let history = HistoryPanel::build(
            container,
            Rc::clone(&state),
            HistoryPanelCallbacks {
                on_redraw: cb_redraw_hist,
                on_effects: cb_effects_hist,
                on_sync_inspector: Rc::new(move || {
                    if let Some(p) = sync_ref.borrow().as_ref().and_then(|w| w.upgrade()) {
                        p.sync_from_current();
                    }
                }),
            },
        );

        let panel = Rc::new(Self {
            header_card,
            last_header_path: RefCell::new(None),
            wb_eyedropper_btn: wb_eyedropper_btn.clone(),
            wb_preset_dd: wb_preset_dd.clone(),
            rows,
            constrain_switch: constrain_switch.clone(),
            lens_profile_label: lens_profile_label.clone(),
            lens_caps_label: lens_caps_label.clone(),
            lens_distortion_switch: lens_distortion_switch.clone(),
            lens_tca_switch: lens_tca_switch.clone(),
            lens_vignetting_switch: lens_vignetting_switch.clone(),
            histogram,
            lut_picker,
            tone_curve,
            split_toning,
            emulsion_panel,
            soft_proof,
            history,
            is_syncing: Rc::clone(&is_syncing),
            state,
            callbacks,
        });
        *sync_cell.borrow_mut() = Some(Rc::downgrade(&panel));
        let pw_rg = Rc::downgrade(&panel);
        wire_section_reset(
            &reset_geom_btn,
            &panel.state,
            &panel.callbacks,
            Rc::new(move || { if let Some(p) = pw_rg.upgrade() { p.sync_from_current(); } }),
            "Reset Geometry",
            |e| { let d = EditSettings::default(); e.perspective_vertical = d.perspective_vertical; e.perspective_horizontal = d.perspective_horizontal; e.crop_angle = d.crop_angle; e.crop_constrain = d.crop_constrain; },
        );
        let pw_rd = Rc::downgrade(&panel);
        wire_section_reset(
            &reset_detail_btn,
            &panel.state,
            &panel.callbacks,
            Rc::new(move || { if let Some(p) = pw_rd.upgrade() { p.sync_from_current(); } }),
            "Reset Detail",
            |e| { let d = EditSettings::default(); e.sharpening_amount = d.sharpening_amount; e.sharpening_radius = d.sharpening_radius; e.sharpening_masking = d.sharpening_masking; e.noise_reduction = d.noise_reduction; e.defringe_amount = d.defringe_amount; },
        );

        let pw_ra = Rc::downgrade(&panel);
        reset_all_btn.connect_clicked(move |_| {
            if let Some(p) = pw_ra.upgrade() {
                p.reset_all_edits();
            }
        });

        let pw_at = Rc::downgrade(&panel);
        auto_tone_btn.connect_clicked(move |_| {
            if let Some(p) = pw_at.upgrade() {
                p.apply_auto_tone();
            }
        });

        let pw_wb_drop = Rc::downgrade(&panel);
        wb_preset_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw_wb_drop.upgrade() else {
                return;
            };
            if p.is_syncing.get() {
                return;
            }
            let Some(&preset) = WB_PRESETS.get(dd.selected() as usize) else {
                return;
            };
            match preset {
                firstproof_engine::WhiteBalancePreset::AsShot => p.apply_as_shot_wb(),
                firstproof_engine::WhiteBalancePreset::Auto => p.apply_auto_wb(),
                firstproof_engine::WhiteBalancePreset::Custom => {}
                other => {
                    if let Some((k, t)) = other.kelvin_and_tint() {
                        p.apply_wb_values(
                            &format!("White Balance: {}", other.display_name()),
                            k as f32,
                            t as f32,
                        );
                    }
                }
            }
        });

        let pw_eye = Rc::downgrade(&panel);
        wb_eyedropper_btn.connect_toggled(move |btn| {
            let Some(p) = pw_eye.upgrade() else {
                return;
            };
            if p.is_syncing.get() {
                return;
            }
            {
                let mut st = p.state.borrow_mut();
                st.viewport.tool = if btn.is_active() {
                    firstproof_app_core::ViewportTool::WhiteBalanceEyedropper
                } else if st.viewport.tool
                    == firstproof_app_core::ViewportTool::WhiteBalanceEyedropper
                {
                    firstproof_app_core::ViewportTool::None
                } else {
                    st.viewport.tool
                };
            }
            (p.callbacks.on_redraw)();
        });

        let wire_bool_toggle = |sw: &gtk4::Switch,
                                label: &'static str,
                                setter: fn(&mut EditSettings, bool)| {
            let pw = Rc::downgrade(&panel);
            sw.connect_state_set(move |_sw, enabled| {
                let Some(p) = pw.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                if p.is_syncing.get() {
                    return glib::Propagation::Proceed;
                }
                let effects = {
                    let mut st = p.state.borrow_mut();
                    let mut next = st.session.edits.clone();
                    setter(&mut next, enabled);
                    st.session.commit_edits(label, next)
                };
                p.commit_panel_effects(effects);
                glib::Propagation::Proceed
            });
        };
        wire_bool_toggle(&constrain_switch, "Toggle Constrain Crop", |e, v| {
            e.crop_constrain = v;
        });
        wire_bool_toggle(
            &lens_distortion_switch,
            "Toggle Distortion Correction",
            |e, v| {
                e.lens_correction_enabled = v;
            },
        );
        wire_bool_toggle(
            &lens_tca_switch,
            "Toggle Chromatic Aberration",
            |e, v| {
                e.tca_correction_enabled = v;
            },
        );
        wire_bool_toggle(
            &lens_vignetting_switch,
            "Toggle Vignetting Correction",
            |e, v| {
                e.vignetting_correction_enabled = v;
            },
        );

        panel
    }

    pub fn refresh_histogram(&self) {
        self.histogram.refresh();
    }

    pub fn toggle_histogram(&self) {
        self.histogram.toggle_visible();
    }

    /// Keeps the WB Eyedropper button synced with `ViewportTool::WhiteBalanceEyedropper` without
    /// rebuilding sliders, curves, or history.
    pub fn sync_wb_eyedropper(&self) {
        let active = self.state.borrow().viewport.tool
            == firstproof_app_core::ViewportTool::WhiteBalanceEyedropper;
        self.is_syncing.set(true);
        self.wb_eyedropper_btn.set_active(active);
        self.is_syncing.set(false);
    }

    pub fn apply_auto_tone(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            let Some(ref photo) = st.active_photo else {
                return;
            };
            let adj = compute_auto_tone_for_photo(photo);
            let mut next = st.session.edits.clone();
            next.exposure = adj.exposure;
            next.contrast = adj.contrast;
            next.highlights = adj.highlights;
            next.shadows = adj.shadows;
            st.session.commit_edits("Auto Tone", next)
        };
        if effects.is_empty() {
            self.sync_from_current();
        }
        self.commit_panel_effects(effects);
    }

    pub fn apply_auto_wb(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            let Some(ref photo) = st.active_photo else {
                return;
            };
            let (temp, tint) = compute_auto_wb_for_photo(photo);
            let mut next = st.session.edits.clone();
            next.temperature = temp;
            next.tint = tint;
            st.session.commit_edits("Auto White Balance", next)
        };
        if effects.is_empty() {
            self.sync_from_current();
        }
        self.commit_panel_effects(effects);
    }

    fn apply_as_shot_wb(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            if st.active_photo.is_none() {
                return;
            }
            let mut next = st.session.edits.clone();
            next.temperature = st.session.as_shot_temperature;
            next.tint = st.session.as_shot_tint;
            st.session.commit_edits("White Balance: As Shot", next)
        };
        if effects.is_empty() {
            self.sync_from_current();
        }
        self.commit_panel_effects(effects);
    }

    fn apply_wb_values(&self, label: &str, temp: f32, tint: f32) {
        let effects = {
            let mut st = self.state.borrow_mut();
            if st.active_photo.is_none() {
                return;
            }
            let mut next = st.session.edits.clone();
            next.temperature = temp;
            next.tint = tint;
            st.session.commit_edits(label, next)
        };
        if effects.is_empty() {
            self.sync_from_current();
        }
        self.commit_panel_effects(effects);
    }

    pub fn set_soft_proof_enabled(&self, enabled: bool) {
        self.soft_proof.set_soft_proof_enabled(enabled);
    }

    pub fn set_gamut_warning_enabled(&self, enabled: bool) {
        self.soft_proof.set_gamut_warning_enabled(enabled);
    }

    fn reset_all_edits(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            if st.active_photo.is_none() {
                return;
            }
            let mut reset = EditSettings::default();
            reset.temperature = st.session.as_shot_temperature;
            reset.tint = st.session.as_shot_tint;
            st.session.commit_edits("Reset All Edits", reset)
        };
        if effects.is_empty() {
            self.sync_from_current();
        }
        self.commit_panel_effects(effects);
    }

    fn commit_panel_effects(&self, effects: Vec<AppEffect>) {
        (self.callbacks.on_redraw)();
        if !effects.is_empty() {
            (self.callbacks.on_effects)(effects);
            (self.callbacks.on_history_ui)();
        }
    }

    pub fn sync_from_current(&self) {
        let (values, flags, lens_status, active_path, header_data) = {
            let st = self.state.borrow();
            let values: Vec<(f64, String)> = self
                .rows
                .iter()
                .map(|row| {
                    (
                        st.session.slider_norm(row.id),
                        st.session.slider_readout(row.id),
                    )
                })
                .collect();
            let wb_preset = firstproof_engine::WhiteBalancePreset::detect(
                st.session.edits.temperature as f64,
                st.session.edits.tint as f64,
                st.session.as_shot_temperature as f64,
                st.session.as_shot_tint as f64,
            );
            let wb_idx = WB_PRESETS
                .iter()
                .position(|p| *p == wb_preset)
                .unwrap_or(WB_PRESETS.len() - 1) as u32;
            let eye_active =
                st.viewport.tool == firstproof_app_core::ViewportTool::WhiteBalanceEyedropper;
            let flags = (
                st.session.edits.crop_constrain,
                st.session.edits.lens_correction_enabled,
                st.session.edits.tca_correction_enabled,
                st.session.edits.vignetting_correction_enabled,
                wb_idx,
                eye_active,
            );
            let lens_status = summarize_lens_status(st.active_photo.as_ref());
            let active_path = st
                .active_photo
                .as_ref()
                .map(|photo| photo.path.to_string_lossy().to_string());
            let should_update_header = *self.last_header_path.borrow() != active_path;
            let header = if should_update_header {
                active_path.as_ref().and_then(|p_str| {
                    let photo = st.active_photo.as_ref()?;
                    let item = st.library.get_item(p_str);
                    Some(PhotoHeaderData::resolve(p_str, item, None, Some(&photo.exif)))
                })
            } else {
                None
            };
            (
                values,
                flags,
                lens_status,
                active_path,
                (should_update_header, header),
            )
        };

        if header_data.0 {
            *self.last_header_path.borrow_mut() = active_path;
            self.header_card.update(header_data.1.as_ref());
        }
        self.is_syncing.set(true);
        for (row, (norm, readout)) in self.rows.iter().zip(values) {
            row.scale.set_value(norm);
            row.readout.set_text(&readout);
        }
        self.constrain_switch.set_active(flags.0);
        self.lens_distortion_switch.set_active(flags.1);
        self.lens_tca_switch.set_active(flags.2);
        self.lens_vignetting_switch.set_active(flags.3);
        self.wb_preset_dd.set_selected(flags.4);
        self.wb_eyedropper_btn.set_active(flags.5);
        self.lens_distortion_switch.set_sensitive(lens_status.1 .0);
        self.lens_tca_switch.set_sensitive(lens_status.1 .1);
        self.lens_vignetting_switch.set_sensitive(lens_status.1 .2);
        self.lens_profile_label.set_text(&lens_status.0);
        if let Some(ref caps_txt) = lens_status.2 {
            self.lens_caps_label.set_text(caps_txt);
            self.lens_caps_label.set_visible(true);
        } else {
            self.lens_caps_label.set_visible(false);
        }
        self.is_syncing.set(false);
        self.lut_picker.sync_from_current();
        self.tone_curve.queue_redraw();
        self.split_toning.sync_from_current();
        self.emulsion_panel.sync_from_current();
        self.histogram.refresh();
        self.history.refresh();
    }
}
