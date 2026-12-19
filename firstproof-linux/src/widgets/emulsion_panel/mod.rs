mod catalog;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::AppEffect;
use firstproof_engine::{
    slider_spec, AdjustmentId, EditSettings, EmulsionArchetype, EmulsionFormat, EmulsionGrainMode,
    EnlargerFilterMode, PrintMediaMode, RemjetBackingMode,
};
use gtk4::glib;
use gtk4::prelude::*;

use self::catalog::{
    emulsion_description, print_archetype_description, EMULSION_ARCHETYPES, ENLARGER_FILTERS,
    FILM_FORMATS, INSTANT_FORMATS, PRINT_MEDIA, REMJET_MODES,
};
use super::inspector::controls::{append_section_heading, build_slider_row, SliderRow};
use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;

/// Emulsion & Darkroom Print Media workspace tab matching macOS `EmulsionWorkspaceView`.
pub struct EmulsionPanel {
    reset_emulsion_btn: gtk4::Button,
    archetype_dd: gtk4::DropDown,
    emulsion_desc_card: gtk4::Box,
    emulsion_desc_lbl: gtk4::Label,
    emulsion_active_box: gtk4::Box,
    format_lbl: gtk4::Label,
    film_format_dd: gtk4::DropDown,
    instant_format_dd: gtk4::DropDown,
    remjet_box: gtk4::Box,
    remjet_dd: gtk4::DropDown,
    grain_switch: gtk4::Switch,
    grain_sliders_box: gtk4::Box,
    reset_print_btn: gtk4::Button,
    print_media_dd: gtk4::DropDown,
    print_desc_card: gtk4::Box,
    print_desc_lbl: gtk4::Label,
    print_passthrough_card: gtk4::Box,
    enlarger_box: gtk4::Box,
    enlarger_dd: gtk4::DropDown,
    print_sliders_box: gtk4::Box,
    process_depth_left_lbl: gtk4::Label,
    process_depth_right_lbl: gtk4::Label,
    rows: Vec<SliderRow>,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: InspectorCallbacks,
}

