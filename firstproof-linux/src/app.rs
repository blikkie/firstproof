use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use firstproof_app_core::{AppEffect, PlatformHost, ViewportTool};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::io::{decode_photo_from_path, save_xmp_sidecar, scan_supported_photos_in_dir, LoadedPhoto};
use crate::shortcuts::{classify_shortcut, is_text_input_focused, ShortcutAction};
use crate::widgets::inspector::{InspectorCallbacks, InspectorPanel};
use crate::widgets::viewport::{DarkroomAppState, ViewportWidget};

const APP_ID: &str = "photo.firstproof.App";
const WINDOW_UI: &str = include_str!(concat!(env!("OUT_DIR"), "/window.ui"));
const APP_CSS: &str = include_str!("../ui/style.css");

struct UiHandles {
    window: adw::ApplicationWindow,
    window_title: adw::WindowTitle,
    empty_page: adw::StatusPage,
    stage_stack: gtk4::Stack,
    split_view: adw::OverlaySplitView,
    gl_area: gtk4::GLArea,
    undo_btn: gtk4::Button,
    redo_btn: gtk4::Button,
    prev_photo_btn: gtk4::Button,
    next_photo_btn: gtk4::Button,
    original_toggle: gtk4::ToggleButton,
    crop_toggle: gtk4::ToggleButton,
    zoom_toggle: gtk4::ToggleButton,
    status_zoom_label: gtk4::Label,
    status_meta_label: gtk4::Label,
    status_rating_label: gtk4::Label,
    viewport: ViewportWidget,
    inspector: Rc<InspectorPanel>,
    syncing_toggles: Cell<bool>,
}

