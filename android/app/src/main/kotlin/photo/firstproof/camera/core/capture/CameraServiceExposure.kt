package photo.firstproof.camera.core.capture

import android.media.Image

import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CaptureRequest
import kotlin.math.roundToInt
import photo.firstproof.camera.core.capture.CameraService.*


internal fun CameraService.applyExposureSettings(builder: CaptureRequest.Builder) {
    val state = _uiState.value
    when (state.exposureMode) {
        ExposureMode.AUTO_PROGRAM -> {
            builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
            builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON)
            builder.set(CaptureRequest.CONTROL_AE_LOCK, state.isAeLocked)

            // Exposure compensation (in steps)
            val chars = activeCharacteristics
            val range = chars?.get(CameraCharacteristics.CONTROL_AE_COMPENSATION_RANGE)
            val step = chars?.get(CameraCharacteristics.CONTROL_AE_COMPENSATION_STEP)
            if (range != null && step != null && step.toFloat() > 0f) {
                val steps = (state.exposureCompensationEv / step.toFloat()).toInt()
                    .coerceIn(range.lower, range.upper)
                builder.set(CaptureRequest.CONTROL_AE_EXPOSURE_COMPENSATION, steps)
            }
        }
        ExposureMode.SHUTTER_PRIORITY -> {
            builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
            builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
            builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, state.manualExposureTimeNanos)
            builder.set(CaptureRequest.SENSOR_SENSITIVITY, dynamicIso)
        }
        ExposureMode.ISO_PRIORITY -> {
            builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
            builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
            builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, dynamicExposureTimeNanos)
            builder.set(CaptureRequest.SENSOR_SENSITIVITY, state.manualIso)
        }
        ExposureMode.MANUAL -> {
            builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
            builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
            builder.set(CaptureRequest.SENSOR_SENSITIVITY, state.manualIso)
            builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, state.manualExposureTimeNanos)
        }
    }

    // 3A AF & AE Metering Regions & Manual Focus
    val maxAf = activeCharacteristics?.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AF) ?: 0
    val maxAe = activeCharacteristics?.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AE) ?: 0

    val regionsAf = activeAfRegions ?: (if (state.isFacePriorityEnabled) faceAfRegions else null)
    val regionsAe = activeAeRegions ?: (if (state.isFacePriorityEnabled) faceAeRegions else null)

    if (state.isManualFocus) {
        builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_OFF)
        builder.set(CaptureRequest.LENS_FOCUS_DISTANCE, state.manualFocusDistanceDiopters)
    } else if (activeAfRegions != null && maxAf > 0) {
        builder.set(CaptureRequest.CONTROL_AF_REGIONS, activeAfRegions)
        builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_AUTO)
    } else if (state.isAfLocked) {
        builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_AUTO)
        builder.set(CaptureRequest.CONTROL_AF_TRIGGER, CaptureRequest.CONTROL_AF_TRIGGER_IDLE)
    } else if (regionsAf != null && maxAf > 0) {
        builder.set(CaptureRequest.CONTROL_AF_REGIONS, regionsAf)
        builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
    } else {
        builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
    }

    // Apply AE regions based on metering mode and face priority:
    if (state.meteringMode == photo.firstproof.camera.core.exposure.MeteringMode.SPOT && maxAe > 0) {
        val crop = getCurrentCropRegion()
        val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
        val isFront = state.isFrontFacing
        val spotX = state.focusPoint?.normalizedX ?: 0.5f
        val spotY = state.focusPoint?.normalizedY ?: 0.5f
        val spotRect = FocusMeteringCalculator.calculateMeteringRectangle(
            normalizedX = spotX,
            normalizedY = spotY,
            cropRegion = crop,
            sensorOrientation = sensorRot,
            isFrontFacing = isFront,
            boxSizePercent = 0.08f,
            weight = 1000
        )
        builder.set(CaptureRequest.CONTROL_AE_REGIONS, arrayOf(spotRect))
    } else if (state.meteringMode == photo.firstproof.camera.core.exposure.MeteringMode.CENTER_WEIGHTED && maxAe > 0) {
        val crop = getCurrentCropRegion()
        val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
        val isFront = state.isFrontFacing
        val centerRect = FocusMeteringCalculator.calculateMeteringRectangle(
            normalizedX = 0.5f,
            normalizedY = 0.5f,
            cropRegion = crop,
            sensorOrientation = sensorRot,
            isFrontFacing = isFront,
            boxSizePercent = 0.35f,
            weight = 1000
        )
        builder.set(CaptureRequest.CONTROL_AE_REGIONS, arrayOf(centerRect))
    } else if (regionsAe != null && maxAe > 0) {
        builder.set(CaptureRequest.CONTROL_AE_REGIONS, regionsAe)
    }

    // White Balance Mode & Manual Kelvin
    if (state.isManualWb) {
        builder.set(CaptureRequest.CONTROL_AWB_MODE, CaptureRequest.CONTROL_AWB_MODE_OFF)
        builder.set(CaptureRequest.COLOR_CORRECTION_MODE, CaptureRequest.COLOR_CORRECTION_MODE_TRANSFORM_MATRIX)
        val gains = CameraService.kelvinToRggbGains(state.manualKelvin, lastAwbGains)
        builder.set(CaptureRequest.COLOR_CORRECTION_GAINS, gains)
        val transform = lastColorTransform
            ?: activeCharacteristics?.get(CameraCharacteristics.SENSOR_COLOR_TRANSFORM1)
            ?: CameraService.defaultIdentityColorTransform
        builder.set(CaptureRequest.COLOR_CORRECTION_TRANSFORM, transform)
    } else {
        builder.set(CaptureRequest.CONTROL_AWB_MODE, CaptureRequest.CONTROL_AWB_MODE_AUTO)
    }

    // Hardware face hints:
    // When STATISTICS_FACE_DETECT_MODE is active, Android Camera2 HALs may override or ignore
    // CONTROL_AE_REGIONS and CONTROL_AF_REGIONS in favor of the driver's internal face detector.
    // Because we use ML Kit for stable on-device tracking, keeping this OFF ensures the ISP
    // strictly honors faceAeRegions and faceAfRegions.
    builder.set(CaptureRequest.STATISTICS_FACE_DETECT_MODE, CaptureRequest.STATISTICS_FACE_DETECT_MODE_OFF)
}

