use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

use super::grid_viewport::TileRefs;
use crate::state::DarkroomAppState;

/// Attaches a right-click context popover to a Grid or Filmstrip tile with Open, Culling flags,
/// album removal, guarded Rejects trashing, and native `FileLauncher::open_containing_folder`.
#[allow(clippy::too_many_arguments)]
pub(super) fn attach_tile_context_menu(
    root: &gtk4::Box,
    tile_id: &str,
    bound_tiles: &Rc<RefCell<std::collections::HashMap<String, TileRefs>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_open: &Rc<dyn Fn(String)>,
    on_set_status: &Rc<dyn Fn(String, &'static str)>,
    on_remove_from_album: &Rc<dyn Fn(String)>,
    on_trash_selected_rejects: &Rc<dyn Fn()>,
) {
    let pop = gtk4::Popover::new();
    pop.set_has_arrow(false);
    pop.set_parent(root);
    let menu = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    menu.set_margin_top(4);
    menu.set_margin_bottom(4);
    menu.set_margin_start(4);
    menu.set_margin_end(4);

    let add_item = |label: &str, handler: Box<dyn Fn(String)>| -> gtk4::Button {
        let btn = gtk4::Button::with_label(label);
        btn.add_css_class("flat");
        if let Some(lbl) = btn.child().and_downcast::<gtk4::Label>() {
            lbl.set_xalign(0.0);
        }
        let bt = Rc::downgrade(bound_tiles);
        let id = tile_id.to_string();
        let pop_w = pop.downgrade();
        btn.connect_clicked(move |_| {
            if let Some(p) = pop_w.upgrade() {
                p.popdown();
            }
            let Some(bt_rc) = bt.upgrade() else { return };
            let Some(path) = bt_rc.borrow().get(&id).map(|t| t.path.clone()) else {
                return;
            };
            if !path.is_empty() {
                handler(path);
            }
        });
        menu.append(&btn);
        btn
    };

    let open_cb = Rc::clone(on_open);
    add_item("Open in Detail View", Box::new(move |p| open_cb(p)));
    let pick_cb = Rc::clone(on_set_status);
    add_item("Pick (P)", Box::new(move |p| pick_cb(p, "Pick")));
    let rej_cb = Rc::clone(on_set_status);
    add_item("Reject (X)", Box::new(move |p| rej_cb(p, "Reject")));
    let clr_cb = Rc::clone(on_set_status);
    add_item("Clear Flag (U)", Box::new(move |p| clr_cb(p, "None")));
    let rm_cb = Rc::clone(on_remove_from_album);
    let rm_btn = add_item("Remove from Album", Box::new(move |p| rm_cb(p)));
    rm_btn.set_visible(false);

    let trash_btn = gtk4::Button::with_label("Move Selected Rejects to Trash…");
    trash_btn.add_css_class("flat");
    trash_btn.add_css_class("destructive-action");
    if let Some(lbl) = trash_btn.child().and_downcast::<gtk4::Label>() {
        lbl.set_xalign(0.0);
    }
    let pop_t = pop.downgrade();
    let trash_cb = Rc::clone(on_trash_selected_rejects);
    trash_btn.connect_clicked(move |_| {
        if let Some(p) = pop_t.upgrade() {
            p.popdown();
        }
        trash_cb();
    });
    trash_btn.set_visible(false);
    menu.append(&trash_btn);

    add_item(
        "Reveal in File Manager",
        Box::new(|p| {
            let file = gtk4::gio::File::for_path(&p);
            let launcher = gtk4::FileLauncher::new(Some(&file));
            launcher.open_containing_folder(
                None::<&gtk4::Window>,
                None::<&gtk4::gio::Cancellable>,
                |res| {
                    if let Err(err) = res {
                        eprintln!("firstproof-linux: reveal in file manager failed: {err}");
                    }
                },
            );
        }),
    );

    pop.set_child(Some(&menu));
    let rclick = gtk4::GestureClick::new();
    rclick.set_button(3);
    let pop_c = pop.downgrade();
    let st_c = Rc::clone(state);
    let rm_w = rm_btn.downgrade();
    let trash_w = trash_btn.downgrade();
    rclick.connect_pressed(move |_g, _n, x, y| {
        let (in_manual, can_trash_rejects) = {
            let st = st_c.borrow();
            (
                matches!(
                    st.library.scope(),
                    firstproof_app_core::LibraryScope::ManualAlbum { .. }
                ),
                st.library.is_in_rejects_filter() && st.library.can_trash_selected_rejects(),
            )
        };
        if let Some(btn) = rm_w.upgrade() {
            btn.set_visible(in_manual);
        }
        if let Some(btn) = trash_w.upgrade() {
            btn.set_visible(can_trash_rejects);
        }
        if let Some(p) = pop_c.upgrade() {
            let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            p.set_pointing_to(Some(&rect));
            p.popup();
        }
    });
    root.add_controller(rclick);
    let pop_d = pop.downgrade();
    root.connect_destroy(move |_| {
        if let Some(p) = pop_d.upgrade() {
            p.unparent();
        }
    });
}
