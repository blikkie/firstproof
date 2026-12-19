use std::cell::{Cell, RefCell};
use std::rc::Rc;

use firstproof_engine::curve::is_curve_active;
use firstproof_engine::{
    evaluate_curve_lut, CurvePointRecord, EditSettings, ToneCurvesRecord,
};
use gtk4::prelude::*;

use super::inspector::InspectorCallbacks;
use crate::state::DarkroomAppState;

/// Active tone-curve channel inside the darkroom Tone Curve editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveChannel {
    Master,
    Red,
    Green,
    Blue,
}

impl CurveChannel {
    fn points(self, curves: &ToneCurvesRecord) -> &[CurvePointRecord] {
        match self {
            Self::Master => &curves.master,
            Self::Red => &curves.red,
            Self::Green => &curves.green,
            Self::Blue => &curves.blue,
        }
    }

    fn points_mut(self, curves: &mut ToneCurvesRecord) -> &mut Vec<CurvePointRecord> {
        match self {
            Self::Master => &mut curves.master,
            Self::Red => &mut curves.red,
            Self::Green => &mut curves.green,
            Self::Blue => &mut curves.blue,
        }
    }

    fn stroke_rgba(self) -> (f64, f64, f64, f64) {
        match self {
            Self::Master => (0.92, 0.92, 0.92, 0.95),
            Self::Red => (0.95, 0.34, 0.34, 0.95),
            Self::Green => (0.34, 0.88, 0.44, 0.95),
            Self::Blue => (0.36, 0.62, 0.98, 0.95),
        }
    }
}

struct CurveDragSession {
    before_edits: EditSettings,
    point_index: usize,
    start_x: f64,
    start_y: f64,
}

/// Interactive monotone cubic spline Tone Curve editor (`RGB` / `R` / `G` / `B`).
pub struct ToneCurveWidget {
    drawing_area: gtk4::DrawingArea,
    channel_btns: [(CurveChannel, gtk4::ToggleButton); 4],
    active_channel: Rc<Cell<CurveChannel>>,
    state: Rc<RefCell<DarkroomAppState>>,
}

