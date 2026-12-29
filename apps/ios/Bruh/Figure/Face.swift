import SwiftUI

/// His face, alive: the mood says how he is and the activity gives him colours and somewhere to look.
struct Face:View {
    var mood:Mood = .calm
    var activity:Activity?
    var size:CGFloat = 64
    /// Where he looks when nothing else holds his eyes: down at the field while one writes.
    var look = SIMD2<Float>.zero
    /// Touches that come from outside, for when something else lies over him.
    var poked = 0
    /// The colours of an agent: his own at rest and at work.
    var tints:[UInt32] = []
    /// He hears the user, or the music of the computer.
    var meter:Hearing?
    var tune:Tune?
    @State private var pokes = 0
    var body:some View {
        // The canvas has air around the head: the frame is the head's.
        Canvas(mood:mood,activity:activity,look:look,pokes:pokes+poked,tints:tints,meter:meter,tune:tune).frame(width:size*1.55,height:size*1.55*168/160).padding(-size*0.27).accessibilityHidden(true)
            .contentShape(.circle).onTapGesture { pokes += 1; Haptics.play(.tap) }
    }

    private struct Canvas:UIViewRepresentable {
        let mood:Mood, activity:Activity?, look:SIMD2<Float>, pokes:Int, tints:[UInt32], meter:Hearing?, tune:Tune?
        @Environment(\.accessibilityReduceMotion) private var reduced
        func makeUIView(context:Context) -> Surface { Surface() }
        func updateUIView(_ view:Surface,context:Context) {
            view.motion.still = reduced
            view.motion.sphere = true
            view.motion.gaze = look
            if pokes != view.pokes { view.pokes = pokes; view.motion.contact = 1 }
            view.meter = meter; view.tune = tune
            let own = tints.count == 7
            view.motion.stance = own ? Stance(colors:tints) : .bruh
            view.motion.set(mood:mood,colors:own ? tints.map { Color(day:$0,night:$0) } : mood.colors,dots:false,ascii:false,activity:activity,adaptive:!own)
            view.stir(busy:activity != nil || meter != nil || tune?.playing == true)
        }
    }

    final class Surface:UIView {
        var motion = Motion()
        /// False when a still face has something new to show.
        var drawn = false
        var pokes = 0
        var meter:Hearing?, tune:Tune?
        /// He settles and then asks for no more frames until something happens to him.
        private var awake = 0.0, busy = false
        private var renderer:Renderer?
        private var link:CADisplayLink?
        private var stamp = CACurrentMediaTime()
        private var settled = false
        override class var layerClass:AnyClass { CAMetalLayer.self }
        private var surface:CAMetalLayer { layer as! CAMetalLayer }

        init() {
            super.init(frame:.zero)
            isOpaque = false
            isUserInteractionEnabled = false
            // The first time the shader takes a couple of seconds to compile: he arrives, he does not jump in.
            alpha = 0
            surface.pixelFormat = .bgra8Unorm
            surface.isOpaque = false
            Task { [weak self] in
                let made = try? await Renderer.shared.value
                self?.surface.device = made?.device
                self?.renderer = made
            }
        }
        required init?(coder:NSCoder) { fatalError() }

        func stir(busy:Bool) {
            self.busy = busy
            drawn = false
            awake = CACurrentMediaTime()+6
            if link?.isPaused == true { stamp = CACurrentMediaTime(); link?.isPaused = false }
        }
        override func didMoveToWindow() {
            super.didMoveToWindow()
            link?.invalidate(); link = nil
            guard window != nil else { return }
            let link = CADisplayLink(target:self,selector:#selector(paint))
            link.preferredFrameRateRange = CAFrameRateRange(minimum:15,maximum:60,preferred:30)
            link.add(to:.main,forMode:.common)
            self.link = link
            stir(busy:busy)
        }
        @objc private func paint() {
            // The system stops the frames of an app that is not in front.
            guard let renderer, motion.started, bounds.width > 1, !(motion.still && drawn) else { return }
            let scale = traitCollection.displayScale, size = CGSize(width:bounds.width*scale,height:bounds.height*scale)
            if surface.drawableSize != size { surface.drawableSize = size }
            // The first frame already has its final shape.
            if !settled { settled = true; let calm = motion.still; motion.still = true; motion.tick(1/60); motion.still = calm }
            motion.talk = meter.map { let now = Hearing.now-VoiceTint.delay; return Motion.Talk(level:$0.loudness(now),his:false,bars:$0.five(now)) }
            motion.rhythm = meter == nil ? tune?.rhythm(Date.now.timeIntervalSince1970) ?? Rhythm() : Rhythm()
            let now = CACurrentMediaTime(), elapsed = min(0.1,now-stamp), steps = max(1,Int((elapsed*60).rounded()))
            for _ in 0..<steps { motion.tick(Float(elapsed/Double(steps))) }
            stamp = now
            guard let drawable = surface.nextDrawable() else { return }
            renderer.draw(motion.u,on:drawable)
            drawn = true
            if !busy && now > awake { link?.isPaused = true }
            if alpha == 0 { UIView.animate(withDuration:motion.still ? 0 : 0.35,delay:0,options:.allowUserInteraction) { self.alpha = 1 } }
        }
    }
}
