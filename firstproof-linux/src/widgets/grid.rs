use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use firstproof_app_core::{AlbumPositionEntry, LibraryScope};
use firstproof_engine::normalize_catalog_status;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;

use crate::state::DarkroomAppState;

static NEXT_TILE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy)]
enum TileKind {
    Grid,
    Filmstrip,
}

#[derive(Clone)]
struct TileRefs {
    kind: TileKind,
    path: String,
    root: gtk4::Box,
    picture: gtk4::Picture,
    name_label: Option<gtk4::Label>,
    rating_label: gtk4::Label,
    flag_label: gtk4::Label,
    raw_badge: Option<gtk4::Label>,
}

/// Callbacks invoked when the user clicks, double-clicks, or drag-reorders tiles.
pub struct GridCallbacks {
    pub on_activate_photo: Rc<dyn Fn(String)>,
    pub on_selection_changed: Rc<dyn Fn()>,
    pub on_album_reordered: Rc<dyn Fn(String, Vec<AlbumPositionEntry>)>,
}

/// Virtualized Contact Sheet `GtkGridView` and bottom `GtkListView` Filmstrip backed by `LibrarySession`.
pub struct GridAndFilmstripWidget {
    model: gio::ListStore,
    contact_grid_view: gtk4::GridView,
    filmstrip_list_view: gtk4::ListView,
    tile_size: Rc<Cell<i32>>,
    bound_tiles: Rc<RefCell<HashMap<String, TileRefs>>>,
    last_synced_paths: RefCell<Vec<String>>,
    state: Rc<RefCell<DarkroomAppState>>,
}

impl GridAndFilmstripWidget {
    pub fn connect(
        contact_grid_view: gtk4::GridView,
        filmstrip_list_view: gtk4::ListView,
        tile_size_scale: gtk4::Scale,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: GridCallbacks,
    ) -> Rc<Self> {
        let model = gio::ListStore::new::<gtk4::StringObject>();
        let tile_size = Rc::new(Cell::new(176));
        let bound_tiles: Rc<RefCell<HashMap<String, TileRefs>>> =
            Rc::new(RefCell::new(HashMap::new()));

        let grid_sel = gtk4::NoSelection::new(Some(model.clone()));
        let grid_factory = Self::build_factory(
            TileKind::Grid,
            &tile_size,
            &bound_tiles,
            &state,
            &callbacks,
        );
        contact_grid_view.set_model(Some(&grid_sel));
        contact_grid_view.set_factory(Some(&grid_factory));

        let film_sel = gtk4::NoSelection::new(Some(model.clone()));
        let film_factory = Self::build_factory(
            TileKind::Filmstrip,
            &tile_size,
            &bound_tiles,
            &state,
            &callbacks,
        );
        filmstrip_list_view.set_model(Some(&film_sel));
        filmstrip_list_view.set_factory(Some(&film_factory));

        let adj = gtk4::Adjustment::new(176.0, 120.0, 260.0, 8.0, 24.0, 0.0);
        tile_size_scale.set_adjustment(&adj);
        let ts_cell = Rc::clone(&tile_size);
        let bt_resize = Rc::clone(&bound_tiles);
        tile_size_scale.connect_value_changed(move |sc| {
            let w = sc.value().round() as i32;
            ts_cell.set(w);
            let h = (w * 3) / 4;
            for tile in bt_resize.borrow().values() {
                if matches!(tile.kind, TileKind::Grid) {
                    tile.root.set_width_request(w);
                    tile.picture.set_size_request(w - 12, h);
                }
            }
        });

        Rc::new(Self {
            model,
            contact_grid_view,
            filmstrip_list_view,
            tile_size,
            bound_tiles,
            last_synced_paths: RefCell::new(Vec::new()),
            state,
        })
    }

    pub fn grid_tile_width(&self) -> i32 {
        self.tile_size.get().max(120)
    }

    /// Estimates visible column count in `contact_grid_view` for column-aware `Up`/`Down` navigation.
    pub fn estimated_columns(&self) -> usize {
        let width = self.contact_grid_view.width().max(1);
        let step = (self.tile_size.get() + 14).max(120);
        (width / step).clamp(1, 12) as usize
    }

