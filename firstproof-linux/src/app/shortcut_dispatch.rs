use std::cell::RefCell;
use std::rc::Rc;

use firstproof_app_core::{
    resolve_undo_stack_target, CatalogUndoOutcome, GridDirection, ShortcutAction, ShortcutAppMode,
    UndoStackTarget, ViewportTool,
};
use firstproof_engine::EditSettings;
use gtk4::glib;
use gtk4::prelude::*;

use super::actions::{
    apply_batch_rating, apply_batch_status, process_effects, prompt_open_folder,
    prompt_open_photo, refresh_chrome, report_status, step_library_selection, switch_view_mode,
    UiHandles,
};
use crate::catalog::{
    persist_batch_rating_db, persist_batch_status_db, spawn_batch_rating_xmp_writes,
    spawn_batch_status_xmp_writes,
};
use crate::shortcuts::{
    classify_shortcut_with_context, inspect_focus_context, is_text_input_focused,
};
use crate::state::{DarkroomAppState, ViewMode};
use gtk4::gdk;

fn app_mode_for_view(mode: ViewMode) -> ShortcutAppMode {
    match mode {
        ViewMode::Empty | ViewMode::Grid => ShortcutAppMode::Grid,
        ViewMode::Detail => ShortcutAppMode::Detail,
    }
}

pub(crate) fn attach_window_key_controller(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
    print_popover: &gtk4::Popover,
) {
    let key_ctrl = gtk4::EventControllerKey::new();
    key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let hw_keys = Rc::downgrade(handles);
    let st_keys = Rc::clone(state);
    let pop_keys = print_popover.downgrade();
    key_ctrl.connect_key_pressed(move |_ctrl, key, _code, mods| {
        let Some(h_keys) = hw_keys.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let mut focus = inspect_focus_context(&h_keys.window);
        if pop_keys.upgrade().is_some_and(|p| p.is_visible()) {
            focus.popover_open = true;
        }
        focus.crop_active = h_keys.crop_toggle.is_active();
        let mode = {
            let st = st_keys.borrow();
            focus.active_slider_scrub = st.session.is_scrubbing();
            focus.wb_eyedropper_active = st.viewport.tool == ViewportTool::WhiteBalanceEyedropper;
            focus.bulk_selection_active = st.library.is_bulk_selection_mode();
            focus.has_selected_photos = !st.library.selected_paths().is_empty();
            app_mode_for_view(st.view_mode)
        };
        let Some(action) = classify_shortcut_with_context(key, mods, focus, mode) else {
            return glib::Propagation::Proceed;
        };
        handle_shortcut(action, &h_keys, &st_keys);
        glib::Propagation::Stop
    });

    let hw_rel = Rc::downgrade(handles);
    let st_rel = Rc::clone(state);
    key_ctrl.connect_key_released(move |_ctrl, key, _code, _mods| {
        if key != gdk::Key::backslash {
            return;
        }
        let Some(h_rel) = hw_rel.upgrade() else {
            return;
        };
        if is_text_input_focused(&h_rel.window) {
            return;
        }
        if st_rel.borrow().view_mode == ViewMode::Detail && h_rel.original_toggle.is_active() {
            h_rel.original_toggle.set_active(false);
        }
    });
    handles.window.add_controller(key_ctrl);
}

pub(crate) fn start_background_pump(
    slot: &Rc<RefCell<Option<Rc<UiHandles>>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let weak_slot = Rc::downgrade(slot);
    let st_pump = Rc::clone(state);
    let mut tick: u32 = 0;
    glib::timeout_add_local(std::time::Duration::from_millis(24), move || {
        let Some(cell) = weak_slot.upgrade() else {
            return glib::ControlFlow::Break;
        };
        tick = tick.wrapping_add(1);
        let (updated, mode) = {
            let mut st = st_pump.borrow_mut();
            let thumbs = st.thumbnails.drain_ready();
            let _ = st.photo_cache.drain_ready();
            (thumbs, st.view_mode)
        };
        if let Some(h) = cell.borrow().as_ref() {
            for path in &updated {
                h.grid.refresh_tile_for_path(path);
            }
            if tick.is_multiple_of(4) {
                h.sidebar.tick_progress_pulse();
            }
            if tick.is_multiple_of(12)
                && h.grid.has_missing_visible_thumbnail(mode)
                && !(mode == ViewMode::Detail && h.grid.is_filmstrip_scrolling())
            {
                h.grid.reconcile_viewport_thumbnails(mode, true);
            } else {
                h.grid.reconcile_viewport_thumbnails(mode, false);
            }
        }
        glib::ControlFlow::Continue
    });
}

