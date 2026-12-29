import Foundation

// The named blocks of `docs/generated-ui.md`, read from JSON. Unknown fields are ignored; what is missing stays missing.
// Anything that cannot be understood is refused with a reason the screen shows next to its code.

nonisolated let blockLimit = 24

/// Models write 20 where a text goes and "4.5" where a number goes; refusing for that would lose a good answer.
nonisolated struct Loose:Decodable, Hashable, Sendable {
    let text:String
    var number:Double? { Double(text.replacingOccurrences(of:",",with:".")) }
    init(from decoder:Decoder) throws {
        let box = try decoder.singleValueContainer()
        if let text = try? box.decode(String.self) { self.text = text }
        else if let number = try? box.decode(Double.self) { text = number == number.rounded() && abs(number) < 1e15 ? String(Int(number)) : String(number) }
        else { throw DecodingError.typeMismatch(String.self,.init(codingPath:decoder.codingPath,debugDescription:String(localized:"Se esperaba un texto o un número."))) }
    }
}

/// Only `https` leaves the app: nothing a model writes can open a file or another app.
nonisolated func secure(_ text:String?) -> URL? {
    guard let text, let url = URL(string:text), url.scheme?.lowercased() == "https", url.host() != nil else { return nil }
    return url
}
/// Big homes of public photos: what is asked of them is not seen by who wrote the address. The same list and rule as the
/// computer's (`app/src/cards/frame.rs`).
nonisolated let knownPhotos = ["upload.wikimedia.org","images.unsplash.com","i.scdn.co","mzstatic.com","i.ytimg.com","googleusercontent.com","media-cdn.tripadvisor.com","m.media-amazon.com","cdn.shopify.com"]
/// The site a photo comes from; nil for what is never loaded.
nonisolated func photoSite(_ url:URL) -> String? {
    guard url.scheme?.lowercased() == "https", url.user() == nil, url.password() == nil, let host = url.host(), !host.isEmpty else { return nil }
    return host.lowercased()
}
/// An address may carry out what the conversation knows, so a photo of any other site waits for a touch of the user.
nonisolated func photoFree(_ url:URL,allowed:Set<String> = []) -> Bool {
    guard let site = photoSite(url) else { return false }
    return knownPhotos.contains { site == $0 || site.hasSuffix("."+$0) } || allowed.contains(site)
}
nonisolated struct Spot:Hashable, Sendable {
    let lat:Double, lon:Double
    init?(_ lat:Loose?,_ lon:Loose?) {
        guard let lat = lat?.number, let lon = lon?.number, abs(lat) <= 90, abs(lon) <= 180 else { return nil }
        self.lat = lat; self.lon = lon
    }
}
/// A field that may come in any shape: the wrong one is left out instead of refusing the whole block.
private nonisolated struct Soft<T:Decodable>:Decodable {
    let value:T?
    init(from decoder:Decoder) throws { value = try? T(from:decoder) }
}
private nonisolated func clean(_ text:Loose?) -> String? {
    let text = text?.text.trimmingCharacters(in:.whitespacesAndNewlines)
    return text?.isEmpty == false ? text : nil
}

