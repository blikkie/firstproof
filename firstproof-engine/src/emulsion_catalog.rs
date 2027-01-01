//! Canonical Recording Emulsion, Print Media & Enlarger Filter Catalog
//!
//! Centralizes picker ordering, display labels, chemical descriptions, valid format gates,
//! calibrated grain defaults, active-edit predicates, reset invariants, and history titles
//! shared across macOS (`EmulsionWorkspaceView`), Linux (`EmulsionPanel`), and CLI/Web clients.

use serde::{Deserialize, Serialize};

use crate::modes::{
    EmulsionArchetype, EmulsionFormat, EnlargerFilterMode, PrintMediaMode, RemjetBackingMode,
};
use crate::settings::EditSettings;

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EmulsionCatalogGroup {
    None,
    ColorNegative,
    ColorReversal,
    MonochromeAndDiffusion,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmulsionCatalogEntry {
    pub archetype: EmulsionArchetype,
    pub group: EmulsionCatalogGroup,
    pub picker_label: String,
    pub display_name: String,
    pub description: String,
    pub is_monochrome: bool,
    pub is_instant: bool,
    pub supports_remjet: bool,
    pub grain_size: f32,
    pub grain_amount: f32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmulsionFormatEntry {
    pub format: EmulsionFormat,
    pub label: String,
    pub magnification: f32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RemjetBackingEntry {
    pub mode: RemjetBackingMode,
    pub label: String,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrintMediaGroup {
    None,
    ColorPrint,
    MonochromeArchival,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintMediaCatalogEntry {
    pub media: PrintMediaMode,
    pub group: PrintMediaGroup,
    pub picker_label: String,
    pub display_name: String,
    pub description: String,
    pub is_monochrome: bool,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnlargerFilterEntry {
    pub filter: EnlargerFilterMode,
    pub label: String,
    pub short_label: String,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalibratedGrainDefaults {
    pub size: f32,
    pub amount: f32,
}

const EMULSION_SPECS: [(EmulsionArchetype, EmulsionCatalogGroup, &str); 12] = [
    (
        EmulsionArchetype::None,
        EmulsionCatalogGroup::None,
        "None (Linear Sensor Raw)",
    ),
    (
        EmulsionArchetype::RochesterPortrait400,
        EmulsionCatalogGroup::ColorNegative,
        "Rochester Portrait 400 (C-41)",
    ),
    (
        EmulsionArchetype::LeverkusenPortrait160,
        EmulsionCatalogGroup::ColorNegative,
        "Leverkusen Portrait 160 (C-41)",
    ),
    (
        EmulsionArchetype::AshigaraPortrait400,
        EmulsionCatalogGroup::ColorNegative,
        "Ashigara Portrait 400 (4th-Layer C-41)",
    ),
    (
        EmulsionArchetype::RochesterCinema500,
        EmulsionCatalogGroup::ColorNegative,
        "Rochester Cinema 500 (ECN-2)",
    ),
    (
        EmulsionArchetype::RochesterDaylight200,
        EmulsionCatalogGroup::ColorNegative,
        "Rochester Daylight 200 (C-41)",
    ),
    (
        EmulsionArchetype::AshigaraChrome50,
        EmulsionCatalogGroup::ColorReversal,
        "Ashigara Chrome 50 (E-6)",
    ),
    (
        EmulsionArchetype::RochesterK14Chrome64,
        EmulsionCatalogGroup::ColorReversal,
        "Rochester K-14 Chrome 64",
    ),
    (
        EmulsionArchetype::MobberleySilver400,
        EmulsionCatalogGroup::MonochromeAndDiffusion,
        "Mobberley Silver 400 (Panchromatic)",
    ),
    (
        EmulsionArchetype::LiguriaCinema80,
        EmulsionCatalogGroup::MonochromeAndDiffusion,
        "Liguria Cinema 80 (Cinema Monochrome)",
    ),
    (
        EmulsionArchetype::BaodingSilver100,
        EmulsionCatalogGroup::MonochromeAndDiffusion,
        "Baoding Silver 100 (Halation Bloom)",
    ),
    (
        EmulsionArchetype::CambridgeDiffusion100,
        EmulsionCatalogGroup::MonochromeAndDiffusion,
        "Cambridge Diffusion 100 (Instant)",
    ),
];

const PRINT_MEDIA_SPECS: [(PrintMediaMode, PrintMediaGroup, &str); 8] = [
    (
        PrintMediaMode::None,
        PrintMediaGroup::None,
        "None (Clean Digital Display)",
    ),
    (
        PrintMediaMode::ChromogenicTypeC,
        PrintMediaGroup::ColorPrint,
        "Gallery Chromogenic Type-C (RA-4)",
    ),
    (
        PrintMediaMode::SilverDyeBleach,
        PrintMediaGroup::ColorPrint,
        "Silver Dye-Bleach Classic (Azo Reversal)",
    ),
    (
        PrintMediaMode::BarytaSilverGelatin,
        PrintMediaGroup::MonochromeArchival,
        "Baryta Silver Gelatin FB",
    ),
    (
        PrintMediaMode::WarmtoneChlorobromide,
        PrintMediaGroup::MonochromeArchival,
        "Warmtone Chlorobromide (Selenium Toned)",
    ),
    (
        PrintMediaMode::PlatinumPalladium,
        PrintMediaGroup::MonochromeArchival,
        "Platinum / Palladium (Hand-Coated Rag)",
    ),
    (
        PrintMediaMode::Cyanotype,
        PrintMediaGroup::MonochromeArchival,
        "Historic Cyanotype (Prussian Blue)",
    ),
    (
        PrintMediaMode::BamakoSilverContact,
        PrintMediaGroup::MonochromeArchival,
        "Bamako Silver Contact (Ferrotype)",
    ),
];

pub fn emulsion_description(archetype: EmulsionArchetype) -> &'static str {
    match archetype {
        EmulsionArchetype::None => "Linear sensor raw passthrough without film sensitometry.",
        EmulsionArchetype::RochesterPortrait400 => {
            "C-41 Color Negative: Gentle S-curve shoulder, warm skin tone fidelity, active DIR cyan-boosted shadow contrast, and pastel highlight separation."
        }
        EmulsionArchetype::AshigaraChrome50 => {
            "E-6 Color Reversal: High saturation, steep D-log H midtones, deep Dmax, and clean neutral shadows."
        }
        EmulsionArchetype::RochesterK14Chrome64 => {
            "K-14 Non-Substantive Reversal: Iconic warm-golden highlight cast, high optical acutance, and punchy archival shadow density."
        }
        EmulsionArchetype::RochesterCinema500 => {
            "ECN-2 Cinema Negative: Soft highlight shoulder, extreme 14+ stop latitude, and low-contrast linear grading foundation."
        }
        EmulsionArchetype::RochesterDaylight200 => {
            "C-41 Golden Daylight Negative: Clean, balanced primary color fidelity, golden daylight warmth, and restrained blue density."
        }
        EmulsionArchetype::MobberleySilver400 => {
            "Panchromatic Silver Halide: Pure monochromatic collapse in linear Rec.2020, linear midtone acutance, and rich shadow micro-contrast."
        }
        EmulsionArchetype::CambridgeDiffusion100 => {
            "Instant Dye Diffusion Reversal: Instant peel-apart chemistry, soft highlight roll-off, and pastel greens."
        }
        EmulsionArchetype::LeverkusenPortrait160 => {
            "C-41 Color Negative: Earthy ochre skin tones, restrained saturation, pastel greens, and gentle highlight roll-off."
        }
        EmulsionArchetype::AshigaraPortrait400 => {
            "4th-Layer C-41 Color Negative: Patented cyan-sensitive inter-layer suppressing fluorescent green casts, airy pastels, and luminous skin tones."
        }
        EmulsionArchetype::LiguriaCinema80 => {
            "1960s Neorealist Cinema Monochrome: Pure metallic silver high-acutance emulsion with deep Dmax and crisp edge acutance."
        }
        EmulsionArchetype::BaodingSilver100 => {
            "Cubic Silver Halide Monochrome: Distinct specular halation bloom and gritty micro-contrast."
        }
    }
}

pub fn print_media_description(media: PrintMediaMode) -> &'static str {
    match media {
        PrintMediaMode::None => "Clean digital display rendering.",
        PrintMediaMode::ChromogenicTypeC => {
            "Classic gallery C-print standard (RA-4) with creamy highlight roll-off and organic CMY dye weight."
        }
        PrintMediaMode::SilverDyeBleach => {
            "High-gloss reversal print with pure azo dyes, ultra-deep shadow density (Dmax > 3.0), and punchy micro-contrast."
        }
        PrintMediaMode::BarytaSilverGelatin => {
            "Neutral barium sulfate (BaSO4) fiber base. Deep Dmax ≈ 2.2, crisp midtone silver separation, and neutral silver blacks."
        }
        PrintMediaMode::WarmtoneChlorobromide => {
            "Warm fiber base chlorobromide with archival selenium toning. Cool plum-black shadows and warm charcoal midtones."
        }
        PrintMediaMode::PlatinumPalladium => {
            "Noble metal hand-coated on cotton rag. Long midtone graduation, luminous open shadow toe, and colloidal palladium warmth."
        }
        PrintMediaMode::Cyanotype => {
            "1842 Sir John Herschel Prussian blue iron-salt process with rich cyan-blue shadow density and warm ivory base."
        }
        PrintMediaMode::BamakoSilverContact => {
            "West African studio contact printing paper: deep Zone III–V shadow separation, crisp textile acutance, and neutral silver blacks."
        }
    }
}

pub fn emulsion_calibrated_grain_defaults(archetype: EmulsionArchetype) -> CalibratedGrainDefaults {
    let (size, amount) = archetype.calibrated_grain_defaults();
    CalibratedGrainDefaults { size, amount }
}

pub fn emulsion_catalog() -> Vec<EmulsionCatalogEntry> {
    EMULSION_SPECS
        .iter()
        .map(|&(archetype, group, picker_label)| {
            let grain = emulsion_calibrated_grain_defaults(archetype);
            EmulsionCatalogEntry {
                archetype,
                group,
                picker_label: picker_label.to_string(),
                display_name: archetype.display_name().to_string(),
                description: emulsion_description(archetype).to_string(),
                is_monochrome: archetype.is_monochrome(),
                is_instant: archetype == EmulsionArchetype::CambridgeDiffusion100,
                supports_remjet: archetype == EmulsionArchetype::RochesterCinema500,
                grain_size: grain.size,
                grain_amount: grain.amount,
            }
        })
        .collect()
}

pub fn clamp_emulsion_format(
    archetype: EmulsionArchetype,
    format: EmulsionFormat,
) -> EmulsionFormat {
    if archetype == EmulsionArchetype::CambridgeDiffusion100
        && matches!(format, EmulsionFormat::Super8 | EmulsionFormat::Format16mm)
    {
        EmulsionFormat::Format35mm
    } else {
        format
    }
}

pub fn emulsion_formats_for_archetype(archetype: EmulsionArchetype) -> Vec<EmulsionFormatEntry> {
    if archetype == EmulsionArchetype::CambridgeDiffusion100 {
        vec![
            EmulsionFormatEntry {
                format: EmulsionFormat::Format35mm,
                label: "Standard Frame (SX-70 / 600 / Packfilm)".to_string(),
                magnification: EmulsionFormat::Format35mm.magnification_factor(),
            },
            EmulsionFormatEntry {
                format: EmulsionFormat::Format120,
                label: "4x5 Large Format Sheet (Type 59)".to_string(),
                magnification: EmulsionFormat::Format120.magnification_factor(),
            },
            EmulsionFormatEntry {
                format: EmulsionFormat::Format4x5,
                label: "8x10 Studio Sheet (Type 809)".to_string(),
                magnification: EmulsionFormat::Format4x5.magnification_factor(),
            },
        ]
    } else {
        vec![
            EmulsionFormatEntry {
                format: EmulsionFormat::Super8,
                label: "Super 8 (7.3x Magnification)".to_string(),
                magnification: EmulsionFormat::Super8.magnification_factor(),
            },
            EmulsionFormatEntry {
                format: EmulsionFormat::Format16mm,
                label: "16mm Cinema (3.4x Magnification)".to_string(),
                magnification: EmulsionFormat::Format16mm.magnification_factor(),
            },
            EmulsionFormatEntry {
                format: EmulsionFormat::Format35mm,
                label: "35mm Still Frame (1.0x Baseline)".to_string(),
                magnification: EmulsionFormat::Format35mm.magnification_factor(),
            },
            EmulsionFormatEntry {
                format: EmulsionFormat::Format120,
                label: "120 Medium Format / 6x7 (0.48x)".to_string(),
                magnification: EmulsionFormat::Format120.magnification_factor(),
            },
            EmulsionFormatEntry {
                format: EmulsionFormat::Format4x5,
                label: "4x5 Large Format Sheet (0.28x)".to_string(),
                magnification: EmulsionFormat::Format4x5.magnification_factor(),
            },
        ]
    }
}

pub fn remjet_backing_catalog() -> Vec<RemjetBackingEntry> {
    vec![
        RemjetBackingEntry {
            mode: RemjetBackingMode::Intact,
            label: "Intact (Studio ECN-2)".to_string(),
        },
        RemjetBackingEntry {
            mode: RemjetBackingMode::Stripped,
            label: "Stripped (Halation Scatter)".to_string(),
        },
    ]
}

pub fn print_media_catalog() -> Vec<PrintMediaCatalogEntry> {
    PRINT_MEDIA_SPECS
        .iter()
        .map(|&(media, group, picker_label)| PrintMediaCatalogEntry {
            media,
            group,
            picker_label: picker_label.to_string(),
            display_name: media.display_name().to_string(),
            description: print_media_description(media).to_string(),
            is_monochrome: media.is_monochrome(),
        })
        .collect()
}

pub fn enlarger_filter_catalog() -> Vec<EnlargerFilterEntry> {
    vec![
        EnlargerFilterEntry {
            filter: EnlargerFilterMode::NeutralPanchromatic,
            label: "Neutral Panchromatic (Standard)".to_string(),
            short_label: "Neutral".to_string(),
        },
        EnlargerFilterEntry {
            filter: EnlargerFilterMode::YellowK2,
            label: "Yellow Filter (K2) — Subtle Contrast & Sky".to_string(),
            short_label: "Yellow (K2)".to_string(),
        },
        EnlargerFilterEntry {
            filter: EnlargerFilterMode::Orange16,
            label: "Orange Filter (16) — Moderate Contrast".to_string(),
            short_label: "Orange (16)".to_string(),
        },
        EnlargerFilterEntry {
            filter: EnlargerFilterMode::Red25A,
            label: "Red Filter (25A) — High Drama & Deep Skies".to_string(),
            short_label: "Red (25A)".to_string(),
        },
        EnlargerFilterEntry {
            filter: EnlargerFilterMode::GreenX1,
            label: "Green Filter (X1) — Foliage & Flora Separation".to_string(),
            short_label: "Green (X1)".to_string(),
        },
        EnlargerFilterEntry {
            filter: EnlargerFilterMode::Orthochromatic,
            label: "Orthochromatic (Vintage) — Blue/Green Sensitive".to_string(),
            short_label: "Orthochromatic".to_string(),
        },
    ]
}

#[inline]
pub fn is_monochrome_active(emulsion: EmulsionArchetype, print_media: PrintMediaMode) -> bool {
    print_media.is_monochrome() || emulsion.is_monochrome()
}

#[inline]
pub fn has_active_emulsion_edits(edits: &EditSettings) -> bool {
    edits.emulsion_archetype != EmulsionArchetype::None
        || edits.emulsion_exposure.abs() > 0.001
        || edits.remjet_backing != RemjetBackingMode::Intact
        || edits.emulsion_grain_mode != crate::modes::EmulsionGrainMode::Off
        || (edits.grain_size - 1.0).abs() > 0.001
        || (edits.grain_amount - 1.0).abs() > 0.001
}

#[inline]
pub fn has_active_print_edits(edits: &EditSettings) -> bool {
    edits.print_media != PrintMediaMode::None
        || edits.enlarger_filter != EnlargerFilterMode::NeutralPanchromatic
        || edits.print_paper_grade.abs() > 0.001
        || edits.print_base_warmth.abs() > 0.001
        || (edits.print_process_depth - 100.0).abs() > 0.001
}

pub fn apply_emulsion_archetype(edits: &mut EditSettings, archetype: EmulsionArchetype) {
    edits.emulsion_archetype = archetype;
    if archetype != EmulsionArchetype::None {
        let (size, amount) = archetype.calibrated_grain_defaults();
        edits.grain_size = size;
        edits.grain_amount = amount;
    }
    edits.emulsion_format = clamp_emulsion_format(archetype, edits.emulsion_format);
}

pub fn reset_emulsion_edits(edits: &mut EditSettings) {
    let d = EditSettings::default();
    edits.emulsion_archetype = d.emulsion_archetype;
    edits.emulsion_format = d.emulsion_format;
    edits.emulsion_exposure = d.emulsion_exposure;
    edits.remjet_backing = d.remjet_backing;
    edits.emulsion_grain_mode = d.emulsion_grain_mode;
    edits.grain_scale = d.grain_scale;
    edits.grain_size = d.grain_size;
    edits.grain_amount = d.grain_amount;
}

pub fn reset_print_media_edits(edits: &mut EditSettings) {
    let d = EditSettings::default();
    edits.print_media = d.print_media;
    edits.enlarger_filter = d.enlarger_filter;
    edits.print_paper_grade = d.print_paper_grade;
    edits.print_base_warmth = d.print_base_warmth;
    edits.print_process_depth = d.print_process_depth;
}

pub fn format_emulsion_history_title(archetype: EmulsionArchetype) -> String {
    if archetype == EmulsionArchetype::None {
        "Emulsion: Clean Sensor".to_string()
    } else {
        format!("Emulsion: {}", archetype.display_name())
    }
}

pub fn format_emulsion_format_history_title(
    archetype: EmulsionArchetype,
    format: EmulsionFormat,
) -> String {
    let is_instant = archetype == EmulsionArchetype::CambridgeDiffusion100;
    let clamped = clamp_emulsion_format(archetype, format);
    let label = emulsion_formats_for_archetype(archetype)
        .into_iter()
        .find(|e| e.format == clamped)
        .map(|e| e.label)
        .unwrap_or_default();
    if is_instant {
        format!("Print Format: {label}")
    } else {
        format!("Film Format: {label}")
    }
}

pub fn format_remjet_history_title(mode: RemjetBackingMode) -> String {
    match mode {
        RemjetBackingMode::Intact => "Rem-Jet: Intact (Studio ECN-2)".to_string(),
        RemjetBackingMode::Stripped => "Rem-Jet: Stripped (Halation)".to_string(),
    }
}

pub fn format_print_media_history_title(media: PrintMediaMode) -> String {
    if media == PrintMediaMode::None {
        "Print Media: None (Display)".to_string()
    } else {
        format!("Print Media: {}", media.display_name())
    }
}

pub fn format_enlarger_filter_history_title(filter: EnlargerFilterMode) -> String {
    let short = enlarger_filter_catalog()
        .into_iter()
        .find(|e| e.filter == filter)
        .map(|e| e.short_label)
        .unwrap_or_default();
    format!("Enlarger Filter: {short}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::EmulsionGrainMode;

    #[test]
    fn catalogs_are_complete_and_ordered() {
        let emulsions = emulsion_catalog();
        assert_eq!(emulsions.len(), 12);
        assert_eq!(emulsions[0].archetype, EmulsionArchetype::None);
        for entry in &emulsions {
            assert!(!entry.picker_label.is_empty());
            assert!(!entry.description.is_empty());
            assert_eq!(entry.is_monochrome, entry.archetype.is_monochrome());
            let g = entry.archetype.calibrated_grain_defaults();
            assert_eq!((entry.grain_size, entry.grain_amount), g);
        }

        let media = print_media_catalog();
        assert_eq!(media.len(), 8);
        assert_eq!(media[0].media, PrintMediaMode::None);
        for entry in &media {
            assert!(!entry.picker_label.is_empty());
            assert!(!entry.description.is_empty());
        }

        let filters = enlarger_filter_catalog();
        assert_eq!(filters.len(), 6);
        assert_eq!(filters[0].filter, EnlargerFilterMode::NeutralPanchromatic);
        assert_eq!(remjet_backing_catalog().len(), 2);
    }

    #[test]
    fn instant_format_clamping_and_catalog_filtering() {
        assert_eq!(
            emulsion_formats_for_archetype(EmulsionArchetype::CambridgeDiffusion100).len(),
            3
        );
        assert_eq!(
            emulsion_formats_for_archetype(EmulsionArchetype::RochesterPortrait400).len(),
            5
        );
        assert_eq!(
            clamp_emulsion_format(
                EmulsionArchetype::CambridgeDiffusion100,
                EmulsionFormat::Super8
            ),
            EmulsionFormat::Format35mm
        );
        assert_eq!(
            clamp_emulsion_format(
                EmulsionArchetype::CambridgeDiffusion100,
                EmulsionFormat::Format16mm
            ),
            EmulsionFormat::Format35mm
        );
        assert_eq!(
            clamp_emulsion_format(
                EmulsionArchetype::CambridgeDiffusion100,
                EmulsionFormat::Format4x5
            ),
            EmulsionFormat::Format4x5
        );
        assert_eq!(
            clamp_emulsion_format(
                EmulsionArchetype::RochesterCinema500,
                EmulsionFormat::Super8
            ),
            EmulsionFormat::Super8
        );
    }

    #[test]
    fn monochrome_and_active_edit_predicates_and_resets() {
        let mut e = EditSettings::default();
        assert!(!has_active_emulsion_edits(&e));
        assert!(!has_active_print_edits(&e));
        assert!(!is_monochrome_active(e.emulsion_archetype, e.print_media));

        e.emulsion_format = EmulsionFormat::Super8;
        apply_emulsion_archetype(&mut e, EmulsionArchetype::CambridgeDiffusion100);
        assert_eq!(e.emulsion_format, EmulsionFormat::Format35mm);
        assert_eq!(e.grain_size, 0.85);
        assert_eq!(e.grain_amount, 0.50);
        assert!(has_active_emulsion_edits(&e));
        assert!(!is_monochrome_active(e.emulsion_archetype, e.print_media));

        assert!(is_monochrome_active(
            EmulsionArchetype::BaodingSilver100,
            PrintMediaMode::None
        ));
        assert!(is_monochrome_active(
            EmulsionArchetype::RochesterPortrait400,
            PrintMediaMode::Cyanotype
        ));

        e.emulsion_grain_mode = EmulsionGrainMode::SynthesizePhysical;
        e.grain_scale = 1.8;
        e.emulsion_exposure = 0.75;
        e.remjet_backing = RemjetBackingMode::Stripped;
        reset_emulsion_edits(&mut e);
        assert!(!has_active_emulsion_edits(&e));
        assert_eq!(e.grain_amount, 1.0);
        assert_eq!(e.grain_scale, 1.0);

        e.print_base_warmth = 10.0;
        assert!(has_active_print_edits(&e));
        e.print_media = PrintMediaMode::SilverDyeBleach;
        e.enlarger_filter = EnlargerFilterMode::Red25A;
        e.print_paper_grade = 1.5;
        e.print_process_depth = 50.0;
        reset_print_media_edits(&mut e);
        assert!(!has_active_print_edits(&e));
        assert_eq!(e.print_process_depth, 100.0);
    }

    #[test]
    fn history_titles_cover_key_variants() {
        assert_eq!(
            format_emulsion_history_title(EmulsionArchetype::None),
            "Emulsion: Clean Sensor"
        );
        assert!(format_emulsion_format_history_title(
            EmulsionArchetype::CambridgeDiffusion100,
            EmulsionFormat::Format35mm
        )
        .starts_with("Print Format:"));
        assert!(format_emulsion_format_history_title(
            EmulsionArchetype::RochesterPortrait400,
            EmulsionFormat::Format120
        )
        .starts_with("Film Format:"));
        assert_eq!(
            format_remjet_history_title(RemjetBackingMode::Stripped),
            "Rem-Jet: Stripped (Halation)"
        );
        assert_eq!(
            format_print_media_history_title(PrintMediaMode::None),
            "Print Media: None (Display)"
        );
        assert_eq!(
            format_enlarger_filter_history_title(EnlargerFilterMode::Red25A),
            "Enlarger Filter: Red (25A)"
        );
    }
}
