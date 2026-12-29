use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use firstproof_app_core::{
    AppEffect, GridDirection, LibraryFilter, LibraryPhotoItem, LibraryScope, PlatformHost,
    ViewportTool, WorkspaceScope,
};
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::catalog::{
    add_paths_to_album_on_disk, persist_batch_rating_db, persist_batch_status_db,
    spawn_batch_rating_xmp_writes, spawn_batch_status_xmp_writes, spawn_xmp_edits_save,
};
use crate::io::{decode_photo_from_path, scan_supported_photos_in_dir, LoadedPhoto};
use crate::state::{DarkroomAppState, ViewMode};
use crate::thumbnails::render_thumbnail_from_loaded_photo;
use crate::widgets::crop_hud::CropHudWidget;
use crate::widgets::culling_inspector::CullingInspectorPanel;
use crate::widgets::grid::GridAndFilmstripWidget;
use crate::widgets::inspector::InspectorPanel;
use crate::widgets::library_sidebar::LibrarySidebarWidget;
use crate::widgets::metadata_sidebar::MetadataSidebarPanel;
use crate::widgets::viewport::ViewportWidget;

pub(crate) struct UiHandles {
    pub window: adw::ApplicationWindow,
    pub window_title: adw::WindowTitle,
    pub camera_card_banner: adw::Banner,
    pub camera_card_target: RefCell<Option<PathBuf>>,
    pub export_hud: crate::export_dialog::ExportHudHandles,
    pub empty_page: adw::StatusPage,
    pub stage_stack: gtk4::Stack,
    pub library_split_view: adw::OverlaySplitView,
    pub left_sidebar_stack: gtk4::Stack,
    pub split_view: adw::OverlaySplitView,
    pub inspector_stack: gtk4::Stack,
    pub canvas_overlay: gtk4::Overlay,
    pub grid_status_label: gtk4::Label,
    pub trash_rejects_btn: gtk4::Button,
    pub undo_btn: gtk4::Button,
    pub redo_btn: gtk4::Button,
    pub prev_photo_btn: gtk4::Button,
    pub next_photo_btn: gtk4::Button,
    pub view_mode_sep: gtk4::Separator,
    pub view_mode_box: gtk4::Box,
    pub detail_nav_box: gtk4::Box,
    pub detail_tools_box: gtk4::Box,
    pub photo_io_box: gtk4::Box,
    pub export_btn: gtk4::Button,
    pub print_btn: adw::SplitButton,
    pub view_grid_btn: gtk4::ToggleButton,
    pub view_detail_btn: gtk4::ToggleButton,
    pub library_toggle: gtk4::ToggleButton,
    pub original_toggle: gtk4::ToggleButton,
    pub crop_toggle: gtk4::ToggleButton,
    pub zoom_toggle: gtk4::ToggleButton,
    pub inspector_toggle: gtk4::ToggleButton,
    pub status_zoom_label: gtk4::Label,
    pub status_meta_label: gtk4::Label,
    pub status_rating_label: gtk4::Label,
    pub original_banner: gtk4::Label,
    pub viewport: ViewportWidget,
    pub crop_hud: Rc<CropHudWidget>,
    pub inspector: Rc<InspectorPanel>,
    pub culling_inspector: Rc<CullingInspectorPanel>,
    pub grid: Rc<GridAndFilmstripWidget>,
    pub sidebar: Rc<LibrarySidebarWidget>,
    pub metadata_sidebar: Rc<MetadataSidebarPanel>,
    pub _volume_monitor: gio::VolumeMonitor,
    pub syncing_toggles: Cell<bool>,
}

