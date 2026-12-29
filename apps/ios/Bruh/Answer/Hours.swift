import Foundation

// The hours of a place and the words for them and for a trip to it. No screen here, so `check.sh` can try it.

/// The hours of a week, Monday first. Minutes from each day's own midnight: an end past 1440 runs into the next day.
nonisolated struct Week:Hashable, Sendable {
    nonisolated struct Span:Hashable, Sendable { let from:Int, to:Int }
    let days:[[Span]]
    /// Exactly seven days of "HH:MM-HH:MM", several with commas, "" closed. Any other shape is no week at all: half of one would lie.
    init?(_ text:[String]) {
        guard text.count == 7 else { return nil }
        func minute(_ text:Substring,end:Bool) -> Int? {
            let parts = text.split(separator:":",omittingEmptySubsequences:false)
            guard parts.count == 2, parts.allSatisfy({ $0.count == 2 && $0.allSatisfy { $0.isASCII && $0.isNumber } }),
                  let hour = Int(parts[0]), let minute = Int(parts[1]), minute < 60, hour < 24 || (end && hour == 24 && minute == 0) else { return nil }
            return hour*60+minute
        }
        var days = [[Span]]()
        for day in text {
            var spans = [Span]()
            if !day.trimmingCharacters(in:.whitespaces).isEmpty {
                for range in day.split(separator:",",omittingEmptySubsequences:false) {
                    let ends = range.trimmingCharacters(in:.whitespaces).split(separator:"-",omittingEmptySubsequences:false)
                    guard ends.count == 2, let from = minute(ends[0],end:false), let to = minute(ends[1],end:true), from != to else { return nil }
                    spans.append(Span(from:from,to:to > from ? to : to+1440))
                }
            }
            days.append(spans.sorted { $0.from < $1.from })
        }
        self.days = days
    }

    /// One line of the table: the days in a row that keep the same hours.
    nonisolated struct Line:Hashable, Sendable, Identifiable {
        /// 0 is Monday.
        let first:Int, last:Int, hours:String
        var id:Int { first }
        var days:String { first == last ? Week.short[first] : "\(Week.short[first])–\(Week.short[last])" }
        /// Said in full: «Lun–Vie» is read letter by letter.
        var spoken:String { (first == last ? Week.long[first] : String(localized:"\(Week.long[first]) a \(Week.long[last])"))+": "+hours.replacingOccurrences(of:"–",with:String(localized:" a ")) }
    }
    static let short = [String(localized:"Lun"),String(localized:"Mar"),String(localized:"Mié"),String(localized:"Jue"),String(localized:"Vie"),String(localized:"Sáb"),String(localized:"Dom")]
    static let long = [String(localized:"lunes"),String(localized:"martes"),String(localized:"miércoles"),String(localized:"jueves"),String(localized:"viernes"),String(localized:"sábado"),String(localized:"domingo")]
    static func clock(_ minute:Int) -> String {
        let minute = minute > 1440 ? minute-1440 : minute
        return "\(minute/60):"+(minute%60 < 10 ? "0" : "")+"\(minute%60)"
    }
    var lines:[Line] {
        var lines = [Line]()
        for (day,spans) in days.enumerated() {
            let hours = spans.isEmpty ? String(localized:"Cerrado") : spans.map { "\(Self.clock($0.from))–\(Self.clock($0.to))" }.joined(separator:", ")
            if let last = lines.last, last.hours == hours { lines[lines.count-1] = Line(first:last.first,last:day,hours:hours) }
            else { lines.append(Line(first:day,last:day,hours:hours)) }
        }
        return lines
    }

    /// Minutes since the Monday of its week, on the clock of the place and not of the phone.
    private static func now(utc:Double,at:Date) -> Int {
        let minutes = Int((at.timeIntervalSince1970/60+utc*60).rounded(.down))
        // 1970 began on a Thursday.
        let week = (minutes+3*1440)%10080
        return week < 0 ? week+10080 : week
    }
    /// The day it is at the place; 0 is Monday.
    static func today(utc:Double,at:Date) -> Int { now(utc:utc,at:at)/1440 }

    func state(utc:Double,at:Date) -> OpenState {
        let now = Self.now(utc:utc,at:at)
        // The week before and the one after too: a night that began on Sunday is still open on Monday.
        var all = [(from:Int,to:Int)]()
        for week in [-10080,0,10080] {
            for (day,spans) in days.enumerated() { all += spans.map { (week+day*1440+$0.from,week+day*1440+$0.to) } }
        }
        var joined = [(from:Int,to:Int)]()
        for span in all.sorted(by:{ $0.from < $1.from }) {
            if let last = joined.last, span.from <= last.to { joined[joined.count-1].to = Swift.max(last.to,span.to) }
            else { joined.append(span) }
        }
        // Whole sentences, one for each shape: a language puts the day and the hour where it wants. Spanish says «a la 1:00»
        // and «a las 8:00».
        func one(_ minute:Int) -> Bool { minute%1440/60 == 1 }
        func clock(_ minute:Int) -> String { Self.clock(minute%1440) }
        if let span = joined.first(where:{ $0.from <= now && now < $0.to }) {
            if span.to-now >= 1440 { return OpenState(open:true,text:String(localized:"Abierto las 24 horas")) }
            // A closing at midnight is the end of this day, not the start of one.
            let end = span.to%1440 == 0 ? "24:00" : clock(span.to)
            return OpenState(open:true,text:one(span.to) ? String(localized:"Abierto · cierra a la \(end)") : String(localized:"Abierto · cierra a las \(end)"))
        }
        guard let next = joined.first(where:{ $0.from > now })?.from else { return OpenState(open:false,text:String(localized:"Cerrado")) }
        let at = clock(next), text:String
        switch next/1440-now/1440 {
        case 0: text = one(next) ? String(localized:"Cerrado · abre a la \(at)") : String(localized:"Cerrado · abre a las \(at)")
        case 1: text = one(next) ? String(localized:"Cerrado · abre mañana a la \(at)") : String(localized:"Cerrado · abre mañana a las \(at)")
        default:
            let day = Self.long[(next/1440+7)%7]
            text = one(next) ? String(localized:"Cerrado · abre el \(day) a la \(at)") : String(localized:"Cerrado · abre el \(day) a las \(at)")
        }
        return OpenState(open:false,text:text)
    }
}

nonisolated struct OpenState:Hashable, Sendable { let open:Bool, text:String }

/// Only with both: without the zone of the place, the phone's clock would answer for somewhere else.
nonisolated func openNow(_ week:Week?,utc:Double?,at:Date) -> OpenState? {
    guard let week, let utc else { return nil }
    return week.state(utc:utc,at:at)
}

/// «18 min · 6,2 km».
nonisolated func tripText(seconds:Double,meters:Double) -> String {
    let minutes = Swift.max(1,Int((seconds/60).rounded()))
    let time = minutes < 60 ? String(localized:"\(minutes) min") : String(localized:"\(minutes/60) h")+(minutes%60 == 0 ? "" : " "+String(localized:"\(minutes%60) min"))
    let tens = Int((meters/10).rounded())*10
    let far = tens < 1000 ? "\(tens) m" : (meters/1000).formatted(.number.precision(.fractionLength(0...(meters < 100_000 ? 1 : 0))).locale(.current))+" km"
    return "\(time) · \(far)"
}