/// Launches the single-instance GTK 4 / libadwaita native Linux darkroom application.
pub fn run() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    app.connect_startup(|_| {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(APP_CSS);
        if let Some(display) = gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    let active_handles: Rc<RefCell<Option<Rc<UiHandles>>>> = Rc::new(RefCell::new(None));
    let state = Rc::new(RefCell::new(DarkroomAppState::new()));

    let handles_activate = Rc::clone(&active_handles);
    let state_activate = Rc::clone(&state);
    app.connect_activate(move |app| {
        let handles = ensure_window(app, &handles_activate, &state_activate);
        handles.window.present();
    });

    let handles_open = Rc::clone(&active_handles);
    let state_open = Rc::clone(&state);
    app.connect_open(move |app, files, _hint| {
        let handles = ensure_window(app, &handles_open, &state_open);
        handles.window.present();
        if let Some(first) = files.first().and_then(|f| f.path()) {
            if first.is_dir() {
                open_folder_async(first, &handles, &state_open);
            } else {
                open_photo_async(first, true, &handles, &state_open);
            }
        }
    });

    app.run()
}

fn ensure_window(
    app: &adw::Application,
    slot: &Rc<RefCell<Option<Rc<UiHandles>>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
) -> Rc<UiHandles> {
    if let Some(existing) = slot.borrow().as_ref() {
        return Rc::clone(existing);
    }

    let builder = gtk4::Builder::from_string(WINDOW_UI);
    let window: adw::ApplicationWindow = builder.object("main_window").expect("main_window");
    window.set_application(Some(app));

    let window_title: adw::WindowTitle = builder.object("window_title").expect("window_title");
    let empty_page: adw::StatusPage = builder.object("empty_page").expect("empty_page");
    let stage_stack: gtk4::Stack = builder.object("stage_stack").expect("stage_stack");
    let split_view: adw::OverlaySplitView = builder.object("split_view").expect("split_view");
    let gl_area: gtk4::GLArea = builder.object("gl_area").expect("gl_area");
    let crop_overlay: gtk4::DrawingArea = builder.object("crop_overlay").expect("crop_overlay");
    let inspector_box: gtk4::Box = builder.object("inspector_box").expect("inspector_box");

    let open_photo_btn: gtk4::Button = builder.object("open_photo_btn").expect("open_photo_btn");
    let open_folder_btn: gtk4::Button = builder.object("open_folder_btn").expect("open_folder_btn");
    let empty_open_photo_btn: gtk4::Button = builder.object("empty_open_photo_btn").expect("empty_open_photo_btn");
    let empty_open_folder_btn: gtk4::Button = builder.object("empty_open_folder_btn").expect("empty_open_folder_btn");
    let prev_photo_btn: gtk4::Button = builder.object("prev_photo_btn").expect("prev_photo_btn");
    let next_photo_btn: gtk4::Button = builder.object("next_photo_btn").expect("next_photo_btn");
    let undo_btn: gtk4::Button = builder.object("undo_btn").expect("undo_btn");
    let redo_btn: gtk4::Button = builder.object("redo_btn").expect("redo_btn");
    let original_toggle: gtk4::ToggleButton = builder.object("original_toggle").expect("original_toggle");
    let crop_toggle: gtk4::ToggleButton = builder.object("crop_toggle").expect("crop_toggle");
    let zoom_toggle: gtk4::ToggleButton = builder.object("zoom_toggle").expect("zoom_toggle");
    let inspector_toggle: gtk4::ToggleButton = builder.object("inspector_toggle").expect("inspector_toggle");

    let status_zoom_label: gtk4::Label = builder.object("status_zoom_label").expect("status_zoom_label");
    let status_meta_label: gtk4::Label = builder.object("status_meta_label").expect("status_meta_label");
    let status_rating_label: gtk4::Label = builder.object("status_rating_label").expect("status_rating_label");

    let weak_slot = Rc::downgrade(slot);
    let state_eff = Rc::clone(state);
    let on_effects: Rc<dyn Fn(Vec<AppEffect>)> = Rc::new(move |effects| {
        if effects.is_empty() {
            return;
        }
        process_effects(&state_eff, &effects);
        if let Some(cell) = weak_slot.upgrade() {
            if let Some(h) = cell.borrow().as_ref() {
                h.inspector.sync_from_current();
                refresh_chrome(h, &state_eff);
            }
        }
    });

    let weak_slot_redraw = Rc::downgrade(slot);
    let on_redraw: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(cell) = weak_slot_redraw.upgrade() {
            if let Some(h) = cell.borrow().as_ref() {
                h.viewport.queue_redraw();
            }
        }
    });

    let weak_slot_status = Rc::downgrade(slot);
    let state_status = Rc::clone(state);
    let on_status_refresh: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(cell) = weak_slot_status.upgrade() {
            if let Some(h) = cell.borrow().as_ref() {
                refresh_chrome(h, &state_status);
            }
        }
    });

    let viewport = ViewportWidget::connect(
        gl_area.clone(),
        crop_overlay,
        Rc::clone(state),
        Rc::clone(&on_effects),
        Rc::clone(&on_status_refresh),
    );

    let inspector = InspectorPanel::build(
        &inspector_box,
        Rc::clone(state),
        InspectorCallbacks {
            on_redraw: Rc::clone(&on_redraw),
            on_effects: Rc::clone(&on_effects),
            on_history_ui: Rc::clone(&on_status_refresh),
        },
    );

    let handles = Rc::new(UiHandles {
        window: window.clone(),
        window_title,
        empty_page,
        stage_stack,
        split_view,
        gl_area,
        undo_btn,
        redo_btn,
        prev_photo_btn,
        next_photo_btn,
        original_toggle,
        crop_toggle,
        zoom_toggle,
        status_zoom_label,
        status_meta_label,
        status_rating_label,
        viewport,
        inspector,
        syncing_toggles: Cell::new(false),
    });
    *slot.borrow_mut() = Some(Rc::clone(&handles));

    wire_header_and_shortcuts(&handles, state, &open_photo_btn, &open_folder_btn, &empty_open_photo_btn, &empty_open_folder_btn, &inspector_toggle);
    refresh_chrome(&handles, state);
    handles
}