pub(crate) fn switch_view_mode(
    target: ViewMode,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    if target != ViewMode::Detail { handles.metadata_sidebar.flush_pending_save(); }
    if target != ViewMode::Grid { handles.grid.capture_current_grid_scroll(); }
    let (load_path, subtitle_update): (Option<PathBuf>, Option<String>) = {
        let mut st = state.borrow_mut();
        if st.library.visible_paths().is_empty() && st.active_photo.is_none() {
            return;
        }
        st.view_mode = target;
        if target != ViewMode::Grid && st.library.is_bulk_selection_mode() {
            st.library.exit_bulk_selection_mode();
        }
        if target != ViewMode::Detail && st.viewport.tool == ViewportTool::Crop {
            let _ = st.viewport.commit_crop_mode();
        }
        let load_path = if target == ViewMode::Detail {
            let active_str = st
                .library
                .active_path()
                .map(str::to_string)
                .or_else(|| st.library.visible_paths().first().cloned());
            let already_loaded = st
                .active_photo
                .as_ref()
                .map(|p| p.path.to_string_lossy().to_string())
                == active_str;
            if !already_loaded {
                active_str.map(PathBuf::from)
            } else {
                None
            }
        } else {
            None
        };
        let subtitle_update = if load_path.is_none() {
            match target {
                ViewMode::Grid => st
                    .folder_root
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string()),
                ViewMode::Detail => st
                    .active_photo
                    .as_ref()
                    .map(|p| format!("{} ({}×{})", p.file_name, p.width, p.height)),
                ViewMode::Empty => None,
            }
        } else {
            None
        };
        (load_path, subtitle_update)
    };

    if let Some(p) = load_path {
        open_photo_async(p, false, ViewMode::Detail, handles, state);
    } else {
        if let Some(sub) = subtitle_update {
            handles.window_title.set_subtitle(&sub);
        }
        refresh_chrome(handles, state);
        match target {
            ViewMode::Grid => {
                handles.grid.sync_or_scroll_to_active();
                if !crate::shortcuts::is_text_input_focused(&handles.window) {
                    handles.grid.focus_grid();
                }
            }
            ViewMode::Detail => handles.grid.scroll_filmstrip_to_active_deferred(),
            ViewMode::Empty => {}
        }
    }
}

pub(crate) fn step_library_selection(
    dir: GridDirection,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let cols = handles.grid.estimated_columns();
    let (next_path, in_detail, active_idx) = {
        let mut st = state.borrow_mut();
        let detail = st.view_mode == ViewMode::Detail;
        let next = st.library.move_selection(dir, cols, false);
        let idx = st.library.active_visible_index();
        (next, detail, idx)
    };
    handles.grid.refresh_all_bound();
    if let Some(idx) = active_idx {
        if in_detail {
            handles.grid.scroll_filmstrip_to_index(idx);
        } else {
            handles.grid.scroll_grid_to_index(idx);
            handles
                .grid
                .reconcile_viewport_thumbnails(ViewMode::Grid, true);
        }
    }
    if let Some(p) = next_path {
        if in_detail {
            open_photo_async(PathBuf::from(p), false, ViewMode::Detail, handles, state);
            return;
        }
    }
    refresh_chrome(handles, state);
}

pub(crate) fn apply_batch_rating(
    rating: i32,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let outcome = state.borrow_mut().library.apply_batch_rating(rating);
    let paths = outcome.affected_paths;
    if paths.is_empty() {
        return;
    }
    {
        let mut st = state.borrow_mut();
        persist_batch_rating_db(st.db.as_ref(), &paths, rating);
        for p in &paths {
            st.photo_cache.update_cached_metadata(p, Some(rating), None, None);
        }
        if let Some(ref mut photo) = st.active_photo {
            let active_s = photo.path.to_string_lossy().to_string();
            if paths.contains(&active_s) {
                photo.rating = rating;
            }
        }
    }
    spawn_batch_rating_xmp_writes(paths.clone(), rating);
    for p in &paths {
        handles.grid.refresh_tile_for_path(p);
    }
    handles.sidebar.refresh();
    refresh_chrome(handles, state);
}

