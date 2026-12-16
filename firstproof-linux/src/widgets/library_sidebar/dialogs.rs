use std::cell::RefCell;
use std::rc::Rc;

use firstproof_engine::catalog::{
    EqualityOp, MatchMode, NumericOp, PredicateRule, SmartAlbumQuery, StringMatchOp,
};
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::catalog::{create_manual_album, save_smart_album_rule};
use crate::state::DarkroomAppState;

pub(super) fn prompt_new_album(
    parent_window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_changed: &Rc<dyn Fn()>,
) {
    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some("Album name"));
    let dialog = adw::AlertDialog::builder()
        .heading("New Manual Album")
        .body("Create a custom collection with drag-and-drop sequence ordering.")
        .build();
    dialog.set_extra_child(Some(&entry));
    dialog.add_responses(&[("cancel", "Cancel"), ("create", "Create")]);
    dialog.set_default_response(Some("create"));
    dialog.set_response_appearance("create", adw::ResponseAppearance::Suggested);

    let st_ref = Rc::clone(state);
    let cb = Rc::clone(on_changed);
    dialog.connect_response(None, move |_dlg, resp| {
        if resp != "create" {
            return;
        }
        let name = entry.text().to_string();
        let created = {
            let mut st = st_ref.borrow_mut();
            match create_manual_album(st.db.as_ref(), &name) {
                Ok(album) => {
                    st.albums.push(album);
                    true
                }
                Err(err) => {
                    eprintln!("firstproof-linux: album creation failed: {err}");
                    false
                }
            }
        };
        if created {
            cb();
        }
    });
    dialog.present(Some(parent_window));
}

pub(super) fn prompt_new_smart_album(
    parent_window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_changed: &Rc<dyn Fn()>,
) {
    let box_ui = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    let name_entry = gtk4::Entry::new();
    name_entry.set_placeholder_text(Some("Smart album name"));
    let min_rating = gtk4::DropDown::from_strings(&["Any ★", "3★+", "4★+", "5★"]);
    let raw_check = gtk4::CheckButton::with_label("RAW negatives only");
    let cam_entry = gtk4::Entry::new();
    cam_entry.set_placeholder_text(Some("Camera contains (optional)"));
    box_ui.append(&name_entry);
    box_ui.append(&min_rating);
    box_ui.append(&raw_check);
    box_ui.append(&cam_entry);

    let dialog = adw::AlertDialog::builder()
        .heading("New Smart Album")
        .body("Matches photos automatically across SQLite & in-memory predicates.")
        .build();
    dialog.set_extra_child(Some(&box_ui));
    dialog.add_responses(&[("cancel", "Cancel"), ("save", "Save")]);
    dialog.set_default_response(Some("save"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);

    let st_ref = Rc::clone(state);
    let cb = Rc::clone(on_changed);
    dialog.connect_response(None, move |_dlg, resp| {
        if resp != "save" {
            return;
        }
        let mut rules = Vec::new();
        let min_r = match min_rating.selected() {
            1 => 3,
            2 => 4,
            3 => 5,
            _ => 0,
        };
        if min_r > 0 {
            rules.push(PredicateRule::Rating {
                op: NumericOp::Gte,
                value: min_r,
            });
        }
        if raw_check.is_active() {
            rules.push(PredicateRule::RawOnly { value: true });
        }
        let cam = cam_entry.text().trim().to_string();
        if !cam.is_empty() {
            rules.push(PredicateRule::Camera {
                op: StringMatchOp::Contains,
                value: cam,
            });
        }
        if rules.is_empty() {
            rules.push(PredicateRule::Status {
                op: EqualityOp::Is,
                value: "Pick".to_string(),
            });
        }

        let query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules,
        };
        let name = name_entry.text().to_string();
        let saved = {
            let mut st = st_ref.borrow_mut();
            match save_smart_album_rule(st.db.as_ref(), None, &name, &query) {
                Ok(rec) => {
                    st.smart_albums.push(rec);
                    true
                }
                Err(err) => {
                    eprintln!("firstproof-linux: smart album save failed: {err}");
                    false
                }
            }
        };
        if saved {
            cb();
        }
    });
    dialog.present(Some(parent_window));
}

pub(super) fn append_section_box(
    parent: &gtk4::Box,
    heading: &str,
    trailing_btn: Option<&gtk4::Button>,
) -> gtk4::Box {
    parent.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let title = gtk4::Label::new(Some(heading));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.add_css_class("inspector-section-title");
    hdr.append(&title);
    if let Some(btn) = trailing_btn {
        hdr.append(btn);
    }
    parent.append(&hdr);

    let section = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    parent.append(&section);
    section
}

pub(super) fn make_sidebar_btn(label: &str, count: Option<u32>, active: bool) -> gtk4::Button {
    let btn = gtk4::Button::new();
    btn.add_css_class("flat");
    btn.add_css_class("sidebar-nav-btn");
    if active {
        btn.add_css_class("sidebar-nav-btn-active");
    }
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let text_lbl = gtk4::Label::new(Some(label));
    text_lbl.set_xalign(0.0);
    text_lbl.set_hexpand(true);
    text_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    row.append(&text_lbl);
    if let Some(c) = count {
        let count_lbl = gtk4::Label::new(Some(&c.to_string()));
        count_lbl.add_css_class("slider-readout");
        row.append(&count_lbl);
    }
    btn.set_child(Some(&row));
    btn
}

pub(super) fn append_muted_note(container: &gtk4::Box, text: &str) {
    let lbl = gtk4::Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.add_css_class("slider-readout");
    lbl.set_margin_start(8);
    container.append(&lbl);
}

pub(super) fn clear_box(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

pub(super) fn clear_status_filter(st: &mut DarkroomAppState) {
    if st.library.filter().status_filter.is_some() {
        let mut f = st.library.filter().clone();
        f.status_filter = None;
        st.library.set_filter(f);
    }
}
