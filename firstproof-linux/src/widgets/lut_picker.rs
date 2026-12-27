use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{cascade_lut_deletion, cascade_lut_rename, lut_matches_reference};
use firstproof_core::lut::{
    delete_global_lut, discover_global_luts, import_global_lut, rename_global_lut, LutRecord,
};
use firstproof_engine::{slider_spec, AdjustmentId};
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::inspector::controls::{append_section_heading, build_slider_row, SliderRow};
use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;
use crate::workspace::save_workspace_preferences;

/// Global 3D `.cube` LUT selector, importer, rename/delete controls, and conditional strength slider.
pub struct LutPickerWidget {
    dropdown: gtk4::DropDown,
    entries: RefCell<Vec<LutRecord>>,
    import_btn: gtk4::Button,
    rename_btn: gtk4::Button,
    delete_btn: gtk4::Button,
    status_label: gtk4::Label,
    busy: Cell<bool>,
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
        let rename_btn = gtk4::Button::from_icon_name("document-edit-symbolic");
        rename_btn.add_css_class("flat");
        rename_btn.set_tooltip_text(Some("Rename selected 3D LUT"));
        rename_btn.set_sensitive(false);
        let delete_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
        delete_btn.add_css_class("flat");
        delete_btn.set_tooltip_text(Some("Delete selected 3D LUT from library"));
        delete_btn.set_sensitive(false);
        let import_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        import_btn.add_css_class("flat");
        import_btn.set_tooltip_text(Some("Import a .cube 3D LUT into your global library"));
        hdr.append(&rename_btn);
        hdr.append(&delete_btn);
        hdr.append(&import_btn);
        container.append(&hdr);

        let initial_entries = discover_global_luts();
        let list = build_string_list(&initial_entries);
        let dropdown = gtk4::DropDown::new(Some(list), None::<gtk4::Expression>);
        container.append(&dropdown);

        let status_label = gtk4::Label::new(None);
        status_label.set_xalign(0.0);
        status_label.set_wrap(true);
        status_label.add_css_class("slider-readout");
        status_label.set_visible(false);
        container.append(&status_label);

        let strength_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let spec = slider_spec(AdjustmentId::LutIntensity);
        let strength_row = build_slider_row(&strength_box, &spec, &is_syncing, &state, callbacks);
        strength_box.set_visible(false);
        container.append(&strength_box);

        let widget = Rc::new(Self {
            dropdown: dropdown.clone(),
            entries: RefCell::new(initial_entries),
            import_btn: import_btn.clone(),
            rename_btn: rename_btn.clone(),
            delete_btn: delete_btn.clone(),
            status_label,
            busy: Cell::new(false),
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
                .modal(true)
                .filters(&filters)
                .default_filter(&filter)
                .build();
            let ww_res = ww_imp.clone();
            dialog.open(Some(&parent), None::<&gio::Cancellable>, move |res| {
                let ww_err = ww_res.clone();
                crate::dialogs::handle_dialog_result(
                    res,
                    move |path| {
                        let Some(w) = ww_res.upgrade() else { return };
                        w.set_busy(true, Some("Importing 3D LUT…"));
                        let path_str = path.to_string_lossy().to_string();
                        let ww_done = Rc::downgrade(&w);
                        crate::dialogs::spawn_cancellable_worker(
                            || true,
                            move || {
                                let record = import_global_lut(&path_str)?;
                                let entries = discover_global_luts();
                                Ok((record, entries))
                            },
                            move |result| {
                                let Some(w) = ww_done.upgrade() else { return };
                                match result {
                                    Ok((record, entries)) => {
                                        w.apply_entries(entries);
                                        w.set_busy(false, None);
                                        w.apply_lut_selection(Some(record.file_path));
                                    }
                                    Err(err) => {
                                        w.set_busy(false, None);
                                        w.status_label.set_text(&err);
                                        w.status_label.set_visible(true);
                                    }
                                }
                            },
                        );
                    },
                    move |err| {
                        if let Some(w) = ww_err.upgrade() {
                            w.status_label.set_text(&err);
                            w.status_label.set_visible(true);
                        }
                    },
                );
            });
        });

