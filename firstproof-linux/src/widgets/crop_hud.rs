use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{AppEffect, ViewportTool};
use firstproof_engine::{AdjustmentId, CropAspectRatioPreset};
use gtk4::prelude::*;

use crate::state::{DarkroomAppState, ViewMode};

const ASPECT_PRESETS: [CropAspectRatioPreset; 6] = [
    CropAspectRatioPreset::Original,
    CropAspectRatioPreset::Square,
    CropAspectRatioPreset::FourThree,
    CropAspectRatioPreset::ThreeTwo,
    CropAspectRatioPreset::SixteenNine,
    CropAspectRatioPreset::Freeform,
];

/// Callbacks notified by the floating Crop & Optics HUD bar.
pub struct CropHudCallbacks {
    pub on_redraw: Rc<dyn Fn()>,
    pub on_effects: Rc<dyn Fn(Vec<AppEffect>)>,
    pub on_chrome_refresh: Rc<dyn Fn()>,
}

/// Interactive floating Crop & Horizon HUD mounted over `canvas_overlay` while Crop mode is active.
pub struct CropHudWidget {
    container: gtk4::Box,
    preset_buttons: Vec<(CropAspectRatioPreset, gtk4::ToggleButton)>,
    straighten_scale: gtk4::Scale,
    straighten_readout: gtk4::Label,
    constrain_toggle: gtk4::ToggleButton,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: CropHudCallbacks,
}

