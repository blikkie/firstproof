use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_core::proof::{
    discover_icc_profiles, generate_soft_proof_lut, IccProfileRecord, ProofIntent,
};
use gtk4::prelude::*;

use super::inspector::controls::append_section_heading;
use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;

const PROOF_INTENTS: [(ProofIntent, &str); 3] = [
    (ProofIntent::RelativeColorimetric, "Relative Colorimetric"),
    (ProofIntent::Perceptual, "Perceptual"),
    (ProofIntent::AbsoluteColorimetric, "Absolute Colorimetric"),
];

/// Cascading toggle state rule matching macOS `SoftProofTests.swift`:
/// disabling soft proof clears gamut warning; enabling gamut warning enables soft proof.
pub fn resolve_soft_proof_toggles(
    current_proof: bool,
    current_gamut: bool,
    next_value: bool,
    is_gamut_toggle: bool,
) -> (bool, bool) {
    if is_gamut_toggle {
        (if next_value { true } else { current_proof }, next_value)
    } else {
        (next_value, if next_value { current_gamut } else { false })
    }
}

/// Compact LittleCMS2 Soft Proofing & Gamut Warning controls under the Emulsion workspace tab.
pub struct SoftProofPanel {
    proof_switch: gtk4::Switch,
    gamut_switch: gtk4::Switch,
    profile_dd: gtk4::DropDown,
    intent_dd: gtk4::DropDown,
    controls_box: gtk4::Box,
    status_label: gtk4::Label,
    profiles: Vec<IccProfileRecord>,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: InspectorCallbacks,
}

