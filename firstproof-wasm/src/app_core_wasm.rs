use firstproof_app_core::{
    AlbumPositionEntry, AppEffect, DarkroomSession, GridDirection, LibraryFilter, LibraryPhotoItem,
    LibraryScope, LibrarySession,
};
use firstproof_engine::catalog::CatalogSortOrder;
use firstproof_engine::{all_slider_specs, slider_spec, AdjustmentId, EditSettings, SliderSpec};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlbumReorderResult {
    pub ordered_positions: Vec<AlbumPositionEntry>,
    pub effect: AppEffect,
}

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(value).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn from_js<T: for<'de> Deserialize<'de>>(value: JsValue, context: &str) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value)
        .map_err(|e| JsValue::from_str(&format!("Invalid {}: {}", context, e)))
}

fn resolve_adjustment_id(key: &str) -> Result<AdjustmentId, JsValue> {
    AdjustmentId::from_key(key)
        .ok_or_else(|| JsValue::from_str(&format!("Unknown adjustment key: {}", key)))
}

pub(crate) fn slider_spec_by_key(key: &str) -> Option<SliderSpec> {
    AdjustmentId::from_key(key).map(slider_spec)
}

pub(crate) fn norm_to_value_by_key(key: &str, norm: f64) -> Option<f64> {
    slider_spec_by_key(key).map(|spec| spec.normalized_to_value(norm))
}

pub(crate) fn value_to_norm_by_key(key: &str, value: f64) -> Option<f64> {
    slider_spec_by_key(key).map(|spec| spec.value_to_normalized(value))
}

pub(crate) fn default_norm_by_key(key: &str) -> Option<f64> {
    slider_spec_by_key(key).map(|spec| spec.default_norm())
}

pub(crate) fn format_value_by_key(key: &str, value: f64) -> Option<String> {
    slider_spec_by_key(key).map(|spec| spec.format_value(value))
}

pub(crate) fn parse_grid_direction(direction: &str) -> Option<GridDirection> {
    match direction.trim().to_ascii_lowercase().as_str() {
        "left" => Some(GridDirection::Left),
        "right" => Some(GridDirection::Right),
        "up" => Some(GridDirection::Up),
        "down" => Some(GridDirection::Down),
        _ => None,
    }
}

#[wasm_bindgen]
pub fn get_all_slider_specs() -> JsValue {
    serde_wasm_bindgen::to_value(&all_slider_specs()).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn get_slider_spec(key: &str) -> JsValue {
    serde_wasm_bindgen::to_value(&slider_spec_by_key(key)).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn slider_norm_to_value(key: &str, norm: f64) -> f64 {
    norm_to_value_by_key(key, norm).unwrap_or(0.0)
}

#[wasm_bindgen]
pub fn slider_value_to_norm(key: &str, value: f64) -> f64 {
    value_to_norm_by_key(key, value).unwrap_or(0.0)
}

#[wasm_bindgen]
pub fn slider_default_norm(key: &str) -> f64 {
    default_norm_by_key(key).unwrap_or(0.0)
}

#[wasm_bindgen]
pub fn slider_format_value(key: &str, value: f64) -> String {
    format_value_by_key(key, value).unwrap_or_default()
}

#[wasm_bindgen]
pub struct WasmLibrarySession {
    inner: LibrarySession,
}

impl Default for WasmLibrarySession {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WasmLibrarySession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: LibrarySession::new(),
        }
    }

    pub fn set_photos(&mut self, items: JsValue) -> Result<JsValue, JsValue> {
        let parsed: Vec<LibraryPhotoItem> = from_js(items, "LibraryPhotoItem[]")?;
        let diff = self.inner.set_photos(parsed);
        to_js(&diff)
    }

    pub fn set_scope(&mut self, scope: JsValue) -> Result<JsValue, JsValue> {
        let parsed: LibraryScope = from_js(scope, "LibraryScope")?;
        let diff = self.inner.set_scope(parsed);
        to_js(&diff)
    }

    pub fn set_filter(&mut self, filter: JsValue) -> Result<JsValue, JsValue> {
        let parsed: LibraryFilter = from_js(filter, "LibraryFilter")?;
        let diff = self.inner.set_filter(parsed);
        to_js(&diff)
    }

    pub fn set_sort_order(&mut self, sort_order: JsValue) -> Result<JsValue, JsValue> {
        let parsed: CatalogSortOrder = from_js(sort_order, "CatalogSortOrder")?;
        let diff = self.inner.set_sort_order(parsed);
        to_js(&diff)
    }

    pub fn visible_paths(&self) -> JsValue {
        serde_wasm_bindgen::to_value(self.inner.visible_paths()).unwrap_or(JsValue::NULL)
    }

    pub fn visible_items(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.visible_items()).unwrap_or(JsValue::NULL)
    }

    pub fn sidebar_counts(&self) -> JsValue {
        serde_wasm_bindgen::to_value(self.inner.sidebar_counts()).unwrap_or(JsValue::NULL)
    }

    pub fn active_path(&self) -> Option<String> {
        self.inner.active_path().map(str::to_string)
    }

    pub fn selected_paths(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.selected_paths()).unwrap_or(JsValue::NULL)
    }

    pub fn select_single(&mut self, path: &str) -> bool {
        self.inner.select_single(path)
    }

    pub fn toggle_select(&mut self, path: &str) -> bool {
        self.inner.toggle_select(path)
    }

    pub fn select_range_to(&mut self, target_path: &str) -> bool {
        self.inner.select_range_to(target_path)
    }

    pub fn select_all(&mut self) {
        self.inner.select_all();
    }

    pub fn clear_selection(&mut self) {
        self.inner.clear_selection();
    }

    pub fn move_selection(
        &mut self,
        direction: &str,
        columns: usize,
        extend: bool,
    ) -> Result<Option<String>, JsValue> {
        let dir = parse_grid_direction(direction)
            .ok_or_else(|| JsValue::from_str(&format!("Unknown grid direction: {}", direction)))?;
        Ok(self.inner.move_selection(dir, columns, extend))
    }

    pub fn apply_batch_rating(&mut self, rating: i32) -> JsValue {
        let outcome = self.inner.apply_batch_rating(rating);
        serde_wasm_bindgen::to_value(&outcome).unwrap_or(JsValue::NULL)
    }

    pub fn apply_batch_status(&mut self, status: &str) -> JsValue {
        let outcome = self.inner.apply_batch_status(status);
        serde_wasm_bindgen::to_value(&outcome).unwrap_or(JsValue::NULL)
    }

    pub fn lookahead_prefetch_paths(&self, radius: usize) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.lookahead_prefetch_paths(radius))
            .unwrap_or(JsValue::NULL)
    }

    pub fn reorder_manual_album_selection(
        &mut self,
        album_name: &str,
        moving_paths: JsValue,
        insertion_index: usize,
    ) -> Result<JsValue, JsValue> {
        let paths: Vec<String> = from_js(moving_paths, "string[]")?;
        let (ordered_positions, effect) =
            self.inner
                .reorder_manual_album_selection(album_name, &paths, insertion_index);
        to_js(&AlbumReorderResult {
            ordered_positions,
            effect,
        })
    }
}

