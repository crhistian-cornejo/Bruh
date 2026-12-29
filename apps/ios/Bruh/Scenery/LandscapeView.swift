import SwiftUI

/// Where a finger touched the background, and when.
struct Touch:Equatable { let at:CGPoint, when:Date }

/// The landscape of a conversation: the engraving, still, and over it the little that lives in it (the sun or the moon, the
/// clouds, the cat, some stars, the fireflies), at twelve frames a second and only while it is seen.
struct LandscapeView:View {
    /// The top of the field, in the view's own space: the ground is there and the cat walks on it.
    let foot:CGFloat
    /// Under the header.
    var moonTop:CGFloat = 120
    var touch:Touch?
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.scenePhase) private var phase
    @State private var seen = false
    @State private var picture:CGImage?
    /// What the picture was drawn for: while a new one is made, the old one rides along with the field.
    @State private var drawn:Engraving?
    @State private var walker = Walker()
    @State private var sky = SkyArt()
    /// From day to night, as long as on the computer.
    private static let dusk = 2.4
    @State private var low = ProcessInfo.processInfo.isLowPowerModeEnabled

    private var dark:Bool { scheme == .dark }
    private var still:Bool { reduced || low }

    var body:some View {
        GeometryReader { space in
            let size = space.size
            // In steps, so that a field that grows a line does not engrave it all again.
            let ground = Int((min(max(foot,60),size.height)/4).rounded())*4
            let engraving = Engraving(width:Int(size.width),height:Int(size.height),foot:ground,moonTop:Int(moonTop),dark:dark)
            ZStack(alignment:.topLeading) {
                if let picture {
                    Image(decorative:picture,scale:1).interpolation(.none).resizable().frame(width:CGFloat(drawn?.width ?? 0),height:CGFloat(drawn?.height ?? 0))
                        .offset(y:CGFloat(ground-(drawn?.foot ?? ground)))
                        // Another ink is another picture: the two cross instead of one blinking into the other.
                        .id(drawn?.dark).transition(.opacity)
                }
                Living(night:dark ? 1 : 0,land:engraving,walker:walker,sky:sky,still:still,paused:still || !seen || phase != .active)
                    // It can turn back halfway: the light is followed from where it is.
                    .animation(reduced ? nil : .easeInOut(duration:Self.dusk),value:dark)
            }
            .task(id:engraving) {
                guard engraving.width > 0, ground > 60 else { return }
                // The field may still be on its way.
                if picture != nil { try? await Task.sleep(for:.milliseconds(250)) }
                if Task.isCancelled { return }
                let made = await Task.detached(priority:.userInitiated) { engraving.image() }.value
                if !Task.isCancelled {
                    let turns = drawn.map { $0.dark != engraving.dark } ?? false
                    withAnimation(picture == nil ? .easeOut(duration:0.6) : turns && !reduced ? .easeInOut(duration:Self.dusk) : nil) { picture = made; drawn = engraving }
                }
            }
            .onChange(of:touch) { _,touch in if let touch, !still { walker.call(touch,width:size.width,foot:CGFloat(ground),from:space.frame(in:.global)) } }
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onAppear { seen = true }
        .onDisappear { seen = false }
        .onReceive(NotificationCenter.default.publisher(for:.NSProcessInfoPowerStateDidChange).receive(on:DispatchQueue.main)) { _ in low = ProcessInfo.processInfo.isLowPowerModeEnabled }
    }
}

/// What moves over the engraving. `night` is animated, so that every frame of a change of light is drawn.
private struct Living:View, Animatable {
    var night:Double
    let land:Engraving
    let walker:Walker, sky:SkyArt
    let still:Bool, paused:Bool
    var animatableData:Double { get { night } set { night = newValue } }
    var body:some View {
        TimelineView(.animation(minimumInterval:1.0/12,paused:paused)) { time in
            Canvas { context,canvas in
                sky.draw(&context,canvas,land,night:night,time:still ? nil : time.date.timeIntervalSinceReferenceDate)
                walker.draw(&context,canvas,land,now:still ? nil : time.date,night:night)
            }
        }
    }
}

/// The cat's life: it sits, walks somewhere, sits again; a touch calls it or makes it jump.
private final class Walker {
    private enum Mode { case walk, sit, hop }
    private var x:Double?, goal = 0.0, right = true, mode = Mode.sit, t = 0.0, hurry = false, turns = 1
    private var last:Date?
    private var stirred:Touch?
    private var frames = [String:CGImage]()

    private func span(_ width:Double) -> (Double,Double) { (14,max(14,width-Double(Cat.wide)-14)) }

    func call(_ touch:Touch,width:Double,foot:Double,from frame:CGRect) {
        let point = CGPoint(x:touch.at.x-frame.minX,y:touch.at.y-frame.minY)
        stirred = Touch(at:point,when:touch.when)
        // Only a touch near the ground is for it.
        guard let x, point.y > foot-140 else { return }
        if abs(point.x-(x+Double(Cat.wide)/2)) < Double(Cat.wide)*0.6 { mode = .hop; t = 0; return }
        let (low,high) = span(width)
        goal = min(max(point.x-Double(Cat.wide)/2,low),high); hurry = true; right = goal > x; mode = .walk
    }