impl EmulsionPanel {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: &InspectorCallbacks,
    ) -> Rc<Self> {
        let is_syncing = Rc::new(Cell::new(false));
        let mut rows = Vec::new();

        // --- SECTION 1: RECORDING EMULSION ---
        let (em_hdr, reset_emulsion_btn) =
            build_section_header_with_reset("RECORDING EMULSION", "Reset Recording Emulsion");
        container.append(&em_hdr);

        append_caption(container, "Film Stock Archetype");
        let archetype_labels: Vec<&str> = EMULSION_ARCHETYPES.iter().map(|(_, l)| *l).collect();
        let archetype_dd = gtk4::DropDown::from_strings(&archetype_labels);
        container.append(&archetype_dd);

        let (emulsion_desc_card, emulsion_desc_lbl) = build_description_card();
        container.append(&emulsion_desc_card);

        let emulsion_active_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let format_lbl = gtk4::Label::new(Some("Film Format Gate"));
        format_lbl.set_xalign(0.0);
        format_lbl.add_css_class("slider-readout");
        emulsion_active_box.append(&format_lbl);

        let film_fmt_labels: Vec<&str> = FILM_FORMATS.iter().map(|(_, l)| *l).collect();
        let film_format_dd = gtk4::DropDown::from_strings(&film_fmt_labels);
        emulsion_active_box.append(&film_format_dd);

        let inst_fmt_labels: Vec<&str> = INSTANT_FORMATS.iter().map(|(_, l)| *l).collect();
        let instant_format_dd = gtk4::DropDown::from_strings(&inst_fmt_labels);
        instant_format_dd.set_visible(false);
        emulsion_active_box.append(&instant_format_dd);

        let remjet_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        append_caption(&remjet_box, "Carbon Rem-Jet Backing");
        let remjet_labels: Vec<&str> = REMJET_MODES.iter().map(|(_, l)| *l).collect();
        let remjet_dd = gtk4::DropDown::from_strings(&remjet_labels);
        remjet_box.append(&remjet_dd);
        emulsion_active_box.append(&remjet_box);

        let exp_spec = slider_spec(AdjustmentId::EmulsionExposure);
        rows.push(build_slider_row(
            &emulsion_active_box,
            &exp_spec,
            &is_syncing,
            &state,
            callbacks,
        ));
        let (ev_row, _, _) =
            build_scale_legend("-2.0 EV (Pull)", Some("0.0 (Normal)"), "+2.0 EV (Push)");
        emulsion_active_box.append(&ev_row);
        container.append(&emulsion_active_box);

        let grain_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let grain_lbl = gtk4::Label::new(Some("Optical Emulsion Grain"));
        grain_lbl.set_xalign(0.0);
        grain_lbl.set_hexpand(true);
        grain_lbl.add_css_class("slider-name");
        let grain_switch = gtk4::Switch::new();
        grain_switch.set_valign(gtk4::Align::Center);
        grain_row.append(&grain_lbl);
        grain_row.append(&grain_switch);
        container.append(&grain_row);

        let grain_sliders_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        for id in [AdjustmentId::GrainSize, AdjustmentId::GrainAmount] {
            let spec = slider_spec(id);
            rows.push(build_slider_row(
                &grain_sliders_box,
                &spec,
                &is_syncing,
                &state,
                callbacks,
            ));
        }
        container.append(&grain_sliders_box);

        container.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

        // --- SECTION 2: DARKROOM PRINT MEDIA ---
        let (pr_hdr, reset_print_btn) = build_section_header_with_reset(
            "DARKROOM PRINT MEDIA",
            "Reset Darkroom Print Media to Digital Passthrough",
        );
        container.append(&pr_hdr);

        append_caption(container, "Print Medium Archetype");
        let print_labels: Vec<&str> = PRINT_MEDIA.iter().map(|(_, l)| *l).collect();
        let print_media_dd = gtk4::DropDown::from_strings(&print_labels);
        container.append(&print_media_dd);

        let (print_desc_card, print_desc_lbl) = build_description_card();
        container.append(&print_desc_card);

        let enlarger_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        enlarger_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        append_section_heading(&enlarger_box, "ENLARGER SPECTRAL FILTRATION");
        let enl_labels: Vec<&str> = ENLARGER_FILTERS.iter().map(|(_, l)| *l).collect();
        let enlarger_dd = gtk4::DropDown::from_strings(&enl_labels);
        enlarger_box.append(&enlarger_dd);
        append_caption(
            &enlarger_box,
            "Physical optical glass filtration placed in the enlarger light path.",
        );
        container.append(&enlarger_box);

        let print_sliders_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        print_sliders_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        append_section_heading(&print_sliders_box, "DARKROOM ADJUSTMENTS");
        let grade_spec = slider_spec(AdjustmentId::PrintPaperGrade);
        rows.push(build_slider_row(
            &print_sliders_box,
            &grade_spec,
            &is_syncing,
            &state,
            callbacks,
        ));
        let (grade_legend, _, _) =
            build_scale_legend("Grade 0 (Soft)", Some("Grade 2 (Norm)"), "Grade 4 (Hard)");
        print_sliders_box.append(&grade_legend);

        let depth_spec = slider_spec(AdjustmentId::PrintProcessDepth);
        rows.push(build_slider_row(
            &print_sliders_box,
            &depth_spec,
            &is_syncing,
            &state,
            callbacks,
        ));
        let (depth_legend, process_depth_left_lbl, process_depth_right_lbl) =
            build_scale_legend("Base Dye", None, "Full Coupling");
        print_sliders_box.append(&depth_legend);
        container.append(&print_sliders_box);

        let print_passthrough_card = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        print_passthrough_card.add_css_class("photo-header-card");
        let pt_title = gtk4::Label::new(Some("Pure Digital Capture Passthrough"));
        pt_title.set_xalign(0.0);
        pt_title.add_css_class("slider-name");
        let pt_body = gtk4::Label::new(Some(
            "Select a photographic print medium above to emulate chemical darkroom paper sensitometry, optical enlarger filtration, and archival toners.",
        ));
        pt_body.set_xalign(0.0);
        pt_body.set_wrap(true);
        pt_body.add_css_class("slider-readout");
        print_passthrough_card.append(&pt_title);
        print_passthrough_card.append(&pt_body);
        container.append(&print_passthrough_card);

        let panel = Rc::new(Self {
            reset_emulsion_btn: reset_emulsion_btn.clone(),
            archetype_dd: archetype_dd.clone(),
            emulsion_desc_card,
            emulsion_desc_lbl,
            emulsion_active_box,
            format_lbl,
            film_format_dd: film_format_dd.clone(),
            instant_format_dd: instant_format_dd.clone(),
            remjet_box,
            remjet_dd: remjet_dd.clone(),
            grain_switch: grain_switch.clone(),
            grain_sliders_box,
            reset_print_btn: reset_print_btn.clone(),
            print_media_dd: print_media_dd.clone(),
            print_desc_card,
            print_desc_lbl,
            print_passthrough_card,
            enlarger_box,
            enlarger_dd: enlarger_dd.clone(),
            print_sliders_box,
            process_depth_left_lbl,
            process_depth_right_lbl,
            rows,
            is_syncing,
            state,
            callbacks: InspectorCallbacks {
                on_redraw: Rc::clone(&callbacks.on_redraw),
                on_effects: Rc::clone(&callbacks.on_effects),
                on_history_ui: Rc::clone(&callbacks.on_history_ui),
            },
        });

        panel.wire_signals(
            &reset_emulsion_btn,
            &archetype_dd,
            &film_format_dd,
            &instant_format_dd,
            &remjet_dd,
            &grain_switch,
            &reset_print_btn,
            &print_media_dd,
            &enlarger_dd,
        );
        panel.sync_from_current();
        panel
    }

    #[allow(clippy::too_many_arguments)]
    fn wire_signals(
        self: &Rc<Self>,
        reset_emulsion_btn: &gtk4::Button,
        archetype_dd: &gtk4::DropDown,
        film_format_dd: &gtk4::DropDown,
        instant_format_dd: &gtk4::DropDown,
        remjet_dd: &gtk4::DropDown,
        grain_switch: &gtk4::Switch,
        reset_print_btn: &gtk4::Button,
        print_media_dd: &gtk4::DropDown,
        enlarger_dd: &gtk4::DropDown,
    ) {
        let pw = Rc::downgrade(self);
        reset_emulsion_btn.connect_clicked(move |_| {
            if let Some(p) = pw.upgrade() {
                p.commit_edit("Reset Recording Emulsion", |e| {
                    e.emulsion_archetype = EmulsionArchetype::None;
                    e.emulsion_exposure = 0.0;
                    e.remjet_backing = RemjetBackingMode::Intact;
                    e.emulsion_grain_mode = EmulsionGrainMode::Off;
                    e.grain_size = 1.0;
                    e.grain_amount = 1.0;
                });
            }
        });

        let pw = Rc::downgrade(self);
        archetype_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            let Some(&(arch, _)) = EMULSION_ARCHETYPES.get(dd.selected() as usize) else {
                return;
            };
            let label = format!("Emulsion: {}", arch.display_name());
            p.commit_edit(&label, |e| {
                e.emulsion_archetype = arch;
                if arch != EmulsionArchetype::None {
                    let (sz, amt) = arch.calibrated_grain_defaults();
                    e.grain_size = sz;
                    e.grain_amount = amt;
                }
                if arch == EmulsionArchetype::CambridgeDiffusion100
                    && matches!(
                        e.emulsion_format,
                        EmulsionFormat::Super8 | EmulsionFormat::Format16mm
                    )
                {
                    e.emulsion_format = EmulsionFormat::Format35mm;
                }
            });
        });

        let pw = Rc::downgrade(self);
        film_format_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(&(fmt, lbl)) = FILM_FORMATS.get(dd.selected() as usize) {
                p.commit_edit(&format!("Film Format: {lbl}"), |e| {
                    e.emulsion_format = fmt;
                });
            }
        });

        let pw = Rc::downgrade(self);
        instant_format_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(&(fmt, lbl)) = INSTANT_FORMATS.get(dd.selected() as usize) {
                p.commit_edit(&format!("Print Format: {lbl}"), |e| {
                    e.emulsion_format = fmt;
                });
            }
        });

        let pw = Rc::downgrade(self);
        remjet_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(&(mode, lbl)) = REMJET_MODES.get(dd.selected() as usize) {
                p.commit_edit(&format!("Rem-Jet: {lbl}"), |e| {
                    e.remjet_backing = mode;
                });
            }
        });

        let pw = Rc::downgrade(self);
        grain_switch.connect_state_set(move |_sw, enabled| {
            let Some(p) = pw.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if p.is_syncing.get() {
                return glib::Propagation::Proceed;
            }
            let mode = if enabled {
                EmulsionGrainMode::SeedFromSensor
            } else {
                EmulsionGrainMode::Off
            };
            let label = if enabled {
                "Emulsion Grain: Enabled"
            } else {
                "Emulsion Grain: Off"
            };
            p.commit_edit(label, |e| {
                e.emulsion_grain_mode = mode;
            });
            glib::Propagation::Proceed
        });

        let pw = Rc::downgrade(self);
        reset_print_btn.connect_clicked(move |_| {
            if let Some(p) = pw.upgrade() {
                p.commit_edit("Reset Print Media", |e| {
                    e.print_media = PrintMediaMode::None;
                    e.enlarger_filter = EnlargerFilterMode::NeutralPanchromatic;
                    e.print_paper_grade = 0.0;
                    e.print_process_depth = 100.0;
                });
            }
        });

        let pw = Rc::downgrade(self);
        print_media_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(&(media, _)) = PRINT_MEDIA.get(dd.selected() as usize) {
                p.commit_edit(&format!("Print Media: {}", media.display_name()), |e| {
                    e.print_media = media;
                });
            }
        });

        let pw = Rc::downgrade(self);
        enlarger_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(&(flt, lbl)) = ENLARGER_FILTERS.get(dd.selected() as usize) {
                p.commit_edit(&format!("Enlarger Filter: {lbl}"), |e| {
                    e.enlarger_filter = flt;
                });
            }
        });
    }

    fn commit_edit(&self, label: &str, mutate: impl FnOnce(&mut EditSettings)) {
        let effects: Vec<AppEffect> = {
            let mut st = self.state.borrow_mut();
            let mut next = st.session.edits.clone();
            mutate(&mut next);
            st.session.commit_edits(label, next)
        };
        (self.callbacks.on_redraw)();
        if !effects.is_empty() {
            (self.callbacks.on_effects)(effects);
            (self.callbacks.on_history_ui)();
        } else {
            self.sync_from_current();
        }
    }

    pub fn sync_from_current(&self) {
        let (e, values) = {
            let st = self.state.borrow();
            let values: Vec<(f64, String)> = self
                .rows
                .iter()
                .map(|r| (st.session.slider_norm(r.id), st.session.slider_readout(r.id)))
                .collect();
            (st.session.edits.clone(), values)
        };

        let has_emulsion = e.emulsion_archetype != EmulsionArchetype::None;
        let is_instant = e.emulsion_archetype == EmulsionArchetype::CambridgeDiffusion100;
        let is_remjet = e.emulsion_archetype == EmulsionArchetype::RochesterCinema500;
        let grain_on = e.emulsion_grain_mode != EmulsionGrainMode::Off;
        let has_print = e.print_media != PrintMediaMode::None;
        let is_mono = e.print_media.is_monochrome() || e.emulsion_archetype.is_monochrome();

        let has_emulsion_edits = has_emulsion
            || e.emulsion_exposure.abs() > 0.001
            || e.remjet_backing != RemjetBackingMode::Intact
            || grain_on
            || (e.grain_size - 1.0).abs() > 0.001
            || (e.grain_amount - 1.0).abs() > 0.001;
        let has_print_edits = has_print
            || e.enlarger_filter != EnlargerFilterMode::NeutralPanchromatic
            || e.print_paper_grade.abs() > 0.001
            || (e.print_process_depth - 100.0).abs() > 0.001;

        self.is_syncing.set(true);
        self.reset_emulsion_btn.set_sensitive(has_emulsion_edits);
        self.reset_print_btn.set_sensitive(has_print_edits);

        if let Some(idx) = EMULSION_ARCHETYPES
            .iter()
            .position(|(a, _)| *a == e.emulsion_archetype)
        {
            self.archetype_dd.set_selected(idx as u32);
        }
        if let Some(idx) = FILM_FORMATS
            .iter()
            .position(|(f, _)| *f == e.emulsion_format)
        {
            self.film_format_dd.set_selected(idx as u32);
        }
        if let Some(idx) = INSTANT_FORMATS
            .iter()
            .position(|(f, _)| *f == e.emulsion_format)
        {
            self.instant_format_dd.set_selected(idx as u32);
        }
        if let Some(idx) = REMJET_MODES
            .iter()
            .position(|(m, _)| *m == e.remjet_backing)
        {
            self.remjet_dd.set_selected(idx as u32);
        }
        if let Some(idx) = PRINT_MEDIA.iter().position(|(m, _)| *m == e.print_media) {
            self.print_media_dd.set_selected(idx as u32);
        }
        if let Some(idx) = ENLARGER_FILTERS
            .iter()
            .position(|(f, _)| *f == e.enlarger_filter)
        {
            self.enlarger_dd.set_selected(idx as u32);
        }

        self.grain_switch.set_active(grain_on);
        for (row, (norm, text)) in self.rows.iter().zip(values) {
            row.scale.set_value(norm);
            row.readout.set_text(&text);
        }
        self.is_syncing.set(false);

        self.emulsion_desc_lbl
            .set_text(emulsion_description(e.emulsion_archetype));
        self.emulsion_desc_card.set_visible(has_emulsion);
        self.emulsion_active_box.set_visible(has_emulsion);
        self.format_lbl.set_text(if is_instant {
            "Instant Print Format"
        } else {
            "Film Format Gate"
        });
        self.film_format_dd.set_visible(!is_instant);
        self.instant_format_dd.set_visible(is_instant);
        self.remjet_box.set_visible(is_remjet);
        self.grain_sliders_box.set_visible(grain_on);

        self.print_desc_lbl
            .set_text(print_archetype_description(e.print_media));
        self.print_desc_card.set_visible(has_print);
        self.enlarger_box.set_visible(is_mono);
        self.print_sliders_box.set_visible(has_print);
        self.print_passthrough_card.set_visible(!has_print);
        self.process_depth_left_lbl.set_text(if is_mono {
            "Untuned Silver"
        } else {
            "Base Dye"
        });
        self.process_depth_right_lbl.set_text(if is_mono {
            "Archival Toner"
        } else {
            "Full Coupling"
        });
    }
}

