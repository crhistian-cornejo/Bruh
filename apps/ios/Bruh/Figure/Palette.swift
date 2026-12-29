import SwiftUI

let palettes:[[Color]] = [
    // The colours of Bruh, those of his icon.
    [0xe6d2f4,0xff6aa8,0xff5a86,0xff9238,0xffc84a,0x6fbdf2,0xffb04a],
    [0xe9faff,0x889af9,0x6853ef,0x308dff,0x50f5eb,0x7467ec,0xc8faff],
    [0xffefbd,0xffb873,0xff5478,0xb34ae7,0x813dff,0xfa85d8,0xffdfad],
    [0xe4ffd8,0x5ce2b5,0x16b1aa,0x2ee385,0xe0ff77,0x368a87,0x95fcdc]
].map { row in row.map { n in Color(red:Double(n>>16)/255,green:Double(n>>8 & 255)/255,blue:Double(n & 255)/255) } }

typealias V = SIMD4<Float>

extension Color {
    var vector:V {
        let c = resolve(in:EnvironmentValues())
        return V(c.red,c.green,c.blue,1)
    }
}

extension Mood {
    var eyes: V {
        switch self {
        case .warm: return V(0.19,0.19,0.49,0)
        case .listening: return V(0.19,0.24,0,0.04)
        case .curious: return V(0.16,0.21,0,0.23)
        case .thinking: return V(0.14,0.15,0,-0.12)
        case .unsure: return V(0.15,0.19,-0.38,0.2)
        case .delighted: return V(0.22,0.21,0.61,0)
        case .startled: return V(0.22,0.28,0,0)
        case .angry: return V(0.19,0.2,-0.63,0)
        case .deflated: return V(0.14,0.13,-0.54,0)
        default: return V(0.15,0.175,0,0)
        }
    }
}