fun CameraService.setExposureCompensation(ev: Float) {
    val clamped = ev.coerceIn(-3.0f, 3.0f)
    _uiState.value = _uiState.value.copy(exposureCompensationEv = clamped)
    startRepeatingPreview()
}

/**
 * Toggles exposure modes or applies a target mode.
 */
fun CameraService.setExposureMode(mode: ExposureMode) {
    when (mode) {
        ExposureMode.AUTO_PROGRAM -> {
            _uiState.value = _uiState.value.copy(
                isManualShutter = false,
                isManualIso = false,
                exposureMode = ExposureMode.AUTO_PROGRAM
            )
        }
        ExposureMode.SHUTTER_PRIORITY -> {
            _uiState.value = _uiState.value.copy(
                isManualShutter = true,
                isManualIso = false,
                exposureMode = ExposureMode.SHUTTER_PRIORITY
            )
        }
        ExposureMode.ISO_PRIORITY -> {
            _uiState.value = _uiState.value.copy(
                isManualShutter = false,
                isManualIso = true,
                exposureMode = ExposureMode.ISO_PRIORITY
            )
        }
        ExposureMode.MANUAL -> {
            _uiState.value = _uiState.value.copy(
                isManualShutter = true,
                isManualIso = true,
                manualExposureTimeNanos = _uiState.value.lastMeasuredExposureTimeNanos,
                manualIso = _uiState.value.lastMeasuredIso,
                exposureMode = ExposureMode.MANUAL
            )
        }
    }
    startRepeatingPreview()
}

/**
 * Sets manual ISO and shutter speed (Full Manual).
 */
fun CameraService.setManualExposure(iso: Int, exposureTimeNanos: Long) {
    _uiState.value = _uiState.value.copy(
        isManualShutter = true,
        isManualIso = true,
        manualIso = iso,
        manualExposureTimeNanos = exposureTimeNanos,
        exposureMode = ExposureMode.MANUAL
    )
    startRepeatingPreview()
}

/**
 * Sets manual shutter speed. If ISO is currently auto, preserves dynamic auto ISO (Shutter Priority).
 */
