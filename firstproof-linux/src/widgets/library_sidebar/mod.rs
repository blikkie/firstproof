mod dialogs;
mod footer;
mod smart_album_autocomplete;
mod smart_album_dialog;

pub use footer::{ProgressTask, SidebarProgressFooter};

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use firstproof_app_core::{LibraryScope, WorkspaceScope};
use firstproof_engine::catalog::CatalogSortOrder;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;

use dialogs::{
    append_muted_note, append_section_box, attach_album_drop_target, attach_manual_album_menu,
    attach_smart_album_menu, clear_box, clear_status_filter, make_sidebar_btn, prompt_new_album,
};
use smart_album_dialog::prompt_smart_album_editor;
use crate::catalog::builtin_smart_albums;
use crate::state::DarkroomAppState;

/// Callbacks emitted when library filters, workspace sessions, scopes, albums, or devices change.
pub struct SidebarCallbacks {
    pub on_library_changed: Rc<dyn Fn()>,
    pub on_select_workspace: Rc<dyn Fn(WorkspaceScope)>,
    pub on_add_session: Rc<dyn Fn()>,
    pub on_remove_session: Rc<dyn Fn(String)>,
    pub on_choose_main_library: Rc<dyn Fn()>,
    pub on_import_folder: Rc<dyn Fn(PathBuf)>,
    pub on_open_device_folder: Rc<dyn Fn(PathBuf)>,
    pub on_add_selected_to_album: Rc<dyn Fn(i64, String)>,
    pub on_filter_prefs_changed: Rc<dyn Fn(bool)>,
}

/// Left darkroom Library sidebar rendering Search/Filter controls, Main Library,
/// pinned Project Sessions, SidebarCounts, Cameras, Albums, Smart Albums, and `udisks2` Devices.
pub struct LibrarySidebarWidget {
    parent_window: adw::ApplicationWindow,
    raw_only_toggle: gtk4::ToggleButton,
    originals_only_toggle: gtk4::ToggleButton,
    min_rating_dropdown: gtk4::DropDown,
    sort_dropdown: gtk4::DropDown,
    main_library_box: gtk4::Box,
    sessions_box: gtk4::Box,
    library_box: gtk4::Box,
    cameras_box: gtk4::Box,
    albums_box: gtk4::Box,
    smart_albums_box: gtk4::Box,
    devices_box: gtk4::Box,
    footer: SidebarProgressFooter,
    syncing: Rc<Cell<bool>>,
    cameras_expanded: Rc<Cell<bool>>,
    disconnected_sessions: Rc<RefCell<HashSet<String>>>,
    last_checked_sessions: RefCell<Vec<String>>,
    state: Rc<RefCell<DarkroomAppState>>,
    callbacks: SidebarCallbacks,
}

