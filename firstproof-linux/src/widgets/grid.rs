use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use firstproof_app_core::{AlbumPositionEntry, LibraryScope, GRID_TILE_SIZE_MIN};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;

use super::grid_menu::attach_tile_context_menu;
use super::grid_scroll::{
    capture_active_grid_scroll, current_top_visible_anchor, grid_scroll_scope_key,
    inspect_grid_scroll_json, schedule_grid_scroll_restore, snapshot_grid_scroll_anchors,
    wire_tile_size_scale, GridScrollMemory, SavedGridScroll,
};
use super::grid_viewport::{
    apply_tile_state, attach_external_file_drop, center_horizontal_list_on_index,
    collect_tile_samples, measure_grid_columns, radiating_paths_around_active, rank_viewport_tiles,
    resolve_anchor_index, tile_is_mapped, wire_filmstrip_scroll_throttle, wire_scroll_dirty,
    ScrollPauseThrottle, TileKind, TileRefs,
};
use crate::state::{DarkroomAppState, ViewMode};

static NEXT_TILE_ID: AtomicU64 = AtomicU64::new(1);

/// Callbacks invoked when the user clicks, double-clicks, or drag-reorders tiles.
pub struct GridCallbacks {
    pub on_activate_photo: Rc<dyn Fn(String)>,
    pub on_selection_changed: Rc<dyn Fn()>,
    pub on_album_reordered: Rc<dyn Fn(String, Vec<AlbumPositionEntry>)>,
    pub on_set_status: Rc<dyn Fn(String, &'static str)>,
    pub on_remove_from_album: Rc<dyn Fn(String)>,
    pub on_trash_selected_rejects: Rc<dyn Fn()>,
    pub on_drop_external: Rc<dyn Fn(PathBuf)>,
}

/// Virtualized Contact Sheet `GtkGridView` and bottom `GtkListView` Filmstrip backed by `LibrarySession`.
pub struct GridAndFilmstripWidget {
    model: gio::ListStore,
    contact_grid_view: gtk4::GridView,
    filmstrip_list_view: gtk4::ListView,
    tile_size: Rc<Cell<i32>>,
    viewport_dirty: Rc<Cell<bool>>,
    filter_scroll_gen: Rc<Cell<u64>>,
    scroll_epoch: Instant,
    filmstrip_throttle: Rc<RefCell<ScrollPauseThrottle>>,
    bound_tiles: Rc<RefCell<HashMap<String, TileRefs>>>,
    scroll_memory: RefCell<GridScrollMemory>,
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
        let initial_tile = state.borrow().workspace_prefs.clamped_grid_tile_size().round() as i32;
        let model = gio::ListStore::new::<gtk4::StringObject>();
        let tile_size = Rc::new(Cell::new(initial_tile));
        let viewport_dirty = Rc::new(Cell::new(true));
        let bound_tiles: Rc<RefCell<HashMap<String, TileRefs>>> =
            Rc::new(RefCell::new(HashMap::new()));

        let grid_sel = gtk4::NoSelection::new(Some(model.clone()));
        let grid_factory = Self::build_factory(
            TileKind::Grid,
            &tile_size,
            &viewport_dirty,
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
            &viewport_dirty,
            &bound_tiles,
            &state,
            &callbacks,
        );
        filmstrip_list_view.set_model(Some(&film_sel));
        filmstrip_list_view.set_factory(Some(&film_factory));

        let scroll_epoch = Instant::now();
        let filmstrip_throttle = Rc::new(RefCell::new(ScrollPauseThrottle::new(120)));
        wire_scroll_dirty(&contact_grid_view, false, &viewport_dirty);
        wire_filmstrip_scroll_throttle(&filmstrip_list_view, &viewport_dirty, &filmstrip_throttle, scroll_epoch);
        attach_external_file_drop(&contact_grid_view, Rc::clone(&callbacks.on_drop_external));

