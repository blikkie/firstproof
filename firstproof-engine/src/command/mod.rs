//! Canonical Command Schema & Dispatcher for First Proof
//!
//! Provides a strongly typed, cross-platform command bus for darkroom automation,
//! headless studio scripting, web playground orchestration, and MCP bridge tools.
//!
//! Conforms to First Proof anti-slop principles:
//! "Pure capture. Honest color. Zero digital plastic."

mod parse;

pub use parse::{
    parse_emulsion_archetype_i64, parse_emulsion_archetype_str, parse_emulsion_format_i64,
    parse_emulsion_format_str, parse_print_media_i64, parse_print_media_str,
    parse_workspace_category_str,
};

use crate::curve::ToneCurvesRecord;
use crate::modes::{
    EmulsionArchetype, EmulsionFormat, EmulsionGrainMode, EnlargerFilterMode, PrintMediaMode,
    RemjetBackingMode,
};
use crate::schema::{slider_spec, AdjustmentId, WorkspaceCategory};
use crate::settings::EditSettings;
use serde::{Deserialize, Serialize};

/// Non-destructive delta adjustments applied to an [`EditSettings`] state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct EditDelta {
    pub exposure: Option<f32>,
    pub contrast: Option<f32>,
    pub highlights: Option<f32>,
    pub shadows: Option<f32>,
    pub whites: Option<f32>,
    pub blacks: Option<f32>,
    pub vibrance: Option<f32>,
    pub saturation: Option<f32>,
    #[serde(alias = "deepBlue")]
    pub deep_blue: Option<f32>,
    pub foliage: Option<f32>,
    pub temperature: Option<f32>,
    pub tint: Option<f32>,
    pub rotation: Option<i32>,
    pub crop: Option<[f32; 4]>,
    #[serde(alias = "cropLeft")]
    pub crop_left: Option<f32>,
    #[serde(alias = "cropTop")]
    pub crop_top: Option<f32>,
    #[serde(alias = "cropRight")]
    pub crop_right: Option<f32>,
    #[serde(alias = "cropBottom")]
    pub crop_bottom: Option<f32>,
    #[serde(alias = "straightenAngle", alias = "cropAngle")]
    pub crop_angle: Option<f32>,
    #[serde(alias = "perspectiveVertical")]
    pub perspective_vertical: Option<f32>,
    #[serde(alias = "perspectiveHorizontal")]
    pub perspective_horizontal: Option<f32>,
    #[serde(alias = "cropConstrain")]
    pub crop_constrain: Option<bool>,
    #[serde(alias = "flipHorizontal")]
    pub flip_horizontal: Option<bool>,
    #[serde(alias = "flipVertical")]
    pub flip_vertical: Option<bool>,
    #[serde(alias = "lutName")]
    pub lut_name: Option<Option<String>>,
    #[serde(alias = "lutIntensity")]
    pub lut_intensity: Option<f32>,
    #[serde(alias = "sharpeningAmount")]
    pub sharpening_amount: Option<f32>,
    #[serde(alias = "sharpeningRadius")]
    pub sharpening_radius: Option<f32>,
    #[serde(alias = "sharpeningMasking")]
    pub sharpening_masking: Option<f32>,
    #[serde(alias = "noiseReduction")]
    pub noise_reduction: Option<f32>,
    #[serde(alias = "emulsionGrainMode")]
    pub emulsion_grain_mode: Option<EmulsionGrainMode>,
    #[serde(alias = "grainScale")]
    pub grain_scale: Option<f32>,
    #[serde(alias = "grainSize")]
    pub grain_size: Option<f32>,
    #[serde(alias = "grainAmount")]
    pub grain_amount: Option<f32>,
    #[serde(alias = "emulsionArchetype")]
    pub emulsion_archetype: Option<EmulsionArchetype>,
    #[serde(alias = "emulsionFormat")]
    pub emulsion_format: Option<EmulsionFormat>,
    #[serde(alias = "emulsionExposure")]
    pub emulsion_exposure: Option<f32>,
    #[serde(alias = "remjetBacking")]
    pub remjet_backing: Option<RemjetBackingMode>,
    pub curves: Option<ToneCurvesRecord>,
    #[serde(alias = "splitToningShadowHue")]
    pub split_toning_shadow_hue: Option<f32>,
    #[serde(alias = "splitToningShadowSat")]
    pub split_toning_shadow_sat: Option<f32>,
    #[serde(alias = "splitToningHighlightHue")]
    pub split_toning_highlight_hue: Option<f32>,
    #[serde(alias = "splitToningHighlightSat")]
    pub split_toning_highlight_sat: Option<f32>,
    #[serde(alias = "splitToningBalance")]
    pub split_toning_balance: Option<f32>,
    #[serde(alias = "printMedia")]
    pub print_media: Option<PrintMediaMode>,
    #[serde(alias = "enlargerFilter")]
    pub enlarger_filter: Option<EnlargerFilterMode>,
    #[serde(alias = "printPaperGrade", alias = "paper_grade", alias = "paperGrade")]
    pub print_paper_grade: Option<f32>,
    #[serde(alias = "printBaseWarmth", alias = "base_warmth", alias = "baseWarmth")]
    pub print_base_warmth: Option<f32>,
    #[serde(alias = "printProcessDepth", alias = "process_depth", alias = "processDepth")]
    pub print_process_depth: Option<f32>,
    #[serde(alias = "defringeAmount")]
    pub defringe_amount: Option<f32>,
    #[serde(alias = "lensCorrectionEnabled")]
    pub lens_correction_enabled: Option<bool>,
    #[serde(alias = "tcaCorrectionEnabled")]
    pub tca_correction_enabled: Option<bool>,
    #[serde(alias = "vignettingCorrectionEnabled")]
    pub vignetting_correction_enabled: Option<bool>,
}