    /// Rebuilds the virtualized `gio::ListStore` from `LibrarySession::visible_paths()`
    /// when the path list changed and schedules background thumbnail decoding around the active item.
    pub fn sync_from_library(&self) {
        let visible = {
            let mut st = self.state.borrow_mut();
            let vis = st.library.visible_paths().to_vec();
            let mut prefetch = st.library.lookahead_prefetch_paths(6);
            if let Some(active) = st.library.active_path() {
                prefetch.insert(0, active.to_string());
            }
            for p in vis.iter().take(16) {
                if prefetch.len() >= 16 {
                    break;
                }
                if !prefetch.contains(p) {
                    prefetch.push(p.clone());
                }
            }
            for p in &prefetch {
                st.thumbnails.request_thumbnail(p);
            }
            vis
        };

        let needs_splice = {
            let mut last = self.last_synced_paths.borrow_mut();
            if *last == visible {
                false
            } else {
                *last = visible.clone();
                true
            }
        };
        if needs_splice {
            let objs: Vec<glib::Object> = visible
                .iter()
                .map(|p| gtk4::StringObject::new(p).upcast::<glib::Object>())
                .collect();
            self.model.splice(0, self.model.n_items(), &objs);
        }
        self.refresh_all_bound();
    }

    /// Repaints every currently realized tile matching `path` (thumbnail decoded or metadata changed).
    pub fn refresh_tile_for_path(&self, path: &str) {
        let st = self.state.borrow();
        let tiles = self.bound_tiles.borrow();
        for tile in tiles.values() {
            if tile.path == path {
                apply_tile_state(tile, &st);
            }
        }
    }

    /// Repaints selection/active highlights across all realized tiles without resetting the scroll offset.
    pub fn refresh_all_bound(&self) {
        let st = self.state.borrow();
        let tiles = self.bound_tiles.borrow();
        for tile in tiles.values() {
            if !tile.path.is_empty() {
                apply_tile_state(tile, &st);
            }
        }
    }

    /// Scrolls the bottom filmstrip smoothly to reveal item `idx`.
    pub fn scroll_filmstrip_to_index(&self, idx: u32) {
        if idx < self.model.n_items() {
            self.filmstrip_list_view
                .scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
        }
    }

