package photo.firstproof.camera.ui.main

import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.darkroom.CropOverlayMath
import photo.firstproof.camera.core.darkroom.NormalizedCropRect
import photo.firstproof.camera.core.darkroom.ToneCurveChannel
import photo.firstproof.camera.core.darkroom.ToneCurveLutPacker
import photo.firstproof.camera.ui.common.getCalibratedGrainDefaults
import uniffi.firstproof_core.AutoAdjustments
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_core.computeEvHistogram
import uniffi.firstproof_core.computeEvHistogramActive
import uniffi.firstproof_core.getWhiteBalancePresetValues
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.EmulsionGrainMode
import uniffi.firstproof_engine.EvHistogramRecord
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.WhiteBalancePreset
import uniffi.firstproof_engine.WhiteBalanceResult

/**
 * Pure, framework-free darkroom edit state reducers testable directly on the JVM.
 */
object DarkroomEditsReducer {

        fun applyAutoAdjustmentsToEdits(edits: EditSettings, adj: AutoAdjustments): EditSettings {
            return edits.copy(
                `exposure` = adj.exposure,
                `contrast` = adj.contrast,
                `highlights` = adj.highlights,
                `shadows` = adj.shadows
            )
        }

        fun applyWhiteBalanceResultToEdits(edits: EditSettings, wb: WhiteBalanceResult): EditSettings {
            return edits.copy(
                `temperature` = wb.temperature,
                `tint` = wb.tint
            )
        }

        fun applyWhiteBalancePresetToEdits(
            edits: EditSettings,
            preset: WhiteBalancePreset,
            asShotTemp: Float,
            asShotTint: Float
        ): EditSettings {
            if (preset == WhiteBalancePreset.AS_SHOT) {
                return edits.copy(
                    `temperature` = asShotTemp,
                    `tint` = asShotTint
                )
            }
            val values = getWhiteBalancePresetValues(preset) ?: return edits
            return edits.copy(
                `temperature` = values.temperature.toFloat(),
                `tint` = values.tint.toFloat()
            )
        }

        fun applyEmulsionSelectionToEdits(
            edits: EditSettings,
            archetype: EmulsionArchetype,
            remjet: RemjetBackingMode = RemjetBackingMode.INTACT
        ): EditSettings {
            val stockChanged = edits.emulsionArchetype != archetype
            val (grainSize, grainAmount) = if (stockChanged && archetype != EmulsionArchetype.NONE) {
                getCalibratedGrainDefaults(archetype)
            } else {
                edits.grainSize to edits.grainAmount
            }
            val normalizedFormat = if (
                archetype == EmulsionArchetype.CAMBRIDGE_DIFFUSION100 &&
                (edits.emulsionFormat == EmulsionFormat.SUPER8 || edits.emulsionFormat == EmulsionFormat.FORMAT16MM)
            ) {
                EmulsionFormat.FORMAT35MM
            } else {
                edits.emulsionFormat
            }
            return edits.copy(
                `emulsionArchetype` = archetype,
                `remjetBacking` = remjet,
                `emulsionFormat` = normalizedFormat,
                `grainSize` = grainSize,
                `grainAmount` = grainAmount
            )
        }

        fun applyGrainToggleToEdits(edits: EditSettings, enabled: Boolean): EditSettings {
            val mode = if (enabled) EmulsionGrainMode.SEED_FROM_SENSOR else EmulsionGrainMode.OFF
            if (enabled &&
                edits.emulsionArchetype != EmulsionArchetype.NONE &&
                edits.grainSize == 1.0f &&
                edits.grainAmount == 1.0f
            ) {
                val (defaultSize, defaultAmount) = getCalibratedGrainDefaults(edits.emulsionArchetype)
                return edits.copy(
                    `emulsionGrainMode` = mode,
                    `grainSize` = defaultSize,
                    `grainAmount` = defaultAmount
                )
            }
            return edits.copy(`emulsionGrainMode` = mode)
        }