nonisolated struct Places:Hashable, Sendable {
    nonisolated struct Place:Hashable, Sendable, Identifiable {
        /// Its number in the list and on the map, from 1.
        let id:Int
        let name:String, spot:Spot?, address:String?, category:String, rating:Double?, reviews:Int?, price:String?, hours:String?, phone:String?, url:URL?, image:URL?, note:String?
        let week:Week?
        /// Hours from UTC where the place is.
        let utc:Double?
    }
    /// Where the user starts.
    nonisolated struct Origin:Hashable, Sendable { let name:String?, spot:Spot }
    nonisolated enum Travel:String, Sendable { case walk, drive }
    let title:String?, places:[Place], left:Int
    let from:Origin?, by:Travel
}
nonisolated struct Cards:Hashable, Sendable {
    nonisolated struct Fact:Hashable, Sendable { let name:String, value:String }
    nonisolated struct Card:Hashable, Sendable, Identifiable {
        let id:Int, title:String, subtitle:String?, image:URL?, price:String?, before:String?, rating:Double?, badge:String?, facts:[Fact], url:URL?
    }
    let title:String?, cards:[Card], left:Int
}
nonisolated struct Timeline:Hashable, Sendable {
    nonisolated struct Step:Hashable, Sendable, Identifiable { let id:Int, time:String?, title:String, detail:String?, spot:Spot?, done:Bool }
    let title:String?, steps:[Step], left:Int
}
/// A question answered by touching. What it sends and how it is read back are the computer's (`Ask` in `core/src/ui.rs`).
nonisolated struct Form:Hashable, Sendable {
    nonisolated enum Kind:String, Sendable { case one, many, range, text }
    /// What one field holds. For a choice, the places of its options.
    nonisolated enum Said:Hashable, Sendable { case chosen(Set<Int>), number(Double), words(String) }
    nonisolated struct Field:Hashable, Sendable, Identifiable {
        let id:Int, label:String, kind:Kind, options:[String], details:[String], min:Double, max:Double, step:Double, unit:String, value:Said?
        /// What it starts with: what the model proposed, and for a range its middle.
        var start:Said {
            value ?? { switch kind { case .one, .many: .chosen([]); case .text: .words(""); case .range: .number(Form.snap((min+max)/2,min,max,step)) } }()
        }
        /// The question without what would be said twice.
        var asked:String { String(label.reversed().drop { $0 == ":" || $0 == " " }.reversed()) }
        fileprivate var head:String { asked.hasSuffix("?") ? asked+" " : asked+": " }
    }
    nonisolated struct Heard:Hashable, Sendable { let question:String, answer:String }
    let title:String?, fields:[Field], send:String

    /// What has been touched and what was written in place of an option, by the place of its field.
    nonisolated struct Answers:Hashable, Sendable {
        var said = [Int:Said](), other = [Int:String]()
        /// The question on screen, and what was sent once it was.
        var page = 0, sent:String?, again = false
    }

    /// The nearest step inside the range.
    static func snap(_ value:Double,_ low:Double,_ high:Double,_ step:Double) -> Double {
        let near = low+((Swift.min(high,Swift.max(low,value))-low)/step).rounded()*step
        return Swift.min(high,Swift.max(low,(near*1e6).rounded()/1e6))
    }
    /// «S/ 80», «80 km» or «80». As the computer writes it whatever the language: it is read back there.
    static func amount(_ number:Double,_ unit:String) -> String {
        let text = Figures.written(number == number.rounded() ? number : (number*100).rounded()/100).replacingOccurrences(of:".",with:",")
        if unit.isEmpty { return text }
        return ["S/","S/.","$","US$","£","¥","MX$","R$","₹"].contains(unit) ? "\(unit) \(text)" : "\(text) \(unit)"
    }
    /// What one question was answered, or nothing.
    func words(_ field:Field,_ answers:Answers) -> String? {
        let own = answers.other[field.id,default:""].split(whereSeparator:\.isWhitespace).joined(separator:" "), said:String
        switch answers.said[field.id] ?? field.start {
        case .chosen(let places):
            let options = places.sorted().filter(field.options.indices.contains).map { field.options[$0] }
            // What is written takes the place of an option, and joins several.
            said = (field.kind == .many ? options+(own.isEmpty ? [] : [own]) : own.isEmpty ? options : [own]).joined(separator:", ")
        case .number(let number): said = Self.amount(number,field.unit)
        case .words(let text): said = text.split(whereSeparator:\.isWhitespace).joined(separator:" ")
        }
        return said.isEmpty ? nil : said
    }
    /// To one question alone, what was answered and nothing else, as anyone would write it: who asked knows what it asked. To
    /// several, each on its line with its name: «Zona: Barranco». What was left blank is not said.
    func compose(_ answers:Answers) -> String {
        fields.compactMap { field in words(field,answers).map { fields.count == 1 ? $0 : field.head+$0 } }.joined(separator:"\n")
    }
    /// What each question was answered, read back from what `compose` wrote, now or when it put them all in one line with their
    /// full stops. Nothing if it was answered in other words.
    func heard(_ message:String) -> [Heard] {
        var found = [(at:String.Index,from:String.Index,field:Field)]()
        for field in fields {
            var next = found.last?.from ?? message.startIndex
            // It has to start the message or follow the end of the answer before.
            while let place = message.range(of:field.head,options:.literal,range:next..<message.endIndex) {
                let before = message[..<place.lowerBound]
                if before.isEmpty || before.hasSuffix(". ") || before.hasSuffix("\n") { found.append((place.lowerBound,place.upperBound,field)); break }
                next = place.upperBound
            }
        }
        guard found.first?.at == message.startIndex else {
            // What follows one question alone, when it is short, is its answer.
            let short = message.trimmingCharacters(in:.whitespacesAndNewlines)
            return fields.count == 1 && !short.isEmpty && !short.contains("\n") && short.count <= 160 ? [Heard(question:fields[0].asked,answer:short)] : []
        }
        // The stop at the end is of the old way only.
        let old = !message.contains("\n") && message.hasSuffix(".")
        return found.enumerated().map { place,one in
            var answer = message[one.from..<(place+1 < found.count ? found[place+1].at : message.endIndex)].trimmingCharacters(in:.whitespacesAndNewlines)
            while old, answer.hasSuffix(".") { answer.removeLast() }
            return Heard(question:one.field.asked,answer:answer)
        }
    }
}
nonisolated extension Form {
    /// Whether those words are what a touch on this card sends, and not something the user wrote that merely follows it.
    private func sent(_ words:String) -> Bool {
        func offered(_ field:Field) -> Bool {
            field.options.contains(words) || words.components(separatedBy:", ").allSatisfy(field.options.contains)
        }
        return (fields.contains { words.hasPrefix($0.head) } || fields.count == 1 && offered(fields[0])) && !heard(words).isEmpty
    }
    /// Whether that message is only what was touched in the card just before it. The card already shows it, so the chat does not
    /// repeat it as something the user wrote; with a picture or a reaction on it, it is seen. As `touched` in `core/src/ui.rs`.
    static func touched(_ items:[Item],_ at:Int) -> Bool {
        guard items.indices.contains(at) else { return false }
        let one = items[at], words = one.text.trimmingCharacters(in:.whitespacesAndNewlines)
        guard one.mine, !one.waiting, one.pictures.isEmpty, one.reactions.isEmpty, one.reply == nil, !words.isEmpty else { return false }
        // Only the first thing said after a card is what the card shows.
        return items[..<at].reversed().prefix { !$0.mine }.contains { before in
            before.text.contains("```ask") && Answer.read(before.text).contains { if case .ask(let form) = $0 { form.sent(words) } else { false } }
        }
    }
}