    private func advance(_ step:Double,width:Double) {
        let (low,high) = span(width)
        t += step
        switch mode {
        case .walk:
            var place = x ?? low
            place += (right ? 1 : -1)*(hurry ? 46 : 17)*step
            if right ? place >= goal : place <= goal { place = goal; mode = .sit; t = 0; hurry = false }
            x = place
        case .sit:
            let part = Double(turns)*0.754
            if t > 4+4*(part-floor(part)) {
                turns += 1
                let where_ = Double(turns)*0.618
                goal = low+(high-low)*(where_-floor(where_))
                right = goal > (x ?? low); mode = .walk; t = 0
            }
        case .hop: if t > 0.7 { mode = .sit; t = 0 }
        }
    }

    func draw(_ context:inout GraphicsContext,_ canvas:CGSize,_ land:Engraving,now:Date?,night:Double) {
        let (low,high) = span(canvas.width)
        if x == nil { x = low+(high-low)*0.3 }
        x = min(max(x ?? low,low),high)
        if let now {
            // After a pause it goes on from where it was, without a leap.
            advance(min(last.map { now.timeIntervalSince($0) } ?? 0,0.25),width:canvas.width)
        }
        last = now
        let time = now?.timeIntervalSinceReferenceDate ?? 0
        alive(&context,canvas,land,time:time,now:now,night:night)
        let pose:Cat.Pose, lift:Double
        switch mode {
        case .walk: pose = .walking(Int(abs((x ?? 0)/Cat.stride*Double(Cat.steps)))%Cat.steps); lift = 0
        case .sit: pose = .sitting(now == nil ? 0 : Cat.rest(t)); lift = 0
        case .hop: pose = .sitting(1); lift = 16*sin(Double.pi*min(t/0.7,1))
        }
        let at = CGRect(x:(x ?? 0).rounded(),y:(Double(land.foot)-Double(Cat.tall)+3-lift).rounded(),width:Double(Cat.wide),height:Double(Cat.tall))
        for (dark,level) in [(false,1-night),(true,night)] where level > 0.01 {
            let key = "\(pose)\(right)\(dark)"
            let frame = frames[key] ?? Cat.image(pose,left:!right,dark:dark)
            frames[key] = frame
            guard let frame else { continue }
            var faded = context
            faded.opacity = level
            faded.draw(Image(decorative:frame,scale:1).interpolation(.none),in:at)
        }
    }

    private func alive(_ context:inout GraphicsContext,_ canvas:CGSize,_ land:Engraving,time:Double,now:Date?,night:Double) {
        func dot(_ x:Double,_ y:Double,_ size:Double,_ level:Double,_ ink:Color) {
            if level > 0.01 { context.fill(Path(CGRect(x:x,y:y,width:size,height:size)),with:.color(ink.opacity(level))) }
        }
        let w = canvas.width, foot = Double(land.foot)
        if night > 0 && land.full {
            for n in Int32(0)..<26 {
                let x = (Engraving.hash(n,201)*w).rounded(), y = (Double(land.moonTop)-60+Engraving.hash(n,202)*foot*0.42).rounded()
                if y > land.skyline(x)-6 { continue }
                let own = 0.5+0.5*sin(time*(0.5+Engraving.hash(n,203))+Double(n)*2.4)
                dot(x,y,Engraving.hash(n,204) > 0.8 ? 1.5 : 1,night*(0.12+0.26*own*Engraving.hash(n,205)),.white)
            }
        }
        for n in Int32(0)..<(land.full ? 7 : 4) {
            let a = Engraving.hash(n,211), b = Engraving.hash(n,212)
            // Fireflies come as the seeds of the day go.
            let gx = (a*w+26*sin(time*0.23+b*9)+w).truncatingRemainder(dividingBy:w), gy = foot-14-38*b-9*sin(time*0.41+a*7)
            let glow = pow(max(sin(time*0.7+a*11),0),2)
            dot(gx-1.5,gy-1.5,5,0.10*glow*night,.white); dot(gx,gy,2,0.5*glow*night,.white)
            let sx = (a*w+time*(7+5*b)).truncatingRemainder(dividingBy:w), sy = foot-24-70*b+8*sin(time*0.6+a*8)
            dot(sx,sy,1.5,0.26*(1-night),.black)
        }
        // A little dust where it was touched.
        if let stirred, let now, stirred.at.y > foot-140 {
            let ago = now.timeIntervalSince(stirred.when)
            if ago < 0.9 {
                for n in Int32(0)..<9 {
                    let go = (Engraving.hash(n,221)-0.5)*70, up = 10+20*Engraving.hash(n,222)
                    dot(stirred.at.x+go*ago,foot-7-up*sin(Double.pi*ago/0.9),1.5,0.4*(1-ago/0.9),night > 0.5 ? .white : .black)
                }
            }
        }
    }
}