impl ToneCurveWidget {
    pub fn build(
        container: &gtk4::Box,
        state: Rc<RefCell<DarkroomAppState>>,
        callbacks: &InspectorCallbacks,
    ) -> Rc<Self> {
        container.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

        let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let title = gtk4::Label::new(Some("TONE CURVE"));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.add_css_class("inspector-section-title");

        let ch_group_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        ch_group_box.add_css_class("linked");
        let rgb_btn = gtk4::ToggleButton::with_label("RGB");
        rgb_btn.set_active(true);
        let r_btn = gtk4::ToggleButton::with_label("R");
        r_btn.set_group(Some(&rgb_btn));
        let g_btn = gtk4::ToggleButton::with_label("G");
        g_btn.set_group(Some(&rgb_btn));
        let b_btn = gtk4::ToggleButton::with_label("B");
        b_btn.set_group(Some(&rgb_btn));
        for btn in [&rgb_btn, &r_btn, &g_btn, &b_btn] {
            btn.add_css_class("flat");
            ch_group_box.append(btn);
        }

        let reset_btn = gtk4::Button::with_label("Reset");
        reset_btn.add_css_class("flat");
        reset_btn.set_tooltip_text(Some("Reset active tone curve channel"));

        header.append(&title);
        header.append(&ch_group_box);
        header.append(&reset_btn);
        container.append(&header);

        let aspect = gtk4::AspectFrame::new(0.5, 0.5, 1.0, false);
        let drawing_area = gtk4::DrawingArea::new();
        drawing_area.set_content_width(220);
        drawing_area.set_content_height(220);
        drawing_area.set_hexpand(true);
        drawing_area.add_css_class("instrument-surface");
        aspect.set_child(Some(&drawing_area));
        container.append(&aspect);

        let io_label = gtk4::Label::new(Some("In \u{2014}  \u{00B7}  Out \u{2014}"));
        io_label.set_xalign(1.0);
        io_label.add_css_class("slider-readout");
        container.append(&io_label);

        let active_channel = Rc::new(Cell::new(CurveChannel::Master));
        let drag_session: Rc<RefCell<Option<CurveDragSession>>> = Rc::new(RefCell::new(None));

        let st_draw = Rc::clone(&state);
        let ch_draw = Rc::clone(&active_channel);
        drawing_area.set_draw_func(move |_area, cr, width, height| {
            let curves = st_draw.borrow().session.edits.curves.clone();
            draw_tone_curve(cr, width as f64, height as f64, &curves, ch_draw.get());
        });

        Self::wire_gestures(
            &drawing_area,
            &io_label,
            &state,
            &active_channel,
            &drag_session,
            callbacks,
        );

        let channel_btns = [
            (CurveChannel::Master, rgb_btn),
            (CurveChannel::Red, r_btn),
            (CurveChannel::Green, g_btn),
            (CurveChannel::Blue, b_btn),
        ];
        for (channel, btn) in &channel_btns {
            let ch_ref = Rc::clone(&active_channel);
            let da_ref = drawing_area.downgrade();
            let ch = *channel;
            btn.connect_toggled(move |b| {
                if b.is_active() {
                    ch_ref.set(ch);
                    if let Some(da) = da_ref.upgrade() {
                        da.queue_draw();
                    }
                }
            });
        }

        let st_rst = Rc::clone(&state);
        let ch_rst = Rc::clone(&active_channel);
        let da_rst = drawing_area.downgrade();
        let redraw_rst = callbacks.on_redraw.clone();
        let eff_rst = callbacks.on_effects.clone();
        let hist_rst = callbacks.on_history_ui.clone();
        reset_btn.connect_clicked(move |_| {
            let effects = {
                let mut st = st_rst.borrow_mut();
                let mut next = st.session.edits.clone();
                *ch_rst.get().points_mut(&mut next.curves) = vec![
                    CurvePointRecord { x: 0.0, y: 0.0 },
                    CurvePointRecord { x: 1.0, y: 1.0 },
                ];
                st.session.commit_edits("Reset Tone Curve", next)
            };
            if let Some(da) = da_rst.upgrade() {
                da.queue_draw();
            }
            redraw_rst();
            if !effects.is_empty() {
                eff_rst(effects);
                hist_rst();
            }
        });

        Rc::new(Self {
            drawing_area,
            channel_btns,
            active_channel,
            state,
        })
    }

    pub fn queue_redraw(&self) {
        self.drawing_area.queue_draw();
    }

    #[allow(dead_code)]
    pub fn active_channel(&self) -> CurveChannel {
        self.active_channel.get()
    }

    #[allow(dead_code)]
    pub fn set_channel(&self, channel: CurveChannel) {
        self.active_channel.set(channel);
        for (ch, btn) in &self.channel_btns {
            if *ch == channel {
                btn.set_active(true);
            }
        }
        let _ = &self.state;
    }

