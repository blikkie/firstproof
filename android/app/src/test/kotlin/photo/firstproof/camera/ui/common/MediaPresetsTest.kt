package photo.firstproof.camera.ui.common

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.firstproof_engine.EmulsionArchetype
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
    }
}