impl LibrarySidebarWidget {
    pub fn build(
        container: &gtk4::Box,
        footer_box: &gtk4::Box,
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
        let originals_only_toggle = gtk4::ToggleButton::with_label("Originals");
        originals_only_toggle.set_tooltip_text(Some(
            "Originals Only / All Copies — hide derivative JPEGs when RAW exists",
        ));
        let min_rating_dropdown =
            gtk4::DropDown::from_strings(&["All ★", "1★+", "2★+", "3★+", "4★+", "5★"]);
        let sort_dropdown = gtk4::DropDown::from_strings(&[
            "Newest", "Oldest", "Filename", "Rating", "Sequence",
        ]);
        sort_dropdown.set_hexpand(true);
        filter_row.append(&raw_only_toggle);
        filter_row.append(&originals_only_toggle);
        filter_row.append(&min_rating_dropdown);
        filter_row.append(&sort_dropdown);
        container.append(&filter_row);

        let choose_lib_btn = gtk4::Button::from_icon_name("folder-symbolic");
        choose_lib_btn.set_tooltip_text(Some("Choose Main Library Folder..."));
        choose_lib_btn.add_css_class("flat");
        let main_library_box =
            append_section_box(container, "MAIN LIBRARY", Some(&choose_lib_btn));

        let add_session_btn = gtk4::Button::from_icon_name("list-add-symbolic");
        add_session_btn.set_tooltip_text(Some("Open Project Session Folder (Ctrl+Shift+O)"));
        add_session_btn.add_css_class("flat");
        let sessions_box =
            append_section_box(container, "PROJECT SESSIONS", Some(&add_session_btn));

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
            originals_only_toggle: originals_only_toggle.clone(),
            min_rating_dropdown: min_rating_dropdown.clone(),
            sort_dropdown: sort_dropdown.clone(),
            main_library_box,
            sessions_box,
            library_box,
            cameras_box,
            albums_box,
            smart_albums_box,
            devices_box,
            footer: SidebarProgressFooter::build(footer_box),
            syncing: Rc::clone(&syncing),
            cameras_expanded: Rc::new(Cell::new(false)),
            disconnected_sessions: Rc::new(RefCell::new(HashSet::new())),
            last_checked_sessions: RefCell::new(Vec::new()),
            state: Rc::clone(&state),
            callbacks,
        });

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
            let active = btn.is_active();
            {
                let mut st = w.state.borrow_mut();
                let mut filter = st.library.filter().clone();
                filter.raw_only = active;
                st.library.set_filter(filter);
            }
            (w.callbacks.on_filter_prefs_changed)(active);
            (w.callbacks.on_library_changed)();
        });

        let w_orig = Rc::downgrade(&widget);
        originals_only_toggle.connect_toggled(move |btn| {
            let Some(w) = w_orig.upgrade() else { return };
            if w.syncing.get() {
                return;
            }
            let raw_only = {
                let mut st = w.state.borrow_mut();
                let mut filter = st.library.filter().clone();
                filter.hide_derivatives = btn.is_active();
                let raw = filter.raw_only;
                st.library.set_filter(filter);
                raw
            };
            (w.callbacks.on_filter_prefs_changed)(raw_only);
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

        let w_lib = Rc::downgrade(&widget);
        choose_lib_btn.connect_clicked(move |_| {
            if let Some(w) = w_lib.upgrade() {
                (w.callbacks.on_choose_main_library)();
            }
        });

        let w_sess = Rc::downgrade(&widget);
        add_session_btn.connect_clicked(move |_| {
            if let Some(w) = w_sess.upgrade() {
                (w.callbacks.on_add_session)();
            }
        });

        let w_na = Rc::downgrade(&widget);
        new_album_btn.connect_clicked(move |_| {
            if let Some(w) = w_na.upgrade() {
                prompt_new_album(&w.parent_window, &w.state, &w.callbacks.on_library_changed);
            }
        });

        let w_ns = Rc::downgrade(&widget);
        new_smart_btn.connect_clicked(move |_| {
            if let Some(w) = w_ns.upgrade() {
                prompt_smart_album_editor(
                    &w.parent_window,
                    &w.state,
                    None,
                    &w.callbacks.on_library_changed,
                );
            }
        });

        widget.refresh();
        widget
    }

    /// Rebuilds workspace scopes, sidebar counts, cameras, albums, smart albums, and devices cleanly.
    pub fn refresh(self: &Rc<Self>) {
        self.syncing.set(true);
        let (
            counts,
            scope,
            filter,
            sort_order,
            albums,
            smart_albums,
            devices,
            ws_scope,
            opened_sessions,
            main_lib_path, loaded_root,
        ) = {
            let st = self.state.borrow();
            (
                st.library.sidebar_counts().clone(),
                st.library.scope().clone(),
                st.library.filter().clone(),
                st.library.sort_order(),
                st.albums.clone(),
                st.smart_albums.clone(),
                st.devices.clone(),
                st.workspace_scope.clone(),
                st.workspace_prefs.opened_sessions.clone(),
                st.main_library_path.clone(), st.folder_root.clone(),
            )
        };
        self.raw_only_toggle.set_active(filter.raw_only);
        self.originals_only_toggle.set_active(filter.hide_derivatives);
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

        // 0a. MAIN LIBRARY
        clear_box(&self.main_library_box);
        let is_main = matches!(ws_scope, WorkspaceScope::MainLibrary);
        let main_count = dialogs::workspace_row_count(is_main, loaded_root.as_deref(), &main_lib_path, counts.total);
        let main_btn = make_sidebar_btn("Main Library", main_count, is_main);
        main_btn.set_tooltip_text(Some(&main_lib_path.to_string_lossy()));
        let w_main = Rc::downgrade(self);
        main_btn.connect_clicked(move |_| {
            if let Some(w) = w_main.upgrade() {
                (w.callbacks.on_select_workspace)(WorkspaceScope::MainLibrary);
            }
        });
        self.main_library_box.append(&main_btn);

        // 0b. PROJECT SESSIONS (check mount availability off-thread)
        let w_chk = Rc::downgrade(self);
        dialogs::refresh_disconnected_sessions(
            &opened_sessions,
            &self.last_checked_sessions,
            &self.disconnected_sessions,
            move || {
                if let Some(w) = w_chk.upgrade() {
                    w.refresh();
                }
            },
        );
        clear_box(&self.sessions_box);
        if opened_sessions.is_empty() {
            append_muted_note(&self.sessions_box, "No open sessions");
        } else {
            let disconnected_set = self.disconnected_sessions.borrow().clone();
            for folder in &opened_sessions {
                let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
                let folder_name = Path::new(folder)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(folder.as_str());
                let active = matches!(&ws_scope, WorkspaceScope::Session { folder_path } if folder_path == folder);
                let disconnected = disconnected_set.contains(folder);
                let label = if disconnected {
                    format!("{folder_name} (Disconnected)")
                } else {
                    folder_name.to_string()
                };
                let row_count = dialogs::workspace_row_count(active, loaded_root.as_deref(), Path::new(folder), counts.total);
                let btn = make_sidebar_btn(&label, row_count, active);
                if disconnected {
                    btn.add_css_class("slider-readout");
                    btn.set_tooltip_text(Some(&format!("Drive Disconnected: {folder}")));
                } else {
                    btn.set_tooltip_text(Some(folder));
                }
                btn.set_hexpand(true);
                let w_sel = Rc::downgrade(self);
                let f_sel = folder.clone();
                btn.connect_clicked(move |_| {
                    if let Some(w) = w_sel.upgrade() {
                        (w.callbacks.on_select_workspace)(WorkspaceScope::Session {
                            folder_path: f_sel.clone(),
                        });
                    }
                });
                row.append(&btn);

                let import_btn = gtk4::Button::from_icon_name("go-up-symbolic");
                import_btn.add_css_class("flat");
                import_btn.set_tooltip_text(Some("Import session into Main Library"));
                let w_imp = Rc::downgrade(self);
                let f_imp = PathBuf::from(folder);
                import_btn.connect_clicked(move |_| {
                    if let Some(w) = w_imp.upgrade() {
                        (w.callbacks.on_import_folder)(f_imp.clone());
                    }
                });
                row.append(&import_btn);

                let close_btn = gtk4::Button::from_icon_name("window-close-symbolic");
                close_btn.add_css_class("flat");
                close_btn.set_tooltip_text(Some("Remove session from sidebar"));
                let w_rm = Rc::downgrade(self);
                let f_rm = folder.clone();
                close_btn.connect_clicked(move |_| {
                    if let Some(w) = w_rm.upgrade() {
                        (w.callbacks.on_remove_session)(f_rm.clone());
                    }
                });
                row.append(&close_btn);
                self.sessions_box.append(&row);
            }
        }

        // 1. LIBRARY quick scopes
        clear_box(&self.library_box);
        self.add_scope_button(
            &self.library_box,
            "All Photos",
            counts.total,
            matches!(scope, LibraryScope::AllPhotos)
                && filter.status_filter.is_none()
                && !filter.raw_only,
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
            filter.status_filter.as_deref() == Some("Pick"),
            Box::new(|st| {
                let mut f = st.library.filter().clone();
                f.status_filter = if f.status_filter.as_deref() == Some("Pick") {
                    None
                } else {
                    Some("Pick".to_string())
                };
                st.library.set_filter(f);
            }),
        );
        self.add_scope_button(
            &self.library_box,
            "Rejects",
            counts.rejects,
            filter.status_filter.as_deref() == Some("Reject"),
            Box::new(|st| {
                let mut f = st.library.filter().clone();
                f.status_filter = if f.status_filter.as_deref() == Some("Reject") {
                    None
                } else {
                    Some("Reject".to_string())
                };
                st.library.set_filter(f);
            }),
        );
        self.add_scope_button(
            &self.library_box,
            "RAW Negatives",
            counts.raw_count,
            matches!(scope, LibraryScope::AllPhotos)
                && filter.raw_only
                && filter.status_filter.is_none(),
            Box::new(|st| {
                st.library.set_scope(LibraryScope::AllPhotos);
                let mut f = st.library.filter().clone();
                f.status_filter = None;
                f.raw_only = true;
                st.library.set_filter(f);
            }),
        );

        // 2. CAMERAS (top 5, expandable to all)
        clear_box(&self.cameras_box);
        if counts.cameras.is_empty() {
            append_muted_note(&self.cameras_box, "No camera EXIF yet");
        } else {
            let expanded = self.cameras_expanded.get();
            let limit = if expanded { counts.cameras.len() } else { 5 };
            for cam in counts.cameras.iter().take(limit) {
                let cam_name = cam.camera_name.clone();
                let active = matches!(&scope, LibraryScope::Camera { camera_name } if camera_name == &cam_name);
                self.add_scope_button(
                    &self.cameras_box,
                    &cam.camera_name,
                    cam.count,
                    active,
                    Box::new(move |st| {
                        st.library.set_scope(LibraryScope::Camera {
                            camera_name: cam_name.clone(),
                        });
                    }),
                );
            }
            if counts.cameras.len() > 5 {
                let label = if expanded {
                    "Show fewer cameras".to_string()
                } else {
                    format!("Show all {} cameras\u{2026}", counts.cameras.len())
                };
                let more_btn = make_sidebar_btn(&label, None, false);
                let w_more = Rc::downgrade(self);
                more_btn.connect_clicked(move |_| {
                    if let Some(w) = w_more.upgrade() {
                        w.cameras_expanded.set(!w.cameras_expanded.get());
                        w.refresh();
                    }
                });
                self.cameras_box.append(&more_btn);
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
                let w_del = Rc::downgrade(self);
                let del_id = album.id;
                del_btn.connect_clicked(move |_| {
                    if let Some(w) = w_del.upgrade() {
                        dialogs::delete_manual_album_row(
                            &w.state,
                            del_id,
                            &w.callbacks.on_library_changed,
                        );
                    }
                });
                row.append(&del_btn);
                attach_album_drop_target(
                    &row,
                    &self.state,
                    album.id,
                    album.name.clone(),
                    &self.callbacks.on_add_selected_to_album,
                );
                attach_manual_album_menu(
                    &row,
                    &self.parent_window,
                    &self.state,
                    album.id,
                    &album.name,
                    album.description.as_deref(),
                    &self.callbacks.on_add_selected_to_album,
                    &self.callbacks.on_library_changed,
                );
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
                        dialogs::delete_smart_album_row(
                            &w.state,
                            sid,
                            &w.callbacks.on_library_changed,
                        );
                    }
                });
                row.append(&del_btn);
                attach_smart_album_menu(
                    &row,
                    &self.parent_window,
                    &self.state,
                    &rec,
                    &self.callbacks.on_library_changed,
                );
            }
            self.smart_albums_box.append(&row);
        }

        // 5. REMOVABLE DEVICES (udisks2 / GIO VolumeMonitor)
        clear_box(&self.devices_box);
        if devices.is_empty() {
            append_muted_note(&self.devices_box, "No cards mounted");
        } else {
            for dev in devices {
                let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
                let title = if dev.has_dcim {
                    format!("{} (DCIM)", dev.name)
                } else {
                    dev.name.clone()
                };
                let btn = make_sidebar_btn(&title, None, false);
                btn.set_hexpand(true);
                let w_dev = Rc::downgrade(self);
                let target = dev.open_target.clone();
                btn.connect_clicked(move |_| {
                    if let Some(w) = w_dev.upgrade() {
                        (w.callbacks.on_open_device_folder)(target.clone());
                    }
                });
                row.append(&btn);

                let import_btn = gtk4::Button::from_icon_name("go-up-symbolic");
                import_btn.add_css_class("flat");
                import_btn.set_tooltip_text(Some("Import card into Main Library"));
                let w_imp = Rc::downgrade(self);
                let imp_target = dev.open_target;
                import_btn.connect_clicked(move |_| {
                    if let Some(w) = w_imp.upgrade() {
                        (w.callbacks.on_import_folder)(imp_target.clone());
                    }
                });
                row.append(&import_btn);
                self.devices_box.append(&row);
            }
        }
    }

    pub fn set_indexing_progress(&self, task: Option<ProgressTask>) { self.footer.set_indexing(task); }
    pub fn set_import_progress(&self, task: Option<ProgressTask>) { self.footer.set_importing(task); }
    pub fn tick_progress_pulse(&self) { self.footer.tick_pulse(); }

    fn add_scope_button(self: &Rc<Self>, container: &gtk4::Box, label: &str, count: u32, active: bool, mutate: Box<dyn Fn(&mut DarkroomAppState)>) {
        dialogs::add_scope_button(container, label, count, active, &self.state, &self.callbacks.on_library_changed, mutate);
    }
}
