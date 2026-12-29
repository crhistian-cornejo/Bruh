import SwiftUI

/// What crosses the sky, with the numbers of the computer (`app/src/landscape/sky.rs`): the sun by day and the moon by night,
/// a few clouds and, now and then, a little rain under one of them.
enum Sky {
    static let clouds:[(which:Int,from:Double,high:Double,speed:Double)] = [(0,0.16,0.13,3.2),(1,0.55,0.29,2.1),(2,0.86,0.08,2.6),(3,0.34,0.20,1.7)]
    /// Where a cloud is, from the middle of the screen to its left edge.
    static func cloud(_ one:(which:Int,from:Double,high:Double,speed:Double),time:Double,wide:Double) -> Double {
        let span = wide+2*Double(Engraving.cloudWide)
        var at = (one.from*span+time*one.speed).truncatingRemainder(dividingBy:span)
        if at < 0 { at += span }
        return at-span/2-Double(Engraving.cloudWide)/2
    }
    /// One going down as `gone` goes from 0 to 1: the sun to one side, the moon to the other.
    static func path(night:Bool,gone:Double) -> (x:Double,y:Double,level:Double) {
        ((night ? -84 : 46)*gone,128*gone*gone,1-Engraving.smooth(gone/0.72))
    }
    private static let shower = 46.0, pours = 19.0
    /// How hard it rains at this moment, and in which shower.
    static func pouring(_ time:Double) -> (turn:Int32,strong:Double) {
        let turn = floor(time/shower), ago = time-turn*shower-6
        return (Int32(truncatingIfNeeded:Int(turn)),Engraving.smooth(ago/3.5)*Engraving.smooth((pours-ago)/5))
    }
}

/// The pictures of the sky in both inks, drawn once: while the light changes, one fades into the other.
final class SkyArt {
    private var orbs = [Int:CGImage](), puffs = [Int:CGImage]()
    func orb(night:Bool,dark:Bool) -> CGImage? {
        let key = (night ? 2 : 0)+(dark ? 1 : 0)
        if let known = orbs[key] { return known }
        orbs[key] = Engraving.orb(night:night,dark:dark)
        return orbs[key]
    }
    func puff(_ which:Int,dark:Bool) -> CGImage? {
        let key = which*2+(dark ? 1 : 0)
        if let known = puffs[key] { return known }
        puffs[key] = Engraving.puff(Int32(41+7*which),dark:dark)
        return puffs[key]
    }

    /// `night` goes from 0 to 1 as the light does; `time` is nil when nothing is to move. `orbAt` is how far across the sun or the
    /// moon stands and `sunk` how far it has gone down.
    func draw(_ context:inout GraphicsContext,_ canvas:CGSize,_ land:Engraving,night:Double,time:Double?,orbAt:Double = 0.8,sunk:Double = 0) {
        guard land.full, land.foot > 330 else { return }
        let top = Double(land.moonTop), foot = Double(land.foot), wide = canvas.width
        func paint(_ image:CGImage?,_ at:CGRect,_ level:Double) {
            guard level > 0.01, let image else { return }
            var faded = context
            faded.opacity = level
            faded.draw(Image(decorative:image,scale:1).interpolation(.none),in:at)
        }
        let side = Double(Engraving.orbSide)
        for (moon,gone) in [(false,night),(true,1-night)] {
            let way = Sky.path(night:moon,gone:gone)
            let at = CGRect(x:(wide*orbAt-side/2+way.x).rounded(),y:(top+46-side/2+way.y+sunk).rounded(),width:side,height:side)
            paint(orb(night:moon,dark:false),at,way.level*(1-night))
            paint(orb(night:moon,dark:true),at,way.level*night)
        }
        let now = time ?? 0
        let rain = time.map { Sky.pouring($0) }
        var rained = false
        for one in Sky.clouds {
            let x = Sky.cloud(one,time:now,wide:wide), left = (wide/2+x).rounded(), y = (top-60+one.high*foot).rounded()
            let at = CGRect(x:left,y:y,width:Double(Engraving.cloudWide),height:Double(Engraving.cloudTall))
            paint(puff(one.which,dark:false),at,1-night)
            paint(puff(one.which,dark:true),at,night)
            // It rains from the first cloud that is well inside.
            guard !rained, let rain, rain.strong > 0, x > -wide/2-20, x < wide/2-180 else { continue }
            rained = true
            drops(&context,from:left,top:y+Double(Engraving.cloudTall)-7,which:one.which,night:night,time:now,rain:rain)
        }
    }
    private func drops(_ context:inout GraphicsContext,from left:Double,top:Double,which:Int,night:Double,time:Double,rain:(turn:Int32,strong:Double)) {
        let ink = Color(white:night)
        for n in Int32(0)..<30 {
            func own(_ salt:Int32) -> Double { Engraving.hash(n+Int32(40*which),241+salt) }
            let fall = time*(0.62+0.3*own(0))+own(1), round = floor(fall), gone = fall-round
            let x = left+200*(0.2+0.6*Engraving.hash(Int32(truncatingIfNeeded:Int(n)*7+Int(round)),247 &+ rain.turn))-gone*7
            let level = 0.35*rain.strong*Engraving.smooth(gone/0.12)*Engraving.smooth((1-gone)/0.55)*(0.5+0.5*own(2))
            if level > 0.01 { context.fill(Path(CGRect(x:x,y:top+gone*118,width:1,height:5+4*own(3))),with:.color(ink.opacity(level))) }
        }
    }
}
