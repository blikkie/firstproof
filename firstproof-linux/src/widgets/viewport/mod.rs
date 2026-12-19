mod overlay;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_app_core::{
    AppEffect, CanvasPoint, ViewportController, ViewportCursorHint, ViewportTool,
};
use firstproof_engine::EditSettings;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;

use crate::color_mgmt::detect_display_color_state;
use crate::io::PhotoPixels;
use crate::renderer::{load_gl_context_for_gtk, GlDarkroomRenderer, RenderGeometry};
use crate::state::DarkroomAppState;

/// Callback hooks notified when viewport interactions commit edits or change zoom.
pub type ViewportChangeCallback = Rc<dyn Fn(Vec<AppEffect>)>;

/// Manages `GtkGLArea`, stationary `GtkDrawingArea` crop overlay (`can-target = false`), and gestures.
pub struct ViewportWidget {
    gl_area: gtk4::GLArea,
    crop_overlay: gtk4::DrawingArea,
    state: Rc<RefCell<DarkroomAppState>>,
}

impl ViewportWidget {
    pub fn connect(
        gl_area: gtk4::GLArea,
        crop_overlay: gtk4::DrawingArea,
        state: Rc<RefCell<DarkroomAppState>>,
        on_commit: ViewportChangeCallback,
        on_status_refresh: Rc<dyn Fn()>,
    ) -> Self {
        // Prefer GLES 3.0 (native on Wayland/Mesa) with Desktop GL 3.3 fallback for GLX drivers.
        gl_area.set_allowed_apis(gdk::GLAPI::GLES | gdk::GLAPI::GL);
        crop_overlay.set_can_target(false);

        Self::wire_gl_lifecycle(&gl_area, &state, &on_status_refresh);
        overlay::wire_crop_overlay(&crop_overlay, &gl_area, &state);
        Self::wire_gestures(&gl_area, &crop_overlay, &state, &on_commit, &on_status_refresh);

        Self {
            gl_area,
            crop_overlay,
            state,
        }
    }

    pub fn queue_redraw(&self) {
        self.gl_area.queue_render();
        self.crop_overlay.queue_draw();
    }

    pub fn load_photo_into_gpu(&self) {
        self.state.borrow_mut().pending_gpu_upload = true;
        self.queue_redraw();
    }

