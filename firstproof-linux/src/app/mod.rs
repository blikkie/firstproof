mod actions;
mod debug_ipc_pump;
mod grid_callbacks;
mod lifecycle;
mod reclamation;
mod shortcut_dispatch;
mod stage2b;
mod workspace_actions;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{AppEffect, GridDirection};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;

use actions::{
    add_selected_to_album, apply_batch_rating, apply_batch_status, open_photo_async,
    process_effects, prompt_open_folder, prompt_open_photo, refresh_chrome,
    step_library_selection, switch_view_mode, UiHandles,
};
use shortcut_dispatch::{
    apply_redo, apply_undo, attach_window_key_controller, start_background_pump,
};
use workspace_actions::{
    activate_workspace_scope, open_session_folder, persist_filter_prefs, prompt_add_session,
    prompt_choose_main_library, prompt_export_selected, prompt_print_active,
    prompt_print_pdf_active, remove_session_folder, restore_startup_workspace, save_gps_metadata,
    save_iptc_metadata,
};
use crate::devices::watch_removable_devices;
use crate::state::{DarkroomAppState, ViewMode};
use crate::widgets::crop_hud::{CropHudCallbacks, CropHudWidget};
use crate::widgets::culling_controls::CullingActionCallbacks;
use crate::widgets::culling_inspector::{CullingInspectorCallbacks, CullingInspectorPanel};
use crate::widgets::grid::GridAndFilmstripWidget;
use crate::widgets::inspector::{InspectorCallbacks, InspectorPanel};
use crate::widgets::library_sidebar::{LibrarySidebarWidget, SidebarCallbacks};
use crate::widgets::metadata_sidebar::MetadataSidebarPanel;
use crate::widgets::viewport::ViewportWidget;

const APP_ID: &str = "photo.firstproof.App";
const WINDOW_UI: &str = include_str!(concat!(env!("OUT_DIR"), "/window.ui"));
const APP_CSS: &str = include_str!("../../ui/style.css");
pub(crate) const APP_ICONS_GRESOURCE: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/icons.gresource"));

