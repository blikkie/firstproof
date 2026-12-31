use serde_json::Value;

use crate::modes::{EmulsionArchetype, EmulsionFormat, PrintMediaMode};
use crate::schema::WorkspaceCategory;
use crate::settings::EditSettings;

use super::{DarkroomCommand, EditDelta};

/// Parses an emulsion archetype name from flexible kebab-case, snake_case, or lowercase string.
pub fn parse_emulsion_archetype_str(s: &str) -> Option<EmulsionArchetype> {
    match s.to_lowercase().replace(['-', '_'], "").as_str() {
        "none" | "bypass" | "off" => Some(EmulsionArchetype::None),
        "rochesterportrait400" | "portra400" | "portra" => {
            Some(EmulsionArchetype::RochesterPortrait400)
        }
        "ashigarachrome50" | "velvia50" | "velvia" => Some(EmulsionArchetype::AshigaraChrome50),
        "rochesterk14chrome64" | "kodachrome64" | "kodachrome" => {
            Some(EmulsionArchetype::RochesterK14Chrome64)
        }
        "rochestercinema500" | "vision3" | "500t" => Some(EmulsionArchetype::RochesterCinema500),
        "rochesterdaylight200" | "gold200" => Some(EmulsionArchetype::RochesterDaylight200),
        "mobberleysilver400" | "hp5" | "hp5plus" => Some(EmulsionArchetype::MobberleySilver400),
        "cambridgediffusion100" | "polaroid" | "sx70" => {
            Some(EmulsionArchetype::CambridgeDiffusion100)
        }
        "leverkusenportrait160" | "agfacolor" => Some(EmulsionArchetype::LeverkusenPortrait160),
        "ashigaraportrait400" | "pro400h" => Some(EmulsionArchetype::AshigaraPortrait400),
        "liguriacinema80" | "ferrania" | "p30" => Some(EmulsionArchetype::LiguriaCinema80),
        "baodingsilver100" | "lucky" | "shd100" => Some(EmulsionArchetype::BaodingSilver100),
        _ => None,
    }
}

/// Maps a numeric discriminant onto [`EmulsionArchetype`] via the canonical `from_id` table.
pub fn parse_emulsion_archetype_i64(id: i64) -> EmulsionArchetype {
    i32::try_from(id)
        .map(EmulsionArchetype::from_id)
        .unwrap_or(EmulsionArchetype::None)
}

/// Parses an emulsion format gate from flexible string representation.
pub fn parse_emulsion_format_str(s: &str) -> Option<EmulsionFormat> {
    match s.to_lowercase().replace(['-', '_'], "").as_str() {
        "35mm" | "format35mm" | "standard" => Some(EmulsionFormat::Format35mm),
        "120" | "format120" | "medium" | "6x7" => Some(EmulsionFormat::Format120),
        "4x5" | "format4x5" | "large" | "sheet" => Some(EmulsionFormat::Format4x5),
        "super8" | "s8" => Some(EmulsionFormat::Super8),
        "16mm" | "format16mm" => Some(EmulsionFormat::Format16mm),
        _ => None,
    }
}

/// Maps a numeric discriminant onto [`EmulsionFormat`] via the canonical `from_id` table.
pub fn parse_emulsion_format_i64(id: i64) -> EmulsionFormat {
    i32::try_from(id)
        .map(EmulsionFormat::from_id)
        .unwrap_or(EmulsionFormat::Format35mm)
}

/// Parses a print media archetype from flexible string representation.
pub fn parse_print_media_str(s: &str) -> Option<PrintMediaMode> {
    match s.to_lowercase().replace(['-', '_'], "").as_str() {
        "none" | "off" => Some(PrintMediaMode::None),
        "chromogenic" | "typec" | "ra4" | "chromogenictypec" => {
            Some(PrintMediaMode::ChromogenicTypeC)
        }
        "silverdyebleach" | "ilfochrome" | "azo" => Some(PrintMediaMode::SilverDyeBleach),
        "baryta" | "barytasilvergelatin" => Some(PrintMediaMode::BarytaSilverGelatin),
        "warmtone" | "warmtonechlorobromide" => Some(PrintMediaMode::WarmtoneChlorobromide),
        "platinum" | "platinumpalladium" => Some(PrintMediaMode::PlatinumPalladium),
        "cyanotype" => Some(PrintMediaMode::Cyanotype),
        "bamako" | "bamakosilvercontact" => Some(PrintMediaMode::BamakoSilverContact),
        _ => None,
    }
}

