import SwiftUI

/// The ground of the welcome: the landscape of a chat cut into its three depths, which slide past each other as one swipes,
/// with the sun or the moon over them and the cat walking as far as the finger takes it.
struct Panorama:View {
    /// From 0, the first step, on; between two whole numbers the finger is on its way.
    let progress:Double
    /// From the bottom of the screen to the field the cat walks on.
    let rise:CGFloat
    /// Where the sun or the moon stands, from the top.
    let orbTop:CGFloat
    /// No depth, no walk and no clouds: the picture stands where it is.
    let still:Bool
    let paused:Bool
    var tap:Touch?
    /// How much of the sky is left: none under a form, where a cloud or its rain would only get in the way.
    var sky = 1.0
    @Environment(\.colorScheme) private var scheme
    @State private var land:Land?
    @State private var art = SkyArt()
    @State private var cat = Stroller()

    /// How far each depth slides from one step to the next: the nearer, the further.
    private static func rate(_ part:Engraving.Part) -> Double { switch part { case .far: 14; case .middle: 30; case .near: 56 } }
    /// Ground to spare at each side, for when the finger pulls past the first or the last step.
    private static let margin = 40.0
    private static let travel = 3*rate(.near)

    private struct Land { let of:Engraving; let pictures:[Engraving.Part:CGImage]; let crests:[Engraving.Part:Path] }

    private var night:Double { scheme == .dark ? 1 : 0 }

    var body:some View {
        GeometryReader { space in
            let size = space.size
            let foot = max(0,Int(((size.height-rise)/4).rounded())*4)
            // Wider than the screen by what the nearest depth will slide.
            let engraving = Engraving(width:Int(size.width+Self.travel+2*Self.margin),height:Int(size.height),foot:foot,moonTop:Int(orbTop),dark:scheme == .dark)
            ZStack(alignment:.topLeading) {
                TimelineView(.animation(minimumInterval:1.0/12,paused:paused || still)) { time in
                    Canvas { context,canvas in
                        let now = still ? nil : time.date.timeIntervalSinceReferenceDate
                        let gone = still ? 0 : min(max(progress,0),3)
                        stars(&context,canvas,foot:Double(foot),time:now ?? 0)
                        // The day goes by a little with each step.
                        art.draw(&context,canvas,engraving,night:night,time:now,orbAt:0.83-0.025*gone,sunk:20*gone)
                    }
                }
                // As wide as the screen: beside the wider ground, the stack would offer them its width.
                .frame(width:size.width,height:size.height)
                .opacity(sky)
                if let land {
                    ForEach(Engraving.Part.allCases,id:\.self) { part in depth(land,part) }.id(land.of.dark).transition(.opacity)
                }
                TimelineView(.animation(minimumInterval:1.0/12,paused:paused || still)) { time in
                    Canvas { context,canvas in
                        cat.draw(&context,wide:canvas.width,foot:Double(foot),progress:still ? 0 : progress,now:still || paused ? nil : time.date,tap:tap,dark:scheme == .dark)
                    }
                }
                .frame(width:size.width,height:size.height)
                .opacity(land == nil ? 0 : 1)
            }
            .frame(width:size.width,height:size.height,alignment:.topLeading)
            .task(id:engraving) {
                guard engraving.width > 0, foot > 60 else { return }
                let made = await Task.detached(priority:.userInitiated) { () -> ([Engraving.Part:CGImage],[Engraving.Part:[CGPoint]]) in
                    var pictures = [Engraving.Part:CGImage](), crests = [Engraving.Part:[CGPoint]]()
                    for part in Engraving.Part.allCases {
                        var one = engraving
                        one.part = part
                        pictures[part] = one.image()
                        crests[part] = one.crest()
                    }
                    return (pictures,crests)
                }.value
                guard !Task.isCancelled else { return }
                let paths = made.1.mapValues { points in
                    Path { path in
                        guard let first = points.first, let last = points.last else { return }
                        path.move(to:first)
                        path.addLines(points)
                        path.addLine(to:CGPoint(x:last.x,y:Double(engraving.height)+200))
                        path.addLine(to:CGPoint(x:first.x,y:Double(engraving.height)+200))
                        path.closeSubpath()
                    }
                }
                withAnimation(.easeOut(duration:0.6)) { land = Land(of:engraving,pictures:made.0,crests:paths) }
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func depth(_ land:Land,_ part:Engraving.Part) -> some View {
        ZStack(alignment:.topLeading) {
            // Paper under the ridge: what is further away does not show through it while the two slide.
            land.crests[part]?.fill(Color.paper)
            if let picture = land.pictures[part] { Image(decorative:picture,scale:1).interpolation(.none) }
        }
        .frame(width:CGFloat(land.of.width),height:CGFloat(land.of.height),alignment:.topLeading)
        .offset(x:-Self.margin-(still ? 0 : Self.rate(part)*min(max(progress,-0.4),3.4)))
    }

    private func stars(_ context:inout GraphicsContext,_ canvas:CGSize,foot:Double,time:Double) {
        guard night > 0, foot > 330 else { return }
        for n in Int32(0)..<22 {
            let x = (Engraving.hash(n,201)*canvas.width).rounded(), y = (Double(orbTop)-70+Engraving.hash(n,202)*foot*0.34).rounded()
            let own = 0.5+0.5*sin(time*(0.5+Engraving.hash(n,203))+Double(n)*2.4)
            let size = Engraving.hash(n,204) > 0.8 ? 1.5 : 1
            context.fill(Path(CGRect(x:x,y:y,width:size,height:size)),with:.color(.white.opacity(0.1+0.22*own*Engraving.hash(n,205))))
        }
    }
}

/// The cat of the welcome: it goes as far as the steps have gone, its legs moving with the finger, and sits when the finger stops.
private final class Stroller {
    private var last = 0.0, moved = Date.distantPast, right = true, hopped = Date.distantPast, touched:Touch?
    private var frames = [String:CGImage]()

    /// `now` is nil when nothing is to move, and then it sits.
    func draw(_ context:inout GraphicsContext,wide:Double,foot:Double,progress:Double,now:Date?,tap:Touch?,dark:Bool) {
        let from = 24.0, to = max(from,wide-Double(Cat.wide)-24)
        let x = from+(to-from)*min(max(progress/3,0),1)
        var pose = Cat.Pose.sitting(0), lift = 0.0
        if let now {
            if abs(progress-last) > 0.002 { right = progress > last; last = progress; moved = now }
            // A touch near it makes it jump.
            if let tap, tap != touched { touched = tap; if abs(tap.at.x-(x+Double(Cat.wide)/2)) < 56 && abs(tap.at.y-(foot-22)) < 60 { hopped = tap.when } }
            let since = now.timeIntervalSince(hopped)
            if since < 0.7 { pose = .sitting(1); lift = 16*sin(.pi*max(since,0)/0.7) }
            else if now.timeIntervalSince(moved) < 0.2 { pose = .walking(Int(abs(x)/Cat.stride*Double(Cat.steps))%Cat.steps) }
            else { pose = .sitting(Cat.rest(now.timeIntervalSinceReferenceDate)) }
        }
        let key = "\(pose)\(right)\(dark)"
        let frame = frames[key] ?? Cat.image(pose,left:!right,dark:dark)
        frames[key] = frame
        guard let frame else { return }
        context.draw(Image(decorative:frame,scale:1).interpolation(.none),in:CGRect(x:x.rounded(),y:(foot-Double(Cat.tall)+3-lift).rounded(),width:Double(Cat.wide),height:Double(Cat.tall)))
    }
}
