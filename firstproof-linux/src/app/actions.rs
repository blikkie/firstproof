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
    spawn_batch_rating_xmp_writes, spawn_batch_status_xmp_writes,
};
use crate::io::{decode_photo_from_path, save_xmp_sidecar, scan_supported_photos_in_dir, LoadedPhoto};
use crate::shortcuts::ShortcutAction;
use crate::state::{DarkroomAppState, ViewMode};
use crate::thumbnails::render_thumbnail_from_loaded_photo;
use crate::widgets::culling_inspector::CullingInspectorPanel;
use crate::widgets::grid::GridAndFilmstripWidget;
use crate::widgets::inspector::InspectorPanel;
use crate::widgets::library_sidebar::LibrarySidebarWidget;
use crate::widgets::viewport::ViewportWidget;

pub(crate) struct UiHandles {
    pub window: adw::ApplicationWindow,
    pub window_title: adw::WindowTitle,
    pub empty_page: adw::StatusPage,
    pub stage_stack: gtk4::Stack,
    pub library_split_view: adw::OverlaySplitView,
    pub split_view: adw::OverlaySplitView,
    pub inspector_stack: gtk4::Stack,
    pub gl_area: gtk4::GLArea,
    pub grid_status_label: gtk4::Label,
    pub add_to_album_btn: gtk4::Button,
    pub undo_btn: gtk4::Button,
    pub redo_btn: gtk4::Button,
    pub prev_photo_btn: gtk4::Button,
    pub next_photo_btn: gtk4::Button,
    pub view_mode_sep: gtk4::Separator,
    pub view_mode_box: gtk4::Box,
    pub loupe_nav_box: gtk4::Box,
    pub loupe_tools_box: gtk4::Box,
    pub photo_io_box: gtk4::Box,
    pub export_btn: gtk4::Button,
    pub print_btn: adw::SplitButton,
    pub view_grid_btn: gtk4::ToggleButton,
    pub view_loupe_btn: gtk4::ToggleButton,
    pub library_toggle: gtk4::ToggleButton,
    pub original_toggle: gtk4::ToggleButton,
    pub crop_toggle: gtk4::ToggleButton,
    pub zoom_toggle: gtk4::ToggleButton,
    pub inspector_toggle: gtk4::ToggleButton,
    pub status_zoom_label: gtk4::Label,
    pub status_meta_label: gtk4::Label,
    pub status_rating_label: gtk4::Label,
    pub viewport: ViewportWidget,
    pub inspector: Rc<InspectorPanel>,
    pub culling_inspector: Rc<CullingInspectorPanel>,
    pub grid: Rc<GridAndFilmstripWidget>,
    pub sidebar: Rc<LibrarySidebarWidget>,
    pub _volume_monitor: gio::VolumeMonitor,
    pub syncing_toggles: Cell<bool>,
}