impl EditDelta {
    /// Applies all defined adjustments in this delta onto an existing [`EditSettings`] record.
    pub fn apply_to(&self, settings: &mut EditSettings) {
        if let Some(v) = self.exposure { settings.exposure = v; }
        if let Some(v) = self.contrast { settings.contrast = v; }
        if let Some(v) = self.highlights { settings.highlights = v; }
        if let Some(v) = self.shadows { settings.shadows = v; }
        if let Some(v) = self.whites { settings.whites = v; }
        if let Some(v) = self.blacks { settings.blacks = v; }
        if let Some(v) = self.vibrance { settings.vibrance = v; }
        if let Some(v) = self.saturation { settings.saturation = v; }
        if let Some(v) = self.deep_blue { settings.deep_blue = v; }
        if let Some(v) = self.foliage { settings.foliage = v; }
        if let Some(v) = self.temperature { settings.temperature = v; }
        if let Some(v) = self.tint { settings.tint = v; }
        if let Some(v) = self.rotation { settings.rotation = v; }
        if let Some(c) = self.crop {
            settings.crop_left = c[0];
            settings.crop_top = c[1];
            settings.crop_right = c[2];
            settings.crop_bottom = c[3];
        }
        if let Some(v) = self.crop_left { settings.crop_left = v; }
        if let Some(v) = self.crop_top { settings.crop_top = v; }
        if let Some(v) = self.crop_right { settings.crop_right = v; }
        if let Some(v) = self.crop_bottom { settings.crop_bottom = v; }
        if let Some(v) = self.crop_angle { settings.crop_angle = v; }
        if let Some(v) = self.perspective_vertical { settings.perspective_vertical = v; }
        if let Some(v) = self.perspective_horizontal { settings.perspective_horizontal = v; }
        if let Some(v) = self.crop_constrain { settings.crop_constrain = v; }
        if let Some(v) = self.flip_horizontal { settings.flip_horizontal = v; }
        if let Some(v) = self.flip_vertical { settings.flip_vertical = v; }
        if let Some(ref v) = self.lut_name { settings.lut_name = v.clone(); }
        if let Some(v) = self.lut_intensity { settings.lut_intensity = v; }
        if let Some(v) = self.sharpening_amount { settings.sharpening_amount = v; }
        if let Some(v) = self.sharpening_radius { settings.sharpening_radius = v; }
        if let Some(v) = self.sharpening_masking { settings.sharpening_masking = v; }
        if let Some(v) = self.noise_reduction { settings.noise_reduction = v; }
        if let Some(v) = self.emulsion_grain_mode { settings.emulsion_grain_mode = v; }
        if let Some(v) = self.grain_scale { settings.grain_scale = v; }
        if let Some(v) = self.grain_size { settings.grain_size = v; }
        if let Some(v) = self.grain_amount { settings.grain_amount = v; }
        if let Some(v) = self.emulsion_archetype { settings.emulsion_archetype = v; }
        if let Some(v) = self.emulsion_format { settings.emulsion_format = v; }
        if let Some(v) = self.emulsion_exposure { settings.emulsion_exposure = v; }
        if let Some(v) = self.remjet_backing { settings.remjet_backing = v; }
        if let Some(ref v) = self.curves { settings.curves = v.clone(); }
        if let Some(v) = self.split_toning_shadow_hue { settings.split_toning_shadow_hue = v; }
        if let Some(v) = self.split_toning_shadow_sat { settings.split_toning_shadow_sat = v; }
        if let Some(v) = self.split_toning_highlight_hue { settings.split_toning_highlight_hue = v; }
        if let Some(v) = self.split_toning_highlight_sat { settings.split_toning_highlight_sat = v; }
        if let Some(v) = self.split_toning_balance { settings.split_toning_balance = v; }
        if let Some(v) = self.print_media { settings.print_media = v; }
        if let Some(v) = self.enlarger_filter { settings.enlarger_filter = v; }
        if let Some(v) = self.print_paper_grade { settings.print_paper_grade = v; }
        if let Some(v) = self.print_base_warmth { settings.print_base_warmth = v; }
        if let Some(v) = self.print_process_depth { settings.print_process_depth = v; }
        if let Some(v) = self.defringe_amount { settings.defringe_amount = v; }
        if let Some(v) = self.lens_correction_enabled { settings.lens_correction_enabled = v; }
        if let Some(v) = self.tca_correction_enabled { settings.tca_correction_enabled = v; }
        if let Some(v) = self.vignetting_correction_enabled { settings.vignetting_correction_enabled = v; }
    }

