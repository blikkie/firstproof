import Foundation
import Metal
import MetalKit
import AppKit
import FirstProofBridge
import FirstProofShaderTypes

extension MetalRenderer {
    // MARK: - Offscreen Real-Time Thumbnail Snapshot
    public func renderThumbnailSnapshot(maxDimension: CGFloat = 320) -> NSImage? {
        guard let texture = currentTexture,
              let pipelineState = pipelineState else {
            return nil
        }
        
        let origW = texture.width
        let origH = texture.height
        guard origW > 0, origH > 0 else { return nil }
        
        let isOrthogonal = (rotationDegrees == 90 || rotationDegrees == 270)
        let cropWFrac = max(CGFloat(lastEdits.cropRight - lastEdits.cropLeft), 0.01)
        let cropHFrac = max(CGFloat(lastEdits.cropBottom - lastEdits.cropTop), 0.01)
        let effectiveOrigW = CGFloat(origW) * cropWFrac
        let effectiveOrigH = CGFloat(origH) * cropHFrac
        let dispW = isOrthogonal ? effectiveOrigH : effectiveOrigW
        let dispH = isOrthogonal ? effectiveOrigW : effectiveOrigH
        
        let targetW: Int
        let targetH: Int
        if dispW >= dispH {
            targetW = Int(maxDimension)
            targetH = max(Int((CGFloat(dispH) * maxDimension / CGFloat(dispW)).rounded()), 1)
        } else {
            targetH = Int(maxDimension)
            targetW = max(Int((CGFloat(dispW) * maxDimension / CGFloat(dispH)).rounded()), 1)
        }
        
        let desc = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .bgra8Unorm,
            width: targetW,
            height: targetH,
            mipmapped: false
        )
        desc.usage = [.renderTarget, .shaderRead]
        desc.storageMode = .shared
        
        guard let offscreenTexture = device.makeTexture(descriptor: desc) else { return nil }
        
        let uvs = Self.calculateQuadUVs(
            rotationDegrees: rotationDegrees,
            flipHorizontal: flipHorizontal,
            flipVertical: flipVertical
        )
        
        let vertices: [Vertex] = [
            Vertex(position: SIMD2<Float>(-1.0,  1.0), texCoord: uvs.tl),
            Vertex(position: SIMD2<Float>( 1.0,  1.0), texCoord: uvs.tr),
            Vertex(position: SIMD2<Float>(-1.0, -1.0), texCoord: uvs.bl),
            Vertex(position: SIMD2<Float>( 1.0, -1.0), texCoord: uvs.br),
        ]
        
        guard let quadBuffer = device.makeBuffer(
            bytes: vertices,
            length: vertices.count * MemoryLayout<Vertex>.size,
            options: .storageModeShared
        ) else { return nil }
        
        var thumbParams = self.lastPackParams
        thumbParams.isOriginal = false
        thumbParams.isCropToolActive = false
        thumbParams.imageAspect = Float(origW) / Float(origH)
        thumbParams.edrEnabled = false
        thumbParams.edrHeadroom = 1.0
        let thumbBytes = packEditUniformsBytes(edits: self.lastEdits, params: thumbParams)

        guard let thumbUniformsBuffer = thumbBytes.withUnsafeBytes({ raw in
            guard let base = raw.baseAddress else { return nil as MTLBuffer? }
            return device.makeBuffer(
                bytes: base,
                length: thumbBytes.count,
                options: .storageModeShared
            )
        }) else { return nil }
        
        let passDesc = MTLRenderPassDescriptor()
        passDesc.colorAttachments[0].texture = offscreenTexture
        passDesc.colorAttachments[0].loadAction = .clear
        passDesc.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 1)
        passDesc.colorAttachments[0].storeAction = .store
        
        guard let commandBuffer = commandQueue.makeCommandBuffer(),
              let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: passDesc) else {
            return nil
        }
        
        let pState = thumbnailPipelineState ?? pipelineState
        encoder.setRenderPipelineState(pState)
        encoder.setVertexBuffer(quadBuffer, offset: 0, index: 0)
        encoder.setVertexBuffer(thumbUniformsBuffer, offset: 0, index: 1)
        
        encoder.setFragmentTexture(texture, index: 0)
        encoder.setFragmentSamplerState(samplerState, index: 0)
        let activeLut = lutTexture ?? defaultLutTexture
        encoder.setFragmentTexture(activeLut, index: 1)
        encoder.setFragmentSamplerState(lutSamplerState ?? samplerState, index: 1)
        let activeMaster = curveMasterTexture ?? defaultCurveMasterTexture
        let activeRgb = curveRgbTexture ?? defaultCurveRgbTexture
        encoder.setFragmentTexture(activeMaster, index: 2)
        encoder.setFragmentTexture(activeRgb, index: 3)
        encoder.setFragmentSamplerState(curveSamplerState ?? samplerState, index: 2)
        let activeGainMap = gainMapTexture ?? defaultGainMapTexture
        encoder.setFragmentTexture(activeGainMap, index: 4)
        encoder.setFragmentSamplerState(gainMapSamplerState ?? samplerState, index: 3)
        let activeProof = proofLutTexture ?? defaultProofLutTexture
        encoder.setFragmentTexture(activeProof, index: 5)
        encoder.setFragmentSamplerState(proofSamplerState ?? samplerState, index: 4)
        encoder.setFragmentBuffer(thumbUniformsBuffer, offset: 0, index: 1)
        
        encoder.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
        encoder.endEncoding()
        
        commandBuffer.commit()
        commandBuffer.waitUntilCompleted()
        
        let bytesPerRow = targetW * 4
        var rawBytes = [UInt8](repeating: 0, count: bytesPerRow * targetH)
        rawBytes.withUnsafeMutableBytes { ptr in
            offscreenTexture.getBytes(
                ptr.baseAddress!,
                bytesPerRow: bytesPerRow,
                from: MTLRegionMake2D(0, 0, targetW, targetH),
                mipmapLevel: 0
            )
        }
        
        guard let provider = CGDataProvider(data: Data(rawBytes) as CFData) else { return nil }
        guard let cgImg = CGImage(
            width: targetW,
            height: targetH,
            bitsPerComponent: 8,
            bitsPerPixel: 32,
            bytesPerRow: bytesPerRow,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue),
            provider: provider,
            decode: nil,
            shouldInterpolate: true,
            intent: .defaultIntent
        ) else { return nil }
        
        return NSImage(cgImage: cgImg, size: NSSize(width: targetW, height: targetH))
    }
}
