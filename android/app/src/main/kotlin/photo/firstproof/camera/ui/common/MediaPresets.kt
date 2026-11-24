package photo.firstproof.camera.ui.common

import uniffi.firstproof_core.getEmulsionDisplayName as coreGetEmulsionDisplayName
import uniffi.firstproof_core.getEmulsionShortDisplayName as coreGetEmulsionShortDisplayName
import uniffi.firstproof_core.getPrintMediaDisplayName as coreGetPrintMediaDisplayName
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.WhiteBalancePreset

data class FilmStockChoice(
    val archetype: EmulsionArchetype,
    val remjet: RemjetBackingMode,
    val displayName: String
)

fun getEmulsionDisplayName(stock: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT): String =
    coreGetEmulsionDisplayName(stock, remjet)

fun getEmulsionShortDisplayName(stock: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT): String =
    coreGetEmulsionShortDisplayName(stock, remjet)

fun getPrintMediaDisplayName(media: PrintMediaMode): String =
    coreGetPrintMediaDisplayName(media)

val FilmStockChoices = listOf(
    FilmStockChoice(EmulsionArchetype.NONE, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.NONE)),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_PORTRAIT400, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_PORTRAIT400)),
    FilmStockChoice(EmulsionArchetype.ASHIGARA_CHROME50, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.ASHIGARA_CHROME50)),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_K14_CHROME64, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_K14_CHROME64)),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.INTACT)),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.STRIPPED, getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.STRIPPED)),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_DAYLIGHT200, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_DAYLIGHT200)),
    FilmStockChoice(EmulsionArchetype.MOBBERLEY_SILVER400, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.MOBBERLEY_SILVER400)),
    FilmStockChoice(EmulsionArchetype.CAMBRIDGE_DIFFUSION100, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.CAMBRIDGE_DIFFUSION100)),
    FilmStockChoice(EmulsionArchetype.LEVERKUSEN_PORTRAIT160, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.LEVERKUSEN_PORTRAIT160)),
    FilmStockChoice(EmulsionArchetype.ASHIGARA_PORTRAIT400, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.ASHIGARA_PORTRAIT400)),
    FilmStockChoice(EmulsionArchetype.LIGURIA_CINEMA80, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.LIGURIA_CINEMA80)),
    FilmStockChoice(EmulsionArchetype.BAODING_SILVER100, RemjetBackingMode.INTACT, getEmulsionDisplayName(EmulsionArchetype.BAODING_SILVER100))
)

/**
 * Unique film stock archetypes for Darkroom dropdown selection, where Rem-Jet backing
 * (halated ECN-2 Cinema 500) is controlled independently by its dedicated backing toggle.
 */
val DarkroomFilmStocks: List<EmulsionArchetype> = FilmStockChoices.map { it.archetype }.distinct()

fun isMonochromeMediaActive(archetype: EmulsionArchetype, printMedia: PrintMediaMode): Boolean {
    return when (printMedia) {
        PrintMediaMode.BARYTA_SILVER_GELATIN,
        PrintMediaMode.WARMTONE_CHLOROBROMIDE,
        PrintMediaMode.PLATINUM_PALLADIUM,
        PrintMediaMode.CYANOTYPE,
        PrintMediaMode.BAMAKO_SILVER_CONTACT -> true
        else -> archetype == EmulsionArchetype.MOBBERLEY_SILVER400 ||
            archetype == EmulsionArchetype.LIGURIA_CINEMA80 ||
            archetype == EmulsionArchetype.BAODING_SILVER100
    }
}

/**
 * Calibrated ANSI/ISO 10505 diffuse RMS granularity defaults `(grainSize, grainAmount)`
 * at D = 1.0 matching `firstproof_engine::modes::EmulsionArchetype::calibrated_grain_defaults`.
 */
fun getCalibratedGrainDefaults(archetype: EmulsionArchetype): Pair<Float, Float> {
    return when (archetype) {
        EmulsionArchetype.ASHIGARA_CHROME50 -> 0.55f to 0.45f
        EmulsionArchetype.ROCHESTER_K14_CHROME64 -> 0.70f to 0.60f
        EmulsionArchetype.LIGURIA_CINEMA80 -> 0.75f to 0.65f
        EmulsionArchetype.LEVERKUSEN_PORTRAIT160 -> 0.80f to 0.70f
        EmulsionArchetype.CAMBRIDGE_DIFFUSION100 -> 0.85f to 0.50f
        EmulsionArchetype.ROCHESTER_DAYLIGHT200 -> 0.90f to 0.75f
        EmulsionArchetype.ASHIGARA_PORTRAIT400 -> 0.95f to 0.75f
        EmulsionArchetype.ROCHESTER_PORTRAIT400 -> 1.00f to 0.80f
        EmulsionArchetype.BAODING_SILVER100 -> 1.05f to 1.00f
        EmulsionArchetype.ROCHESTER_CINEMA500 -> 1.25f to 1.10f
        EmulsionArchetype.MOBBERLEY_SILVER400 -> 1.35f to 1.20f
        EmulsionArchetype.NONE -> 1.00f to 1.00f
    }
}