        wire_tile_size_scale(
            &tile_size_scale,
            initial_tile,
            &tile_size,
            &bound_tiles,
            &viewport_dirty,
            &contact_grid_view,
            &model,
            &state,
        );

        let initial_scroll_memory = GridScrollMemory::from_saved_anchors(
            &state.borrow().workspace_prefs.last_scroll_anchor_per_scope,
        );
        Rc::new(Self {
            model, contact_grid_view, filmstrip_list_view, tile_size, viewport_dirty,
            filter_scroll_gen: Rc::new(Cell::new(0)), scroll_epoch, filmstrip_throttle,
            bound_tiles, scroll_memory: RefCell::new(initial_scroll_memory),
            last_synced_paths: RefCell::new(Vec::new()), state,
        })
    }

    pub fn capture_current_grid_scroll(&self) {
        capture_active_grid_scroll(&self.contact_grid_view, &self.bound_tiles, &self.scroll_memory, &self.state);
    }
    pub fn snapshot_scroll_anchors(&self) -> HashMap<String, String> {
        snapshot_grid_scroll_anchors(&self.contact_grid_view, &self.bound_tiles, &self.scroll_memory, &self.state)
    }
    pub fn inspect_grid_scroll_json(&self) -> serde_json::Value {
        inspect_grid_scroll_json(&self.contact_grid_view, &self.bound_tiles, &self.scroll_memory, &self.state)
    }
    pub fn scroll_grid_to_y(&self, y: f64) {
        if let Some(vadj) = self.contact_grid_view.vadjustment() {
            vadj.set_value(y.clamp(0.0, (vadj.upper() - vadj.page_size()).max(0.0)));
            self.viewport_dirty.set(true);
        }
    }

    pub fn grid_tile_width(&self) -> i32 {
        self.tile_size.get().max(GRID_TILE_SIZE_MIN as i32)
    }

    pub fn focus_grid(&self) {
        if let Some(p) = self.contact_grid_view.parent() { p.grab_focus(); }
        else { self.contact_grid_view.grab_focus(); }
    }

    /// Measures actual rendered column count in `contact_grid_view` for exact `Up`/`Down` navigation.
    pub fn estimated_columns(&self) -> usize {
        let coords: Vec<(f32, f32)> = self.bound_tiles.borrow().values().filter(|t| matches!(t.kind, TileKind::Grid) && !t.path.is_empty() && tile_is_mapped(&t.root)).filter_map(|t| t.root.compute_bounds(&self.contact_grid_view).filter(|r| r.width() > 10.0 && r.height() > 10.0).map(|r| (r.x(), r.y()))).collect();
        if let Some(cols) = measure_grid_columns(&coords) { return cols; }
        let width = self.contact_grid_view.width().max(1);
        (width / (self.tile_size.get() + 18).max(GRID_TILE_SIZE_MIN as i32)).clamp(1, 12) as usize
    }