/// Launches the single-instance GTK 4 / libadwaita native Linux darkroom application.
pub fn run() -> glib::ExitCode {
    let (filtered_args, enable_debug_ipc) = crate::debug_ipc::parse_cli_args();

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    app.connect_startup(|_| {
        gtk4::Window::set_default_icon_name(APP_ID);
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let res = gio::Resource::from_data(&glib::Bytes::from_static(APP_ICONS_GRESOURCE))
            .expect("embedded icons.gresource must be valid");
        gio::resources_register(&res);
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(APP_CSS);
        if let Some(display) = gdk::Display::default() {
            gtk4::IconTheme::for_display(&display).add_resource_path("/photo/firstproof/App/icons");
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    let active_handles: Rc<RefCell<Option<Rc<UiHandles>>>> = Rc::new(RefCell::new(None));
    let state = Rc::new(RefCell::new(DarkroomAppState::new()));
    let ipc_server: Rc<RefCell<Option<crate::debug_ipc::DebugIpcServer>>> =
        Rc::new(RefCell::new(None));

    let handles_activate = Rc::clone(&active_handles);
    let state_activate = Rc::clone(&state);
    let ipc_activate = Rc::clone(&ipc_server);
    app.connect_activate(move |app| {
        let first_launch = handles_activate.borrow().is_none();
        let handles = ensure_window(app, &handles_activate, &state_activate);
        if first_launch && enable_debug_ipc {
            lifecycle::start_debug_ipc_pump(&handles_activate, &state_activate, &ipc_activate);
        }
        handles.window.present();
        if first_launch {
            restore_startup_workspace(&handles, &state_activate);
        }
    });

    let handles_open = Rc::clone(&active_handles);
    let state_open = Rc::clone(&state);
    let ipc_open = Rc::clone(&ipc_server);
    app.connect_open(move |app, files, _hint| {
        let first_launch = handles_open.borrow().is_none();
        let handles = ensure_window(app, &handles_open, &state_open);
        if first_launch && enable_debug_ipc {
            lifecycle::start_debug_ipc_pump(&handles_open, &state_open, &ipc_open);
        }
        handles.window.present();
        if let Some(first) = files.first().and_then(|f| f.path()) {
            if first.is_dir() {
                open_session_folder(first, &handles, &state_open);
            } else {
                open_photo_async(first, true, ViewMode::Detail, &handles, &state_open);
            }
        }
    });

    app.run_with_args(&filtered_args)
}

fn ensure_window(
    app: &adw::Application,
    slot: &Rc<RefCell<Option<Rc<UiHandles>>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
) -> Rc<UiHandles> {
    if let Some(existing) = slot.borrow().as_ref() {
        return Rc::clone(existing);
    }

    let b = gtk4::Builder::from_string(WINDOW_UI);
    let window: adw::ApplicationWindow = b.object("main_window").expect("main_window");
    window.set_application(Some(app));
    lifecycle::restore_window_geometry(&window, state);

    let window_title: adw::WindowTitle = b.object("window_title").expect("window_title");
    let camera_card_banner: adw::Banner = b.object("camera_card_banner").expect("camera_card_banner");
    let export_hud_revealer: gtk4::Revealer = b.object("export_hud_revealer").expect("export_hud_revealer");
    let export_hud_label: gtk4::Label = b.object("export_hud_label").expect("export_hud_label");
    let export_hud_progress: gtk4::ProgressBar = b.object("export_hud_progress").expect("export_hud_progress");
    let export_hud_cancel_btn: gtk4::Button = b.object("export_hud_cancel_btn").expect("export_hud_cancel_btn");
    let export_hud_cancel_flag: Rc<RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>> =
        Rc::new(RefCell::new(None));
    {
        let slot_cancel = Rc::clone(&export_hud_cancel_flag);
        export_hud_cancel_btn.connect_clicked(move |_| {
            if let Some(ref flag) = *slot_cancel.borrow() {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
    }
    let export_hud = crate::export_dialog::ExportHudHandles {
        revealer: export_hud_revealer,
        label: export_hud_label,
        progress: export_hud_progress,
        cancel_btn: export_hud_cancel_btn,
        cancel_flag: export_hud_cancel_flag,
    };
    let empty_page: adw::StatusPage = b.object("empty_page").expect("empty_page");
    let stage_stack: gtk4::Stack = b.object("stage_stack").expect("stage_stack");
    let library_split_view: adw::OverlaySplitView = b.object("library_split_view").expect("library_split_view");
    let left_sidebar_stack: gtk4::Stack = b.object("left_sidebar_stack").expect("left_sidebar_stack");
    let split_view: adw::OverlaySplitView = b.object("split_view").expect("split_view");
    let library_sidebar_box: gtk4::Box = b.object("library_sidebar_box").expect("library_sidebar_box");
    let library_sidebar_footer_box: gtk4::Box = b.object("library_sidebar_footer_box").expect("library_sidebar_footer_box");
    let metadata_sidebar_box: gtk4::Box = b.object("metadata_sidebar_box").expect("metadata_sidebar_box");
    let contact_grid_view: gtk4::GridView = b.object("contact_grid_view").expect("contact_grid_view");
    let filmstrip_list_view: gtk4::ListView = b.object("filmstrip_list_view").expect("filmstrip_list_view");
    let grid_status_label: gtk4::Label = b.object("grid_status_label").expect("grid_status_label");
    let trash_rejects_btn: gtk4::Button = b.object("trash_rejects_btn").expect("trash_rejects_btn");
    let tile_size_scale: gtk4::Scale = b.object("tile_size_scale").expect("tile_size_scale");
    let canvas_overlay: gtk4::Overlay = b.object("canvas_overlay").expect("canvas_overlay");
    let viewport_stack: gtk4::Stack = b.object("viewport_stack").expect("viewport_stack");
    let wgpu_picture: gtk4::Picture = b.object("wgpu_picture").expect("wgpu_picture");
    let gl_area: gtk4::GLArea = b.object("gl_area").expect("gl_area");
    let crop_overlay: gtk4::DrawingArea = b.object("crop_overlay").expect("crop_overlay");
    let crop_hud_box: gtk4::Box = b.object("crop_hud_box").expect("crop_hud_box");
    let inspector_stack: gtk4::Stack = b.object("inspector_stack").expect("inspector_stack");
    let culling_inspector_box: gtk4::Box = b.object("culling_inspector_box").expect("culling_inspector_box");
    let inspector_box: gtk4::Box = b.object("inspector_box").expect("inspector_box");

    let library_toggle: gtk4::ToggleButton = b.object("library_toggle").expect("library_toggle");
    let open_photo_btn: gtk4::Button = b.object("open_photo_btn").expect("open_photo_btn");
    let open_folder_btn: gtk4::Button = b.object("open_folder_btn").expect("open_folder_btn");
    let empty_open_photo_btn: gtk4::Button = b.object("empty_open_photo_btn").expect("empty_open_photo_btn");
    let empty_open_folder_btn: gtk4::Button = b.object("empty_open_folder_btn").expect("empty_open_folder_btn");
    let view_mode_sep: gtk4::Separator = b.object("view_mode_sep").expect("view_mode_sep");
    let view_mode_box: gtk4::Box = b.object("view_mode_box").expect("view_mode_box");
    let detail_nav_box: gtk4::Box = b.object("detail_nav_box").expect("detail_nav_box");
    let detail_tools_box: gtk4::Box = b.object("detail_tools_box").expect("detail_tools_box");
    let photo_io_box: gtk4::Box = b.object("photo_io_box").expect("photo_io_box");
    let export_btn: gtk4::Button = b.object("export_btn").expect("export_btn");
    let print_btn: adw::SplitButton = b.object("print_btn").expect("print_btn");
    let print_popover: gtk4::Popover = b.object("print_popover").expect("print_popover");
    let print_dialog_menu_btn: gtk4::Button = b
        .object("print_dialog_menu_btn")
        .expect("print_dialog_menu_btn");
    let print_pdf_menu_btn: gtk4::Button = b
        .object("print_pdf_menu_btn")
        .expect("print_pdf_menu_btn");
    let view_grid_btn: gtk4::ToggleButton = b.object("view_grid_btn").expect("view_grid_btn");
    let view_detail_btn: gtk4::ToggleButton = b.object("view_detail_btn").expect("view_detail_btn");
    let prev_photo_btn: gtk4::Button = b.object("prev_photo_btn").expect("prev_photo_btn");
    let next_photo_btn: gtk4::Button = b.object("next_photo_btn").expect("next_photo_btn");
    let undo_btn: gtk4::Button = b.object("undo_btn").expect("undo_btn");
    let redo_btn: gtk4::Button = b.object("redo_btn").expect("redo_btn");
    let original_toggle: gtk4::ToggleButton = b.object("original_toggle").expect("original_toggle");
    let crop_toggle: gtk4::ToggleButton = b.object("crop_toggle").expect("crop_toggle");
    let zoom_toggle: gtk4::ToggleButton = b.object("zoom_toggle").expect("zoom_toggle");
    let inspector_toggle: gtk4::ToggleButton = b.object("inspector_toggle").expect("inspector_toggle");
    let status_zoom_label: gtk4::Label = b.object("status_zoom_label").expect("status_zoom_label");
    let status_meta_label: gtk4::Label = b.object("status_meta_label").expect("status_meta_label");
    let status_rating_label: gtk4::Label = b.object("status_rating_label").expect("status_rating_label");
    let original_banner: gtk4::Label = b.object("original_banner").expect("original_banner");

    let weak_slot_eff = Rc::downgrade(slot);
    let state_eff = Rc::clone(state);
    let on_effects: Rc<dyn Fn(Vec<AppEffect>)> = Rc::new(move |effects| {
        if effects.is_empty() {
            return;
        }
        let updated_thumb_path = process_effects(&state_eff, &effects);
        if let Some(cell) = weak_slot_eff.upgrade() {
            if let Some(h) = cell.borrow().as_ref() {
                h.inspector.sync_from_current();
                if let Some(p) = updated_thumb_path {
                    h.grid.refresh_tile_for_path(&p);
                }
                refresh_chrome(h, &state_eff);
            }
        }
    });

    let weak_slot_redraw = Rc::downgrade(slot);
    let on_redraw: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(cell) = weak_slot_redraw.upgrade() {
            if let Some(h) = cell.borrow().as_ref() {
                h.viewport.queue_redraw();
                h.inspector.refresh_histogram();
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
        canvas_overlay.clone(),
        viewport_stack,
        wgpu_picture,
        gl_area,
        crop_overlay,
        Rc::clone(state),
        Rc::clone(&on_effects),
        Rc::clone(&on_status_refresh),
    );
    let crop_hud = CropHudWidget::build(
        crop_hud_box,
        Rc::clone(state),
        CropHudCallbacks {
            on_redraw: Rc::clone(&on_redraw),
            on_effects: Rc::clone(&on_effects),
            on_chrome_refresh: Rc::clone(&on_status_refresh),
        },
    );
    let weak_slot_cr = Rc::downgrade(slot);
    let st_cr = Rc::clone(state);
    let weak_slot_cs = Rc::downgrade(slot);
    let st_cs = Rc::clone(state);
    let culling_actions = CullingActionCallbacks {
        on_set_rating: Rc::new(move |r| {
            if let Some(cell) = weak_slot_cr.upgrade() { if let Some(h) = cell.borrow().as_ref() { apply_batch_rating(r, h, &st_cr); } }
        }),
        on_set_status: Rc::new(move |s| {
            if let Some(cell) = weak_slot_cs.upgrade() { if let Some(h) = cell.borrow().as_ref() { apply_batch_status(s, h, &st_cs); } }
        }),
    };
    let inspector = InspectorPanel::build(
        &inspector_box,
        Rc::clone(state),
        InspectorCallbacks { on_redraw: Rc::clone(&on_redraw), on_effects: Rc::clone(&on_effects), on_history_ui: Rc::clone(&on_status_refresh) },
    );
    let weak_slot_cl = Rc::downgrade(slot);
    let st_cl = Rc::clone(state);
    let weak_slot_cm = Rc::downgrade(slot);
    let st_cm = Rc::clone(state);
    let sidebar_culling_actions = culling_actions.clone();
    let culling_inspector = CullingInspectorPanel::build(
        culling_inspector_box,
        Rc::clone(state),
        CullingInspectorCallbacks {
            on_set_rating: culling_actions.on_set_rating,
            on_set_status: culling_actions.on_set_status,
            on_open_detail: Rc::new(move || {
                if let Some(cell) = weak_slot_cl.upgrade() { if let Some(h) = cell.borrow().as_ref() { switch_view_mode(ViewMode::Detail, h, &st_cl); } }
            }),
            on_save_metadata: Rc::new(move |path, payload| {
                if let Some(cell) = weak_slot_cm.upgrade() { if let Some(h) = cell.borrow().as_ref() { save_iptc_metadata(path, payload, h, &st_cm); } }
            }),
        },
    );

    let grid = GridAndFilmstripWidget::connect(
        contact_grid_view,
        filmstrip_list_view,
        tile_size_scale,
        Rc::clone(state),
        grid_callbacks::build_grid_callbacks(slot, state),
    );

    let weak_slot_lib = Rc::downgrade(slot);
    let st_lib = Rc::clone(state);
    let weak_slot_ws = Rc::downgrade(slot);
    let st_ws = Rc::clone(state);
    let weak_slot_sess_add = Rc::downgrade(slot);
    let st_sess_add = Rc::clone(state);
    let weak_slot_sess_rm = Rc::downgrade(slot);
    let st_sess_rm = Rc::clone(state);
    let weak_slot_main_lib = Rc::downgrade(slot);
    let st_main_lib = Rc::clone(state);
    let weak_slot_imp = Rc::downgrade(slot);
    let st_imp = Rc::clone(state);
    let weak_slot_dev = Rc::downgrade(slot);
    let st_dev = Rc::clone(state);
    let weak_slot_add = Rc::downgrade(slot);
    let st_add = Rc::clone(state);
    let st_prefs = Rc::clone(state);
    let sidebar = LibrarySidebarWidget::build(
        &library_sidebar_box,
        &library_sidebar_footer_box,
        &window,
        Rc::clone(state),
        SidebarCallbacks {
            on_library_changed: Rc::new(move || {
                if let Some(cell) = weak_slot_lib.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        h.grid.sync_from_library();
                        h.sidebar.refresh();
                        refresh_chrome(h, &st_lib);
                    }
                }
            }),
            on_select_workspace: Rc::new(move |ws_scope| {
                if let Some(cell) = weak_slot_ws.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        activate_workspace_scope(ws_scope, h, &st_ws);
                    }
                }
            }),
            on_add_session: Rc::new(move || {
                if let Some(cell) = weak_slot_sess_add.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        prompt_add_session(h, &st_sess_add);
                    }
                }
            }),
            on_remove_session: Rc::new(move |folder_path| {
                if let Some(cell) = weak_slot_sess_rm.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        remove_session_folder(&folder_path, h, &st_sess_rm);
                    }
                }
            }),
            on_choose_main_library: Rc::new(move || {
                if let Some(cell) = weak_slot_main_lib.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        prompt_choose_main_library(h, &st_main_lib);
                    }
                }
            }),
            on_import_folder: Rc::new(move |source_dir| {
                if let Some(cell) = weak_slot_imp.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        lifecycle::open_import_sheet(Some(source_dir), h, &st_imp);
                    }
                }
            }),
            on_open_device_folder: Rc::new(move |target| {
                if let Some(cell) = weak_slot_dev.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        open_session_folder(target, h, &st_dev);
                    }
                }
            }),
            on_add_selected_to_album: Rc::new(move |album_id, album_name| {
                if let Some(cell) = weak_slot_add.upgrade() {
                    if let Some(h) = cell.borrow().as_ref() {
                        add_selected_to_album(album_id, &album_name, h, &st_add);
                    }
                }
            }),
            on_filter_prefs_changed: Rc::new(move |raw_only| {
                persist_filter_prefs(raw_only, &st_prefs);
            }),
        },
    );

    let weak_slot_mon = Rc::downgrade(slot);
    let st_mon = Rc::clone(state);
    let monitor = watch_removable_devices(move |devs| {
        st_mon.borrow_mut().devices = devs.clone();
        if let Some(cell) = weak_slot_mon.upgrade() {
            if let Some(h) = cell.borrow().as_ref() {
                lifecycle::update_camera_card_banner(h, &devs);
                h.sidebar.refresh();
            }
        }
    });

    let (st_ms, ws_ms, st_gs, ws_gs) = (Rc::clone(state), Rc::downgrade(slot), Rc::clone(state), Rc::downgrade(slot));
    let metadata_sidebar = MetadataSidebarPanel::build(
        &metadata_sidebar_box, Rc::clone(state),
        sidebar_culling_actions,
        Rc::new(move |p, pl| { if let Some(c) = ws_ms.upgrade() { if let Some(h) = c.borrow().as_ref() { save_iptc_metadata(p, pl, h, &st_ms); } } }),
        Rc::new(move |p, gps| { if let Some(c) = ws_gs.upgrade() { if let Some(h) = c.borrow().as_ref() { save_gps_metadata(p, gps, h, &st_gs); } } }),
    );

    let handles = Rc::new(UiHandles {
        window,
        window_title,
        camera_card_banner,
        camera_card_target: RefCell::new(None),
        export_hud,
        empty_page,
        stage_stack,
        library_split_view,
        left_sidebar_stack,
        split_view,
        inspector_stack,
        canvas_overlay,
        grid_status_label,
        trash_rejects_btn,
        undo_btn,
        redo_btn,
        prev_photo_btn,
        next_photo_btn,
        view_mode_sep,
        view_mode_box,
        detail_nav_box,
        detail_tools_box,
        photo_io_box,
        export_btn,
        print_btn,
        view_grid_btn,
        view_detail_btn,
        library_toggle,
        original_toggle,
        crop_toggle,
        zoom_toggle,
        inspector_toggle,
        status_zoom_label,
        status_meta_label,
        status_rating_label,
        original_banner,
        viewport,
        crop_hud,
        inspector,
        culling_inspector,
        grid,
        sidebar,
        metadata_sidebar,
        _volume_monitor: monitor,
        syncing_toggles: Cell::new(false),
    });
    *slot.borrow_mut() = Some(Rc::clone(&handles));
    let initial_devices = state.borrow().devices.clone();
    lifecycle::update_camera_card_banner(&handles, &initial_devices);

    wire_header_and_shortcuts(
        &handles,
        state,
        &open_photo_btn,
        &open_folder_btn,
        &empty_open_photo_btn,
        &empty_open_folder_btn,
        &print_popover,
        &print_dialog_menu_btn,
        &print_pdf_menu_btn,
    );
    lifecycle::wire_window_lifecycle(&handles, state);
    start_background_pump(slot, state);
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
    print_popover: &gtk4::Popover,
    print_dialog_menu_btn: &gtk4::Button,
    print_pdf_menu_btn: &gtk4::Button,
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
            step_library_selection(GridDirection::Left, &h, &st_prev);
        }
    });

    let hw_next = Rc::downgrade(handles);
    let st_next = Rc::clone(state);
    handles.next_photo_btn.connect_clicked(move |_| {
        if let Some(h) = hw_next.upgrade() {
            step_library_selection(GridDirection::Right, &h, &st_next);
        }
    });

    let hw_vg = Rc::downgrade(handles);
    let st_vg = Rc::clone(state);
    handles.view_grid_btn.connect_toggled(move |btn| {
        if let Some(h) = hw_vg.upgrade() {
            if !h.syncing_toggles.get() && btn.is_active() {
                switch_view_mode(ViewMode::Grid, &h, &st_vg);
            }
        }
    });

    let hw_vl = Rc::downgrade(handles);
    let st_vl = Rc::clone(state);
    handles.view_detail_btn.connect_toggled(move |btn| {
        if let Some(h) = hw_vl.upgrade() {
            if !h.syncing_toggles.get() && btn.is_active() {
                switch_view_mode(ViewMode::Detail, &h, &st_vl);
            }
        }
    });

    let hw_lib = Rc::downgrade(handles);
    handles.library_toggle.connect_toggled(move |btn| {
        if let Some(h) = hw_lib.upgrade() {
            h.library_split_view.set_show_sidebar(btn.is_active());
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
        if let Some(h) = hw_orig.upgrade() {
            if !h.syncing_toggles.get() {
                let active = btn.is_active();
                let is_detail = {
                    let mut st = st_orig.borrow_mut();
                    st.session.set_showing_original(active);
                    st.view_mode == ViewMode::Detail
                };
                h.original_banner.set_visible(is_detail && active);
                h.viewport.queue_redraw();
                h.inspector.refresh_histogram();
            }
        }
    });

    let hw_exp = Rc::downgrade(handles);
    let st_exp = Rc::clone(state);
    handles.export_btn.connect_clicked(move |_| {
        if let Some(h) = hw_exp.upgrade() {
            prompt_export_selected(&h, &st_exp);
        }
    });

    let hw_prt = Rc::downgrade(handles);
    let st_prt = Rc::clone(state);
    handles.print_btn.connect_clicked(move |_| {
        if let Some(h) = hw_prt.upgrade() {
            prompt_print_active(&h, &st_prt);
        }
    });

    let hw_pd = Rc::downgrade(handles);
    let st_pd = Rc::clone(state);
    let pop_pd = print_popover.downgrade();
    print_dialog_menu_btn.connect_clicked(move |_| {
        if let Some(pop) = pop_pd.upgrade() {
            pop.popdown();
        }
        if let Some(h) = hw_pd.upgrade() {
            prompt_print_active(&h, &st_pd);
        }
    });

    let hw_pp = Rc::downgrade(handles);
    let st_pp = Rc::clone(state);
    let pop_pp = print_popover.downgrade();
    print_pdf_menu_btn.connect_clicked(move |_| {
        if let Some(pop) = pop_pp.upgrade() {
            pop.popdown();
        }
        if let Some(h) = hw_pp.upgrade() {
            prompt_print_pdf_active(&h, &st_pp);
        }
    });

    let hw_crop = Rc::downgrade(handles);
    let st_crop = Rc::clone(state);
    handles.crop_toggle.connect_toggled(move |btn| {
        if let Some(h) = hw_crop.upgrade() {
            if !h.syncing_toggles.get() {
                {
                    let mut st = st_crop.borrow_mut();
                    if btn.is_active() {
                        let (img_w, img_h) = st.image_dimensions();
                        let edits = st.session.edits.clone();
                        st.viewport.enter_crop_mode(&edits, img_w, img_h);
                    } else {
                        let _ = st.viewport.commit_crop_mode();
                    }
                }
                h.viewport.queue_redraw();
                refresh_chrome(&h, &st_crop);
            }
        }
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
                let cw = h.canvas_overlay.width().max(1) as f64;
                let ch = h.canvas_overlay.height().max(1) as f64;
                let sf = h.canvas_overlay.scale_factor().max(1) as f64;
                st.viewport.zoom_to_100(cw, ch, img_w, img_h, rot, sf);
            } else {
                st.viewport.zoom_to_fit();
            }
        }
        h.viewport.queue_redraw();
        refresh_chrome(&h, &st_zoom);
    });

    let split = handles.split_view.clone();
    handles.inspector_toggle.connect_toggled(move |btn| {
        split.set_show_sidebar(btn.is_active());
    });

    attach_window_key_controller(handles, state, print_popover);
}