    /// Constructs a single-field [`EditDelta`] from a typed [`AdjustmentId`], sanitizing against hard bounds.
    pub fn from_scalar(id: AdjustmentId, val: f64) -> Self {
        let clamped = slider_spec(id).clamp_hard(val) as f32;
        let mut delta = Self::default();
        match id {
            AdjustmentId::Exposure => delta.exposure = Some(clamped),
            AdjustmentId::Contrast => delta.contrast = Some(clamped),
            AdjustmentId::Highlights => delta.highlights = Some(clamped),
            AdjustmentId::Shadows => delta.shadows = Some(clamped),
            AdjustmentId::Whites => delta.whites = Some(clamped),
            AdjustmentId::Blacks => delta.blacks = Some(clamped),
            AdjustmentId::Vibrance => delta.vibrance = Some(clamped),
            AdjustmentId::Saturation => delta.saturation = Some(clamped),
            AdjustmentId::DeepBlue => delta.deep_blue = Some(clamped),
            AdjustmentId::Foliage => delta.foliage = Some(clamped),
            AdjustmentId::Temperature => delta.temperature = Some(clamped),
            AdjustmentId::Tint => delta.tint = Some(clamped),
            AdjustmentId::CropAngle => delta.crop_angle = Some(clamped),
            AdjustmentId::PerspectiveVertical => delta.perspective_vertical = Some(clamped),
            AdjustmentId::PerspectiveHorizontal => delta.perspective_horizontal = Some(clamped),
            AdjustmentId::LutIntensity => delta.lut_intensity = Some(clamped),
            AdjustmentId::SharpeningAmount => delta.sharpening_amount = Some(clamped),
            AdjustmentId::SharpeningRadius => delta.sharpening_radius = Some(clamped),
            AdjustmentId::SharpeningMasking => delta.sharpening_masking = Some(clamped),
            AdjustmentId::NoiseReduction => delta.noise_reduction = Some(clamped),
            AdjustmentId::GrainScale => delta.grain_scale = Some(clamped),
            AdjustmentId::GrainSize => delta.grain_size = Some(clamped),
            AdjustmentId::GrainAmount => delta.grain_amount = Some(clamped),
            AdjustmentId::EmulsionExposure => delta.emulsion_exposure = Some(clamped),
            AdjustmentId::SplitToningShadowHue => delta.split_toning_shadow_hue = Some(clamped),
            AdjustmentId::SplitToningShadowSat => delta.split_toning_shadow_sat = Some(clamped),
            AdjustmentId::SplitToningHighlightHue => delta.split_toning_highlight_hue = Some(clamped),
            AdjustmentId::SplitToningHighlightSat => delta.split_toning_highlight_sat = Some(clamped),
            AdjustmentId::SplitToningBalance => delta.split_toning_balance = Some(clamped),
            AdjustmentId::PrintPaperGrade => delta.print_paper_grade = Some(clamped),
            AdjustmentId::PrintBaseWarmth => delta.print_base_warmth = Some(clamped),
            AdjustmentId::PrintProcessDepth => delta.print_process_depth = Some(clamped),
            AdjustmentId::DefringeAmount => delta.defringe_amount = Some(clamped),
        }
        delta
    }
}

