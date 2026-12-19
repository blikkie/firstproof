use firstproof_engine::{
    EmulsionArchetype, EmulsionFormat, EnlargerFilterMode, PrintMediaMode, RemjetBackingMode,
};

pub(super) const EMULSION_ARCHETYPES: [(EmulsionArchetype, &str); 12] = [
    (EmulsionArchetype::None, "None (Linear Sensor Raw)"),
    (
        EmulsionArchetype::RochesterPortrait400,
        "Rochester Portrait 400 (C-41)",
    ),
    (
        EmulsionArchetype::LeverkusenPortrait160,
        "Leverkusen Portrait 160 (C-41)",
    ),
    (
        EmulsionArchetype::AshigaraPortrait400,
        "Ashigara Portrait 400 (4th-Layer C-41)",
    ),
    (
        EmulsionArchetype::RochesterCinema500,
        "Rochester Cinema 500 (ECN-2)",
    ),
    (
        EmulsionArchetype::RochesterDaylight200,
        "Rochester Daylight 200 (C-41)",
    ),
    (
        EmulsionArchetype::AshigaraChrome50,
        "Ashigara Chrome 50 (E-6)",
    ),
    (
        EmulsionArchetype::RochesterK14Chrome64,
        "Rochester K-14 Chrome 64",
    ),
    (
        EmulsionArchetype::MobberleySilver400,
        "Mobberley Silver 400 (Panchromatic)",
    ),
    (
        EmulsionArchetype::LiguriaCinema80,
        "Liguria Cinema 80 (Cinema Monochrome)",
    ),
    (
        EmulsionArchetype::BaodingSilver100,
        "Baoding Silver 100 (Halation Bloom)",
    ),
    (
        EmulsionArchetype::CambridgeDiffusion100,
        "Cambridge Diffusion 100 (Instant)",
    ),
];

pub(super) const FILM_FORMATS: [(EmulsionFormat, &str); 5] = [
    (EmulsionFormat::Super8, "Super 8 (7.3x Magnification)"),
    (EmulsionFormat::Format16mm, "16mm Cinema (3.4x Magnification)"),
    (EmulsionFormat::Format35mm, "35mm Still Frame (1.0x Baseline)"),
    (
        EmulsionFormat::Format120,
        "120 Medium Format / 6x7 (0.48x)",
    ),
    (EmulsionFormat::Format4x5, "4x5 Large Format Sheet (0.28x)"),
];

pub(super) const INSTANT_FORMATS: [(EmulsionFormat, &str); 3] = [
    (
        EmulsionFormat::Format35mm,
        "Standard Frame (SX-70 / 600 / Packfilm)",
    ),
    (
        EmulsionFormat::Format120,
        "4x5 Large Format Sheet (Type 59)",
    ),
    (EmulsionFormat::Format4x5, "8x10 Studio Sheet (Type 809)"),
];

pub(super) const REMJET_MODES: [(RemjetBackingMode, &str); 2] = [
    (RemjetBackingMode::Intact, "Intact (Studio ECN-2)"),
    (RemjetBackingMode::Stripped, "Stripped (Halation Scatter)"),
];

pub(super) const PRINT_MEDIA: [(PrintMediaMode, &str); 8] = [
    (PrintMediaMode::None, "None (Clean Digital Display)"),
    (
        PrintMediaMode::ChromogenicTypeC,
        "Gallery Chromogenic Type-C (RA-4)",
    ),
    (
        PrintMediaMode::SilverDyeBleach,
        "Silver Dye-Bleach Classic (Azo Reversal)",
    ),
    (
        PrintMediaMode::BarytaSilverGelatin,
        "Baryta Silver Gelatin FB",
    ),
    (
        PrintMediaMode::WarmtoneChlorobromide,
        "Warmtone Chlorobromide (Selenium Toned)",
    ),
    (
        PrintMediaMode::PlatinumPalladium,
        "Platinum / Palladium (Hand-Coated Rag)",
    ),
    (
        PrintMediaMode::Cyanotype,
        "Historic Cyanotype (Prussian Blue)",
    ),
    (
        PrintMediaMode::BamakoSilverContact,
        "Bamako Silver Contact (Ferrotype)",
    ),
];