    fn wire_gl_lifecycle(
        gl_area: &gtk4::GLArea,
        state: &Rc<RefCell<DarkroomAppState>>,
        on_status_refresh: &Rc<dyn Fn()>,
    ) {
        let state_realize = Rc::clone(state);
        let refresh_realize = Rc::clone(on_status_refresh);
        gl_area.connect_realize(move |area| {
            area.make_current();
            if area.error().is_some() {
                return;
            }
            let gl = match load_gl_context_for_gtk() {
                Ok(ctx) => ctx,
                Err(err) => {
                    eprintln!("firstproof-linux GL loader error: {err}");
                    return;
                }
            };
            let mut renderer = match unsafe { GlDarkroomRenderer::new(gl) } {
                Ok(r) => r,
                Err(err) => {
                    eprintln!("firstproof-linux GL init error: {err}");
                    return;
                }
            };

            let color_state = detect_display_color_state(area);
            if let Some(lut) = &color_state.display_icc_lut {
                renderer.upload_display_icc_lut(lut.size, &lut.data_rgba32f);
            }

            {
                let mut st = state_realize.borrow_mut();
                st.host
                    .set_display_color_info(color_state.display_color_info.clone());
                st.color_state = color_state;
                st.renderer = Some(renderer);
                st.last_uploaded_curves = None;
                st.last_uploaded_lut = None;
                st.last_uploaded_proof_key = None;
                st.pending_gpu_upload = true;
            }
            refresh_realize();
        });

        let state_resize = Rc::clone(state);
        let refresh_resize = Rc::clone(on_status_refresh);
        gl_area.connect_resize(move |_area, w, h| {
            {
                let mut st = state_resize.borrow_mut();
                st.phys_width = w.max(1);
                st.phys_height = h.max(1);
            }
            refresh_resize();
        });

        let state_render = Rc::clone(state);
        gl_area.connect_render(move |area, _gl_ctx| {
            let mut st = state_render.borrow_mut();
            let pending_upload = st.pending_gpu_upload;

            if pending_upload {
                let upload_result = match (&st.renderer, &st.active_photo) {
                    (Some(r), Some(photo)) => {
                        match &*photo.pixels {
                            PhotoPixels::RawF16(buf) => r.upload_raw_f16(photo.width, photo.height, buf),
                            PhotoPixels::RasterRgba8(buf) => r.upload_rgba8(photo.width, photo.height, buf),
                        }
                        true
                    }
                    _ => false,
                };
                if upload_result {
                    st.pending_gpu_upload = false;
                    st.last_uploaded_curves = None;
                }
            }

            let needs_curves = st
                .last_uploaded_curves
                .as_ref()
                .is_none_or(|prev| prev.curves != st.session.edits.curves);
            if needs_curves {
                if let Some(ref r) = st.renderer {
                    r.upload_tone_curves(&st.session.edits);
                }
                st.last_uploaded_curves = Some(st.session.edits.clone());
            }

            let target_lut = st.session.edits.lut_name.clone();
            let cached_name = st.last_uploaded_lut.as_ref().map(|(n, _)| n.as_str());
            if cached_name != target_lut.as_deref() {
                let uploaded_size = if let Some(ref r) = st.renderer {
                    match target_lut.as_deref() {
                        Some(name) if !name.is_empty() => {
                            if let Ok(cube) = firstproof_core::lut::load_global_or_cube_lut(name) {
                                r.upload_lut3d(cube.size as u32, &cube.data);
                                cube.size as f32
                            } else {
                                r.clear_lut3d();
                                0.0
                            }
                        }
                        _ => {
                            r.clear_lut3d();
                            0.0
                        }
                    }
                } else {
                    0.0
                };
                st.last_uploaded_lut = target_lut.map(|name| (name, uploaded_size));
            }
            let lut_size = st
                .last_uploaded_lut
                .as_ref()
                .map(|(_, sz)| *sz)
                .unwrap_or(0.0);

            let logical_w = area.width().max(1) as f64;
            let logical_h = area.height().max(1) as f64;
            let (img_w, img_h) = match &st.active_photo {
                Some(p) => (p.width.max(1) as f64, p.height.max(1) as f64),
                None => (1.0, 1.0),
            };
            let is_linear_raw = st.active_photo.as_ref().is_some_and(|p| p.is_linear_raw);
            let rot = st.session.edits.rotation;
            let is_crop_active = st.viewport.tool == ViewportTool::Crop;
            let (fit_img_w, fit_img_h) = effective_display_dimensions(
                img_w,
                img_h,
                &st.session.edits,
                is_crop_active,
                st.session.is_showing_original,
            );
            let fit = ViewportController::compute_image_rect(
                logical_w,
                logical_h,
                fit_img_w,
                fit_img_h,
                rot,
            );
            let zoom_scale = st.viewport.camera.zoom_scale as f32;
            let pan_offset = [
                (2.0 * st.viewport.camera.pan_x / logical_w) as f32,
                -(2.0 * st.viewport.camera.pan_y / logical_h) as f32,
            ];
            let geom = RenderGeometry {
                fit_scale: [(fit.width / logical_w) as f32, (fit.height / logical_h) as f32],
                zoom_scale,
                pan_offset,
                flip: [
                    if st.session.edits.flip_horizontal { 1.0 } else { 0.0 },
                    if st.session.edits.flip_vertical { 1.0 } else { 0.0 },
                ],
                rotation_deg: rot.rem_euclid(360),
            };

            let phys_w = st.phys_width.max(area.width() * area.scale_factor()).max(1);
            let phys_h = st.phys_height.max(area.height() * area.scale_factor()).max(1);

            let lens_coeffs = st
                .active_photo
                .as_ref()
                .and_then(|p| p.lens_coefficients.as_ref());
            let mut uniforms = st.session.pack_uniforms(
                (img_w / img_h) as f32,
                is_linear_raw,
                is_crop_active,
                false,
                lens_coeffs,
                lut_size,
            );
            let desired_proof_key = if st.soft_proof_enabled && !st.session.is_showing_original {
                if let Some((ref pid, intent, _, _)) = st.soft_proof_lut {
                    if pid == &st.soft_proof_profile_id && intent == st.soft_proof_intent {
                        format!("soft:{pid}:{intent:?}")
                    } else {
                        "identity".to_string()
                    }
                } else {
                    "identity".to_string()
                }
            } else if st.color_state.display_icc_lut.is_some() && !st.session.is_showing_original {
                "display_icc".to_string()
            } else {
                "identity".to_string()
            };

            if st.last_uploaded_proof_key.as_deref() != Some(desired_proof_key.as_str()) {
                let mut uploaded = false;
                let s = &mut *st;
                if let Some(ref mut r) = s.renderer {
                    if desired_proof_key.starts_with("soft:") {
                        if let Some((_, _, sz, ref bytes)) = s.soft_proof_lut {
                            r.upload_display_icc_lut(sz, bytes);
                            uploaded = true;
                        }
                    } else if desired_proof_key == "display_icc" {
                        if let Some(ref lut) = s.color_state.display_icc_lut {
                            r.upload_display_icc_lut(lut.size, &lut.data_rgba32f);
                            uploaded = true;
                        }
                    }
                    if !uploaded {
                        r.clear_display_icc_lut();
                    }
                }
                s.last_uploaded_proof_key = Some(desired_proof_key.clone());
            }

            if let Some(ref r) = st.renderer {
                let is_soft = desired_proof_key.starts_with("soft:");
                if is_soft {
                    uniforms.soft_proof_enabled = 1;
                    uniforms.gamut_warning_enabled = i32::from(st.gamut_warning_enabled);
                } else if desired_proof_key == "display_icc" && r.has_display_icc_lut() {
                    uniforms.soft_proof_enabled = 1;
                    uniforms.gamut_warning_enabled = 0;
                } else {
                    uniforms.soft_proof_enabled = 0;
                    uniforms.gamut_warning_enabled = 0;
                }
                uniforms.clipping_overlay_active =
                    i32::from(st.clipping_overlay_active && !st.session.is_showing_original);
                r.render(phys_w, phys_h, &uniforms, &geom);
            }

            glib::Propagation::Stop
        });

        let state_unrealize = Rc::clone(state);
        gl_area.connect_unrealize(move |area| {
            area.make_current();
            if let Some(ref mut renderer) = state_unrealize.borrow_mut().renderer.take() {
                renderer.destroy();
            }
        });
    }