fun CameraService.setManualShutterSpeed(nanos: Long) {
    val lastExp = _uiState.value.lastMeasuredExposureTimeNanos.coerceAtLeast(1_000_000L)
    val lastIso = _uiState.value.lastMeasuredIso.coerceIn(50, 12800)
    if (!_uiState.value.isManualIso) {
        val targetIso = ((lastIso.toDouble() * lastExp.toDouble()) / nanos.toDouble()).roundToInt()
        val isoRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)
        val minIso = isoRange?.lower ?: 50
        val maxIso = isoRange?.upper ?: 12800
        dynamicIso = targetIso.coerceIn(minIso, maxIso)
        _uiState.value = _uiState.value.copy(
            isManualShutter = true,
            manualExposureTimeNanos = nanos,
            lastMeasuredIso = dynamicIso,
            exposureMode = CameraService.determineExposureMode(true, false)
        )
    } else {
        _uiState.value = _uiState.value.copy(
            isManualShutter = true,
            manualExposureTimeNanos = nanos,
            exposureMode = CameraService.determineExposureMode(true, true)
        )
    }
    startRepeatingPreview()
}

/**
 * Restores automatic shutter speed.
 */
fun CameraService.setAutoShutter() {
    _uiState.value = _uiState.value.copy(
        isManualShutter = false,
        exposureMode = CameraService.determineExposureMode(false, _uiState.value.isManualIso)
    )
    startRepeatingPreview()
}

/**
 * Sets manual ISO. If shutter is currently auto, preserves dynamic auto shutter speed (ISO Priority).
 */
fun CameraService.setManualIso(iso: Int) {
    val lastExp = _uiState.value.lastMeasuredExposureTimeNanos.coerceAtLeast(1_000_000L)
    val lastIso = _uiState.value.lastMeasuredIso.coerceIn(50, 12800)
    if (!_uiState.value.isManualShutter) {
        val targetExp = ((lastExp.toDouble() * lastIso.toDouble()) / iso.toDouble()).toLong()
        val expRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)
        val minExp = expRange?.lower ?: (1_000_000_000L / 32000L)
        val maxExp = expRange?.upper ?: 30_000_000_000L
        dynamicExposureTimeNanos = targetExp.coerceIn(minExp, maxExp)
        _uiState.value = _uiState.value.copy(
            isManualIso = true,
            manualIso = iso,
            lastMeasuredExposureTimeNanos = dynamicExposureTimeNanos,
            exposureMode = CameraService.determineExposureMode(false, true)
        )
    } else {
        _uiState.value = _uiState.value.copy(
            isManualIso = true,
            manualIso = iso,
            exposureMode = CameraService.determineExposureMode(true, true)
        )
    }
    startRepeatingPreview()
}

/**
 * Restores automatic ISO sensitivity.
 */
fun CameraService.setAutoIso() {
    _uiState.value = _uiState.value.copy(
        isManualIso = false,
        exposureMode = CameraService.determineExposureMode(_uiState.value.isManualShutter, false)
    )
    startRepeatingPreview()
}

/**
 * Sets manual focus distance (in diopters, 0.0f = infinity).
 */
fun CameraService.setManualFocus(isManual: Boolean, distanceDiopters: Float = _uiState.value.manualFocusDistanceDiopters) {
    val clamped = distanceDiopters.coerceIn(0.0f, _uiState.value.minFocusDistanceDiopters)
    _uiState.value = _uiState.value.copy(
        isManualFocus = isManual,
        manualFocusDistanceDiopters = clamped,
        focusPoint = if (isManual) null else _uiState.value.focusPoint
    )
    if (isManual) {
        tapResetRunnable?.let { backgroundHandler?.removeCallbacks(it) }
        tapResetRunnable = null
        activeAfRegions = null
    }
    startRepeatingPreview()
}

/**
 * Sets manual White Balance in Kelvin (2000K to 20000K on Perceptual Mired scale).
 */
fun CameraService.setManualWb(isManual: Boolean, kelvin: Int = _uiState.value.manualKelvin) {
    val clamped = kelvin.coerceIn(2000, 20000)
    _uiState.value = _uiState.value.copy(
        isManualWb = isManual,
        manualKelvin = clamped
    )
    startRepeatingPreview()
}

/**
 * Cycles through the available [MeteringMode]s (MULTI_ZONE -> CENTER_WEIGHTED -> SPOT -> HIGHLIGHT_WEIGHTED).
 */
fun CameraService.cycleMeteringMode() {
    val current = _uiState.value.meteringMode
    val values = photo.firstproof.camera.core.exposure.MeteringMode.entries
    val next = values[(current.ordinal + 1) % values.size]
    setMeteringMode(next)
}

/**
 * Sets the active [MeteringMode].
 */
fun CameraService.setMeteringMode(mode: photo.firstproof.camera.core.exposure.MeteringMode) {
    if (_uiState.value.meteringMode == mode) return
    _uiState.value = _uiState.value.copy(meteringMode = mode)
    startRepeatingPreview()
}

/**
 * Toggles AE Lock.
 */