nonisolated enum BlockReader {
    struct Problem:Error { let why:String }

    private static func decode<T:Decodable>(_ type:T.Type,_ text:String) throws -> T {
        guard !text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty else { throw Problem(why:String(localized:"El bloque está vacío.")) }
        do { return try JSONDecoder().decode(type,from:Data(text.utf8)) }
        catch let DecodingError.keyNotFound(key,_) { throw Problem(why:String(localized:"Falta «\(key.stringValue)».")) }
        catch let DecodingError.typeMismatch(_,context), let DecodingError.valueNotFound(_,context) {
            throw Problem(why:String(localized:"Tipo equivocado en «\(context.codingPath.map { $0.intValue.map(String.init) ?? $0.stringValue }.joined(separator:"."))»."))
        }
        catch { throw Problem(why:String(localized:"No es un JSON válido.")) }
    }
    private static func some<T>(_ all:[T],_ name:String) throws -> (kept:[T],left:Int) {
        guard !all.isEmpty else { throw Problem(why:String(localized:"«\(name)» está vacío.")) }
        return (Array(all.prefix(blockLimit)),Swift.max(0,all.count-blockLimit))
    }

    private struct RawPlaces:Decodable {
        struct Place:Decodable { let name:Loose, lat:Loose?, lon:Loose?, address:Loose?, category:Loose?, rating:Loose?, reviews:Loose?, price:Loose?, hours:Loose?, phone:Loose?, url:Loose?, image:Loose?, note:Loose?; let week:Soft<[String]>?, utc:Soft<Loose>? }
        struct Origin:Decodable { let name:Loose?, lat:Loose?, lon:Loose? }
        let title:Loose?, places:[Place], from:Soft<Origin>?, by:Soft<String>?
    }
    static func places(_ text:String) throws -> Places {
        let raw = try decode(RawPlaces.self,text), list = try some(raw.places,"places")
        let from = raw.from?.value.flatMap { o in Spot(o.lat,o.lon).map { Places.Origin(name:clean(o.name),spot:$0) } }
        return Places(title:clean(raw.title),places:list.kept.enumerated().map { index,p in
            Places.Place(id:index+1,name:p.name.text,spot:Spot(p.lat,p.lon),address:clean(p.address),category:clean(p.category)?.lowercased() ?? "other",
                         rating:p.rating?.number,reviews:p.reviews?.number.flatMap { $0 >= 0 && $0 < 1e12 ? Int($0) : nil },price:clean(p.price),hours:clean(p.hours),phone:clean(p.phone),url:secure(p.url?.text),image:secure(p.image?.text),note:clean(p.note),
                         week:p.week?.value.flatMap(Week.init),utc:p.utc?.value?.number.flatMap { (-12...14).contains($0) ? $0 : nil })
        },left:list.left,from:from,by:raw.by?.value.flatMap { Places.Travel(rawValue:$0.lowercased()) } ?? .drive)
    }

    private struct RawCards:Decodable {
        struct Card:Decodable { let title:Loose, subtitle:Loose?, image:Loose?, price:Loose?, before:Loose?, rating:Loose?, badge:Loose?, facts:[[Loose]]?, url:Loose? }
        let title:Loose?, cards:[Card]
    }
    static func cards(_ text:String) throws -> Cards {
        let raw = try decode(RawCards.self,text), list = try some(raw.cards,"cards")
        return Cards(title:clean(raw.title),cards:list.kept.enumerated().map { index,c in
            Cards.Card(id:index,title:c.title.text,subtitle:clean(c.subtitle),image:secure(c.image?.text),price:clean(c.price),before:clean(c.before),rating:c.rating?.number,badge:clean(c.badge),
                       facts:(c.facts ?? []).prefix(8).compactMap { $0.count >= 2 ? Cards.Fact(name:$0[0].text,value:$0[1].text) : nil },url:secure(c.url?.text))
        },left:list.left)
    }

    private struct RawTimeline:Decodable {
        struct Step:Decodable { let time:Loose?, title:Loose, detail:Loose?, lat:Loose?, lon:Loose?, done:Bool? }
        let title:Loose?, steps:[Step]
    }
    static func timeline(_ text:String) throws -> Timeline {
        let raw = try decode(RawTimeline.self,text), list = try some(raw.steps,"steps")
        return Timeline(title:clean(raw.title),steps:list.kept.enumerated().map { index,s in
            Timeline.Step(id:index,time:clean(s.time),title:s.title.text,detail:clean(s.detail),spot:Spot(s.lat,s.lon),done:s.done ?? false)
        },left:list.left)
    }

    /// Forgiving as the computer is: a field without a label, or a choice with nothing to choose, is left out; a kind that does not
    /// exist is a choice when it has options and words when it has not.
    static func form(_ text:String) throws -> Form {
        guard !text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty else { throw Problem(why:String(localized:"El bloque está vacío.")) }
        guard let v = Json(text), v.isObject else { throw Problem(why:String(localized:"No es un JSON válido.")) }
        let list = "fields", name = "label"
        guard let all = v[list].list else { throw Problem(why:String(localized:"Falta «\(list)».")) }
        let kept = Array(all.lazy.compactMap(field).prefix(blockLimit))
        guard !kept.isEmpty else { throw Problem(why:all.isEmpty ? String(localized:"«\(list)» está vacío.") : String(localized:"Ningún elemento de «\(list)» tiene «\(name)».")) }
        return Form(title:v["title"].line,fields:kept.enumerated().map { $1($0) },send:v["send"].line ?? String(localized:"Responder"))
    }
    private static func field(_ f:Json) -> ((Int) -> Form.Field)? {
        guard let label = f["label"].line else { return nil }
        // An option is its words, or its words and why: beside it, or in `details` by its place.
        let all = (f["options"].list ?? []).enumerated().compactMap { i,o in
            (o.line ?? o["label"].line).map { (words:$0,why:o["detail"].line ?? o["description"].line ?? f["details"][i].line ?? "") }
        }.prefix(blockLimit)
        let options = all.map(\.words)
        let kind = f["kind"].words.flatMap(Form.Kind.init) ?? (options.isEmpty ? .text : .one)
        if (kind == .one || kind == .many) && options.isEmpty { return nil }
        var low = f["min"].plain ?? 0, high = f["max"].plain ?? 100
        if !(high > low && (high-low).isFinite) { if kind == .range { return nil }; (low,high) = (0,100) }
        let step = f["step"].plain.flatMap { $0 > 0 && $0 <= high-low ? $0 : nil } ?? (high-low > 20 ? 1 : (high-low)/20)
        let place = { (v:Json) in v.line.flatMap(options.firstIndex) }, given = f["value"]
        let value:Form.Said? = switch kind {
        case .one: place(given).map { .chosen([$0]) }
        case .many: given.list.map { .chosen(Set($0.compactMap(place))) }
        case .range: given.plain.map { .number(Form.snap($0,low,high,step)) }
        case .text: given.words.map { .words($0) }
        }
        return { Form.Field(id:$0,label:label,kind:kind,options:options,details:all.map(\.why),min:low,max:high,step:step,unit:f["unit"].line ?? "",value:value) }
    }
}
private nonisolated extension Json {
    /// A number, also when it came as text («4,5»).
    var plain:Double? {
        switch self {
        case .number(let number): number.isFinite ? number : nil
        case .text(let text): Double(text.trimmingCharacters(in:.whitespaces).replacingOccurrences(of:",",with:".")).flatMap { $0.isFinite ? $0 : nil }
        default: nil
        }
    }
}