pub(crate) fn apply_batch_status(
    status: &str,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let outcome = state.borrow_mut().library.apply_batch_status(status);
    let paths = outcome.affected_paths;
    if paths.is_empty() {
        return;
    }
    {
        let mut st = state.borrow_mut();
        persist_batch_status_db(st.db.as_ref(), &paths, status);
        for p in &paths {
            st.photo_cache.update_cached_metadata(p, None, Some(status), None);
        }
        if let Some(ref mut photo) = st.active_photo {
            let active_s = photo.path.to_string_lossy().to_string();
            if paths.contains(&active_s) {
                photo.status = status.to_string();
            }
        }
    }
    spawn_batch_status_xmp_writes(paths.clone(), status.to_string());
    for p in &paths {
        handles.grid.refresh_tile_for_path(p);
    }
    handles.sidebar.refresh();
    refresh_chrome(handles, state);
}

pub(crate) fn add_selected_to_album(
    album_id: i64,
    album_name: &str,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (paths, folder_root, portable, req_id) = {
        let st = state.borrow();
        let mut paths = st.library.selected_paths();
        if paths.is_empty() {
            if let Some(active) = st.library.active_path() {
                paths.push(active.to_string());
            }
        }
        (
            paths,
            st.folder_root.clone(),
            !matches!(st.workspace_scope, WorkspaceScope::MainLibrary),
            st.folder_request_id,
        )
    };
    let Some(root) = folder_root.filter(|_| !paths.is_empty()) else {
        return;
    };

    let hw = Rc::downgrade(handles);
    let st_chk = Rc::clone(state);
    let st_done = Rc::clone(state);
    let album_name_owned = album_name.to_string();

    crate::dialogs::spawn_cancellable_worker(
        move || st_chk.borrow().folder_request_id == req_id,
        move || add_paths_to_album_on_disk(&root, portable, album_id, &paths),
        move |res| {
            let Some(h) = hw.upgrade() else {
                return;
            };
            match res {
                Ok((_added, updated_albums, member_paths)) => {
                    {
                        let mut st = st_done.borrow_mut();
                        st.albums = updated_albums;
                        st.library.add_album_membership(&member_paths, &album_name_owned);
                    }
                    h.grid.sync_from_library();
                    h.sidebar.refresh();
                    refresh_chrome(&h, &st_done);
                }
                Err(err) => {
                    eprintln!("firstproof-linux: failed adding to album '{album_name_owned}': {err}");
                }
            }
        },
    );
}

pub(crate) fn process_effects(
    state: &Rc<RefCell<DarkroomAppState>>,
    effects: &[AppEffect],
) -> Option<String> {
    let mut st = state.borrow_mut();
    st.host.handle_effects(effects);
    let mut refreshed_path = None;

    if effects
        .iter()
        .any(|e| matches!(e, AppEffect::ScheduleXmpSave { .. }))
    {
        let edits_snapshot = st.session.edits.clone();
        let mut edited_update: Option<(String, bool)> = None;
        if let Some(ref mut photo) = st.active_photo {
            photo.edits = edits_snapshot;
            spawn_xmp_edits_save(
                photo.path.clone(),
                photo.edits.clone(),
                photo.rating,
                photo.status.clone(),
                Some((photo.as_shot_temperature, photo.as_shot_tint)),
            );
            let edited = firstproof_core::edits_has_modifications(
                &photo.edits,
                Some(photo.as_shot_temperature),
                Some(photo.as_shot_tint),
            );
            edited_update = Some((photo.path.to_string_lossy().to_string(), edited));
        }
        if let Some((path_str, edited)) = edited_update {
            let edits_copy = st.session.edits.clone();
            st.photo_cache
                .update_cached_metadata(&path_str, None, None, Some(&edits_copy));
            st.library.set_photo_has_edits(&path_str, edited);
            if let Some(ref db) = st.db {
                let _ = db.mark_photo_edited_state(&path_str, edited);
            }
        }
        st.session.mark_xmp_saved();
    }

    if effects
        .iter()
        .any(|e| matches!(e, AppEffect::InvalidateThumbnail { .. }))
    {
        let edits_snapshot = st.session.edits.clone();
        if let Some((path_str, thumb)) = st.active_photo.as_ref().map(|photo| {
            let s = photo.path.to_string_lossy().to_string();
            let t = render_thumbnail_from_loaded_photo(photo, &edits_snapshot, 360);
            (s, t)
        }) {
            st.thumbnails.insert_live_thumbnail(&path_str, thumb);
            st.session.mark_thumbnail_captured();
            refreshed_path = Some(path_str);
        }
    }

    refreshed_path
}