pub(crate) fn handle_shortcut(
    action: ShortcutAction,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let is_detail = state.borrow().view_mode == ViewMode::Detail;
    match action {
        ShortcutAction::SetRating { rating } => apply_batch_rating(rating, handles, state),
        ShortcutAction::FlipCropOrientation => handles.crop_hud.flip_orientation(),
        ShortcutAction::SetStatus { status } => {
            apply_batch_status(status.as_title_str(), handles, state);
        }
        ShortcutAction::ToggleCrop if is_detail => {
            handles.crop_toggle.set_active(!handles.crop_toggle.is_active());
        }
        ShortcutAction::CommitCrop => handles.crop_hud.commit_and_exit(),
        ShortcutAction::ToggleZoom100 if is_detail => {
            handles.zoom_toggle.set_active(!handles.zoom_toggle.is_active());
        }
        ShortcutAction::ZoomFit if is_detail => {
            state.borrow_mut().viewport.zoom_to_fit();
            handles.viewport.queue_redraw();
            refresh_chrome(handles, state);
        }
        ShortcutAction::ZoomIn if is_detail => {
            let cw = handles.canvas_overlay.width().max(1) as f64;
            let ch = handles.canvas_overlay.height().max(1) as f64;
            state.borrow_mut().viewport.zoom_step(1.3, cw, ch);
            handles.viewport.queue_redraw();
            refresh_chrome(handles, state);
        }
        ShortcutAction::ZoomOut if is_detail => {
            let cw = handles.canvas_overlay.width().max(1) as f64;
            let ch = handles.canvas_overlay.height().max(1) as f64;
            state.borrow_mut().viewport.zoom_step(1.0 / 1.3, cw, ch);
            handles.viewport.queue_redraw();
            refresh_chrome(handles, state);
        }
        ShortcutAction::RotateCcw if is_detail => rotate_active(-90, handles, state),
        ShortcutAction::RotateCw if is_detail => rotate_active(90, handles, state),
        ShortcutAction::ToggleOriginal if is_detail => {
            if !handles.original_toggle.is_active() {
                handles.original_toggle.set_active(true);
            }
        }
        ShortcutAction::Undo => apply_undo(handles, state),
        ShortcutAction::Redo => apply_redo(handles, state),
        ShortcutAction::ResetAllEdits if is_detail => reset_all_active_edits(handles, state),
        ShortcutAction::AutoTone if is_detail => handles.inspector.apply_auto_tone(),
        ShortcutAction::CopyEdits if is_detail => {
            state.borrow_mut().session.copy_recipe();
            super::actions::report_status(handles, state, "Copied develop edits.");
        }
        ShortcutAction::PasteEdits if is_detail => {
            let eff = state.borrow_mut().session.paste_recipe(false);
            if let Some(eff) = eff {
                if !eff.is_empty() {
                    let thumb_path = process_effects(state, &eff);
                    handles.inspector.sync_from_current();
                    if let Some(p) = thumb_path {
                        handles.grid.refresh_tile_for_path(&p);
                    }
                    handles.viewport.queue_redraw();
                    refresh_chrome(handles, state);
                    super::actions::report_status(handles, state, "Pasted develop edits.");
                }
            }
        }
        ShortcutAction::ToggleHistogram if is_detail => handles.inspector.toggle_histogram(),
        ShortcutAction::ToggleClippingOverlay if is_detail => {
            let mut st = state.borrow_mut();
            st.clipping_overlay_active = !st.clipping_overlay_active;
            drop(st);
            handles.viewport.queue_redraw();
            handles.inspector.refresh_histogram();
        }
        ShortcutAction::ToggleSoftProof if is_detail => {
            let next = !state.borrow().soft_proof_enabled;
            handles.inspector.set_soft_proof_enabled(next);
        }
        ShortcutAction::ToggleGamutWarning if is_detail => {
            let next = !state.borrow().gamut_warning_enabled;
            handles.inspector.set_gamut_warning_enabled(next);
        }
        ShortcutAction::ToggleCrop
        | ShortcutAction::ToggleZoom100
        | ShortcutAction::ZoomFit
        | ShortcutAction::ZoomIn
        | ShortcutAction::ZoomOut
        | ShortcutAction::RotateCcw
        | ShortcutAction::RotateCw
        | ShortcutAction::ToggleOriginal
        | ShortcutAction::ResetAllEdits
        | ShortcutAction::AutoTone
        | ShortcutAction::CopyEdits
        | ShortcutAction::PasteEdits
        | ShortcutAction::ToggleHistogram
        | ShortcutAction::ToggleClippingOverlay
        | ShortcutAction::ToggleSoftProof
        | ShortcutAction::ToggleGamutWarning => {}
        ShortcutAction::Export => {
            super::workspace_actions::prompt_export_selected(handles, state);
        }
        ShortcutAction::ExportPortable => {
            super::lifecycle::prompt_export_portable_package(handles, state);
        }
        ShortcutAction::ImportFolder => {
            super::lifecycle::prompt_import_folder(handles, state);
        }
        ShortcutAction::OpenPreferences => {
            super::lifecycle::open_preferences(handles, state);
        }
        ShortcutAction::ToggleFullscreen => {
            super::lifecycle::toggle_fullscreen(&handles.window);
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
        ShortcutAction::DeselectAll => {
            state.borrow_mut().library.clear_selection();
            handles.grid.refresh_all_bound();
            refresh_chrome(handles, state);
        }
        ShortcutAction::ToggleBulkSelect => {
            let changed = {
                let mut st = state.borrow_mut();
                st.view_mode == ViewMode::Grid && st.library.handle_spacebar_in_grid()
            };
            if changed {
                handles.grid.refresh_all_bound();
                refresh_chrome(handles, state);
            }
        }
        ShortcutAction::OpenPhoto => prompt_open_photo(handles, state),
        ShortcutAction::OpenFolder => prompt_open_folder(handles, state),
        ShortcutAction::ViewGrid => switch_view_mode(ViewMode::Grid, handles, state),
        ShortcutAction::ViewDetail => switch_view_mode(ViewMode::Detail, handles, state),
        ShortcutAction::ToggleLibrarySidebar => {
            handles
                .library_toggle
                .set_active(!handles.library_toggle.is_active());
        }
        ShortcutAction::BlurTextInput => {
            gtk4::prelude::GtkWindowExt::set_focus(&handles.window, None::<&gtk4::Widget>);
        }
        ShortcutAction::CancelSliderScrub => {
            let mut st = state.borrow_mut();
            st.ignore_scrub_until_release = true;
            st.session.cancel_scrub();
            drop(st);
            handles.inspector.sync_from_current();
            handles.viewport.queue_redraw();
        }
        ShortcutAction::CancelWbEyedropper => {
            state.borrow_mut().viewport.tool = ViewportTool::None;
            handles.inspector.sync_from_current();
            handles.viewport.queue_redraw();
        }
        ShortcutAction::CancelCrop => handles.crop_hud.cancel_and_exit(),
        ShortcutAction::ExitBulkSelection => {
            state.borrow_mut().library.exit_bulk_selection_mode();
            handles.grid.refresh_all_bound();
            refresh_chrome(handles, state);
        }
        ShortcutAction::ClearSelection => {
            state.borrow_mut().library.clear_selection();
            handles.grid.refresh_all_bound();
            refresh_chrome(handles, state);
        }
        ShortcutAction::PrevPhoto => step_library_selection(GridDirection::Left, handles, state),
        ShortcutAction::NextPhoto => step_library_selection(GridDirection::Right, handles, state),
        ShortcutAction::MoveUp => step_library_selection(GridDirection::Up, handles, state),
        ShortcutAction::MoveDown => step_library_selection(GridDirection::Down, handles, state),
    }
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
    handles.inspector.sync_from_current();
    if let Some(p) = thumb_path {
        handles.grid.refresh_tile_for_path(&p);
    }
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}

pub(crate) fn apply_undo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let target = {
        let st = state.borrow();
        resolve_undo_stack_target(
            app_mode_for_view(st.view_mode),
            st.session.can_undo(),
            st.library.can_undo_catalog(),
        )
    };
    match target {
        UndoStackTarget::Darkroom => {
            let effects = state.borrow_mut().session.undo().unwrap_or_default();
            let thumb_path = process_effects(state, &effects);
            handles.inspector.sync_from_current();
            if let Some(p) = thumb_path {
                handles.grid.refresh_tile_for_path(&p);
            }
            handles.viewport.queue_redraw();
            refresh_chrome(handles, state);
        }
        UndoStackTarget::Catalog => {
            let outcome = state.borrow_mut().library.undo_catalog();
            if let Some(outcome) = outcome {
                apply_catalog_undo_outcome(outcome, true, handles, state);
            }
        }
        UndoStackTarget::None => {}
    }
}