    fn wire_gestures(
        gl_area: &gtk4::GLArea,
        crop_overlay: &gtk4::DrawingArea,
        state: &Rc<RefCell<DarkroomAppState>>,
        on_commit: &ViewportChangeCallback,
        on_status_refresh: &Rc<dyn Fn()>,
    ) {
        let last_pointer = Rc::new(Cell::new((0.0_f64, 0.0_f64)));

        // Motion cursor hint controller on stationary GLArea
        let motion = gtk4::EventControllerMotion::new();
        let lp_motion = Rc::clone(&last_pointer);
        let st_motion = Rc::clone(state);
        let gl_motion = gl_area.downgrade();
        motion.connect_motion(move |_ctrl, x, y| {
            lp_motion.set((x, y));
            let Some(area) = gl_motion.upgrade() else {
                return;
            };
            let st = st_motion.borrow();
            let (img_w, img_h) = st.image_dimensions();
            let hint = st.viewport.cursor_hint_at(
                CanvasPoint { x, y },
                area.width().max(1) as f64,
                area.height().max(1) as f64,
                img_w,
                img_h,
                &st.session.edits,
            );
            area.set_cursor_from_name(Some(cursor_name_for_hint(hint)));
        });
        gl_area.add_controller(motion);

        // Smooth scroll / mouse wheel zoom around pointer
        let scroll = gtk4::EventControllerScroll::new(
            gtk4::EventControllerScrollFlags::BOTH_AXES,
        );
        let lp_scroll = Rc::clone(&last_pointer);
        let st_scroll = Rc::clone(state);
        let gl_scroll = gl_area.downgrade();
        let ov_scroll = crop_overlay.downgrade();
        let refresh_scroll = Rc::clone(on_status_refresh);
        scroll.connect_scroll(move |ctrl, dx, dy| {
            let Some(area) = gl_scroll.upgrade() else {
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
                st_scroll.borrow_mut().viewport.zoom_at_point(factor, anchor, cw, ch);
                true
            } else {
                let mut st = st_scroll.borrow_mut();
                if st.viewport.camera.zoom_scale > 1.001 {
                    let (pan_dx, pan_dy) = if mods.contains(gdk::ModifierType::SHIFT_MASK) && dx.abs() < 1e-6 {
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
            area.queue_render();
            if let Some(ov) = ov_scroll.upgrade() {
                ov.queue_draw();
            }
            refresh_scroll();
            glib::Propagation::Stop
        });
        gl_area.add_controller(scroll);

        // Touchpad pinch-to-zoom (Wayland GestureZoom)
        let zoom_gesture = gtk4::GestureZoom::new();
        let base_zoom = Rc::new(Cell::new(1.0_f64));
        let st_zb = Rc::clone(state);
        let bz_begin = Rc::clone(&base_zoom);
        zoom_gesture.connect_begin(move |_g, _seq| {
            bz_begin.set(st_zb.borrow().viewport.camera.zoom_scale);
        });
        let st_zs = Rc::clone(state);
        let bz_chg = Rc::clone(&base_zoom);
        let gl_zs = gl_area.downgrade();
        let refresh_zs = Rc::clone(on_status_refresh);
        zoom_gesture.connect_scale_changed(move |g, scale| {
            let Some(area) = gl_zs.upgrade() else {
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
            area.queue_render();
            refresh_zs();
        });
        gl_area.add_controller(zoom_gesture);

        // Double-click toggles 100% zoom <-> Fit anchored at click coordinates;
        // single-click samples neutral WB when the Eyedropper tool is active.
        let click = gtk4::GestureClick::new();
        let st_click = Rc::clone(state);
        let gl_click = gl_area.downgrade();
        let ov_click = crop_overlay.downgrade();
        let cb_click = Rc::clone(on_commit);
        let refresh_click = Rc::clone(on_status_refresh);
        click.connect_pressed(move |_g, n_press, x, y| {
            let Some(area) = gl_click.upgrade() else {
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
                            st.active_photo
                                .as_ref()
                                .and_then(|p| crate::widgets::inspector::sample_photo_wb_at_uv(p, uv))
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
                    area.queue_render();
                    refresh_click();
                } else {
                    refresh_click();
                }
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
            area.queue_render();
            if let Some(ov) = ov_click.upgrade() {
                ov.queue_draw();
            }
            refresh_click();
        });
        gl_area.add_controller(click);

        // Stationary full-canvas drag: crop handles/inside/rotate when Crop active, pan when zoomed.
        let drag = gtk4::GestureDrag::new();
        let drag_start = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
        let drag_last_offset = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
        let drag_before_edits = Rc::new(RefCell::new(None::<EditSettings>));

        let st_db = Rc::clone(state);
        let ds_b = Rc::clone(&drag_start);
        let dl_b = Rc::clone(&drag_last_offset);
        let dbe_b = Rc::clone(&drag_before_edits);
        let gl_db = gl_area.downgrade();
        drag.connect_drag_begin(move |_g, x, y| {
            let Some(area) = gl_db.upgrade() else {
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
        let gl_du = gl_area.downgrade();
        let ov_du = crop_overlay.downgrade();
        drag.connect_drag_update(move |_g, dx, dy| {
            let Some(area) = gl_du.upgrade() else {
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
            area.queue_render();
            if let Some(ov) = ov_du.upgrade() {
                ov.queue_draw();
            }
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
        gl_area.add_controller(drag);
    }
}

/// Computes displayed image dimensions, cropping aspect ratio when Crop mode and Original toggle are inactive.
pub fn effective_display_dimensions(
    img_w: f64,
    img_h: f64,
    edits: &EditSettings,
    is_crop_active: bool,
    is_showing_original: bool,
) -> (f64, f64) {
    if is_crop_active || is_showing_original {
        return (img_w.max(1.0), img_h.max(1.0));
    }
    let crop_w = (edits.crop_right - edits.crop_left).clamp(0.01, 1.0) as f64;
    let crop_h = (edits.crop_bottom - edits.crop_top).clamp(0.01, 1.0) as f64;
    ((img_w * crop_w).max(1.0), (img_h * crop_h).max(1.0))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_display_dimensions_preserves_cropped_aspect_ratio() {
        let mut edits = EditSettings::default();
        edits.crop_left = 0.25;
        edits.crop_right = 0.75; // 50% width
        edits.crop_top = 0.0;
        edits.crop_bottom = 1.0; // 100% height
        let (w, h) = effective_display_dimensions(3000.0, 2000.0, &edits, false, false);
        assert!((w - 1500.0).abs() < 1e-6);
        assert!((h - 2000.0).abs() < 1e-6);

        // Inside Crop mode or Original compare, show full uncropped canvas bounds
        let (cw, ch) = effective_display_dimensions(3000.0, 2000.0, &edits, true, false);
        assert!((cw - 3000.0).abs() < 1e-6);
        assert!((ch - 2000.0).abs() < 1e-6);
    }
}
