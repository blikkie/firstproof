// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import FirstProofBridge
import FirstProofShaderTypes
@testable import FirstProofApp

@Suite("Shader Uniform Packing & Schema Slider Parity")
struct SharedCoreUniformSliderParityTests {

    private func defaultParams() -> UniformPackParamsRecord {
        UniformPackParamsRecord(
            imageAspect: 1.5,
            isLinearRaw: true,
            isOriginal: false,
            isCropToolActive: false,
            isIntermediate: false,
            lensCoefficients: nil,
            lutSize: 0.0,
            baselineSharpness: 1.0,
            edrHeadroom: 1.0,
            edrEnabled: false,
            hasGainMap: false,
            gainMapMin: 0.0,
            gainMapMax: 0.0,
            gainMapGamma: 1.0,
            gainMapCapacityMax: 0.0,
            asShotTemperature: 5500.0,
            asShotTint: 0.0,
            clippingOverlayActive: false,
            softProofEnabled: false,
            gamutWarningEnabled: false,
            proofIntent: .relativeColorimetric
        )
    }

    private func readFloat32(from bytes: Data, at byteOffset: Int) -> Float {
        bytes.withUnsafeBytes { raw in
            Float(bitPattern: UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: byteOffset, as: UInt32.self)))
        }
    }

    private func readInt32(from bytes: Data, at byteOffset: Int) -> Int32 {
        bytes.withUnsafeBytes { raw in
            Int32(littleEndian: raw.loadUnaligned(fromByteOffset: byteOffset, as: Int32.self))
        }
    }

    @Test("packEditUniformsBytes matches ShaderUniforms 368-byte Metal layout and SDR/intermediate invariants")
    func testPackedUniformsLayoutAndInvariants() {
        #expect(MemoryLayout<ShaderUniforms>.size == 368)
        #expect(MemoryLayout<ShaderUniforms>.stride == 368)

        var edits = defaultEditSettings()
        edits.exposure = 1.25
        edits.lensCorrectionEnabled = true

        let sdrBytes = packEditUniformsBytes(edits: edits, params: defaultParams())
        #expect(sdrBytes.count == 368)

        let exposureOffset = MemoryLayout<ShaderUniforms>.offset(of: \.exposure)!
        let lensOffset = MemoryLayout<ShaderUniforms>.offset(of: \.lensCorrectionEnabled)!
        let edrOffset = MemoryLayout<ShaderUniforms>.offset(of: \.edrEnabled)!
        let intermediateOffset = MemoryLayout<ShaderUniforms>.offset(of: \.isIntermediate)!

        #expect(abs(readFloat32(from: sdrBytes, at: exposureOffset) - 1.25) < 1e-5)
        #expect(readInt32(from: sdrBytes, at: lensOffset) == 1)
        #expect(readInt32(from: sdrBytes, at: edrOffset) == 0)
        #expect(readInt32(from: sdrBytes, at: intermediateOffset) == 0)

        var interParams = defaultParams()
        interParams.isIntermediate = true
        let interBytes = packEditUniformsBytes(edits: edits, params: interParams)
        #expect(interBytes.count == 368)
        #expect(readInt32(from: interBytes, at: intermediateOffset) == 1)
        #expect(readFloat32(from: interBytes, at: exposureOffset) == 0.0)
        #expect(readInt32(from: interBytes, at: lensOffset) == 0)
    }

    @Test("All schema.rs SliderSpecs round-trip normalized [0, 1] bounds and preserve mired/EV formatting")
    func testSchemaSliderRoundTripAndFormatting() {
        let specs = getAllSliderSpecs()
        #expect(!specs.isEmpty)

        for spec in specs {
            let minNorm = sliderValueToNorm(id: spec.id, value: spec.min)
            let maxNorm = sliderValueToNorm(id: spec.id, value: spec.max)
            let defNorm = sliderValueToNorm(id: spec.id, value: spec.`default`)

            #expect(abs(minNorm - 0.0) < 1e-6)
            #expect(abs(maxNorm - 1.0) < 1e-6)
            #expect(defNorm >= 0.0 && defNorm <= 1.0)

            let roundMin = sliderNormToValue(id: spec.id, norm: 0.0)
            let roundMax = sliderNormToValue(id: spec.id, norm: 1.0)
            let roundDef = sliderNormToValue(id: spec.id, norm: defNorm)

            #expect(abs(roundMin - spec.min) < 1e-3)
            #expect(abs(roundMax - spec.max) < 1e-3)
            #expect(abs(roundDef - spec.`default`) < 1e-2)
        }

        #expect(getSliderSpec(id: .temperature).name == "Temperature")
        let tempNorm5500 = sliderValueToNorm(id: .temperature, value: 5500.0)
        #expect(tempNorm5500 > 0.2 && tempNorm5500 < 0.9)
        #expect(sliderFormatValue(id: .temperature, value: 5500.0) == "5500 K")
        #expect(sliderFormatValue(id: .exposure, value: 1.0) == "+1.00 EV")
        #expect(sliderFormatValue(id: .cropAngle, value: -2.5) == "-2.5°")
    }
}
