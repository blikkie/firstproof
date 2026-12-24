use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

use firstproof_engine::normalize_catalog_status;
use gtk4::gdk;
use gtk4::prelude::*;

use crate::state::DarkroomAppState;

#[derive(Clone, Copy)]
pub(super) enum TileKind {
    Grid,
    Filmstrip,
}

#[derive(Clone)]
pub(super) struct TileRefs {
    pub(super) kind: TileKind,
    pub(super) path: String,
    pub(super) root: gtk4::Box,
    pub(super) picture: gtk4::Picture,
    pub(super) name_label: Option<gtk4::Label>,
    pub(super) rating_label: gtk4::Label,
    pub(super) flag_label: gtk4::Label,
    pub(super) raw_badge: Option<gtk4::Label>,
}

pub(super) fn apply_tile_state(tile: &TileRefs, st: &DarkroomAppState) {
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

/// Measured widget rectangle of a bound tile relative to its `GtkScrolledWindow` viewport.
#[derive(Clone, Debug)]
pub struct TileBoundsSample {
    pub path: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Partitions bound tiles into `on_screen` (strictly intersecting `[0..vp_w, 0..vp_h]`) and
/// `prefetch` (off-screen tiles within 1 viewport margin, capped at `max_prefetch`), ignoring
/// anything farther away.
///
/// * Grid (`horizontal == false`): `on_screen` sorts top-to-bottom, left-to-right.
/// * Filmstrip (`horizontal == true`): `on_screen` sorts center-outward so the active frame leads.
pub fn rank_viewport_tiles(
    tiles: &[TileBoundsSample],
    vp_w: f32,
    vp_h: f32,
    horizontal: bool,
    max_prefetch: usize,
) -> (Vec<String>, Vec<String>) {
    if vp_w <= 1.0 || vp_h <= 1.0 {
        return (Vec::new(), Vec::new());
    }

    let mut visible: Vec<&TileBoundsSample> = Vec::new();
    let mut near: Vec<(f32, f32, &TileBoundsSample)> = Vec::new();
    let center_x = vp_w * 0.5;
    let center_y = vp_h * 0.5;

    for tile in tiles {
        if tile.path.is_empty() || tile.w <= 0.0 || tile.h <= 0.0 {
            continue;
        }
        let intersects = tile.x + tile.w > 0.0
            && tile.x < vp_w
            && tile.y + tile.h > 0.0
            && tile.y < vp_h;
        if intersects {
            visible.push(tile);
            continue;
        }

        if horizontal {
            let gap = if tile.x + tile.w <= 0.0 {
                -(tile.x + tile.w)
            } else if tile.x >= vp_w {
                tile.x - vp_w
            } else {
                0.0
            };
            if gap <= vp_w {
                near.push((gap, tile.y, tile));
            }
        } else {
            let gap = if tile.y + tile.h <= 0.0 {
                -(tile.y + tile.h)
            } else if tile.y >= vp_h {
                tile.y - vp_h
            } else {
                0.0
            };
            if gap <= vp_h {
                near.push((gap, (tile.x - center_x).abs(), tile));
            }
        }
    }

    if horizontal {
        visible.sort_by(|a, b| {
            let da = ((a.x + a.w * 0.5) - center_x).abs();
            let db = ((b.x + b.w * 0.5) - center_x).abs();
            da.total_cmp(&db)
        });
    } else {
        visible.sort_by(|a, b| {
            let dya = ((a.y + a.h * 0.5) - center_y).abs();
            let dyb = ((b.y + b.h * 0.5) - center_y).abs();
            let dxa = ((a.x + a.w * 0.5) - center_x).abs();
            let dxb = ((b.x + b.w * 0.5) - center_x).abs();
            dya.total_cmp(&dyb).then_with(|| dxa.total_cmp(&dxb))
        });
    }

    near.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| Ordering::Equal)
    });

    let on_screen = visible.into_iter().map(|t| t.path.clone()).collect();
    let prefetch = near
        .into_iter()
        .take(max_prefetch)
        .map(|(_, _, t)| t.path.clone())
        .collect();
    (on_screen, prefetch)
}