#[wasm_bindgen]
pub struct WasmDarkroomSession {
    inner: DarkroomSession,
}

impl Default for WasmDarkroomSession {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WasmDarkroomSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: DarkroomSession::new(),
        }
    }

    pub fn load_photo(
        &mut self,
        photo_id: &str,
        edits: JsValue,
        as_shot_temperature: f32,
        as_shot_tint: f32,
    ) -> Result<(), JsValue> {
        let parsed: EditSettings = from_js(edits, "EditSettings")?;
        self.inner.load_photo(
            photo_id.to_string(),
            parsed,
            as_shot_temperature,
            as_shot_tint,
        );
        Ok(())
    }

    pub fn begin_scrub(&mut self, key: &str) -> bool {
        let Some(id) = AdjustmentId::from_key(key) else {
            return false;
        };
        self.inner.begin_scrub(id);
        true
    }

    pub fn update_scrub_norm(&mut self, key: &str, norm: f64) -> Result<JsValue, JsValue> {
        let id = resolve_adjustment_id(key)?;
        let res = self.inner.update_scrub_norm(id, norm);
        to_js(&res)
    }

    pub fn commit_scrub(&mut self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.commit_scrub()).unwrap_or(JsValue::NULL)
    }

    pub fn cancel_scrub(&mut self) {
        self.inner.cancel_scrub();
    }

    pub fn set_scalar_clamped(&mut self, key: &str, value: f64) -> Result<JsValue, JsValue> {
        let id = resolve_adjustment_id(key)?;
        to_js(&self.inner.set_scalar_clamped(id, value))
    }

    pub fn reset_slider(&mut self, key: &str) -> Result<JsValue, JsValue> {
        let id = resolve_adjustment_id(key)?;
        to_js(&self.inner.reset_slider(id))
    }

    pub fn undo(&mut self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.undo()).unwrap_or(JsValue::NULL)
    }

    pub fn redo(&mut self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.redo()).unwrap_or(JsValue::NULL)
    }

    pub fn can_undo(&self) -> bool {
        self.inner.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.inner.can_redo()
    }

    pub fn toggle_original(&mut self) -> bool {
        self.inner.toggle_original()
    }

    pub fn is_showing_original(&self) -> bool {
        self.inner.is_showing_original
    }

    pub fn edits(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.edits).unwrap_or(JsValue::NULL)
    }

    pub fn slider_norm(&self, key: &str) -> f64 {
        AdjustmentId::from_key(key)
            .map(|id| self.inner.slider_norm(id))
            .unwrap_or(0.0)
    }

    pub fn slider_value(&self, key: &str) -> f64 {
        AdjustmentId::from_key(key)
            .map(|id| self.inner.slider_value(id))
            .unwrap_or(0.0)
    }

    pub fn slider_readout(&self, key: &str) -> String {
        AdjustmentId::from_key(key)
            .map(|id| self.inner.slider_readout(id))
            .unwrap_or_default()
    }

    pub fn copy_recipe(&mut self) {
        self.inner.copy_recipe();
    }

    pub fn has_copied_recipe(&self) -> bool {
        self.inner.has_copied_recipe()
    }

    pub fn paste_recipe(&mut self, include_geometry: bool) -> JsValue {
        serde_wasm_bindgen::to_value(&self.inner.paste_recipe(include_geometry))
            .unwrap_or(JsValue::NULL)
    }

    pub fn has_modifications(&self) -> bool {
        self.inner.has_modifications()
    }
}
