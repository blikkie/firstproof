package photo.firstproof.camera.core.location

import org.junit.Assert.assertEquals
import org.junit.Test

class LocationServiceTest {

    @Test
    fun testToExifDmsStringConvertsCorrectly() {
        // San Francisco: 37.774929
        val dmsStr = LocationService.toExifDmsString(37.774929)
        // 37 degrees, 46 minutes, 29.7444 seconds = 29744 / 1000
        assertEquals("37/1,46/1,29744/1000", dmsStr)

        val zeroDms = LocationService.toExifDmsString(0.0)
        assertEquals("0/1,0/1,0/1000", zeroDms)

        val negativeDms = LocationService.toExifDmsString(-122.419416)
        // 122 degrees, 25 minutes, 9.8976 seconds = 9897 / 1000
        assertEquals("122/1,25/1,9897/1000", negativeDms)
    }

    @Test
    fun testLatitudeAndLongitudeReference() {
        assertEquals("N", LocationService.getLatitudeRef(37.7749))
        assertEquals("S", LocationService.getLatitudeRef(-33.8688))
        assertEquals("E", LocationService.getLongitudeRef(151.2093))
        assertEquals("W", LocationService.getLongitudeRef(-122.4194))
    }
}