        fun applySplitToningToEdits(
            edits: EditSettings,
            shadowHue: Float = edits.splitToningShadowHue,
            shadowSat: Float = edits.splitToningShadowSat,
            highlightHue: Float = edits.splitToningHighlightHue,
            highlightSat: Float = edits.splitToningHighlightSat,
            balance: Float = edits.splitToningBalance
        ): EditSettings {
            return edits.copy(
                `splitToningShadowHue` = shadowHue.coerceIn(0.0f, 360.0f),
                `splitToningShadowSat` = shadowSat.coerceIn(0.0f, 100.0f),
                `splitToningHighlightHue` = highlightHue.coerceIn(0.0f, 360.0f),
                `splitToningHighlightSat` = highlightSat.coerceIn(0.0f, 100.0f),
                `splitToningBalance` = balance.coerceIn(-100.0f, 100.0f)
            )
        }

        fun resetSplitToningOnEdits(edits: EditSettings): EditSettings {
            val defaults = DefaultEditSettings.create()
            return edits.copy(
                `splitToningShadowHue` = defaults.splitToningShadowHue,
                `splitToningShadowSat` = defaults.splitToningShadowSat,
                `splitToningHighlightHue` = defaults.splitToningHighlightHue,
                `splitToningHighlightSat` = defaults.splitToningHighlightSat,
                `splitToningBalance` = defaults.splitToningBalance
            )
        }

        fun resetToneCurveChannelOnEdits(
            edits: EditSettings,
            channel: ToneCurveChannel
        ): EditSettings {
            val linear = ToneCurveLutPacker.linearChannel()
            return edits.copy(
                `curves` = ToneCurveLutPacker.withChannelPoints(edits.curves, channel, linear)
            )
        }

        fun resetAllToneCurvesOnEdits(edits: EditSettings): EditSettings {
            return edits.copy(`curves` = DefaultEditSettings.createDefaultToneCurves())
        }

        fun applyCropRectToEdits(edits: EditSettings, sensorCrop: NormalizedCropRect): EditSettings {
            val left = sensorCrop.left.coerceIn(0.0f, 1.0f - CropOverlayMath.MIN_CROP_SIZE)
            val top = sensorCrop.top.coerceIn(0.0f, 1.0f - CropOverlayMath.MIN_CROP_SIZE)
            val right = sensorCrop.right.coerceIn(left + CropOverlayMath.MIN_CROP_SIZE, 1.0f)
            val bottom = sensorCrop.bottom.coerceIn(top + CropOverlayMath.MIN_CROP_SIZE, 1.0f)
            return edits.copy(
                `cropLeft` = left,
                `cropTop` = top,
                `cropRight` = right,
                `cropBottom` = bottom
            )
        }

        fun applyStraightenAngleToEdits(edits: EditSettings, angleDegrees: Float): EditSettings {
            return edits.copy(`cropAngle` = angleDegrees.coerceIn(-45.0f, 45.0f))
        }

        fun toggleCropConstrainOnEdits(edits: EditSettings): EditSettings {
            return edits.copy(`cropConstrain` = !edits.cropConstrain)
        }

        fun rotateClockwiseOnEdits(edits: EditSettings): EditSettings {
            val next = ((edits.rotation + 90) % 360 + 360) % 360
            return edits.copy(`rotation` = next)
        }

        fun rotateCounterClockwiseOnEdits(edits: EditSettings): EditSettings {
            val next = ((edits.rotation + 270) % 360 + 360) % 360
            return edits.copy(`rotation` = next)
        }

        fun toggleFlipHorizontalOnEdits(edits: EditSettings): EditSettings {
            return edits.copy(`flipHorizontal` = !edits.flipHorizontal)
        }

        fun toggleFlipVerticalOnEdits(edits: EditSettings): EditSettings {
            return edits.copy(`flipVertical` = !edits.flipVertical)
        }