pub(crate) fn handle_shortcut(
    action: ShortcutAction,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let is_loupe = state.borrow().view_mode == ViewMode::Loupe;
    match action {
        ShortcutAction::SetRating(r) => apply_batch_rating(r, handles, state),
        ShortcutAction::SetStatus(s) => apply_batch_status(s, handles, state),
        ShortcutAction::ToggleCrop if is_loupe => {
            handles.crop_toggle.set_active(!handles.crop_toggle.is_active());
        }
        ShortcutAction::ToggleZoom100 if is_loupe => {
            handles.zoom_toggle.set_active(!handles.zoom_toggle.is_active());
        }
        ShortcutAction::RotateCcw if is_loupe => rotate_active(-90, handles, state),
        ShortcutAction::RotateCw if is_loupe => rotate_active(90, handles, state),
        ShortcutAction::ToggleOriginal if is_loupe => {
            handles.original_toggle.set_active(!handles.original_toggle.is_active());
        }
        ShortcutAction::Undo if is_loupe => apply_undo(handles, state),
        ShortcutAction::Redo if is_loupe => apply_redo(handles, state),
        ShortcutAction::ToggleHistogram if is_loupe => handles.inspector.toggle_histogram(),
        ShortcutAction::ToggleCrop
        | ShortcutAction::ToggleZoom100
        | ShortcutAction::RotateCcw
        | ShortcutAction::RotateCw
        | ShortcutAction::ToggleOriginal
        | ShortcutAction::Undo
        | ShortcutAction::Redo
        | ShortcutAction::ToggleHistogram => {}
        ShortcutAction::Export => {
            super::workspace_actions::prompt_export_selected(handles, state);
        }
        ShortcutAction::Print => {
            super::workspace_actions::prompt_print_active(handles, state);
        }
        ShortcutAction::PrintPdf => {
            super::workspace_actions::prompt_print_pdf_active(handles, state);
        }
        ShortcutAction::SelectAll => {
            state.borrow_mut().library.select_all();
            handles.grid.refresh_all_bound();
            refresh_chrome(handles, state);
        }
        ShortcutAction::OpenPhoto => prompt_open_photo(handles, state),
        ShortcutAction::OpenFolder => prompt_open_folder(handles, state),
        ShortcutAction::ViewGrid => switch_view_mode(ViewMode::Grid, handles, state),
        ShortcutAction::ViewLoupe => switch_view_mode(ViewMode::Loupe, handles, state),
        ShortcutAction::ToggleLibrarySidebar => {
            handles.library_toggle.set_active(!handles.library_toggle.is_active());
        }
        ShortcutAction::CancelEscape => {
            if handles.crop_toggle.is_active() {
                handles.crop_toggle.set_active(false);
            }
        }
        ShortcutAction::PrevPhoto => step_library_selection(GridDirection::Left, handles, state),
        ShortcutAction::NextPhoto => step_library_selection(GridDirection::Right, handles, state),
        ShortcutAction::MoveUp => step_library_selection(GridDirection::Up, handles, state),
        ShortcutAction::MoveDown => step_library_selection(GridDirection::Down, handles, state),
    }
}