    fn build_factory(
        kind: TileKind,
        tile_size: &Rc<Cell<i32>>,
        bound_tiles: &Rc<RefCell<HashMap<String, TileRefs>>>,
        state: &Rc<RefCell<DarkroomAppState>>,
        callbacks: &GridCallbacks,
    ) -> gtk4::SignalListItemFactory {
        let factory = gtk4::SignalListItemFactory::new();

        let ts_setup = Rc::clone(tile_size);
        let bt_setup = Rc::clone(bound_tiles);
        let st_setup = Rc::clone(state);
        let cb_activate = Rc::clone(&callbacks.on_activate_photo);
        let cb_sel = Rc::clone(&callbacks.on_selection_changed);
        let cb_reorder = Rc::clone(&callbacks.on_album_reordered);

        factory.connect_setup(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
                return;
            };
            let tile_id = format!("fp-tile-{}", NEXT_TILE_ID.fetch_add(1, Ordering::Relaxed));

            let root = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            root.set_widget_name(&tile_id);

            let picture = gtk4::Picture::new();
            picture.set_content_fit(gtk4::ContentFit::Contain);
            picture.set_can_shrink(true);

            let overlay = gtk4::Overlay::new();
            overlay.set_child(Some(&picture));

            let flag_label = gtk4::Label::new(None);
            flag_label.set_halign(gtk4::Align::Start);
            flag_label.set_valign(gtk4::Align::Start);
            flag_label.set_margin_start(4);
            flag_label.set_margin_top(4);
            flag_label.set_visible(false);
            overlay.add_overlay(&flag_label);

            let raw_badge = match kind {
                TileKind::Grid => {
                    root.add_css_class("grid-tile");
                    let w = ts_setup.get().max(120);
                    root.set_width_request(w);
                    picture.set_size_request(w - 12, (w * 3) / 4);
                    let badge = gtk4::Label::new(Some("RAW"));
                    badge.add_css_class("badge-raw");
                    badge.set_halign(gtk4::Align::End);
                    badge.set_valign(gtk4::Align::Start);
                    badge.set_margin_end(4);
                    badge.set_margin_top(4);
                    badge.set_visible(false);
                    overlay.add_overlay(&badge);
                    Some(badge)
                }
                TileKind::Filmstrip => {
                    root.add_css_class("filmstrip-tile");
                    root.set_width_request(96);
                    picture.set_size_request(88, 66);
                    None
                }
            };
            root.append(&overlay);

            let rating_label = gtk4::Label::new(None);
            rating_label.add_css_class("slider-readout");
            rating_label.set_xalign(1.0);

            let name_label = match kind {
                TileKind::Grid => {
                    let meta_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
                    let n_lbl = gtk4::Label::new(None);
                    n_lbl.set_xalign(0.0);
                    n_lbl.set_hexpand(true);
                    n_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
                    n_lbl.add_css_class("slider-readout");
                    meta_row.append(&n_lbl);
                    meta_row.append(&rating_label);
                    root.append(&meta_row);
                    Some(n_lbl)
                }
                TileKind::Filmstrip => {
                    rating_label.set_xalign(0.5);
                    root.append(&rating_label);
                    None
                }
            };

            let click = gtk4::GestureClick::new();
            let bt_click = Rc::downgrade(&bt_setup);
            let st_click = Rc::clone(&st_setup);
            let id_click = tile_id.clone();
            let cb_act = Rc::clone(&cb_activate);
            let cb_sel_c = Rc::clone(&cb_sel);
            click.connect_pressed(move |g, n_press, _x, _y| {
                let Some(bt_cell) = bt_click.upgrade() else {
                    return;
                };
                let path = bt_cell
                    .borrow()
                    .get(&id_click)
                    .map(|t| t.path.clone())
                    .unwrap_or_default();
                if path.is_empty() {
                    return;
                }
                let mods = g.current_event_state();
                let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
                let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
                {
                    let mut st = st_click.borrow_mut();
                    match kind {
                        TileKind::Grid if n_press < 2 && shift => {
                            st.library.select_range_to(&path);
                        }
                        TileKind::Grid if n_press < 2 && ctrl => {
                            st.library.toggle_select(&path);
                        }
                        _ => {
                            st.library.select_single(&path);
                        }
                    }
                }
                cb_sel_c();
                if matches!(kind, TileKind::Filmstrip) || n_press >= 2 {
                    cb_act(path);
                }
            });
            root.add_controller(click);

            if matches!(kind, TileKind::Grid) {
                Self::attach_drag_reorder(
                    &root,
                    &tile_id,
                    &bt_setup,
                    &st_setup,
                    &cb_reorder,
                );
            }

            let tile_refs = TileRefs {
                kind,
                path: String::new(),
                root: root.clone(),
                picture,
                name_label,
                rating_label,
                flag_label,
                raw_badge,
            };
            bt_setup.borrow_mut().insert(tile_id, tile_refs);
            item.set_child(Some(&root));
        });

        let bt_bind = Rc::clone(bound_tiles);
        let st_bind = Rc::clone(state);
        factory.connect_bind(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
                return;
            };
            let Some(str_obj) = item.item().and_downcast::<gtk4::StringObject>() else {
                return;
            };
            let Some(child) = item.child() else {
                return;
            };
            let tile_id = child.widget_name().to_string();
            let path = str_obj.string().to_string();

            {
                let mut st = st_bind.borrow_mut();
                st.thumbnails.request_thumbnail(&path);
                let mut bt = bt_bind.borrow_mut();
                if let Some(tile) = bt.get_mut(&tile_id) {
                    tile.path = path.clone();
                    apply_tile_state(tile, &st);
                }
            }
        });

        let bt_unbind = Rc::clone(bound_tiles);
        factory.connect_unbind(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
                return;
            };
            let Some(child) = item.child() else {
                return;
            };
            let tile_id = child.widget_name().to_string();
            if let Some(tile) = bt_unbind.borrow_mut().get_mut(&tile_id) {
                tile.path.clear();
                tile.picture.set_paintable(None::<&gdk::Paintable>);
            }
        });

        let bt_teardown = Rc::clone(bound_tiles);
        factory.connect_teardown(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
                return;
            };
            if let Some(child) = item.child() {
                bt_teardown.borrow_mut().remove(child.widget_name().as_str());
            }
        });

        factory
    }

    fn attach_drag_reorder(
        root: &gtk4::Box,
        tile_id: &str,
        bound_tiles: &Rc<RefCell<HashMap<String, TileRefs>>>,
        state: &Rc<RefCell<DarkroomAppState>>,
        on_reorder: &Rc<dyn Fn(String, Vec<AlbumPositionEntry>)>,
    ) {
        let drag = gtk4::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        let bt_src = Rc::downgrade(bound_tiles);
        let st_src = Rc::clone(state);
        let id_src = tile_id.to_string();
        drag.connect_prepare(move |_d, _x, _y| {
            let st = st_src.borrow();
            let in_album = matches!(st.library.scope(), LibraryScope::ManualAlbum { .. });
            if !in_album {
                return None;
            }
            let bt_cell = bt_src.upgrade()?;
            let path = bt_cell.borrow().get(&id_src)?.path.clone();
            if path.is_empty() {
                return None;
            }
            Some(gdk::ContentProvider::for_value(&path.to_value()))
        });
        root.add_controller(drag);

        let drop = gtk4::DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
        let bt_dst = Rc::downgrade(bound_tiles);
        let st_dst = Rc::clone(state);
        let id_dst = tile_id.to_string();
        let cb_re = Rc::clone(on_reorder);
        drop.connect_drop(move |_t, val, _x, _y| {
            let Ok(src_path) = val.get::<String>() else {
                return false;
            };
            let Some(bt_cell) = bt_dst.upgrade() else {
                return false;
            };
            let Some(dst_path) = bt_cell.borrow().get(&id_dst).map(|t| t.path.clone()) else {
                return false;
            };
            if src_path == dst_path || dst_path.is_empty() {
                return false;
            }

            let reordered = {
                let mut st = st_dst.borrow_mut();
                let LibraryScope::ManualAlbum { name: album_name } = st.library.scope().clone()
                else {
                    return false;
                };
                let Some(target_idx) = st
                    .library
                    .visible_paths()
                    .iter()
                    .position(|p| p == &dst_path)
                else {
                    return false;
                };
                let mut moving = st.library.selected_paths();
                if !moving.contains(&src_path) {
                    moving = vec![src_path];
                }
                let (entries, _) =
                    st.library
                        .reorder_manual_album_selection(&album_name, &moving, target_idx);
                Some((album_name, entries))
            };
            if let Some((album_name, entries)) = reordered {
                cb_re(album_name, entries);
                true
            } else {
                false
            }
        });
        root.add_controller(drop);
    }
}

