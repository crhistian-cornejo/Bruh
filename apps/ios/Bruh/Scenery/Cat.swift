import CoreGraphics
import Foundation
import simd

/// The little cat that walks along the top of the field, drawn from shapes as on the computer (`app/src/landscape/cat.rs`).
nonisolated enum Cat {
    static let wide = 66, tall = 50
    static let steps = 12
    static let stride = 30.0
    enum Pose:Hashable { case walking(Int), sitting(Int) }
    /// Sitting it moves its tail now and then, and closes its eyes.
    static func rest(_ time:Double) -> Int {
        func part(_ x:Double) -> Double { x-floor(x) }
        let tail = part(time/5.2)
        if part((time+1)/4.3) < 0.04 { return 3 }
        return tail < 0.07 ? 1 : tail < 0.17 ? 2 : tail < 0.24 ? 1 : 0
    }

    private typealias P = SIMD2<Double>
    private static func rod(_ p:P,_ a:P,_ b:P,_ r:Double) -> Double {
        let pa = p-a, ba = b-a
        let h = min(max(dot(pa,ba)/max(dot(ba,ba),1e-9),0),1)
        return length(pa-ba*h)-r
    }
    private static func ball(_ p:P,_ c:P,_ r:Double) -> Double { length(p-c)-r }
    private static func corner(_ p:P,_ a:P,_ b:P,_ c:P) -> Double {
        let e = [b-a,c-b,a-c], v = [p-a,p-b,p-c]
        var near = Double.infinity, side = Double.infinity
        let turn = e[0].x*e[2].y-e[0].y*e[2].x
        let sign = turn < 0 ? -1.0 : 1.0
        for i in 0..<3 {
            let q = v[i]-e[i]*min(max(dot(v[i],e[i])/dot(e[i],e[i]),0),1)
            near = min(near,dot(q,q))
            side = min(side,sign*(v[i].x*e[i].y-v[i].y*e[i].x))
        }
        return -near.squareRoot()*(side < 0 ? -1 : 1)
    }
    private static func melt(_ a:Double,_ b:Double,_ k:Double) -> Double {
        let h = min(max(0.5+0.5*(b-a)/k,0),1)
        return b+(a-b)*h-k*h*(1-h)
    }
    private static func tail(_ p:P,_ c:[P],_ thick:Double) -> Double {
        func at(_ t:Double) -> P {
            let u = 1-t
            let start = c[0]*(u*u*u), first = c[1]*(3*u*u*t)
            let second = c[2]*(3*u*t*t), end = c[3]*(t*t*t)
            return start+first+second+end
        }
        var near = Double.infinity
        for i in 0..<9 {
            let t = Double(i)/9
            near = min(near,rod(p,at(t),at(Double(i+1)/9),thick*(1-0.4*t)))
        }
        return near
    }
    private static func head(_ p:P,_ c:P) -> Double {
        let q = p-c
        var skull = melt(ball(q,P(0,0),6.9),ball(q,P(4.6,2.6),3.3),2)
        skull = min(skull,corner(q,P(-6.4,-2.6),P(-4.6,-11.2),P(0,-6)))
        return min(skull,corner(q,P(0.6,-6.2),P(4.6,-11),P(6,-2.8)))
    }
    private struct Shape { let near, far:Double, eye:P }
    private static func walking(_ p:P,_ step:Int) -> Shape {
        let turn = Double.pi*2, phase = Double(step)/Double(steps)*turn
        let bob = 0.8*sin(2*phase)
        func up(_ x:Double,_ y:Double) -> P { P(x,y+bob) }
        func leg(_ hip:P,_ off:Double,_ back:Bool) -> Double {
            let a = phase+off
            let foot = P(hip.x+6.8*cos(a),46.8-4.2*max(-sin(a),0))
            let knee = P((hip.x+foot.x)/2+(back ? -2.2 : 1.4),(hip.y+foot.y)/2)
            return min(rod(p,hip,knee,3),min(rod(p,knee,foot,2),rod(p,foot,P(foot.x+2.2,foot.y+0.3),1.6)))
        }
        let trunk = melt(rod(p,up(19,28.5),up(40,27.5),7),ball(p,up(42,27),6.6),4)
        let neck = melt(trunk,rod(p,up(43,25),up(50,19),4.6),3.5)
        let sway = 3*sin(phase)
        let body = min(melt(neck,tail(p,[up(14,25),up(4,26),P(3+sway*0.4,12+bob),P(8+sway,5+bob)],2.3),2),head(p,up(53,17.5)))
        let near = melt(body,min(leg(up(18.5,31),0,true),leg(up(41.5,31),turn*0.25,false)),1.6)
        return Shape(near:near,far:min(leg(up(21.5,31),turn*0.5,true),leg(up(38.5,31),turn*0.75,false)),eye:up(56,16.8))
    }
    private static func sitting(_ p:P,_ pose:Int) -> Shape {
        let lift = pose < 3 ? Double(pose)*4.5 : 0
        let back = melt(ball(p,P(25,36.5),10.6),rod(p,P(30,31),P(36.5,21.5),7),7)
        var front = melt(back,rod(p,P(38.5,27),P(40,45),2.9),2.5)
        front = min(front,min(rod(p,P(40,46.4),P(43,46.6),1.9),rod(p,P(25,46),P(33,46.4),2.1)))
        let all = melt(front,tail(p,[P(18,45.5),P(10,48.5),P(5,46-lift),P(3,40-lift*1.4)],2.4),1.5)
        let c = P(40.5,13.5)
        return Shape(near:min(all,head(p,c)),far:.infinity,eye:P(c.x+3.2,c.y-0.6))
    }

    /// One frame. Looking to the left it is the same, mirrored.
    static func image(_ pose:Pose,left:Bool,dark:Bool) -> CGImage? {
        var pixels = [UInt8](repeating:0,count:wide*tall*4)
        let level = dark ? 1.0 : 0.0, strength = dark ? 1.0 : 0.86
        for y in 0..<tall {
            for x in 0..<wide {
                let p = P(Double(x)+0.5,Double(y)+0.5)
                func shape(_ p:P) -> Shape { switch pose { case .walking(let step): walking(p,step); case .sitting(let rest): sitting(p,rest) } }
                let here = shape(p)
                let open:Bool = if case .sitting(let rest) = pose { rest < 3 } else { true }
                var alpha = 0.0
                if here.near < 0 {
                    if abs(p.x-here.eye.x) < 1.1 && abs(p.y-here.eye.y) < (open ? 1.6 : 0.6) { alpha = 0 }
                    else { alpha = shape(p+P(1,-1.8)).near > 0 ? 0.62 : (x+y)%2 == 0 ? 0.44 : 0.33 }
                } else if here.far < 0 { alpha = 0.24 }
                if alpha == 0 { continue }
                let at = (y*wide+(left ? wide-1-x : x))*4, value = alpha*strength
                let shade = UInt8(level*value*255)
                pixels[at] = shade; pixels[at+1] = shade; pixels[at+2] = shade; pixels[at+3] = UInt8(value*255)
            }
        }
        guard let provider = CGDataProvider(data:Data(pixels) as CFData) else { return nil }
        return CGImage(width:wide,height:tall,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:wide*4,space:CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo:CGBitmapInfo(rawValue:CGImageAlphaInfo.premultipliedLast.rawValue),provider:provider,decode:nil,shouldInterpolate:false,intent:.defaultIntent)
    }
}
