use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use firstproof_app_core::{
    LibraryScope, GRID_TILE_SIZE_MAX, GRID_TILE_SIZE_MIN,
};
pub use firstproof_app_core::{
    align_tile_top_scroll_y, resolve_restored_scroll_y, GridScrollMemory, SavedGridScroll,
};
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use serde_json::{json, Value};

use super::grid_viewport::{
    collect_tile_samples, find_top_visible_path, tile_is_mapped, TileKind, TileRefs,
};
use crate::state::{DarkroomAppState, ViewMode};
use crate::workspace::save_workspace_preferences;

/// Builds a stable scope key combining active folder root and album/camera scope.
pub fn grid_scroll_scope_key(folder_root: Option<&Path>, scope: &LibraryScope) -> String {
    let owned = folder_root.map(|p| p.to_string_lossy().into_owned());
    firstproof_app_core::grid_scroll_scope_key(owned.as_deref(), scope)
}

const GRID_TOP_INSET: f64 = 10.0;
const SCROLL_ALIGN_MAX_ATTEMPTS: u8 = 5;
const SCROLL_ALIGN_RETRY_MS: u64 = 40;

fn measure_anchor_tile_top(
    gv: &gtk4::GridView,
    bound_tiles: &RefCell<HashMap<String, TileRefs>>,
    anchor_path: &str,
) -> Option<f32> {
    let scroll = gv.parent()?;
    bound_tiles.borrow().values().find_map(|tile| {
        (matches!(tile.kind, TileKind::Grid)
            && tile.path == anchor_path
            && tile_is_mapped(&tile.root))
        .then(|| tile.root.compute_bounds(&scroll).map(|r| r.y()))?
    })
}

fn align_anchor_with_retries(
    gv_w: glib::WeakRef<gtk4::GridView>,
    bt_w: Rc<RefCell<HashMap<String, TileRefs>>>,
    vd_w: Rc<Cell<bool>>,
    fg_w: Rc<Cell<u64>>,
    fgen: u64,
    idx: u32,
    anchor_path: String,
    attempts_left: u8,
) {
    glib::timeout_add_local_once(
        std::time::Duration::from_millis(SCROLL_ALIGN_RETRY_MS),
        move || {
            if fg_w.get() != fgen {
                return;
            }
            let Some(gv) = gv_w.upgrade() else { return };
            let Some(vadj) = gv.vadjustment() else { return };
            let Some(tile_top_y) = measure_anchor_tile_top(&gv, &bt_w, &anchor_path) else {
                gv.scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
                vd_w.set(true);
                if attempts_left > 1 {
                    align_anchor_with_retries(
                        gv_w,
                        bt_w,
                        vd_w,
                        fg_w,
                        fgen,
                        idx,
                        anchor_path,
                        attempts_left - 1,
                    );
                }
                return;
            };
            let current_y = vadj.value();
            let delta = tile_top_y as f64 - GRID_TOP_INSET;
            let target = align_tile_top_scroll_y(
                current_y,
                tile_top_y as f64,
                GRID_TOP_INSET,
                vadj.upper(),
                vadj.page_size(),
            );
            if delta.abs() <= 2.0 || (target - current_y).abs() <= 1.0 {
                vd_w.set(true);
                return;
            }
            vadj.set_value(target);
            vd_w.set(true);
            if attempts_left > 1 {
                align_anchor_with_retries(
                    gv_w,
                    bt_w,
                    vd_w,
                    fg_w,
                    fgen,
                    idx,
                    anchor_path,
                    attempts_left - 1,
                );
            }
        },
    );
}

/// Returns the current top-visible Grid tile path relative to the scroll viewport.
pub(super) fn current_top_visible_anchor(
    gv: &gtk4::GridView,
    bound_tiles: &RefCell<HashMap<String, TileRefs>>,
) -> Option<String> {
    let scroll = gv.parent()?;
    let vadj = gv.vadjustment()?;
    let samples = collect_tile_samples(bound_tiles, TileKind::Grid, &scroll);
    find_top_visible_path(&samples, scroll.width() as f32, scroll.height() as f32, vadj.value())
}

