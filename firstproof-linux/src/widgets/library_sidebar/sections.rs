use std::cell::RefCell;
use std::rc::Rc;

use firstproof_app_core::LibraryScope;
use firstproof_engine::catalog::SmartAlbumRecord;
use gtk4::prelude::*;
use libadwaita as adw;

use super::dialogs::{attach_smart_album_menu, clear_box, clear_status_filter, delete_smart_album_row, make_sidebar_btn};
use crate::catalog::builtin_smart_albums;
use crate::state::DarkroomAppState;

/// Renders the exact 1★–5★ rating filter buttons with catalog counts from `SidebarCounts`.
pub(super) fn render_exact_ratings_section(
    ratings_box: &gtk4::Box,
    clear_btn: &gtk4::Button,
    counts: &firstproof_app_core::SidebarCounts,
    exact_rating: Option<i32>,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_library_changed: &Rc<dyn Fn()>,
) {
    clear_btn.set_visible(exact_rating.is_some());
    clear_box(ratings_box);
    for star in 1..=5 {
        let count = counts.rating_1_to_5.get((star - 1) as usize).copied().unwrap_or(0);
        let active = exact_rating == Some(star);
        let stars_label = "★".repeat(star as usize);
        let btn = make_sidebar_btn(&stars_label, Some(count), active);
        let st_ref = Rc::clone(state);
        let cb = Rc::clone(on_library_changed);
        btn.connect_clicked(move |_| {
            {
                let mut st = st_ref.borrow_mut();
                let mut f = st.library.filter().clone();
                if f.exact_rating == Some(star) {
                    f.exact_rating = None;
                } else {
                    f.exact_rating = Some(star);
                    f.min_rating = 0;
                }
                st.library.set_filter(f);
            }
            cb();
        });
        ratings_box.append(&btn);
    }
}

/// Renders built-in (`id < 0`) and custom (`id > 0`) Smart Albums with live match-count badges.
pub(super) fn render_smart_albums_section(
    smart_albums_box: &gtk4::Box,
    parent_window: &adw::ApplicationWindow,
    scope: &LibraryScope,
    smart_albums: Vec<SmartAlbumRecord>,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_library_changed: &Rc<dyn Fn()>,
) {
    clear_box(smart_albums_box);
    let records: Vec<(SmartAlbumRecord, u32)> = {
        let st = state.borrow();
        builtin_smart_albums()
            .into_iter()
            .chain(smart_albums)
            .map(|rec| {
                let count = st.library.count_smart_album_matches(&rec.query);
                (rec, count)
            })
            .collect()
    };

    for (rec, match_count) in records {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
        let active = matches!(scope, LibraryScope::SmartAlbum { id, .. } if *id == rec.id);
        let btn = make_sidebar_btn(&rec.name, Some(match_count), active);
        btn.set_hexpand(true);
        let st_click = Rc::clone(state);
        let cb_click = Rc::clone(on_library_changed);
        let rec_cl = rec.clone();
        btn.connect_clicked(move |_| {
            {
                let mut st = st_click.borrow_mut();
                clear_status_filter(&mut st);
                st.library.set_scope(LibraryScope::SmartAlbum {
                    id: rec_cl.id,
                    name: rec_cl.name.clone(),
                    query: rec_cl.query.clone(),
                });
            }
            cb_click();
        });
        row.append(&btn);

        if rec.id > 0 {
            let del_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
            del_btn.add_css_class("flat");
            let st_del = Rc::clone(state);
            let cb_del = Rc::clone(on_library_changed);
            let sid = rec.id;
            del_btn.connect_clicked(move |_| {
                delete_smart_album_row(&st_del, sid, &cb_del);
            });
            row.append(&del_btn);
            attach_smart_album_menu(
                &row,
                parent_window,
                state,
                &rec,
                on_library_changed,
            );
        }
        smart_albums_box.append(&row);
    }
}
