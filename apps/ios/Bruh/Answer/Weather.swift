import Foundation

/// A weather observation and the days supplied with it, read as strictly as the computer does (`weather` in `core/src/ui.rs`): a
/// scale or a figure that is not said is never guessed.
nonisolated struct Weather:Hashable, Sendable {
    nonisolated struct Day:Hashable, Sendable, Identifiable { let id:Int, day:String, condition:String?, icon:String?, min:Double?, max:Double? }
    let location:String, temp:Double, unit:String, condition:String, icon:String?, asOf:String?, min:Double?, max:Double?, days:[Day]

    /// The range all the days share. Only complete ranges count, and a single temperature needs no scale.
    var scale:ClosedRange<Double>? {
        let whole = days.compactMap { day in day.min.flatMap { low in day.max.map { (low,$0) } } }
        guard let low = whole.map(\.0).min(), let high = whole.map(\.1).max(), high > low else { return nil }
        return low...high
    }
    static func degrees(_ number:Double) -> String { Figures.number(number,2)+"°" }

    /// The drawing for a word of the weather, in the symbols of the phone; none for a word that is not known, and never an address.
    static func symbol(_ word:String?) -> String? {
        switch word?.trimmingCharacters(in:.whitespaces).lowercased() {
        case "sun", "sunny", "soleado", "sol", "晴": "sun.max"
        case "moon", "clear_night", "noche despejada": "moon.stars"
        case "partly_cloudy", "partly cloudy", "parcialmente nublado", "晴间多云": "cloud.sun"
        case "cloud", "cloudy", "overcast", "nublado", "cubierto", "多云", "阴": "cloud"
        case "rain", "rainy", "drizzle", "showers", "lluvia", "llovizna", "雨", "小雨": "cloud.rain"
        case "storm", "thunderstorm", "tormenta", "tormenta eléctrica", "雷雨": "cloud.bolt"
        case "snow", "snowy", "nieve", "雪": "cloud.snow"
        case "fog", "mist", "foggy", "niebla", "neblina", "雾": "cloud.fog"
        case "wind", "windy", "viento", "ventoso", "大风": "wind"
        default: nil
        }
    }
    static func symbol(icon:String?,condition:String?) -> String { symbol(icon) ?? symbol(condition) ?? "thermometer.medium" }
}

nonisolated extension BlockReader {
    static func weather(_ text:String) throws -> Weather {
        guard !text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty else { throw Problem(why:String(localized:"El bloque está vacío.")) }
        guard let v = Json(text), v.isObject else { throw Problem(why:String(localized:"No es un JSON válido.")) }
        func words(_ v:Json) -> String? {
            guard case .text = v, let line = v.line, !line.unicodeScalars.contains(where:{ $0.properties.generalCategory == .control }) else { return nil }
            return line
        }
        func required(_ key:String) throws -> String {
            guard let found = words(v[key]) else { throw Problem(why:String(localized:"Falta «\(key)».")) }
            return found
        }
        let location = try required("location"), condition = try required("condition")
        guard case .text(let said) = v["unit"], let unit = scale(said) else { throw Problem(why:String(localized:"Usa «C» o «F» en «unit».")) }
        guard let temp = temperature(v["temp","temperature"],unit) else { throw Problem(why:String(localized:"Falta una temperatura válida en «temp».")) }
        func range(_ row:Json) -> (min:Double?,max:Double?) {
            let low = temperature(row["min"],unit), high = temperature(row["max"],unit)
            if let low, let high, low > high { return (nil,nil) }
            return (low,high)
        }
        let days = (v["daily"].list ?? []).lazy.compactMap { row -> Weather.Day? in
            guard let day = words(row["day"]) else { return nil }
            // A day in another scale is left out: it would be read in this one.
            if !row["unit"].missing { guard case .text(let other) = row["unit"], scale(other) == unit else { return nil } }
            let (low,high) = range(row), condition = words(row["condition"])
            if low == nil && high == nil && condition == nil { return nil }
            return Weather.Day(id:0,day:day,condition:condition,icon:words(row["icon"]),min:low,max:high)
        }
        let (low,high) = range(v)
        return Weather(location:location,temp:temp,unit:unit,condition:condition,icon:words(v["icon"]),asOf:words(v["as_of"]),min:low,max:high,
                       days:days.prefix(7).enumerated().map { Weather.Day(id:$0,day:$1.day,condition:$1.condition,icon:$1.icon,min:$1.min,max:$1.max) })
    }
    /// Never guessed from the place nor from the size of a reading.
    private static func scale(_ unit:String) -> String? {
        switch unit.trimmingCharacters(in:CharacterSet(charactersIn:"° ")).lowercased() {
        case "c", "celsius", "℃": "°C"
        case "f", "fahrenheit", "℉": "°F"
        default: nil
        }
    }
    private static func temperature(_ v:Json,_ unit:String) -> Double? {
        let value:Double?
        switch v {
        case .number(let number): value = number
        case .text(let text):
            let bare = text.trimmingCharacters(in:.whitespacesAndNewlines)
            let digits = bare.reversed().drop { $0.isLetter || "°℃℉".contains($0) || $0.isWhitespace }.reversed().map(String.init).joined()
            let suffix = bare.dropFirst(digits.count).trimmingCharacters(in:.whitespaces)
            if !suffix.isEmpty && suffix != "°" && scale(suffix) != unit { return nil }
            value = Double(digits.replacingOccurrences(of:"−",with:"-").replacingOccurrences(of:",",with:"."))
        default: value = nil
        }
        guard let value, (unit == "°C" ? -100.0...100.0 : -148.0...212.0).contains(value) else { return nil }
        return value
    }
}