/// Records the active Grid scope's scroll position into `scroll_memory` and `workspace_prefs`
/// before leaving Grid mode (e.g. entering Detail view).
pub(super) fn capture_active_grid_scroll(
    gv: &gtk4::GridView,
    bound_tiles: &RefCell<HashMap<String, TileRefs>>,
    scroll_memory: &RefCell<GridScrollMemory>,
    state: &RefCell<DarkroomAppState>,
) {
    let (in_grid, scope_key) = {
        let st = state.borrow();
        (
            st.view_mode == ViewMode::Grid,
            grid_scroll_scope_key(st.folder_root.as_deref(), st.library.scope()),
        )
    };
    if !in_grid {
        return;
    }
    let Some(y) = gv.vadjustment().map(|a| a.value()) else {
        return;
    };
    let anchor = current_top_visible_anchor(gv, bound_tiles);
    scroll_memory
        .borrow_mut()
        .record_scroll(scope_key, SavedGridScroll { y, anchor_path: anchor });
    let map = scroll_memory.borrow().saved_anchors_map();
    state.borrow_mut().workspace_prefs.last_scroll_anchor_per_scope = map;
}

/// Snapshots per-scope anchor paths including the active Grid scope's live viewport anchor.
pub(super) fn snapshot_grid_scroll_anchors(
    gv: &gtk4::GridView,
    bound_tiles: &RefCell<HashMap<String, TileRefs>>,
    scroll_memory: &RefCell<GridScrollMemory>,
    state: &RefCell<DarkroomAppState>,
) -> HashMap<String, String> {
    let mut map = scroll_memory.borrow().saved_anchors_map();
    let (in_grid, scope_key) = {
        let st = state.borrow();
        (
            st.view_mode == ViewMode::Grid,
            grid_scroll_scope_key(st.folder_root.as_deref(), st.library.scope()),
        )
    };
    if in_grid {
        let at_top = gv.vadjustment().is_some_and(|a| a.value() <= 1.0);
        if at_top {
            map.remove(&scope_key);
        } else if let Some(anchor) = current_top_visible_anchor(gv, bound_tiles) {
            map.insert(scope_key, anchor);
        }
    }
    map
}

/// Produces a live diagnostic snapshot of the Contact Sheet Grid scroll state for Debug IPC.
pub(super) fn inspect_grid_scroll_json(
    gv: &gtk4::GridView,
    bound_tiles: &RefCell<HashMap<String, TileRefs>>,
    scroll_memory: &RefCell<GridScrollMemory>,
    state: &RefCell<DarkroomAppState>,
) -> Value {
    let (scope_key, visible_count) = {
        let st = state.borrow();
        (
            grid_scroll_scope_key(st.folder_root.as_deref(), st.library.scope()),
            st.library.visible_paths().len(),
        )
    };
    let (scroll_y, upper, page_size) = gv
        .vadjustment()
        .map(|a| (a.value(), a.upper(), a.page_size()))
        .unwrap_or((0.0, 0.0, 0.0));
    let (vp_w, vp_h, top_path, top_tile_y) = if let Some(scroll) = gv.parent() {
        let w = scroll.width() as f32;
        let h = scroll.height() as f32;
        let samples = collect_tile_samples(bound_tiles, TileKind::Grid, &scroll);
        let top = find_top_visible_path(&samples, w, h, scroll_y);
        let top_y = top
            .as_deref()
            .and_then(|p| samples.iter().find(|s| s.path == p).map(|s| s.y as f64));
        (w as f64, h as f64, top, top_y)
    } else {
        (0.0, 0.0, None, None)
    };
    let (bound_count, mapped_count) = {
        let bt = bound_tiles.borrow();
        let grid_tiles = bt
            .values()
            .filter(|t| matches!(t.kind, TileKind::Grid) && !t.path.is_empty());
        let mut bound = 0usize;
        let mut mapped = 0usize;
        for t in grid_tiles {
            bound += 1;
            if tile_is_mapped(&t.root) {
                mapped += 1;
            }
        }
        (bound, mapped)
    };
    let (saved_anchor, saved_y) = {
        let mem = scroll_memory.borrow();
        let saved = mem.saved_scroll(&scope_key);
        (
            saved.and_then(|s| s.anchor_path.clone()),
            saved.map(|s| s.y),
        )
    };
    let anchor_tile_y = saved_anchor
        .as_deref()
        .and_then(|p| measure_anchor_tile_top(gv, bound_tiles, p))
        .map(|y| y as f64);
    json!({
        "status": "ok",
        "scrollY": scroll_y,
        "upper": upper,
        "pageSize": page_size,
        "viewportWidth": vp_w,
        "viewportHeight": vp_h,
        "scopeKey": scope_key,
        "topVisiblePath": top_path,
        "topVisibleTileY": top_tile_y,
        "savedAnchorPath": saved_anchor,
        "savedY": saved_y,
        "visibleCount": visible_count,
        "boundTileCount": bound_count,
        "mappedTileCount": mapped_count,
        "anchorTileY": anchor_tile_y,
    })
}

