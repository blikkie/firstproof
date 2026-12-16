use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use firstproof_app_core::LibraryScope;
use firstproof_engine::catalog::{
    CatalogSortOrder, EqualityOp, MatchMode, NumericOp, PredicateRule, SmartAlbumQuery,
    StringMatchOp,
};
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::catalog::{builtin_smart_albums, create_manual_album, delete_manual_album, delete_smart_album_rule, save_smart_album_rule};
use crate::state::DarkroomAppState;

/// Callbacks emitted when library filters, scopes, albums, or devices change.
pub struct SidebarCallbacks {
    pub on_library_changed: Rc<dyn Fn()>,
    pub on_open_device_folder: Rc<dyn Fn(PathBuf)>,
    pub on_add_selected_to_album: Rc<dyn Fn(i64, String)>,
}

/// Left darkroom Library sidebar rendering Search/Filter controls, SidebarCounts,
/// Top-5 Cameras, Manual Albums, Dynamic Smart Albums, and `udisks2` Removable Devices.
pub struct LibrarySidebarWidget {
    parent_window: adw::ApplicationWindow,
    raw_only_toggle: gtk4::ToggleButton,
    min_rating_dropdown: gtk4::DropDown,
    sort_dropdown: gtk4::DropDown,
    library_box: gtk4::Box,
    cameras_box: gtk4::Box,
    albums_box: gtk4::Box,
    smart_albums_box: gtk4::Box,
    devices_box: gtk4::Box,
    syncing: Rc<Cell<bool>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: SidebarCallbacks,
}

impl LibrarySidebarWidget {
    pub fn build(
        container: &gtk4::Box,
        parent_window: &adw::ApplicationWindow,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: SidebarCallbacks,
    ) -> Rc<Self> {
        let syncing = Rc::new(Cell::new(false));

        let search_entry = gtk4::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Search files, camera, lens..."));
        container.append(&search_entry);

        let filter_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let raw_only_toggle = gtk4::ToggleButton::with_label("RAW");
        raw_only_toggle.set_tooltip_text(Some("Show RAW Negatives Only"));
        let min_rating_dropdown =
            gtk4::DropDown::from_strings(&["All ★", "1★+", "2★+", "3★+", "4★+", "5★"]);
        let sort_dropdown = gtk4::DropDown::from_strings(&[
            "Newest", "Oldest", "Filename", "Rating", "Sequence",
        ]);
        sort_dropdown.set_hexpand(true);

        filter_row.append(&raw_only_toggle);
        filter_row.append(&min_rating_dropdown);
        filter_row.append(&sort_dropdown);
        container.append(&filter_row);

        let library_box = append_section_box(container, "LIBRARY", None);
        let cameras_box = append_section_box(container, "CAMERAS", None);

        let new_album_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        new_album_btn.set_tooltip_text(Some("Create Manual Album"));
        new_album_btn.add_css_class("flat");
        let albums_box = append_section_box(container, "ALBUMS", Some(&new_album_btn));

        let new_smart_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        new_smart_btn.set_tooltip_text(Some("Create Smart Album"));
        new_smart_btn.add_css_class("flat");
        let smart_albums_box =
            append_section_box(container, "SMART ALBUMS", Some(&new_smart_btn));

        let devices_box = append_section_box(container, "DEVICES", None);

        let widget = Rc::new(Self {
            parent_window: parent_window.clone(),
            raw_only_toggle: raw_only_toggle.clone(),
            min_rating_dropdown: min_rating_dropdown.clone(),
            sort_dropdown: sort_dropdown.clone(),
            library_box,
            cameras_box,
            albums_box,
            smart_albums_box,
            devices_box,
            syncing: Rc::clone(&syncing),
            state: Rc::clone(&state),
            callbacks,
        });

        // 150ms debounced search filter
        let search_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let w_search = Rc::downgrade(&widget);
        search_entry.connect_search_changed(move |entry| {
            if let Some(old) = search_timer.borrow_mut().take() {
                old.remove();
            }
            let query = entry.text().to_string();
            let timer_slot = Rc::clone(&search_timer);
            let w_ref = w_search.clone();
            let sid = glib::timeout_add_local_once(
                std::time::Duration::from_millis(150),
                move || {
                    *timer_slot.borrow_mut() = None;
                    let Some(w) = w_ref.upgrade() else {
                        return;
                    };
                    let mut filter = w.state.borrow().library.filter().clone();
                    if filter.search_query != query {
                        filter.search_query = query;
                        w.state.borrow_mut().library.set_filter(filter);
                        (w.callbacks.on_library_changed)();
                    }
                },
            );
            *search_timer.borrow_mut() = Some(sid);
        });

        let w_raw = Rc::downgrade(&widget);
        raw_only_toggle.connect_toggled(move |btn| {
            let Some(w) = w_raw.upgrade() else {
                return;
            };
            if w.syncing.get() {
                return;
            }
            let mut filter = w.state.borrow().library.filter().clone();
            filter.raw_only = btn.is_active();
            w.state.borrow_mut().library.set_filter(filter);
            (w.callbacks.on_library_changed)();
        });

        let w_rat = Rc::downgrade(&widget);
        min_rating_dropdown.connect_selected_notify(move |dd| {
            let Some(w) = w_rat.upgrade() else {
                return;
            };
            if w.syncing.get() {
                return;
            }
            let mut filter = w.state.borrow().library.filter().clone();
            filter.min_rating = dd.selected() as i32;
            w.state.borrow_mut().library.set_filter(filter);
            (w.callbacks.on_library_changed)();
        });

        let w_sort = Rc::downgrade(&widget);
        sort_dropdown.connect_selected_notify(move |dd| {
            let Some(w) = w_sort.upgrade() else {
                return;
            };
            if w.syncing.get() {
                return;
            }
            let order = match dd.selected() {
                1 => CatalogSortOrder::DateOldest,
                2 => CatalogSortOrder::FileName,
                3 => CatalogSortOrder::RatingDescending,
                4 => CatalogSortOrder::CustomSequence,
                _ => CatalogSortOrder::DateNewest,
            };
            w.state.borrow_mut().library.set_sort_order(order);
            (w.callbacks.on_library_changed)();
        });

        let w_na = Rc::downgrade(&widget);
        new_album_btn.connect_clicked(move |_| {
            if let Some(w) = w_na.upgrade() {
                prompt_new_album(&w);
            }
        });

        let w_ns = Rc::downgrade(&widget);
        new_smart_btn.connect_clicked(move |_| {
            if let Some(w) = w_ns.upgrade() {
                prompt_new_smart_album(&w);
            }
        });

        widget.refresh();
        widget
    }