fun CameraService.toggleAeLock() {
    val newLocked = !_uiState.value.isAeLocked
    _uiState.value = _uiState.value.copy(isAeLocked = newLocked)
    startRepeatingPreview()
}

/**
 * Toggles AF Lock.
 */
fun CameraService.toggleAfLock() {
    val newLocked = !_uiState.value.isAfLocked
    _uiState.value = _uiState.value.copy(isAfLocked = newLocked)
    startRepeatingPreview()
}

/**
 * Toggles both continuous AE and AF Lock together (typical camera half-press / AE-L/AF-L lock).
 */
fun CameraService.toggleAeAfLock() {
    val currentlyLocked = _uiState.value.isAeLocked || _uiState.value.isAfLocked
    val newLocked = !currentlyLocked
    _uiState.value = _uiState.value.copy(
        isAeLocked = newLocked,
        isAfLocked = newLocked
    )
    startRepeatingPreview()
}

internal fun CameraService.processDynamicExposure(image: Image, state: CameraUiState) {
    val now = System.currentTimeMillis()
    if (now - lastDynamicExposureUpdateTime < 150L) return

    val yPlane = try {
        image.planes[0]
    } catch (e: Exception) {
        null
    } ?: return

    val buffer = yPlane.buffer
    val rowStride = yPlane.rowStride
    val pixelStride = yPlane.pixelStride
    val w = image.width
    val h = image.height

    val startX = (w * 0.20).toInt()
    val endX = (w * 0.80).toInt()
    val startY = (h * 0.20).toInt()
    val endY = (h * 0.80).toInt()
    val stepX = maxOf(1, (endX - startX) / 20)
    val stepY = maxOf(1, (endY - startY) / 20)

    var sum = 0L
    var count = 0
    for (y in startY until endY step stepY) {
        val rowOffset = y * rowStride
        for (x in startX until endX step stepX) {
            val p = buffer.get(rowOffset + x * pixelStride).toInt() and 0xFF
            sum += p
            count++
        }
    }
    if (count == 0) return
    val currentLuma = sum.toFloat() / count.toFloat()

    // 18% standard middle grey in perceptual sRGB is ~118/255.
    val evFactor = Math.pow(2.0, state.exposureCompensationEv.toDouble() / 2.5).toFloat()
    val targetLuma = (118f * evFactor).coerceIn(30f, 220f)

    // Deadband threshold: if within ~8% of target luminance, hold steady
    val diff = currentLuma - targetLuma
    if (kotlin.math.abs(diff) < 9.0f) {
        return
    }

    val ratio = (targetLuma / maxOf(1.0f, currentLuma)).coerceIn(0.5f, 2.0f)
    val damping = 0.35f
    var dampedRatio = 1.0f + (ratio - 1.0f) * damping

    // If Highlight-Weighted ETTR is active, modulate dampedRatio by the ETTR adjustment ratio
    // to strictly anchor the 99.5th percentile highlights below sensor non-linearity ceiling
    if (state.meteringMode == photo.firstproof.camera.core.exposure.MeteringMode.HIGHLIGHT_WEIGHTED) {
        val ettrRatio = state.zoneSystemTelemetry?.ettrAdjustmentRatio ?: 1.0f
        dampedRatio *= ettrRatio
    }

    when (state.exposureMode) {
        ExposureMode.SHUTTER_PRIORITY -> {
            val isoRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)
            val minIso = isoRange?.lower ?: 50
            val maxIso = isoRange?.upper ?: 12800
            val newIso = (dynamicIso * dampedRatio).roundToInt().coerceIn(minIso, maxIso)
            if (newIso != dynamicIso) {
                dynamicIso = newIso
                lastDynamicExposureUpdateTime = now
                _uiState.value = _uiState.value.copy(lastMeasuredIso = newIso)
                backgroundHandler?.post { startRepeatingPreview() }
            }
        }
        ExposureMode.ISO_PRIORITY -> {
            val expRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)
            val minExp = expRange?.lower ?: (1_000_000_000L / 32000L)
            val maxExp = expRange?.upper ?: 30_000_000_000L
            val newExp = (dynamicExposureTimeNanos * dampedRatio).toLong().coerceIn(minExp, maxExp)
            if (newExp != dynamicExposureTimeNanos) {
                dynamicExposureTimeNanos = newExp
                lastDynamicExposureUpdateTime = now
                _uiState.value = _uiState.value.copy(lastMeasuredExposureTimeNanos = newExp)
                backgroundHandler?.post { startRepeatingPreview() }
            }
        }
        else -> {}
    }
}