        fun applyCropAspectPresetToEdits(
            edits: EditSettings,
            preset: CropAspectRatioPreset,
            texWidth: Int,
            texHeight: Int
        ): EditSettings {
            if (preset == CropAspectRatioPreset.FREEFORM) return edits
            val displayAspect = CropOverlayMath.displayAspectRatio(texWidth, texHeight, edits.rotation)
            val sensorCrop = NormalizedCropRect(edits.cropLeft, edits.cropTop, edits.cropRight, edits.cropBottom)
            val displayCrop = CropOverlayMath.sensorToDisplay(
                sensorCrop,
                edits.rotation,
                edits.flipHorizontal,
                edits.flipVertical
            )
            val targetRatio = CropOverlayMath.resolveTargetDisplayRatio(preset, displayCrop, displayAspect)
                ?: return edits
            val fittedDisplay = CropOverlayMath.fitDisplayCropToAspect(displayCrop, targetRatio, displayAspect)
            val updatedSensor = CropOverlayMath.displayToSensor(
                fittedDisplay,
                edits.rotation,
                edits.flipHorizontal,
                edits.flipVertical
            )
            return applyCropRectToEdits(edits, updatedSensor)
        }

        fun flipCropOrientationOnEdits(
            edits: EditSettings,
            texWidth: Int,
            texHeight: Int
        ): EditSettings {
            val displayAspect = CropOverlayMath.displayAspectRatio(texWidth, texHeight, edits.rotation)
            val sensorCrop = NormalizedCropRect(edits.cropLeft, edits.cropTop, edits.cropRight, edits.cropBottom)
            val displayCrop = CropOverlayMath.sensorToDisplay(
                sensorCrop,
                edits.rotation,
                edits.flipHorizontal,
                edits.flipVertical
            )
            val flippedDisplay = CropOverlayMath.flipDisplayCropOrientation(displayCrop, displayAspect)
            val updatedSensor = CropOverlayMath.displayToSensor(
                flippedDisplay,
                edits.rotation,
                edits.flipHorizontal,
                edits.flipVertical
            )
            return applyCropRectToEdits(edits, updatedSensor)
        }

        fun resetCropAndGeometryOnEdits(edits: EditSettings): EditSettings {
            return edits.copy(
                `cropLeft` = 0.0f,
                `cropTop` = 0.0f,
                `cropRight` = 1.0f,
                `cropBottom` = 1.0f,
                `cropAngle` = 0.0f,
                `cropConstrain` = true
            )
        }

        fun computeHistogramForEdits(
            edits: EditSettings,
            cachedRec: RawPreviewRecord? = null
        ): EvHistogramRecord? {
            return computeEvHistogramActive(
                exposure = edits.exposure,
                contrast = edits.contrast,
                highlights = edits.highlights,
                shadows = edits.shadows,
                whites = edits.whites,
                blacks = edits.blacks,
                cropLeft = edits.cropLeft,
                cropTop = edits.cropTop,
                cropRight = edits.cropRight,
                cropBottom = edits.cropBottom,
                lensCorrectionEnabled = edits.lensCorrectionEnabled,
                tcaCorrectionEnabled = edits.tcaCorrectionEnabled,
                vignettingCorrectionEnabled = edits.vignettingCorrectionEnabled,
                vignettingK1 = 0.0f,
                vignettingK2 = 0.0f,
                vignettingK3 = 0.0f
            ) ?: cachedRec?.let { rec ->
                computeEvHistogram(
                    width = rec.width,
                    height = rec.height,
                    data = rec.data,
                    exposure = edits.exposure,
                    contrast = edits.contrast,
                    highlights = edits.highlights,
                    shadows = edits.shadows,
                    whites = edits.whites,
                    blacks = edits.blacks,
                    cropLeft = edits.cropLeft,
                    cropTop = edits.cropTop,
                    cropRight = edits.cropRight,
                    cropBottom = edits.cropBottom,
                    lensCorrectionEnabled = edits.lensCorrectionEnabled,
                    tcaCorrectionEnabled = edits.tcaCorrectionEnabled,
                    vignettingCorrectionEnabled = edits.vignettingCorrectionEnabled,
                    vignettingK1 = 0.0f,
                    vignettingK2 = 0.0f,
                    vignettingK3 = 0.0f
                )
            }
        }

    fun shouldReloadSelection(resolvedStem: String?, loadedStem: String?): Boolean {
        return resolvedStem != null && resolvedStem != loadedStem
    }
}