fn wire_header_and_shortcuts(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
    open_photo_btn: &gtk4::Button,
    open_folder_btn: &gtk4::Button,
    empty_open_photo_btn: &gtk4::Button,
    empty_open_folder_btn: &gtk4::Button,
    inspector_toggle: &gtk4::ToggleButton,
) {
    for btn in [open_photo_btn, empty_open_photo_btn] {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        btn.connect_clicked(move |_| {
            if let Some(h) = hw.upgrade() {
                prompt_open_photo(&h, &st);
            }
        });
    }

    for btn in [open_folder_btn, empty_open_folder_btn] {
        let hw = Rc::downgrade(handles);
        let st = Rc::clone(state);
        btn.connect_clicked(move |_| {
            if let Some(h) = hw.upgrade() {
                prompt_open_folder(&h, &st);
            }
        });
    }

    let hw_prev = Rc::downgrade(handles);
    let st_prev = Rc::clone(state);
    handles.prev_photo_btn.connect_clicked(move |_| {
        if let Some(h) = hw_prev.upgrade() {
            step_folder_photo(-1, &h, &st_prev);
        }
    });

    let hw_next = Rc::downgrade(handles);
    let st_next = Rc::clone(state);
    handles.next_photo_btn.connect_clicked(move |_| {
        if let Some(h) = hw_next.upgrade() {
            step_folder_photo(1, &h, &st_next);
        }
    });

    let hw_undo = Rc::downgrade(handles);
    let st_undo = Rc::clone(state);
    handles.undo_btn.connect_clicked(move |_| {
        if let Some(h) = hw_undo.upgrade() {
            apply_undo(&h, &st_undo);
        }
    });

    let hw_redo = Rc::downgrade(handles);
    let st_redo = Rc::clone(state);
    handles.redo_btn.connect_clicked(move |_| {
        if let Some(h) = hw_redo.upgrade() {
            apply_redo(&h, &st_redo);
        }
    });

    let hw_orig = Rc::downgrade(handles);
    let st_orig = Rc::clone(state);
    handles.original_toggle.connect_toggled(move |btn| {
        let Some(h) = hw_orig.upgrade() else {
            return;
        };
        if h.syncing_toggles.get() {
            return;
        }
        st_orig.borrow_mut().session.set_showing_original(btn.is_active());
        h.viewport.queue_redraw();
    });

    let hw_crop = Rc::downgrade(handles);
    let st_crop = Rc::clone(state);
    handles.crop_toggle.connect_toggled(move |btn| {
        let Some(h) = hw_crop.upgrade() else {
            return;
        };
        if h.syncing_toggles.get() {
            return;
        }
        st_crop.borrow_mut().viewport.tool = if btn.is_active() {
            ViewportTool::Crop
        } else {
            ViewportTool::None
        };
        h.viewport.queue_redraw();
        refresh_chrome(&h, &st_crop);
    });

    let hw_zoom = Rc::downgrade(handles);
    let st_zoom = Rc::clone(state);
    handles.zoom_toggle.connect_toggled(move |btn| {
        let Some(h) = hw_zoom.upgrade() else {
            return;
        };
        if h.syncing_toggles.get() {
            return;
        }
        {
            let mut st = st_zoom.borrow_mut();
            if btn.is_active() {
                let (img_w, img_h) = st.image_dimensions();
                let rot = st.session.edits.rotation;
                let cw = h.gl_area.width().max(1) as f64;
                let ch = h.gl_area.height().max(1) as f64;
                let sf = h.gl_area.scale_factor().max(1) as f64;
                st.viewport.zoom_to_100(cw, ch, img_w, img_h, rot, sf);
            } else {
                st.viewport.zoom_to_fit();
            }
        }
        h.viewport.queue_redraw();
        refresh_chrome(&h, &st_zoom);
    });

    let split = handles.split_view.clone();
    inspector_toggle.connect_toggled(move |btn| {
        split.set_show_sidebar(btn.is_active());
    });

    // Global focus-shielded darkroom shortcuts
    let key_ctrl = gtk4::EventControllerKey::new();
    key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let hw_keys = Rc::downgrade(handles);
    let st_keys = Rc::clone(state);
    key_ctrl.connect_key_pressed(move |_ctrl, key, _code, mods| {
        let Some(h_keys) = hw_keys.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let focused = is_text_input_focused(&h_keys.window);
        let Some(action) = classify_shortcut(key, mods, focused) else {
            return glib::Propagation::Proceed;
        };
        handle_shortcut(action, &h_keys, &st_keys);
        glib::Propagation::Stop
    });
    handles.window.add_controller(key_ctrl);
}

