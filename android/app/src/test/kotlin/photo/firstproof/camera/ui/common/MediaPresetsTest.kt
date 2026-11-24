package photo.firstproof.camera.ui.common

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

class MediaPresetsTest {

    @Test
    fun testEmulsionDisplayNameDelegation() {
        assertEquals("None", getEmulsionDisplayName(EmulsionArchetype.NONE))
        assertEquals("Rochester Portrait 400", getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_PORTRAIT400))
        assertEquals("Ashigara Chrome 50", getEmulsionDisplayName(EmulsionArchetype.ASHIGARA_CHROME50))
        assertEquals("Rochester Cinema 500", getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.INTACT))
        assertEquals("Rochester Cinema 500 (with halation)", getEmulsionDisplayName(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.STRIPPED))
    }

    @Test
    fun testEmulsionShortDisplayNameDelegation() {
        assertEquals("None", getEmulsionShortDisplayName(EmulsionArchetype.NONE))
        assertEquals("Portrait 400", getEmulsionShortDisplayName(EmulsionArchetype.ROCHESTER_PORTRAIT400))
        assertEquals("Chrome 50", getEmulsionShortDisplayName(EmulsionArchetype.ASHIGARA_CHROME50))
        assertEquals("Cinema 500", getEmulsionShortDisplayName(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.INTACT))
        assertEquals("Cinema 500 (Hal)", getEmulsionShortDisplayName(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.STRIPPED))
        assertEquals("Silver 400", getEmulsionShortDisplayName(EmulsionArchetype.MOBBERLEY_SILVER400))
    }

    @Test
    fun testPrintMediaDisplayNameDelegation() {
        assertEquals("None", getPrintMediaDisplayName(PrintMediaMode.NONE))
        assertEquals("Chromogenic Type-C (RA-4)", getPrintMediaDisplayName(PrintMediaMode.CHROMOGENIC_TYPE_C))
        assertEquals("Silver Dye Bleach", getPrintMediaDisplayName(PrintMediaMode.SILVER_DYE_BLEACH))
        assertEquals("Baryta Silver Gelatin", getPrintMediaDisplayName(PrintMediaMode.BARYTA_SILVER_GELATIN))
        assertEquals("Warmtone Chlorobromide", getPrintMediaDisplayName(PrintMediaMode.WARMTONE_CHLOROBROMIDE))
        assertEquals("Platinum / Palladium", getPrintMediaDisplayName(PrintMediaMode.PLATINUM_PALLADIUM))
        assertEquals("Historic Cyanotype", getPrintMediaDisplayName(PrintMediaMode.CYANOTYPE))
        assertEquals("Bamako Silver Contact", getPrintMediaDisplayName(PrintMediaMode.BAMAKO_SILVER_CONTACT))
    }

    @Test
    fun testFilmStockChoicesIntegrity() {
        assertFalse(FilmStockChoices.isEmpty())
        val strippedCinema = FilmStockChoices.find {
            it.archetype == EmulsionArchetype.ROCHESTER_CINEMA500 && it.remjet == RemjetBackingMode.STRIPPED
        }
        assertTrue("Stripped cinema stock must be present", strippedCinema != null)
        assertEquals("Rochester Cinema 500 (with halation)", strippedCinema?.displayName)

        // All 12 EmulsionArchetype entries must be exposed in FilmStockChoices
        val coveredArchetypes = FilmStockChoices.map { it.archetype }.toSet()
        assertEquals(EmulsionArchetype.entries.toSet(), coveredArchetypes)

        // DarkroomFilmStocks lists each archetype once without duplicating Rochester Cinema 500
        assertEquals(EmulsionArchetype.entries.size, DarkroomFilmStocks.size)
        assertEquals(EmulsionArchetype.entries.toSet(), DarkroomFilmStocks.toSet())
        assertEquals(1, DarkroomFilmStocks.count { it == EmulsionArchetype.ROCHESTER_CINEMA500 })
    }

    @Test
    fun testMonochromeDetectionAndFormatSelection() {
        assertFalse(isMonochromeMediaActive(EmulsionArchetype.NONE, PrintMediaMode.NONE))
        assertFalse(isMonochromeMediaActive(EmulsionArchetype.ROCHESTER_PORTRAIT400, PrintMediaMode.CHROMOGENIC_TYPE_C))
        assertTrue(isMonochromeMediaActive(EmulsionArchetype.MOBBERLEY_SILVER400, PrintMediaMode.NONE))
        assertTrue(isMonochromeMediaActive(EmulsionArchetype.LIGURIA_CINEMA80, PrintMediaMode.NONE))
        assertTrue(isMonochromeMediaActive(EmulsionArchetype.BAODING_SILVER100, PrintMediaMode.NONE))
        assertTrue(isMonochromeMediaActive(EmulsionArchetype.NONE, PrintMediaMode.BARYTA_SILVER_GELATIN))
        assertTrue(isMonochromeMediaActive(EmulsionArchetype.ROCHESTER_PORTRAIT400, PrintMediaMode.PLATINUM_PALLADIUM))

        // Instant diffusion only exposes sheet/instant formats
        val instantFormats = getSelectableEmulsionFormats(EmulsionArchetype.CAMBRIDGE_DIFFUSION100)
        assertEquals(
            listOf(EmulsionFormat.FORMAT35MM, EmulsionFormat.FORMAT120, EmulsionFormat.FORMAT4X5),
            instantFormats
        )
        assertEquals(5, getSelectableEmulsionFormats(EmulsionArchetype.ROCHESTER_PORTRAIT400).size)

        // Calibrated grain defaults match ANSI/ISO 10505 baselines
        assertEquals(0.55f to 0.45f, getCalibratedGrainDefaults(EmulsionArchetype.ASHIGARA_CHROME50))
        assertEquals(1.35f to 1.20f, getCalibratedGrainDefaults(EmulsionArchetype.MOBBERLEY_SILVER400))
    }
}
