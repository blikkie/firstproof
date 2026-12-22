use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::catalog::{create_manual_album, rename_manual_album};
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
    dialog.set_response_enabled("create", false);
    let dlg_en = dialog.downgrade();
    entry.connect_changed(move |e| {
        if let Some(d) = dlg_en.upgrade() {
            d.set_response_enabled("create", !e.text().trim().is_empty());
        }
    });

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

pub(super) fn prompt_rename_album(
    parent_window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
    album_id: i64,
    current_name: &str,
    on_changed: &Rc<dyn Fn()>,
) {
    let entry = gtk4::Entry::new();
    entry.set_text(current_name);
    let dialog = adw::AlertDialog::builder()
        .heading("Rename Album")
        .body("Smart albums referencing this album will update automatically.")
        .build();
    dialog.set_extra_child(Some(&entry));
    dialog.add_responses(&[("cancel", "Cancel"), ("save", "Rename")]);
    dialog.set_default_response(Some("save"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("save", false);
    let dlg_ren = dialog.downgrade();
    let old_chk = current_name.to_string();
    entry.connect_changed(move |e| {
        if let Some(d) = dlg_ren.upgrade() {
            let t = e.text().trim().to_string();
            d.set_response_enabled("save", !t.is_empty() && t != old_chk);
        }
    });

    let st_ref = Rc::clone(state);
    let cb = Rc::clone(on_changed);
    let old_name = current_name.to_string();
    dialog.connect_response(None, move |_dlg, resp| {
        if resp != "save" {
            return;
        }
        let next_name = entry.text().trim().to_string();
        if next_name.is_empty() || next_name == old_name {
            return;
        }
        let ok = {
            let mut st = st_ref.borrow_mut();
            match rename_manual_album(st.db.as_ref(), album_id, &next_name) {
                Ok(updated) => {
                    if let Some(slot) = st.albums.iter_mut().find(|a| a.id == album_id) {
                        *slot = updated;
                    }
                    if matches!(st.library.scope(), firstproof_app_core::LibraryScope::ManualAlbum { name } if name == &old_name)
                    {
                        st.library.set_scope(firstproof_app_core::LibraryScope::ManualAlbum {
                            name: next_name.clone(),
                        });
                    }
                    true
                }
                Err(err) => {
                    eprintln!("firstproof-linux: album rename failed: {err}");
                    false
                }
            }
        };
        if ok {
            cb();
        }
    });
    dialog.present(Some(parent_window));
}

pub(super) fn attach_context_popover(
    widget: &impl IsA<gtk4::Widget>,
    items: Vec<(&'static str, Box<dyn Fn()>)>,
) {
    let pop = gtk4::Popover::new();
    pop.set_has_arrow(false);
    pop.set_parent(widget);
    let menu_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    menu_box.set_margin_top(4);
    menu_box.set_margin_bottom(4);
    menu_box.set_margin_start(4);
    menu_box.set_margin_end(4);
    for (label, action) in items {
        let btn = gtk4::Button::with_label(label);
        btn.add_css_class("flat");
        if let Some(child) = btn.child().and_downcast::<gtk4::Label>() {
            child.set_xalign(0.0);
        }
        let pop_w = pop.downgrade();
        btn.connect_clicked(move |_| {
            if let Some(p) = pop_w.upgrade() {
                p.popdown();
            }
            action();
        });
        menu_box.append(&btn);
    }
    pop.set_child(Some(&menu_box));

    let click = gtk4::GestureClick::new();
    click.set_button(3);
    let pop_c = pop.downgrade();
    click.connect_pressed(move |_g, _n, x, y| {
        if let Some(p) = pop_c.upgrade() {
            let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            p.set_pointing_to(Some(&rect));
            p.popup();
        }
    });
    widget.add_controller(click);
    let pop_d = pop.downgrade();
    widget.connect_destroy(move |_| {
        if let Some(p) = pop_d.upgrade() {
            p.unparent();
        }
    });
}

pub(super) fn attach_album_drop_target(
    row: &gtk4::Box,
    state: &Rc<RefCell<DarkroomAppState>>,
    album_id: i64,
    album_name: String,
    on_add: &Rc<dyn Fn(i64, String)>,
) {
    let drop = gtk4::DropTarget::new(
        String::static_type(),
        gtk4::gdk::DragAction::COPY | gtk4::gdk::DragAction::MOVE,
    );
    let st_drop = Rc::clone(state);
    let cb_drop = Rc::clone(on_add);
    drop.connect_drop(move |_t, val, _x, _y| {
        let Ok(path) = val.get::<String>() else {
            return false;
        };
        if path.is_empty() {
            return false;
        }
        {
            let mut st = st_drop.borrow_mut();
            if !st.library.selected_paths().contains(&path) {
                st.library.select_single(&path);
            }
        }
        cb_drop(album_id, album_name.clone());
        true
    });
    row.add_controller(drop);
}

pub(super) fn attach_manual_album_menu(
    row: &gtk4::Box,
    parent_window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
    album_id: i64,
    album_name: &str,
    on_add: &Rc<dyn Fn(i64, String)>,
    on_changed: &Rc<dyn Fn()>,
) {
    let pw = parent_window.clone();
    let st_r = Rc::clone(state);
    let cb_r = Rc::clone(on_changed);
    let name_r = album_name.to_string();
    let cb_a = Rc::clone(on_add);
    let name_a = album_name.to_string();
    let st_d = Rc::clone(state);
    let cb_d = Rc::clone(on_changed);
    attach_context_popover(
        row,
        vec![
            (
                "Rename\u{2026}",
                Box::new(move || prompt_rename_album(&pw, &st_r, album_id, &name_r, &cb_r)),
            ),
            (
                "Add Selected Photos",
                Box::new(move || cb_a(album_id, name_a.clone())),
            ),
            (
                "Delete Album",
                Box::new(move || {
                    let deleted = {
                        let mut st = st_d.borrow_mut();
                        match crate::catalog::delete_manual_album(st.db.as_ref(), album_id) {
                            Ok(()) => {
                                let removed_name = st
                                    .albums
                                    .iter()
                                    .find(|a| a.id == album_id)
                                    .map(|a| a.name.clone());
                                st.albums.retain(|a| a.id != album_id);
                                if let Some(ref rname) = removed_name {
                                    if matches!(
                                        st.library.scope(),
                                        firstproof_app_core::LibraryScope::ManualAlbum { name } if name == rname
                                    ) {
                                        st.library
                                            .set_scope(firstproof_app_core::LibraryScope::AllPhotos);
                                    }
                                }
                                true
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: album delete failed: {err}");
                                false
                            }
                        }
                    };
                    if deleted {
                        cb_d();
                    }
                }),
            ),
        ],
    );
}

pub(super) fn attach_smart_album_menu(
    row: &gtk4::Box,
    parent_window: &adw::ApplicationWindow,
    state: &Rc<RefCell<DarkroomAppState>>,
    rec: &firstproof_engine::catalog::SmartAlbumRecord,
    on_changed: &Rc<dyn Fn()>,
) {
    let pw = parent_window.clone();
    let st_e = Rc::clone(state);
    let rec_e = rec.clone();
    let cb_e = Rc::clone(on_changed);
    let st_dup = Rc::clone(state);
    let rec_dup = rec.clone();
    let cb_dup = Rc::clone(on_changed);
    let st_d = Rc::clone(state);
    let sid = rec.id;
    let cb_d = Rc::clone(on_changed);
    attach_context_popover(
        row,
        vec![
            (
                "Edit\u{2026}",
                Box::new(move || {
                    super::smart_album_dialog::prompt_smart_album_editor(
                        &pw,
                        &st_e,
                        Some(&rec_e),
                        &cb_e,
                    );
                }),
            ),
            (
                "Duplicate",
                Box::new(move || {
                    let dup_name = format!("{} Copy", rec_dup.name);
                    let ok = {
                        let mut st = st_dup.borrow_mut();
                        match crate::catalog::save_smart_album_rule(
                            st.db.as_ref(),
                            None,
                            &dup_name,
                            &rec_dup.query,
                        ) {
                            Ok(copy) => {
                                st.smart_albums.push(copy);
                                true
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: smart album duplicate failed: {err}");
                                false
                            }
                        }
                    };
                    if ok {
                        cb_dup();
                    }
                }),
            ),
            (
                "Delete",
                Box::new(move || {
                    let deleted = {
                        let mut st = st_d.borrow_mut();
                        match crate::catalog::delete_smart_album_rule(st.db.as_ref(), sid) {
                            Ok(()) => {
                                st.smart_albums.retain(|s| s.id != sid);
                                if matches!(
                                    st.library.scope(),
                                    firstproof_app_core::LibraryScope::SmartAlbum { id, .. } if *id == sid
                                ) {
                                    st.library
                                        .set_scope(firstproof_app_core::LibraryScope::AllPhotos);
                                }
                                true
                            }
                            Err(err) => {
                                eprintln!("firstproof-linux: smart album delete failed: {err}");
                                false
                            }
                        }
                    };
                    if deleted {
                        cb_d();
                    }
                }),
            ),
        ],
    );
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