    fn wire_gestures(
        drawing_area: &gtk4::DrawingArea,
        io_label: &gtk4::Label,
        state: &Rc<RefCell<DarkroomAppState>>,
        active_channel: &Rc<Cell<CurveChannel>>,
        drag_session: &Rc<RefCell<Option<CurveDragSession>>>,
        callbacks: &InspectorCallbacks,
    ) {
        let motion = gtk4::EventControllerMotion::new();
        let st_m = Rc::clone(state);
        let ch_m = Rc::clone(active_channel);
        let da_m = drawing_area.downgrade();
        let lbl_m = io_label.downgrade();
        motion.connect_motion(move |_ctrl, x, _y| {
            let (Some(da), Some(lbl)) = (da_m.upgrade(), lbl_m.upgrade()) else {
                return;
            };
            let w = da.width().max(1) as f64;
            let nx = (x / w).clamp(0.0, 1.0) as f32;
            let ny = {
                let st = st_m.borrow();
                let lut = evaluate_curve_lut(ch_m.get().points(&st.session.edits.curves));
                let idx = ((nx * 255.0).round() as usize).min(lut.len().saturating_sub(1));
                lut.get(idx).copied().unwrap_or(nx)
            };
            lbl.set_text(&format!("In {:>3}%  \u{00B7}  Out {:>3}%", (nx * 100.0).round() as i32, (ny * 100.0).round() as i32));
        });
        let lbl_leave = io_label.downgrade();
        motion.connect_leave(move |_ctrl| {
            if let Some(lbl) = lbl_leave.upgrade() {
                lbl.set_text("In \u{2014}  \u{00B7}  Out \u{2014}");
            }
        });
        drawing_area.add_controller(motion);

        let drag = gtk4::GestureDrag::new();
        let st_b = Rc::clone(state);
        let ch_b = Rc::clone(active_channel);
        let ds_b = Rc::clone(drag_session);
        let da_b = drawing_area.downgrade();
        let redraw_b = callbacks.on_redraw.clone();
        drag.connect_drag_begin(move |gesture, start_x, start_y| {
            let Some(da) = da_b.upgrade() else {
                return;
            };
            let w = da.width().max(1) as f64;
            let h = da.height().max(1) as f64;
            let nx = (start_x / w).clamp(0.0, 1.0) as f32;
            let ny = (1.0 - start_y / h).clamp(0.0, 1.0) as f32;
            let ch = ch_b.get();

            {
                let mut st = st_b.borrow_mut();
                let before = st.session.edits.clone();
                let pts = ch.points_mut(&mut st.session.edits.curves);
                let idx = if let Some(hit) = hit_test_curve_point(pts, start_x, start_y, w, h, 12.0)
                {
                    hit
                } else {
                    insert_curve_point(pts, CurvePointRecord { x: nx, y: ny })
                };
                *ds_b.borrow_mut() = Some(CurveDragSession {
                    before_edits: before,
                    point_index: idx,
                    start_x,
                    start_y,
                });
            }
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            da.queue_draw();
            redraw_b();
        });

        let st_u = Rc::clone(state);
        let ch_u = Rc::clone(active_channel);
        let ds_u = Rc::clone(drag_session);
        let da_u = drawing_area.downgrade();
        let lbl_u = io_label.downgrade();
        let redraw_u = callbacks.on_redraw.clone();
        drag.connect_drag_update(move |_g, off_x, off_y| {
            let Some(da) = da_u.upgrade() else {
                return;
            };
            let Some((idx, sx, sy)) = ds_u
                .borrow()
                .as_ref()
                .map(|s| (s.point_index, s.start_x, s.start_y))
            else {
                return;
            };
            let w = da.width().max(1) as f64;
            let h = da.height().max(1) as f64;
            let nx = ((sx + off_x) / w).clamp(0.0, 1.0) as f32;
            let ny = (1.0 - (sy + off_y) / h).clamp(0.0, 1.0) as f32;
            {
                let mut st = st_u.borrow_mut();
                let pts = ch_u.get().points_mut(&mut st.session.edits.curves);
                move_curve_point(pts, idx, nx, ny);
            }
            if let Some(lbl) = lbl_u.upgrade() {
                lbl.set_text(&format!("In {:>3}%  \u{00B7}  Out {:>3}%", (nx * 100.0).round() as i32, (ny * 100.0).round() as i32));
            }
            da.queue_draw();
            redraw_u();
        });

        let st_e = Rc::clone(state);
        let ds_e = Rc::clone(drag_session);
        let da_e = drawing_area.downgrade();
        let eff_e = callbacks.on_effects.clone();
        let hist_e = callbacks.on_history_ui.clone();
        let redraw_e = callbacks.on_redraw.clone();
        drag.connect_drag_end(move |_g, _off_x, _off_y| {
            let Some(sess) = ds_e.borrow_mut().take() else {
                return;
            };
            let effects = {
                let mut st = st_e.borrow_mut();
                let after = st.session.edits.clone();
                st.session.edits = sess.before_edits;
                st.session.commit_edits("Adjust Tone Curve", after)
            };
            if let Some(da) = da_e.upgrade() {
                da.queue_draw();
            }
            redraw_e();
            if !effects.is_empty() {
                eff_e(effects);
                hist_e();
            }
        });
        drawing_area.add_controller(drag);

        // Right-click or double-click removes an interior control point cleanly.
        let click = gtk4::GestureClick::new();
        click.set_button(0);
        click.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let st_c = Rc::clone(state);
        let ch_c = Rc::clone(active_channel);
        let da_c = drawing_area.downgrade();
        let redraw_c = callbacks.on_redraw.clone();
        let eff_c = callbacks.on_effects.clone();
        let hist_c = callbacks.on_history_ui.clone();
        click.connect_pressed(move |gesture, n_press, x, y| {
            let button = gesture.current_button();
            if !(button == 3 || (button == 1 && n_press == 2)) {
                return;
            }
            let Some(da) = da_c.upgrade() else {
                return;
            };
            let w = da.width().max(1) as f64;
            let h = da.height().max(1) as f64;
            let ch = ch_c.get();
            let effects = {
                let mut st = st_c.borrow_mut();
                let pts = ch.points( &st.session.edits.curves);
                let Some(idx) = hit_test_curve_point(pts, x, y, w, h, 12.0) else {
                    return;
                };
                if idx == 0 || idx + 1 >= pts.len() {
                    let target_y = if idx == 0 { 0.0 } else { 1.0 };
                    if (pts[idx].y - target_y).abs() < 1e-4 {
                        return;
                    }
                    let mut next = st.session.edits.clone();
                    ch.points_mut(&mut next.curves)[idx].y = target_y;
                    st.session.commit_edits("Reset Tone Curve Endpoint", next)
                } else {
                    let mut next = st.session.edits.clone();
                    remove_curve_point(ch.points_mut(&mut next.curves), idx);
                    st.session.commit_edits("Remove Tone Curve Point", next)
                }
            };
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            da.queue_draw();
            redraw_c();
            if !effects.is_empty() {
                eff_c(effects);
                hist_c();
            }
        });
        drawing_area.add_controller(click);
    }
}

