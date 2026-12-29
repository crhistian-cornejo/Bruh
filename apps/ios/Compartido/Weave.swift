import SwiftUI

/// The colour of the island and of the lock screen: the same grain that hugs the right of the notch on the computer
/// (`app/src/notch/weave.rs`), with its measures. The system draws the island from a still and lets no shader in, so each one is
/// made here, point by point, and changes a little every time Bruh can tell.
nonisolated struct Cloth:Hashable, Sendable {
    /// Six tones from the palest to the deepest, and the accent.
    let ramp:[SIMD3<Float>], accent:SIMD3<Float>

    static let own = Cloth(ramp:[0xffe2b8,0xffc46b,0xff9a3d,0xff6f2e,0xf0473a,0xd6305c].map(tone),accent:tone(0x9a7bff))

    /// The colours of the cover, which come as the vivid one and the average.
    static func cover(_ colors:[UInt32]) -> Cloth {
        guard let first = colors.first else { return own }
        let vivid = hsl(tone(first)), average = hsl(tone(colors.count > 1 ? colors[1] : first))
        // The short way round to the average, never so far that the gradient looks split in two.
        let way = turn(average.x-vivid.x+0.5)-0.5, drift = abs(way) < 0.03 ? 0.1 : min(0.16,max(-0.16,way))
        // A black and white cover gives a silver wash.
        let c = tone(first), top = c.max(), soft = min(1,max(0.04,top > 0 ? (top-c.min())/top*1.5 : 0))
        func thread(_ t:Float,_ s:Float,_ l:Float) -> SIMD3<Float> { rgb(turn(vivid.x+t),s*soft,l) }
        return Cloth(ramp:[thread(-drift*0.3,1,0.86),thread(-drift*0.15,1,0.74),thread(0,1,0.64),thread(drift*0.35,0.95,0.58),thread(drift*0.7,0.85,0.56),thread(drift,0.72,0.54)],
                     accent:thread(-0.3,0.9,0.72))
    }
    /// The colours of who works, shared out from the palest tone to the deepest. Whoever has none leaves the place to the others.
    static func crew(_ clients:[String]) -> Cloth {
        var colours = [SIMD3<Float>]()
        for hex in clients.compactMap({ hues[$0] }) { let one = hsl(tone(hex)); if !colours.contains(one) { colours.append(one) } }
        guard !colours.isEmpty else { return own }
        func thread(_ c:SIMD3<Float>,_ t:Float,_ l:Float) -> SIMD3<Float> { rgb(turn(c.x+t),min(0.88,max(0.62,c.y)),l) }
        // One alone walks a little round the wheel as it gets deeper; several give the change of colour themselves.
        let walk:Float = colours.count == 1 ? 0.075 : 0
        func share(_ i:Int) -> SIMD3<Float> { colours[(i*min(6,colours.count)/6) % colours.count] }
        return Cloth(ramp:[thread(share(0),walk,0.86),thread(share(1),walk*0.6,0.78),thread(share(2),0,0.72),thread(share(3),0,0.67),thread(share(4),-walk*0.6,0.65),thread(share(5),-walk,0.62)],
                     accent:thread(colours[0],-0.3,0.72))
    }
    private static let hues:[String:UInt32] = ["claude":0xe08562,"codex":0x8b90ff,"antigravity":0x4f9dff]

    private static func tone(_ hex:UInt32) -> SIMD3<Float> { .init(Float(hex >> 16 & 255),Float(hex >> 8 & 255),Float(hex & 255))/255 }
    private static func turn(_ v:Float) -> Float { v-v.rounded(.down) }
    private static func hsl(_ c:SIMD3<Float>) -> SIMD3<Float> {
        let top = c.max(), low = c.min(), l = (top+low)/2, d = top-low
        guard d > 0.0001 else { return .init(0,0,l) }
        let h = top == c.x ? (c.y-c.z)/d : top == c.y ? (c.z-c.x)/d+2 : (c.x-c.y)/d+4
        return .init(turn(h/6),d/(1-abs(2*l-1)),l)
    }
    private static func rgb(_ h:Float,_ s:Float,_ l:Float) -> SIMD3<Float> {
        let a = s*min(l,1-l)
        func one(_ n:Float) -> Float { let k = (n+h*12).truncatingRemainder(dividingBy:12); return l-a*max(-1,min(k-3,9-k,1)) }
        return .init(one(0),one(8),one(4))
    }
}

