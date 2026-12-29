use std::process::Command;

use firstproof_app_core::DisplayColorInfo;
use firstproof_core::proof::generate_display_icc_lut_from_bytes;
use firstproof_core::CubeLutRecord;
use gtk4::gdk;
use gtk4::prelude::*;

/// Active Linux display color-management state resolved from GDK/Wayland or X11/colord ICC.
#[derive(Clone, Debug)]
pub struct LinuxColorProfileState {
    pub backend_label: String,
    pub display_color_info: DisplayColorInfo,
    pub display_icc_lut: Option<CubeLutRecord>,
}

impl LinuxColorProfileState {
    /// Returns `(badge_text, tooltip_text)` summarizing the active display profile and SDR/HDR headroom.
    pub fn status_summary(&self) -> (String, String) {
        self.status_summary_with_backend(None, false)
    }

    /// Returns `(badge_text, tooltip_text)` including the active renderer backend label when known.
    pub fn status_summary_with_backend(
        &self,
        renderer_backend: Option<&str>,
        hdr_enabled: bool,
    ) -> (String, String) {
        let label = match renderer_backend {
            Some(backend) if !backend.is_empty() => format!("{backend} \u{00B7} {}", self.backend_label),
            _ => self.backend_label.clone(),
        };
        firstproof_app_core::format_display_color_status(
            &label,
            &self.display_color_info,
            hdr_enabled && self.display_color_info.is_hdr_capable,
        )
    }
}

impl Default for LinuxColorProfileState {
    fn default() -> Self {
        Self {
            backend_label: "sRGB".to_string(),
            display_color_info: DisplayColorInfo::default(),
            display_icc_lut: None,
        }
    }
}

/// Inspects the active display server (Wayland `GdkColorState` vs X11 `_ICC_PROFILE` / `colord`)
/// and optionally compiles a terminal LittleCMS2 3D LUT when operating under an ICC-profiled X11 display.
pub fn detect_display_color_state(widget: &impl IsA<gtk4::Widget>) -> LinuxColorProfileState {
    if let Ok(path) = std::env::var("FIRSTPROOF_DISPLAY_ICC") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            if let Ok(bytes) = std::fs::read(trimmed) {
                if let Some(state) = state_from_icc_bytes(trimmed.to_string(), &bytes, "ICC") {
                    return state;
                }
            }
        }
    }

    let Some(display) = gdk::Display::default() else {
        return LinuxColorProfileState::default();
    };

    let backend_type = display.type_().name();
    if backend_type.contains("Wayland") {
        // GTK 4.16+ attaches GdkColorState::srgb() to GL/DMABUF subsurfaces via wp-color-management-v1
        // when the compositor supports it; keep SDR calibrated by default per First Proof policy.
        let cs_name = widget.display().type_().name();
        let _ = gdk::ColorState::srgb();
        return LinuxColorProfileState {
            backend_label: if cs_name.contains("Wayland") {
                "Wayland sRGB".to_string()
            } else {
                "sRGB".to_string()
            },
            display_color_info: DisplayColorInfo::default(),
            display_icc_lut: None,
        };
    }

    if backend_type.contains("X11") {
        if let Some(icc_bytes) = read_x11_root_icc_profile() {
            if let Some(state) =
                state_from_icc_bytes("x11:_ICC_PROFILE".to_string(), &icc_bytes, "X11 ICC")
            {
                return state;
            }
        }
    }

    LinuxColorProfileState::default()
}

/// Builds a `LinuxColorProfileState` from raw ICC bytes via LittleCMS2 (`size = 33`).
pub fn state_from_icc_bytes(
    source_id: String,
    icc_bytes: &[u8],
    prefix: &str,
) -> Option<LinuxColorProfileState> {
    let lut = generate_display_icc_lut_from_bytes(icc_bytes, 33).ok()?;
    let label = format!("{prefix}: {}", lut.title);
    Some(LinuxColorProfileState {
        backend_label: label,
        display_color_info: DisplayColorInfo {
            is_hdr_capable: false,
            edr_headroom: 1.0,
            icc_profile_path: Some(source_id),
        },
        display_icc_lut: Some(lut),
    })
}

fn read_x11_root_icc_profile() -> Option<Vec<u8>> {
    let output = Command::new("xprop")
        .args(["-root", "-notype", "8c", "_ICC_PROFILE"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_xprop_icc_bytes(&String::from_utf8_lossy(&output.stdout))
}

/// Parses `xprop -root -notype 8c _ICC_PROFILE` numeric byte list into raw ICC bytes.
pub fn parse_xprop_icc_bytes(xprop_stdout: &str) -> Option<Vec<u8>> {
    let (_, rhs) = xprop_stdout.split_once('=')?;
    let mut bytes = Vec::new();
    for token in rhs.split([',', ' ', '\n', '\r', '\t']) {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        let val: i32 = t.parse().ok()?;
        bytes.push((val & 0xFF) as u8);
    }
    if bytes.len() >= 128 {
        Some(bytes)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xprop_8c_byte_stream() {
        let mut fake = "_ICC_PROFILE = ".to_string();
        for i in 0..130 {
            if i > 0 {
                fake.push_str(", ");
            }
            fake.push_str(&(i % 256).to_string());
        }
        let parsed = parse_xprop_icc_bytes(&fake).expect("valid xprop byte payload");
        assert_eq!(parsed.len(), 130);
        assert_eq!(parsed[0], 0);
        assert_eq!(parsed[129], 129);
    }

    #[test]
    fn rejects_short_or_missing_xprop_payload() {
        assert!(parse_xprop_icc_bytes("_ICC_PROFILE:  not found.").is_none());
        assert!(parse_xprop_icc_bytes("_ICC_PROFILE = 1, 2, 3").is_none());
    }

    #[test]
    fn status_summary_surfaces_sdr_default_and_hdr_headroom() {
        let def = LinuxColorProfileState::default();
        let (badge, tip) = def.status_summary();
        assert_eq!(badge, "sRGB · SDR (1.0×)");
        assert!(tip.contains("Standard Dynamic Range"));

        let wayland = LinuxColorProfileState {
            backend_label: "Wayland sRGB".to_string(),
            display_color_info: DisplayColorInfo::default(),
            display_icc_lut: None,
        };
        assert_eq!(wayland.status_summary().0, "Wayland sRGB · SDR (1.0×)");

        let x11 = LinuxColorProfileState {
            backend_label: "X11 ICC: Studio Display".to_string(),
            display_color_info: DisplayColorInfo {
                is_hdr_capable: false,
                edr_headroom: 1.0,
                icc_profile_path: Some("x11:_ICC_PROFILE".to_string()),
            },
            display_icc_lut: None,
        };
        assert_eq!(x11.status_summary().0, "X11 ICC: Studio Display · SDR (1.0×)");

        let hdr_ready = LinuxColorProfileState {
            backend_label: "Wayland P3".to_string(),
            display_color_info: DisplayColorInfo {
                is_hdr_capable: true,
                edr_headroom: 2.0,
                icc_profile_path: None,
            },
            display_icc_lut: None,
        };
        assert_eq!(hdr_ready.status_summary().0, "Wayland P3 · SDR (HDR 2.0× ready)");
    }
}