fn handle_shortcut(
    action: ShortcutAction,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    match action {
        ShortcutAction::SetRating(r) => {
            if let Some(ref mut photo) = state.borrow_mut().active_photo {
                photo.rating = if photo.rating == r { 0 } else { r };
                if let Err(err) =
                    save_xmp_sidecar(&photo.path, &photo.edits, photo.rating, &photo.status)
                {
                    eprintln!("XMP sidecar save failed: {err}");
                }
            }
            refresh_chrome(handles, state);
        }
        ShortcutAction::SetStatus(next_status) => {
            if let Some(ref mut photo) = state.borrow_mut().active_photo {
                photo.status = next_status.to_string();
                if let Err(err) =
                    save_xmp_sidecar(&photo.path, &photo.edits, photo.rating, &photo.status)
                {
                    eprintln!("XMP sidecar save failed: {err}");
                }
            }
            refresh_chrome(handles, state);
        }
        ShortcutAction::ToggleCrop => {
            handles.crop_toggle.set_active(!handles.crop_toggle.is_active());
        }
        ShortcutAction::ToggleZoom100 => {
            handles.zoom_toggle.set_active(!handles.zoom_toggle.is_active());
        }
        ShortcutAction::RotateCcw => rotate_active(-90, handles, state),
        ShortcutAction::RotateCw => rotate_active(90, handles, state),
        ShortcutAction::ToggleOriginal => {
            handles
                .original_toggle
                .set_active(!handles.original_toggle.is_active());
        }
        ShortcutAction::Undo => apply_undo(handles, state),
        ShortcutAction::Redo => apply_redo(handles, state),
        ShortcutAction::OpenPhoto => prompt_open_photo(handles, state),
        ShortcutAction::OpenFolder => prompt_open_folder(handles, state),
        ShortcutAction::CancelEscape => {
            if handles.crop_toggle.is_active() {
                handles.crop_toggle.set_active(false);
            }
        }
        ShortcutAction::PrevPhoto => step_folder_photo(-1, handles, state),
        ShortcutAction::NextPhoto => step_folder_photo(1, handles, state),
    }
}

fn rotate_active(
    delta: i32,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let effects = {
        let mut st = state.borrow_mut();
        let mut next = st.session.edits.clone();
        next.rotation = (next.rotation + delta).rem_euclid(360);
        let label = if delta < 0 { "Rotate Left" } else { "Rotate Right" };
        st.session.commit_edits(label, next)
    };
    process_effects(state, &effects);
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}

fn apply_undo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let effects = state.borrow_mut().session.undo().unwrap_or_default();
    process_effects(state, &effects);
    handles.inspector.sync_from_current();
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}

fn apply_redo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let effects = state.borrow_mut().session.redo().unwrap_or_default();
    process_effects(state, &effects);
    handles.inspector.sync_from_current();
    handles.viewport.queue_redraw();
    refresh_chrome(handles, state);
}

fn process_effects(state: &Rc<RefCell<DarkroomAppState>>, effects: &[AppEffect]) {
    let mut st = state.borrow_mut();
    st.host.handle_effects(effects);
    if effects
        .iter()
        .any(|e| matches!(e, AppEffect::ScheduleXmpSave { .. }))
    {
        let edits_snapshot = st.session.edits.clone();
        if let Some(ref mut photo) = st.active_photo {
            photo.edits = edits_snapshot.clone();
            if let Err(err) =
                save_xmp_sidecar(&photo.path, &photo.edits, photo.rating, &photo.status)
            {
                eprintln!("XMP sidecar save failed: {err}");
            }
        }
        st.session.mark_xmp_saved();
    }
}

fn report_status(
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
    msg: &str,
) {
    handles.window_title.set_subtitle(msg);
    if state.borrow().active_photo.is_none() {
        handles.empty_page.set_description(Some(msg));
    }
}

fn prompt_open_photo(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let hw_ok = Rc::downgrade(handles);
    let st_ok = Rc::clone(state);
    let hw_err = Rc::downgrade(handles);
    let st_err = Rc::clone(state);

    crate::dialogs::open_photo_dialog(
        &handles.window,
        move |path| {
            if let Some(h) = hw_ok.upgrade() {
                open_photo_async(path, true, &h, &st_ok);
            }
        },
        move |err| {
            if let Some(h) = hw_err.upgrade() {
                report_status(&h, &st_err, &err);
            }
        },
    );
}

fn prompt_open_folder(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let hw_ok = Rc::downgrade(handles);
    let st_ok = Rc::clone(state);
    let hw_err = Rc::downgrade(handles);
    let st_err = Rc::clone(state);

    crate::dialogs::open_folder_dialog(
        &handles.window,
        move |dir| {
            if let Some(h) = hw_ok.upgrade() {
                open_folder_async(dir, &h, &st_ok);
            }
        },
        move |err| {
            if let Some(h) = hw_err.upgrade() {
                report_status(&h, &st_err, &err);
            }
        },
    );
}

