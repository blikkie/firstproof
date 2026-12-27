use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;

use super::actions::{open_photo_async, process_effects, refresh_chrome, switch_view_mode, UiHandles};
use crate::debug_ipc::handlers::{capture_canvas_from_photo, sample_viewport_from_photo};
use crate::debug_ipc::{
    handle_ipc_command, resolve_socket_path, start_server_at, DebugIpcServer, IpcCommandOutcome,
};
use crate::state::DarkroomAppState;

/// Starts the Unix domain socket Debug IPC server and polls incoming requests on the GTK main loop.
pub(crate) fn start_debug_ipc_pump(
    handles_slot: &Rc<RefCell<Option<Rc<UiHandles>>>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    server_slot: &Rc<RefCell<Option<DebugIpcServer>>>,
) {
    let sock_path = resolve_socket_path();
    let (server, rx) = match start_server_at(sock_path.clone()) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!(
                "firstproof-linux: failed binding Debug IPC socket '{}': {err}",
                sock_path.display()
            );
            return;
        }
    };
    eprintln!(
        "firstproof-linux: Debug IPC listening on '{}'",
        server.socket_path().display()
    );
    *server_slot.borrow_mut() = Some(server);

    let weak_slot = Rc::downgrade(handles_slot);
    let st_ipc = Rc::clone(state);
    let srv_drop = Rc::clone(server_slot);
    if let Some(h) = handles_slot.borrow().as_ref() {
        h.window.connect_close_request(move |_| {
            let _ = srv_drop.borrow_mut().take();
            glib::Propagation::Proceed
        });
    }
    glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        let Some(slot) = weak_slot.upgrade() else {
            return glib::ControlFlow::Break;
        };
        loop {
            match rx.try_recv() {
                Ok(req) => {
                    let (reply, outcome) = match req.payload {
                        Ok(json) => {
                            let mut st = st_ipc.borrow_mut();
                            handle_ipc_command(&mut st, &json)
                        }
                        Err(msg) => (
                            serde_json::json!({ "status": "error", "message": msg }).to_string() + "\n",
                            IpcCommandOutcome::None,
                        ),
                    };
                    match outcome {
                        IpcCommandOutcome::CaptureCanvasBg { photo, edits, out_path } => {
                            let reply_tx = req.reply;
                            std::thread::spawn(move || {
                                let json = capture_canvas_from_photo(&photo, &edits, &out_path);
                                let _ = reply_tx.send(format!("{json}\n"));
                            });
                            continue;
                        }
                        IpcCommandOutcome::SampleViewportBg { photo, edits, points } => {
                            let reply_tx = req.reply;
                            std::thread::spawn(move || {
                                let json = sample_viewport_from_photo(&photo, &edits, &points);
                                let _ = reply_tx.send(format!("{json}\n"));
                            });
                            continue;
                        }
                        IpcCommandOutcome::RefreshDevelop(effects) => {
                            let thumb_path = if effects.is_empty() {
                                None
                            } else {
                                process_effects(&st_ipc, &effects)
                            };
                            let handles = slot.borrow().clone();
                            if let Some(h) = handles.as_ref() {
                                h.inspector.sync_from_current();
                                h.inspector.refresh_histogram();
                                if let Some(p) = thumb_path {
                                    h.grid.refresh_tile_for_path(&p);
                                }
                                h.viewport.queue_redraw();
                                refresh_chrome(h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::SwitchMode(mode) => {
                            let handles = slot.borrow().clone();
                            if let Some(h) = handles.as_ref() {
                                switch_view_mode(mode, h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::OpenPhoto(path) => {
                            let handles = slot.borrow().clone();
                            if let Some(h) = handles.as_ref() {
                                open_photo_async(path, false, crate::state::ViewMode::Detail, h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::InspectGridScroll => {
                            let handles = slot.borrow().clone();
                            let val = handles
                                .as_ref()
                                .map(|h| h.grid.inspect_grid_scroll_json())
                                .unwrap_or_else(|| {
                                    serde_json::json!({ "status": "error", "message": "UI not ready" })
                                });
                            let _ = req.reply.send(format!("{val}\n"));
                            continue;
                        }
                        IpcCommandOutcome::SetGridScope(scope) => {
                            st_ipc.borrow_mut().library.set_scope(scope);
                            let handles = slot.borrow().clone();
                            if let Some(h) = handles.as_ref() {
                                h.sidebar.refresh();
                                h.grid.sync_from_library();
                                refresh_chrome(h, &st_ipc);
                            }
                        }
                        IpcCommandOutcome::ScrollGridTo { index, y } => {
                            let handles = slot.borrow().clone();
                            let val = if let Some(h) = handles.as_ref() {
                                if let Some(idx) = index {
                                    h.grid.scroll_grid_to_index(idx);
                                } else if let Some(pos) = y {
                                    h.grid.scroll_grid_to_y(pos);
                                }
                                h.grid.inspect_grid_scroll_json()
                            } else {
                                serde_json::json!({ "status": "error", "message": "UI not ready" })
                            };
                            let _ = req.reply.send(format!("{val}\n"));
                            continue;
                        }
                        IpcCommandOutcome::None => {}
                    }
                    let _ = req.reply.send(reply);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
}
