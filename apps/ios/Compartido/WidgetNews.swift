import Foundation

/// What the widgets show: the little the app leaves for them in the group both share, each time the computer says something that
/// changes it. Nothing of a conversation goes here: of an agent, only how it is and since when.
nonisolated struct WidgetNews:Codable, Equatable, Sendable {
    /// A pull request or an issue.
    struct Topic:Codable, Hashable, Identifiable, Sendable {
        var number:Int, title:String
        /// It waits for the user: a review asked of them, or assigned to them.
        var asked:Bool
        var id:Int { number }
    }
    struct Hub:Codable, Equatable, Sendable {
        var repo:String
        /// When the computer read them from GitHub.
        var at:Date
        var pulls:[Topic], issues:[Topic]
    }
    struct Helper:Codable, Equatable, Identifiable, Sendable {
        /// `quiet` is that it has done something, and how it ended is not known; `new`, that it has done nothing yet.
        enum Stage:String, Codable, Sendable { case asking, working, done, failed, quiet, new }
        /// The name of its conversation.
        var id:String, name:String, colors:[UInt32], stage:Stage
        /// When it began, while it works; if not, when it last said something.
        var at:Date
        /// The tasks it has ended.
        var tasks:Int
        var added:Int? = nil, removed:Int? = nil
        var busy:Bool { stage == .asking || stage == .working }
    }
    /// When the computer was last heard.
    var at:Date
    /// Nil when the project in use has no repository, or there is no account to read it with.
    var hub:Hub?
    var agents:[Helper]

    /// The computer tells of the first five of each kind, so five may be more.
    static let most = 5
    /// After this, what was read from GitHub is old, and who was at work may no longer be.
    static let hubLasts:TimeInterval = 2*3600, workLasts:TimeInterval = 15*60
    var hubEnds:Date? { hub?.at.addingTimeInterval(Self.hubLasts) }
    var workEnds:Date? { agents.contains(where:\.busy) ? at.addingTimeInterval(Self.workLasts) : nil }

    // MARK: Where it is kept

    static let group = "group.pe.corx.Bruh.movil"
    private static var file:URL? { FileManager.default.containerURL(forSecurityApplicationGroupIdentifier:group)?.appending(path:"widgets.json") }
    /// Nil with nothing kept, before the phone is first unlocked, and in a build signed without the group.
    static func read() -> WidgetNews? {
        guard let file, let data = try? Data(contentsOf:file) else { return nil }
        return try? JSONDecoder().decode(WidgetNews.self,from:data)
    }
    /// The lock screen reads it with the phone locked. It is the computer's, so it goes in no backup.
    func write() -> Bool {
        guard var file = Self.file, let data = try? JSONEncoder().encode(self) else { return false }
        do { try data.write(to:file,options:[.atomic,.completeFileProtectionUntilFirstUserAuthentication]) } catch { return false }
        var kept = URLResourceValues()
        kept.isExcludedFromBackup = true
        try? file.setResourceValues(kept)
        return true
    }
    static func erase() { if let file { try? FileManager.default.removeItem(at:file) } }
}

/// The names by which the system knows each widget. Changing one takes it off the screens where it is.
nonisolated enum WidgetKinds { static let pulls = "pe.corx.Bruh.pulls", issues = "pe.corx.Bruh.issues", agents = "pe.corx.Bruh.agents" }
