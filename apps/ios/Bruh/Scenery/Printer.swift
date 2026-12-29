import MetalKit
import SwiftUI

/// One printed background: which, in what light and for how much of the screen.
nonisolated struct Print:Hashable, Sendable {
    let kind:Int, still:Bool, aside:Double, dark:Bool, calm:Bool, haze:UInt32
    /// In pixels.
    let wide:Int, tall:Int
    /// The shape of the sheets the computer prints: the phone sees a window on one of them.
    static let ratio = 1.6
    /// How much of the sheet is seen, across and down.
    let crop:SIMD2<Float>
    /// Pixels to a point.
    let scale:Double

    init(land:Land,dark:Bool,calm:Bool,points:CGSize,display:Double) {
        kind = Gallery.numbers[land.key] ?? 0; still = land.still; aside = land.aside; self.dark = dark; self.calm = calm; haze = land.haze(dark:dark)
        // A whole point for each grain of a gradient: finer than that, a screen this dense blends them and the paper looks smooth.
        // The scenes have lines, which want more.
        scale = still ? 1 : min(display,2)
        wide = Int((points.width*scale).rounded()); tall = Int((points.height*scale).rounded())
        let height = max(points.height,points.width/Self.ratio,1)
        crop = SIMD2(Float(points.width/(height*Self.ratio)),Float(points.height/height))
    }
    var shift:Float { Float(aside)*(1-crop.x) }
}

/// What the shader is told, in the order of `Look` in `scenes_tools.wgsl`.
nonisolated struct Look {
    var size:SIMD2<Float>, kind:UInt32, dark:UInt32, front:UInt32, time:Float
    var crop:SIMD2<Float>, straight:UInt32 = 0, shift:Float, calm:UInt32, haze:UInt32
    init(_ sheet:Print,wide:Int,tall:Int,front:Bool,time:Float) {
        size = SIMD2(Float(wide),Float(tall)); kind = UInt32(sheet.kind); dark = sheet.dark ? 1 : 0; self.front = front ? 1 : 0; self.time = time
        crop = sheet.crop; shift = sheet.shift; calm = sheet.calm ? 1 : 0; haze = sheet.haze
    }
}

/// The ways of drawing, prepared once and away from the main thread.
nonisolated struct Plates:@unchecked Sendable {
    let device:MTLDevice, queue:MTLCommandQueue
    let far:MTLRenderPipelineState, over:MTLRenderPipelineState, life:MTLRenderPipelineState
    /// The moment at which what is alive begins, and the one of the still sheets.
    static let start:Float = 40
    static let made = Task.detached(priority:.userInitiated) { () throws -> Plates in
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue(), let source = Gallery.file("metal").flatMap({ String(data:$0,encoding:.utf8) }) else { throw CocoaError(.featureUnsupported) }
        let library = try device.makeLibrary(source:source,options:nil)
        func plate(_ fragment:String,over:Bool) throws -> MTLRenderPipelineState {
            let spec = MTLRenderPipelineDescriptor()
            spec.vertexFunction = library.makeFunction(name:"scene_vertex"); spec.fragmentFunction = library.makeFunction(name:fragment)
            let paint = spec.colorAttachments[0]!
            paint.pixelFormat = .bgra8Unorm
            if over {
                paint.isBlendingEnabled = true
                paint.sourceRGBBlendFactor = .one; paint.sourceAlphaBlendFactor = .one
                paint.destinationRGBBlendFactor = .oneMinusSourceAlpha; paint.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            }
            return try device.makeRenderPipelineState(descriptor:spec)
        }
        return Plates(device:device,queue:queue,far:try plate("scene_fragment",over:false),over:try plate("scene_fragment",over:true),life:try plate("life_fragment",over:false))
    }
    func draw(_ encoder:MTLRenderCommandEncoder,_ plate:MTLRenderPipelineState,_ look:Look) {
        var look = look
        encoder.setRenderPipelineState(plate)
        encoder.setFragmentBytes(&look,length:MemoryLayout<Look>.stride,index:0)
        encoder.drawPrimitives(type:.triangle,vertexStart:0,vertexCount:3)
    }
}