pub(crate) fn report_status(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
    msg: &str,
) {
    handles.window_title.set_subtitle(msg);
    if state.borrow().active_photo.is_none() {
        handles.empty_page.set_description(Some(msg));
    }
}

pub(crate) fn prompt_open_photo(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let hw_ok = Rc::downgrade(handles);
    let st_ok = Rc::clone(state);
    let hw_err = Rc::downgrade(handles);
    let st_err = Rc::clone(state);
    crate::dialogs::open_photo_dialog(
        &handles.window,
        move |path| {
            if let Some(h) = hw_ok.upgrade() {
                open_photo_async(path, true, ViewMode::Detail, &h, &st_ok);
            }
        },
        move |err| {
            if let Some(h) = hw_err.upgrade() {
                report_status(&h, &st_err, &err);
            }
        },
    );
}

pub(crate) fn prompt_open_folder(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    super::workspace_actions::prompt_add_session(handles, state);
}

pub(crate) fn open_photo_async(
    path: PathBuf,
    scan_parent: bool,
    target_view: ViewMode,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    if scan_parent {
        if let Some(parent) = path.parent() {
            if let Ok(list) = scan_supported_photos_in_dir(parent, false) {
                let items: Vec<LibraryPhotoItem> = list
                    .iter()
                    .map(|p| LibraryPhotoItem::from_path(p.to_string_lossy().to_string()))
                    .collect();
                {
                    let mut st = state.borrow_mut();
                    st.db = None;
                    st.folder_root = None;
                    st.albums.clear();
                    st.smart_albums.clear();
                    st.thumbnails.clear();
                    st.photo_cache.clear();
                    st.stage2b_cache.clear();
                    st.stage2b_active_key = None;
                    st.stage2b_request_id = st.stage2b_request_id.wrapping_add(1);
                    st.iptc_overrides.clear();
                    st.workspace_scope = if parent == st.main_library_path {
                        WorkspaceScope::MainLibrary
                    } else {
                        WorkspaceScope::Session {
                            folder_path: parent.to_string_lossy().to_string(),
                        }
                    };
                    st.library.set_scope(LibraryScope::AllPhotos);
                    st.library.set_filter(LibraryFilter::default());
                    st.library.set_photos(items);
                    st.library.select_single(&path.to_string_lossy());
                }
                handles.grid.sync_from_library();
                handles.sidebar.refresh();
            }
        }
    }

    handles.metadata_sidebar.flush_pending_save();
    let path_str = path.to_string_lossy().to_string();
    let (req_id, cached_hit) = {
        let mut st = state.borrow_mut();
        st.load_request_id = st.load_request_id.wrapping_add(1);
        (st.load_request_id, st.photo_cache.get(&path_str))
    };

    if let Some(photo) = cached_hit {
        apply_loaded_photo(photo, target_view, handles, state);
        return;
    }

    handles.window_title.set_subtitle("Decoding negative...");
    let hw_done = Rc::downgrade(handles);
    let st_chk = Rc::clone(state);
    let st_done = Rc::clone(state);

    crate::dialogs::spawn_cancellable_worker(
        move || st_chk.borrow().load_request_id == req_id,
        move || decode_photo_from_path(&path),
        move |res| {
            let Some(h_done) = hw_done.upgrade() else {
                return;
            };
            match res {
                Ok(photo) => apply_loaded_photo(photo, target_view, &h_done, &st_done),
                Err(err) => report_status(&h_done, &st_done, &err),
            }
        },
    );
}

