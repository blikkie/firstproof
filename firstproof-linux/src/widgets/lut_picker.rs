use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_core::lut::{discover_global_luts, import_global_lut, LutRecord};
use firstproof_engine::{slider_spec, AdjustmentId};
use gtk4::gio;
use gtk4::prelude::*;

use super::inspector::controls::{append_section_heading, build_slider_row, SliderRow};
use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;

/// Global 3D `.cube` LUT selector, importer, and conditional strength slider for the Emulsion tab.
pub struct LutPickerWidget {
    dropdown: gtk4::DropDown,
    entries: RefCell<Vec<LutRecord>>,
    strength_box: gtk4::Box,
    strength_row: SliderRow,
    is_syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: InspectorCallbacks,
}

impl LutPickerWidget {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: &InspectorCallbacks,
    ) -> Rc<Self> {
        let is_syncing = Rc::new(Cell::new(false));

        let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        append_section_heading(&hdr, "LOOK & 3D LUT");
        let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        hdr.append(&spacer);
        let import_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        import_btn.add_css_class("flat");
        import_btn.set_tooltip_text(Some("Import a .cube 3D LUT into your global library"));
        hdr.append(&import_btn);
        container.append(&hdr);

        let initial_entries = discover_global_luts();
        let list = build_string_list(&initial_entries);
        let dropdown = gtk4::DropDown::new(Some(list), None::<gtk4::Expression>);
        container.append(&dropdown);

        let strength_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let spec = slider_spec(AdjustmentId::LutIntensity);
        let strength_row = build_slider_row(&strength_box, &spec, &is_syncing, &state, callbacks);
        strength_box.set_visible(false);
        container.append(&strength_box);

        let widget = Rc::new(Self {
            dropdown: dropdown.clone(),
            entries: RefCell::new(initial_entries),
            strength_box,
            strength_row,
            is_syncing,
            state,
            callbacks: InspectorCallbacks {
                on_redraw: Rc::clone(&callbacks.on_redraw),
                on_effects: Rc::clone(&callbacks.on_effects),
                on_history_ui: Rc::clone(&callbacks.on_history_ui),
            },
        });

        let ww = Rc::downgrade(&widget);
        dropdown.connect_selected_notify(move |dd| {
            let Some(w) = ww.upgrade() else { return };
            if w.is_syncing.get() {
                return;
            }
            let sel = dd.selected() as usize;
            let next_name = if sel == 0 {
                None
            } else {
                w.entries
                    .borrow()
                    .get(sel - 1)
                    .map(|rec| rec.file_path.clone())
            };
            w.apply_lut_selection(next_name);
        });

        let ww_imp = Rc::downgrade(&widget);
        import_btn.connect_clicked(move |btn| {
            let Some(parent) = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) else {
                return;
            };
            let filter = gtk4::FileFilter::new();
            filter.set_name(Some("3D LUT Files (*.cube)"));
            filter.add_pattern("*.cube");
            filter.add_pattern("*.CUBE");
            let filters = gio::ListStore::new::<gtk4::FileFilter>();
            filters.append(&filter);

            let dialog = gtk4::FileDialog::builder()
                .title("Import 3D .cube LUT")
                .filters(&filters)
                .default_filter(&filter)
                .build();
            let ww_res = ww_imp.clone();
            dialog.open(Some(&parent), None::<&gio::Cancellable>, move |res| {
                let Ok(file) = res else { return };
                let Some(path) = file.path() else { return };
                let Some(w) = ww_res.upgrade() else { return };
                match import_global_lut(&path.to_string_lossy()) {
                    Ok(record) => {
                        w.refresh_entries();
                        w.apply_lut_selection(Some(record.file_path));
                    }
                    Err(err) => {
                        eprintln!("firstproof-linux: LUT import failed: {err}");
                    }
                }
            });
        });

        widget.sync_from_current();
        widget
    }

    fn refresh_entries(&self) {
        let next = discover_global_luts();
        let list = build_string_list(&next);
        self.is_syncing.set(true);
        *self.entries.borrow_mut() = next;
        self.dropdown.set_model(Some(&list));
        self.is_syncing.set(false);
    }

    fn apply_lut_selection(&self, next_name: Option<String>) {
        let label = match next_name {
            Some(_) => "Apply 3D LUT",
            None => "Clear 3D LUT",
        };
        let effects = {
            let mut st = self.state.borrow_mut();
            let mut next = st.session.edits.clone();
            next.lut_name = next_name;
            if next.lut_name.is_some() && next.lut_intensity <= 0.001 {
                next.lut_intensity = 1.0;
            }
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
        let (lut_name, norm, readout) = {
            let st = self.state.borrow();
            (
                st.session.edits.lut_name.clone(),
                st.session.slider_norm(AdjustmentId::LutIntensity),
                st.session.slider_readout(AdjustmentId::LutIntensity),
            )
        };
        let selected_idx = match lut_name.as_deref() {
            Some(name) if !name.is_empty() => self
                .entries
                .borrow()
                .iter()
                .position(|r| r.file_path == name || r.title == name || r.id == name)
                .map(|i| (i + 1) as u32)
                .unwrap_or(0),
            _ => 0,
        };
        let has_lut = selected_idx > 0;

        self.is_syncing.set(true);
        self.dropdown.set_selected(selected_idx);
        self.strength_row.scale.set_value(norm);
        self.strength_row.readout.set_text(&readout);
        self.is_syncing.set(false);
        self.strength_box.set_visible(has_lut);
    }
}

fn build_string_list(entries: &[LutRecord]) -> gtk4::StringList {
    let mut labels: Vec<&str> = Vec::with_capacity(entries.len() + 1);
    labels.push("None (Bypass)");
    for rec in entries {
        labels.push(&rec.title);
    }
    gtk4::StringList::new(&labels)
}
