import SwiftUI

enum Mood: String, CaseIterable {
    case calm = "Calma", warm = "Saludo", listening = "Escuchando", curious = "Curiosidad", thinking = "Pensando"
    case unsure = "Duda", delighted = "Alegría", startled = "Sorpresa", angry = "Error", deflated = "En pausa"

    var colors:[Color] {
        let hex:[Int]
        switch self {
        // At rest he is as in his icon.
        case .calm, .warm: return palettes[0]
        case .listening: hex = [0xd6f4ff,0x71bffa,0x50c0fa,0x8beaa8,0xe7ff84,0x63c9bb,0xb1eefe]
        case .curious: hex = [0xdbc1ff,0x8481fc,0x68cbff,0x79f698,0xe0ff75,0x66d9ba,0xa0c7ff]
        case .thinking: hex = [0xc0ccff,0x6f65d9,0xbb6ada,0xa858cc,0xf498ca,0x8765c2,0xbfdfff]
        case .unsure: hex = [0xe4e4f8,0xa29dc1,0xa7accc,0xa5c3b4,0xffe898,0x9a96b2,0xdcebec]
        case .delighted: hex = [0xffbbec,0xff69c1,0xff967b,0xffcf47,0xfff689,0xff8dcc,0xffdfb6]
        case .startled: hex = [0xe1f9ff,0x9fd4ff,0xb0e7ff,0xb7eee8,0xffec86,0x93bcdc,0xcafff3]
        case .angry: hex = [0xffc657,0xf87512,0xc82b08,0xee2363,0xac0f4d,0xe1443c,0xff9d52]
        case .deflated: hex = [0x9fb0cd,0x565a91,0x515989,0x606f98,0x669780,0x555786,0xb8bbde]
        }
        return hex.map { n in Color(red:Double(n>>16)/255,green:Double(n>>8 & 255)/255,blue:Double(n & 255)/255) }
    }
    /// Width, height, contour harmonic and vertical place of the head: the same in every mood, so the shape is the one the user chose.
    static let outline = V(0.99,1,0.015,0)
}