fn build_section_header_with_reset(title: &str, tooltip: &str) -> (gtk4::Box, gtk4::Button) {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let lbl = gtk4::Label::new(Some(title));
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);
    lbl.add_css_class("inspector-section-title");
    let reset = gtk4::Button::from_icon_name("edit-undo-symbolic");
    reset.add_css_class("flat");
    reset.set_tooltip_text(Some(tooltip));
    row.append(&lbl);
    row.append(&reset);
    (row, reset)
}

fn append_caption(parent: &gtk4::Box, text: &str) {
    let lbl = gtk4::Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.set_wrap(true);
    lbl.add_css_class("slider-readout");
    parent.append(&lbl);
}

fn build_description_card() -> (gtk4::Box, gtk4::Label) {
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    card.add_css_class("photo-header-card");
    let lbl = gtk4::Label::new(None);
    lbl.set_xalign(0.0);
    lbl.set_wrap(true);
    lbl.add_css_class("slider-readout");
    card.append(&lbl);
    card.set_visible(false);
    (card, lbl)
}

fn build_scale_legend(
    left: &str,
    mid: Option<&str>,
    right: &str,
) -> (gtk4::Box, gtk4::Label, gtk4::Label) {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let l = gtk4::Label::new(Some(left));
    l.set_xalign(0.0);
    l.set_hexpand(true);
    l.add_css_class("slider-readout");
    row.append(&l);
    if let Some(m_txt) = mid {
        let m = gtk4::Label::new(Some(m_txt));
        m.set_hexpand(true);
        m.add_css_class("slider-readout");
        row.append(&m);
    }
    let r = gtk4::Label::new(Some(right));
    r.set_xalign(1.0);
    r.set_hexpand(true);
    r.add_css_class("slider-readout");
    row.append(&r);
    (row, l, r)
}
