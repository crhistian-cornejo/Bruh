import MetalKit
import SwiftUI

/// A wave of colour across a conversation: up from the field when something is sent, down from the header when the answer is in.
struct Surge:Equatable { var count = 0, rising = true }

/// Drawn with Metal, compiled when the app opens like the figure's shader: nothing needs Xcode's Metal toolchain. It asks for
/// frames only while a wave is crossing.
struct WaveField:UIViewRepresentable {
    let surge:Surge
    @Environment(\.accessibilityReduceMotion) private var reduced
    func makeUIView(context:Context) -> Sheet { Sheet() }
    func updateUIView(_ view:Sheet,context:Context) {
        guard surge.count != view.seen else { return }
        view.seen = surge.count
        if !reduced && surge.count > 0 { view.run(rising:surge.rising) }
    }

    nonisolated static let source = """
    #include <metal_stdlib>
    using namespace metal;
    struct Out { float4 position [[position]]; float2 uv; };
    vertex Out waveVertex(uint v [[vertex_id]]) {
        float2 p = float2((v << 1) & 2, v & 2);
        return { float4(p * float2(2, -2) + float2(-1, 1), 0, 1), p };
    }
    // u[0]: progress, direction (1 up), time, strength. u[1]: colour, width over height.
    fragment float4 waveFragment(Out in [[stage_in]], constant float4 *u [[buffer(0)]]) {
        float p = u[0].x, up = u[0].y, t = u[0].z;
        float x = in.uv.x * u[1].w, y = up > 0.5 ? 1.0 - in.uv.y : in.uv.y;
        float ripple = 0.022 * sin(x * 8.0 + t * 7.0) + 0.012 * sin(x * 19.0 - t * 11.0);
        float d = y - (p * 1.45 - 0.12) - ripple;
        float crest = exp(-d * d * 900.0);
        float body = d < 0.0 ? exp(d * 4.6) : exp(-d * d * 260.0);
        float fade = smoothstep(0.0, 0.08, p) * (1.0 - smoothstep(0.62, 1.0, p));
        float a = saturate(body * 0.34 + crest * 0.22) * fade * u[0].w;
        float3 c = mix(u[1].rgb, float3(1.0), crest * 0.35);
        return float4(c * a, a);
    }
    """
    private struct Kit:@unchecked Sendable { let device:MTLDevice, queue:MTLCommandQueue, pipeline:MTLRenderPipelineState }
    private static let kit = Task.detached(priority:.utility) { () throws -> Kit in
        guard let gpu = MTLCreateSystemDefaultDevice(), let queue = gpu.makeCommandQueue() else { throw CocoaError(.featureUnsupported) }
        let library = try gpu.makeLibrary(source:source,options:nil)
        let spec = MTLRenderPipelineDescriptor()
        spec.vertexFunction = library.makeFunction(name:"waveVertex")
        spec.fragmentFunction = library.makeFunction(name:"waveFragment")
        let color = spec.colorAttachments[0]!
        color.pixelFormat = .bgra8Unorm
        color.isBlendingEnabled = true
        color.sourceRGBBlendFactor = .one; color.destinationRGBBlendFactor = .oneMinusSourceAlpha
        color.sourceAlphaBlendFactor = .one; color.destinationAlphaBlendFactor = .oneMinusSourceAlpha
        return try Kit(device:gpu,queue:queue,pipeline:gpu.makeRenderPipelineState(descriptor:spec))
    }