fun getSelectableEmulsionFormats(archetype: EmulsionArchetype): List<EmulsionFormat> {
    return if (archetype == EmulsionArchetype.CAMBRIDGE_DIFFUSION100) {
        listOf(
            EmulsionFormat.FORMAT35MM,
            EmulsionFormat.FORMAT120,
            EmulsionFormat.FORMAT4X5
        )
    } else {
        listOf(
            EmulsionFormat.SUPER8,
            EmulsionFormat.FORMAT16MM,
            EmulsionFormat.FORMAT35MM,
            EmulsionFormat.FORMAT120,
            EmulsionFormat.FORMAT4X5
        )
    }
}

fun getEmulsionFormatDisplayName(format: EmulsionFormat, archetype: EmulsionArchetype): String {
    if (archetype == EmulsionArchetype.CAMBRIDGE_DIFFUSION100) {
        return when (format) {
            EmulsionFormat.FORMAT35MM -> "Standard Frame (SX-70 / 600)"
            EmulsionFormat.FORMAT120 -> "4x5 Large Format Sheet (Type 59)"
            EmulsionFormat.FORMAT4X5 -> "8x10 Studio Sheet (Type 809)"
            EmulsionFormat.SUPER8, EmulsionFormat.FORMAT16MM -> "Standard Frame (SX-70 / 600)"
        }
    }
    return when (format) {
        EmulsionFormat.SUPER8 -> "Super 8 (7.3x)"
        EmulsionFormat.FORMAT16MM -> "16mm Cinema (3.4x)"
        EmulsionFormat.FORMAT35MM -> "35mm Still (1.0x)"
        EmulsionFormat.FORMAT120 -> "120 Medium Format (0.48x)"
        EmulsionFormat.FORMAT4X5 -> "4x5 Large Format (0.28x)"
    }
}

fun getEnlargerFilterDisplayName(filter: EnlargerFilterMode): String {
    return when (filter) {
        EnlargerFilterMode.NEUTRAL_PANCHROMATIC -> "Neutral Panchromatic"
        EnlargerFilterMode.YELLOW_K2 -> "Yellow (K2) — Subtle Sky"
        EnlargerFilterMode.ORANGE16 -> "Orange (16) — Moderate Contrast"
        EnlargerFilterMode.RED25_A -> "Red (25A) — Deep Skies"
        EnlargerFilterMode.GREEN_X1 -> "Green (X1) — Foliage"
        EnlargerFilterMode.ORTHOCHROMATIC -> "Orthochromatic — Blue/Green"
    }
}

val SelectableWhiteBalancePresets: List<WhiteBalancePreset> = listOf(
    WhiteBalancePreset.AS_SHOT,
    WhiteBalancePreset.AUTO,
    WhiteBalancePreset.DAYLIGHT,
    WhiteBalancePreset.CLOUDY,
    WhiteBalancePreset.SHADE,
    WhiteBalancePreset.TUNGSTEN,
    WhiteBalancePreset.FLUORESCENT,
    WhiteBalancePreset.SODIUM_VAPOR,
    WhiteBalancePreset.FLASH
)

fun getWhiteBalancePresetDisplayName(preset: WhiteBalancePreset): String {
    return when (preset) {
        WhiteBalancePreset.AS_SHOT -> "As Shot"
        WhiteBalancePreset.AUTO -> "Auto"
        WhiteBalancePreset.DAYLIGHT -> "Daylight (5500 K)"
        WhiteBalancePreset.CLOUDY -> "Cloudy (6500 K)"
        WhiteBalancePreset.SHADE -> "Shade (7500 K)"
        WhiteBalancePreset.TUNGSTEN -> "Tungsten (2850 K)"
        WhiteBalancePreset.FLUORESCENT -> "Fluorescent (3800 K)"
        WhiteBalancePreset.SODIUM_VAPOR -> "Sodium Vapor (2200 K)"
        WhiteBalancePreset.FLASH -> "Flash (5500 K)"
        WhiteBalancePreset.CUSTOM -> "Custom"
    }
}
