package photo.firstproof.camera.core.darkroom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.ui.main.FilmstripFilterPreset
import uniffi.firstproof_app_core.CanvasPoint
import uniffi.firstproof_app_core.LibraryPhotoItem
import uniffi.firstproof_core.DarkroomSessionHandle
import uniffi.firstproof_core.LibrarySessionHandle
import uniffi.firstproof_core.ViewportControllerHandle
import uniffi.firstproof_core.getSliderSpec
import uniffi.firstproof_core.sliderFormatValue
import uniffi.firstproof_core.sliderNormToValue
import uniffi.firstproof_core.sliderValueToNorm
import uniffi.firstproof_engine.AdjustmentId
import uniffi.firstproof_engine.CatalogSortOrder

/**
 * Verifies Android's UniFFI integration with shared `firstproof-app-core` controllers
 * and canonical `schema.rs` normalized `[0.0, 1.0]` slider metadata.
 */
class AndroidAppCoreParityTest {

    private val androidSliderIds = listOf(
        AdjustmentId.EXPOSURE,
        AdjustmentId.CONTRAST,
        AdjustmentId.HIGHLIGHTS,
        AdjustmentId.SHADOWS,
        AdjustmentId.WHITES,
        AdjustmentId.BLACKS,
        AdjustmentId.TEMPERATURE,
        AdjustmentId.TINT,
        AdjustmentId.VIBRANCE,
        AdjustmentId.SATURATION,
        AdjustmentId.DEEP_BLUE,
        AdjustmentId.FOLIAGE,
        AdjustmentId.SPLIT_TONING_SHADOW_HUE,
        AdjustmentId.SPLIT_TONING_SHADOW_SAT,
        AdjustmentId.SPLIT_TONING_HIGHLIGHT_HUE,
        AdjustmentId.SPLIT_TONING_HIGHLIGHT_SAT,
        AdjustmentId.SPLIT_TONING_BALANCE,
        AdjustmentId.SHARPENING_AMOUNT,
        AdjustmentId.SHARPENING_RADIUS,
        AdjustmentId.SHARPENING_MASKING,
        AdjustmentId.NOISE_REDUCTION,
        AdjustmentId.DEFRINGE_AMOUNT,
        AdjustmentId.EMULSION_EXPOSURE,
        AdjustmentId.GRAIN_SIZE,
        AdjustmentId.GRAIN_AMOUNT,
        AdjustmentId.PRINT_PAPER_GRADE,
        AdjustmentId.PRINT_PROCESS_DEPTH,
        AdjustmentId.CROP_ANGLE
    )

    @Test
    fun allAndroidSlidersRoundTripThroughCanonicalSchema() {
        assertEquals(28, androidSliderIds.size)
        for (id in androidSliderIds) {
            val spec = getSliderSpec(id)
            assertEquals("Boundary 0.0 -> min for $id", spec.min, sliderNormToValue(id, 0.0), 1e-3)
            assertEquals("Boundary 1.0 -> max for $id", spec.max, sliderNormToValue(id, 1.0), 1e-3)

            val defaultNorm = sliderValueToNorm(id, spec.default)
            assertTrue("Default norm in [0, 1] for $id", defaultNorm in 0.0..1.0)
            val roundTrip = sliderNormToValue(id, defaultNorm)
            assertEquals("Default round-trip for $id", spec.default, roundTrip, maxOf(spec.step, 1e-3))

            val formatted = sliderFormatValue(id, spec.default)
            assertTrue("Non-empty readout for $id", formatted.isNotBlank())
        }
    }