nonisolated enum Weave {
    private static func smooth(_ from:Float,_ to:Float,_ v:Float) -> Float { let t = min(1,max(0,(v-from)/(to-from))); return t*t*(3-2*t) }
    private static func mix(_ a:Float,_ b:Float,_ t:Float) -> Float { a+(b-a)*t }
    /// Tied to the points of the screen, so that the grain belongs to the surface and holds still while the light moves under it.
    private static func hash(_ x:Int32,_ y:Int32,_ seed:UInt32) -> Float {
        var n = UInt32(bitPattern:x) &* 0x9e37_79b1 ^ UInt32(bitPattern:y) &* 0x85eb_ca77 ^ seed
        n = (n ^ n >> 16) &* 0x7feb_352d
        n = (n ^ n >> 15) &* 0x846c_a68b
        return Float((n ^ n >> 16) >> 8)/16_777_215
    }
    private static func grit(_ x:Int32,_ y:Int32,_ seed:UInt32) -> Float {
        let fine = hash(x,y,seed)+hash(x,y,seed ^ 0x517c_c1b7)-1
        let tooth = hash(x >> 1,y >> 1,seed ^ 0x94d0_49bb)+hash(x >> 1,y >> 1,seed ^ 0x2545_f491)-1
        return fine*0.72+tooth*0.28
    }
    /// A mask, a grain to a point, that goes from `most` to nothing between two heights: what it covers ends in loose grains.
    static func fall(_ size:CGSize,from:Float,to:Float,most:Float) -> CGImage? {
        let w = Int(size.width.rounded(.up)), h = Int(size.height.rounded(.up))
        guard w > 0, h > 0 else { return nil }
        var bytes = [UInt8](repeating:0,count:w*h*4)
        for y in 0..<h {
            for x in 0..<w {
                // Not a straight line: it hangs lower on one side, as cloth does.
                let u = Float(x)/Float(w), v = Float(y)/Float(h), hang = 0.06*sin(u*4.1+0.6)+0.05*u
                let level = 1-smooth(from,to,v-hang), band = min(1,min(1-level,level)*3)
                let lit = min(1,max(0,level+grit(Int32(x),Int32(y),0x243f_6a88)*0.34*band))
                bytes[(y*w+x)*4+3] = UInt8(lit*most*255)
            }
        }
        guard let space = CGColorSpace(name:CGColorSpace.sRGB), let data = CGDataProvider(data:Data(bytes) as CFData) else { return nil }
        return CGImage(width:w,height:h,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:w*4,space:space,bitmapInfo:CGBitmapInfo(rawValue:CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider:data,decode:nil,shouldInterpolate:false,intent:.defaultIntent)
    }
    /// How far the lower part, with its rows and its times, is under a calmer light.
    private static func veil(_ y:Float,_ end:Float) -> Float { smooth(end-56,end+34,y) }
    /// How much light there is `x` points in from the right edge and `y` from the top.
    static func wash(_ x:Float,_ y:Float,reach:Float,end:Float,_ t:Float) -> Float {
        let sway = 0.58*sin(x*0.026+y*0.038+t*0.42)+0.42*cos(x*0.018-y*0.052-t*0.29), diffused = veil(y,end)
        let span = max(12,reach*mix(1,0.84,diffused)+sway*11), u = min(1,max(0,x)/span)
        let near = u*mix(2.25,1.78,diffused), bell = exp(-near*near), tail = pow(1-smooth(0,1,u),mix(1.75,2.05,diffused))
        let across = (mix(0.56,0.42,diffused)*bell+mix(0.44,0.58,diffused)*tail)*(1-smooth(0.84,1,u))
        return min(1,max(0,across*mix(1,0.48,diffused)*(0.94+0.06*sway)))
    }
    private static func shade(_ cloth:Cloth,_ level:Float,_ diffused:Float,_ x:Float,_ y:Float,_ t:Float,_ a:Float,_ b:Float) -> SIMD3<Float> {
        let warp = 0.55*sin(y*0.028-t*0.27)+0.45*cos(x*0.024+t*0.21)
        let fold = 0.62*sin(x*0.036-y*0.044+t*0.36+warp*0.85)+0.38*cos(x*0.020+y*0.031-t*0.24)
        let p = min(5,max(0,(1-level)*3.4+0.85+diffused*1.1+fold*1.1+b*0.4)), i = min(4,Int(p)), f = smooth(0,1,p-Float(i))
        var c = cloth.ramp[i]+(cloth.ramp[i+1]-cloth.ramp[i])*f
        let pool = 0.5+0.5*sin(x*0.028+y*0.040-t*0.31+1.1)
        c += (cloth.accent-c)*(0.14*pool*pool*level)
        c *= mix(1,0.86,diffused)
        let lum = 0.2126*c.x+0.7152*c.y+0.0722*c.z
        return (c+a*(0.045+0.058*smooth(0.06,0.55,lum))*mix(1,0.82,diffused)).clamped(lowerBound:.zero,upperBound:.one)
    }
    /// The strip of the right, `size` in points, over the black it melts into. `strength` is how present it is.
    static func strip(_ size:CGSize,scale:Int,cloth:Cloth,end:CGFloat,strength:Float,at t:Float) -> CGImage? {
        let reach = Float(size.width)-12
        return woven(size,scale:scale,cloth:cloth,strength:strength,at:t) { x,y in (wash(x,y,reach:reach,end:Float(end),t),veil(y,Float(end))) }
    }
    /// A low arc over the whole of the lower edge, as a dawn: at the corners a little of it is left.
    static func dawn(_ size:CGSize,scale:Int,cloth:Cloth,strength:Float) -> CGImage? {
        let w = Float(size.width), h = Float(size.height)
        return woven(size,scale:scale,cloth:cloth,strength:strength,at:0) { x,y in
            let u = (x-w/2)/(w*0.6), v = (h-y)/h, far = min(1,(u*u+v*v).squareRoot())
            return (0.82*(1-smooth(0,1,far)),0)
        }
    }
    /// Any light, given as how much there is and how calm it is at each point from the right and from the top.
    private static func woven(_ size:CGSize,scale:Int,cloth:Cloth,strength:Float,at t:Float,_ light:(Float,Float) -> (Float,Float)) -> CGImage? {
        let w = Int(size.width)*scale, h = Int(size.height)*scale, inv = 1/Float(scale)
        guard w > 0, h > 0 else { return nil }
        var bytes = [UInt8](repeating:0,count:w*h*4)
        for py in 0..<h {
            let y = (Float(py)+0.5)*inv
            for px in 0..<w {
                let x = Float(size.width)-(Float(px)+0.5)*inv, (level,diffused) = light(x,y)
                if level <= 0.002 { continue }
                let gx = Int32(w-px), gy = Int32(py), a = grit(gx,gy,0x243f_6a88), b = grit(gx,gy,0x85a3_08d3)
                // It comes apart into the black grain by grain, as ink on rough dark glass.
                let band = min(1,max(0,min(1-level,level*2.8))), lit = min(1,max(0,level+a*0.16*band))
                let alpha = smooth(0.015,0.96,lit)*strength
                if alpha <= 0.003 { continue }
                let c = shade(cloth,lit,diffused,x,y,t,a,b)*alpha*255, at = (py*w+px)*4
                (bytes[at],bytes[at+1],bytes[at+2],bytes[at+3]) = (UInt8(c.x),UInt8(c.y),UInt8(c.z),UInt8(alpha*255))
            }
        }
        guard let space = CGColorSpace(name:CGColorSpace.sRGB), let data = CGDataProvider(data:Data(bytes) as CFData) else { return nil }
        return CGImage(width:w,height:h,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:w*4,space:space,bitmapInfo:CGBitmapInfo(rawValue:CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider:data,decode:nil,shouldInterpolate:false,intent:.defaultIntent)
    }
}

/// The grain behind what is said, from the right edge in. Still, and with little memory: the system gives the island very little.
struct Woven:View {
    let cloth:Cloth, step:Int
    /// Where the rows or the times begin, that need a calmer light.
    var end:CGFloat = 48
    var strength:Float = 0.82
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        GeometryReader { box in
            let size = CGSize(width:min(188,box.size.width.rounded(.up)),height:min(220,box.size.height.rounded(.up)))
            if let image = Weave.strip(size,scale:2,cloth:cloth,end:end,strength:strength,at:reduced ? 0 : Float(step % 4096)*0.6) {
                Image(decorative:image,scale:2).resizable().frame(width:size.width,height:box.size.height).frame(maxWidth:.infinity,alignment:.trailing)
                    .id(step).transition(.opacity)
            }
        }
        .accessibilityHidden(true).allowsHitTesting(false)
    }
}
