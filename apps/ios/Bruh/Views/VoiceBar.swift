import SwiftUI

/// How loud one speaks, written by the thread of the sound and read by the drawing.
nonisolated final class Hearing:@unchecked Sendable {
    struct Bar:Sendable { let at:Double, value:Float }
    static let step = 0.04
    private let lock = NSLock()
    private var bars = [Bar](), sum:Float = 0, held = 0, last = 0.0
    static var now:Double { ProcessInfo.processInfo.systemUptime }
    func clear() { lock.withLock { bars = []; sum = 0; held = 0; last = 0 } }
    /// From a whisper to a raised voice, as 0 to 1.
    static func scale(_ rms:Float) -> Float { max(0,min(1,(20*log10(max(rms,0.00001))+52)/40)) }
    func add(_ samples:UnsafeBufferPointer<Float>,rate:Double,ending:Double = Hearing.now) {
        let size = max(1,Int(rate*Self.step))
        lock.withLock {
            var fresh = [Float]()
            for x in samples { sum += x*x; held += 1; if held == size { fresh.append(Self.scale((sum/Float(size)).squareRoot())); sum = 0; held = 0 } }
            guard !fresh.isEmpty else { return }
            // Buffers arrive unevenly: the bars keep a steady pace unless the sound really stopped.
            let expected = ending-Double(fresh.count-1)*Self.step
            var at = abs(last+Self.step-expected) < 0.15 ? last+Self.step : expected
            for value in fresh { bars.append(Bar(at:at,value:value)); last = at; at += Self.step }
            if bars.count > 240 { bars.removeFirst(bars.count-240) }
        }
    }
    var recent:[Bar] { lock.withLock { bars } }
    func loudness(_ now:Double) -> Float { lock.withLock { bars.filter { now-$0.at < 0.3 && $0.at <= now }.map(\.value).max() ?? 0 } }
    /// The last five, for the eyes of the figure.
    func five(_ now:Double) -> [Float] {
        let all = recent
        return (0..<5).map { i in let at = now-0.1-Double(i)*0.05; return all.last { $0.at <= at && at-$0.at < 0.12 }?.value ?? 0 }
    }
}

enum VoiceTint {
    /// Blue, purple, pink and orange, the ones of the computer.
    static let colors = [Color(day:0x0088FF,night:0x0091FF),Color(day:0xCB30E0,night:0xDB34F2),Color(day:0xFF2D55,night:0xFF375F),Color(day:0xFF8D28,night:0xFF9230)]
    /// What the sound came in late, so that the bars move evenly.
    static let delay = 0.22
}

/// The bars that travel to the left as one speaks. Silence is a row of dots.
struct VoiceWave:View {
    let meter:Hearing
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        TimelineView(.animation(minimumInterval:reduced ? 0.2 : 1/60)) { _ in
            Canvas { context,box in
                let now = Hearing.now-VoiceTint.delay, bars = meter.recent, pitch = 5.0, speed = pitch/Hearing.step
                let first = bars.first?.at ?? .infinity
                var path = Path()
                func mark(_ x:Double,_ h:Double) { if x > -3 && x < box.width { path.addRoundedRect(in:CGRect(x:x,y:(box.height-h)/2,width:3,height:h),cornerSize:CGSize(width:1.5,height:1.5)) } }
                var x = box.width-(reduced ? 0 : now.truncatingRemainder(dividingBy:Hearing.step)*speed)
                while x > 0 { if now-(box.width-x)/speed < first { mark(x,3) }; x -= pitch }
                for bar in bars { mark(box.width-(now-bar.at)*speed,max(3,Double(bar.value)*box.height)) }
                context.fill(path,with:.linearGradient(Gradient(colors:VoiceTint.colors),startPoint:.zero,endPoint:CGPoint(x:box.width,y:0)))
            }
        }
        .mask(LinearGradient(stops:[.init(color:.clear,location:0),.init(color:.black,location:0.12),.init(color:.black,location:0.94),.init(color:.clear,location:1)],startPoint:.leading,endPoint:.trailing))
        .frame(height:28).accessibilityHidden(true)
    }
}

/// The rim of light round the field, that grows with the voice.
struct VoiceGlow:View {
    let meter:Hearing, radius:CGFloat
    @State private var born = Date.now
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        TimelineView(.animation(minimumInterval:1/30,paused:reduced)) { time in
            let force = reduced ? 0.4 : Double(meter.loudness(Hearing.now-VoiceTint.delay))
            let turn = Angle.degrees(reduced ? 0 : time.date.timeIntervalSince(born)*70)
            let light = AngularGradient(colors:VoiceTint.colors+[VoiceTint.colors[0]],center:.center,angle:turn)
            let shape = RoundedRectangle(cornerRadius:radius,style:.continuous)
            ZStack {
                shape.stroke(light,lineWidth:2+4*force).blur(radius:4+6*force).opacity(0.35+0.6*force)
                shape.strokeBorder(light,lineWidth:1.5)
            }
            .animation(.easeOut(duration:0.12),value:force)
        }
        .allowsHitTesting(false).accessibilityHidden(true)
    }
}