    @Test
    fun darkroomSessionHandleCoalescesScrubsAndHandlesUndoRedoAndReset() {
        val session = DarkroomSessionHandle()
        val baseline = DefaultEditSettings.create().copy(temperature = 5800.0f, tint = 12.0f)
        session.loadPhoto("IMG_001", baseline, 5800.0f, 12.0f)
        assertFalse(session.canUndo())
        assertFalse(session.canRedo())

        // Scrubbing exposure multiple ticks coalesces into a single undo entry.
        session.beginScrub(AdjustmentId.EXPOSURE)
        session.updateScrubNorm(AdjustmentId.EXPOSURE, 0.6)
        val finalScrub = session.updateScrubNorm(AdjustmentId.EXPOSURE, 0.75)
        assertEquals(finalScrub.edits.exposure, session.edits().exposure, 1e-4f)
        assertTrue(session.commitScrub())
        assertTrue(session.canUndo())
        assertFalse(session.canRedo())
        assertTrue(session.undoTitle()?.contains("Exposure") == true)

        // Resetting temperature returns to the photo's as-shot WB, not 5500K.
        val warmer = session.edits().copy(temperature = 7200.0f)
        assertTrue(session.commitEdits("Warm WB", warmer))
        val resetTemp = session.resetSlider(AdjustmentId.TEMPERATURE)
        assertNotNull(resetTemp)
        assertEquals(5800.0f, resetTemp!!.temperature, 1.0f)

        // Undo reverts WB reset -> Warm WB -> Exposure scrub -> baseline.
        assertNotNull(session.undo())
        assertEquals(7200.0f, session.edits().temperature, 1.0f)
        assertNotNull(session.undo())
        assertEquals(5800.0f, session.edits().temperature, 1.0f)
        assertNotNull(session.undo())
        assertEquals(0.0f, session.edits().exposure, 1e-4f)
        assertFalse(session.canUndo())
        assertTrue(session.canRedo())

        // Redo replays Exposure scrub cleanly.
        val redone = session.redo()
        assertNotNull(redone)
        assertEquals(finalScrub.edits.exposure, redone!!.exposure, 1e-4f)
    }

    @Test
    fun viewportControllerHandleSupportsLetterboxFitClampingAndHighZoom() {
        val ctrl = ViewportControllerHandle()
        val cam = ctrl.setCameraWithFit(
            zoomScale = 1.5,
            panX = 400.0,
            panY = 200.0,
            canvasW = 1000.0,
            canvasH = 1000.0,
            fitScaleX = 1.0,
            fitScaleY = 0.5,
            maxZoom = 40.0
        )
        assertEquals(1.5, cam.zoomScale, 1e-6)
        assertEquals(250.0, cam.panX, 1e-6)
        assertEquals(0.0, cam.panY, 1e-6)

        val deep = ctrl.applyPinchWithFit(
            zoomFactor = 40.0,
            panDx = 0.0,
            panDy = 0.0,
            anchor = CanvasPoint(500.0, 500.0),
            canvasW = 1000.0,
            canvasH = 1000.0,
            fitScaleX = 1.0,
            fitScaleY = 0.5,
            maxZoom = 40.0
        )
        assertEquals(40.0, deep.zoomScale, 1e-6)
    }

    @Test
    fun librarySessionHandleOrdersNewestFirstFiltersAndTracksCounts() {
        val lib = LibrarySessionHandle()
        lib.setSortOrder(CatalogSortOrder.DATE_NEWEST)

        fun item(name: String, ts: Long, rating: Int = 0, status: String = "none") = LibraryPhotoItem(
            path = "/dcim/$name",
            fileName = name,
            cameraMake = null,
            cameraModel = null,
            lensModel = null,
            focalLength = null,
            takenTime = ts,
            keywords = null,
            rating = rating,
            status = status,
            hasEdits = false,
            albumMemberships = emptyList(),
            isRaw = true,
            derivativeStem = null
        )

        lib.setPhotos(
            listOf(
                item("old.dng", 1000L, rating = 0, status = "reject"),
                item("mid.dng", 2000L, rating = 4, status = "pick"),
                item("new.dng", 3000L, rating = 5, status = "none")
            )
        )
        assertEquals(listOf("/dcim/new.dng", "/dcim/mid.dng", "/dcim/old.dng"), lib.visiblePaths())
        val counts = lib.sidebarCounts()
        assertEquals(3u, counts.total)
        assertEquals(1u, counts.picks)
        assertEquals(1u, counts.rejects)
        assertEquals(2, counts.rating1To5.sumOf { it.toInt() })

        lib.setFilter(FilmstripFilterPreset.PICKS.toLibraryFilter())
        assertEquals(listOf("/dcim/mid.dng"), lib.visiblePaths())

        lib.setFilter(FilmstripFilterPreset.RATED.toLibraryFilter())
        assertEquals(listOf("/dcim/new.dng", "/dcim/mid.dng"), lib.visiblePaths())

        lib.setFilter(FilmstripFilterPreset.REJECTS.toLibraryFilter())
        assertEquals(listOf("/dcim/old.dng"), lib.visiblePaths())

        // Rating update reflects in live counts immediately.
        lib.applyBatchStatusToPaths(listOf("/dcim/new.dng"), "pick")
        assertEquals(2u, lib.sidebarCounts().picks)
    }
}
