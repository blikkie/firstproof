import Foundation
import Metal
import AppKit
import FirstProofBridge

extension MetalRenderer {
    public struct UniformStateSnapshot {
        let edits: EditSettings
        let params: UniformPackParamsRecord
        let bytes: Data
        let rotationDegrees: Int
        let flipHorizontal: Bool
        let flipVertical: Bool
    }

    public func captureUniformState() -> UniformStateSnapshot {
        UniformStateSnapshot(
            edits: lastEdits,
            params: lastPackParams,
            bytes: packedUniformBytes,
            rotationDegrees: rotationDegrees,
            flipHorizontal: flipHorizontal,
            flipVertical: flipVertical
        )
    }

    public func restoreUniformState(_ snapshot: UniformStateSnapshot) {
        lastEdits = snapshot.edits
        lastPackParams = snapshot.params
        packedUniformBytes = snapshot.bytes
        rotationDegrees = snapshot.rotationDegrees
        flipHorizontal = snapshot.flipHorizontal
        flipVertical = snapshot.flipVertical
        if lastCurves != snapshot.edits.curves {
            lastCurves = snapshot.edits.curves
            updateCurves(curves: snapshot.edits.curves)
        }
    }

    func repackUniforms() {
        packedUniformBytes = packEditUniformsBytes(edits: lastEdits, params: lastPackParams)
    }

    // MARK: - Centralized Uniforms & Geometry Update
    public func updateUniforms(
        from edits: EditSettings,
        imageAspect: Float,
        isLinearRaw: Bool,
        isOriginal: Bool = false,
        isCropToolActive: Bool = false,
        lensCorrectionEnabled: Bool = true,
        tcaCorrectionEnabled: Bool = true,
        vignettingCorrectionEnabled: Bool = true,
        lensCoefficients: LensCorrectionCoefficientsRecord? = nil,
        edrHeadroom: Float = 1.0,
        edrEnabled: Bool = false,
        isIntermediate: Bool = false,
        baselineSharpness: Float = 1.0,
        asShotTemperature: Float = 5500.0,
        asShotTint: Float = 0.0,
        clippingOverlayActive: Bool = false,
        softProofEnabled: Bool = false,
        gamutWarningEnabled: Bool = false,
        proofIntent: ProofIntent = .relativeColorimetric
    ) {
        var effectiveEdits = edits
        effectiveEdits.lensCorrectionEnabled = lensCorrectionEnabled
        effectiveEdits.tcaCorrectionEnabled = tcaCorrectionEnabled
        effectiveEdits.vignettingCorrectionEnabled = vignettingCorrectionEnabled
        self.lastEdits = effectiveEdits

        let engineLens: LensCorrectionCoefficients? = lensCoefficients.map { coeff in
            LensCorrectionCoefficients(
                matchedModel: coeff.matchedModel,
                distortion: coeff.distortion,
                tca: coeff.tca,
                vignetting: coeff.vignetting,
                distortionModel: coeff.distortionModel,
                hasDistortion: coeff.hasDistortion,
                hasTca: coeff.hasTca,
                hasVignetting: coeff.hasVignetting
            )
        }

        lastPackParams = UniformPackParamsRecord(
            imageAspect: imageAspect,
            isLinearRaw: isLinearRaw,
            isOriginal: isOriginal,
            isCropToolActive: isCropToolActive,
            isIntermediate: isIntermediate,
            lensCoefficients: engineLens,
            lutSize: lastPackParams.lutSize,
            baselineSharpness: baselineSharpness,
            edrHeadroom: edrHeadroom,
            edrEnabled: edrEnabled,
            hasGainMap: lastPackParams.hasGainMap,
            gainMapMin: lastPackParams.gainMapMin,
            gainMapMax: lastPackParams.gainMapMax,
            gainMapGamma: lastPackParams.gainMapGamma,
            gainMapCapacityMax: lastPackParams.gainMapCapacityMax,
            asShotTemperature: asShotTemperature,
            asShotTint: asShotTint,
            clippingOverlayActive: clippingOverlayActive,
            softProofEnabled: softProofEnabled,
            gamutWarningEnabled: gamutWarningEnabled,
            proofIntent: proofIntent
        )
        repackUniforms()

        self.rotationDegrees = Int(edits.rotation)
        self.flipHorizontal = edits.flipHorizontal
        self.flipVertical = edits.flipVertical

        if lastCurves != edits.curves {
            lastCurves = edits.curves
            updateCurves(curves: edits.curves)
        }
    }

    // MARK: - Hit-Testing
    public func normalizedTextureCoordinates(atNDC pt: CGPoint) -> CGPoint? {
        let x = Float(pt.x)
        let y = Float(pt.y)
        let (left, right, top, bottom) = lastQuadBounds
        guard x >= left, x <= right, y >= bottom, y <= top else { return nil }

        let uQuad = (x - left) / max(right - left, 1e-6)
        let vQuad = (top - y) / max(top - bottom, 1e-6)

        let (tl, tr, bl, br) = lastQuadUVs
        let uvTop = (1.0 - uQuad) * tl + uQuad * tr
        let uvBottom = (1.0 - uQuad) * bl + uQuad * br
        let uv = (1.0 - vQuad) * uvTop + vQuad * uvBottom

        return CGPoint(x: CGFloat(min(max(uv.x, 0.0), 1.0)), y: CGFloat(min(max(uv.y, 0.0), 1.0)))
    }
}
