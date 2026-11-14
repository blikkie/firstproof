package photo.firstproof.camera.core.capture

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.CameraService.RawResolutionPreference
import photo.firstproof.camera.core.capture.CameraService.SensorResolutionInfo

class SensorResolutionInfoTest {

    @Test
    fun test12MpNativeSensorResolution() {
        val info = SensorResolutionInfo(
            binnedWidth = 4032,
            binnedHeight = 3024, // 12.19 MP
            fullWidth = null,
            fullHeight = null,
            activePreference = RawResolutionPreference.OPTIMIZED_BINNED
        )

        assertFalse(info.isFullSensorAvailable)
        assertEquals(4032, info.activeWidth)
        assertEquals(3024, info.activeHeight)
        assertEquals("12.2 MP", info.activeLabel)
        assertEquals("12.2 MP", info.binnedLabel)
        assertEquals(null, info.fullLabel)
    }

    @Test
    fun test50MpQuadBayerSensorResolution() {
        val info = SensorResolutionInfo(
            binnedWidth = 4080,
            binnedHeight = 3072, // 12.53 MP
            fullWidth = 8160,
            fullHeight = 6144,   // 50.13 MP
            activePreference = RawResolutionPreference.OPTIMIZED_BINNED
        )

        assertTrue(info.isFullSensorAvailable)
        assertEquals(4080, info.activeWidth)
        assertEquals(3072, info.activeHeight)
        assertEquals("12.5 MP", info.activeLabel)
        assertEquals("12.5 MP", info.binnedLabel)
        assertEquals("50.1 MP", info.fullLabel)

        // Switch to full sensor
        val fullInfo = info.copy(activePreference = RawResolutionPreference.FULL_SENSOR)
        assertEquals(8160, fullInfo.activeWidth)
        assertEquals(6144, fullInfo.activeHeight)
        assertEquals("50.1 MP", fullInfo.activeLabel)
        assertEquals("12.5 MP", fullInfo.binnedLabel)
        assertEquals("50.1 MP", fullInfo.fullLabel)
    }

    @Test
    fun test200MpSensorResolution() {
        val info = SensorResolutionInfo(
            binnedWidth = 4064,
            binnedHeight = 3048,  // 12.39 MP
            fullWidth = 16320,
            fullHeight = 12240,   // 199.76 MP -> 200 MP
            activePreference = RawResolutionPreference.FULL_SENSOR
        )

        assertTrue(info.isFullSensorAvailable)
        assertEquals(16320, info.activeWidth)
        assertEquals(12240, info.activeHeight)
        assertEquals("199.8 MP", info.activeLabel)
    }

    @Test
    fun testIntegerRoundingFormatting() {
        val info = SensorResolutionInfo(
            binnedWidth = 4000,
            binnedHeight = 3000, // Exactly 12.0 MP
            fullWidth = null,
            fullHeight = null
        )

        assertEquals("12 MP", info.activeLabel)
    }
}
