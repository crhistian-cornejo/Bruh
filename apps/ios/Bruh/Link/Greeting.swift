import Foundation

/// Whether the welcome shows by itself: the first time, and only to who has no computer paired. Whoever was paired before the
/// welcome existed counts as having seen it, so that updating never shows it and neither does unpairing afterwards.
nonisolated enum Greeting {
    static let key = "welcomed"
    static func due(paired:Bool,in defaults:UserDefaults = .standard) -> Bool {
        if paired { seen(in:defaults); return false }
        return !defaults.bool(forKey:key)
    }
    /// It was walked to its last step, skipped or made needless by pairing: it does not come back by itself.
    static func seen(in defaults:UserDefaults = .standard) { defaults.set(true,forKey:key) }
}
