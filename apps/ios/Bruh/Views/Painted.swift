import SwiftUI

/// Code with the colours of the computer: the same highlighter, which travels inside the app (`crates/code`).
enum Painted {
    private final class Kept { let text:AttributedString; init(_ text:AttributedString) { self.text = text } }
    @MainActor private static let kept:NSCache<NSString,Kept> = { let cache = NSCache<NSString,Kept>(); cache.countLimit = 200; return cache }()

    @MainActor static func text(_ text:String,language:String) -> AttributedString {
        guard !language.isEmpty else { return AttributedString(text) }
        let drawn = Paint.shared.drawn
        let key = (drawn ? "+" : "")+language+"\n"+text as NSString
        if let found = kept.object(forKey:key) { return found.text }
        let made = paint(text,Wire.ink(text,language:language),drawn:drawn)
        kept.setObject(Kept(made),forKey:key)
        return made
    }
    /// Spans come in order and in bytes: the text is put together piece by piece. `mark` is the piece of a line that changed.
    static func paint(_ text:String,_ spans:[[Int]],mark:[Int] = [],tint:Color? = nil,drawn:Bool = false) -> AttributedString {
        let bytes = Array(text.utf8)
        var edges = Set([0,bytes.count])
        for span in spans where span.count == 4 { edges.insert(span[0]); edges.insert(span[1]) }
        if mark.count == 2 { edges.insert(mark[0]); edges.insert(mark[1]) }
        let cuts = edges.filter { $0 >= 0 && $0 <= bytes.count }.sorted()
        var made = AttributedString(), next = 0
        for (from,to) in zip(cuts,cuts.dropFirst()) {
            var piece = AttributedString(String(decoding:bytes[from..<to],as:UTF8.self))
            while next < spans.count && spans[next].count == 4 && spans[next][1] <= from { next += 1 }
            if next < spans.count, spans[next].count == 4, spans[next][0] <= from, to <= spans[next][1] {
                let (day,night) = (spans[next][2],spans[next][3])
                piece.foregroundColor = day < 0 || night < 0 ? Color.ink2 : drawn ? Tint.over(UInt32(day),UInt32(night)) : Color(day:UInt32(day),night:UInt32(night))
            }
            if let tint, mark.count == 2, mark[0] <= from, to <= mark[1] { piece.backgroundColor = tint.opacity(0.34) }
            made += piece
        }
        return made
    }
}

/// The colours of code over a background with something drawn go towards black or white, only as much as it takes to read them on
/// its worst patch: the rule of `code_on_place` on the computer, with the box of the phone, which is a little stronger.
nonisolated enum Tint {
    static let day = mix(0xBEBEBE,0,0.06), night = mix(0x545454,0xFFFFFF,0.06)
    static func over(_ light:UInt32,_ dark:UInt32) -> Color { Color(day:readable(light,day),night:readable(dark,night)) }
    static func readable(_ colour:UInt32,_ ground:UInt32,least:Double = 4.5) -> UInt32 {
        let end:UInt32 = Self.light(ground) < 0.18 ? 0xFFFFFF : 0
        return (0...25).lazy.map { mix(colour,end,Double($0)*0.04) }.first { contrast($0,ground) >= least } ?? end
    }
    static func light(_ c:UInt32) -> Double {
        func part(_ c:UInt32) -> Double { let v = Double(c&255)/255; return v <= 0.04045 ? v/12.92 : pow((v+0.055)/1.055,2.4) }
        return 0.2126*part(c>>16)+0.7152*part(c>>8)+0.0722*part(c)
    }
    static func contrast(_ a:UInt32,_ b:UInt32) -> Double { let (x,y) = (light(a),light(b)); return (max(x,y)+0.05)/(min(x,y)+0.05) }
    static func mix(_ a:UInt32,_ b:UInt32,_ t:Double) -> UInt32 {
        [16,8,0].reduce(0) { all,shift in
            let x = Double(a>>shift&255), y = Double(b>>shift&255)
            return all | UInt32((x+(y-x)*t).rounded())<<shift
        }
    }
}
