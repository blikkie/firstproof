use std::cell::RefCell;
use std::rc::Rc;

use firstproof_app_core::GridDirection;
use firstproof_engine::EditSettings;
use gtk4::glib;
use gtk4::prelude::*;

use super::actions::{
    apply_batch_rating, apply_batch_status, process_effects, prompt_open_folder,
    prompt_open_photo, refresh_chrome, step_library_selection, switch_view_mode, UiHandles,
};
use crate::shortcuts::{is_text_input_focused, ShortcutAction};
use crate::state::{DarkroomAppState, ViewMode};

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
            if tick.is_multiple_of(12) && h.grid.has_missing_visible_thumbnail(mode) {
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
    let is_loupe = state.borrow().view_mode == ViewMode::Loupe;
    match action {
        ShortcutAction::SetRating(r) => apply_batch_rating(r, handles, state),
        ShortcutAction::SetStatus("rejected") if is_loupe && handles.crop_toggle.is_active() => {
            handles.crop_hud.flip_orientation();
        }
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
            handles
                .original_toggle
                .set_active(!handles.original_toggle.is_active());
        }
        ShortcutAction::Undo if is_loupe => apply_undo(handles, state),
        ShortcutAction::Redo if is_loupe => apply_redo(handles, state),
        ShortcutAction::ResetAllEdits if is_loupe => reset_all_active_edits(handles, state),
        ShortcutAction::AutoTone if is_loupe => handles.inspector.apply_auto_tone(),
        ShortcutAction::ToggleHistogram if is_loupe => handles.inspector.toggle_histogram(),
        ShortcutAction::ToggleCrop
        | ShortcutAction::ToggleZoom100
        | ShortcutAction::RotateCcw
        | ShortcutAction::RotateCw
        | ShortcutAction::ToggleOriginal
        | ShortcutAction::Undo
        | ShortcutAction::Redo
        | ShortcutAction::ResetAllEdits
        | ShortcutAction::AutoTone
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
        ShortcutAction::ConfirmEnter => {
            let mode = state.borrow().view_mode;
            if mode == ViewMode::Grid {
                switch_view_mode(ViewMode::Loupe, handles, state);
            } else if mode == ViewMode::Loupe && handles.crop_toggle.is_active() {
                handles.crop_hud.commit_and_exit();
            }
        }
        ShortcutAction::ToggleLibrarySidebar => {
            handles
                .library_toggle
                .set_active(!handles.library_toggle.is_active());
        }
        ShortcutAction::CancelEscape => {
            if is_text_input_focused(&handles.window) {
                gtk4::prelude::GtkWindowExt::set_focus(&handles.window, None::<&gtk4::Widget>);
            } else if handles.crop_toggle.is_active() {
                handles.crop_hud.cancel_and_exit();
            } else if state.borrow().view_mode == ViewMode::Loupe {
                switch_view_mode(ViewMode::Grid, handles, state);
            }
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
