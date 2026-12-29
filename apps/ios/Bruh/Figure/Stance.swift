import SwiftUI

/// The silhouettes, as `Shape` on the computer. The ears are only of Bruh; the others, of the agents.
enum Silhouette:Int, CaseIterable {
    case ears = 1, lock, stone, bear, rabbit, antenna
    static let team:[Silhouette] = [.lock,.stone,.bear,.rabbit,.antenna]
    /// The name the computer gives it.
    init?(key:String) {
        guard let at = ["ears","lock","stone","bear","rabbit","antenna"].firstIndex(of:key) else { return nil }
        self.init(rawValue:at+1)
    }
    /// What it wears on its head, as the shader numbers it.
    var crest:Float { Float(rawValue) }
    /// Added to the ball: width, height, jaw and squareness.
    var head:V {
        switch self {
        case .ears: V(0.30,-0.10,0.17,0)
        case .lock: V(0.26,-0.06,0.17,0)
        case .stone: V(0.24,-0.08,0.10,2.4)
        default: V(0.26,-0.08,0.17,0)
        }
    }
}

/// How a head stands: its silhouette, where it looks, how it leans and whether its eyes are dark. The same rules as `crew/avatar.rs`.
struct Stance:Equatable {
    var form = Silhouette.ears, look = SIMD2<Float>.zero, tilt:Float = 0, dark = false
    static let bruh = Stance()

    private static let hues:[Double] = [0.60,0.07,0.38,0.91,0.74,0.145,0.49,0,0.27,0.82]
    private static let ways:[(Float,Float,Float)] = [(-0.55,-0.10,0.10),(0.55,0.05,-0.06),(0.10,-0.55,0.16),(-0.35,0.40,-0.14),(0.50,-0.40,-0.12),(0,0.10,0.18),(-0.60,0.15,0)]
    private static func hue(_ n:Int) -> Double { n < 30 ? hues[n%10]+Double(n/10)*0.033 : (Double(n)*0.61803).truncatingRemainder(dividingBy:1) }

    /// The one of the agent of that number.
    init(tone n:Int) {
        let way = Self.ways[n%7]
        form = Silhouette.team[(n+n/5)%5]; look = SIMD2(way.0,way.1); tilt = way.2; dark = (0.11..<0.56).contains(Self.hue(n))
    }
    init() {}
    /// The computer sends the seven colours of an agent and not its number, which is read back from the hue of the one in the middle.
    init(colors:[UInt32]) {
        guard colors.count == 7 else { self.init(); return }
        let c = colors[2], r = Double(c>>16 & 255), g = Double(c>>8 & 255), b = Double(c & 255)
        let most = max(r,g,b), span = most-min(r,g,b)
        guard span > 0 else { self.init(); return }
        let turn = most == r ? (g-b)/span : most == g ? 2+(b-r)/span : 4+(r-g)/span
        let hue = (turn/6+1).truncatingRemainder(dividingBy:1)
        func away(_ n:Int) -> Double { let d = abs(Self.hue(n)-hue).truncatingRemainder(dividingBy:1); return min(d,1-d) }
        self.init(tone:(0..<30).min { away($0) < away($1) } ?? 0)
        // The silhouette goes over the first colour, unless the computer is from before.
        if let said = Silhouette(rawValue:Int(colors[0]>>24)) { form = said }
        // Those of ink and of the deep palettes keep white eyes.
        if Double(colors[3]>>16 & 255)*0.3+Double(colors[3]>>8 & 255)*0.59+Double(colors[3] & 255)*0.11 < 120 { dark = false }
    }
    /// The same colours with another silhouette said over them.
    static func colors(_ colors:[UInt32],as form:Silhouette) -> [UInt32] {
        guard let first = colors.first else { return colors }
        return [first & 0xFFFFFF | UInt32(form.rawValue)<<24]+colors.dropFirst()
    }
    /// The seven colours of a number, for the faces the phone makes by itself.
    static func colors(_ n:Int) -> [UInt32] {
        let band = (n/10)%3, depth = [1.0,0.76,0.92][band], wash = [1.0,1.0,0.62][band]
        return [(0.0,0.14,1.0),(-0.02,0.52,0.98),(0,0.78,0.94),(0.035,0.66,1),(0.07,0.36,1),(-0.05,0.64,0.84),(0.05,0.20,1)].map { shift,sat,light in
            var r:CGFloat = 0, g:CGFloat = 0, b:CGFloat = 0, a:CGFloat = 0
            let h = (hue(n)+shift).truncatingRemainder(dividingBy:1)
            UIColor(hue:h < 0 ? h+1 : h,saturation:sat*wash,brightness:light*depth,alpha:1).getRed(&r,green:&g,blue:&b,alpha:&a)
            return UInt32((r*255).rounded())<<16 | UInt32((g*255).rounded())<<8 | UInt32((b*255).rounded())
        }
    }
}