pub(crate) fn apply_redo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let target = {
        let st = state.borrow();
        resolve_undo_stack_target(
            app_mode_for_view(st.view_mode),
            st.session.can_redo(),
            st.library.can_redo_catalog(),
        )
    };
    match target {
        UndoStackTarget::Darkroom => {
            let effects = state.borrow_mut().session.redo().unwrap_or_default();
            let thumb_path = process_effects(state, &effects);
            handles.inspector.sync_from_current();
            if let Some(p) = thumb_path {
                handles.grid.refresh_tile_for_path(&p);
            }
            handles.viewport.queue_redraw();
            refresh_chrome(handles, state);
        }
        UndoStackTarget::Catalog => {
            let outcome = state.borrow_mut().library.redo_catalog();
            if let Some(outcome) = outcome {
                apply_catalog_undo_outcome(outcome, false, handles, state);
            }
        }
        UndoStackTarget::None => {}
    }
}

fn apply_catalog_undo_outcome(
    outcome: CatalogUndoOutcome,
    is_undo: bool,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let mut xmp_ratings: Vec<(String, i32)> = Vec::new();
    let mut xmp_statuses: Vec<(String, String)> = Vec::new();
    {
        let mut st = state.borrow_mut();
        for (path, rating) in outcome.rating_updates {
            persist_batch_rating_db(st.db.as_ref(), std::slice::from_ref(&path), rating);
            st.photo_cache.update_cached_metadata(&path, Some(rating), None, None);
            if let Some(ref mut photo) = st.active_photo {
                if photo.path.to_string_lossy() == path.as_str() {
                    photo.rating = rating;
                }
            }
            xmp_ratings.push((path, rating));
        }
        for (path, status) in outcome.status_updates {
            let canonical = match status.as_str() {
                "pick" | "Pick" => "Pick",
                "reject" | "Reject" => "Reject",
                _ => "None",
            };
            persist_batch_status_db(st.db.as_ref(), std::slice::from_ref(&path), canonical);
            st.photo_cache.update_cached_metadata(&path, None, Some(canonical), None);
            if let Some(ref mut photo) = st.active_photo {
                if photo.path.to_string_lossy() == path.as_str() {
                    photo.status = canonical.to_string();
                }
            }
            xmp_statuses.push((path, canonical.to_string()));
        }
        if st.view_mode == ViewMode::Grid
            && st.library.active_path() != Some(outcome.primary_path.as_str())
            && st.library.visible_paths().contains(&outcome.primary_path)
        {
            st.library.select_single(&outcome.primary_path);
        }
    }
    for (path, rating) in xmp_ratings {
        spawn_batch_rating_xmp_writes(vec![path], rating);
    }
    for (path, status) in xmp_statuses {
        spawn_batch_status_xmp_writes(vec![path], status);
    }
    handles.grid.sync_from_library();
    handles.sidebar.refresh();
    handles.culling_inspector.refresh_forced();
    refresh_chrome(handles, state);
    let verb = if is_undo { "Undid" } else { "Redid" };
    report_status(handles, state, &format!("{verb} {}.", outcome.title));
}

fn reset_all_active_edits(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let effects = {
        let mut st = state.borrow_mut();
        if st.active_photo.is_none() {
            return;
        }
        let mut reset = EditSettings::default();
        reset.temperature = st.session.as_shot_temperature;
        reset.tint = st.session.as_shot_tint;
        st.session.commit_edits("Reset All Edits", reset)
    };
    let thumb_path = process_effects(state, &effects);
    handles.inspector.sync_from_current();
    if let Some(p) = thumb_path {
        handles.grid.refresh_tile_for_path(&p);
    }
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}
