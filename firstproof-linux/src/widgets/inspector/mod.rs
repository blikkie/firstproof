pub mod controls;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::AppEffect;
use firstproof_engine::{all_slider_specs, AdjustmentId, EditSettings, SliderCategory};
use gtk4::glib;
use gtk4::prelude::*;

use self::controls::{
    append_section_heading, build_slider_row, build_tone_header, build_wb_header,
    wire_geometry_actions,
};
pub use self::controls::{compute_auto_tone_for_photo, compute_auto_wb_for_photo, SliderRow};
use super::color_wheels::SplitToningWidget;
use super::emulsion_panel::EmulsionPanel;
use super::histogram::EvHistogramWidget;
use super::history_panel::{HistoryPanel, HistoryPanelCallbacks};
use super::lut_picker::LutPickerWidget;
use super::photo_header_card::{PhotoHeaderCard, PhotoHeaderData};
use super::tone_curve::ToneCurveWidget;
use crate::state::DarkroomAppState;

/// Callback invoked whenever sliders scrub or commit edits to redraw/persist XMP.
pub struct InspectorCallbacks {
    pub on_redraw: Rc<dyn Fn()>,
    pub on_effects: Rc<dyn Fn(Vec<AppEffect>)>,
    pub on_history_ui: Rc<dyn Fn()>,
}

/// Organized 4-tab Loupe Develop Inspector (`Develop`, `Optics`, `Emulsion`, `Detail`)
/// paired with a persistent EXIF header card, EV histogram, Auto-Tone/WB, and History panel.
pub struct InspectorPanel {
    header_card: Rc<PhotoHeaderCard>,
    last_header_path: RefCell<Option<String>>,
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
    history: Rc<HistoryPanel>,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: InspectorCallbacks,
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

fn is_wb_id(id: AdjustmentId) -> bool {
    matches!(id, AdjustmentId::Temperature | AdjustmentId::Tint)
}

fn build_switch_row(parent: &gtk4::Box, label: &str) -> gtk4::Switch {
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

        // 2. Sensitometric EV Zone Histogram
        let histogram = EvHistogramWidget::build(container, Rc::clone(&state));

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
        let (wb_hdr, as_shot_btn, auto_wb_btn) = build_wb_header();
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
        append_section_heading(&optics_box, "PERSPECTIVE & STRAIGHTEN");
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

        // --- TAB 4: DETAIL ---
        append_section_heading(&detail_box, "DETAIL & SHARPENING");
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
            history,
            is_syncing: Rc::clone(&is_syncing),
            state,
            callbacks,
        });
        *sync_cell.borrow_mut() = Some(Rc::downgrade(&panel));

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

        let pw_awb = Rc::downgrade(&panel);
        auto_wb_btn.connect_clicked(move |_| {
            if let Some(p) = pw_awb.upgrade() {
                p.apply_auto_wb();
            }
        });

        let pw_as = Rc::downgrade(&panel);
        as_shot_btn.connect_clicked(move |_| {
            if let Some(p) = pw_as.upgrade() {
                p.apply_as_shot_wb();
            }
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
            let flags = (
                st.session.edits.crop_constrain,
                st.session.edits.lens_correction_enabled,
                st.session.edits.tca_correction_enabled,
                st.session.edits.vignetting_correction_enabled,
            );
            let lens_status = st
                .active_photo
                .as_ref()
                .and_then(|p| p.lens_coefficients.as_ref())
                .and_then(|c| c.matched_model.as_deref())
                .map(|m| format!("Profile: {m}"))
                .unwrap_or_else(|| {
                    let detected_lens = st
                        .active_photo
                        .as_ref()
                        .and_then(|p| p.exif.lens_model.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    match detected_lens {
                        Some(lens) => format!("{lens} \u{2014} No Lensfun profile"),
                        None => "No Lensfun profile found".to_string(),
                    }
                });
            let lens_caps = st
                .active_photo
                .as_ref()
                .and_then(|p| p.lens_coefficients.as_ref())
                .map(|c| (c.has_distortion, c.has_tca, c.has_vignetting))
                .unwrap_or((false, false, false));
            let lens_caps_text = st
                .active_photo
                .as_ref()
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
                (lens_status, lens_caps, lens_caps_text),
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