    /// Rebuilds sidebar counts, scopes, cameras, albums, smart albums, and devices cleanly.
    pub fn refresh(self: &Rc<Self>) {
        self.syncing.set(true);
        let (counts, scope, filter, sort_order, albums, smart_albums, devices) = {
            let st = self.state.borrow();
            (
                st.library.sidebar_counts().clone(),
                st.library.scope().clone(),
                st.library.filter().clone(),
                st.library.sort_order(),
                st.albums.clone(),
                st.smart_albums.clone(),
                st.devices.clone(),
            )
        };
        self.raw_only_toggle.set_active(filter.raw_only);
        self.min_rating_dropdown
            .set_selected(filter.min_rating.clamp(0, 5) as u32);
        self.sort_dropdown.set_selected(match sort_order {
            CatalogSortOrder::DateNewest => 0,
            CatalogSortOrder::DateOldest => 1,
            CatalogSortOrder::FileName => 2,
            CatalogSortOrder::RatingDescending => 3,
            CatalogSortOrder::CustomSequence => 4,
        });
        self.syncing.set(false);

        // 1. LIBRARY quick scopes
        clear_box(&self.library_box);
        self.add_scope_button(
            &self.library_box,
            "All Photos",
            counts.total,
            matches!(scope, LibraryScope::AllPhotos) && filter.status_filter.is_none() && !filter.raw_only,
            Box::new(|st| {
                st.library.set_scope(LibraryScope::AllPhotos);
                let mut f = st.library.filter().clone();
                f.status_filter = None;
                f.raw_only = false;
                st.library.set_filter(f);
            }),
        );
        self.add_scope_button(
            &self.library_box,
            "Picks",
            counts.picks,
            matches!(scope, LibraryScope::AllPhotos) && filter.status_filter.as_deref() == Some("Pick"),
            Box::new(|st| {
                st.library.set_scope(LibraryScope::AllPhotos);
                let mut f = st.library.filter().clone();
                f.status_filter = Some("Pick".to_string());
                st.library.set_filter(f);
            }),
        );
        self.add_scope_button(
            &self.library_box,
            "Rejects",
            counts.rejects,
            matches!(scope, LibraryScope::AllPhotos) && filter.status_filter.as_deref() == Some("Reject"),
            Box::new(|st| {
                st.library.set_scope(LibraryScope::AllPhotos);
                let mut f = st.library.filter().clone();
                f.status_filter = Some("Reject".to_string());
                st.library.set_filter(f);
            }),
        );
        self.add_scope_button(
            &self.library_box,
            "RAW Negatives",
            counts.raw_count,
            matches!(scope, LibraryScope::AllPhotos) && filter.raw_only && filter.status_filter.is_none(),
            Box::new(|st| {
                st.library.set_scope(LibraryScope::AllPhotos);
                let mut f = st.library.filter().clone();
                f.status_filter = None;
                f.raw_only = true;
                st.library.set_filter(f);
            }),
        );

        // 2. CAMERAS (top 5)
        clear_box(&self.cameras_box);
        if counts.cameras.is_empty() {
            append_muted_note(&self.cameras_box, "No camera EXIF yet");
        } else {
            for cam in counts.cameras.iter().take(5) {
                let cam_name = cam.camera_name.clone();
                let active = matches!(&scope, LibraryScope::Camera { camera_name } if camera_name == &cam_name);
                self.add_scope_button(
                    &self.cameras_box,
                    &cam.camera_name,
                    cam.count,
                    active,
                    Box::new(move |st| {
                        clear_status_filter(st);
                        st.library.set_scope(LibraryScope::Camera {
                            camera_name: cam_name.clone(),
                        });
                    }),
                );
            }
        }

        // 3. MANUAL ALBUMS
        clear_box(&self.albums_box);
        if albums.is_empty() {
            append_muted_note(&self.albums_box, "No albums yet");
        } else {
            for album in &albums {
                let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
                let album_name = album.name.clone();
                let active = matches!(&scope, LibraryScope::ManualAlbum { name } if name == &album_name);
                let btn = make_sidebar_btn(&album.name, Some(album.photo_count), active);
                btn.set_hexpand(true);
                let w_click = Rc::downgrade(self);
                let name_cl = album_name.clone();
                btn.connect_clicked(move |_| {
                    if let Some(w) = w_click.upgrade() {
                        {
                            let mut st = w.state.borrow_mut();
                            clear_status_filter(&mut st);
                            st.library.set_scope(LibraryScope::ManualAlbum {
                                name: name_cl.clone(),
                            });
                            st.library.set_sort_order(CatalogSortOrder::CustomSequence);
                        }
                        (w.callbacks.on_library_changed)();
                    }
                });
                row.append(&btn);

                let add_btn = gtk4::Button::from_icon_name("list-add-symbolic");
                add_btn.add_css_class("flat");
                add_btn.set_tooltip_text(Some("Add selected photos to this album"));
                let w_add = Rc::downgrade(self);
                let album_id = album.id;
                let album_name_add = album.name.clone();
                add_btn.connect_clicked(move |_| {
                    if let Some(w) = w_add.upgrade() {
                        (w.callbacks.on_add_selected_to_album)(album_id, album_name_add.clone());
                    }
                });
                row.append(&add_btn);

                let del_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
                del_btn.add_css_class("flat");
                del_btn.set_tooltip_text(Some("Delete album"));
                let w_del = Rc::downgrade(self);
                del_btn.connect_clicked(move |_| {
                    if let Some(w) = w_del.upgrade() {
                        {
                            let mut st = w.state.borrow_mut();
                            if delete_manual_album(st.db.as_ref(), album_id).is_ok() {
                                st.albums.retain(|a| a.id != album_id);
                                st.library.set_scope(LibraryScope::AllPhotos);
                            }
                        }
                        (w.callbacks.on_library_changed)();
                    }
                });
                row.append(&del_btn);
                self.albums_box.append(&row);
            }
        }

        // 4. SMART ALBUMS (built-in + custom)
        clear_box(&self.smart_albums_box);
        for rec in builtin_smart_albums().into_iter().chain(smart_albums) {
            let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
            let active = matches!(&scope, LibraryScope::SmartAlbum { id, .. } if *id == rec.id);
            let badge = (rec.id > 0).then_some(rec.match_count);
            let btn = make_sidebar_btn(&rec.name, badge, active);
            btn.set_hexpand(true);
            let w_click = Rc::downgrade(self);
            let rec_cl = rec.clone();
            btn.connect_clicked(move |_| {
                if let Some(w) = w_click.upgrade() {
                    {
                        let mut st = w.state.borrow_mut();
                        clear_status_filter(&mut st);
                        st.library.set_scope(LibraryScope::SmartAlbum {
                            id: rec_cl.id,
                            name: rec_cl.name.clone(),
                            query: rec_cl.query.clone(),
                        });
                    }
                    (w.callbacks.on_library_changed)();
                }
            });
            row.append(&btn);

            if rec.id > 0 {
                let del_btn = gtk4::Button::from_icon_name("user-trash-symbolic");
                del_btn.add_css_class("flat");
                let w_del = Rc::downgrade(self);
                let sid = rec.id;
                del_btn.connect_clicked(move |_| {
                    if let Some(w) = w_del.upgrade() {
                        {
                            let mut st = w.state.borrow_mut();
                            if delete_smart_album_rule(st.db.as_ref(), sid).is_ok() {
                                st.smart_albums.retain(|s| s.id != sid);
                                st.library.set_scope(LibraryScope::AllPhotos);
                            }
                        }
                        (w.callbacks.on_library_changed)();
                    }
                });
                row.append(&del_btn);
            }
            self.smart_albums_box.append(&row);
        }

        // 5. REMOVABLE DEVICES (udisks2 / GIO VolumeMonitor)
        clear_box(&self.devices_box);
        if devices.is_empty() {
            append_muted_note(&self.devices_box, "No cards mounted");
        } else {
            for dev in devices {
                let title = if dev.has_dcim {
                    format!("{} (DCIM)", dev.name)
                } else {
                    dev.name.clone()
                };
                let btn = make_sidebar_btn(&title, None, false);
                let w_dev = Rc::downgrade(self);
                let target = dev.open_target.clone();
                btn.connect_clicked(move |_| {
                    if let Some(w) = w_dev.upgrade() {
                        (w.callbacks.on_open_device_folder)(target.clone());
                    }
                });
                self.devices_box.append(&btn);
            }
        }
    }

