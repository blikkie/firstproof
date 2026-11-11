package photo.firstproof.camera.core.capture

import android.media.ExifInterface
import android.view.Surface
import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceSensorGeometryTest {

    @Test
    fun test35MmEquivalentCalculation() {
        // Pixel 11 Pro Main: 6.90mm on 9.8mm x 7.3mm sensor (diag ~12.22mm)
        // 6.90 * 43.2666 / 12.22 = 24.43mm
        val equivMain = DeviceSensorGeometry.resolve35MmEquivalent(6.90f, 9.8f, 7.3f)
        assertEquals(24.43f, equivMain, 0.2f)

        // Pixel 11 Pro Tele: 19.52mm on 6.4mm x 4.8mm sensor (diag ~8.0mm)
        // 19.52 * 43.2666 / 8.0 = 105.57mm
        val equivTele = DeviceSensorGeometry.resolve35MmEquivalent(19.52f, 6.4f, 4.8f)
        assertEquals(105.5f, equivTele, 0.5f)
    }

    @Test
    fun testExifOrientationRearVsFront() {
        // Rear sensor: sensorOrientation=90, portrait (0 deg)
        val rear0 = DeviceSensorGeometry.computeExifOrientation(90, isFrontFacing = false, deviceDegrees = 0)
        assertEquals(ExifInterface.ORIENTATION_ROTATE_90, rear0)

        // Rear sensor: sensorOrientation=90, landscape-left (90 deg)
        val rear90 = DeviceSensorGeometry.computeExifOrientation(90, isFrontFacing = false, deviceDegrees = 90)
        assertEquals(ExifInterface.ORIENTATION_NORMAL, rear90)

        // Front sensor: sensorOrientation=270, portrait (0 deg)
        val front0 = DeviceSensorGeometry.computeExifOrientation(270, isFrontFacing = true, deviceDegrees = 0)
        assertEquals(ExifInterface.ORIENTATION_ROTATE_270, front0)

        // Front sensor: sensorOrientation=270, landscape-left (90 deg)
        val front90 = DeviceSensorGeometry.computeExifOrientation(270, isFrontFacing = true, deviceDegrees = 90)
        assertEquals(ExifInterface.ORIENTATION_NORMAL, front90)
    }

    @Test
    fun testCropInsetCalculation() {
        assertEquals(0.0f, DeviceSensorGeometry.computeCropInset(1.0f), 1e-4f)
        // 2x in-sensor center crop: (1 - 0.5) / 2 = 0.25
        assertEquals(0.25f, DeviceSensorGeometry.computeCropInset(2.0f), 1e-4f)
    }

    @Test
    fun testOrientationSensorToDegrees() {
        // Unknown / flat orientation preserves fallback
        assertEquals(90, DeviceSensorGeometry.orientationSensorToDegrees(-1, fallbackDegrees = 90))
        assertEquals(0, DeviceSensorGeometry.orientationSensorToDegrees(-1, fallbackDegrees = 0))

        // Cardinal orientations
        assertEquals(0, DeviceSensorGeometry.orientationSensorToDegrees(0))
        assertEquals(0, DeviceSensorGeometry.orientationSensorToDegrees(355))
        assertEquals(0, DeviceSensorGeometry.orientationSensorToDegrees(15))

        assertEquals(270, DeviceSensorGeometry.orientationSensorToDegrees(90))
        assertEquals(270, DeviceSensorGeometry.orientationSensorToDegrees(80))
        assertEquals(270, DeviceSensorGeometry.orientationSensorToDegrees(100))

        assertEquals(180, DeviceSensorGeometry.orientationSensorToDegrees(180))
        assertEquals(180, DeviceSensorGeometry.orientationSensorToDegrees(170))
        assertEquals(180, DeviceSensorGeometry.orientationSensorToDegrees(190))

        assertEquals(90, DeviceSensorGeometry.orientationSensorToDegrees(270))
        assertEquals(90, DeviceSensorGeometry.orientationSensorToDegrees(260))
        assertEquals(90, DeviceSensorGeometry.orientationSensorToDegrees(280))
    }
}