fn apply_tile_state(tile: &TileRefs, st: &DarkroomAppState) {
    if let Some(tex) = st.thumbnails.get_texture(&tile.path) {
        tile.picture.set_paintable(Some(tex));
    } else {
        tile.picture.set_paintable(None::<&gdk::Paintable>);
    }

    let is_active = st.library.active_path() == Some(tile.path.as_str());
    let is_selected = st.library.is_selected(&tile.path);

    match tile.kind {
        TileKind::Grid => {
            if is_active {
                tile.root.add_css_class("grid-tile-active");
                tile.root.remove_css_class("grid-tile-selected");
            } else if is_selected {
                tile.root.add_css_class("grid-tile-selected");
                tile.root.remove_css_class("grid-tile-active");
            } else {
                tile.root.remove_css_class("grid-tile-active");
                tile.root.remove_css_class("grid-tile-selected");
            }
        }
        TileKind::Filmstrip => {
            if is_active {
                tile.root.add_css_class("filmstrip-tile-active");
            } else {
                tile.root.remove_css_class("filmstrip-tile-active");
            }
        }
    }

    if let Some(item) = st.library.get_item(&tile.path) {
        if let Some(ref lbl) = tile.name_label {
            lbl.set_text(&item.file_name);
        }
        if let Some(ref raw_lbl) = tile.raw_badge {
            raw_lbl.set_visible(item.is_raw);
        }
        if item.rating > 0 {
            tile.rating_label.set_text(&format!("{}★", item.rating));
        } else {
            tile.rating_label.set_text("");
        }
        tile.flag_label.remove_css_class("badge-pick");
        tile.flag_label.remove_css_class("badge-reject");
        match normalize_catalog_status(&item.status) {
            "pick" => {
                tile.flag_label.set_text("P");
                tile.flag_label.add_css_class("badge-pick");
                tile.flag_label.set_visible(true);
            }
            "reject" => {
                tile.flag_label.set_text("X");
                tile.flag_label.add_css_class("badge-reject");
                tile.flag_label.set_visible(true);
            }
            _ => {
                tile.flag_label.set_visible(false);
            }
        }
    }
}
