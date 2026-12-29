import MetalKit

/// Draws one frame of him with the Mac app's shader. It travels as text (`Bruh.shader`) and is compiled when the app opens, as on the Mac.
nonisolated final class Renderer:Sendable {
    let device:MTLDevice
    private let queue:MTLCommandQueue
    private let pipeline:MTLRenderPipelineState
    /// The lyrics on his chest and the falling characters, which the phone does not draw.
    private nonisolated(unsafe) let blank:MTLTexture

    /// Off the main thread: it takes a moment the first time.
    static let shared = Task.detached(priority:.userInitiated) { try Renderer() }

    private init() throws {
        guard let gpu = MTLCreateSystemDefaultDevice(), let queue = gpu.makeCommandQueue(),
              let source = Bundle.main.url(forResource:"Bruh",withExtension:"shader"),
              let blank = gpu.makeTexture(descriptor:.texture2DDescriptor(pixelFormat:.rgba8Unorm,width:1,height:1,mipmapped:false)) else { throw CocoaError(.featureUnsupported) }
        let library = try gpu.makeLibrary(source:String(contentsOf:source,encoding:.utf8),options:nil)
        let spec = MTLRenderPipelineDescriptor()
        spec.vertexFunction = library.makeFunction(name:"vertexMain")
        spec.fragmentFunction = library.makeFunction(name:"fragmentMain")
        spec.colorAttachments[0].pixelFormat = .bgra8Unorm
        device = gpu; self.queue = queue; self.blank = blank
        pipeline = try gpu.makeRenderPipelineState(descriptor:spec)
    }

    func draw(_ values:[V],on drawable:CAMetalDrawable) {
        guard let buffer = encode(values,into:drawable.texture) else { return }
        buffer.present(drawable)
        buffer.commit()
    }

    /// One frame as a picture, for what does not move. It waits for the GPU: never from the main thread.
    func picture(_ values:[V],width:Int,height:Int) -> CGImage? {
        let spec = MTLTextureDescriptor.texture2DDescriptor(pixelFormat:.bgra8Unorm,width:width,height:height,mipmapped:false)
        spec.usage = .renderTarget
        spec.storageMode = .shared
        guard let texture = device.makeTexture(descriptor:spec), let buffer = encode(values,into:texture) else { return nil }
        buffer.commit()
        buffer.waitUntilCompleted()
        var bytes = [UInt8](repeating:0,count:width*height*4)
        texture.getBytes(&bytes,bytesPerRow:width*4,from:MTLRegionMake2D(0,0,width,height),mipmapLevel:0)
        guard let data = CGDataProvider(data:Data(bytes) as CFData) else { return nil }
        // Blue first and already multiplied by its alpha, as the layer on screen takes it.
        let info = CGBitmapInfo(rawValue:CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        return CGImage(width:width,height:height,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:width*4,space:CGColorSpaceCreateDeviceRGB(),bitmapInfo:info,provider:data,decode:nil,shouldInterpolate:true,intent:.defaultIntent)
    }

    private func encode(_ values:[V],into texture:MTLTexture) -> MTLCommandBuffer? {
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = texture
        pass.colorAttachments[0].loadAction = .dontCare
        pass.colorAttachments[0].storeAction = .store
        guard let buffer = queue.makeCommandBuffer(), let encoder = buffer.makeRenderCommandEncoder(descriptor:pass) else { return nil }
        encoder.setRenderPipelineState(pipeline)
        encoder.setFragmentTexture(blank,index:0)
        encoder.setFragmentTexture(blank,index:1)
        values.withUnsafeBytes { encoder.setFragmentBytes($0.baseAddress!,length:$0.count,index:0) }
        encoder.drawPrimitives(type:.triangle,vertexStart:0,vertexCount:3)
        encoder.endEncoding()
        return buffer
    }
}