fn apply_loaded_photo(
    mut photo: LoadedPhoto,
    target_view: ViewMode,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let path_str = photo.path.to_string_lossy().to_string();
    let is_raw = photo.is_linear_raw;
    let photo_path_for_2b = photo.path.clone();
    let stage2b_hit = {
        let st = state.borrow();
        if is_raw && target_view == ViewMode::Detail {
            st.stage2b_cache
                .iter()
                .find(|(k, _, _, _)| k == &path_str)
                .map(|(_, w, h, p)| (*w, *h, std::sync::Arc::clone(p)))
        } else {
            None
        }
    };
    let already_stage2b = stage2b_hit.is_some();
    if let Some((cw, ch, cpix)) = stage2b_hit {
        photo.width = cw;
        photo.height = ch;
        photo.pixels = cpix;
    }
    let subtitle = format!("{} ({}×{})", photo.file_name, photo.width, photo.height);
    let stage2b_req_id = {
        let mut st = state.borrow_mut();
        st.session.load_photo(
            path_str.clone(),
            photo.edits.clone(),
            photo.as_shot_temperature,
            photo.as_shot_tint,
        );
        let _ = st.viewport.commit_crop_mode();
        st.viewport.zoom_to_fit();
        st.library.select_single(&path_str);
        let sk = crate::widgets::grid_viewport::grid_scroll_scope_key(st.folder_root.as_deref(), st.library.scope());
        st.workspace_prefs.set_last_active_photo(sk, path_str.clone());
        st.view_mode = target_view;
        st.photo_cache.put(photo.clone());
        st.active_photo = Some(photo);
        st.stage2b_request_id = st.stage2b_request_id.wrapping_add(1);
        st.stage2b_active_key = already_stage2b.then(|| path_str.clone());
        let mut neighbors = Vec::new();
        if let Some(idx) = st.library.active_visible_index() {
            let vis = st.library.visible_paths();
            for offset in [1isize, -1, 2, -2] {
                let target = idx as isize + offset;
                if target >= 0 && (target as usize) < vis.len() { neighbors.push(vis[target as usize].clone()); }
            }
        }
        st.photo_cache.prefetch_paths(&neighbors);
        st.stage2b_request_id
    };
    handles.window_title.set_subtitle(&subtitle);
    handles.inspector.sync_from_current();
    handles.viewport.load_photo_into_gpu();
    handles.grid.refresh_all_bound();
    refresh_chrome(handles, state);
    if target_view == ViewMode::Detail {
        handles.grid.scroll_filmstrip_to_active_deferred();
    }

    if is_raw && target_view == ViewMode::Detail && !already_stage2b {
        super::stage2b::spawn_stage2b_refinement(
            photo_path_for_2b,
            path_str,
            stage2b_req_id,
            handles,
            state,
        );
    }
}

