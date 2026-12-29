import Foundation

// Numbers as they are read and written in an answer, and the JSON they come in. The same rules as the computer's
// (`app/src/cards/spec.rs` and `core/src/ui.rs`), so that both say the same figure of the same block.

/// JSON of any shape: a model is forgiven what can be put right, and for that one has to look before deciding.
nonisolated enum Json:Sendable {
    case null, flag(Bool), number(Double), text(String), many([Json]), object([String:Json])
    init?(_ text:String) {
        guard let made = try? JSONSerialization.jsonObject(with:Data(text.utf8),options:.fragmentsAllowed) else { return nil }
        self.init(any:made)
    }
    private init(any:Any) {
        switch any {
        case let number as NSNumber: self = CFGetTypeID(number) == CFBooleanGetTypeID() ? .flag(number.boolValue) : .number(number.doubleValue)
        case let text as String: self = .text(text)
        case let list as [Any]: self = .many(list.map(Json.init(any:)))
        case let object as [String:Any]: self = .object(object.mapValues(Json.init(any:)))
        default: self = .null
        }
    }
    /// The first of these names that says something.
    subscript(_ names:String...) -> Json {
        guard case .object(let all) = self else { return .null }
        for name in names { if let found = all[name], !found.missing { return found } }
        return .null
    }
    subscript(_ place:Int) -> Json { if case .many(let all) = self, all.indices.contains(place) { all[place] } else { .null } }
    var missing:Bool { if case .null = self { true } else { false } }
    var isObject:Bool { if case .object = self { true } else { false } }
    var list:[Json]? { if case .many(let all) = self { all } else { nil } }
    /// Words, or a number where words go; nothing for any other thing.
    var words:String? {
        switch self {
        case .text(let text): let text = text.trimmingCharacters(in:.whitespacesAndNewlines); return text.isEmpty ? nil : text
        case .number(let number): return Figures.written(number)
        default: return nil
        }
    }
    /// The same on one line and not endless.
    var line:String? {
        guard let words else { return nil }
        let text = String(words.split(whereSeparator:\.isWhitespace).joined(separator:" ").prefix(400))
        return text.isEmpty ? nil : text
    }
    var yes:Bool { switch self { case .flag(let on): on; case .text(let text): text.trimmingCharacters(in:.whitespaces) == "true"; default: false } }
    var figure:Double? {
        switch self {
        case .number(let number): number.isFinite ? number : nil
        case .text(let text): Figures.read(text)
        default: nil
        }
    }
}

nonisolated enum Figures {
    /// Whether the app speaks Spanish: the figures follow its language, not the region of the phone, as on the computer.
    static let spanish:Bool = {
        let said = Bundle.main.localizations.isEmpty ? Locale.preferredLanguages.first : Bundle.main.preferredLocalizations.first
        return said?.hasPrefix("es") ?? true
    }()
    /// Signs that go before the figure. The euro goes after it in Spanish, as prices are written there, and so do the codes everywhere.
    private static let signs:Set = ["$","£","¥","S/","S/.","US$","MX$","R$","₹","₩"], codes:Set = ["€","EUR","USD","PEN"]

    /// A whole number without «.0», as it is written.
    static func written(_ number:Double) -> String { number == number.rounded() && abs(number) < 1e15 ? String(Int(number)) : String(number) }

    /// At most `places` decimals, and the thousands apart from so many digits on.
    static func number(_ number:Double,_ places:Int,from:Int = 5,spanish:Bool = spanish) -> String {
        let text = String(format:"%.\(places)f",locale:Locale(identifier:"en_US_POSIX"),abs(number)).split(separator:".")
        let whole = Array(text[0]), part = text.count > 1 ? String(text[1].reversed().drop { $0 == "0" }.reversed()) : ""
        var grouped = ""
        for (i,digit) in whole.enumerated() {
            if i > 0 && (whole.count-i) % 3 == 0 && whole.count >= from { grouped += spanish ? "." : "," }
            grouped.append(digit)
        }
        let zero = grouped == "0" && part.isEmpty
        return (number < 0 && !zero ? "-" : "")+grouped+(part.isEmpty ? "" : (spanish ? "," : ".")+part)
    }
    /// A figure with its unit: «$1.234», «1.234 €», «82 %», «12,5 ms».
    static func shown(_ number:Double,_ unit:String?,short:Bool = false,spanish:Bool = spanish) -> String {
        let unit = unit?.trimmingCharacters(in:.whitespaces) ?? ""
        let before = signs.contains(unit) || unit == "€" && !spanish, size = abs(number), plain = before ? size : number
        let text:String
        if short && size >= 10_000 {
            let (by,mark) = size >= 1e9 ? (1e9,spanish ? " mil M" : "B") : size >= 1e6 ? (1e6,spanish ? " M" : "M") : (1e3,spanish ? " mil" : "K")
            text = self.number(plain/by,1,spanish:spanish)+mark
        } else { text = self.number(plain,size < 10 ? 2 : size < 1000 ? 1 : 0,from:before || codes.contains(unit) ? 4 : 5,spanish:spanish) }
        if unit.isEmpty { return text }
        // «S/ 12», as it is written there; the rest of the signs touch the figure.
        return before ? (number < 0 ? "-" : "")+unit+(unit.hasPrefix("S/") ? "\u{A0}" : "")+text : text+"\u{A0}"+unit
    }
    /// A figure on its own, which is read and not compared at a glance: whole until the million.
    static func alone(_ number:Double,_ unit:String?) -> String { shown(number,unit,short:abs(number) >= 1e6) }
    /// A number written between quotes: «12», «12,5», «$1.234,50», «82 %». When its only sign could be of thousands or of decimals
    /// («1.234») it is not guessed, except in a price, which has no three decimals.
    static func read(_ text:String) -> Double? {
        // The point of «S/. 20» is of the sign, not of the figure.
        let text = text.replacingOccurrences(of:"S/.",with:"S/").trimmingCharacters(in:.whitespacesAndNewlines)
        func digit(_ c:Character) -> Bool { c.isASCII && c.isNumber }
        // The minus may go before the sign of the money: «-$3».
        let less = "-−".contains(text.first ?? " ")
        var bare = (less ? text.dropFirst() : text[...]).drop { !digit($0) && !"-−+.,".contains($0) }
        while let last = bare.last, !digit(last) { bare.removeLast() }
        var clean = String(bare.filter { !$0.isWhitespace }).replacingOccurrences(of:"−",with:"-")
        if less { clean = "-"+clean }
        let points = clean.count { $0 == "." }, commas = clean.count { $0 == "," }
        if points > 0 && commas > 0 {
            // Both: the last one is of the decimals.
            clean = clean.lastIndex(of:".")! > clean.lastIndex(of:",")! ? clean.replacingOccurrences(of:",",with:"") : clean.replacingOccurrences(of:".",with:"").replacingOccurrences(of:",",with:".")
        } else if points+commas > 1 { clean = clean.filter { $0 != "." && $0 != "," } }
        else if let at = clean.firstIndex(where:{ $0 == "." || $0 == "," }) {
            let whole = clean[..<at].drop { $0 == "-" || $0 == "+" }, part = clean[clean.index(after:at)...]
            if part.count == 3 && (1...3).contains(whole.count) && whole != "0" {
                guard priced(text) else { return nil }
                clean.remove(at:at)
            } else { clean = clean.replacingOccurrences(of:",",with:".") }
        }
        return Double(clean).flatMap { $0.isFinite ? $0 : nil }
    }
    private static func priced(_ text:String) -> Bool { signs.contains { text.contains($0) } || codes.contains { text.contains($0) } }
}