        let ww_ren = Rc::downgrade(&widget);
        rename_btn.connect_clicked(move |btn| {
            let Some(w) = ww_ren.upgrade() else { return };
            let Some(parent) = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) else {
                return;
            };
            let Some(record) = w.selected_custom_record() else {
                return;
            };
            w.prompt_rename(&parent, record);
        });

        let ww_del = Rc::downgrade(&widget);
        delete_btn.connect_clicked(move |btn| {
            let Some(w) = ww_del.upgrade() else { return };
            let Some(parent) = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) else {
                return;
            };
            let Some(record) = w.selected_custom_record() else {
                return;
            };
            w.prompt_delete(&parent, record);
        });

        widget.sync_from_current();
        widget
    }

    fn selected_custom_record(&self) -> Option<LutRecord> {
        let sel = self.dropdown.selected() as usize;
        if sel == 0 {
            return None;
        }
        self.entries
            .borrow()
            .get(sel - 1)
            .filter(|rec| !rec.is_builtin)
            .cloned()
    }

    fn prompt_rename(self: &Rc<Self>, parent: &gtk4::Window, record: LutRecord) {
        let entry = gtk4::Entry::new();
        entry.set_text(&record.title);
        entry.set_activates_default(true);
        let dialog = adw::AlertDialog::builder()
            .heading("Rename 3D LUT")
            .body("Update the display title and filename in your global LUT library.")
            .build();
        dialog.set_extra_child(Some(&entry));
        dialog.add_responses(&[("cancel", "Cancel"), ("rename", "Rename")]);
        dialog.set_default_response(Some("rename"));
        dialog.set_response_appearance("rename", adw::ResponseAppearance::Suggested);
        let orig_title = record.title.clone();
        let dlg_en = dialog.downgrade();
        entry.connect_changed(move |e| {
            if let Some(d) = dlg_en.upgrade() {
                let t = e.text().trim().to_string();
                d.set_response_enabled("rename", !t.is_empty() && t != orig_title);
            }
        });
        dialog.set_response_enabled("rename", false);

        let ww = Rc::downgrade(self);
        dialog.connect_response(None, move |_dlg, resp| {
            if resp != "rename" {
                return;
            }
            let trimmed = entry.text().trim().to_string();
            if trimmed.is_empty() || trimmed == record.title {
                return;
            }
            let Some(w) = ww.upgrade() else { return };
            w.set_busy(true, Some("Renaming 3D LUT…"));
            let old_record = record.clone();
            let path_bg = record.file_path.clone();
            let ww_done = Rc::downgrade(&w);
            crate::dialogs::spawn_cancellable_worker(
                || true,
                move || {
                    let updated = rename_global_lut(&path_bg, &trimmed)?;
                    let entries = discover_global_luts();
                    Ok((updated, entries))
                },
                move |result| {
                    let Some(w) = ww_done.upgrade() else { return };
                    match result {
                        Ok((updated, entries)) => {
                            w.apply_entries(entries);
                            let renamed_active = {
                                let mut st = w.state.borrow_mut();
                                let active_ref = st.session.edits.lut_name.as_deref();
                                let default_ref = st.workspace_prefs.default_look_lut_name.as_deref();
                                let (n_active, n_default) = cascade_lut_rename(
                                    active_ref,
                                    default_ref,
                                    &old_record.id,
                                    &old_record.title,
                                    &old_record.file_path,
                                    &updated.file_path,
                                );
                                let active_changed = n_active.is_some();
                                if let Some(ref active_path) = n_active {
                                    // Rebind active reference in place so Undo never points to the deleted filename.
                                    st.session.edits.lut_name = Some(active_path.clone());
                                    st.last_uploaded_lut = None;
                                }
                                if let Some(def_path) = n_default {
                                    let intensity = st.workspace_prefs.default_look_lut_intensity;
                                    st.workspace_prefs
                                        .set_default_look_lut(Some(def_path), intensity);
                                    if let Err(err) =
                                        save_workspace_preferences(&st.host, &st.workspace_prefs)
                                    {
                                        eprintln!(
                                            "firstproof-linux: failed to save default LUT preference: {err}"
                                        );
                                    }
                                }
                                active_changed
                            };
                            w.set_busy(false, None);
                            if renamed_active {
                                (w.callbacks.on_redraw)();
                            }
                        }
                        Err(err) => {
                            w.set_busy(false, None);
                            w.status_label.set_text(&err);
                            w.status_label.set_visible(true);
                        }
                    }
                },
            );
        });
        dialog.present(Some(parent));
    }

    fn prompt_delete(self: &Rc<Self>, parent: &gtk4::Window, record: LutRecord) {
        let dialog = adw::AlertDialog::builder()
            .heading("Delete 3D LUT?")
            .body(format!(
                "Remove \"{}\" from your global LUT library. Any active selection or default look using this LUT will be cleared.",
                record.title
            ))
            .build();
        dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
        dialog.set_default_response(Some("cancel"));
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);

        let ww = Rc::downgrade(self);
        dialog.connect_response(None, move |_dlg, resp| {
            if resp != "delete" {
                return;
            }
            let Some(w) = ww.upgrade() else { return };
            w.set_busy(true, Some("Deleting 3D LUT…"));
            let old_record = record.clone();
            let path_bg = record.file_path.clone();
            let ww_done = Rc::downgrade(&w);
            crate::dialogs::spawn_cancellable_worker(
                || true,
                move || {
                    delete_global_lut(&path_bg)?;
                    Ok(discover_global_luts())
                },
                move |result| {
                    let Some(w) = ww_done.upgrade() else { return };
                    match result {
                        Ok(entries) => {
                            w.apply_entries(entries);
                            let clear_active = {
                                let mut st = w.state.borrow_mut();
                                let active_ref = st.session.edits.lut_name.as_deref();
                                let default_ref = st.workspace_prefs.default_look_lut_name.as_deref();
                                let (c_active, c_default) = cascade_lut_deletion(
                                    active_ref,
                                    default_ref,
                                    &old_record.id,
                                    &old_record.title,
                                    &old_record.file_path,
                                );
                                if c_active {
                                    st.last_uploaded_lut = None;
                                }
                                if c_default {
                                    let intensity = st.workspace_prefs.default_look_lut_intensity;
                                    st.workspace_prefs.set_default_look_lut(None, intensity);
                                    if let Err(err) =
                                        save_workspace_preferences(&st.host, &st.workspace_prefs)
                                    {
                                        eprintln!(
                                            "firstproof-linux: failed to save default LUT preference: {err}"
                                        );
                                    }
                                }
                                c_active
                            };
                            w.set_busy(false, None);
                            if clear_active {
                                w.apply_lut_selection(None);
                            }
                        }
                        Err(err) => {
                            w.set_busy(false, None);
                            w.status_label.set_text(&err);
                            w.status_label.set_visible(true);
                        }
                    }
                },
            );
        });
        dialog.present(Some(parent));
    }

    fn set_busy(&self, busy: bool, status: Option<&str>) {
        self.busy.set(busy);
        self.import_btn.set_sensitive(!busy);
        self.dropdown.set_sensitive(!busy);
        if busy {
            self.rename_btn.set_sensitive(false);
            self.delete_btn.set_sensitive(false);
            if let Some(msg) = status {
                self.status_label.set_text(msg);
                self.status_label.set_visible(true);
            }
        } else {
            self.status_label.set_visible(false);
            self.sync_from_current();
        }
    }

    fn apply_entries(&self, next: Vec<LutRecord>) {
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
        let (selected_idx, is_custom) = {
            let entries = self.entries.borrow();
            let pos = entries.iter().position(|r| {
                lut_matches_reference(lut_name.as_deref(), &r.id, &r.title, &r.file_path)
            });
            match pos {
                Some(i) => ((i + 1) as u32, !entries[i].is_builtin),
                None => (0, false),
            }
        };
        let has_lut = selected_idx > 0;

        self.is_syncing.set(true);
        self.dropdown.set_selected(selected_idx);
        self.strength_row.scale.set_value(norm);
        self.strength_row.readout.set_text(&readout);
        self.is_syncing.set(false);
        self.strength_box.set_visible(has_lut);
        let not_busy = !self.busy.get();
        self.rename_btn.set_sensitive(not_busy && is_custom);
        self.delete_btn.set_sensitive(not_busy && is_custom);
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
