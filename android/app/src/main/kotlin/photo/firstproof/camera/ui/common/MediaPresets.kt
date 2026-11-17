package photo.firstproof.camera.ui.common

import uniffi.firstproof_core.getEmulsionDisplayName as coreGetEmulsionDisplayName
import uniffi.firstproof_core.getEmulsionShortDisplayName as coreGetEmulsionShortDisplayName
import uniffi.firstproof_core.getPrintMediaDisplayName as coreGetPrintMediaDisplayName
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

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
