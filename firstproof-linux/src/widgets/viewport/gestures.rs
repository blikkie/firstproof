use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{effective_display_dimensions, CanvasPoint, ViewportCursorHint, ViewportTool};
use firstproof_engine::EditSettings;
use gtk4::{gdk, glib, prelude::*};

use super::{schedule_wgpu_render, ViewportChangeCallback};
use crate::state::DarkroomAppState;

/// Attaches stationary full-canvas pointer, wheel, pinch, click, and drag controllers
/// onto `canvas_overlay` so hit-testing is identical across `wgpu` and GL backends.
#[allow(clippy::too_many_arguments)]
pub(super) fn wire_gestures(
    canvas_overlay: &gtk4::Overlay,
    viewport_stack: &gtk4::Stack,
    wgpu_picture: &gtk4::Picture,
    gl_area: &gtk4::GLArea,
    crop_overlay: &gtk4::DrawingArea,
    render_scheduled: &Rc<Cell<bool>>,
    state: &Rc<RefCell<DarkroomAppState>>,
    on_commit: &ViewportChangeCallback,
    on_status_refresh: &Rc<dyn Fn()>,
) {
    let trigger_redraw = {
        let stack_w = viewport_stack.downgrade();
        let pic_w = wgpu_picture.downgrade();
        let gl_w = gl_area.downgrade();
        let ov_w = crop_overlay.downgrade();
        let sched_w = Rc::clone(render_scheduled);
        let st_w = Rc::clone(state);
        Rc::new(move || {
            if let Some(ov) = ov_w.upgrade() {
                ov.queue_draw();
            }
            let is_wgpu = stack_w
                .upgrade()
                .is_some_and(|s| s.visible_child_name().as_deref() == Some("wgpu"));
            if is_wgpu {
                if let Some(pic) = pic_w.upgrade() {
                    schedule_wgpu_render(&pic, &sched_w, &st_w);
                }
            } else if let Some(gl) = gl_w.upgrade() {
                gl.queue_render();
            }
        })
    };

    let last_pointer = Rc::new(Cell::new((0.0_f64, 0.0_f64)));

    // Motion cursor hint controller on stationary canvas_overlay.
    let motion = gtk4::EventControllerMotion::new();
    let lp_motion = Rc::clone(&last_pointer);
    let st_motion = Rc::clone(state);
    let canvas_motion = canvas_overlay.downgrade();
    motion.connect_motion(move |_ctrl, x, y| {
        lp_motion.set((x, y));
        let Some(area) = canvas_motion.upgrade() else {
            return;
        };
        let hint = {
            let st = st_motion.borrow();
            let (img_w, img_h) = st.image_dimensions();
            st.viewport.cursor_hint_at(
                CanvasPoint { x, y },
                area.width().max(1) as f64,
                area.height().max(1) as f64,
                img_w,
                img_h,
                &st.session.edits,
            )
        };
        area.set_cursor_from_name(Some(cursor_name_for_hint(hint)));
    });
    canvas_overlay.add_controller(motion);

    // Smooth scroll / mouse wheel zoom around pointer.
    let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
    let lp_scroll = Rc::clone(&last_pointer);
    let st_scroll = Rc::clone(state);
    let canvas_scroll = canvas_overlay.downgrade();
    let redraw_scroll = Rc::clone(&trigger_redraw);
    let refresh_scroll = Rc::clone(on_status_refresh);
    scroll.connect_scroll(move |ctrl, dx, dy| {
        let Some(area) = canvas_scroll.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let mods = ctrl.current_event_state();
        let cw = area.width().max(1) as f64;
        let ch = area.height().max(1) as f64;
        let handled = if mods.contains(gdk::ModifierType::CONTROL_MASK) {
            let (px, py) = lp_scroll.get();
            let anchor = CanvasPoint {
                x: if px > 0.0 { px } else { cw * 0.5 },
                y: if py > 0.0 { py } else { ch * 0.5 },
            };
            let factor = (-dy * 0.14).exp().clamp(0.75, 1.35);
            st_scroll
                .borrow_mut()
                .viewport
                .zoom_at_point(factor, anchor, cw, ch);
            true
        } else {
            let mut st = st_scroll.borrow_mut();
            if st.viewport.camera.zoom_scale > 1.001 {
                let (pan_dx, pan_dy) =
                    if mods.contains(gdk::ModifierType::SHIFT_MASK) && dx.abs() < 1e-6 {
                        (-dy * 48.0, 0.0)
                    } else {
                        (-dx * 48.0, -dy * 48.0)
                    };
                st.viewport.pan_by(pan_dx, pan_dy, cw, ch);
                true
            } else {
                false
            }
        };
        if !handled {
            return glib::Propagation::Proceed;
        }
        redraw_scroll();
        refresh_scroll();
        glib::Propagation::Stop
    });
    canvas_overlay.add_controller(scroll);

    // Touchpad pinch-to-zoom (Wayland GestureZoom).
    let zoom_gesture = gtk4::GestureZoom::new();
    let base_zoom = Rc::new(Cell::new(1.0_f64));
    let st_zb = Rc::clone(state);
    let bz_begin = Rc::clone(&base_zoom);
    zoom_gesture.connect_begin(move |_g, _seq| {
        bz_begin.set(st_zb.borrow().viewport.camera.zoom_scale);
    });
    let st_zs = Rc::clone(state);
    let bz_chg = Rc::clone(&base_zoom);
    let canvas_zs = canvas_overlay.downgrade();
    let redraw_zs = Rc::clone(&trigger_redraw);
    let refresh_zs = Rc::clone(on_status_refresh);
    zoom_gesture.connect_scale_changed(move |g, scale| {
        let Some(area) = canvas_zs.upgrade() else {
            return;
        };
        let (cx, cy) = g
            .bounding_box_center()
            .unwrap_or((area.width() as f64 * 0.5, area.height() as f64 * 0.5));
        let target_zoom = (bz_chg.get() * scale).clamp(1.0, 16.0);
        {
            let mut st = st_zs.borrow_mut();
            let current = st.viewport.camera.zoom_scale.max(1e-6);
            let factor = target_zoom / current;
            st.viewport.zoom_at_point(
                factor,
                CanvasPoint { x: cx, y: cy },
                area.width().max(1) as f64,
                area.height().max(1) as f64,
            );
        }
        redraw_zs();
        refresh_zs();
    });
    canvas_overlay.add_controller(zoom_gesture);

    // Double-click toggles 100% zoom <-> Fit anchored at click coordinates;
    // single-click samples neutral WB when the Eyedropper tool is active.
    let click = gtk4::GestureClick::new();
    let st_click = Rc::clone(state);
    let canvas_click = canvas_overlay.downgrade();
    let redraw_click = Rc::clone(&trigger_redraw);
    let cb_click = Rc::clone(on_commit);
    let refresh_click = Rc::clone(on_status_refresh);
    click.connect_pressed(move |_g, n_press, x, y| {
        let Some(area) = canvas_click.upgrade() else {
            return;
        };
        area.grab_focus();
        if n_press == 1 {
            let wb_effects = {
                let mut st = st_click.borrow_mut();
                if st.viewport.tool != ViewportTool::WhiteBalanceEyedropper {
                    Vec::new()
                } else {
                    let (img_w, img_h) = st.image_dimensions();
                    let rot = st.session.edits.rotation;
                    let cw = area.width().max(1) as f64;
                    let ch = area.height().max(1) as f64;
                    let uv_opt = st.viewport.canvas_to_image_uv(
                        CanvasPoint { x, y },
                        cw,
                        ch,
                        img_w,
                        img_h,
                        rot,
                    );
                    let sampled = uv_opt.and_then(|uv| {
                        st.active_photo.as_ref().and_then(|p| {
                            crate::widgets::inspector::sample_photo_wb_at_uv(p, uv)
                        })
                    });
                    st.viewport.tool = ViewportTool::None;
                    if let Some((temp, tint)) = sampled {
                        let mut next = st.session.edits.clone();
                        next.temperature = temp;
                        next.tint = tint;
                        st.session.commit_edits("White Balance Eyedropper", next)
                    } else {
                        Vec::new()
                    }
                }
            };
            if !wb_effects.is_empty() {
                cb_click(wb_effects);
                redraw_click();
            }
            refresh_click();
            return;
        }
        if n_press != 2 {
            return;
        }
        {
            let mut st = st_click.borrow_mut();
            if st.viewport.tool == ViewportTool::Crop {
                return;
            }
            if st.viewport.camera.is_zoomed_100 || st.viewport.camera.zoom_scale > 1.05 {
                st.viewport.zoom_to_fit();
            } else {
                let (img_w, img_h) = st.image_dimensions();
                let (fit_img_w, fit_img_h) = effective_display_dimensions(
                    img_w,
                    img_h,
                    &st.session.edits,
                    false,
                    st.session.is_showing_original,
                );
                let rot = st.session.edits.rotation;
                let scale = area.scale_factor().max(1) as f64;
                st.viewport.zoom_to_double_click_at_point(
                    CanvasPoint { x, y },
                    area.width().max(1) as f64,
                    area.height().max(1) as f64,
                    fit_img_w,
                    fit_img_h,
                    rot,
                    scale,
                );
            }
        }
        redraw_click();
        refresh_click();
    });
    canvas_overlay.add_controller(click);

    // Stationary full-canvas drag: crop handles/inside/rotate when Crop active, pan when zoomed.
    let drag = gtk4::GestureDrag::new();
    let drag_start = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    let drag_last_offset = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    let drag_before_edits = Rc::new(RefCell::new(None::<EditSettings>));

    let st_db = Rc::clone(state);
    let ds_b = Rc::clone(&drag_start);
    let dl_b = Rc::clone(&drag_last_offset);
    let dbe_b = Rc::clone(&drag_before_edits);
    let canvas_db = canvas_overlay.downgrade();
    drag.connect_drag_begin(move |_g, x, y| {
        let Some(area) = canvas_db.upgrade() else {
            return;
        };
        area.grab_focus();
        ds_b.set((x, y));
        dl_b.set((0.0, 0.0));
        let mut st = st_db.borrow_mut();
        if st.viewport.tool == ViewportTool::Crop {
            let cw = area.width().max(1) as f64;
            let ch = area.height().max(1) as f64;
            let (img_w, img_h) = st.image_dimensions();
            let edits_snapshot = st.session.edits.clone();
            let preset = st.viewport.crop_aspect_preset;
            let is_portrait = st.viewport.crop_is_portrait;
            st.viewport.begin_crop_drag(
                CanvasPoint { x, y },
                cw,
                ch,
                img_w,
                img_h,
                &edits_snapshot,
                preset,
                is_portrait,
            );
            *dbe_b.borrow_mut() = Some(edits_snapshot);
        }
    });

    let st_du = Rc::clone(state);
    let ds_u = Rc::clone(&drag_start);
    let dl_u = Rc::clone(&drag_last_offset);
    let canvas_du = canvas_overlay.downgrade();
    let redraw_du = Rc::clone(&trigger_redraw);
    drag.connect_drag_update(move |_g, dx, dy| {
        let Some(area) = canvas_du.upgrade() else {
            return;
        };
        let cw = area.width().max(1) as f64;
        let ch = area.height().max(1) as f64;
        {
            let mut st = st_du.borrow_mut();
            if st.viewport.tool == ViewportTool::Crop {
                let (sx, sy) = ds_u.get();
                let (img_w, img_h) = st.image_dimensions();
                let mut edits = st.session.edits.clone();
                st.viewport.update_crop_drag(
                    CanvasPoint { x: sx + dx, y: sy + dy },
                    cw,
                    ch,
                    img_w,
                    img_h,
                    &mut edits,
                );
                st.session.edits = edits;
            } else {
                let (lx, ly) = dl_u.get();
                st.viewport.pan_by(dx - lx, dy - ly, cw, ch);
                dl_u.set((dx, dy));
            }
        }
        redraw_du();
    });

    let st_de = Rc::clone(state);
    let dbe_e = Rc::clone(&drag_before_edits);
    let cb_de = Rc::clone(on_commit);
    let ov_de = crop_overlay.downgrade();
    drag.connect_drag_end(move |_g, _dx, _dy| {
        let effects = {
            let mut st = st_de.borrow_mut();
            if st.viewport.tool == ViewportTool::Crop {
                let final_edits = st.session.edits.clone();
                let changed = st.viewport.end_crop_drag(&final_edits);
                if let Some(before) = dbe_e.borrow_mut().take() {
                    if changed {
                        st.session.edits = before;
                        st.session.commit_edits("Crop & Straighten", final_edits)
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        };
        if let Some(ov) = ov_de.upgrade() {
            ov.queue_draw();
        }
        if !effects.is_empty() {
            cb_de(effects);
        }
    });
    canvas_overlay.add_controller(drag);
}

fn cursor_name_for_hint(hint: ViewportCursorHint) -> &'static str {
    match hint {
        ViewportCursorHint::Default => "default",
        ViewportCursorHint::Grab => "grab",
        ViewportCursorHint::Grabbing => "grabbing",
        ViewportCursorHint::Crosshair => "crosshair",
        ViewportCursorHint::ResizeNwSe => "nwse-resize",
        ViewportCursorHint::ResizeNeSw => "nesw-resize",
        ViewportCursorHint::ResizeNs => "ns-resize",
        ViewportCursorHint::ResizeEw => "ew-resize",
        ViewportCursorHint::Rotate => "grab",
    }
}
