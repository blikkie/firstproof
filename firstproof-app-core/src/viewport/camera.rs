use super::{CanvasPoint, ViewportController};

fn finite_or(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

impl ViewportController {
    /// Clamps pan offsets against letterboxed/pillarboxed image scale factors (`fit_scale_x`,
    /// `fit_scale_y`) rather than assuming the image fills the entire canvas.
    pub fn clamp_pan_with_fit(
        &mut self,
        canvas_w: f64,
        canvas_h: f64,
        fit_scale_x: f64,
        fit_scale_y: f64,
    ) {
        let cw = finite_or(canvas_w, 0.0).max(0.0);
        let ch = finite_or(canvas_h, 0.0).max(0.0);
        let fsx = finite_or(fit_scale_x, 1.0).max(0.0);
        let fsy = finite_or(fit_scale_y, 1.0).max(0.0);
        let zoom = finite_or(self.camera.zoom_scale, 1.0).max(1.0);
        let max_x = ((fsx * zoom - 1.0) * cw * 0.5).max(0.0);
        let max_y = ((fsy * zoom - 1.0) * ch * 0.5).max(0.0);
        self.camera.zoom_scale = zoom;
        self.camera.pan_x = finite_or(self.camera.pan_x, 0.0).clamp(-max_x, max_x);
        self.camera.pan_y = finite_or(self.camera.pan_y, 0.0).clamp(-max_y, max_y);
    }

    /// Applies focal-anchored pinch zoom and pan delta bounded by `max_zoom` and letterbox fit
    /// scales. Resets to fit when resulting zoom falls to `<= 1.001`.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_pinch_with_fit(
        &mut self,
        zoom_factor: f64,
        pan_dx: f64,
        pan_dy: f64,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        fit_scale_x: f64,
        fit_scale_y: f64,
        max_zoom: f64,
    ) {
        let cap = finite_or(max_zoom, 16.0).max(1.0);
        let factor = finite_or(zoom_factor, 1.0).max(0.0);
        let dx = finite_or(pan_dx, 0.0);
        let dy = finite_or(pan_dy, 0.0);
        let old_zoom = finite_or(self.camera.zoom_scale, 1.0).clamp(1.0, cap);
        let new_zoom = (old_zoom * factor).clamp(1.0, cap);
        if new_zoom <= 1.001 {
            self.zoom_to_fit();
            return;
        }
        let ratio = new_zoom / old_zoom.max(1e-6);
        let cx = finite_or(canvas_w, 0.0) * 0.5;
        let cy = finite_or(canvas_h, 0.0) * 0.5;
        let ax = finite_or(anchor.x, cx);
        let ay = finite_or(anchor.y, cy);
        self.camera.pan_x = (finite_or(self.camera.pan_x, 0.0) - (ax - cx)) * ratio + (ax - cx) + dx;
        self.camera.pan_y = (finite_or(self.camera.pan_y, 0.0) - (ay - cy)) * ratio + (ay - cy) + dy;
        self.camera.zoom_scale = new_zoom;
        self.camera.is_zoomed_100 = false;
        self.clamp_pan_with_fit(canvas_w, canvas_h, fit_scale_x, fit_scale_y);
    }

    /// Sets camera state directly bounded by `max_zoom` and letterbox fit scales, or resets to fit
    /// when `zoom_scale <= 1.001`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_camera_with_fit(
        &mut self,
        zoom_scale: f64,
        pan_x: f64,
        pan_y: f64,
        canvas_w: f64,
        canvas_h: f64,
        fit_scale_x: f64,
        fit_scale_y: f64,
        max_zoom: f64,
    ) {
        let cap = finite_or(max_zoom, 16.0).max(1.0);
        let zoom = finite_or(zoom_scale, 1.0);
        if zoom <= 1.001 {
            self.zoom_to_fit();
        } else {
            self.camera.zoom_scale = zoom.clamp(1.0, cap);
            self.camera.pan_x = finite_or(pan_x, 0.0);
            self.camera.pan_y = finite_or(pan_y, 0.0);
            self.camera.is_zoomed_100 = false;
            self.clamp_pan_with_fit(canvas_w, canvas_h, fit_scale_x, fit_scale_y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_pan_clamping_respects_fit_scale() {
        let mut ctrl = ViewportController::new();
        // Letterboxed vertically (fit_scale_x = 1.0, fit_scale_y = 0.5) at 1.5x zoom:
        // horizontal allows (1.5 - 1.0) * 1000 * 0.5 = 250px;
        // vertical allows (0.5 * 1.5 - 1.0) = -0.25 -> clamped to 0px.
        ctrl.set_camera_with_fit(1.5, 400.0, 200.0, 1000.0, 1000.0, 1.0, 0.5, 40.0);
        assert!((ctrl.camera.zoom_scale - 1.5).abs() < 1e-6);
        assert!((ctrl.camera.pan_x - 250.0).abs() < 1e-6);
        assert_eq!(ctrl.camera.pan_y, 0.0);
        assert!(!ctrl.camera.is_zoomed_100);
    }

    #[test]
    fn pinch_with_fit_supports_focal_anchor_and_high_zoom_cap() {
        let mut ctrl = ViewportController::new();
        let anchor = CanvasPoint { x: 750.0, y: 500.0 };
        ctrl.apply_pinch_with_fit(2.0, 0.0, 0.0, anchor, 1000.0, 1000.0, 1.0, 1.0, 40.0);
        assert!((ctrl.camera.zoom_scale - 2.0).abs() < 1e-6);
        // Anchor is +250 from center; ratio 2.0 pushes pan_x to -250.
        assert!((ctrl.camera.pan_x - -250.0).abs() < 1e-6);
        assert_eq!(ctrl.camera.pan_y, 0.0);

        ctrl.apply_pinch_with_fit(30.0, 0.0, 0.0, anchor, 1000.0, 1000.0, 1.0, 1.0, 40.0);
        assert!((ctrl.camera.zoom_scale - 40.0).abs() < 1e-6);

        // Zooming back below threshold resets cleanly to fit.
        ctrl.apply_pinch_with_fit(0.01, 20.0, -30.0, anchor, 1000.0, 1000.0, 1.0, 1.0, 40.0);
        assert_eq!(ctrl.camera.zoom_scale, 1.0);
        assert_eq!(ctrl.camera.pan_x, 0.0);
        assert_eq!(ctrl.camera.pan_y, 0.0);
    }

    #[test]
    fn non_finite_inputs_sanitize_cleanly() {
        let mut ctrl = ViewportController::new();
        ctrl.set_camera_with_fit(f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1000.0, 1000.0, f64::NAN, 1.0, f64::NAN);
        assert_eq!(ctrl.camera.zoom_scale, 1.0);
        assert_eq!(ctrl.camera.pan_x, 0.0);
        assert_eq!(ctrl.camera.pan_y, 0.0);

        ctrl.set_camera_with_fit(2.0, 50.0, -50.0, 1000.0, 1000.0, 1.0, 1.0, 40.0);
        ctrl.apply_pinch_with_fit(
            f64::NAN,
            f64::INFINITY,
            f64::NAN,
            CanvasPoint { x: f64::NAN, y: f64::INFINITY },
            1000.0,
            1000.0,
            f64::NAN,
            f64::INFINITY,
            f64::NAN,
        );
        assert!(ctrl.camera.zoom_scale.is_finite());
        assert!(ctrl.camera.pan_x.is_finite());
        assert!(ctrl.camera.pan_y.is_finite());
    }
}