/// Resets either one workspace category or all edits back to neutral defaults.
pub fn reset_workspace_category(edits: &mut EditSettings, category: Option<WorkspaceCategory>) {
    match category {
        Some(WorkspaceCategory::Light) => {
            edits.exposure = 0.0;
            edits.contrast = 0.0;
            edits.highlights = 0.0;
            edits.shadows = 0.0;
            edits.whites = 0.0;
            edits.blacks = 0.0;
        }
        Some(WorkspaceCategory::Color) => {
            edits.temperature = 5500.0;
            edits.tint = 0.0;
            edits.saturation = 0.0;
            edits.vibrance = 0.0;
            edits.deep_blue = 0.0;
            edits.foliage = 0.0;
        }
        Some(WorkspaceCategory::Detail) => {
            edits.sharpening_amount = 0.0;
            edits.noise_reduction = 0.0;
        }
        Some(WorkspaceCategory::Emulsion) => {
            let d = EditSettings::default();
            edits.emulsion_archetype = d.emulsion_archetype;
            edits.emulsion_format = d.emulsion_format;
            edits.emulsion_exposure = d.emulsion_exposure;
            edits.remjet_backing = d.remjet_backing;
            edits.emulsion_grain_mode = d.emulsion_grain_mode;
            edits.grain_scale = d.grain_scale;
            edits.grain_size = d.grain_size;
            edits.grain_amount = d.grain_amount;
            edits.print_media = d.print_media;
            edits.enlarger_filter = d.enlarger_filter;
            edits.print_paper_grade = d.print_paper_grade;
            edits.print_base_warmth = d.print_base_warmth;
            edits.print_process_depth = d.print_process_depth;
        }
        None => {
            *edits = EditSettings::default();
        }
    }
}

/// Canonical, strongly typed darkroom command enum.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum DarkroomCommand {
    GetState,
    SamplePixel { points: Vec<[f64; 2]> },
    InspectMetadata {
        #[serde(default)]
        path: Option<String>,
    },
    SelectPhoto { path: String },
    SetCanvasMode { mode: String },
    SetExposure { ev: f32 },
    SetTemperature { kelvin: f64 },
    SetTint { tint: f32 },
    SetEmulsion {
        archetype: EmulsionArchetype,
        #[serde(default)]
        format: Option<EmulsionFormat>,
        #[serde(default)]
        exposure: Option<f32>,
    },
    SetPrintMedia {
        media: PrintMediaMode,
        #[serde(default)]
        paper_grade: Option<f32>,
        #[serde(default)]
        base_warmth: Option<f32>,
        #[serde(default)]
        process_depth: Option<f32>,
    },
    ApplyEditDelta { delta: EditDelta },
    ResetWorkspace {
        #[serde(default)]
        category: Option<WorkspaceCategory>,
    },
    CaptureCanvas { output_path: String },
    DevelopPhoto {
        input: String,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        settings: Option<EditSettings>,
        #[serde(default)]
        fast: Option<bool>,
    },
    ConvertToDng {
        input: String,
        #[serde(default)]
        output: Option<String>,
    },
    AuditParity {
        #[serde(default)]
        photo_path: Option<String>,
    },
}

/// Uniform command response envelope matching native AppKit, CLI, and Web targets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommandResponse {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(flatten)]
    pub payload: serde_json::Map<String, serde_json::Value>,
}