/// Schedules a deferred scroll restore after `GtkGridView` re-layouts.
///
/// `scroll_to(idx, NONE, None)` only brings `idx` into view (often at the bottom edge when
/// jumping down from a shorter album), so after GTK realizes the row we measure the anchor
/// tile's bounds and align its top edge with `GRID_TOP_INSET`. This stays accurate across
/// window resizes, column-count changes, and tile-size changes. Pixel `saved.y` is used only
/// as a fallback when no anchor item exists in the target scope.
pub(super) fn schedule_grid_scroll_restore(
    gv: &gtk4::GridView,
    bound_tiles: &Rc<RefCell<HashMap<String, TileRefs>>>,
    vd: &Rc<Cell<bool>>,
    fgen_cell: &Rc<Cell<u64>>,
    fgen: u64,
    saved: Option<SavedGridScroll>,
    anchor_idx: Option<u32>,
) {
    let (gv_w, bt_w, vd_w, fg_w) = (
        gv.downgrade(),
        Rc::clone(bound_tiles),
        Rc::clone(vd),
        Rc::clone(fgen_cell),
    );
    glib::idle_add_local_once(move || {
        if fg_w.get() != fgen {
            return;
        }
        let Some(gv) = gv_w.upgrade() else { return };
        let Some(ref saved) = saved else {
            if let Some(vadj) = gv.vadjustment() {
                vadj.set_value(0.0);
                vd_w.set(true);
            }
            return;
        };
        if let (Some(idx), Some(anchor_path)) = (anchor_idx, saved.anchor_path.clone()) {
            gv.scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
            vd_w.set(true);
            align_anchor_with_retries(
                gv_w,
                bt_w,
                vd_w,
                fg_w,
                fgen,
                idx,
                anchor_path,
                SCROLL_ALIGN_MAX_ATTEMPTS,
            );
            return;
        }
        let target_y = saved.y;
        let (gv_s, vd_s, fg_s) = (gv_w.clone(), Rc::clone(&vd_w), Rc::clone(&fg_w));
        glib::timeout_add_local_once(std::time::Duration::from_millis(48), move || {
            if fg_s.get() != fgen {
                return;
            }
            let Some(gv) = gv_s.upgrade() else { return };
            if let Some(vadj) = gv.vadjustment() {
                let upper = vadj.upper();
                let page = vadj.page_size();
                if upper > page {
                    vadj.set_value(resolve_restored_scroll_y(Some(target_y), upper, page));
                    vd_s.set(true);
                    return;
                }
            }
            let (gv_r, vd_r, fg_r) = (gv_s.clone(), Rc::clone(&vd_s), Rc::clone(&fg_s));
            glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
                if fg_r.get() != fgen {
                    return;
                }
                let Some(gv) = gv_r.upgrade() else { return };
                if let Some(vadj) = gv.vadjustment() {
                    let upper = vadj.upper();
                    let page = vadj.page_size();
                    let y = if upper > page {
                        resolve_restored_scroll_y(Some(target_y), upper, page)
                    } else {
                        0.0
                    };
                    vadj.set_value(y);
                    vd_r.set(true);
                }
            });
        });
    });
}

