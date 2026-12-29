import CryptoKit
import Foundation

/// Whether it is this phone that has to say where it is. Of all the phones of the user only the one that wrote the last message of
/// that conversation answers, and once for each time it is asked. The position is never kept: here there is only who wrote where.
nonisolated struct Whereabouts:Sendable {
    /// The computer that understands the answer.
    static let level = 5
    /// What this phone said last in each conversation, as a mark that does not give the words away.
    var said:[String:String]
    private var done = Set<String>()
    init(_ said:[String:String] = [:]) { self.said = said }

    static func mark(_ words:String) -> String { SHA256.hash(data:Data(words.trimmingCharacters(in:.whitespacesAndNewlines).utf8)).prefix(8).map { String(format:"%02x",$0) }.joined() }
    /// Written from here. The agents it names are asked too, each in its own conversation.
    mutating func wrote(_ words:String,in talk:String,agents:[Agent] = []) {
        let mark = Self.mark(words), text = words.lowercased()
        for id in [talk]+agents.filter({ text.contains("@"+$0.name.lowercased()) }).map(\.id) { said[id] = mark }
        // Enough for the tasks that may still be at work.
        while said.count > 60, let one = said.keys.first(where:{ $0 != talk }) { said[one] = nil }
    }
    /// What is being asked and still waits for this phone, in front of whoever looks at it.
    func pending(_ room:Room?,away:Bool) -> Locate? {
        guard let room, room.level >= Self.level, !away, let asked = room.locate, !asked.id.isEmpty, said[asked.talk] != nil, !done.contains(asked.id) else { return nil }
        return asked
    }
    /// Whether the last thing the user said there is what was written here. What is not in the page yet, or was said to an agent
    /// from another conversation, is taken as it is remembered.
    func mine(_ asked:Locate,_ page:Page?) -> Bool {
        guard let mark = said[asked.talk] else { return false }
        let written = page?.items.filter(\.mine).map { Self.mark($0.text) } ?? []
        guard let last = written.lastIndex(of:mark) else { return true }
        return last == written.count-1
    }
    mutating func answered(_ asked:Locate) { done.insert(asked.id) }
}
