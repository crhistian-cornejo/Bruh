import Foundation
import WidgetKit

/// Leaves for the widgets what they show of the computer, and wakes only those with something new to say: the system counts how often
/// each is drawn again. They ask nobody by themselves, so with no line they keep the last of it, with its age.
@MainActor enum WidgetFeed {
    private static var last = WidgetNews.read()
    /// While someone works, that it goes on is told this often.
    private static let pace:TimeInterval = 300

    static func update(_ room:Room) {
        let old = last, new = news(room,after:old)
        var kinds = [String]()
        if old == nil || new.hub?.repo != old?.hub?.repo || new.hub?.at != old?.hub?.at { kinds = [WidgetKinds.pulls,WidgetKinds.issues] }
        else {
            if new.hub?.pulls != old?.hub?.pulls { kinds.append(WidgetKinds.pulls) }
            if new.hub?.issues != old?.hub?.issues { kinds.append(WidgetKinds.issues) }
        }
        let since = old.map { new.at.timeIntervalSince($0.at) } ?? 0
        if new.agents != old?.agents || new.agents.contains(where:\.busy) && !(0..<pace).contains(since) { kinds.append(WidgetKinds.agents) }
        guard !kinds.isEmpty, new.write() else { return }
        last = new
        for kind in kinds { WidgetCenter.shared.reloadTimelines(ofKind:kind) }
    }
    /// No computer, or another one: nothing of the one before stays.
    static func clear() {
        last = nil
        WidgetNews.erase()
        for kind in [WidgetKinds.pulls,WidgetKinds.issues,WidgetKinds.agents] { WidgetCenter.shared.reloadTimelines(ofKind:kind) }
    }

    private static func news(_ room:Room,after old:WidgetNews?) -> WidgetNews {
        func topics(_ all:[ReviewItem]) -> [WidgetNews.Topic] {
            all.filter { $0.number > 0 }.prefix(WidgetNews.most).map { .init(number:$0.number,title:String($0.title.prefix(160)),asked:$0.asked) }
        }
        let hub = room.github.flatMap { found in
            WidgetLink.named(found.repo) ? WidgetNews.Hub(repo:found.repo,at:Date(timeIntervalSince1970:found.at),pulls:topics(found.pulls),issues:topics(found.issues)) : nil
        }
        let agents = room.agents.map { one in
            let at = Date(timeIntervalSince1970:one.at)
            return WidgetNews.Helper(id:one.id,name:String(one.name.prefix(40)),colors:one.colors,stage:stage(one,room,old?.agents.first { $0.id == one.id && $0.at == at }),at:at,tasks:one.spent?.tasks ?? 0,added:one.changes?.added,removed:one.changes?.removed)
        }
        // Who waits goes first, then who works, then who moved last. There is room for three.
        func rank(_ one:WidgetNews.Helper) -> Int { one.stage == .asking ? 0 : one.stage == .working ? 1 : 2 }
        let sorted = agents.sorted { rank($0) != rank($1) ? rank($0) < rank($1) : $0.at != $1.at ? $0.at > $1.at : $0.id < $1.id }
        return WidgetNews(at:.now,hub:hub,agents:Array(sorted.prefix(3)))
    }
    /// How it ended is only said in the round, which goes away soon: `same` is what was known of it, and it has done nothing since.
    private static func stage(_ one:Agent,_ room:Room,_ same:WidgetNews.Helper?) -> WidgetNews.Helper.Stage {
        switch one.status {
        case .needs: return .asking
        case .working: return .working
        case .ready, .idle:
            if one.at <= 0 { return .new }
            if let job = room.round?.jobs.first(where:{ $0.id == one.id }), job.status == .ready { return job.failed ? .failed : .done }
            if let same, same.stage == .done || same.stage == .failed { return same.stage }
            return .quiet
        }
    }
}
