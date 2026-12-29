import SwiftUI
import UIKit

/// The logos of apps and clients: the computer's own files, made ready when the app is built (`mobile/marks.sh`) and drawn
/// with the computer's rules.
nonisolated enum Marks {
    struct Language:Decodable, Sendable { let logo:String, mark:String, tone:UInt32 }
    struct Rules:Decodable, Sendable { var filled = [String](), mono = [String](), large = [String](), languages = [String:Language]() }
    private static let folder = Bundle.main.bundleURL.appending(path:"Marks")
    static let rules:Rules = (try? JSONDecoder().decode(Rules.self,from:Data(contentsOf:folder.appending(path:"marks.json")))) ?? Rules()
    @MainActor private static let kept = NSCache<NSString,UIImage>()

    @MainActor static func image(_ key:String) -> UIImage? {
        if let found = kept.object(forKey:key as NSString) { return found }
        guard !key.isEmpty, !key.contains("/"), let found = UIImage(contentsOfFile:folder.appending(path:key+".png").path) else { return nil }
        kept.setObject(found,forKey:key as NSString)
        return found
    }
    /// What a file ends in, as the computer reads it to name its language.
    static func ending(_ path:String) -> String { String(path.split(whereSeparator:{ "./\\".contains($0) }).last ?? "").lowercased() }
    /// The icon the computer sent of an app installed there.
    @MainActor static func sent(_ key:String,_ base64:String?) -> UIImage? {
        guard let base64 else { return nil }
        let name = "sent/\(key)/\(base64.hashValue)" as NSString
        if let found = kept.object(forKey:name) { return found }
        guard let found = Data(base64Encoded:base64).flatMap(UIImage.init(data:)) else { return nil }
        kept.setObject(found,forKey:name)
        return found
    }
    /// A client's mark for a row of a menu, which takes a picture and not a view: already at its size in points.
    @MainActor static func menu(_ client:String,size:CGFloat = 22) -> UIImage? {
        let name = "menu/\(client)/\(size)" as NSString
        if let found = kept.object(forKey:name) { return found }
        guard let picture = image(client) else { return nil }
        let drawn = size*(rules.large.contains(client) ? 1.22 : 0.96)
        let made = UIGraphicsImageRenderer(size:CGSize(width:size,height:size)).image { _ in
            picture.draw(in:CGRect(x:(size-drawn)/2,y:(size-drawn)/2,width:drawn,height:drawn))
        }.withRenderingMode(rules.mono.contains(client) ? .alwaysTemplate : .alwaysOriginal)
        kept.setObject(made,forKey:name)
        return made
    }
}

/// The mark of a client, as the computer draws it: those of one ink take the ink of the text.
struct ClientMark:View {
    let client:String
    var size:CGFloat = 20
    @ScaledMetric(relativeTo:.body) private var grow = 1.0
    var body:some View {
        let side = size*min(grow,1.5)
        ZStack {
            if let picture = Marks.image(client) {
                // Some drawings carry more air than others around them.
                let drawn = side*(Marks.rules.large.contains(client) ? 1.22 : 0.96)
                Image(uiImage:picture).renderingMode(Marks.rules.mono.contains(client) ? .template : .original).resizable().interpolation(.high).scaledToFit()
                    .frame(width:drawn,height:drawn).foregroundStyle(Color.ink)
            } else {
                Image(systemName:"sparkles").font(.system(size:side*0.7))
            }
        }
        .frame(width:side,height:side)
        .accessibilityHidden(true)
    }
}

/// The logo of an app, on white as on the computer; without one, the icon of the app installed there; without that, a symbol
/// in the ink of the text.
struct AppMark:View {
    /// Its name as it is read, or already as its logo is named.
    let name:String
    var size:CGFloat = 24
    @Environment(Store.self) private var store
    @ScaledMetric(relativeTo:.body) private var grow = 1.0

    var body:some View {
        let side = size*min(grow,1.5), key = store.setup?.key(name) ?? name.lowercased()
        let tile = RoundedRectangle(cornerRadius:side*0.24,style:.continuous)
        Group {
            if let picture = Marks.image(key) {
                let filled = Marks.rules.filled.contains(key)
                Image(uiImage:picture).resizable().interpolation(.high).scaledToFit().padding(filled ? 0 : side*0.095)
                    .background(.white).clipShape(tile)
                    // A white tile on a light page still has an edge.
                    .overlay(tile.strokeBorder(Color.primary.opacity(0.09),lineWidth:0.5))
            } else if let picture = Marks.sent(key,store.setup?.icons?[key]) {
                // Icons of apps carry their own air.
                Image(uiImage:picture).resizable().interpolation(.high).scaledToFit().scaleEffect(1.12)
            } else {
                Image(systemName:Self.symbol(name)).font(.system(size:side*0.52,weight:.medium)).foregroundStyle(Color.ink)
                    .frame(width:side,height:side).background(Color.ink.opacity(0.08),in:RoundedRectangle(cornerRadius:side*0.22,style:.continuous))
            }
        }
        .frame(width:side,height:side)
        .accessibilityHidden(true)
    }
    /// The same ones the computer falls back to.
    private static func symbol(_ name:String) -> String {
        switch name {
        case "Automations": "clock.arrow.circlepath"
        case "Búsqueda web": "globe"
        case "Generación de imágenes", "Imágenes": "photo"
        case "Codex Document Control": "doc"
        case "Hotline": "phone"
        case "Safety Settings": "shield"
        case "Terminal": "terminal"
        case "Archivos", "Finder": "folder"
        case "Pantalla": "display"
        case "Mapas": "mappin"
        case "Lienzo": "square.on.circle"
        case "Skill": "sparkles"
        default: "wrench"
        }
    }
}

/// The badge of a file, as the computer draws it: the logo of its language on its colour, two letters when it has none.
struct LanguageMark:View {
    let path:String
    var size:CGFloat = 26
    @ScaledMetric(relativeTo:.body) private var grow = 1.0
    var body:some View {
        let side = size*min(grow,1.5)
        Group {
            if let language = Marks.rules.languages[Marks.ending(path)] {
                let tone = language.tone
                // Light colours take a dark mark.
                let (red,green,blue):(Int,Int,Int) = (Int(tone >> 16) & 255,Int(tone >> 8) & 255,Int(tone) & 255)
                let light:Bool = red*30+green*59+blue*11 > 17_000
                ZStack {
                    if let logo = Marks.image("lang-"+language.logo) { Image(uiImage:logo).renderingMode(.template).resizable().scaledToFit().frame(width:side*0.66,height:side*0.66) }
                    else { Text(language.mark).font(.system(size:side*0.5,weight:.heavy)) }
                }
                .foregroundStyle(light ? .black : .white).frame(width:side,height:side)
                .background(Color(day:tone,night:tone),in:RoundedRectangle(cornerRadius:side*0.26,style:.continuous))
            } else {
                Image(systemName:"doc").font(.system(size:side*0.72)).foregroundStyle(Color.ink2).frame(width:side,height:side)
            }
        }
        .accessibilityHidden(true)
    }
}

extension View {
    /// Who an agent answers with, at the corner of its head.
    func client(_ client:String?,size:CGFloat) -> some View {
        overlay(alignment:.bottomTrailing) {
            if let client, Marks.image(client) != nil {
                let badge = max(size*0.46,13)
                ClientMark(client:client,size:badge*0.72)
                    .frame(width:badge,height:badge).background(Color.surface,in:.circle)
                    .overlay(Circle().strokeBorder(Color.line,lineWidth:0.5))
                    .offset(x:badge*0.28,y:badge*0.18)
            }
        }
    }
}