impl CropHudWidget {
    pub fn build(
        container: gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: CropHudCallbacks,
    ) -> Rc<Self> {
        let is_syncing = Rc::new(Cell::new(false));

        // Row 1: Aspect Ratio Presets + Flip (X) + Rotate 90 L/R + Mirror H/V
        let row1 = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row1.set_halign(gtk4::Align::Center);

        let presets_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        presets_box.add_css_class("linked");
        let mut preset_buttons = Vec::with_capacity(ASPECT_PRESETS.len());
        let mut group_head: Option<gtk4::ToggleButton> = None;
        for preset in ASPECT_PRESETS {
            let btn = gtk4::ToggleButton::with_label(preset.label());
            btn.add_css_class("crop-hud-btn");
            if let Some(ref first) = group_head {
                btn.set_group(Some(first));
            } else {
                btn.set_active(true);
                group_head = Some(btn.clone());
            }
            presets_box.append(&btn);
            preset_buttons.push((preset, btn));
        }
        row1.append(&presets_box);

        let flip_orient_btn = gtk4::Button::with_label("Flip (X)");
        flip_orient_btn.add_css_class("crop-hud-btn");
        flip_orient_btn.set_tooltip_text(Some("Flip Crop Orientation between Landscape & Portrait (X)"));
        row1.append(&flip_orient_btn);

        row1.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));

        let orient_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        orient_box.add_css_class("linked");
        let rot_ccw_btn = gtk4::Button::from_icon_name("object-rotate-left-symbolic");
        rot_ccw_btn.add_css_class("crop-hud-btn");
        rot_ccw_btn.set_tooltip_text(Some("Rotate 90\u{00B0} Left ([)"));
        let rot_cw_btn = gtk4::Button::from_icon_name("object-rotate-right-symbolic");
        rot_cw_btn.add_css_class("crop-hud-btn");
        rot_cw_btn.set_tooltip_text(Some("Rotate 90\u{00B0} Right (])"));
        let mirror_h_btn = gtk4::Button::from_icon_name("object-flip-horizontal-symbolic");
        mirror_h_btn.add_css_class("crop-hud-btn");
        mirror_h_btn.set_tooltip_text(Some("Mirror Horizontal"));
        let mirror_v_btn = gtk4::Button::from_icon_name("object-flip-vertical-symbolic");
        mirror_v_btn.add_css_class("crop-hud-btn");
        mirror_v_btn.set_tooltip_text(Some("Mirror Vertical"));
        orient_box.append(&rot_ccw_btn);
        orient_box.append(&rot_cw_btn);
        orient_box.append(&mirror_h_btn);
        orient_box.append(&mirror_v_btn);
        row1.append(&orient_box);

        container.append(&row1);

        // Row 2: Horizon / Straighten slider + readout + Constrain + Reset / Cancel / Done
        let row2 = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row2.set_halign(gtk4::Align::Center);

        let horizon_lbl = gtk4::Label::new(Some("Horizon"));
        horizon_lbl.add_css_class("slider-name");
        row2.append(&horizon_lbl);

        let adj = gtk4::Adjustment::new(0.5, 0.0, 1.0, 0.002, 0.02, 0.0);
        let straighten_scale = gtk4::Scale::new(gtk4::Orientation::Horizontal, Some(&adj));
        straighten_scale.set_draw_value(false);
        straighten_scale.set_width_request(150);
        straighten_scale.set_tooltip_text(Some("Straighten Horizon (double-click to reset)"));
        row2.append(&straighten_scale);

        let straighten_readout = gtk4::Label::new(Some("0.0\u{00B0}"));
        straighten_readout.set_width_chars(6);
        straighten_readout.set_xalign(1.0);
        straighten_readout.add_css_class("slider-readout");
        row2.append(&straighten_readout);

        let constrain_toggle = gtk4::ToggleButton::with_label("Constrain");
        constrain_toggle.add_css_class("crop-hud-btn");
        constrain_toggle.set_active(true);
        constrain_toggle.set_tooltip_text(Some("Constrain crop inside rotated image bounds"));
        row2.append(&constrain_toggle);

        row2.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));

        let reset_btn = gtk4::Button::with_label("Reset");
        reset_btn.add_css_class("crop-hud-btn");
        reset_btn.set_tooltip_text(Some("Reset crop rectangle and horizon angle"));
        row2.append(&reset_btn);

        let cancel_btn = gtk4::Button::with_label("Cancel");
        cancel_btn.add_css_class("crop-hud-btn");
        cancel_btn.set_tooltip_text(Some("Revert crop changes and exit (Esc)"));
        row2.append(&cancel_btn);

        let done_btn = gtk4::Button::with_label("Done");
        done_btn.add_css_class("crop-hud-btn");
        done_btn.add_css_class("suggested-action");
        done_btn.set_tooltip_text(Some("Apply crop and exit (Return)"));
        row2.append(&done_btn);

        container.append(&row2);

        let widget = Rc::new(Self {
            container,
            preset_buttons: preset_buttons.clone(),
            straighten_scale: straighten_scale.clone(),
            straighten_readout: straighten_readout.clone(),
            constrain_toggle: constrain_toggle.clone(),
            is_syncing: Rc::clone(&is_syncing),
            state,
            callbacks,
        });

        // Wire aspect preset toggles
        for (preset, btn) in preset_buttons {
            let ww = Rc::downgrade(&widget);
            btn.connect_toggled(move |b| {
                if !b.is_active() {
                    return;
                }
                let Some(w) = ww.upgrade() else {
                    return;
                };
                if w.is_syncing.get() {
                    return;
                }
                w.apply_aspect_preset(preset);
            });
        }

        let ww_flip = Rc::downgrade(&widget);
        flip_orient_btn.connect_clicked(move |_| {
            if let Some(w) = ww_flip.upgrade() {
                w.flip_orientation();
            }
        });

        let ww_ccw = Rc::downgrade(&widget);
        rot_ccw_btn.connect_clicked(move |_| {
            if let Some(w) = ww_ccw.upgrade() {
                w.apply_discrete_edit("Rotate Left", |e| {
                    e.rotation = (e.rotation - 90).rem_euclid(360);
                });
            }
        });

        let ww_cw = Rc::downgrade(&widget);
        rot_cw_btn.connect_clicked(move |_| {
            if let Some(w) = ww_cw.upgrade() {
                w.apply_discrete_edit("Rotate Right", |e| {
                    e.rotation = (e.rotation + 90).rem_euclid(360);
                });
            }
        });

        let ww_mh = Rc::downgrade(&widget);
        mirror_h_btn.connect_clicked(move |_| {
            if let Some(w) = ww_mh.upgrade() {
                w.apply_discrete_edit("Mirror Horizontal", |e| {
                    e.flip_horizontal = !e.flip_horizontal;
                });
            }
        });

        let ww_mv = Rc::downgrade(&widget);
        mirror_v_btn.connect_clicked(move |_| {
            if let Some(w) = ww_mv.upgrade() {
                w.apply_discrete_edit("Mirror Vertical", |e| {
                    e.flip_vertical = !e.flip_vertical;
                });
            }
        });

        // Horizon / Straighten live scrub + release commit + double-click reset
        let ww_commit = Rc::downgrade(&widget);
        let on_commit: Rc<dyn Fn(Vec<AppEffect>)> = Rc::new(move |effects| {
            if let Some(w) = ww_commit.upgrade() {
                w.dispatch_effects(effects);
            }
        });
        let (pointer_down, pending_timer, _shift_down, _last_norm) =
            crate::widgets::inspector::controls::wire_scale_scrub_commit(
                &straighten_scale,
                AdjustmentId::CropAngle,
                &widget.state,
                Rc::clone(&on_commit),
            );

        let dbl_reset = gtk4::GestureClick::new();
        dbl_reset.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let ww_sp = Rc::downgrade(&widget);
        dbl_reset.connect_pressed(move |g, n_press, _, _| {
            if n_press != 2 {
                return;
            }
            let Some(w) = ww_sp.upgrade() else {
                return;
            };
            g.set_state(gtk4::EventSequenceState::Claimed);
            w.apply_discrete_edit("Reset Horizon", |e| {
                e.crop_angle = 0.0;
            });
        });
        straighten_scale.add_controller(dbl_reset);

        let ww_sv = Rc::downgrade(&widget);
        straighten_scale.connect_value_changed(move |sc| {
            let Some(w) = ww_sv.upgrade() else {
                return;
            };
            if w.is_syncing.get() {
                return;
            }
            let revert_norm = {
                let st = w.state.borrow();
                st.ignore_scrub_until_release
                    .then(|| st.session.slider_norm(AdjustmentId::CropAngle))
            };
            if let Some(norm) = revert_norm {
                w.is_syncing.set(true);
                sc.set_value(norm);
                w.is_syncing.set(false);
                return;
            }
            let norm = sc.value();
            let readout = w
                .state
                .borrow_mut()
                .session
                .update_scrub_norm(AdjustmentId::CropAngle, norm)
                .formatted;
            w.straighten_readout.set_text(&readout);
            (w.callbacks.on_redraw)();
            crate::widgets::inspector::controls::schedule_scale_keyboard_commit(
                &pointer_down,
                &pending_timer,
                &w.state,
                &on_commit,
            );
        });

        let ww_con = Rc::downgrade(&widget);
        constrain_toggle.connect_toggled(move |b| {
            let Some(w) = ww_con.upgrade() else {
                return;
            };
            if w.is_syncing.get() {
                return;
            }
            let enabled = b.is_active();
            w.apply_discrete_edit("Toggle Constrain Crop", move |e| {
                e.crop_constrain = enabled;
            });
        });

        let ww_rst = Rc::downgrade(&widget);
        reset_btn.connect_clicked(move |_| {
            if let Some(w) = ww_rst.upgrade() {
                w.reset_crop();
            }
        });

        let ww_can = Rc::downgrade(&widget);
        cancel_btn.connect_clicked(move |_| {
            if let Some(w) = ww_can.upgrade() {
                w.cancel_and_exit();
            }
        });

        let ww_done = Rc::downgrade(&widget);
        done_btn.connect_clicked(move |_| {
            if let Some(w) = ww_done.upgrade() {
                w.commit_and_exit();
            }
        });

        widget
    }

    pub fn sync_from_state(&self) {
        let (visible, preset, angle_norm, angle_readout, constrain) = {
            let st = self.state.borrow();
            let visible = st.view_mode == ViewMode::Detail
                && st.viewport.tool == ViewportTool::Crop
                && st.active_photo.is_some();
            (
                visible,
                st.viewport.crop_aspect_preset,
                st.session.slider_norm(AdjustmentId::CropAngle),
                st.session.slider_readout(AdjustmentId::CropAngle),
                st.session.edits.crop_constrain,
            )
        };

        self.container.set_visible(visible);
        if !visible {
            return;
        }
        self.is_syncing.set(true);
        for (p, btn) in &self.preset_buttons {
            if *p == preset && !btn.is_active() {
                btn.set_active(true);
            }
        }
        self.straighten_scale.set_value(angle_norm);
        self.straighten_readout.set_text(&angle_readout);
        self.constrain_toggle.set_active(constrain);
        self.is_syncing.set(false);
    }

    pub fn flip_orientation(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            let (img_w, img_h) = st.image_dimensions();
            let mut next = st.session.edits.clone();
            st.viewport.flip_crop_orientation(&mut next, img_w, img_h);
            st.session.commit_edits("Flip Crop Orientation", next)
        };
        self.dispatch_effects(effects);
    }

    pub fn cancel_and_exit(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            if let Some(snapshot) = st.viewport.cancel_crop_mode() {
                st.session.commit_edits("Cancel Crop", snapshot)
            } else {
                Vec::new()
            }
        };
        self.dispatch_effects(effects);
        (self.callbacks.on_chrome_refresh)();
    }

    pub fn commit_and_exit(&self) {
        {
            let mut st = self.state.borrow_mut();
            let _ = st.viewport.commit_crop_mode();
        }
        (self.callbacks.on_redraw)();
        (self.callbacks.on_chrome_refresh)();
    }

    fn apply_aspect_preset(&self, preset: CropAspectRatioPreset) {
        let effects = {
            let mut st = self.state.borrow_mut();
            let (img_w, img_h) = st.image_dimensions();
            let mut next = st.session.edits.clone();
            st.viewport
                .apply_crop_aspect_preset(&mut next, img_w, img_h, preset);
            st.session
                .commit_edits(format!("Aspect Ratio ({})", preset.label()), next)
        };
        self.dispatch_effects(effects);
    }

    fn reset_crop(&self) {
        let effects = {
            let mut st = self.state.borrow_mut();
            let (img_w, img_h) = st.image_dimensions();
            let mut next = st.session.edits.clone();
            st.viewport.reset_crop(&mut next, img_w, img_h);
            st.session.commit_edits("Reset Crop", next)
        };
        self.dispatch_effects(effects);
    }

    fn apply_discrete_edit(
        &self,
        label: &str,
        mutate: impl FnOnce(&mut firstproof_engine::EditSettings),
    ) {
        let effects = {
            let mut st = self.state.borrow_mut();
            let mut next = st.session.edits.clone();
            mutate(&mut next);
            st.session.commit_edits(label, next)
        };
        self.dispatch_effects(effects);
    }

    fn dispatch_effects(&self, effects: Vec<AppEffect>) {
        (self.callbacks.on_redraw)();
        if !effects.is_empty() {
            (self.callbacks.on_effects)(effects);
        } else {
            self.sync_from_state();
        }
    }
}
