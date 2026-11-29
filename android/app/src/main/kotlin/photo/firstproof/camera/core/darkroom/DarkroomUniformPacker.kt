package photo.firstproof.camera.core.darkroom

import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.RemjetBackingMode
import java.nio.ByteBuffer

/**
 * Packs [EditSettings] into a canonical 368-byte std140 uniform buffer object
 * matching First Proof's WebGL2 and WebGPU darkroom pipeline (Story 4.8 / types.wgsl).
 *
 * 92 fields * 4 bytes = 368 bytes (23 * 16-byte alignment vectors).
 */
object DarkroomUniformPacker {

    fun pack(
        buffer: ByteBuffer,
        edits: EditSettings,
        texWidth: Int = 1920,
        texHeight: Int = 1080,
        isOriginal: Boolean = false,
        isLinearRaw: Boolean = false,
        isIntermediate: Boolean = false,
        cropModeActive: Boolean = false,
        hasMasterCurve: Boolean = false,
        hasRgbCurves: Boolean = false,
        clippingOverlayActive: Boolean = false,
        softProofEnabled: Boolean = false,
        gamutWarningEnabled: Boolean = false,
        proofIntent: Int = 0,
        asShotTemperature: Float = 5500.0f,
        asShotTint: Float = 0.0f,
        lensCoefficients: LensCorrectionCoefficientsRecord? = null
    ) {
        buffer.clear()

        val lc = lensCoefficients
        val hasDistortion = lc?.hasDistortion == true
        val hasTca = lc?.hasTca == true
        val hasVignetting = lc?.hasVignetting == true

        // 0..13: Basic tone & geometry
        buffer.putFloat(edits.exposure)                                          // 0: exposure
        buffer.putFloat(edits.temperature)                                       // 1: temperature
        buffer.putFloat(edits.tint)                                              // 2: tint
        buffer.putFloat(edits.contrast)                                          // 3: contrast
        buffer.putFloat(edits.highlights)                                        // 4: highlights
        buffer.putFloat(edits.shadows)                                           // 5: shadows
        buffer.putFloat(edits.whites)                                            // 6: whites
        buffer.putFloat(edits.blacks)                                            // 7: blacks
        buffer.putFloat(edits.vibrance)                                          // 8: vibrance
        buffer.putFloat(edits.saturation)                                        // 9: saturation
        buffer.putFloat(edits.deepBlue)                                          // 10: deepBlue
        buffer.putFloat(edits.foliage)                                           // 11: foliage
        buffer.putFloat((edits.cropAngle * Math.PI / 180.0).toFloat())           // 12: straightenAngle (radians)
        buffer.putFloat(texWidth.toFloat() / maxOf(texHeight, 1).toFloat())     // 13: aspectRatio

        // 14..24: Lens distortion, original peek & linear intake
        buffer.putInt(if (edits.lensCorrectionEnabled && hasDistortion) 1 else 0) // 14: lensCorrectionEnabled
        val isPtLens = hasDistortion && lc.distortionModel.equals("ptlens", ignoreCase = true)
        buffer.putInt(if (isPtLens) 1 else 0)                                    // 15: distortionModel (0 = Brown-Conrady, 1 = PTLens)
        buffer.putFloat(if (hasDistortion) lc.distortion.getOrElse(0) { 0.0f } else 0.0f) // 16: k1
        buffer.putFloat(if (hasDistortion) lc.distortion.getOrElse(1) { 0.0f } else 0.0f) // 17: k2
        buffer.putFloat(if (hasDistortion) lc.distortion.getOrElse(2) { 0.0f } else 0.0f) // 18: k3
        buffer.putFloat(if (hasDistortion) lc.distortion.getOrElse(3) { 0.0f } else 0.0f) // 19: k4
        buffer.putFloat(if (isOriginal) 1.0f else 0.0f)                          // 20: isOriginal
        buffer.putInt(if (isLinearRaw) 1 else 0)                                 // 21: isLinearRaw
        buffer.putInt(0)                                                         // 22: lutEnabled
        buffer.putFloat(0.0f)                                                    // 23: lutIntensity
        buffer.putFloat(0.0f)                                                    // 24: lutSize

        // 25..34: Sharpening, noise & baseline sharpness
        buffer.putFloat(edits.sharpeningAmount)                                  // 25: sharpeningAmount
        buffer.putFloat(edits.sharpeningRadius)                                  // 26: sharpeningRadius
        buffer.putFloat(edits.sharpeningMasking)                                 // 27: sharpeningMasking
        buffer.putFloat(edits.noiseReduction)                                    // 28: noiseReduction
        buffer.putFloat(1.0f)                                                    // 29: baselineSharpness

        // 30..42: Crop, perspective, curves flags & EDR
        buffer.putFloat(edits.cropLeft)                                          // 30: cropLeft
        buffer.putFloat(edits.cropTop)                                           // 31: cropTop
        buffer.putFloat(edits.cropRight)                                         // 32: cropRight
        buffer.putFloat(edits.cropBottom)                                        // 33: cropBottom
        buffer.putFloat(edits.perspectiveVertical)                               // 34: perspectiveVertical
        buffer.putFloat(edits.perspectiveHorizontal)                             // 35: perspectiveHorizontal
        buffer.putInt(if (edits.cropConstrain) 1 else 0)                         // 36: cropConstrain
        buffer.putInt(if (cropModeActive) 1 else 0)                              // 37: cropModeActive
        buffer.putInt(if (hasMasterCurve || hasRgbCurves) 1 else 0)              // 38: hasCurves
        buffer.putInt(if (hasMasterCurve) 1 else 0)                              // 39: hasMasterCurve
        buffer.putInt(if (hasRgbCurves) 1 else 0)                                // 40: hasRgbCurves
        buffer.putFloat(1.0f)                                                    // 41: edrHeadroom
        buffer.putInt(0)                                                         // 42: edrEnabled

        // 43..47: Gain map
        buffer.putInt(0)                                                         // 43: hasGainMap
        buffer.putFloat(0.0f)                                                    // 44: gainMapMin
        buffer.putFloat(1.0f)                                                    // 45: gainMapMax
        buffer.putFloat(1.0f)                                                    // 46: gainMapGamma
        buffer.putFloat(1.0f)                                                    // 47: gainMapCapacityMax

        // 48..55: Emulsion, format, push/pull, grain & intermediate bypass
        buffer.putInt(edits.emulsionArchetype.ordinal)                           // 48: emulsionArchetype
        buffer.putInt(edits.emulsionFormat.ordinal)                              // 49: emulsionFormat
        buffer.putFloat(edits.emulsionExposure)                                  // 50: emulsionExposure
        buffer.putInt(edits.emulsionGrainMode.ordinal)                           // 51: emulsionGrainMode
        buffer.putFloat(edits.grainScale)                                        // 52: grainScale
        buffer.putFloat(edits.grainSize)                                         // 53: grainSize
        buffer.putFloat(edits.grainAmount)                                       // 54: grainAmount
        buffer.putInt(if (isIntermediate) 1 else 0)                              // 55: isIntermediate (1 = bypass filmic if baked proof JPEG)

        // 56..65: Split toning & print media
        buffer.putFloat(edits.splitToningShadowHue)                              // 56: splitToningShadowHue
        buffer.putFloat(edits.splitToningShadowSat)                              // 57: splitToningShadowSat
        buffer.putFloat(edits.splitToningHighlightHue)                           // 58: splitToningHighlightHue
        buffer.putFloat(edits.splitToningHighlightSat)                           // 59: splitToningHighlightSat
        buffer.putFloat(edits.splitToningBalance)                                // 60: splitToningBalance
        buffer.putInt(edits.printMedia.ordinal)                                  // 61: printMediaMode
        buffer.putInt(edits.enlargerFilter.ordinal)                              // 62: enlargerFilterMode
        buffer.putFloat(edits.printPaperGrade)                                   // 63: printPaperGrade
        buffer.putFloat(edits.printBaseWarmth)                                   // 64: printBaseWarmth
        buffer.putFloat(edits.printProcessDepth)                                 // 65: printProcessDepth

        // 66..74: Halation, rotation & as-shot WB
        val halationMode = if (edits.remjetBacking == RemjetBackingMode.STRIPPED && edits.emulsionArchetype == EmulsionArchetype.ROCHESTER_CINEMA500) 1 else 0
        buffer.putInt(halationMode)                                              // 66: halationMode
        buffer.putInt(((edits.rotation % 360) + 360) % 360)                      // 67: rotation
        buffer.putFloat(asShotTemperature)                                       // 68: asShotTemperature
        buffer.putFloat(asShotTint)                                              // 69: asShotTint

        // 70..83: Chromatic aberration (TCA), defringe & zebra
        buffer.putInt(if (hasTca) 1 else 0)                                      // 70: hasTca
        buffer.putFloat(if (hasTca) lc.tca.getOrElse(0) { 1.0f } else 1.0f)    // 71: tcaVr
        buffer.putFloat(if (hasTca) lc.tca.getOrElse(1) { 1.0f } else 1.0f)    // 72: tcaVb
        buffer.putFloat(if (hasTca) lc.tca.getOrElse(2) { 0.0f } else 0.0f)    // 73: tcaBr
        buffer.putFloat(if (hasTca) lc.tca.getOrElse(3) { 0.0f } else 0.0f)    // 74: tcaBb
        buffer.putFloat(if (hasTca) lc.tca.getOrElse(4) { 0.0f } else 0.0f)    // 75: tcaCr
        buffer.putFloat(if (hasTca) lc.tca.getOrElse(5) { 0.0f } else 0.0f)    // 76: tcaCb
        buffer.putFloat(edits.defringeAmount)                                    // 77: defringeAmount
        buffer.putInt(if (edits.tcaCorrectionEnabled) 1 else 0)                  // 78: tcaCorrectionEnabled
        buffer.putInt(if (clippingOverlayActive) 1 else 0)                       // 79: clippingOverlayActive

        // 80..85: Optical vignetting
        buffer.putInt(if (edits.vignettingCorrectionEnabled) 1 else 0)           // 80: vignettingCorrectionEnabled
        buffer.putInt(if (hasVignetting) 1 else 0)                               // 81: hasVignetting
        buffer.putFloat(if (hasVignetting) lc.vignetting.getOrElse(0) { 0.0f } else 0.0f) // 82: vignettingK1
        buffer.putFloat(if (hasVignetting) lc.vignetting.getOrElse(1) { 0.0f } else 0.0f) // 83: vignettingK2
        buffer.putFloat(if (hasVignetting) lc.vignetting.getOrElse(2) { 0.0f } else 0.0f) // 84: vignettingK3
        buffer.putFloat(if (hasVignetting) lc.vignetting.getOrElse(3) { 0.0f } else 0.0f) // 85: vignettingK4

        // 86..91: Soft proofing & std140 16-byte alignment pads
        buffer.putInt(if (softProofEnabled) 1 else 0)                            // 86: softProofEnabled
        buffer.putInt(if (gamutWarningEnabled) 1 else 0)                         // 87: gamutWarningEnabled
        buffer.putInt(proofIntent)                                               // 88: proofIntent
        buffer.putFloat(0.0f)                                                    // 89: pad0
        buffer.putFloat(0.0f)                                                    // 90: pad1
        buffer.putFloat(0.0f)                                                    // 91: pad2

        buffer.flip()
    }
}