/// Computes an anchor-centered slice `[active, +1, -1, +2, -2, ...]` used only on initial
/// pre-layout frames before widget bounds have been allocated.
pub fn radiating_paths_around_active(
    visible: &[String],
    active_idx: Option<usize>,
    limit: usize,
) -> Vec<String> {
    if visible.is_empty() || limit == 0 {
        return Vec::new();
    }
    let anchor = active_idx.unwrap_or(0).min(visible.len().saturating_sub(1));
    let mut out = Vec::with_capacity(limit.min(visible.len()));
    out.push(visible[anchor].clone());
    let mut step = 1usize;
    while out.len() < limit && (anchor + step < visible.len() || step <= anchor) {
        if let Some(p) = visible.get(anchor + step) {
            out.push(p.clone());
            if out.len() >= limit {
                break;
            }
        }
        if step <= anchor {
            out.push(visible[anchor - step].clone());
        }
        step += 1;
    }
    out
}

/// Connects value/page-size/adjustment-swap listeners on a `GtkScrollable` (`GridView`/`ListView`)
/// so any user scroll, resize, or model scroll sets `viewport_dirty` immediately.
pub fn wire_scroll_dirty(scrollable: &impl ScrollableExt, horizontal: bool, dirty: &Rc<Cell<bool>>) {
    let attach = |adj: Option<gtk4::Adjustment>, d: &Rc<Cell<bool>>| {
        let Some(adj) = adj else {
            return;
        };
        let d_val = Rc::clone(d);
        adj.connect_value_changed(move |_| d_val.set(true));
        let d_chg = Rc::clone(d);
        adj.connect_changed(move |_| d_chg.set(true));
    };

    if horizontal {
        attach(scrollable.hadjustment(), dirty);
        let d_not = Rc::clone(dirty);
        scrollable.connect_hadjustment_notify(move |s| attach(s.hadjustment(), &d_not));
    } else {
        attach(scrollable.vadjustment(), dirty);
        let d_not = Rc::clone(dirty);
        scrollable.connect_vadjustment_notify(move |s| attach(s.vadjustment(), &d_not));
    }
}

/// Computes the horizontal scroll offset centering `idx` in a uniform `total_items` track,
/// clamping naturally at `[lower, max(lower, upper - page_size)]`.
pub fn compute_centered_scroll_offset(
    idx: usize,
    total_items: usize,
    lower: f64,
    upper: f64,
    page_size: f64,
) -> f64 {
    if total_items == 0 || page_size <= 1.0 || upper <= lower + page_size {
        return lower;
    }
    let item_span = (upper - lower) / total_items as f64;
    let item_center = lower + (idx as f64 + 0.5) * item_span;
    let max_val = (upper - page_size).max(lower);
    (item_center - page_size * 0.5).clamp(lower, max_val)
}

/// Centers a horizontal `GtkListView` on `idx` using `bound_span` `(rect.x, rect.width)` when the
/// tile is already realized, or `compute_centered_scroll_offset` fallback while scrolling into view.
pub fn center_horizontal_list_on_index(
    list_view: &gtk4::ListView,
    idx: u32,
    total_items: usize,
    bound_span: Option<(f32, f32)>,
) {
    if idx as usize >= total_items {
        return;
    }
    if let (Some(scroll), Some(adj)) = (list_view.parent(), list_view.hadjustment()) {
        let vp_w = scroll.width() as f64;
        let lower = adj.lower();
        let page = adj.page_size();
        let upper = adj.upper();
        if vp_w > 1.0 && upper > lower + page && page > 1.0 {
            let max_val = (upper - page).max(lower);
            if let Some((rx, rw)) = bound_span {
                let delta = (rx as f64 + rw as f64 * 0.5) - vp_w * 0.5;
                adj.set_value((adj.value() + delta).clamp(lower, max_val));
                return;
            }
            adj.set_value(compute_centered_scroll_offset(
                idx as usize,
                total_items,
                lower,
                upper,
                page,
            ));
            return;
        }
    }
    list_view.scroll_to(idx, gtk4::ListScrollFlags::NONE, None);
}

