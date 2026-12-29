use std::cell::RefCell;
use std::rc::Rc;

use firstproof_app_core::{CropHandle, ViewportTool};
use gtk4::prelude::*;

use crate::state::DarkroomAppState;

/// Wires stationary Cairo crop-frame overlay drawing (`can-target = false`).
pub(super) fn wire_crop_overlay(
    crop_overlay: &gtk4::DrawingArea,
    canvas_overlay: &gtk4::Overlay,
    state: &Rc<RefCell<DarkroomAppState>>,
) {
    let state_draw = Rc::clone(state);
    let canvas_weak = canvas_overlay.downgrade();
    crop_overlay.set_draw_func(move |_area, cr, width, height| {
        let st = state_draw.borrow();
        if st.viewport.tool != ViewportTool::Crop
            || st.active_photo.is_none()
            || st.session.is_showing_original
        {
            return;
        }
        let (img_w, img_h) = st.image_dimensions();
        let cw = canvas_weak
            .upgrade()
            .map(|g| g.width().max(1) as f64)
            .unwrap_or(width.max(1) as f64);
        let ch = canvas_weak
            .upgrade()
            .map(|g| g.height().max(1) as f64)
            .unwrap_or(height.max(1) as f64);

        let prims = st
            .viewport
            .overlay_primitives(cw, ch, img_w, img_h, &st.session.edits);
        let crop = prims.crop_rect;

        // Dim cropped exterior using even-odd fill rule inside canvas bounds.
        cr.set_fill_rule(gtk4::cairo::FillRule::EvenOdd);
        cr.rectangle(0.0, 0.0, cw, ch);
        cr.rectangle(crop.x, crop.y, crop.width, crop.height);
        cr.set_source_rgba(0.04, 0.04, 0.04, 0.62);
        let _ = cr.fill();

        // Subtle rule-of-thirds guides.
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.32);
        cr.set_line_width(1.0);
        for &vx in &prims.thirds_vertical_x {
            cr.move_to(vx, crop.y);
            cr.line_to(vx, crop.max_y());
        }
        for &hy in &prims.thirds_horizontal_y {
            cr.move_to(crop.x, hy);
            cr.line_to(crop.max_x(), hy);
        }
        let _ = cr.stroke();

        // Outer 1px crop frame.
        cr.set_source_rgba(0.95, 0.95, 0.95, 0.92);
        cr.set_line_width(1.2);
        cr.rectangle(crop.x, crop.y, crop.width, crop.height);
        let _ = cr.stroke();

        // Corner L-brackets.
        let arm = 14.0_f64.min(crop.width * 0.25).min(crop.height * 0.25);
        cr.set_line_width(2.5);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
        let x0 = crop.x;
        let y0 = crop.y;
        let x1 = crop.max_x();
        let y1 = crop.max_y();

        for &(cx, cy, dx, dy) in &[
            (x0, y0, arm, arm),
            (x1, y0, -arm, arm),
            (x0, y1, arm, -arm),
            (x1, y1, -arm, -arm),
        ] {
            cr.move_to(cx + dx, cy);
            cr.line_to(cx, cy);
            cr.line_to(cx, cy + dy);
        }
        let _ = cr.stroke();

        if prims.active_handle == Some(CropHandle::Rotate) || prims.straighten_angle_deg.abs() > 0.05
        {
            let label = format!("{:+.1}\u{00B0}", prims.straighten_angle_deg);
            cr.set_font_size(12.0);
            cr.set_source_rgba(0.12, 0.12, 0.12, 0.92);
            cr.rectangle(crop.center().x - 28.0, crop.y + 10.0, 56.0, 22.0);
            let _ = cr.fill();
            cr.set_source_rgba(0.95, 0.95, 0.95, 0.98);
            cr.move_to(crop.center().x - 19.0, crop.y + 25.0);
            let _ = cr.show_text(&label);
        }
    });
}