/// Maps a numeric discriminant onto [`PrintMediaMode`] via the canonical `from_id` table.
pub fn parse_print_media_i64(id: i64) -> PrintMediaMode {
    i32::try_from(id)
        .map(PrintMediaMode::from_id)
        .unwrap_or(PrintMediaMode::None)
}

/// Parses a workspace category reset target.
pub fn parse_workspace_category_str(s: &str) -> Option<WorkspaceCategory> {
    match s.to_ascii_lowercase().as_str() {
        "light" => Some(WorkspaceCategory::Light),
        "color" => Some(WorkspaceCategory::Color),
        "detail" => Some(WorkspaceCategory::Detail),
        "emulsion" => Some(WorkspaceCategory::Emulsion),
        _ => None,
    }
}

fn parse_reset_workspace_category_value(
    val: Option<&Value>,
) -> Result<Option<WorkspaceCategory>, String> {
    match val {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.eq_ignore_ascii_case("all") => Ok(None),
        Some(Value::String(s)) => parse_workspace_category_str(s)
            .map(Some)
            .ok_or_else(|| format!("Invalid workspace category: '{s}'")),
        Some(_) => Err("Invalid workspace category value".to_string()),
    }
}

fn finite_f32(v: Option<&Value>) -> Option<f32> {
    v.and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map(|n| n as f32)
        .filter(|n| n.is_finite())
}

fn finite_f64(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|n| n.is_finite())
}

fn parse_emulsion_value(val: &Value) -> Result<EmulsionArchetype, String> {
    if let Some(id) = val.as_i64() {
        Ok(parse_emulsion_archetype_i64(id))
    } else if let Some(s) = val.as_str() {
        parse_emulsion_archetype_str(s)
            .ok_or_else(|| format!("Invalid emulsion archetype: '{s}'"))
    } else {
        Err("Invalid emulsion archetype value".to_string())
    }
}

fn parse_format_value(val: &Value) -> Result<EmulsionFormat, String> {
    if let Some(id) = val.as_i64() {
        Ok(parse_emulsion_format_i64(id))
    } else if let Some(s) = val.as_str() {
        parse_emulsion_format_str(s).ok_or_else(|| format!("Invalid emulsion format: '{s}'"))
    } else {
        Err("Invalid emulsion format value".to_string())
    }
}

fn parse_print_media_value(val: &Value) -> Result<PrintMediaMode, String> {
    if let Some(id) = val.as_i64() {
        Ok(parse_print_media_i64(id))
    } else if let Some(s) = val.as_str() {
        parse_print_media_str(s).ok_or_else(|| format!("Invalid print media: '{s}'"))
    } else {
        Err("Invalid print media value".to_string())
    }
}

fn normalize_enum_field<T: serde::Serialize>(
    obj: &mut serde_json::Map<String, Value>,
    key: &str,
    parser: fn(&Value) -> Result<T, String>,
) {
    if let Some(raw) = obj.get(key) {
        if let Ok(parsed) = parser(raw) {
            if let Ok(encoded) = serde_json::to_value(parsed) {
                obj.insert(key.to_string(), encoded);
            }
        }
    }
}

fn normalize_delta_object(delta_val: &mut Value) {
    if let Some(obj) = delta_val.as_object_mut() {
        normalize_enum_field(obj, "emulsion_archetype", parse_emulsion_value);
        normalize_enum_field(obj, "emulsionArchetype", parse_emulsion_value);
        normalize_enum_field(obj, "emulsion_format", parse_format_value);
        normalize_enum_field(obj, "emulsionFormat", parse_format_value);
        normalize_enum_field(obj, "print_media", parse_print_media_value);
        normalize_enum_field(obj, "printMedia", parse_print_media_value);
    }
}