/// Attaches a right-click context popover to a Grid or Filmstrip tile with Open, Culling flags,
/// and native `FileLauncher::open_containing_folder` Reveal in File Manager.
pub(super) fn attach_tile_context_menu(
    root: &gtk4::Box,
    tile_id: &str,
    bound_tiles: &Rc<RefCell<std::collections::HashMap<String, TileRefs>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_open: &Rc<dyn Fn(String)>,
    on_set_status: &Rc<dyn Fn(String, &'static str)>,
    on_remove_from_album: &Rc<dyn Fn(String)>,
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
    rclick.connect_pressed(move |_g, _n, x, y| {
        let in_manual = matches!(
            st_c.borrow().library.scope(),
            firstproof_app_core::LibraryScope::ManualAlbum { .. }
        );
        if let Some(btn) = rm_w.upgrade() {
            btn.set_visible(in_manual);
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

/// Accepts external files or folders dropped onto the Contact Sheet Grid from a file manager.
pub(super) fn attach_external_file_drop(
    widget: &impl IsA<gtk4::Widget>,
    on_drop_external: Rc<dyn Fn(std::path::PathBuf)>,
) {
    let drop = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    drop.connect_drop(move |_t, val, _x, _y| {
        let Ok(list) = val.get::<gdk::FileList>() else {
            return false;
        };
        for file in list.files() {
            if let Some(path) = file.path() {
                if path.is_dir() || crate::io::is_supported_photo_path(&path) {
                    on_drop_external(path);
                    return true;
                }
            }
        }
        false
    });
    widget.add_controller(drop);
}

/// Measures the actual column count rendered inside `GtkGridView` by grouping allocated tile
/// `(x, y)` origins into rows (within `6.0px` `y` tolerance) and counting distinct `x` columns
/// (within `10.0px` tolerance) so pooled/overlapping tiles at `(0, 0)` never inflate the count.
pub fn measure_grid_columns(coords: &[(f32, f32)]) -> Option<usize> {
    if coords.len() < 2 {
        return None;
    }
    let mut rows: Vec<(f32, Vec<f32>)> = Vec::new();
    for &(x, y) in coords {
        if let Some((_, xs)) = rows.iter_mut().find(|(ry, _)| (*ry - y).abs() <= 6.0) {
            if !xs.iter().any(|rx| (*rx - x).abs() <= 10.0) {
                xs.push(x);
            }
        } else {
            rows.push((y, vec![x]));
        }
    }
    rows.into_iter()
        .map(|(_, xs)| xs.len())
        .max()
        .map(|c| c.clamp(1, 12))
}

/// Collects allocated widget rectangles for bound tiles matching `match_kind`.
pub(super) fn collect_tile_samples(
    bound_tiles: &RefCell<std::collections::HashMap<String, TileRefs>>,
    match_kind: TileKind,
    scroll: &gtk4::Widget,
) -> Vec<TileBoundsSample> {
    bound_tiles.borrow().values().filter(|t| matches!((t.kind, match_kind), (TileKind::Grid, TileKind::Grid) | (TileKind::Filmstrip, TileKind::Filmstrip)) && !t.path.is_empty()).filter_map(|t| {
        t.root.compute_bounds(scroll).map(|r| TileBoundsSample {
            path: t.path.clone(), x: r.x(), y: r.y(), w: r.width(), h: r.height(),
        })
    }).collect()
}

/// Returns the top-left visible tile path for scroll anchoring, or `None` when near the top.
pub fn find_top_visible_path(samples: &[TileBoundsSample], vp_w: f32, vp_h: f32, scroll_y: f64) -> Option<String> {
    if scroll_y <= 24.0 || vp_w <= 1.0 || vp_h <= 1.0 { return None; }
    samples
        .iter()
        .filter(|s| !s.path.is_empty() && s.w > 0.0 && s.h > 0.0 && s.x + s.w > 0.0 && s.x < vp_w && s.y + s.h > 0.0 && s.y < vp_h)
        .min_by(|a, b| a.y.max(0.0).total_cmp(&b.y.max(0.0)).then_with(|| a.x.max(0.0).total_cmp(&b.x.max(0.0))))
        .map(|s| s.path.clone())
}

/// Resolves `anchor_path` in `new_paths`, or radiates outward in `old_paths` for the nearest survivor.
pub fn resolve_anchor_index(anchor_path: &str, old_paths: &[String], new_paths: &[String]) -> Option<usize> {
    if new_paths.is_empty() { return None; }
    if let Some(i) = new_paths.iter().position(|p| p == anchor_path) { return Some(i); }
    let old_idx = old_paths.iter().position(|p| p == anchor_path)?;
    let index_map: std::collections::HashMap<&str, usize> = new_paths.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
    let max_step = old_idx.max(old_paths.len().saturating_sub(1 + old_idx));
    for step in 1..=max_step {
        if let Some(&ni) = old_paths.get(old_idx + step).and_then(|p| index_map.get(p.as_str())) { return Some(ni); }
        if step <= old_idx {
            if let Some(&ni) = old_paths.get(old_idx - step).and_then(|p| index_map.get(p.as_str())) { return Some(ni); }
        }
    }
    None
}

/// Coalesces thumbnail queue churn while the user actively flings the horizontal filmstrip.
pub struct ScrollPauseThrottle {
    pause_ms: u64,
    last_scroll_ms: Option<u64>,
    pending_after_pause: bool,
}

impl ScrollPauseThrottle {
    pub fn new(pause_ms: u64) -> Self {
        Self { pause_ms, last_scroll_ms: None, pending_after_pause: false }
    }
    pub fn record_scroll(&mut self, now_ms: u64) {
        self.last_scroll_ms = Some(now_ms);
        self.pending_after_pause = true;
    }
    pub fn is_actively_scrolling(&self, now_ms: u64) -> bool {
        self.pending_after_pause && self.last_scroll_ms.is_some_and(|t| now_ms.saturating_sub(t) < self.pause_ms)
    }
    pub fn can_reconcile(&mut self, now_ms: u64, force: bool) -> bool {
        if force {
            self.pending_after_pause = false;
            return true;
        }
        if !self.pending_after_pause { return true; }
        if self.last_scroll_ms.is_some_and(|t| now_ms.saturating_sub(t) >= self.pause_ms) {
            self.pending_after_pause = false;
            return true;
        }
        false
    }
}

/// Connects horizontal filmstrip scroll events to `ScrollPauseThrottle` and `viewport_dirty`.
pub(super) fn wire_filmstrip_scroll_throttle(
    scrollable: &impl ScrollableExt,
    dirty: &Rc<Cell<bool>>,
    throttle: &Rc<RefCell<ScrollPauseThrottle>>,
    epoch: std::time::Instant,
) {
    let attach = move |adj: Option<gtk4::Adjustment>, d: &Rc<Cell<bool>>, th: &Rc<RefCell<ScrollPauseThrottle>>| {
        let Some(adj) = adj else { return; };
        let (d_v, th_v) = (Rc::clone(d), Rc::clone(th));
        adj.connect_value_changed(move |_| {
            th_v.borrow_mut().record_scroll(epoch.elapsed().as_millis() as u64);
            d_v.set(true);
        });
        let d_c = Rc::clone(d);
        adj.connect_changed(move |_| d_c.set(true));
    };
    attach(scrollable.hadjustment(), dirty, throttle);
    let (d_n, th_n) = (Rc::clone(dirty), Rc::clone(throttle));
    scrollable.connect_hadjustment_notify(move |s| attach(s.hadjustment(), &d_n, &th_n));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_grid_columns_counts_tiles_in_full_row() {
        let mut coords: Vec<(f32, f32)> = std::iter::repeat_n((0.0, 0.0), 10).collect();
        for col in 0..5 {
            coords.push((col as f32 * 180.0, 10.0));
            coords.push((col as f32 * 180.0, 180.0));
        }
        coords.push((0.0, 350.0));
        coords.push((180.0, 350.0));
        assert_eq!(measure_grid_columns(&coords), Some(5));
        assert_eq!(measure_grid_columns(&[(0.0, 10.0)]), None);
    }

    #[test]
    fn rank_viewport_tiles_puts_center_grid_first_and_excludes_far_tiles() {
        let samples = vec![
            TileBoundsSample {
                path: "far_bottom.dng".into(),
                x: 10.0,
                y: 2500.0,
                w: 160.0,
                h: 120.0,
            },
            TileBoundsSample {
                path: "near_below.dng".into(),
                x: 10.0,
                y: 650.0,
                w: 160.0,
                h: 120.0,
            },
            TileBoundsSample {
                path: "top_edge.dng".into(),
                x: 320.0,
                y: 10.0,
                w: 160.0,
                h: 120.0,
            },
            TileBoundsSample {
                path: "center_middle.dng".into(),
                x: 320.0,
                y: 240.0,
                w: 160.0,
                h: 120.0,
            },
            TileBoundsSample {
                path: "center_left.dng".into(),
                x: 20.0,
                y: 240.0,
                w: 160.0,
                h: 120.0,
            },
            TileBoundsSample {
                path: "far_above.dng".into(),
                x: 10.0,
                y: -1500.0,
                w: 160.0,
                h: 120.0,
            },
        ];

        let (on_screen, prefetch) = rank_viewport_tiles(&samples, 800.0, 600.0, false, 16);
        assert_eq!(
            on_screen,
            vec!["center_middle.dng", "center_left.dng", "top_edge.dng"]
        );
        assert_eq!(prefetch, vec!["near_below.dng"]);
    }

    #[test]
    fn compute_centered_scroll_offset_centers_middle_and_clamps_ends() {
        // 20 items * 100px = 2000px track inside an 800px viewport.
        assert!((compute_centered_scroll_offset(0, 20, 0.0, 2000.0, 800.0) - 0.0).abs() < 1e-6);
        assert!((compute_centered_scroll_offset(1, 20, 0.0, 2000.0, 800.0) - 0.0).abs() < 1e-6);
        // Item 10 center = 1050 -> target = 1050 - 400 = 650.
        assert!((compute_centered_scroll_offset(10, 20, 0.0, 2000.0, 800.0) - 650.0).abs() < 1e-6);
        // Last item clamps to 2000 - 800 = 1200.
        assert!((compute_centered_scroll_offset(19, 20, 0.0, 2000.0, 800.0) - 1200.0).abs() < 1e-6);
    }

    #[test]
    fn rank_viewport_tiles_sorts_filmstrip_center_outward() {
        let samples = vec![
            TileBoundsSample {
                path: "left_edge.dng".into(),
                x: 10.0,
                y: 0.0,
                w: 96.0,
                h: 72.0,
            },
            TileBoundsSample {
                path: "center.dng".into(),
                x: 350.0,
                y: 0.0,
                w: 96.0,
                h: 72.0,
            },
            TileBoundsSample {
                path: "right_near.dng".into(),
                x: 460.0,
                y: 0.0,
                w: 96.0,
                h: 72.0,
            },
            TileBoundsSample {
                path: "just_off_right.dng".into(),
                x: 820.0,
                y: 0.0,
                w: 96.0,
                h: 72.0,
            },
        ];
        let (on_screen, prefetch) = rank_viewport_tiles(&samples, 800.0, 100.0, true, 8);
        assert_eq!(on_screen, vec!["center.dng", "right_near.dng", "left_edge.dng"]);
        assert_eq!(prefetch, vec!["just_off_right.dng"]);
    }

    #[test]
    fn radiating_paths_starts_at_active_index() {
        let vis: Vec<String> = (0..10).map(|i| format!("{i}.dng")).collect();
        assert_eq!(radiating_paths_around_active(&vis, Some(5), 5), vec!["5.dng", "6.dng", "4.dng", "7.dng", "3.dng"]);
    }

    #[test]
    fn find_top_visible_path_returns_top_left_tile_and_skips_near_top() {
        let tile = |path: &str, x: f32, y: f32| TileBoundsSample { path: path.into(), x, y, w: 120.0, h: 100.0 };
        let samples = vec![tile("off.dng", 0.0, -140.0), tile("top_right.dng", 200.0, 12.0), tile("top_left.dng", 20.0, 12.0), tile("row2.dng", 20.0, 140.0)];
        assert_eq!(find_top_visible_path(&samples, 600.0, 400.0, 10.0), None);
        assert_eq!(find_top_visible_path(&samples, 600.0, 400.0, 180.0), Some("top_left.dng".into()));
    }

    #[test]
    fn resolve_anchor_index_matches_exact_or_nearest_surviving_neighbor() {
        let old: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|s| s.to_string()).collect();
        let kept: Vec<String> = ["a", "c", "e"].iter().map(|s| s.to_string()).collect();
        let disjoint: Vec<String> = ["x", "y"].iter().map(|s| s.to_string()).collect();
        assert_eq!(resolve_anchor_index("c", &old, &kept), Some(1));
        assert_eq!(resolve_anchor_index("b", &old, &kept), Some(1)); // +1 neighbor "c"
        assert_eq!(resolve_anchor_index("d", &old, &kept), Some(2)); // +1 neighbor "e"
        assert_eq!(resolve_anchor_index("c", &old, &disjoint), None);
    }

    #[test]
    fn scroll_pause_throttle_defers_during_fling_and_fires_after_pause() {
        let mut th = ScrollPauseThrottle::new(120);
        assert!(th.can_reconcile(0, false));
        th.record_scroll(100);
        assert!(th.is_actively_scrolling(150));
        assert!(!th.can_reconcile(219, false));
        assert!(!th.is_actively_scrolling(220));
        assert!(th.can_reconcile(220, false));
        th.record_scroll(300);
        assert!(th.can_reconcile(310, true));
        assert!(!th.is_actively_scrolling(315));
    }
}
