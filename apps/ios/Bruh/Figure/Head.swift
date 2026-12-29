import SwiftUI

/// The head of an agent: his own, in the agent's colours, as on the computer. It is drawn once and kept, so a list or a long
/// conversation full of them asks for no frames.
struct AgentHead:View {
    let colors:[UInt32]
    var size:CGFloat = 30
    /// It reads and thinks: that turn is also drawn once, and the system plays it.
    var working = false
    @Environment(\.displayScale) private var scale
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(Store.self) private var store:Store?
    @State private var picture:UIImage?
    @State private var reel:WorkReel?
    private static let kept = NSCache<NSString,UIImage>()
    /// A turn weighs a few megabytes: only the last faces seen at work are kept.
    private static let reels:NSCache<NSString,WorkReel> = { let cache = NSCache<NSString,WorkReel>(); cache.totalCostLimit = 40 << 20; return cache }()
    /// Without a line to the computer nobody knows whether it still works: the face stays as it is.
    private var busy:Bool { working && !reduced && store?.reach.lost != true }

    private var tints:[Color] { (colors.count == 7 ? colors : Array(repeating:0x8E8E93,count:7)).map { Color(day:$0,night:$0) } }
    private var key:NSString { "\(colors.map { String($0,radix:16) }.joined()) \(Int((size*scale).rounded()))" as NSString }

    var body:some View {
        // The picture has the air the live face has around the head: the frame is the head's.
        ZStack {
            if busy, let reel = reel ?? Self.reels.object(forKey:key) { WorkReelView(reel:reel) }
            else if let image = picture ?? Self.kept.object(forKey:key) { Image(uiImage:image).resizable() }
            else { Circle().fill(tints[2]).frame(width:size*0.9,height:size*0.9) }
        }
        .frame(width:size*1.55,height:size*1.55*168/160).padding(-size*0.27)
        .accessibilityHidden(true)
        .task(id:key) { await draw() }
        .task(id:busy ? key : "") { if busy { await film() } else { reel = nil } }
    }
    private var side:(width:Int,height:Int) { (Int((size*1.55*scale).rounded()),Int((size*1.55*scale*168/160).rounded())) }
    /// The head at rest, as the shader takes it.
    private func rest(_ mood:Mood) -> [V] {
        var motion = Motion()
        motion.sphere = true
        motion.still = true
        motion.stance = Stance(colors:colors)
        motion.gaze = motion.stance.look
        motion.set(mood:mood,colors:tints,dots:false,ascii:false,adaptive:false)
        for _ in 0..<60 { motion.tick(1/60) }
        return motion.u
    }
    /// The pictures of one turn at work.
    private func film() async {
        if let made = Self.reels.object(forKey:key) { reel = made; return }
        let still = rest(.thinking), (width,height) = side, tilt = Stance(colors:colors).tilt
        let making = Task.detached(priority:.utility) { () -> WorkReel? in
            guard let renderer = try? await Renderer.shared.value else { return nil }
            var frames = [CGImage]()
            for n in 0..<AtWork.frames {
                if Task.isCancelled { return nil }
                let t = Float(n)/Float(AtWork.frames), at = AtWork.gaze(t)
                var values = still
                values[8] = V(at.x,at.y,tilt+at.z,AtWork.open(t))
                values[41].x = sin(2 * .pi*t)
                guard let frame = renderer.picture(values,width:width,height:height) else { return nil }
                frames.append(frame)
            }
            return WorkReel(frames)
        }
        // A row that leaves takes its drawing with it.
        let made = await withTaskCancellationHandler { await making.value } onCancel: { making.cancel() }
        guard let made, !Task.isCancelled else { return }
        Self.reels.setObject(made,forKey:key,cost:width*height*4*AtWork.frames)
        reel = made
    }

    private func draw() async {
        if let made = Self.kept.object(forKey:key) { picture = made; return }
        let values = rest(.calm), (width,height) = side, scale = scale
        let made = await Task.detached(priority:.userInitiated) { () -> CGImage? in
            try? await Renderer.shared.value.picture(values,width:width,height:height)
        }.value
        guard let made, !Task.isCancelled else { return }
        let image = UIImage(cgImage:made,scale:scale,orientation:.up)
        Self.kept.setObject(image,forKey:key)
        picture = image
    }
}