pub(crate) fn switch_view_mode(
    target: ViewMode,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let (load_path, subtitle_update): (Option<PathBuf>, Option<String>) = {
        let mut st = state.borrow_mut();
        if st.library.visible_paths().is_empty() && st.active_photo.is_none() {
            return;
        }
        st.view_mode = target;
        if target != ViewMode::Loupe && st.viewport.tool == ViewportTool::Crop {
            st.viewport.tool = ViewportTool::None;
        }
        let load_path = if target == ViewMode::Loupe {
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
                ViewMode::Loupe => st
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
        open_photo_async(p, false, ViewMode::Loupe, handles, state);
    } else {
        if let Some(sub) = subtitle_update {
            handles.window_title.set_subtitle(&sub);
        }
        refresh_chrome(handles, state);
    }
}

pub(crate) fn step_library_selection(
    dir: GridDirection,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let cols = handles.grid.estimated_columns();
    let (next_path, in_loupe) = {
        let mut st = state.borrow_mut();
        let loupe = st.view_mode == ViewMode::Loupe;
        let next = st.library.move_selection(dir, cols, false);
        (next, loupe)
    };
    handles.grid.refresh_all_bound();
    if let Some(p) = next_path {
        if in_loupe {
            open_photo_async(PathBuf::from(p), false, ViewMode::Loupe, handles, state);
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

fn rotate_active(delta: i32, handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let effects = {
        let mut st = state.borrow_mut();
        let mut next = st.session.edits.clone();
        next.rotation = (next.rotation + delta).rem_euclid(360);
        let label = if delta < 0 { "Rotate Left" } else { "Rotate Right" };
        st.session.commit_edits(label, next)
    };
    let thumb_path = process_effects(state, &effects);
    if let Some(p) = thumb_path {
        handles.grid.refresh_tile_for_path(&p);
    }
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}

pub(crate) fn apply_undo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let effects = state.borrow_mut().session.undo().unwrap_or_default();
    let thumb_path = process_effects(state, &effects);
    handles.inspector.sync_from_current();
    if let Some(p) = thumb_path {
        handles.grid.refresh_tile_for_path(&p);
    }
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}

pub(crate) fn apply_redo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let effects = state.borrow_mut().session.redo().unwrap_or_default();
    let thumb_path = process_effects(state, &effects);
    handles.inspector.sync_from_current();
    if let Some(p) = thumb_path {
        handles.grid.refresh_tile_for_path(&p);
    }
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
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
            if let Err(err) = save_xmp_sidecar(
                &photo.path,
                &photo.edits,
                photo.rating,
                &photo.status,
                Some((photo.as_shot_temperature, photo.as_shot_tint)),
            ) {
                eprintln!("XMP sidecar save failed: {err}");
            }
            let edited = firstproof_core::edits_has_modifications(
                &photo.edits,
                Some(photo.as_shot_temperature),
                Some(photo.as_shot_tint),
            );
            edited_update = Some((photo.path.to_string_lossy().to_string(), edited));
        }
        if let Some((path_str, edited)) = edited_update {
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
                open_photo_async(path, true, ViewMode::Loupe, &h, &st_ok);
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

    let req_id = {
        let mut st = state.borrow_mut();
        st.load_request_id = st.load_request_id.wrapping_add(1);
        st.load_request_id
    };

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
    photo: LoadedPhoto,
    target_view: ViewMode,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let subtitle = format!("{} ({}×{})", photo.file_name, photo.width, photo.height);
    let path_str = photo.path.to_string_lossy().to_string();
    {
        let mut st = state.borrow_mut();
        st.session.load_photo(
            path_str.clone(),
            photo.edits.clone(),
            photo.as_shot_temperature,
            photo.as_shot_tint,
        );
        st.viewport.zoom_to_fit();
        st.library.select_single(&path_str);
        st.view_mode = target_view;
        st.active_photo = Some(photo);
    }
    handles.window_title.set_subtitle(&subtitle);
    handles.inspector.sync_from_current();
    handles.viewport.load_photo_into_gpu();
    let active_idx = state.borrow().library.active_visible_index();
    if let Some(idx) = active_idx {
        handles.grid.scroll_filmstrip_to_index(idx);
    }
    handles.grid.refresh_all_bound();
    refresh_chrome(handles, state);
}

pub(crate) fn refresh_chrome(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let (
        can_undo,
        can_redo,
        visible_count,
        can_add_album,
        has_export_target,
        has_print_target,
        view_mode,
        zoom,
        showing_original,
        crop_active,
        backend_label,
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
            st.session.can_undo(),
            st.session.can_redo(),
            st.library.visible_paths().len(),
            !st.albums.is_empty()
                && (st.library.has_selection() || st.library.active_path().is_some()),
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
            st.color_state.backend_label.clone(),
            rating_text,
        )
    };

    handles.undo_btn.set_sensitive(can_undo);
    handles.redo_btn.set_sensitive(can_redo);

    let has_multi = visible_count > 1;
    handles.prev_photo_btn.set_sensitive(has_multi);
    handles.next_photo_btn.set_sensitive(has_multi);
    handles
        .grid_status_label
        .set_text(&format!("{visible_count} photos"));
    handles.add_to_album_btn.set_sensitive(can_add_album);

    let is_loupe = view_mode == ViewMode::Loupe;
    let has_photos = view_mode != ViewMode::Empty;
    handles.view_mode_sep.set_visible(has_photos);
    handles.view_mode_box.set_visible(has_photos);
    handles.loupe_nav_box.set_visible(is_loupe);
    handles.loupe_tools_box.set_visible(is_loupe);
    handles.photo_io_box.set_visible(has_photos);
    handles.export_btn.set_sensitive(has_export_target);
    handles.print_btn.set_sensitive(has_print_target);
    handles.inspector_toggle.set_tooltip_text(Some(if is_loupe {
        "Toggle Develop Inspector"
    } else {
        "Toggle Culling & Metadata Inspector"
    }));

    let stage_name = match view_mode {
        ViewMode::Empty => "empty",
        ViewMode::Grid => "grid",
        ViewMode::Loupe => "canvas",
    };
    handles.stage_stack.set_visible_child_name(stage_name);

    let inspector_page = if is_loupe { "develop" } else { "culling" };
    handles
        .inspector_stack
        .set_visible_child_name(inspector_page);
    if !is_loupe {
        handles.culling_inspector.refresh();
    }

    handles.syncing_toggles.set(true);
    handles.view_grid_btn.set_active(view_mode == ViewMode::Grid);
    handles.view_loupe_btn.set_active(is_loupe);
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

    handles.status_meta_label.set_text(&backend_label);
    handles.status_rating_label.set_text(&rating_text);
}