    final class Sheet:UIView {
        var seen = 0
        private var made:Kit?
        private var link:CADisplayLink?
        private var start = 0.0, rising = true
        private let length = 1.25
        override class var layerClass:AnyClass { CAMetalLayer.self }
        private var surface:CAMetalLayer { layer as! CAMetalLayer }
        init() {
            super.init(frame:.zero)
            isOpaque = false; isUserInteractionEnabled = false; isHidden = true
            surface.pixelFormat = .bgra8Unorm; surface.isOpaque = false
            Task { [weak self] in
                let kit = try? await WaveField.kit.value
                self?.surface.device = kit?.device
                self?.made = kit
            }
        }
        required init?(coder:NSCoder) { fatalError() }
        func run(rising:Bool) {
            self.rising = rising; start = CACurrentMediaTime(); isHidden = false
            guard link == nil else { return }
            let link = CADisplayLink(target:self,selector:#selector(paint))
            link.preferredFrameRateRange = CAFrameRateRange(minimum:60,maximum:120,preferred:120)
            link.add(to:.main,forMode:.common)
            self.link = link
        }
        private func rest() { link?.invalidate(); link = nil; isHidden = true }
        override func willMove(toWindow window:UIWindow?) { super.willMove(toWindow:window); if window == nil { rest() } }
        @objc private func paint() {
            let progress = (CACurrentMediaTime()-start)/length
            guard progress < 1, let made, bounds.width > 1 else { if progress >= 1 { rest() }; return }
            // A soft wave needs no full resolution.
            let size = CGSize(width:bounds.width,height:bounds.height)
            if surface.drawableSize != size { surface.drawableSize = size }
            guard let drawable = surface.nextDrawable(), let command = made.queue.makeCommandBuffer() else { return }
            let pass = MTLRenderPassDescriptor()
            pass.colorAttachments[0].texture = drawable.texture
            pass.colorAttachments[0].loadAction = .clear
            pass.colorAttachments[0].clearColor = MTLClearColor(red:0,green:0,blue:0,alpha:0)
            guard let encoder = command.makeRenderCommandEncoder(descriptor:pass) else { return }
            var color = (rising ? Color.outgoing : Color.incoming).resolve(in:environment)
            color.opacity = 1
            // Ease out: it leaves fast and settles.
            let eased = 1-pow(1-progress,2.2)
            var uniforms = [SIMD4<Float>(Float(eased),rising ? 1 : 0,Float(progress*length),traitCollection.userInterfaceStyle == .dark ? 0.8 : 1),
                            SIMD4<Float>(color.red,color.green,color.blue,Float(bounds.width/bounds.height))]
            encoder.setRenderPipelineState(made.pipeline)
            encoder.setFragmentBytes(&uniforms,length:MemoryLayout<SIMD4<Float>>.stride*uniforms.count,index:0)
            encoder.drawPrimitives(type:.triangle,vertexStart:0,vertexCount:3)
            encoder.endEncoding()
            command.present(drawable)
            command.commit()
        }
        private var environment:EnvironmentValues { var values = EnvironmentValues(); values.colorScheme = traitCollection.userInterfaceStyle == .dark ? .dark : .light; return values }
    }
}

extension View {
    /// Each message gives a small hop as the wave reaches it: `place` counts from the end the wave comes from.
    func swell(_ surge:Surge,place:Int,reduced:Bool) -> some View {
        keyframeAnimator(initialValue:0.0,trigger:reduced ? 0 : surge.count) { view,lift in
            view.scaleEffect(1+lift*0.022,anchor:.center).offset(y:surge.rising ? -lift*5 : lift*4)
        } keyframes:{ _ in
            LinearKeyframe(0,duration:0.06+Double(min(place,8))*0.07)
            SpringKeyframe(1,duration:0.16,spring:.snappy)
            SpringKeyframe(0,duration:0.5,spring:.bouncy)
        }
    }
    /// The new message leaves the field and goes to its place.
    func launched(from field:CGRect?) -> some View { modifier(Launched(field:field)) }
}

private struct Launched:ViewModifier {
    let field:CGRect?
    @State private var away:CGSize?
    @State private var landed = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    func body(content:Content) -> some View {
        content
            .scaleEffect(landed || reduced || field == nil ? 1 : 1.04,anchor:.trailing)
            .offset(landed || reduced ? .zero : away ?? .zero)
            // Nothing until it knows where it starts from.
            .opacity(landed || away != nil || field == nil ? 1 : 0)
            .background {
                Color.clear.onGeometryChange(for:CGRect.self) { $0.frame(in:.global) } action: { frame in
                    guard away == nil, let field, !reduced else { return }
                    // The row is as wide as the conversation: it only has to climb.
                    away = CGSize(width:0,height:field.midY-frame.midY)
                    withAnimation(.spring(duration:0.55,bounce:0.22)) { landed = true }
                }
            }
    }
}

/// Words arrive out of focus and settle. Only the draft uses it, and only for what has just come in.
struct Arriving:View {
    let text:AttributedString
    /// How many characters there were at each moment one came.
    @State private var marks = [Mark]()
    @State private var settled = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        let count = text.characters.count
        Group {
            if reduced { Text(text) }
            else {
                TimelineView(.animation(paused:settled)) { time in
                    Text(text).textRenderer(Reveal(marks:marks,now:settled ? .infinity : time.date.timeIntervalSinceReferenceDate))
                }
            }
        }
        .onChange(of:count,initial:true) { _,now in
            settled = false
            let moment = Date.now.timeIntervalSinceReferenceDate
            marks = marks.filter { moment-$0.at < Reveal.long && $0.count < now }+[Mark(count:now,at:moment,from:marks.last?.count ?? 0)]
        }
        .task(id:count) { try? await Task.sleep(for:.seconds(Reveal.long+0.3)); if !Task.isCancelled { settled = true } }
    }
    nonisolated struct Mark:Equatable { let count:Int, at:TimeInterval, from:Int }
}

/// It draws where SwiftUI pleases, not only on the main thread.
private nonisolated struct Reveal:TextRenderer {
    static let long = 0.42
    let marks:[Arriving.Mark]
    let now:TimeInterval
    func draw(layout:Text.Layout,in context:inout GraphicsContext) {
        // All that is older than the oldest mark is drawn whole; only the fresh glyphs cost a filter.
        let old = marks.first?.from ?? .max
        var index = 0
        for line in layout {
            for run in line {
                if index+run.count <= old || now == .infinity { context.draw(run); index += run.count; continue }
                for glyph in run {
                    let mark = marks.first { index < $0.count }
                    let age = index < old ? Self.long : now-(mark?.at ?? now)
                    // Each word a little after the one before, inside the same arrival.
                    let late = Double(index-(mark?.from ?? index))*0.004
                    let p = max(0,min(1,(age-late)/Self.long))
                    if p >= 1 { context.draw(glyph) }
                    else {
                        var copy = context
                        copy.opacity = p
                        copy.addFilter(.blur(radius:(1-p)*5))
                        copy.translateBy(x:0,y:(1-p)*3)
                        copy.draw(glyph)
                    }
                    index += 1
                }
            }
        }
    }
}
