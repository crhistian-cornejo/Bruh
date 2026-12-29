import Foundation

// How fast a plan is being spent, from what the computer already says: how much is used, how long the window is (by its
// name, «5 horas», «Semana») and when it starts again.

extension Usage {
    /// The length of the window in seconds; nil when its name does not say.
    var length:TimeInterval? {
        if minutes > 0 { return Double(minutes)*60 }
        let words = span.lowercased()
        if words.hasPrefix("semana") { return 7*86400 }
        if words.hasPrefix("día") { return 86400 }
        let parts = words.split(separator:" ")
        guard parts.count >= 2, let count = Double(parts[0]) else { return nil }
        if parts[1].hasPrefix("h") { return count*3600 }
        if parts[1].hasPrefix("día") { return count*86400 }
        return nil
    }
    var left:Double { max(0,min(1,1-used)) }
    /// What would be left now if it were spent evenly; nil when it cannot be known.
    func even(at now:Date = .now) -> Double? {
        guard let length, let resets else { return nil }
        return max(0,min(1,(resets-now.timeIntervalSince1970)/length))
    }
}