pub(super) const ENLARGER_FILTERS: [(EnlargerFilterMode, &str); 6] = [
    (
        EnlargerFilterMode::NeutralPanchromatic,
        "Neutral Panchromatic (Standard)",
    ),
    (
        EnlargerFilterMode::YellowK2,
        "Yellow Filter (K2) — Subtle Contrast & Sky",
    ),
    (
        EnlargerFilterMode::Orange16,
        "Orange Filter (16) — Moderate Contrast",
    ),
    (
        EnlargerFilterMode::Red25A,
        "Red Filter (25A) — High Drama & Deep Skies",
    ),
    (
        EnlargerFilterMode::GreenX1,
        "Green Filter (X1) — Foliage & Flora Separation",
    ),
    (
        EnlargerFilterMode::Orthochromatic,
        "Orthochromatic (Vintage) — Blue/Green Sensitive",
    ),
];

pub(super) fn emulsion_description(arch: EmulsionArchetype) -> &'static str {
    match arch {
        EmulsionArchetype::None => "Linear sensor raw passthrough without film sensitometry.",
        EmulsionArchetype::RochesterPortrait400 => "C-41 Color Negative: Gentle S-curve shoulder, warm skin tone fidelity, active DIR cyan-boosted shadow contrast, and pastel highlight separation.",
        EmulsionArchetype::AshigaraChrome50 => "E-6 Color Reversal: High saturation, steep D-log H midtones, deep Dmax, and clean neutral shadows.",
        EmulsionArchetype::RochesterK14Chrome64 => "K-14 Non-Substantive Reversal: Iconic warm-golden highlight cast, high optical acutance, and punchy archival shadow density.",
        EmulsionArchetype::RochesterCinema500 => "ECN-2 Cinema Negative: Soft highlight shoulder, extreme 14+ stop latitude, and low-contrast linear grading foundation.",
        EmulsionArchetype::RochesterDaylight200 => "C-41 Golden Daylight Negative: Clean, balanced primary color fidelity, golden daylight warmth, and restrained blue density.",
        EmulsionArchetype::MobberleySilver400 => "Panchromatic Silver Halide: Pure monochromatic collapse in linear Rec.2020, linear midtone acutance, and rich shadow micro-contrast.",
        EmulsionArchetype::CambridgeDiffusion100 => "Instant Dye Diffusion Reversal: Instant peel-apart chemistry, soft highlight roll-off, and pastel greens.",
        EmulsionArchetype::LeverkusenPortrait160 => "C-41 Color Negative: Earthy ochre skin tones, restrained saturation, pastel greens, and gentle highlight roll-off.",
        EmulsionArchetype::AshigaraPortrait400 => "4th-Layer C-41 Color Negative: Patented cyan-sensitive inter-layer suppressing fluorescent green casts, airy pastels, and luminous skin tones.",
        EmulsionArchetype::LiguriaCinema80 => "1960s Neorealist Cinema Monochrome: Pure metallic silver high-acutance emulsion with deep Dmax and crisp edge acutance.",
        EmulsionArchetype::BaodingSilver100 => "Cubic Silver Halide Monochrome: Distinct specular halation bloom and gritty micro-contrast.",
    }
}

pub(super) fn print_archetype_description(media: PrintMediaMode) -> &'static str {
    match media {
        PrintMediaMode::None => "Clean digital display rendering.",
        PrintMediaMode::ChromogenicTypeC => "Classic gallery C-print standard (RA-4) with creamy highlight roll-off and organic CMY dye weight.",
        PrintMediaMode::SilverDyeBleach => "High-gloss reversal print with pure azo dyes, ultra-deep shadow density (Dmax > 3.0), and punchy micro-contrast.",
        PrintMediaMode::BarytaSilverGelatin => "Neutral barium sulfate (BaSO4) fiber base. Deep Dmax ≈ 2.2, crisp midtone silver separation, and neutral silver blacks.",
        PrintMediaMode::WarmtoneChlorobromide => "Warm fiber base chlorobromide with archival selenium toning. Cool plum-black shadows and warm charcoal midtones.",
        PrintMediaMode::PlatinumPalladium => "Noble metal hand-coated on cotton rag. Long midtone graduation, luminous open shadow toe, and colloidal palladium warmth.",
        PrintMediaMode::Cyanotype => "1842 Sir John Herschel Prussian blue iron-salt process with rich cyan-blue shadow density and warm ivory base.",
        PrintMediaMode::BamakoSilverContact => "West African studio contact printing paper: deep Zone III–V shadow separation, crisp textile acutance, and neutral silver blacks.",
    }
}
