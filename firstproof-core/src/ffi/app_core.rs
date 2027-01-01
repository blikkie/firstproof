use std::sync::{Arc, Mutex};

use firstproof_app_core::{
    CanvasPoint, CatalogUndoOutcome, DarkroomSession, GridDiff, GridDirection, LibraryFilter,
    LibraryPhotoItem, LibraryScope, LibrarySession, SidebarCounts, SliderScrubResult,
    UndoEntry as DarkroomUndoEntry, ViewportCameraState, ViewportController,
};
use firstproof_engine::{AdjustmentId, CatalogSortOrder, EditSettings, SmartAlbumRecord};

#[uniffi::export]
pub fn get_builtin_smart_albums() -> Vec<SmartAlbumRecord> {
    firstproof_engine::catalog::builtin_smart_albums()
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct CatalogRatingUpdate {
    pub path: String,
    pub rating: i32,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct CatalogStatusUpdate {
    pub path: String,
    pub status: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct CatalogUndoOutcomeRecord {
    pub title: String,
    pub primary_path: String,
    pub rating_updates: Vec<CatalogRatingUpdate>,
    pub status_updates: Vec<CatalogStatusUpdate>,
}

impl From<CatalogUndoOutcome> for CatalogUndoOutcomeRecord {
    fn from(outcome: CatalogUndoOutcome) -> Self {
        Self {
            title: outcome.title,
            primary_path: outcome.primary_path,
            rating_updates: outcome
                .rating_updates
                .into_iter()
                .map(|(path, rating)| CatalogRatingUpdate { path, rating })
                .collect(),
            status_updates: outcome
                .status_updates
                .into_iter()
                .map(|(path, status)| CatalogStatusUpdate { path, status })
                .collect(),
        }
    }
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DarkroomHistorySnapshot {
    pub undo_stack: Vec<DarkroomUndoEntry>,
    pub redo_stack: Vec<DarkroomUndoEntry>,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SliderScrubOutcome {
    pub scrub: SliderScrubResult,
    pub edits: EditSettings,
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

    pub fn clamp_pan_with_fit(
        &self,
        canvas_w: f64,
        canvas_h: f64,
        fit_scale_x: f64,
        fit_scale_y: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.clamp_pan_with_fit(canvas_w, canvas_h, fit_scale_x, fit_scale_y);
        ctrl.camera
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_pinch_with_fit(
        &self,
        zoom_factor: f64,
        pan_dx: f64,
        pan_dy: f64,
        anchor: CanvasPoint,
        canvas_w: f64,
        canvas_h: f64,
        fit_scale_x: f64,
        fit_scale_y: f64,
        max_zoom: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.apply_pinch_with_fit(
            zoom_factor,
            pan_dx,
            pan_dy,
            anchor,
            canvas_w,
            canvas_h,
            fit_scale_x,
            fit_scale_y,
            max_zoom,
        );
        ctrl.camera
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_camera_with_fit(
        &self,
        zoom_scale: f64,
        pan_x: f64,
        pan_y: f64,
        canvas_w: f64,
        canvas_h: f64,
        fit_scale_x: f64,
        fit_scale_y: f64,
        max_zoom: f64,
    ) -> ViewportCameraState {
        let mut ctrl = self.inner.lock().unwrap();
        ctrl.set_camera_with_fit(
            zoom_scale,
            pan_x,
            pan_y,
            canvas_w,
            canvas_h,
            fit_scale_x,
            fit_scale_y,
            max_zoom,
        );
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

    pub fn begin_scrub(&self, id: AdjustmentId) {
        self.inner.lock().unwrap().begin_scrub(id);
    }

    pub fn update_scrub_norm(&self, id: AdjustmentId, norm: f64) -> SliderScrubOutcome {
        let mut session = self.inner.lock().unwrap();
        let scrub = session.update_scrub_norm(id, norm);
        let edits = session.edits.clone();
        SliderScrubOutcome { scrub, edits }
    }

    pub fn commit_scrub(&self) -> bool {
        !self.inner.lock().unwrap().commit_scrub().is_empty()
    }

    pub fn cancel_scrub(&self) -> EditSettings {
        let mut session = self.inner.lock().unwrap();
        session.cancel_scrub();
        session.edits.clone()
    }

    pub fn reset_slider(&self, id: AdjustmentId) -> Option<EditSettings> {
        let mut session = self.inner.lock().unwrap();
        let effects = session.reset_slider(id);
        (!effects.is_empty()).then(|| session.edits.clone())
    }

    pub fn slider_norm(&self, id: AdjustmentId) -> f64 {
        self.inner.lock().unwrap().slider_norm(id)
    }

    pub fn slider_readout(&self, id: AdjustmentId) -> String {
        self.inner.lock().unwrap().slider_readout(id)
    }

    pub fn commit_edits(&self, label: String, next: EditSettings) -> bool {
        !self
            .inner
            .lock()
            .unwrap()
            .commit_edits(label, next)
            .is_empty()
    }

    pub fn toggle_original(&self) -> bool {
        self.inner.lock().unwrap().toggle_original()
    }

    pub fn set_showing_original(&self, showing: bool) {
        self.inner.lock().unwrap().set_showing_original(showing);
    }

    pub fn is_showing_original(&self) -> bool {
        self.inner.lock().unwrap().is_showing_original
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

/// UniFFI handle wrapping `firstproof_app_core::LibrarySession` for native desktop shells.
#[derive(uniffi::Object)]
pub struct LibrarySessionHandle {
    inner: Mutex<LibrarySession>,
}

impl Default for LibrarySessionHandle {
    fn default() -> Self {
        Self {
            inner: Mutex::new(LibrarySession::new()),
        }
    }
}

#[uniffi::export]
impl LibrarySessionHandle {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn set_photos(&self, items: Vec<LibraryPhotoItem>) -> GridDiff {
        self.inner.lock().unwrap().set_photos(items)
    }

    pub fn set_scope(&self, scope: LibraryScope) -> GridDiff {
        self.inner.lock().unwrap().set_scope(scope)
    }

    pub fn set_filter(&self, filter: LibraryFilter) -> GridDiff {
        self.inner.lock().unwrap().set_filter(filter)
    }

    pub fn set_sort_order(&self, sort_order: CatalogSortOrder) -> GridDiff {
        self.inner.lock().unwrap().set_sort_order(sort_order)
    }

    pub fn visible_paths(&self) -> Vec<String> {
        self.inner.lock().unwrap().visible_paths().to_vec()
    }

    pub fn sidebar_counts(&self) -> SidebarCounts {
        self.inner.lock().unwrap().sidebar_counts().clone()
    }

    pub fn active_path(&self) -> Option<String> {
        self.inner.lock().unwrap().active_path().map(str::to_string)
    }

    pub fn selected_paths(&self) -> Vec<String> {
        self.inner.lock().unwrap().selected_paths()
    }

    pub fn is_bulk_selection_mode(&self) -> bool {
        self.inner.lock().unwrap().is_bulk_selection_mode()
    }

    pub fn select_single(&self, path: String) -> bool {
        self.inner.lock().unwrap().select_single(&path)
    }

    pub fn toggle_select(&self, path: String) -> bool {
        self.inner.lock().unwrap().toggle_select(&path)
    }

    pub fn select_range_to(&self, target_path: String) -> bool {
        self.inner.lock().unwrap().select_range_to(&target_path)
    }

    pub fn select_all(&self) {
        self.inner.lock().unwrap().select_all();
    }

    pub fn clear_selection(&self) {
        self.inner.lock().unwrap().clear_selection();
    }

    pub fn set_active_path(&self, path: String) -> bool {
        self.inner.lock().unwrap().set_active_path(&path)
    }

    pub fn move_selection(&self, dir: GridDirection, columns: u32, extend: bool) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .move_selection(dir, columns as usize, extend)
    }

    pub fn sync_selected_paths(&self, paths: Vec<String>) {
        self.inner.lock().unwrap().sync_selected_paths(&paths);
    }

    pub fn handle_spacebar_in_grid(&self) -> bool {
        self.inner.lock().unwrap().handle_spacebar_in_grid()
    }

    pub fn toggle_bulk_selection_for(&self, path: String) -> bool {
        self.inner.lock().unwrap().toggle_bulk_selection_for(&path)
    }

    pub fn exit_bulk_selection_mode(&self) {
        self.inner.lock().unwrap().exit_bulk_selection_mode();
    }

    pub fn is_in_rejects_filter(&self) -> bool {
        self.inner.lock().unwrap().is_in_rejects_filter()
    }

    pub fn selected_reject_paths(&self) -> Vec<String> {
        self.inner.lock().unwrap().selected_reject_paths()
    }

    pub fn can_trash_selected_rejects(&self) -> bool {
        self.inner.lock().unwrap().can_trash_selected_rejects()
    }

    pub fn remove_trashed_paths(&self, paths: Vec<String>) -> GridDiff {
        self.inner.lock().unwrap().remove_trashed_paths(&paths)
    }

    pub fn apply_batch_rating_to_paths(
        &self,
        paths: Vec<String>,
        rating: i32,
    ) -> Option<CatalogUndoOutcomeRecord> {
        self.inner
            .lock()
            .unwrap()
            .apply_batch_rating_to_paths(&paths, rating)
            .map(Into::into)
    }

    pub fn apply_batch_status_to_paths(
        &self,
        paths: Vec<String>,
        status: String,
    ) -> Option<CatalogUndoOutcomeRecord> {
        self.inner
            .lock()
            .unwrap()
            .apply_batch_status_to_paths(&paths, &status)
            .map(Into::into)
    }

    pub fn can_undo_catalog(&self) -> bool {
        self.inner.lock().unwrap().can_undo_catalog()
    }

    pub fn can_redo_catalog(&self) -> bool {
        self.inner.lock().unwrap().can_redo_catalog()
    }

    pub fn catalog_undo_title(&self) -> Option<String> {
        self.inner.lock().unwrap().catalog_undo_title()
    }

    pub fn catalog_redo_title(&self) -> Option<String> {
        self.inner.lock().unwrap().catalog_redo_title()
    }

    pub fn catalog_undo_labels(&self) -> Vec<String> {
        self.inner.lock().unwrap().catalog_undo_labels()
    }

    pub fn catalog_redo_labels(&self) -> Vec<String> {
        self.inner.lock().unwrap().catalog_redo_labels()
    }

    pub fn undo_catalog(&self) -> Option<CatalogUndoOutcomeRecord> {
        self.inner.lock().unwrap().undo_catalog().map(Into::into)
    }

    pub fn redo_catalog(&self) -> Option<CatalogUndoOutcomeRecord> {
        self.inner.lock().unwrap().redo_catalog().map(Into::into)
    }

    pub fn clear_catalog_undo(&self) {
        self.inner.lock().unwrap().clear_catalog_undo();
    }
}
