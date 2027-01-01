use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::AppEffect;
use firstproof_engine::{
    apply_emulsion_archetype, emulsion_catalog, emulsion_description,
    emulsion_formats_for_archetype, enlarger_filter_catalog, format_emulsion_format_history_title,
    format_emulsion_history_title, format_enlarger_filter_history_title,
    format_print_media_history_title, format_remjet_history_title, has_active_emulsion_edits,
    has_active_print_edits, is_monochrome_active, print_media_catalog, print_media_description,
    remjet_backing_catalog, reset_emulsion_edits, reset_print_media_edits, slider_spec,
    AdjustmentId, EditSettings, EmulsionArchetype, EmulsionCatalogEntry, EmulsionFormatEntry,
    EmulsionGrainMode, EnlargerFilterEntry, PrintMediaCatalogEntry, PrintMediaMode,
    RemjetBackingEntry,
};
use gtk4::glib;
use gtk4::prelude::*;

use super::inspector::controls::{append_section_heading, build_slider_row, SliderRow};
use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;

/// Emulsion & Darkroom Print Media workspace tab matching macOS `EmulsionWorkspaceView`.
pub struct EmulsionPanel {
    archetypes: Vec<EmulsionCatalogEntry>,
    film_formats: Vec<EmulsionFormatEntry>,
    instant_formats: Vec<EmulsionFormatEntry>,
    remjet_modes: Vec<RemjetBackingEntry>,
    print_media: Vec<PrintMediaCatalogEntry>,
    enlarger_filters: Vec<EnlargerFilterEntry>,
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

        let archetypes = emulsion_catalog();
        let film_formats = emulsion_formats_for_archetype(EmulsionArchetype::None);
        let instant_formats =
            emulsion_formats_for_archetype(EmulsionArchetype::CambridgeDiffusion100);
        let remjet_modes = remjet_backing_catalog();
        let print_media = print_media_catalog();
        let enlarger_filters = enlarger_filter_catalog();

        // --- SECTION 1: RECORDING EMULSION ---
        let (em_hdr, reset_emulsion_btn) =
            build_section_header_with_reset("RECORDING EMULSION", "Reset Recording Emulsion");
        container.append(&em_hdr);

        append_caption(container, "Film Stock Archetype");
        let archetype_labels: Vec<&str> = archetypes.iter().map(|e| e.picker_label.as_str()).collect();
        let archetype_dd = gtk4::DropDown::from_strings(&archetype_labels);
        container.append(&archetype_dd);

        let (emulsion_desc_card, emulsion_desc_lbl) = build_description_card();
        container.append(&emulsion_desc_card);

        let emulsion_active_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let format_lbl = gtk4::Label::new(Some("Film Format Gate"));
        format_lbl.set_xalign(0.0);
        format_lbl.add_css_class("slider-readout");
        emulsion_active_box.append(&format_lbl);

        let film_fmt_labels: Vec<&str> = film_formats.iter().map(|e| e.label.as_str()).collect();
        let film_format_dd = gtk4::DropDown::from_strings(&film_fmt_labels);
        emulsion_active_box.append(&film_format_dd);

        let inst_fmt_labels: Vec<&str> = instant_formats.iter().map(|e| e.label.as_str()).collect();
        let instant_format_dd = gtk4::DropDown::from_strings(&inst_fmt_labels);
        instant_format_dd.set_visible(false);
        emulsion_active_box.append(&instant_format_dd);

        let remjet_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        append_caption(&remjet_box, "Carbon Rem-Jet Backing");
        let remjet_labels: Vec<&str> = remjet_modes.iter().map(|e| e.label.as_str()).collect();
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
        let print_labels: Vec<&str> = print_media.iter().map(|e| e.picker_label.as_str()).collect();
        let print_media_dd = gtk4::DropDown::from_strings(&print_labels);
        container.append(&print_media_dd);

        let (print_desc_card, print_desc_lbl) = build_description_card();
        container.append(&print_desc_card);