/// Configures the contact sheet thumbnail size slider (`100..=320`), preserving the top visible
/// tile anchor while resizing and debouncing `workspace.json` persistence on settle.
pub(super) fn wire_tile_size_scale(
    tile_size_scale: &gtk4::Scale,
    initial_tile: i32,
    tile_size: &Rc<Cell<i32>>,
    bound_tiles: &Rc<RefCell<HashMap<String, TileRefs>>>,
    viewport_dirty: &Rc<Cell<bool>>,
    contact_grid_view: &gtk4::GridView,
    model: &gio::ListStore,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let adj = gtk4::Adjustment::new(
        initial_tile as f64,
        GRID_TILE_SIZE_MIN,
        GRID_TILE_SIZE_MAX,
        8.0,
        24.0,
        0.0,
    );
    tile_size_scale.set_adjustment(&adj);
    let ts_cell = Rc::clone(tile_size);
    let bt_resize = Rc::clone(bound_tiles);
    let vd_resize = Rc::clone(viewport_dirty);
    let st_resize = Rc::clone(state);
    let gv_resize = contact_grid_view.downgrade();
    let model_resize = model.clone();
    let resize_anchor: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let resize_gen = Rc::new(Cell::new(0u64));
    let resize_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    tile_size_scale.connect_value_changed(move |sc| {
        let w = sc.value().round().clamp(GRID_TILE_SIZE_MIN, GRID_TILE_SIZE_MAX) as i32;
        ts_cell.set(w);
        if resize_anchor.borrow().is_none() {
            if let Some(gv) = gv_resize.upgrade() {
                if let (Some(scroll), Some(vadj)) = (gv.parent(), gv.vadjustment()) {
                    let samples = collect_tile_samples(&bt_resize, TileKind::Grid, &scroll);
                    *resize_anchor.borrow_mut() = find_top_visible_path(
                        &samples,
                        scroll.width() as f32,
                        scroll.height() as f32,
                        vadj.value(),
                    );
                }
            }
        }
        let h = (w * 3) / 4;
        let targets: Vec<(gtk4::Box, gtk4::Picture)> = bt_resize
            .borrow()
            .values()
            .filter(|t| matches!(t.kind, TileKind::Grid))
            .map(|t| (t.root.clone(), t.picture.clone()))
            .collect();
        for (root, pic) in targets {
            root.set_width_request(w);
            pic.set_size_request(w - 12, h);
        }
        vd_resize.set(true);
        let gen = resize_gen.get().wrapping_add(1);
        resize_gen.set(gen);
        if let Some(anchor) = resize_anchor.borrow().clone() {
            let (gv_w, m_r, g_r, g_c) = (
                gv_resize.clone(),
                model_resize.clone(),
                Rc::clone(&resize_gen),
                Rc::clone(&vd_resize),
            );
            glib::idle_add_local_once(move || {
                if g_r.get() != gen {
                    return;
                }
                let Some(gv) = gv_w.upgrade() else { return };
                if let Some(idx) = (0..m_r.n_items()).find(|&i| {
                    m_r.item(i)
                        .and_downcast::<gtk4::StringObject>()
                        .is_some_and(|s| s.string() == anchor)
                }) {
                    gv.scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
                    g_c.set(true);
                }
            });
        }
        if let Some(old) = resize_timer.borrow_mut().take() {
            old.remove();
        }
        let (ra_c, rg_c, rt_c, st_save) = (
            Rc::clone(&resize_anchor),
            Rc::clone(&resize_gen),
            Rc::clone(&resize_timer),
            Rc::clone(&st_resize),
        );
        *resize_timer.borrow_mut() = Some(glib::timeout_add_local_once(
            std::time::Duration::from_millis(200),
            move || {
                rt_c.borrow_mut().take();
                if rg_c.get() == gen {
                    *ra_c.borrow_mut() = None;
                    let mut st = st_save.borrow_mut();
                    st.workspace_prefs.set_grid_tile_size(w as f64);
                    if let Err(err) = save_workspace_preferences(&st.host, &st.workspace_prefs) {
                        eprintln!("firstproof-linux: failed to save grid tile size: {err}");
                    }
                }
            },
        ));
    });
}