pub fn hit_test_curve_point(
    pts: &[CurvePointRecord],
    px: f64,
    py: f64,
    w: f64,
    h: f64,
    radius_px: f64,
) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    let max_d2 = radius_px * radius_px;
    for (idx, pt) in pts.iter().enumerate() {
        let cx = pt.x as f64 * w;
        let cy = (1.0 - pt.y as f64) * h;
        let dx = px - cx;
        let dy = py - cy;
        let d2 = dx * dx + dy * dy;
        if d2 <= max_d2 && best.is_none_or(|(_, bd2)| d2 < bd2) {
            best = Some((idx, d2));
        }
    }
    best.map(|(i, _)| i)
}

pub fn insert_curve_point(pts: &mut Vec<CurvePointRecord>, pt: CurvePointRecord) -> usize {
    let clamped = CurvePointRecord {
        x: pt.x.clamp(0.01, 0.99),
        y: pt.y.clamp(0.0, 1.0),
    };
    let idx = pts.partition_point(|p| p.x < clamped.x);
    let safe_idx = idx.clamp(1, pts.len().saturating_sub(1).max(1));
    if safe_idx >= pts.len() {
        pts.push(clamped);
        pts.len() - 1
    } else {
        pts.insert(safe_idx, clamped);
        safe_idx
    }
}

pub fn move_curve_point(pts: &mut [CurvePointRecord], idx: usize, nx: f32, ny: f32) {
    if idx >= pts.len() {
        return;
    }
    let y = ny.clamp(0.0, 1.0);
    if idx == 0 {
        pts[0].x = 0.0;
        pts[0].y = y;
    } else if idx + 1 == pts.len() {
        pts[idx].x = 1.0;
        pts[idx].y = y;
    } else {
        let min_x = pts[idx - 1].x + 0.01;
        let max_x = pts[idx + 1].x - 0.01;
        pts[idx].x = nx.clamp(min_x, max_x.max(min_x));
        pts[idx].y = y;
    }
}

pub fn remove_curve_point(pts: &mut Vec<CurvePointRecord>, idx: usize) -> bool {
    if idx == 0 || idx + 1 >= pts.len() {
        return false;
    }
    pts.remove(idx);
    true
}

