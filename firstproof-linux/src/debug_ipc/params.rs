use firstproof_engine::{EditSettings, EmulsionArchetype, EmulsionFormat, PrintMediaMode};
use serde_json::Value;

pub(super) fn finite_f32(v: Option<&Value>) -> Option<f32> {
    v.and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map(|n| n as f32)
        .filter(|n| n.is_finite())
}

pub(super) fn apply_emulsion_params(edits: &mut EditSettings, params: &Value) {
    if let Some(val) = params.get("archetype") {
        edits.emulsion_archetype = if let Some(id) = val.as_i64() {
            match id {
                1 => EmulsionArchetype::RochesterPortrait400,
                2 => EmulsionArchetype::AshigaraChrome50,
                3 => EmulsionArchetype::RochesterK14Chrome64,
                4 => EmulsionArchetype::RochesterCinema500,
                5 => EmulsionArchetype::RochesterDaylight200,
                6 => EmulsionArchetype::MobberleySilver400,
                7 => EmulsionArchetype::CambridgeDiffusion100,
                8 => EmulsionArchetype::LeverkusenPortrait160,
                9 => EmulsionArchetype::AshigaraPortrait400,
                10 => EmulsionArchetype::LiguriaCinema80,
                11 => EmulsionArchetype::BaodingSilver100,
                _ => EmulsionArchetype::None,
            }
        } else if let Some(raw) = val.as_str() {
            match raw.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
                "rochesterportrait400" => EmulsionArchetype::RochesterPortrait400,
                "ashigarachrome50" => EmulsionArchetype::AshigaraChrome50,
                "rochesterk14chrome64" => EmulsionArchetype::RochesterK14Chrome64,
                "rochestercinema500" => EmulsionArchetype::RochesterCinema500,
                "rochesterdaylight200" => EmulsionArchetype::RochesterDaylight200,
                "mobberleysilver400" => EmulsionArchetype::MobberleySilver400,
                "cambridgediffusion100" => EmulsionArchetype::CambridgeDiffusion100,
                "leverkusenportrait160" => EmulsionArchetype::LeverkusenPortrait160,
                "ashigaraportrait400" => EmulsionArchetype::AshigaraPortrait400,
                "liguriacinema80" => EmulsionArchetype::LiguriaCinema80,
                "baodingsilver100" => EmulsionArchetype::BaodingSilver100,
                _ => EmulsionArchetype::None,
            }
        } else {
            edits.emulsion_archetype
        };
    }
    if let Some(val) = params.get("format") {
        edits.emulsion_format = if let Some(id) = val.as_i64() {
            match id {
                1 => EmulsionFormat::Format120,
                2 => EmulsionFormat::Format4x5,
                3 => EmulsionFormat::Super8,
                4 => EmulsionFormat::Format16mm,
                _ => EmulsionFormat::Format35mm,
            }
        } else if let Some(raw) = val.as_str() {
            match raw.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
                "120" | "format120" => EmulsionFormat::Format120,
                "4x5" | "format4x5" => EmulsionFormat::Format4x5,
                "super8" => EmulsionFormat::Super8,
                "16mm" | "format16mm" => EmulsionFormat::Format16mm,
                _ => EmulsionFormat::Format35mm,
            }
        } else {
            edits.emulsion_format
        };
    }
    if let Some(exp) = finite_f32(params.get("exposure")) {
        edits.emulsion_exposure = exp;
    }
}

pub(super) fn apply_print_media_params(edits: &mut EditSettings, params: &Value) {
    if let Some(raw) = params.get("media").and_then(Value::as_str) {
        let key = raw.to_ascii_lowercase().replace(['-', '_'], "");
        edits.print_media = match key.as_str() {
            "baryta" | "barytasilvergelatin" => PrintMediaMode::BarytaSilverGelatin,
            "warmtone" | "warmtonechlorobromide" => PrintMediaMode::WarmtoneChlorobromide,
            "platinum" | "platinumpalladium" => PrintMediaMode::PlatinumPalladium,
            "cyanotype" => PrintMediaMode::Cyanotype,
            "bamako" | "bamakosilvercontact" => PrintMediaMode::BamakoSilverContact,
            _ => PrintMediaMode::None,
        };
    }
    if let Some(g) = finite_f32(params.get("paper_grade").or_else(|| params.get("print_paper_grade"))) {
        edits.print_paper_grade = g;
    }
    if let Some(w) = finite_f32(params.get("base_warmth").or_else(|| params.get("print_base_warmth"))) {
        edits.print_base_warmth = w;
    }
    if let Some(d) = finite_f32(params.get("process_depth").or_else(|| params.get("print_process_depth"))) {
        edits.print_process_depth = d;
    }
}