/// Prints the still sheets, each once: the home, a chat and a sheet over them share the same one.
enum Printer {
    private static let done:NSCache<Box,CGImage> = { let one = NSCache<Box,CGImage>(); one.totalCostLimit = 48*1024*1024; return one }()
    private static var under = [Print:Task<CGImage?,Never>]()
    nonisolated private final class Box:NSObject {
        let sheet:Print
        init(_ sheet:Print) { self.sheet = sheet }
        override var hash:Int { sheet.hashValue }
        override func isEqual(_ other:Any?) -> Bool { (other as? Box)?.sheet == sheet }
    }
    static func kept(_ sheet:Print) -> CGImage? { done.object(forKey:Box(sheet)) }
    static func print(_ sheet:Print) async -> CGImage? {
        if let found = kept(sheet) { return found }
        if let going = under[sheet] { return await going.value }
        let task = Task.detached(priority:.userInitiated) { await Self.make(sheet) }
        under[sheet] = task
        let image = await task.value
        under[sheet] = nil
        if let image { done.setObject(image,forKey:Box(sheet),cost:image.bytesPerRow*image.height) }
        return image
    }
    nonisolated private static func make(_ sheet:Print) async -> CGImage? {
        guard let plates = try? await Plates.made.value else { return nil }
        let paper = MTLTextureDescriptor.texture2DDescriptor(pixelFormat:.bgra8Unorm,width:sheet.wide,height:sheet.tall,mipmapped:false)
        paper.usage = .renderTarget; paper.storageMode = .shared
        guard let texture = plates.device.makeTexture(descriptor:paper), let command = plates.queue.makeCommandBuffer() else { return nil }
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = texture; pass.colorAttachments[0].loadAction = .clear; pass.colorAttachments[0].storeAction = .store
        guard let encoder = command.makeRenderCommandEncoder(descriptor:pass) else { return nil }
        // What is far, and over it what is near.
        plates.draw(encoder,plates.far,Look(sheet,wide:sheet.wide,tall:sheet.tall,front:false,time:Plates.start))
        plates.draw(encoder,plates.over,Look(sheet,wide:sheet.wide,tall:sheet.tall,front:true,time:Plates.start))
        encoder.endEncoding()
        await withCheckedContinuation { (done:CheckedContinuation<Void,Never>) in command.addCompletedHandler { _ in done.resume() }; command.commit() }
        // Sent to the background halfway, the chip refuses: whoever asked tries again when it is seen.
        guard command.status == .completed else { return nil }
        let row = sheet.wide*4
        var bytes = Data(count:row*sheet.tall)
        bytes.withUnsafeMutableBytes { texture.getBytes($0.baseAddress!,bytesPerRow:row,from:MTLRegionMake2D(0,0,sheet.wide,sheet.tall),mipmapLevel:0) }
        guard let from = CGDataProvider(data:bytes as CFData) else { return nil }
        return CGImage(width:sheet.wide,height:sheet.tall,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:row,space:CGColorSpace(name:CGColorSpace.sRGB)!,
                       bitmapInfo:CGBitmapInfo(rawValue:CGImageAlphaInfo.noneSkipFirst.rawValue|CGBitmapInfo.byteOrder32Little.rawValue),provider:from,decode:nil,shouldInterpolate:true,intent:.defaultIntent)
    }
}

/// What moves in a scene, on a sheet of its own over the still one: only it is drawn again, and only while somebody looks.
struct Stirring:UIViewRepresentable {
    let sheet:Print
    let moving:Bool
    func makeUIView(context:Context) -> Alive { Alive() }
    func updateUIView(_ view:Alive,context:Context) { view.sheet = sheet; view.moving = moving; view.wake() }

    final class Alive:UIView {
        var sheet:Print?
        var moving = false
        private var plates:Plates?
        private var link:CADisplayLink?
        /// It goes on from where it stood.
        private var clock = Double(Plates.start), last:CFTimeInterval?
        override class var layerClass:AnyClass { CAMetalLayer.self }
        private var surface:CAMetalLayer { layer as! CAMetalLayer }
        override init(frame:CGRect) {
            super.init(frame:frame)
            isOpaque = false; isUserInteractionEnabled = false
            surface.pixelFormat = .bgra8Unorm; surface.isOpaque = false; surface.maximumDrawableCount = 2
            Task { [weak self] in
                let made = try? await Plates.made.value
                self?.surface.device = made?.device
                self?.plates = made
                self?.wake()
            }
        }
        required init?(coder:NSCoder) { fatalError() }
        override func layoutSubviews() { super.layoutSubviews(); wake() }
        override func didMoveToWindow() { super.didMoveToWindow(); wake() }
        /// Draws now and keeps going only while it has to move.
        func wake() {
            guard window != nil, moving else { link?.invalidate(); link = nil; last = nil; if window != nil { paint() }; return }
            guard link == nil else { return }
            let link = CADisplayLink(target:self,selector:#selector(paint))
            link.preferredFrameRateRange = CAFrameRateRange(minimum:12,maximum:24,preferred:20)
            link.add(to:.main,forMode:.common)
            self.link = link
        }
        @objc private func paint() {
            // The graphics chip is not for an app that nobody sees.
            guard let plates, let sheet, bounds.width > 1, bounds.height > 1, UIApplication.shared.applicationState != .background else { return }
            let now = CACurrentMediaTime()
            if moving, let last { clock += min(now-last,0.2) }
            last = moving ? now : nil
            // Sparks, water and clouds: soft enough for fewer pixels than the sheet under them.
            let scale = min(sheet.scale,1.5), wide = Int(bounds.width*scale), tall = Int(bounds.height*scale)
            let size = CGSize(width:wide,height:tall)
            if surface.drawableSize != size { surface.drawableSize = size }
            guard let drawable = surface.nextDrawable(), let command = plates.queue.makeCommandBuffer() else { return }
            let pass = MTLRenderPassDescriptor()
            pass.colorAttachments[0].texture = drawable.texture; pass.colorAttachments[0].loadAction = .clear
            pass.colorAttachments[0].clearColor = MTLClearColor(red:0,green:0,blue:0,alpha:0)
            guard let encoder = command.makeRenderCommandEncoder(descriptor:pass) else { return }
            plates.draw(encoder,plates.life,Look(sheet,wide:wide,tall:tall,front:true,time:Float(clock)))
            encoder.endEncoding()
            command.present(drawable)
            command.commit()
        }
    }
}