impl DarkroomCommand {
    /// Parses a JSON string into a [`DarkroomCommand`], transparently accepting both
    /// the canonical tagged format (`{"command": "get_state"}`) and JSON-RPC
    /// format (`{"method": "get_state", "params": {...}}`).
    pub fn from_json(json_str: &str) -> Result<Self, String> {
        let mut val: Value =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid JSON: {e}"))?;

        if let Some(cmd_name) = val.get("command").and_then(Value::as_str).map(str::to_string) {
            if cmd_name == "set_emulsion" {
                if let Some(obj) = val.as_object_mut() {
                    normalize_enum_field(obj, "archetype", parse_emulsion_value);
                    normalize_enum_field(obj, "format", parse_format_value);
                }
            } else if cmd_name == "set_print_media" {
                if let Some(obj) = val.as_object_mut() {
                    normalize_enum_field(obj, "media", parse_print_media_value);
                    if !obj.contains_key("paper_grade") {
                        if let Some(v) = obj.remove("print_paper_grade") {
                            obj.insert("paper_grade".to_string(), v);
                        }
                    }
                    if !obj.contains_key("base_warmth") {
                        if let Some(v) = obj.remove("print_base_warmth") {
                            obj.insert("base_warmth".to_string(), v);
                        }
                    }
                    if !obj.contains_key("process_depth") {
                        if let Some(v) = obj.remove("print_process_depth") {
                            obj.insert("process_depth".to_string(), v);
                        }
                    }
                }
            } else if cmd_name == "apply_edit_delta" {
                if let Some(delta_val) = val.get_mut("delta") {
                    normalize_delta_object(delta_val);
                }
            } else if cmd_name == "reset_workspace" {
                if let Some(obj) = val.as_object_mut() {
                    let parsed = parse_reset_workspace_category_value(obj.get("category"))?;
                    match parsed {
                        Some(cat) => {
                            if let Ok(encoded) = serde_json::to_value(cat) {
                                obj.insert("category".to_string(), encoded);
                            }
                        }
                        None => {
                            obj.insert("category".to_string(), Value::Null);
                        }
                    }
                }
            }
            return serde_json::from_value(val).map_err(|e| format!("Command decode error: {e}"));
        }

        if let Some(method_val) = val.get("method").and_then(Value::as_str) {
            let empty_params = Value::Object(serde_json::Map::new());
            let params = val.get("params").unwrap_or(&empty_params);

            return match method_val {
                "get_state" => Ok(DarkroomCommand::GetState),
                "open_detail_view" | "select_photo" => {
                    let path = params
                        .get("photo_path")
                        .or_else(|| params.get("path"))
                        .and_then(Value::as_str)
                        .ok_or_else(|| "Missing 'photo_path' or 'path' param".to_string())?;
                    Ok(DarkroomCommand::SelectPhoto {
                        path: path.to_string(),
                    })
                }
                "set_canvas_mode" => {
                    let mode = params
                        .get("mode")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "Missing 'mode' param".to_string())?;
                    Ok(DarkroomCommand::SetCanvasMode {
                        mode: mode.to_string(),
                    })
                }
                "sample_viewport" | "sample_pixel" => {
                    let pts = params
                        .get("points")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    Ok(DarkroomCommand::SamplePixel { points: pts })
                }
                "capture_canvas" => {
                    let out = params
                        .get("output_path")
                        .and_then(Value::as_str)
                        .unwrap_or("/tmp/firstproof_viewport.png")
                        .to_string();
                    Ok(DarkroomCommand::CaptureCanvas { output_path: out })
                }
                "inspect_metadata" => {
                    let path = params
                        .get("path")
                        .or_else(|| params.get("photo_path"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Ok(DarkroomCommand::InspectMetadata { path })
                }
                "set_exposure" => {
                    let ev = finite_f32(params.get("ev").or_else(|| params.get("exposure")))
                        .ok_or_else(|| "Missing or invalid 'ev' param".to_string())?;
                    Ok(DarkroomCommand::SetExposure { ev })
                }
                "set_temperature" => {
                    let kelvin =
                        finite_f64(params.get("kelvin").or_else(|| params.get("temperature")))
                            .ok_or_else(|| "Missing or invalid 'kelvin' param".to_string())?;
                    Ok(DarkroomCommand::SetTemperature { kelvin })
                }
                "set_tint" => {
                    let tint = finite_f32(params.get("tint"))
                        .ok_or_else(|| "Missing or invalid 'tint' param".to_string())?;
                    Ok(DarkroomCommand::SetTint { tint })
                }
                "set_emulsion" => {
                    let archetype = match params.get("archetype") {
                        Some(v) => parse_emulsion_value(v)?,
                        None => EmulsionArchetype::None,
                    };
                    let format = match params.get("format") {
                        Some(v) => Some(parse_format_value(v)?),
                        None => None,
                    };
                    let exposure = finite_f32(params.get("exposure"));
                    Ok(DarkroomCommand::SetEmulsion {
                        archetype,
                        format,
                        exposure,
                    })
                }
                "set_print_media" => {
                    let media = match params.get("media") {
                        Some(v) => parse_print_media_value(v)?,
                        None => PrintMediaMode::None,
                    };
                    let paper_grade = finite_f32(
                        params
                            .get("paper_grade")
                            .or_else(|| params.get("print_paper_grade")),
                    );
                    let base_warmth = finite_f32(
                        params
                            .get("base_warmth")
                            .or_else(|| params.get("print_base_warmth")),
                    );
                    let process_depth = finite_f32(
                        params
                            .get("process_depth")
                            .or_else(|| params.get("print_process_depth")),
                    );
                    Ok(DarkroomCommand::SetPrintMedia {
                        media,
                        paper_grade,
                        base_warmth,
                        process_depth,
                    })
                }
                "apply_edit_delta" => {
                    let mut delta_val = params.get("delta").unwrap_or(params).clone();
                    normalize_delta_object(&mut delta_val);
                    let delta: EditDelta = serde_json::from_value(delta_val)
                        .map_err(|e| format!("Invalid edit delta: {e}"))?;
                    Ok(DarkroomCommand::ApplyEditDelta { delta })
                }
                "reset_workspace" => {
                    let category = parse_reset_workspace_category_value(params.get("category"))?;
                    Ok(DarkroomCommand::ResetWorkspace { category })
                }
                "develop_photo" => {
                    let input = params
                        .get("input")
                        .or_else(|| params.get("photo_path"))
                        .and_then(Value::as_str)
                        .ok_or_else(|| "Missing 'input' param".to_string())?
                        .to_string();
                    let output = params
                        .get("output")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let fast = params.get("fast").and_then(Value::as_bool);
                    let settings: Option<EditSettings> = params
                        .get("settings")
                        .and_then(|v| serde_json::from_value(v.clone()).ok());
                    Ok(DarkroomCommand::DevelopPhoto {
                        input,
                        output,
                        settings,
                        fast,
                    })
                }
                "convert_to_dng" => {
                    let input = params
                        .get("input")
                        .or_else(|| params.get("photo_path"))
                        .and_then(Value::as_str)
                        .ok_or_else(|| "Missing 'input' param".to_string())?
                        .to_string();
                    let output = params
                        .get("output")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Ok(DarkroomCommand::ConvertToDng { input, output })
                }
                "audit_parity" => {
                    let path = params
                        .get("photo_path")
                        .or_else(|| params.get("path"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Ok(DarkroomCommand::AuditParity { photo_path: path })
                }
                other => Err(format!("Unknown JSON-RPC method: '{other}'")),
            };
        }

        Err("Payload does not contain 'command' or 'method' discriminator".to_string())
    }
}