pub(super) fn apply_edit_delta(edits: &mut EditSettings, delta: &Value) {
    if let Some(v) = finite_f32(delta.get("exposure")) { edits.exposure = v; }
    if let Some(v) = finite_f32(delta.get("contrast")) { edits.contrast = v; }
    if let Some(v) = finite_f32(delta.get("highlights")) { edits.highlights = v; }
    if let Some(v) = finite_f32(delta.get("shadows")) { edits.shadows = v; }
    if let Some(v) = finite_f32(delta.get("whites")) { edits.whites = v; }
    if let Some(v) = finite_f32(delta.get("blacks")) { edits.blacks = v; }
    if let Some(v) = finite_f32(delta.get("saturation")) { edits.saturation = v; }
    if let Some(v) = finite_f32(delta.get("vibrance")) { edits.vibrance = v; }
    if let Some(v) = finite_f32(delta.get("deep_blue").or_else(|| delta.get("deepBlue"))) {
        edits.deep_blue = v;
    }
    if let Some(v) = finite_f32(delta.get("foliage")) { edits.foliage = v; }
    if let Some(v) = finite_f32(delta.get("temperature")) { edits.temperature = v; }
    if let Some(v) = finite_f32(delta.get("tint")) { edits.tint = v; }
    if let Some(v) = delta.get("rotation").and_then(Value::as_i64) { edits.rotation = v as i32; }
    if let Some(v) = finite_f32(delta.get("crop_angle").or_else(|| delta.get("straightenAngle"))) {
        edits.crop_angle = v;
    }
    if let Some(v) = finite_f32(delta.get("perspective_vertical").or_else(|| delta.get("perspectiveVertical"))) {
        edits.perspective_vertical = v;
    }
    if let Some(v) = finite_f32(delta.get("perspective_horizontal").or_else(|| delta.get("perspectiveHorizontal"))) {
        edits.perspective_horizontal = v;
    }
    if let Some(v) = finite_f32(delta.get("sharpening_amount").or_else(|| delta.get("sharpeningAmount"))) {
        edits.sharpening_amount = v;
    }
    if let Some(v) = finite_f32(delta.get("noise_reduction").or_else(|| delta.get("noiseReduction"))) {
        edits.noise_reduction = v;
    }
    if let Some(crop) = delta.get("crop").and_then(Value::as_array) {
        if crop.len() >= 4 {
            if let (Some(l), Some(t), Some(r), Some(b)) = (
                finite_f32(Some(&crop[0])),
                finite_f32(Some(&crop[1])),
                finite_f32(Some(&crop[2])),
                finite_f32(Some(&crop[3])),
            ) {
                edits.crop_left = l;
                edits.crop_top = t;
                edits.crop_right = r;
                edits.crop_bottom = b;
            }
        }
    }
}

pub(super) fn apply_reset_category(edits: &mut EditSettings, category: Option<&str>) {
    match category.map(|c| c.to_ascii_lowercase()).as_deref() {
        Some("light") => {
            edits.exposure = 0.0;
            edits.contrast = 0.0;
            edits.highlights = 0.0;
            edits.shadows = 0.0;
            edits.whites = 0.0;
            edits.blacks = 0.0;
        }
        Some("color") => {
            edits.temperature = 5500.0;
            edits.tint = 0.0;
            edits.saturation = 0.0;
            edits.vibrance = 0.0;
            edits.deep_blue = 0.0;
            edits.foliage = 0.0;
        }
        Some("detail") => {
            edits.sharpening_amount = 0.0;
            edits.noise_reduction = 0.0;
        }
        Some("emulsion") => {
            edits.emulsion_archetype = EmulsionArchetype::None;
            edits.emulsion_format = EmulsionFormat::Format35mm;
            edits.emulsion_exposure = 0.0;
            edits.grain_amount = 0.0;
            edits.print_media = PrintMediaMode::None;
            edits.print_paper_grade = 0.0;
            edits.print_base_warmth = 0.0;
            edits.print_process_depth = 0.0;
        }
        _ => {
            *edits = EditSettings::default();
        }
    }
}