fn draw_tone_curve(
    cr: &gtk4::cairo::Context,
    w: f64,
    h: f64,
    curves: &ToneCurvesRecord,
    active: CurveChannel,
) {
    cr.set_source_rgb(0.07, 0.07, 0.07);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    // 4x4 quarter-tone grid
    cr.set_line_width(1.0);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
    for step in [0.25, 0.5, 0.75] {
        cr.move_to(step * w, 0.0);
        cr.line_to(step * w, h);
        cr.move_to(0.0, step * h);
        cr.line_to(w, step * h);
        let _ = cr.stroke();
    }

    // Subtle identity diagonal
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
    cr.move_to(0.0, h);
    cr.line_to(w, 0.0);
    let _ = cr.stroke();

    // Inactive channels if customized
    for ch in [
        CurveChannel::Red,
        CurveChannel::Green,
        CurveChannel::Blue,
        CurveChannel::Master,
    ] {
        if ch == active {
            continue;
        }
        let pts = ch.points(curves);
        if is_curve_active(pts) {
            let (r, g, b, _) = ch.stroke_rgba();
            draw_spline_path(cr, w, h, pts, (r, g, b, 0.35), 1.3);
        }
    }

    // Active spline + circular control points
    let pts = active.points(curves);
    draw_spline_path(cr, w, h, pts, active.stroke_rgba(), 2.0);
    let (r, g, b, _) = active.stroke_rgba();
    for pt in pts {
        let cx = pt.x as f64 * w;
        let cy = (1.0 - pt.y as f64) * h;
        cr.arc(cx, cy, 4.5, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(0.12, 0.12, 0.12);
        let _ = cr.fill_preserve();
        cr.set_line_width(1.6);
        cr.set_source_rgb(r, g, b);
        let _ = cr.stroke();
    }
}

fn draw_spline_path(
    cr: &gtk4::cairo::Context,
    w: f64,
    h: f64,
    pts: &[CurvePointRecord],
    rgba: (f64, f64, f64, f64),
    line_width: f64,
) {
    let lut = evaluate_curve_lut(pts);
    if lut.is_empty() {
        return;
    }
    let last = (lut.len() - 1).max(1) as f64;
    cr.move_to(0.0, (1.0 - lut[0].clamp(0.0, 1.0) as f64) * h);
    for (i, &y_val) in lut.iter().enumerate().skip(1) {
        let x = (i as f64 / last) * w;
        let y = (1.0 - y_val.clamp(0.0, 1.0) as f64) * h;
        cr.line_to(x, y);
    }
    cr.set_line_width(line_width);
    cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
    let _ = cr.stroke();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_point_insert_move_and_remove_invariants() {
        let mut pts = vec![
            CurvePointRecord { x: 0.0, y: 0.0 },
            CurvePointRecord { x: 1.0, y: 1.0 },
        ];
        let idx = insert_curve_point(&mut pts, CurvePointRecord { x: 0.4, y: 0.3 });
        assert_eq!(idx, 1);
        assert_eq!(pts.len(), 3);

        // Endpoint X stays pinned at 0.0 even when dragged rightward
        move_curve_point(&mut pts, 0, 0.3, 0.12);
        assert_eq!(pts[0].x, 0.0);
        assert!((pts[0].y - 0.12).abs() < 1e-5);

        // Interior point stays ordered between neighbors
        move_curve_point(&mut pts, 1, 1.5, 0.8);
        assert!(pts[1].x <= 0.99 + 1e-5);
        assert!((pts[1].y - 0.8).abs() < 1e-5);

        // Hit-testing finds closest point within radius
        assert_eq!(hit_test_curve_point(&pts, 200.0, 0.0, 200.0, 200.0, 12.0), Some(2));
        // Endpoints cannot be removed; interior point removes cleanly
        assert!(!remove_curve_point(&mut pts, 0));
        assert!(!remove_curve_point(&mut pts, 2));
        assert!(remove_curve_point(&mut pts, 1));
        assert_eq!(pts.len(), 2);
    }
}
