package photo.firstproof.camera.core.exposure

import photo.firstproof.camera.core.capture.CameraService.ExposureMode

/**
 * Solves photographic exposure priority modes (AUTO, S, Sv, M) and dynamic floating parameters.
 */
object ExposureModeSolver {

    /**
     * Determines the active photographic exposure mode based on manual override states.
     *
     * - Both manual: MANUAL ("M")
     * - Shutter locked only: SHUTTER_PRIORITY ("S")
     * - ISO locked only: ISO_PRIORITY ("Sv")
     * - Neither locked: AUTO_PROGRAM ("AUTO")
     */
    fun determineExposureMode(isManualShutter: Boolean, isManualIso: Boolean): ExposureMode = when {
        isManualShutter && isManualIso -> ExposureMode.MANUAL
        isManualShutter -> ExposureMode.SHUTTER_PRIORITY
        isManualIso -> ExposureMode.ISO_PRIORITY
        else -> ExposureMode.AUTO_PROGRAM
    }
}