        let enlarger_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        enlarger_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        append_section_heading(&enlarger_box, "ENLARGER SPECTRAL FILTRATION");
        let enl_labels: Vec<&str> = enlarger_filters.iter().map(|e| e.label.as_str()).collect();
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
            archetypes,
            film_formats,
            instant_formats,
            remjet_modes,
            print_media,
            enlarger_filters,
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
                p.commit_edit("Reset Recording Emulsion", reset_emulsion_edits);
            }
        });

        let pw = Rc::downgrade(self);
        archetype_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            let Some(entry) = p.archetypes.get(dd.selected() as usize) else {
                return;
            };
            let arch = entry.archetype;
            let label = format_emulsion_history_title(arch);
            p.commit_edit(&label, |e| apply_emulsion_archetype(e, arch));
        });

        let pw = Rc::downgrade(self);
        film_format_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(entry) = p.film_formats.get(dd.selected() as usize) {
                let fmt = entry.format;
                let arch = p.state.borrow().session.edits.emulsion_archetype;
                let label = format_emulsion_format_history_title(arch, fmt);
                p.commit_edit(&label, |e| e.emulsion_format = fmt);
            }
        });

        let pw = Rc::downgrade(self);
        instant_format_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(entry) = p.instant_formats.get(dd.selected() as usize) {
                let fmt = entry.format;
                let arch = p.state.borrow().session.edits.emulsion_archetype;
                let label = format_emulsion_format_history_title(arch, fmt);
                p.commit_edit(&label, |e| e.emulsion_format = fmt);
            }
        });

        let pw = Rc::downgrade(self);
        remjet_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(entry) = p.remjet_modes.get(dd.selected() as usize) {
                let mode = entry.mode;
                let label = format_remjet_history_title(mode);
                p.commit_edit(&label, |e| e.remjet_backing = mode);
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
            p.commit_edit(label, |e| e.emulsion_grain_mode = mode);
            glib::Propagation::Proceed
        });

        let pw = Rc::downgrade(self);
        reset_print_btn.connect_clicked(move |_| {
            if let Some(p) = pw.upgrade() {
                p.commit_edit("Reset Print Media", reset_print_media_edits);
            }
        });

        let pw = Rc::downgrade(self);
        print_media_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(entry) = p.print_media.get(dd.selected() as usize) {
                let media = entry.media;
                let label = format_print_media_history_title(media);
                p.commit_edit(&label, |e| e.print_media = media);
            }
        });

        let pw = Rc::downgrade(self);
        enlarger_dd.connect_selected_notify(move |dd| {
            let Some(p) = pw.upgrade() else { return };
            if p.is_syncing.get() {
                return;
            }
            if let Some(entry) = p.enlarger_filters.get(dd.selected() as usize) {
                let flt = entry.filter;
                let label = format_enlarger_filter_history_title(flt);
                p.commit_edit(&label, |e| e.enlarger_filter = flt);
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
        let is_mono = is_monochrome_active(e.emulsion_archetype, e.print_media);

        self.is_syncing.set(true);
        self.reset_emulsion_btn
            .set_sensitive(has_active_emulsion_edits(&e));
        self.reset_print_btn
            .set_sensitive(has_active_print_edits(&e));

        if let Some(idx) = self
            .archetypes
            .iter()
            .position(|entry| entry.archetype == e.emulsion_archetype)
        {
            self.archetype_dd.set_selected(idx as u32);
        }
        if let Some(idx) = self
            .film_formats
            .iter()
            .position(|entry| entry.format == e.emulsion_format)
        {
            self.film_format_dd.set_selected(idx as u32);
        }
        if let Some(idx) = self
            .instant_formats
            .iter()
            .position(|entry| entry.format == e.emulsion_format)
        {
            self.instant_format_dd.set_selected(idx as u32);
        }
        if let Some(idx) = self
            .remjet_modes
            .iter()
            .position(|entry| entry.mode == e.remjet_backing)
        {
            self.remjet_dd.set_selected(idx as u32);
        }
        if let Some(idx) = self
            .print_media
            .iter()
            .position(|entry| entry.media == e.print_media)
        {
            self.print_media_dd.set_selected(idx as u32);
        }
        if let Some(idx) = self
            .enlarger_filters
            .iter()
            .position(|entry| entry.filter == e.enlarger_filter)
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
            .set_text(print_media_description(e.print_media));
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