    fn add_scope_button(
        self: &Rc<Self>,
        container: &gtk4::Box,
        label: &str,
        count: u32,
        active: bool,
        mutate: Box<dyn Fn(&mut DarkroomAppState)>,
    ) {
        let btn = make_sidebar_btn(label, Some(count), active);
        let w = Rc::downgrade(self);
        btn.connect_clicked(move |_| {
            if let Some(widget) = w.upgrade() {
                {
                    let mut st = widget.state.borrow_mut();
                    mutate(&mut st);
                }
                (widget.callbacks.on_library_changed)();
            }
        });
        container.append(&btn);
    }
}

fn prompt_new_album(widget: &Rc<LibrarySidebarWidget>) {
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

    let w = Rc::downgrade(widget);
    dialog.connect_response(None, move |_dlg, resp| {
        if resp != "create" {
            return;
        }
        let Some(widget) = w.upgrade() else {
            return;
        };
        let name = entry.text().to_string();
        let created = {
            let mut st = widget.state.borrow_mut();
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
            (widget.callbacks.on_library_changed)();
        }
    });
    dialog.present(Some(&widget.parent_window));
}

fn prompt_new_smart_album(widget: &Rc<LibrarySidebarWidget>) {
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

    let w = Rc::downgrade(widget);
    dialog.connect_response(None, move |_dlg, resp| {
        if resp != "save" {
            return;
        }
        let Some(widget) = w.upgrade() else {
            return;
        };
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
            let mut st = widget.state.borrow_mut();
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
            (widget.callbacks.on_library_changed)();
        }
    });
    dialog.present(Some(&widget.parent_window));
}

fn append_section_box(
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

fn make_sidebar_btn(label: &str, count: Option<u32>, active: bool) -> gtk4::Button {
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

fn append_muted_note(container: &gtk4::Box, text: &str) {
    let lbl = gtk4::Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.add_css_class("slider-readout");
    lbl.set_margin_start(8);
    container.append(&lbl);
}

fn clear_box(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn clear_status_filter(st: &mut DarkroomAppState) {
    if st.library.filter().status_filter.is_some() {
        let mut f = st.library.filter().clone();
        f.status_filter = None;
        st.library.set_filter(f);
    }
}
