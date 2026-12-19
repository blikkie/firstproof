use crate::platform::AppEffect;
use firstproof_engine::{
    slider_spec, AdjustmentId, EditDelta, EditSettings, LensCorrectionCoefficients,
    ShaderUniformsRaw, UniformPackContext,
};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SliderScrubResult {
    pub id: AdjustmentId,
    pub value: f64,
    pub norm: f64,
    pub formatted: String,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UndoEntry {
    pub label: String,
    pub before: EditSettings,
    pub after: EditSettings,
}

/// Platform-agnostic darkroom develop session managing canonical `EditSettings`,
/// `[0.0, 1.0]` normalized scrub coalescing, undo/redo history, and `\` original toggle.
#[derive(Clone, Debug)]
pub struct DarkroomSession {
    pub active_photo_id: Option<String>,
    pub edits: EditSettings,
    pub as_shot_temperature: f32,
    pub as_shot_tint: f32,
    pub is_showing_original: bool,
    pub xmp_dirty: bool,
    pub thumbnail_dirty: bool,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    active_scrub: Option<(AdjustmentId, EditSettings)>,
    clipboard_recipe: Option<EditSettings>,
    max_history: usize,
}

impl Default for DarkroomSession {
    fn default() -> Self {
        Self::new()
    }
}

impl DarkroomSession {
    pub fn new() -> Self {
        Self {
            active_photo_id: None,
            edits: EditSettings::default(),
            as_shot_temperature: 5500.0,
            as_shot_tint: 0.0,
            is_showing_original: false,
            xmp_dirty: false,
            thumbnail_dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            active_scrub: None,
            clipboard_recipe: None,
            max_history: 100,
        }
    }

    pub fn load_photo(
        &mut self,
        photo_id: String,
        edits: EditSettings,
        as_shot_temperature: f32,
        as_shot_tint: f32,
    ) {
        self.active_photo_id = Some(photo_id);
        self.edits = edits;
        self.as_shot_temperature = as_shot_temperature;
        self.as_shot_tint = as_shot_tint;
        self.is_showing_original = false;
        self.xmp_dirty = false;
        self.thumbnail_dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.active_scrub = None;
    }

    pub fn slider_value(&self, id: AdjustmentId) -> f64 {
        self.edits.get_scalar(id)
    }

    pub fn slider_norm(&self, id: AdjustmentId) -> f64 {
        self.edits.get_scalar_norm(id)
    }

    pub fn slider_readout(&self, id: AdjustmentId) -> String {
        slider_spec(id).format_value(self.edits.get_scalar(id))
    }

    pub fn begin_scrub(&mut self, id: AdjustmentId) {
        if let Some((active_id, _)) = &self.active_scrub {
            if *active_id != id {
                let _ = self.commit_scrub();
            }
        }
        if self.active_scrub.is_none() {
            self.active_scrub = Some((id, self.edits.clone()));
        }
    }

    pub fn update_scrub_norm(&mut self, id: AdjustmentId, norm: f64) -> SliderScrubResult {
        if let Some((active_id, _)) = &self.active_scrub {
            if *active_id != id {
                let _ = self.commit_scrub();
            }
        }
        if self.active_scrub.is_none() {
            self.active_scrub = Some((id, self.edits.clone()));
        }
        let value = self.edits.set_scalar_norm(id, norm);
        let spec = slider_spec(id);
        SliderScrubResult {
            id,
            value,
            norm: spec.value_to_normalized(value),
            formatted: spec.format_value(value),
        }
    }

    pub fn commit_scrub(&mut self) -> Vec<AppEffect> {
        let Some((id, before)) = self.active_scrub.take() else {
            return Vec::new();
        };
        if self.edits == before {
            return Vec::new();
        }
        self.record_history(format!("Adjust {}", slider_spec(id).name), before, self.edits.clone())
    }

    pub fn cancel_scrub(&mut self) {
        if let Some((_, before)) = self.active_scrub.take() {
            self.edits = before;
        }
    }

    pub fn is_scrubbing(&self) -> bool {
        self.active_scrub.is_some()
    }

    pub fn set_scalar_clamped(&mut self, id: AdjustmentId, val: f64) -> Vec<AppEffect> {
        let before = self.edits.clone();
        self.edits.set_scalar(id, val);
        if self.edits == before {
            return Vec::new();
        }
        self.record_history(format!("Set {}", slider_spec(id).name), before, self.edits.clone())
    }

    pub fn reset_slider(&mut self, id: AdjustmentId) -> Vec<AppEffect> {
        self.active_scrub = None;
        let target = match id {
            AdjustmentId::Temperature => self.as_shot_temperature as f64,
            AdjustmentId::Tint => self.as_shot_tint as f64,
            _ => slider_spec(id).default,
        };
        let before = self.edits.clone();
        self.edits.set_scalar(id, target);
        if self.edits == before {
            return Vec::new();
        }
        self.record_history(format!("Reset {}", slider_spec(id).name), before, self.edits.clone())
    }

    pub fn apply_delta(&mut self, label: impl Into<String>, delta: &EditDelta) -> Vec<AppEffect> {
        let before = self.edits.clone();
        delta.apply_to(&mut self.edits);
        if self.edits == before {
            return Vec::new();
        }
        self.record_history(label.into(), before, self.edits.clone())
    }

    pub fn commit_edits(&mut self, label: impl Into<String>, next: EditSettings) -> Vec<AppEffect> {
        let mut effects = self.commit_scrub();
        if self.edits == next {
            return effects;
        }
        let before = std::mem::replace(&mut self.edits, next);
        effects.extend(self.record_history(label.into(), before, self.edits.clone()));
        effects
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Returns applied history labels ordered oldest -> newest.
    pub fn undo_labels(&self) -> Vec<String> {
        self.undo_stack.iter().map(|e| e.label.clone()).collect()
    }

    /// Returns undone history labels ordered next-to-redo -> furthest-redo.
    pub fn redo_labels(&self) -> Vec<String> {
        self.redo_stack
            .iter()
            .rev()
            .map(|e| e.label.clone())
            .collect()
    }

    /// Jumps directly to `target_undo_len` (`0` = Original As-Shot), preserving redo steps cleanly.
    pub fn jump_to_history_index(&mut self, target_undo_len: usize) -> Option<Vec<AppEffect>> {
        self.active_scrub = None;
        let max_len = self.undo_stack.len() + self.redo_stack.len();
        let target = target_undo_len.min(max_len);
        if target == self.undo_stack.len() {
            return None;
        }
        while self.undo_stack.len() > target {
            let entry = self.undo_stack.pop()?;
            self.edits = entry.before.clone();
            self.redo_stack.push(entry);
        }
        while self.undo_stack.len() < target {
            let entry = self.redo_stack.pop()?;
            self.edits = entry.after.clone();
            self.undo_stack.push(entry);
        }
        Some(self.mark_dirty_effects())
    }

    pub fn undo(&mut self) -> Option<Vec<AppEffect>> {
        self.active_scrub = None;
        let entry = self.undo_stack.pop()?;
        self.edits = entry.before.clone();
        self.redo_stack.push(entry);
        Some(self.mark_dirty_effects())
    }

    pub fn redo(&mut self) -> Option<Vec<AppEffect>> {
        self.active_scrub = None;
        let entry = self.redo_stack.pop()?;
        self.edits = entry.after.clone();
        self.undo_stack.push(entry);
        Some(self.mark_dirty_effects())
    }

    pub fn toggle_original(&mut self) -> bool {
        self.is_showing_original = !self.is_showing_original;
        self.is_showing_original
    }

    pub fn set_showing_original(&mut self, showing: bool) {
        self.is_showing_original = showing;
    }

    pub fn copy_recipe(&mut self) {
        self.clipboard_recipe = Some(self.edits.clone());
    }

    pub fn has_copied_recipe(&self) -> bool {
        self.clipboard_recipe.is_some()
    }

    pub fn paste_recipe(&mut self, include_geometry: bool) -> Option<Vec<AppEffect>> {
        let recipe = self.clipboard_recipe.clone()?;
        let before = self.edits.clone();
        let mut next = recipe;
        if !include_geometry {
            next.crop_left = before.crop_left;
            next.crop_top = before.crop_top;
            next.crop_right = before.crop_right;
            next.crop_bottom = before.crop_bottom;
            next.crop_angle = before.crop_angle;
            next.perspective_vertical = before.perspective_vertical;
            next.perspective_horizontal = before.perspective_horizontal;
            next.crop_constrain = before.crop_constrain;
            next.rotation = before.rotation;
            next.flip_horizontal = before.flip_horizontal;
            next.flip_vertical = before.flip_vertical;
        }
        if next == before {
            return Some(Vec::new());
        }
        self.edits = next;
        Some(self.record_history("Paste Edits".to_string(), before, self.edits.clone()))
    }

    pub fn mark_xmp_saved(&mut self) {
        self.xmp_dirty = false;
    }

    pub fn mark_thumbnail_captured(&mut self) {
        self.thumbnail_dirty = false;
    }

    pub fn has_modifications(&self) -> bool {
        let mut baseline = EditSettings::default();
        baseline.temperature = self.as_shot_temperature;
        baseline.tint = self.as_shot_tint;
        self.edits != baseline
    }

    pub fn pack_uniforms(
        &self,
        image_aspect: f32,
        is_linear_raw: bool,
        is_crop_tool_active: bool,
        is_intermediate: bool,
        lens_coefficients: Option<&LensCorrectionCoefficients>,
        lut_size: f32,
    ) -> ShaderUniformsRaw {
        let mut ctx = UniformPackContext::with_edits(&self.edits, image_aspect);
        ctx.is_linear_raw = is_linear_raw;
        ctx.is_original = self.is_showing_original;
        ctx.is_crop_tool_active = is_crop_tool_active;
        ctx.is_intermediate = is_intermediate;
        ctx.lens_coefficients = lens_coefficients;
        ctx.lut_size = lut_size;
        ctx.as_shot_temperature = self.as_shot_temperature;
        ctx.as_shot_tint = self.as_shot_tint;
        ShaderUniformsRaw::pack(&ctx)
    }

    fn record_history(
        &mut self,
        label: String,
        before: EditSettings,
        after: EditSettings,
    ) -> Vec<AppEffect> {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(UndoEntry {
            label,
            before,
            after,
        });
        self.redo_stack.clear();
        self.mark_dirty_effects()
    }

    fn mark_dirty_effects(&mut self) -> Vec<AppEffect> {
        self.xmp_dirty = true;
        self.thumbnail_dirty = true;
        match &self.active_photo_id {
            Some(id) => vec![
                AppEffect::InvalidateThumbnail {
                    photo_id: id.clone(),
                },
                AppEffect::ScheduleXmpSave {
                    photo_id: id.clone(),
                },
            ],
            None => Vec::new(),
        }
    }
}
