use std::sync::{Arc, Mutex};

use firstproof_app_core::{
    CanvasPoint, DarkroomSession, UndoEntry as DarkroomUndoEntry, ViewportCameraState,
    ViewportController,
};
use firstproof_engine::EditSettings;

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DarkroomHistorySnapshot {
    pub undo_stack: Vec<DarkroomUndoEntry>,
    pub redo_stack: Vec<DarkroomUndoEntry>,
}

/// UniFFI handle wrapping `firstproof_app_core::ViewportController` for native desktop shells.
#[derive(uniffi::Object)]
pub struct ViewportControllerHandle {
    inner: Mutex<ViewportController>,
}

impl Default for ViewportControllerHandle {
    fn default() -> Self {
        Self {
            inner: Mutex::new(ViewportController::new()),
        }
    }
}

#[uniffi::export]
impl ViewportControllerHandle {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn camera(&self) -> ViewportCameraState {
        self.inner.lock().unwrap().camera
    }

    pub fn zoom_to_fit(&self) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.zoom_to_fit();
        ctrl.camera
    }

    pub fn zoom_to_100(
        &self,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
        backing_scale: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.zoom_to_100(canvas_w, canvas_h, img_w, img_h, rotation_deg, backing_scale);
        ctrl.camera
    }

    #[allow(clippy::too_many_arguments)]
    pub fn zoom_to_double_click_at_point(
        &self,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        img_w: f64,
        img_h: f64,
        rotation_deg: i32,
        backing_scale: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.zoom_to_double_click_at_point(
            anchor,
            canvas_w,
            canvas_h,
            img_w,
            img_h,
            rotation_deg,
            backing_scale,
        );
        ctrl.camera
    }

    pub fn zoom_at_point(
        &self,
        factor: f64,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.zoom_at_point(factor, anchor, canvas_w, canvas_h);
        ctrl.camera
    }

    pub fn pan_by(&self, dx: f64, dy: f64, canvas_w: f64, canvas_h: f64) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.pan_by(dx, dy, canvas_w, canvas_h);
        ctrl.camera
    }

    pub fn clamp_pan(&self, canvas_w: f64, canvas_h: f64) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.clamp_pan(canvas_w, canvas_h);
        ctrl.camera
    }

    pub fn set_camera(
        &self,
        zoom_scale: f64,
        pan_x: f64,
        pan_y: f64,
        canvas_w: f64,
        canvas_h: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        if zoom_scale <= 1.001 {
            ctrl.zoom_to_fit();
        } else {
            ctrl.camera.zoom_scale = zoom_scale.clamp(1.0, 16.0);
            ctrl.camera.pan_x = pan_x;
            ctrl.camera.pan_y = pan_y;
            ctrl.camera.is_zoomed_100 = false;
            ctrl.clamp_pan(canvas_w, canvas_h);
        }
        ctrl.camera
    }
}

/// UniFFI handle wrapping `firstproof_app_core::DarkroomSession` for native desktop shells.
#[derive(uniffi::Object)]
pub struct DarkroomSessionHandle {
    inner: Mutex<DarkroomSession>,
}

impl Default for DarkroomSessionHandle {
    fn default() -> Self {
        Self {
            inner: Mutex::new(DarkroomSession::new()),
        }
    }
}

#[uniffi::export]
impl DarkroomSessionHandle {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn load_photo(
        &self,
        photo_id: String,
        edits: EditSettings,
        as_shot_temperature: f32,
        as_shot_tint: f32,
    ) {
        self.inner
            .lock()
            .unwrap()
            .load_photo(photo_id, edits, as_shot_temperature, as_shot_tint);
    }

    pub fn edits(&self) -> EditSettings {
        self.inner.lock().unwrap().edits.clone()
    }

    pub fn set_edits(&self, edits: EditSettings) {
        self.inner.lock().unwrap().edits = edits;
    }

    pub fn record_discrete_edit(
        &self,
        label: String,
        before: EditSettings,
        after: EditSettings,
    ) -> bool {
        !self
            .inner
            .lock()
            .unwrap()
            .record_discrete_edit(label, before, after)
            .is_empty()
    }

    pub fn can_undo(&self) -> bool {
        self.inner.lock().unwrap().can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.inner.lock().unwrap().can_redo()
    }

    pub fn undo_title(&self) -> Option<String> {
        self.inner.lock().unwrap().undo_title()
    }

    pub fn redo_title(&self) -> Option<String> {
        self.inner.lock().unwrap().redo_title()
    }

    pub fn undo_labels(&self) -> Vec<String> {
        self.inner.lock().unwrap().undo_labels()
    }

    pub fn redo_labels(&self) -> Vec<String> {
        self.inner.lock().unwrap().redo_labels()
    }

    pub fn undo(&self) -> Option<EditSettings> {
        let mut session = self.inner.lock().unwrap();
        session.undo().map(|_| session.edits.clone())
    }

    pub fn redo(&self) -> Option<EditSettings> {
        let mut session = self.inner.lock().unwrap();
        session.redo().map(|_| session.edits.clone())
    }

    pub fn jump_to_history_index(&self, target_undo_len: u32) -> Option<EditSettings> {
        let mut session = self.inner.lock().unwrap();
        session
            .jump_to_history_index(target_undo_len as usize)
            .map(|_| session.edits.clone())
    }

    pub fn copy_recipe(&self) {
        self.inner.lock().unwrap().copy_recipe();
    }

    pub fn has_copied_recipe(&self) -> bool {
        self.inner.lock().unwrap().has_copied_recipe()
    }

    pub fn paste_recipe(&self, include_geometry: bool) -> Option<EditSettings> {
        let mut session = self.inner.lock().unwrap();
        session
            .paste_recipe(include_geometry)
            .and_then(|effects| (!effects.is_empty()).then(|| session.edits.clone()))
    }

    pub fn snapshot_history(&self) -> DarkroomHistorySnapshot {
        let (undo_stack, redo_stack) = self.inner.lock().unwrap().snapshot_history();
        DarkroomHistorySnapshot {
            undo_stack,
            redo_stack,
        }
    }

    pub fn restore_history(&self, snapshot: DarkroomHistorySnapshot) {
        self.inner
            .lock()
            .unwrap()
            .restore_history(snapshot.undo_stack, snapshot.redo_stack);
    }
}
