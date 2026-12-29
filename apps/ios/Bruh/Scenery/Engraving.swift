import CoreGraphics
import Foundation

/// The landscape behind a conversation, the same one the computer draws (`app/src/landscape/engrave.rs`): ridges with mist,
/// pines and grass, all of it engraved with little dots. One dot is one point; it is drawn once and kept.
nonisolated struct Engraving:Hashable, Sendable {
    /// Of the whole background, and the line it all stands on: the top of the field.
    let width:Int, height:Int, foot:Int
    /// Under what floats at the top.
    let moonTop:Int
    let dark:Bool
    /// Only one depth of the land, for the welcome, where they slide past each other; nil is the whole of it, as behind a chat.
    var part:Part?
    nonisolated enum Part:CaseIterable, Sendable { case far, middle, near }

    private struct Ridge { let base, high, long:Double, seed:Int32, ink, mist:Double }
    private enum Dot { case solid(Double), sign(Double,Double) }

    var full:Bool { foot > 330 }
    private var top:Double { max(0,full ? max(Double(foot)*0.36,Double(foot)-330) : Double(foot)-96) }
    private var ridges:[Ridge] {
        if !full { return [Ridge(base:14,high:54,long:150,seed:21,ink:0.19,mist:26),Ridge(base:2,high:26,long:90,seed:47,ink:0.24,mist:16)] }
        let k = min((Double(foot)-top)/330,1)
        return [Ridge(base:96*k,high:215*k,long:330,seed:3,ink:0.19,mist:78*k),Ridge(base:46*k,high:138*k,long:230,seed:33,ink:0.25,mist:58*k),Ridge(base:12*k,high:62*k,long:170,seed:61,ink:0.31,mist:40*k)]
    }

    static func hash(_ x:Int32,_ y:Int32) -> Double {
        var n = UInt32(bitPattern:x) &* 0x9E3779B1 ^ UInt32(bitPattern:y) &* 0x85EBCA77
        n = (n^(n>>15)) &* 0xC2B2AE3D
        n ^= n>>13
        n = n &* 0x27D4EB2F
        return Double(n^(n>>16))/Double(UInt32.max)
    }
    static func smooth(_ t:Double) -> Double { let t = min(max(t,0),1); return t*t*(3-2*t) }
    private static func noise(_ x:Double,_ seed:Int32) -> Double {
        let i = floor(x), f = smooth(x-i)
        return hash(Int32(i),seed)*(1-f)+hash(Int32(i)+1,seed)*f
    }
    private static func cloud(_ x:Double,_ y:Double,_ seed:Int32) -> Double {
        let ix = floor(x), iy = floor(y), fx = smooth(x-ix), fy = smooth(y-iy)
        let a = Int32(ix)+seed &* 131, b = Int32(iy)
        let up = hash(a,b)*(1-fx)+hash(a+1,b)*fx, down = hash(a,b+1)*(1-fx)+hash(a+1,b+1)*fx
        return up*(1-fy)+down*fy
    }
    private static func crest(_ x:Double,_ long:Double,_ seed:Int32) -> Double {
        var sum = 0.0, size = 0.56, step = 1.0
        for n in 0..<5 {
            sum += size*(1-abs(2*noise(x/long*step+Double(n)*7.3,seed+Int32(n))-1))
            size *= 0.48; step *= 2.1
        }
        return sum
    }
    /// Where the ridge starts at this column.
    private func line(_ ridge:Ridge,_ x:Double) -> Double {
        let u = x/Double(width)*2-1
        let open = 0.5+0.5*Self.smooth(min(abs(u)*1.15,1))
        return Double(foot)-ridge.base-ridge.high*open*Self.crest(x+900,ridge.long,ridge.seed)
    }
    /// Which ridges a depth is made of; a short sky has no middle one. The nearest carries the pines and the field.
    private func drawn(_ count:Int) -> [Int] {
        switch part {
        case nil: Array(0..<count)
        case .far: [0]
        case .middle: count > 2 ? [1] : []
        case .near: [count-1]
        }
    }
    /// Where this depth starts, column by column: what is behind it must not show through.
    func crest(every step:Double = 3) -> [CGPoint] {
        let ridges = ridges, own = drawn(ridges.count)
        guard !own.isEmpty else { return [] }
        return stride(from:0,through:Double(width)+step,by:step).map { x in CGPoint(x:x,y:own.map { line(ridges[$0],x+0.5) }.min() ?? Double(foot)) }
    }
    /// The sky ends here: a star under it would show through a mountain.
    func skyline(_ x:Double) -> Double { ridges.map { line($0,x) }.min() ?? Double(foot) }

    private func pine(_ x:Double,_ y:Double,_ nearest:Ridge) -> Double {
        let apart = 10.0, at = Int32(floor(x/apart))
        var most = 0.0
        for n in (at-2)...(at+2) {
            let mid = (Double(n)+0.5+(Self.hash(n,77)-0.5)*0.7)*apart
            let u = abs(mid/Double(width)*2-1)
            let crowd = min(max((u-0.4)/0.5,0),1)*(0.55+0.45*Self.noise(mid/70,81))
            if Self.hash(n,78) > 0.25+crowd { continue }
            let tall = (15+44*crowd*(0.55+0.45*Self.hash(n,79)))*(full ? 1 : 0.6)
            let root = line(nearest,mid)+6
            let t = (y-(root-tall))/tall
            if t < 0 || t > 1 { continue }
            let tier = t*max((tall/6.5).rounded(),3)
            let half = tall*0.24*t*(0.45+0.55*(tier-floor(tier)))+0.6
            let inside = half-abs(x-mid)
            if inside > 0 { most = max(most,min(inside/half,1)) }
        }
        return most
    }

    /// Where the dots land. Each column writes only its own, so several can be engraved at once.
    private struct Pixels:@unchecked Sendable {
        let at:UnsafeMutablePointer<UInt8>
        let width, height:Int
        let level, strength:Double
        func dot(_ x:Int,_ y:Int,_ ink:Double) {
            guard x >= 0, y >= 0, x < width, y < height else { return }
            let alpha = min(ink*strength,255)
            if alpha < 3 { return }
            let place = (y*width+x)*4, shade = UInt8(level*alpha/255)
            at[place] = shade; at[place+1] = shade; at[place+2] = shade; at[place+3] = UInt8(alpha)
        }
    }

    /// The picture: white dots at night and black by day, as opaque as each one is inked.
    func image() -> CGImage? {
        let w = width, h = height
        guard w > 0, h > 0 else { return nil }
        var pixels = [UInt8](repeating:0,count:w*h*4)
        pixels.withUnsafeMutableBufferPointer { buffer in
            let sheet = Pixels(at:buffer.baseAddress!,width:w,height:h,level:dark ? 255 : 0,strength:(dark ? 1 : 0.86)*255)
            ground(sheet)
        }
        let info = CGImageAlphaInfo.premultipliedLast.rawValue
        guard let provider = CGDataProvider(data:Data(pixels) as CFData) else { return nil }
        return CGImage(width:w,height:h,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:w*4,space:CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo:CGBitmapInfo(rawValue:info),provider:provider,decode:nil,shouldInterpolate:false,intent:.defaultIntent)
    }

    private func ground(_ sheet:Pixels) {
        let w = width
        let signs:[[UInt8]] = [[0,0,0,0,0],[0,0,0b010,0,0],[0,0b100,0,0b001,0],[0b001,0,0b100,0,0b010],[0,0b101,0,0b010,0b100],
                               [0b010,0b101,0,0b101,0b010],[0b101,0b010,0b101,0b010,0b101],[0b101,0b111,0b010,0b111,0b101],[0b111,0b101,0b111,0b101,0b111],[0b111,0b111,0b111,0b111,0b111]]
        let start = Int(top), low = min(foot+34,height)
        let ridges = ridges, nearest = ridges[ridges.count-1]
        let own = drawn(ridges.count), grounded = part == nil || part == .near
        // What depends only on the column, once.
        let tops = ridges.map { ridge in (-9..<w+10).map { line(ridge,Double($0)+0.5) } }
        // Column by column, on every core there is: the field waits for this picture.
        DispatchQueue.concurrentPerform(iterations:w) { x in
            let fx = Double(x)+0.5
            let edge = Double(foot)-5+2*Self.noise(fx/60,91)
            let blade = 10*max(Self.noise(fx/1.9,92)-0.5,0)*2*(0.3+0.7*Self.noise(fx/70,93))
            // Nothing grows higher than this.
            let pines = line(nearest,fx)-60
            let room = Engraving.smooth(min(fx,Double(w)-fx)/26)
            for y in 0..<max(low-start,0) {
                let fy = Double(start+y)+0.5
                var found:Dot?
                if grounded && fy > edge-blade {
                    if fy < edge { found = .solid(0.30) }
                    else {
                        let deep = min(max((fy-edge)/34,0),1)
                        found = .sign(0.62-0.34*Self.cloud(fx/30,fy/9,5)-0.3*deep,0.30*(1-deep))
                    }
                } else if grounded && fy > pines, case let inside = pine(fx,fy,nearest), inside > 0 {
                    found = .solid(inside < 0.28 ? 0.31 : (x+y)%2 == 0 ? 0.25 : 0.13)
                } else {
                    for index in own.reversed() {
                        let column = tops[index], head = column[x+9]
                        guard fy >= head else { continue }
                        let ridge = ridges[index], deep = fy-head
                        if deep < 1 { found = .solid(ridge.ink*1.15); break }
                        let lit = min(max((column[x+18]-column[x])/12,-1),1)*0.5+0.5
                        let rock = Self.cloud((fx+deep*0.7)/13,deep/21,ridge.seed)*0.65+Self.cloud((fx+deep*0.7)/5,deep/9,ridge.seed+5)*0.35
                        let mist = exp(-pow(deep/ridge.mist,1.35))
                        found = .sign((0.52*lit+0.62*rock-0.08)*mist,ridge.ink*(0.25+0.75*mist))
                        break
                    }
                }
                guard let found else { continue }
                let seen = 0.92*room
                switch found {
                case .solid(let ink): sheet.dot(x,start+y,ink*seen)
                case .sign(let dense,let ink):
                    let row = y/6, across = x+(row%2)*2
                    let level = Int((min(max(dense+(Self.hash(Int32(across/4),Int32(row))-0.5)*0.12,0),1)*9).rounded())
                    if across%4 == 3 || y%6 == 5 || signs[level][y%6] & (0b100 >> (across%4)) == 0 { continue }
                    sheet.dot(x,start+y,ink*seen)
                }
            }
        }
    }

    // MARK: The sky, as `orb` and `sky_cloud` of the computer: drawn apart from the land, because they move.

    private static let order:[Double] = [0,0.5,0.125,0.625,0.75,0.25,0.875,0.375,0.1875,0.6875,0.0625,0.5625,0.9375,0.4375,0.8125,0.3125]
    private static func dithered(_ x:Int,_ y:Int) -> Double { order[(y%4)*4+x%4] }
    private static func sheet(_ w:Int,_ h:Int,dark:Bool,_ draw:(Pixels) -> Void) -> CGImage? {
        var pixels = [UInt8](repeating:0,count:w*h*4)
        pixels.withUnsafeMutableBufferPointer { buffer in
            draw(Pixels(at:buffer.baseAddress!,width:w,height:h,level:dark ? 255 : 0,strength:(dark ? 1 : 0.86)*255))
        }
        guard let provider = CGDataProvider(data:Data(pixels) as CFData) else { return nil }
        return CGImage(width:w,height:h,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:w*4,space:CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo:CGBitmapInfo(rawValue:CGImageAlphaInfo.premultipliedLast.rawValue),provider:provider,decode:nil,shouldInterpolate:false,intent:.defaultIntent)
    }

    static let orbSide = 112
    /// The moon or the sun, in the ink asked for.
    static func orb(night:Bool,dark:Bool) -> CGImage? {
        let round = 21.0
        return sheet(orbSide,orbSide,dark:dark) { sheet in
            for y in 0..<orbSide {
                for x in 0..<orbSide {
                    let dx = Double(x)+0.5-Double(orbSide)/2, dy = Double(y)+0.5-Double(orbSide)/2, far = hypot(dx,dy)
                    let glow = min(max(1-(far-round)/(56-round),0),1), order = dithered(x,y)
                    var ink = 0.0
                    if night {
                        if far < round {
                            let shade = min(max((hypot(dx+13,dy-4)-15)/15,0),1)
                            let sea = max(cloud((dx+40)/9,(dy+40)/9,17)-0.45,0)*1.3
                            ink = far > 20 && shade > 0.5 ? 0.5 : shade-sea+0.08 > order ? 0.40 : 0.08
                        } else if far >= 22.5 && order < glow*glow*0.55 { ink = 0.05+0.08*glow }
                    } else {
                        let turn = atan2(dy,dx)/(2 * .pi)*16
                        let ray = (turn+0.5)-floor(turn+0.5)-0.5
                        let long = Int(turn.rounded()) % 2 == 0 ? 36.0 : 31.0
                        if far < 19.8 { ink = order < 0.10+0.22*smooth(far/round) ? 0.16 : 0.025 }
                        else if far < round { ink = 0.42 }
                        else if far >= 25 && far < long && abs(ray)*far*(2 * .pi)/16 < 0.8 { ink = 0.30*(1-(far-25)/16) }
                        else if order < glow*glow*glow*0.4 { ink = 0.09*glow }
                    }
                    sheet.dot(x,y,ink)
                }
            }
        }
    }

    static let cloudWide = 200, cloudTall = 50
    /// A heap of cloud, a different one for each seed.
    static func puff(_ seed:Int32,dark:Bool) -> CGImage? {
        let heaps = 4+Int(floor(hash(seed,1)*3)), step = 20+hash(seed,2)*6
        let balls:[(x:Double,y:Double,r:Double)] = (0..<heaps).map { n in
            let from = Double(n)-Double(heaps-1)/2
            let x = 100+from*step+(hash(Int32(n),seed)-0.5)*8
            let swell = max(1-pow(from/Double(heaps)*1.8,2),0)
            let r = 11+13*swell*(0.6+0.4*hash(Int32(n),seed+1))
            return (x,42-r*0.45,r)
        }
        func inside(_ x:Double,_ y:Double) -> Double {
            let most = balls.reduce(-Double.infinity) { max($0,$1.r-hypot(x-$1.x,y-$1.y)) }
            return min(most,42-y)+(cloud(x/7,y/5,seed+2)-0.5)*2
        }
        return sheet(cloudWide,cloudTall,dark:dark) { sheet in
            for y in 0..<cloudTall {
                for x in 0..<cloudWide {
                    let fx = Double(x)+0.5, fy = Double(y)+0.5, deep = inside(fx,fy)
                    let ends = smooth(min(fx,Double(cloudWide)-fx)/40)
                    let alpha:Double
                    if deep > 0 && deep < 1 && fy < 37 { alpha = 0.19*smooth((37-fy)/9) }
                    else if deep >= 1 && dithered(x,y) < 0.26*smooth((42-fy)/18)*(1-smooth((deep-2)/12)*0.6) { alpha = 0.13 }
                    else if y == 38 && inside(fx,36) > 0 && noise(fx/11,seed+Int32(y)) > 0.3 { alpha = 0.12 }
                    else { continue }
                    sheet.dot(x,y,alpha*ends)
                }
            }
        }
    }
}