impl SoftProofPanel {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: &InspectorCallbacks,
    ) -> Rc<Self> {
        let is_syncing = Rc::new(Cell::new(false));
        let profiles = discover_icc_profiles();

        append_section_heading(container, "SOFT PROOFING");

        let proof_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let proof_lbl = gtk4::Label::new(Some("Soft Proof (Ctrl+Y)"));
        proof_lbl.set_xalign(0.0);
        proof_lbl.set_hexpand(true);
        proof_lbl.add_css_class("slider-name");
        let proof_switch = gtk4::Switch::new();
        proof_switch.set_valign(gtk4::Align::Center);
        proof_row.append(&proof_lbl);
        proof_row.append(&proof_switch);
        container.append(&proof_row);

        let controls_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        let prof_lbl = gtk4::Label::new(Some("Output Profile"));
        prof_lbl.set_xalign(0.0);
        prof_lbl.add_css_class("slider-readout");
        let profile_names: Vec<String> = profiles.iter().map(|p| p.name.clone()).collect();
        let profile_refs: Vec<&str> = profile_names.iter().map(String::as_str).collect();
        let profile_dd = gtk4::DropDown::from_strings(&profile_refs);
        profile_dd.set_hexpand(true);
        controls_box.append(&prof_lbl);
        controls_box.append(&profile_dd);

        let intent_lbl = gtk4::Label::new(Some("Rendering Intent"));
        intent_lbl.set_xalign(0.0);
        intent_lbl.add_css_class("slider-readout");
        let intent_labels: Vec<&str> = PROOF_INTENTS.iter().map(|(_, l)| *l).collect();
        let intent_dd = gtk4::DropDown::from_strings(&intent_labels);
        intent_dd.set_hexpand(true);
        controls_box.append(&intent_lbl);
        controls_box.append(&intent_dd);

        let gamut_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let gamut_lbl = gtk4::Label::new(Some("Gamut Warning (Ctrl+Shift+Y)"));
        gamut_lbl.set_xalign(0.0);
        gamut_lbl.set_hexpand(true);
        gamut_lbl.add_css_class("slider-name");
        let gamut_switch = gtk4::Switch::new();
        gamut_switch.set_valign(gtk4::Align::Center);
        gamut_row.append(&gamut_lbl);
        gamut_row.append(&gamut_switch);
        controls_box.append(&gamut_row);

        let status_label = gtk4::Label::new(None);
        status_label.set_xalign(0.0);
        status_label.set_wrap(true);
        status_label.add_css_class("slider-readout");
        status_label.set_visible(false);

        controls_box.set_visible(false);
        container.append(&controls_box);
        container.append(&status_label);

        let panel = Rc::new(Self {
            proof_switch: proof_switch.clone(),
            gamut_switch: gamut_switch.clone(),
            profile_dd: profile_dd.clone(),
            intent_dd: intent_dd.clone(),
            controls_box,
            status_label,
            profiles,
            is_syncing,
            state,
            callbacks: InspectorCallbacks {
                on_redraw: Rc::clone(&callbacks.on_redraw),
                on_effects: Rc::clone(&callbacks.on_effects),
                on_history_ui: Rc::clone(&callbacks.on_history_ui),
            },
        });

        let pw_p = Rc::downgrade(&panel);
        proof_switch.connect_state_set(move |_sw, enabled| {
            if let Some(p) = pw_p.upgrade() {
                if !p.is_syncing.get() {
                    p.set_soft_proof_enabled(enabled);
                }
            }
            gtk4::glib::Propagation::Proceed
        });

        let pw_g = Rc::downgrade(&panel);
        gamut_switch.connect_state_set(move |_sw, enabled| {
            if let Some(p) = pw_g.upgrade() {
                if !p.is_syncing.get() {
                    p.set_gamut_warning_enabled(enabled);
                }
            }
            gtk4::glib::Propagation::Proceed
        });

        let pw_prof = Rc::downgrade(&panel);
        profile_dd.connect_selected_notify(move |dd| {
            if let Some(p) = pw_prof.upgrade() {
                if !p.is_syncing.get() {
                    if let Some(rec) = p.profiles.get(dd.selected() as usize) {
                        p.select_profile(rec.id.clone());
                    }
                }
            }
        });

        let pw_int = Rc::downgrade(&panel);
        intent_dd.connect_selected_notify(move |dd| {
            if let Some(p) = pw_int.upgrade() {
                if !p.is_syncing.get() {
                    if let Some(&(intent, _)) = PROOF_INTENTS.get(dd.selected() as usize) {
                        p.select_intent(intent);
                    }
                }
            }
        });

        panel.sync_from_state();
        panel
    }

    pub fn set_soft_proof_enabled(self: &Rc<Self>, enabled: bool) {
        {
            let mut st = self.state.borrow_mut();
            let (proof, gamut) =
                resolve_soft_proof_toggles(st.soft_proof_enabled, st.gamut_warning_enabled, enabled, false);
            st.soft_proof_enabled = proof;
            st.gamut_warning_enabled = gamut;
        }
        self.sync_from_state();
        if enabled {
            self.ensure_lut_compiled();
        } else {
            (self.callbacks.on_redraw)();
        }
    }

    pub fn set_gamut_warning_enabled(self: &Rc<Self>, enabled: bool) {
        {
            let mut st = self.state.borrow_mut();
            let (proof, gamut) =
                resolve_soft_proof_toggles(st.soft_proof_enabled, st.gamut_warning_enabled, enabled, true);
            st.soft_proof_enabled = proof;
            st.gamut_warning_enabled = gamut;
        }
        self.sync_from_state();
        if enabled {
            self.ensure_lut_compiled();
        } else {
            (self.callbacks.on_redraw)();
        }
    }

    fn select_profile(self: &Rc<Self>, profile_id: String) {
        {
            let mut st = self.state.borrow_mut();
            st.soft_proof_profile_id = profile_id;
        }
        self.ensure_lut_compiled();
    }

    fn select_intent(self: &Rc<Self>, intent: ProofIntent) {
        {
            let mut st = self.state.borrow_mut();
            st.soft_proof_intent = intent;
        }
        self.ensure_lut_compiled();
    }

    /// Ensures the active `(profile_id, intent)` LittleCMS2 33³ proof LUT is compiled off-thread.
    pub fn ensure_lut_compiled(self: &Rc<Self>) {
        let (needs_build, req_id, profile_id, intent) = {
            let mut st = self.state.borrow_mut();
            let cached_match = st
                .soft_proof_lut
                .as_ref()
                .is_some_and(|(id, i, _, _)| id == &st.soft_proof_profile_id && *i == st.soft_proof_intent);
            if cached_match {
                (false, 0, String::new(), st.soft_proof_intent)
            } else {
                st.soft_proof_request_id = st.soft_proof_request_id.wrapping_add(1);
                (
                    true,
                    st.soft_proof_request_id,
                    st.soft_proof_profile_id.clone(),
                    st.soft_proof_intent,
                )
            }
        };

        if !needs_build {
            self.status_label.set_visible(false);
            (self.callbacks.on_redraw)();
            return;
        }

        self.status_label.set_text("Building proof LUT...");
        self.status_label.set_visible(true);

        let st_chk = Rc::clone(&self.state);
        let st_done = Rc::clone(&self.state);
        let pw_done = Rc::downgrade(self);
        let profile_id_bg = profile_id.clone();

        crate::dialogs::spawn_cancellable_worker(
            move || st_chk.borrow().soft_proof_request_id == req_id,
            move || generate_soft_proof_lut(&profile_id_bg, intent, false, false, 33),
            move |res| {
                let Some(panel) = pw_done.upgrade() else {
                    return;
                };
                match res {
                    Ok(lut) => {
                        {
                            let mut st = st_done.borrow_mut();
                            st.soft_proof_lut =
                                Some((profile_id, intent, lut.size, lut.data_rgba32f));
                            st.last_uploaded_proof_key = None;
                        }
                        panel.status_label.set_visible(false);
                        (panel.callbacks.on_redraw)();
                    }
                    Err(err) => {
                        panel.status_label.set_text(&err);
                        panel.status_label.set_visible(true);
                        let mut st = st_done.borrow_mut();
                        st.soft_proof_enabled = false;
                        st.gamut_warning_enabled = false;
                        drop(st);
                        panel.sync_from_state();
                        (panel.callbacks.on_redraw)();
                    }
                }
            },
        );
    }

    pub fn sync_from_state(&self) {
        let (proof_on, gamut_on, prof_id, intent) = {
            let st = self.state.borrow();
            (
                st.soft_proof_enabled,
                st.gamut_warning_enabled,
                st.soft_proof_profile_id.clone(),
                st.soft_proof_intent,
            )
        };
        self.is_syncing.set(true);
        self.proof_switch.set_active(proof_on);
        self.gamut_switch.set_active(gamut_on);
        self.controls_box.set_visible(proof_on);
        if let Some(idx) = self.profiles.iter().position(|p| p.id == prof_id) {
            self.profile_dd.set_selected(idx as u32);
        }
        if let Some(idx) = PROOF_INTENTS.iter().position(|(i, _)| *i == intent) {
            self.intent_dd.set_selected(idx as u32);
        }
        self.is_syncing.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_builtin_icc_profiles() {
        let profiles = discover_icc_profiles();
        assert!(!profiles.is_empty(), "expected at least one built-in ICC profile");
    }

    #[test]
    fn soft_proof_and_gamut_warning_cascade_predictably() {
        assert_eq!(resolve_soft_proof_toggles(false, false, true, false), (true, false));
        assert_eq!(resolve_soft_proof_toggles(true, true, false, false), (false, false));
        assert_eq!(resolve_soft_proof_toggles(false, false, true, true), (true, true));
        assert_eq!(resolve_soft_proof_toggles(true, true, false, true), (true, false));
    }

    #[test]
    fn generates_33_cubed_soft_proof_lut_bytes() {
        let profiles = discover_icc_profiles();
        let first = profiles.first().expect("built-in profile present");
        let lut = generate_soft_proof_lut(&first.id, ProofIntent::RelativeColorimetric, false, false, 33)
            .expect("33^3 proof LUT compiles");
        assert_eq!(lut.size, 33);
        assert_eq!(lut.data_rgba32f.len(), 33 * 33 * 33 * 4 * std::mem::size_of::<f32>());
    }
}