fn open_folder_async(
    dir: PathBuf,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let req_id = {
        let mut st = state.borrow_mut();
        st.load_request_id = st.load_request_id.wrapping_add(1);
        st.load_request_id
    };

    let scanning_msg = format!("Scanning '{}'...", dir.display());
    report_status(handles, state, &scanning_msg);

    let hw_done = Rc::downgrade(handles);
    let st_check = Rc::clone(state);
    let st_done = Rc::clone(state);
    let dir_clone = dir.clone();

    crate::dialogs::spawn_cancellable_worker(
        move || st_check.borrow().load_request_id == req_id,
        move || scan_supported_photos_in_dir(&dir_clone, true),
        move |res| {
            let Some(h_done) = hw_done.upgrade() else {
                return;
            };
            match res {
                Ok(photos) => {
                    if let Some(first) = photos.first().cloned() {
                        {
                            let mut st = st_done.borrow_mut();
                            st.folder_photos = photos;
                            st.folder_index = 0;
                        }
                        open_photo_async(first, false, &h_done, &st_done);
                    } else {
                        let msg = format!(
                            "No supported RAW or image files found in '{}'.",
                            dir.display()
                        );
                        report_status(&h_done, &st_done, &msg);
                    }
                }
                Err(err) => report_status(&h_done, &st_done, &err),
            }
        },
    );
}

fn step_folder_photo(
    delta: isize,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let next_path = {
        let mut st = state.borrow_mut();
        if st.folder_photos.len() <= 1 {
            return;
        }
        let len = st.folder_photos.len() as isize;
        let idx = (st.folder_index as isize + delta).rem_euclid(len) as usize;
        st.folder_index = idx;
        st.folder_photos[idx].clone()
    };
    open_photo_async(next_path, false, handles, state);
}

fn open_photo_async(
    path: PathBuf,
    scan_parent: bool,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    if scan_parent {
        if let Some(parent) = path.parent() {
            if let Ok(list) = scan_supported_photos_in_dir(parent, false) {
                let idx = list.iter().position(|p| p == &path).unwrap_or(0);
                let mut st = state.borrow_mut();
                st.folder_photos = list;
                st.folder_index = idx;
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
    let st_check = Rc::clone(state);
    let st_done = Rc::clone(state);

    crate::dialogs::spawn_cancellable_worker(
        move || st_check.borrow().load_request_id == req_id,
        move || decode_photo_from_path(&path),
        move |res| {
            let Some(h_done) = hw_done.upgrade() else {
                return;
            };
            match res {
                Ok(photo) => apply_loaded_photo(photo, &h_done, &st_done),
                Err(err) => report_status(&h_done, &st_done, &err),
            }
        },
    );
}

fn apply_loaded_photo(
    photo: LoadedPhoto,
    handles: &Rc<UiHandles>,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let subtitle = format!("{} ({}×{})", photo.file_name, photo.width, photo.height);
    {
        let mut st = state.borrow_mut();
        st.session.load_photo(
            photo.path.to_string_lossy().to_string(),
            photo.edits.clone(),
            photo.as_shot_temperature,
            photo.as_shot_tint,
        );
        st.viewport.zoom_to_fit();
        st.active_photo = Some(photo);
    }
    handles.window_title.set_subtitle(&subtitle);
    handles.stage_stack.set_visible_child_name("canvas");
    handles.inspector.sync_from_current();
    handles.viewport.load_photo_into_gpu();
    refresh_chrome(handles, state);
}

fn refresh_chrome(handles: &Rc<UiHandles>, state: &Rc<RefCell<DarkroomAppState>>) {
    let st = state.borrow();
    handles.undo_btn.set_sensitive(st.session.can_undo());
    handles.redo_btn.set_sensitive(st.session.can_redo());

    let has_multi = st.folder_photos.len() > 1;
    handles.prev_photo_btn.set_sensitive(has_multi);
    handles.next_photo_btn.set_sensitive(has_multi);

    let zoom = st.viewport.camera.zoom_scale;
    handles.syncing_toggles.set(true);
    handles
        .original_toggle
        .set_active(st.session.is_showing_original);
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

    handles
        .status_meta_label
        .set_text(&st.color_state.backend_label);

    if let Some(ref photo) = st.active_photo {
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
        let combined = [stars, flag.to_string()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        handles.status_rating_label.set_text(&combined);
    } else {
        handles.status_rating_label.set_text("");
    }
}
