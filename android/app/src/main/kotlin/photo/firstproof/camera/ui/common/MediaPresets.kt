package photo.firstproof.camera.ui.common

import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

data class FilmStockChoice(
    val archetype: EmulsionArchetype,
    val remjet: RemjetBackingMode,
    val displayName: String
)

val FilmStockChoices = listOf(
    FilmStockChoice(EmulsionArchetype.NONE, RemjetBackingMode.INTACT, "None"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_PORTRAIT400, RemjetBackingMode.INTACT, "Rochester Portrait 400"),
    FilmStockChoice(EmulsionArchetype.ASHIGARA_CHROME50, RemjetBackingMode.INTACT, "Ashigara Chrome 50"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_K14_CHROME64, RemjetBackingMode.INTACT, "Rochester K14 Chrome 64"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.INTACT, "Rochester Cinema 500"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.STRIPPED, "Rochester Cinema 500 (with halation)"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_DAYLIGHT200, RemjetBackingMode.INTACT, "Rochester Daylight 200"),
    FilmStockChoice(EmulsionArchetype.MOBBERLEY_SILVER400, RemjetBackingMode.INTACT, "Mobberley Silver 400"),
    FilmStockChoice(EmulsionArchetype.CAMBRIDGE_DIFFUSION100, RemjetBackingMode.INTACT, "Cambridge Diffusion 100"),
    FilmStockChoice(EmulsionArchetype.LEVERKUSEN_PORTRAIT160, RemjetBackingMode.INTACT, "Leverkusen Portrait 160"),
    FilmStockChoice(EmulsionArchetype.ASHIGARA_PORTRAIT400, RemjetBackingMode.INTACT, "Ashigara Portrait 400"),
    FilmStockChoice(EmulsionArchetype.LIGURIA_CINEMA80, RemjetBackingMode.INTACT, "Liguria Cinema 80"),
    FilmStockChoice(EmulsionArchetype.BAODING_SILVER100, RemjetBackingMode.INTACT, "Baoding Silver 100")
)

fun getEmulsionDisplayName(stock: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT): String {
    if (stock == EmulsionArchetype.ROCHESTER_CINEMA500 && remjet == RemjetBackingMode.STRIPPED) {
        return "Rochester Cinema 500 (with halation)"
    }
    return when (stock) {
        EmulsionArchetype.NONE -> "None"
        EmulsionArchetype.ROCHESTER_PORTRAIT400 -> "Rochester Portrait 400"
        EmulsionArchetype.ASHIGARA_CHROME50 -> "Ashigara Chrome 50"
        EmulsionArchetype.ROCHESTER_K14_CHROME64 -> "Rochester K14 Chrome 64"
        EmulsionArchetype.ROCHESTER_CINEMA500 -> "Rochester Cinema 500"
        EmulsionArchetype.ROCHESTER_DAYLIGHT200 -> "Rochester Daylight 200"
        EmulsionArchetype.MOBBERLEY_SILVER400 -> "Mobberley Silver 400"
        EmulsionArchetype.CAMBRIDGE_DIFFUSION100 -> "Cambridge Diffusion 100"
        EmulsionArchetype.LEVERKUSEN_PORTRAIT160 -> "Leverkusen Portrait 160"
        EmulsionArchetype.ASHIGARA_PORTRAIT400 -> "Ashigara Portrait 400"
        EmulsionArchetype.LIGURIA_CINEMA80 -> "Liguria Cinema 80"
        EmulsionArchetype.BAODING_SILVER100 -> "Baoding Silver 100"
    }
}

fun getEmulsionShortDisplayName(stock: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT): String {
    if (stock == EmulsionArchetype.ROCHESTER_CINEMA500 && remjet == RemjetBackingMode.STRIPPED) {
        return "Cinema 500 (Hal)"
    }
    return when (stock) {
        EmulsionArchetype.NONE -> "None"
        EmulsionArchetype.ROCHESTER_PORTRAIT400 -> "Portrait 400"
        EmulsionArchetype.ASHIGARA_CHROME50 -> "Chrome 50"
        EmulsionArchetype.ROCHESTER_K14_CHROME64 -> "K14 Chrome 64"
        EmulsionArchetype.ROCHESTER_CINEMA500 -> "Cinema 500"
        EmulsionArchetype.ROCHESTER_DAYLIGHT200 -> "Daylight 200"
        EmulsionArchetype.MOBBERLEY_SILVER400 -> "Silver 400"
        EmulsionArchetype.CAMBRIDGE_DIFFUSION100 -> "Diffusion 100"
        EmulsionArchetype.LEVERKUSEN_PORTRAIT160 -> "Portrait 160"
        EmulsionArchetype.ASHIGARA_PORTRAIT400 -> "Portrait 400H"
        EmulsionArchetype.LIGURIA_CINEMA80 -> "Cinema 80"
        EmulsionArchetype.BAODING_SILVER100 -> "Silver 100"
    }
}

fun getPrintMediaDisplayName(media: PrintMediaMode): String = when (media) {
    PrintMediaMode.NONE -> "None"
    PrintMediaMode.CHROMOGENIC_TYPE_C -> "Chromogenic Type-C (RA-4)"
    PrintMediaMode.SILVER_DYE_BLEACH -> "Silver Dye Bleach"
    PrintMediaMode.BARYTA_SILVER_GELATIN -> "Baryta Silver Gelatin"
    PrintMediaMode.WARMTONE_CHLOROBROMIDE -> "Warmtone Chlorobromide"
    PrintMediaMode.PLATINUM_PALLADIUM -> "Platinum / Palladium"
    PrintMediaMode.CYANOTYPE -> "Historic Cyanotype"
    PrintMediaMode.BAMAKO_SILVER_CONTACT -> "Bamako Silver Contact"
}