impl CommandResponse {
    pub fn ok(payload: serde_json::Value) -> Self {
        let mut map = match payload {
            serde_json::Value::Object(m) => m,
            serde_json::Value::Null => serde_json::Map::new(),
            other => {
                let mut m = serde_json::Map::new();
                m.insert("data".to_string(), other);
                m
            }
        };
        map.remove("status");
        Self {
            status: "ok".to_string(),
            message: None,
            payload: map,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            status: "error".to_string(),
            message: Some(msg.into()),
            payload: serde_json::Map::new(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            "{\"status\":\"error\",\"message\":\"Serialization failed\"}".to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tagged_command_deserialization() {
        let json = r#"{"command":"set_exposure","ev":1.5}"#;
        let cmd = DarkroomCommand::from_json(json).expect("parse tagged command");
        assert_eq!(cmd, DarkroomCommand::SetExposure { ev: 1.5 });
    }

    #[test]
    fn test_json_rpc_method_deserialization() {
        let json = r#"{"method":"open_detail_view","params":{"photo_path":"/tmp/test.cr2"}}"#;
        let cmd = DarkroomCommand::from_json(json).expect("parse rpc command");
        assert_eq!(
            cmd,
            DarkroomCommand::SelectPhoto {
                path: "/tmp/test.cr2".to_string()
            }
        );
    }

    #[test]
    fn test_edit_delta_application_and_camelcase_aliases() {
        let mut edits = EditSettings::default();
        let cmd = DarkroomCommand::from_json(
            r#"{"command":"apply_edit_delta","delta":{"exposure":0.75,"deepBlue":12.0,"straightenAngle":1.5,"sharpeningAmount":25.0,"print_media":"chromogenic_type_c"}}"#,
        )
        .expect("parse camelCase delta");
        let DarkroomCommand::ApplyEditDelta { delta } = cmd else {
            panic!("expected ApplyEditDelta");
        };
        delta.apply_to(&mut edits);
        assert_eq!(edits.exposure, 0.75);
        assert_eq!(edits.deep_blue, 12.0);
        assert_eq!(edits.crop_angle, 1.5);
        assert_eq!(edits.sharpening_amount, 25.0);
        assert_eq!(edits.print_media, PrintMediaMode::ChromogenicTypeC);
    }

    #[test]
    fn test_print_media_and_emulsion_numeric_variants() {
        let cmd_c = DarkroomCommand::from_json(
            r#"{"method":"set_print_media","params":{"media":"ChromogenicTypeC","print_paper_grade":1.5}}"#,
        )
        .expect("parse ChromogenicTypeC");
        assert_eq!(
            cmd_c,
            DarkroomCommand::SetPrintMedia {
                media: PrintMediaMode::ChromogenicTypeC,
                paper_grade: Some(1.5),
                base_warmth: None,
                process_depth: None,
            }
        );

        let cmd_sdb = DarkroomCommand::from_json(
            r#"{"command":"set_print_media","media":"silver_dye_bleach","base_warmth":0.2}"#,
        )
        .expect("parse SilverDyeBleach");
        assert_eq!(
            cmd_sdb,
            DarkroomCommand::SetPrintMedia {
                media: PrintMediaMode::SilverDyeBleach,
                paper_grade: None,
                base_warmth: Some(0.2),
                process_depth: None,
            }
        );

        for (id, expected) in [
            (8, EmulsionArchetype::LeverkusenPortrait160),
            (9, EmulsionArchetype::AshigaraPortrait400),
            (10, EmulsionArchetype::LiguriaCinema80),
            (11, EmulsionArchetype::BaodingSilver100),
        ] {
            let raw = format!(r#"{{"command":"set_emulsion","archetype":{id},"format":4}}"#);
            let cmd = DarkroomCommand::from_json(&raw).expect("parse numeric emulsion");
            assert_eq!(
                cmd,
                DarkroomCommand::SetEmulsion {
                    archetype: expected,
                    format: Some(EmulsionFormat::Format16mm),
                    exposure: None,
                }
            );
        }
        assert_eq!(parse_emulsion_format_i64(3), EmulsionFormat::Super8);
        assert_eq!(parse_print_media_i64(1), PrintMediaMode::ChromogenicTypeC);
        assert_eq!(parse_print_media_i64(2), PrintMediaMode::SilverDyeBleach);
    }

    #[test]
    fn test_reset_workspace_category_all_arms() {
        let d = EditSettings::default();
        let mut e = EditSettings::default();
        e.exposure = 1.0;
        e.temperature = 7000.0;
        e.sharpening_amount = 40.0;
        e.emulsion_archetype = EmulsionArchetype::BaodingSilver100;
        e.emulsion_format = EmulsionFormat::Format120;
        e.emulsion_exposure = 0.5;
        e.remjet_backing = RemjetBackingMode::Stripped;
        e.emulsion_grain_mode = EmulsionGrainMode::SynthesizePhysical;
        e.grain_scale = 2.0;
        e.grain_size = 1.5;
        e.grain_amount = 0.25;
        e.print_media = PrintMediaMode::Cyanotype;
        e.enlarger_filter = EnlargerFilterMode::Red25A;
        e.print_paper_grade = 1.5;
        e.print_base_warmth = 12.0;
        e.print_process_depth = 30.0;

        reset_workspace_category(&mut e, Some(WorkspaceCategory::Light));
        assert_eq!(e.exposure, 0.0);
        assert_eq!(e.temperature, 7000.0);

        reset_workspace_category(&mut e, Some(WorkspaceCategory::Color));
        assert_eq!(e.temperature, 5500.0);
        assert_eq!(e.sharpening_amount, 40.0);

        reset_workspace_category(&mut e, Some(WorkspaceCategory::Detail));
        assert_eq!(e.sharpening_amount, 0.0);
        assert_eq!(e.emulsion_archetype, EmulsionArchetype::BaodingSilver100);

        reset_workspace_category(&mut e, Some(WorkspaceCategory::Emulsion));
        assert_eq!(e.emulsion_archetype, d.emulsion_archetype);
        assert_eq!(e.emulsion_format, d.emulsion_format);
        assert_eq!(e.emulsion_exposure, d.emulsion_exposure);
        assert_eq!(e.remjet_backing, d.remjet_backing);
        assert_eq!(e.emulsion_grain_mode, d.emulsion_grain_mode);
        assert_eq!(e.grain_scale, d.grain_scale);
        assert_eq!(e.grain_size, d.grain_size);
        assert_eq!(e.grain_amount, d.grain_amount);
        assert_eq!(e.print_media, d.print_media);
        assert_eq!(e.enlarger_filter, d.enlarger_filter);
        assert_eq!(e.print_paper_grade, d.print_paper_grade);
        assert_eq!(e.print_base_warmth, d.print_base_warmth);
        assert_eq!(e.print_process_depth, d.print_process_depth);

        e.exposure = 2.0;
        reset_workspace_category(&mut e, None);
        assert_eq!(e, d);
    }

    #[test]
    fn test_reset_workspace_category_validation() {
        for raw in [
            r#"{"command":"reset_workspace"}"#,
            r#"{"command":"reset_workspace","category":null}"#,
            r#"{"command":"reset_workspace","category":"all"}"#,
            r#"{"method":"reset_workspace","params":{}}"#,
            r#"{"method":"reset_workspace","params":{"category":null}}"#,
            r#"{"method":"reset_workspace","params":{"category":"ALL"}}"#,
        ] {
            let cmd = DarkroomCommand::from_json(raw).expect(raw);
            assert_eq!(cmd, DarkroomCommand::ResetWorkspace { category: None });
        }

        assert_eq!(
            DarkroomCommand::from_json(r#"{"command":"reset_workspace","category":"light"}"#)
                .unwrap(),
            DarkroomCommand::ResetWorkspace {
                category: Some(WorkspaceCategory::Light)
            }
        );
        assert_eq!(
            DarkroomCommand::from_json(
                r#"{"method":"reset_workspace","params":{"category":"Emulsion"}}"#
            )
            .unwrap(),
            DarkroomCommand::ResetWorkspace {
                category: Some(WorkspaceCategory::Emulsion)
            }
        );

        for bad in [
            r#"{"command":"reset_workspace","category":"bogus"}"#,
            r#"{"command":"reset_workspace","category":123}"#,
            r#"{"method":"reset_workspace","params":{"category":"bogus"}}"#,
            r#"{"method":"reset_workspace","params":{"category":123}}"#,
        ] {
            assert!(
                DarkroomCommand::from_json(bad).is_err(),
                "expected invalid category error for {bad}"
            );
        }
    }

    #[test]
    fn test_command_response_serialization() {
        let res = CommandResponse::ok(serde_json::json!({
            "selected_photo": "/tmp/test.cr2",
            "canvas_mode": "detail"
        }));
        let json = res.to_json();
        assert!(json.contains("\"status\":\"ok\""));
        assert!(json.contains("\"selected_photo\":\"/tmp/test.cr2\""));
        assert!(json.contains("\"canvas_mode\":\"detail\""));

        let err = CommandResponse::error("Photo not found");
        let err_json = err.to_json();
        assert!(err_json.contains("\"status\":\"error\""));
        assert!(err_json.contains("\"message\":\"Photo not found\""));
    }
}