pub(crate) fn refresh_chrome(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let (
        can_undo,
        can_redo,
        undo_tip,
        redo_tip,
        visible_count,
        bulk_mode,
        selected_count,
        has_export_target,
        has_print_target,
        view_mode,
        zoom,
        showing_original,
        crop_active,
        color_status,
        rating_text,
    ) = {
        let st = state.borrow();
        let rating_text = if let Some(ref photo) = st.active_photo {
            let stars = if photo.rating > 0 {
                format!("{}★", photo.rating)
            } else {
                String::new()
            };
            let flag = match photo.status.as_str() {
                "Pick" | "pick" => "Pick",
                "Reject" | "reject" => "Reject",
                _ => "",
            };
            [stars, flag.to_string()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        } else {
            String::new()
        };
        (
            (st.view_mode == ViewMode::Detail && st.session.can_undo()) || st.library.can_undo_catalog(),
            (st.view_mode == ViewMode::Detail && st.session.can_redo()) || st.library.can_redo_catalog(),
            (st.view_mode == ViewMode::Detail).then(|| st.session.undo_title()).flatten().or_else(|| st.library.catalog_undo_title()),
            (st.view_mode == ViewMode::Detail).then(|| st.session.redo_title()).flatten().or_else(|| st.library.catalog_redo_title()),
            st.library.visible_paths().len(),
            st.library.is_bulk_selection_mode(),
            st.library.selected_paths().len(),
            !st.library.selected_paths().is_empty()
                || st.library.active_path().is_some()
                || st.active_photo.is_some(),
            !st.print_in_progress
                && (!st.library.selected_paths().is_empty()
                    || st.library.active_path().is_some()
                    || st.active_photo.is_some()),
            st.view_mode,
            st.viewport.camera.zoom_scale,
            st.session.is_showing_original,
            st.viewport.tool == ViewportTool::Crop,
            st.color_state.status_summary_with_backend(st.renderer.as_ref().map(|r| r.backend_label()), st.hdr_enabled),
            rating_text,
        )
    };

    handles.undo_btn.set_sensitive(can_undo);
    handles.undo_btn.set_tooltip_text(Some(
        undo_tip.as_deref().unwrap_or("Undo (Ctrl+Z)"),
    ));
    handles.redo_btn.set_sensitive(can_redo);
    handles.redo_btn.set_tooltip_text(Some(
        redo_tip.as_deref().unwrap_or("Redo (Ctrl+Shift+Z)"),
    ));

    let has_multi = visible_count > 1;
    handles.prev_photo_btn.set_sensitive(has_multi);
    handles.next_photo_btn.set_sensitive(has_multi);
    let grid_status = if view_mode == ViewMode::Grid && bulk_mode {
        format!("Bulk Select \u{00B7} {selected_count} selected (Esc to exit)")
    } else {
        format!("{visible_count} photos")
    };
    handles.grid_status_label.set_text(&grid_status);

    let is_detail = view_mode == ViewMode::Detail;
    let has_photos = view_mode != ViewMode::Empty;
    handles.view_mode_sep.set_visible(has_photos);
    handles.view_mode_box.set_visible(has_photos);
    handles.detail_nav_box.set_visible(is_detail);
    handles.detail_tools_box.set_visible(is_detail);
    handles.photo_io_box.set_visible(has_photos);
    handles.export_btn.set_sensitive(has_export_target);
    handles.print_btn.set_sensitive(has_print_target);
    handles.inspector_toggle.set_tooltip_text(Some(if is_detail {
        "Toggle Develop Inspector"
    } else {
        "Toggle Culling & Metadata Inspector"
    }));

    let stage_name = match view_mode {
        ViewMode::Empty => "empty",
        ViewMode::Grid => "grid",
        ViewMode::Detail => "canvas",
    };
    handles.stage_stack.set_visible_child_name(stage_name);

    let inspector_page = if is_detail { "develop" } else { "culling" };
    handles
        .inspector_stack
        .set_visible_child_name(inspector_page);
    handles
        .left_sidebar_stack
        .set_visible_child_name(if is_detail { "metadata" } else { "library" });
    if is_detail {
        handles.metadata_sidebar.refresh();
    } else {
        handles.culling_inspector.refresh();
    }

    handles.syncing_toggles.set(true);
    handles.view_grid_btn.set_active(view_mode == ViewMode::Grid);
    handles.view_detail_btn.set_active(is_detail);
    handles.original_toggle.set_active(showing_original);
    handles.crop_toggle.set_active(crop_active);
    handles.zoom_toggle.set_active(zoom > 1.01);
    handles.syncing_toggles.set(false);

    if zoom <= 1.01 {
        handles.status_zoom_label.set_text("Fit");
        handles.zoom_toggle.set_label("Fit");
    } else {
        let pct = (zoom * 100.0).round() as i32;
        let text = format!("{pct}%");
        handles.status_zoom_label.set_text(&text);
        handles.zoom_toggle.set_label(&text);
    }

    handles.status_meta_label.set_text(&color_status.0);
    handles.status_meta_label.set_tooltip_text(Some(&color_status.1));
    handles.status_rating_label.set_text(&rating_text);
    handles.original_banner.set_visible(is_detail && showing_original);
    handles.crop_hud.sync_from_state();
    handles.inspector.sync_wb_eyedropper();
    super::reclamation::sync_trash_rejects_button(handles, state);
}
