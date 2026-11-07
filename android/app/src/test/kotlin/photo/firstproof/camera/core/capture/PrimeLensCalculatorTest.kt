package photo.firstproof.camera.core.capture

import org.junit.Assert.assertEquals
import org.junit.Test

class PrimeLensCalculatorTest {

    @Test
    fun testPixel11ProTripleCameraPrimes() {
        // Pixel 11 Pro:
        // Ultrawide (Physical 3): 2.02mm, ~13mm equiv (0.5x)
        // Main (Physical 2): 6.90mm, ~24mm equiv (1.0x)
        // Telephoto (Physical 4): 19.52mm, ~120mm equiv (5.0x)
        val lenses = listOf(
            PrimeLensCalculator.OpticalLens("3", 2.02f, 13.0f),
            PrimeLensCalculator.OpticalLens("2", 6.90f, 24.0f),
            PrimeLensCalculator.OpticalLens("4", 19.52f, 120.0f)
        )

        val primes = PrimeLensCalculator.computePrimes("0", lenses)
        val labels = primes.map { it.displayLabel }

        // Non-overlapping 2x crop rule:
        // 0.5x -> 2x crop is 1.0x (meets 1.0x main) -> excluded
        // 1.0x -> 2x crop is 2.0x (less than 5.0x tele) -> included (2x)
        // 5.0x -> terminal tele -> included (10x)
        assertEquals(listOf("0.5×", "1×", "2×", "5×", "10×"), labels)

        // Verify physical lens mapping and crop factors
        assertEquals("3", primes[0].physicalCameraId)
        assertEquals(1.0f, primes[0].inSensorCropFactor)

        assertEquals("2", primes[1].physicalCameraId)
        assertEquals(1.0f, primes[1].inSensorCropFactor)

        assertEquals("2", primes[2].physicalCameraId)
        assertEquals(2.0f, primes[2].inSensorCropFactor)

        assertEquals("4", primes[3].physicalCameraId)
        assertEquals(1.0f, primes[3].inSensorCropFactor)

        assertEquals("4", primes[4].physicalCameraId)
        assertEquals(2.0f, primes[4].inSensorCropFactor)
    }

    @Test
    fun testSamsungS24UltraQuadCameraPrimes() {
        // Samsung S24 Ultra:
        // Ultrawide: 13mm equiv (0.6x)
        // Main: 23mm equiv (1.0x)
        // Telephoto 1: 67mm equiv (3.0x)
        // Telephoto 2: 115mm equiv (5.0x)
        val lenses = listOf(
            PrimeLensCalculator.OpticalLens("uw", 2.2f, 13.0f),
            PrimeLensCalculator.OpticalLens("main", 6.3f, 23.0f),
            PrimeLensCalculator.OpticalLens("tele3", 9.5f, 67.0f),
            PrimeLensCalculator.OpticalLens("tele5", 19.0f, 115.0f)
        )

        val primes = PrimeLensCalculator.computePrimes("0", lenses)
        val labels = primes.map { it.displayLabel }

        // Non-overlapping 2x crop rule:
        // 0.6x -> 1.2x (>= 1.0x) -> excluded
        // 1.0x -> 2.0x (< 3.0x) -> included (2x)
        // 3.0x -> 6.0x (>= 5.0x) -> excluded
        // 5.0x -> terminal -> included (10x)
        assertEquals(listOf("0.6×", "1×", "2×", "3×", "5×", "10×"), labels)
    }

    @Test
    fun testDualCameraPhonePrimes() {
        // Dual camera: Ultrawide (13mm) + Main (26mm)
        val lenses = listOf(
            PrimeLensCalculator.OpticalLens("uw", 2.0f, 13.0f),
            PrimeLensCalculator.OpticalLens("main", 6.0f, 26.0f)
        )

        val primes = PrimeLensCalculator.computePrimes("0", lenses)
        val labels = primes.map { it.displayLabel }

        // 0.5x -> 1.0x (>= 1.0x) -> excluded
        // 1.0x -> terminal -> included (2x)
        assertEquals(listOf("0.5×", "1×", "2×"), labels)
    }

    @Test
    fun testSingleCameraPhonePrimes() {
        // Single camera: Main (26mm)
        val lenses = listOf(
            PrimeLensCalculator.OpticalLens("main", 6.0f, 26.0f)
        )

        val primes = PrimeLensCalculator.computePrimes("0", lenses)
        val labels = primes.map { it.displayLabel }

        // 1.0x -> terminal -> included (2x)
        assertEquals(listOf("1×", "2×"), labels)
    }

    @Test
    fun testFrontFacingCameraPrimes() {
        // Front selfie camera: 2.7mm, ~24mm equiv
        val lenses = listOf(
            PrimeLensCalculator.OpticalLens("front", 2.71f, 24.0f)
        )

        val primes = PrimeLensCalculator.computePrimes("1", lenses, isFrontFacing = true)
        val labels = primes.map { it.displayLabel }

        // Front camera gets 1x and terminal 2x crop
        assertEquals(listOf("1×", "2×"), labels)
    }
}