    /// Rebuilds the virtualized `gio::ListStore` from `LibrarySession::visible_paths()`
    /// when the path list changed and marks the viewport dirty for visible-first thumbnail ranking.
    pub fn sync_from_library(&self) {
        let (visible, mode, scope_key) = {
            let st = self.state.borrow();
            let sk = grid_scroll_scope_key(st.folder_root.as_deref(), st.library.scope());
            (st.library.visible_paths().to_vec(), st.view_mode, sk)
        };
        let in_grid = mode == ViewMode::Grid;
        let current_top_anchor = in_grid.then(|| current_top_visible_anchor(&self.contact_grid_view, &self.bound_tiles)).flatten();
        let outgoing_scroll = in_grid.then(|| self.contact_grid_view.vadjustment().map(|a| SavedGridScroll { y: a.value(), anchor_path: current_top_anchor.clone() })).flatten();
        let (scope_changed, saved_scroll) = self.scroll_memory.borrow_mut().switch_scope(scope_key, outgoing_scroll, in_grid);
        if scope_changed && in_grid {
            let map = self.scroll_memory.borrow().saved_anchors_map();
            self.state.borrow_mut().workspace_prefs.last_scroll_anchor_per_scope = map;
        }
        let (needs_splice, old_paths) = {
            let mut last = self.last_synced_paths.borrow_mut();
            if *last == visible { (false, Vec::new()) } else { (true, std::mem::replace(&mut *last, visible.clone())) }
        };
        let filter_anchor = (!scope_changed && needs_splice && in_grid).then_some(current_top_anchor).flatten();
        if needs_splice {
            let objs: Vec<glib::Object> = visible.iter().map(|p| gtk4::StringObject::new(p).upcast::<glib::Object>()).collect();
            self.model.splice(0, self.model.n_items(), &objs);
        }
        self.refresh_all_bound();
        self.viewport_dirty.set(true);
        if scope_changed && in_grid {
            let fgen = self.filter_scroll_gen.get().wrapping_add(1);
            self.filter_scroll_gen.set(fgen);
            let anchor_idx = saved_scroll.as_ref().and_then(|s| s.anchor_path.as_deref()).and_then(|p| visible.iter().position(|v| v == p)).map(|i| i as u32);
            schedule_grid_scroll_restore(&self.contact_grid_view, &self.bound_tiles, &self.viewport_dirty, &self.filter_scroll_gen, fgen, saved_scroll, anchor_idx);
        } else if let Some(target_idx) = filter_anchor.as_deref().and_then(|a| resolve_anchor_index(a, &old_paths, &visible)) {
            let fgen = self.filter_scroll_gen.get().wrapping_add(1);
            self.filter_scroll_gen.set(fgen);
            let (gv_w, vd_w, m_w, fg_w) = (self.contact_grid_view.downgrade(), Rc::clone(&self.viewport_dirty), self.model.clone(), Rc::clone(&self.filter_scroll_gen));
            glib::idle_add_local_once(move || {
                if fg_w.get() != fgen || target_idx >= m_w.n_items() as usize { return; }
                if let Some(gv) = gv_w.upgrade() { gv.scroll_to(target_idx as u32, gtk4::ListScrollFlags::NONE, None); vd_w.set(true); }
            });
        }
        self.reconcile_viewport_thumbnails(mode, true);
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

    /// Restores a deferred scope-change scroll position when returning from Detail view,
    /// otherwise scrolls to reveal the active tile.
    pub fn sync_or_scroll_to_active(self: &Rc<Self>) {
        if self.scroll_memory.borrow().has_pending_restore() {
            self.sync_from_library();
        } else {
            self.scroll_grid_to_active_deferred();
        }
    }

    /// Scrolls the contact sheet grid smoothly to reveal item `idx`.
    pub fn scroll_grid_to_index(&self, idx: u32) {
        if idx < self.model.n_items() {
            self.contact_grid_view
                .scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
        }
    }

    /// Scrolls the bottom filmstrip to keep item `idx` centered in the strip, clamping naturally
    /// near the start and end of the catalog.
    pub fn scroll_filmstrip_to_index(&self, idx: u32) {
        let total = self.model.n_items() as usize;
        let target_path = self
            .model
            .item(idx)
            .and_downcast::<gtk4::StringObject>()
            .map(|s| s.string().to_string());
        let bound_span = self.filmstrip_list_view.parent().and_then(|scroll| {
            let p = target_path.as_ref()?;
            self.bound_tiles.borrow().values().find_map(|tile| {
                (matches!(tile.kind, TileKind::Filmstrip) && tile.path == *p && tile_is_mapped(&tile.root))
                    .then(|| tile.root.compute_bounds(&scroll).map(|r| (r.x(), r.width())))?
            })
        });
        center_horizontal_list_on_index(&self.filmstrip_list_view, idx, total, bound_span);
    }

    /// Scrolls the Grid to the currently active photo after `stage_stack` maps the grid page.
    pub fn scroll_grid_to_active_deferred(self: &Rc<Self>) {
        self.viewport_dirty.set(true);
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(g) = weak.upgrade() else {
                return;
            };
            let active_idx = g.state.borrow().library.active_visible_index();
            if let Some(idx) = active_idx {
                g.scroll_grid_to_index(idx);
            }
            g.reconcile_viewport_thumbnails(ViewMode::Grid, true);
        });
    }

    /// Scrolls the bottom Filmstrip to center the active photo after `stage_stack` maps Detail.
    pub fn scroll_filmstrip_to_active_deferred(self: &Rc<Self>) {
        self.viewport_dirty.set(true);
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(g) = weak.upgrade() else {
                return;
            };
            let active_idx = g.state.borrow().library.active_visible_index();
            if let Some(idx) = active_idx {
                g.filmstrip_list_view
                    .scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
                g.scroll_filmstrip_to_index(idx);
            }
            g.reconcile_viewport_thumbnails(ViewMode::Detail, true);

            let weak2 = Rc::downgrade(&g);
            glib::timeout_add_local_once(std::time::Duration::from_millis(32), move || {
                let Some(g2) = weak2.upgrade() else {
                    return;
                };
                let active_idx = g2.state.borrow().library.active_visible_index();
                if let Some(idx) = active_idx {
                    g2.scroll_filmstrip_to_index(idx);
                }
                g2.reconcile_viewport_thumbnails(ViewMode::Detail, true);
            });
        });
    }

    pub fn is_filmstrip_scrolling(&self) -> bool {
        self.filmstrip_throttle.borrow().is_actively_scrolling(self.scroll_epoch.elapsed().as_millis() as u64)
    }

    /// Measures bound tiles directly against the active `GtkScrolledWindow` viewport and replaces
    /// `ThumbnailManager`'s pending queue with visible on-screen tiles first, followed by near
    /// off-screen prefetch tiles within 1 viewport width/height.
    pub fn reconcile_viewport_thumbnails(&self, mode: ViewMode, force: bool) {
        let (match_kind, horizontal, scroll_widget): (TileKind, bool, Option<gtk4::Widget>) = match mode {
            ViewMode::Grid => (TileKind::Grid, false, self.contact_grid_view.parent()),
            ViewMode::Detail => (TileKind::Filmstrip, true, self.filmstrip_list_view.parent()),
            ViewMode::Empty => return,
        };
        if mode == ViewMode::Detail && !self.filmstrip_throttle.borrow_mut().can_reconcile(self.scroll_epoch.elapsed().as_millis() as u64, force) { return; }
        if !force && !self.viewport_dirty.get() { return; }
        self.viewport_dirty.set(false);
        let mut on_screen = Vec::new();
        let mut prefetch = Vec::new();
        if let Some(scroll) = scroll_widget {
            let (vp_w, vp_h) = (scroll.width() as f32, scroll.height() as f32);
            if vp_w > 1.0 && vp_h > 1.0 {
                let samples = collect_tile_samples(&self.bound_tiles, match_kind, &scroll);
                (on_screen, prefetch) = rank_viewport_tiles(&samples, vp_w, vp_h, horizontal, 16);
            }
        }
        if on_screen.is_empty() {
            let st = self.state.borrow();
            let fallback = radiating_paths_around_active(st.library.visible_paths(), st.library.active_visible_index().map(|i| i as usize), 16);
            drop(st);
            if !fallback.is_empty() {
                self.viewport_dirty.set(true);
                on_screen = fallback;
            }
        }
        self.state.borrow_mut().thumbnails.set_viewport_queue(&on_screen, &prefetch);
    }

    pub fn has_missing_visible_thumbnail(&self, mode: ViewMode) -> bool {
        let (match_kind, scroll_widget) = match mode {
            ViewMode::Grid => (TileKind::Grid, self.contact_grid_view.parent()),
            ViewMode::Detail => (TileKind::Filmstrip, self.filmstrip_list_view.parent()),
            ViewMode::Empty => return false,
        };
        let Some(scroll) = scroll_widget else { return false; };
        let (vp_w, vp_h) = (scroll.width() as f32, scroll.height() as f32);
        if vp_w <= 1.0 || vp_h <= 1.0 { return !self.state.borrow().library.visible_paths().is_empty(); }
        let samples = collect_tile_samples(&self.bound_tiles, match_kind, &scroll);
        let st = self.state.borrow();
        samples.iter().any(|s| !st.thumbnails.has_texture(&s.path) && !st.thumbnails.is_in_flight(&s.path) && s.x + s.w > 0.0 && s.x < vp_w && s.y + s.h > 0.0 && s.y < vp_h)
    }

    fn build_factory(
        kind: TileKind,
        tile_size: &Rc<Cell<i32>>,
        viewport_dirty: &Rc<Cell<bool>>,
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
        let cb_status = Rc::clone(&callbacks.on_set_status);
        let cb_remove = Rc::clone(&callbacks.on_remove_from_album);
        let cb_trash_rejects = Rc::clone(&callbacks.on_trash_selected_rejects);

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

            let flag_badge = gtk4::Image::new();
            flag_badge.set_pixel_size(if matches!(kind, TileKind::Filmstrip) { 11 } else { 12 });
            flag_badge.add_css_class("tile-flag-badge");
            flag_badge.set_halign(gtk4::Align::Start);
            flag_badge.set_valign(gtk4::Align::Start);
            flag_badge.set_margin_start(4);
            flag_badge.set_margin_top(4);
            flag_badge.set_visible(false);
            overlay.add_overlay(&flag_badge);

            let raw_badge = match kind {
                TileKind::Grid => {
                    root.add_css_class("grid-tile");
                    let w = ts_setup.get().max(GRID_TILE_SIZE_MIN as i32);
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
            rating_label.set_visible(false);

            let name_label = match kind {
                TileKind::Grid => {
                    rating_label.add_css_class("grid-rating-label");
                    rating_label.set_xalign(1.0);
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
                    rating_label.add_css_class("filmstrip-rating-badge");
                    rating_label.set_halign(gtk4::Align::End);
                    rating_label.set_valign(gtk4::Align::End);
                    rating_label.set_margin_end(4);
                    rating_label.set_margin_bottom(4);
                    overlay.add_overlay(&rating_label);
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
                    if n_press < 2 && shift {
                        st.library.select_range_to(&path);
                    } else if n_press < 2 && ctrl {
                        st.library.toggle_select(&path);
                    } else if n_press < 2
                        && matches!(kind, TileKind::Grid)
                        && st.library.is_bulk_selection_mode()
                    {
                        st.library.toggle_bulk_selection_for(&path);
                    } else {
                        st.library.select_single(&path);
                    }
                }
                if let Some(sw) = g.widget().and_then(|w| w.ancestor(gtk4::ScrolledWindow::static_type())) {
                    sw.grab_focus();
                } else if let Some(win) = g.widget().and_then(|w| w.root()).and_downcast::<gtk4::Window>() {
                    gtk4::prelude::GtkWindowExt::set_focus(&win, None::<&gtk4::Widget>);
                }
                cb_sel_c();
                if (matches!(kind, TileKind::Filmstrip) && !ctrl && !shift) || n_press >= 2 {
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
            attach_tile_context_menu(
                &root,
                &tile_id,
                &bt_setup,
                &st_setup,
                &cb_activate,
                &cb_status,
                &cb_remove,
                &cb_trash_rejects,
            );

            let tile_refs = TileRefs {
                kind,
                path: String::new(),
                root: root.clone(),
                picture,
                name_label,
                rating_label,
                flag_badge,
                raw_badge,
            };
            bt_setup.borrow_mut().insert(tile_id, tile_refs);
            item.set_child(Some(&root));
        });

        let bt_bind = Rc::clone(bound_tiles);
        let st_bind = Rc::clone(state);
        let vd_bind = Rc::clone(viewport_dirty);
        factory.connect_bind(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else { return; };
            let Some(str_obj) = item.item().and_downcast::<gtk4::StringObject>() else { return; };
            let Some(child) = item.child() else { return; };
            let tile_id = child.widget_name().to_string();
            let path = str_obj.string().to_string();
            {
                let st = st_bind.borrow();
                let mut bt = bt_bind.borrow_mut();
                if let Some(tile) = bt.get_mut(&tile_id) {
                    tile.path = path;
                    apply_tile_state(tile, &st);
                }
            }
            vd_bind.set(true);
        });

        let bt_unbind = Rc::clone(bound_tiles);
        let vd_unbind = Rc::clone(viewport_dirty);
        factory.connect_unbind(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else { return; };
            let Some(child) = item.child() else { return; };
            let tile_id = child.widget_name().to_string();
            if let Some(tile) = bt_unbind.borrow_mut().get_mut(&tile_id) {
                tile.path.clear();
                tile.picture.set_paintable(None::<&gdk::Paintable>);
            }
            vd_unbind.set(true);
        });

        let bt_teardown = Rc::clone(bound_tiles);
        factory.connect_teardown(move |_f, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else { return; };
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
        drag.set_actions(gdk::DragAction::COPY | gdk::DragAction::MOVE);
        let bt_src = Rc::downgrade(bound_tiles);
        let id_src = tile_id.to_string();
        drag.connect_prepare(move |_d, _x, _y| {
            let bt_cell = bt_src.upgrade()?;
            let path = bt_cell.borrow().get(&id_src)?.path.clone();
            if path.is_empty() {
                return None;
            }
            Some(gdk::ContentProvider::for_value(&path.to_value()))
        });
        root.add_controller(drag);

        let drop = gtk4::DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
        let root_m = root.downgrade();
        let st_m = Rc::clone(state);
        drop.connect_motion(move |_t, x, _y| {
            let Some(w) = root_m.upgrade() else {
                return gdk::DragAction::empty();
            };
            let in_album = matches!(st_m.borrow().library.scope(), LibraryScope::ManualAlbum { .. });
            if !in_album {
                w.remove_css_class("drop-insert-before");
                w.remove_css_class("drop-insert-after");
                return gdk::DragAction::empty();
            }
            let (add, rem) = if x < w.width().max(1) as f64 * 0.5 { ("drop-insert-before", "drop-insert-after") } else { ("drop-insert-after", "drop-insert-before") };
            w.add_css_class(add);
            w.remove_css_class(rem);
            gdk::DragAction::MOVE
        });
        let root_l = root.downgrade();
        drop.connect_leave(move |_t| {
            if let Some(w) = root_l.upgrade() {
                w.remove_css_class("drop-insert-before");
                w.remove_css_class("drop-insert-after");
            }
        });
        let bt_dst = Rc::downgrade(bound_tiles);
        let st_dst = Rc::clone(state);
        let id_dst = tile_id.to_string();
        let cb_re = Rc::clone(on_reorder);
        let root_d = root.downgrade();
        drop.connect_drop(move |_t, val, x, _y| {
            let insert_after = if let Some(w) = root_d.upgrade() {
                w.remove_css_class("drop-insert-before");
                w.remove_css_class("drop-insert-after");
                x >= w.width().max(1) as f64 * 0.5
            } else {
                false
            };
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
                let insertion_idx = if insert_after {
                    target_idx + 1
                } else {
                    target_idx
                };
                let mut moving = st.library.selected_paths();
                if !moving.contains(&src_path) {
                    moving = vec![src_path];
                }
                let (entries, _) =
                    st.library
                        .reorder_manual_album_selection(&album_name, &moving, insertion_idx);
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
