import ActivityKit
import Foundation

/// Keeps on the island and on the lock screen what matters most of the computer: a permission that waits, then who is at work, what
/// has just ended and, with none of them, the song. iOS stops Bruh soon after it leaves the screen: from then on the song goes on filling by itself, a task
/// says it has no news, and the next change waits until Bruh wakes up.
final class Island {
    static let key = "island"
    private var live:ActivityKit.Activity<BruhAttributes>?
    private var room:Room?
    private var answered = Set<String>()
    /// The conversations seen at work, and one of them that ended while Bruh was out of sight.
    private var busy = Set<String>()
    private var ended:String?
    private var result:AutomationRun?
    private var step = 0
    private var beat:Task<Void,Never>?
    private var on:Bool { UserDefaults.standard.object(forKey:Self.key) as? Bool ?? true }

    func show(_ new:Room,answered:Set<String>,front:Bool,events:[AutomationRun]) {
        (room,self.answered) = (new,answered)
        let now = Set(new.talks.filter { $0.status == .working || $0.status == .needs }.map(\.id))
        if front { ended = nil; result = nil }
        else if let next = events.first(where:{ $0.failed }) ?? events.first(where:{ !$0.working }) { result = next; ended = nil }
        else if let done = new.talks.first(where:{ busy.contains($0.id) && $0.status == .ready && !$0.auto }) { ended = done.id; result = nil }
        busy = now
        refresh(front:front)
    }
    func refresh(front:Bool) {
        // What a closed Bruh left is taken up again.
        if live == nil { live = ActivityKit.Activity<BruhAttributes>.activities.first { $0.activityState == .active || $0.activityState == .stale } }
        guard on, let room, let content = content(room) else { end(); return }
        // The user put it away: not again until there is something new to show.
        if let live, live.activityState == .dismissed || live.activityState == .ended { self.live = nil }
        if live == nil {
            guard front, ActivityAuthorizationInfo().areActivitiesEnabled else { return }
            live = try? ActivityKit.Activity.request(attributes:BruhAttributes(computer:room.name),content:content)
        } else { send(content) }
    }
    /// While Bruh is out of sight and still awake, the wave and he move, and a task goes on being fresh.
    func leave() {
        beat?.cancel()
        guard live != nil else { return }
        beat = Task {
            var beats = 0
            while !Task.isCancelled {
                try? await Task.sleep(for:.seconds(1))
                if Task.isCancelled { return }
                beats += 1
                guard let room, let now = content(room) else { continue }
                if now.state.errand == nil { if now.state.playing || now.state.crew != nil { step += 1; if let next = content(room) { send(next) } } }
                else if beats % 10 == 0 { send(now) }
            }
        }
    }
    /// Bruh stops looking: whatever it showed stays as it is until it grows old.
    func rest() { beat?.cancel(); beat = nil }
    func back() { rest(); ended = nil; result = nil }
    func clear() { back(); room = nil; busy = []; answered = []; refresh(front:false) }

    private func send(_ content:ActivityContent<BruhAttributes.ContentState>) {
        guard let live else { return }
        let id = live.id
        Task.detached { for one in ActivityKit.Activity<BruhAttributes>.activities where one.id == id { await one.update(content) } }
    }
    private func end() {
        guard let live else { return }
        self.live = nil
        let id = live.id
        Task.detached { for one in ActivityKit.Activity<BruhAttributes>.activities where one.id == id { await one.end(nil,dismissalPolicy:.immediate) } }
    }

    /// Who is at work, while the computer says that somebody is.
    private func crew(_ room:Room) -> BruhAttributes.Crew? {
        guard let round = room.round, round.over <= 0, !round.jobs.isEmpty else { return nil }
        typealias Stage = BruhAttributes.Crew.Stage
        func stage(_ job:Round.Job) -> Stage { switch job.status { case .needs: .asking; case .ready,.idle: job.failed ? .failed : .done; case .working: .working } }
        let stages = round.jobs.map(stage), all = stages.count, done = stages.filter { $0 == .done || $0 == .failed }.count
        // Keep the rows stable within a priority, even when one of the hidden tasks needs attention.
        let kept = [Stage.asking,.failed,.working,.done].flatMap { priority in
            zip(round.jobs,stages).filter { $0.1 == priority }
        }
        let rows = kept.prefix(Self.rows).map { job,stage in
            let run = room.runs.first { run in
                job.talk == run.talk && run.talk == run.id || job.talk == run.talk+"@auto:"+run.routine
            }
            let routine = room.automations.first { $0.id == run?.routine }
            return BruhAttributes.Crew.Row(id:job.id,talk:run?.talk ?? job.talk,title:String((routine?.name ?? job.title).prefix(60)),place:String((routine?.agent ?? job.place).prefix(40)),client:job.client,stage:stage,share:job.share)
        }
        return .init(rows:rows,stages:stages,from:Date(timeIntervalSince1970:round.began),
                     heading:stages.contains(.failed) ? String(localized:"Hay errores") : all == 1 ? String(localized:"Trabajando") : done == 0 ? String(localized:"\(all) trabajando") : String(localized:"\(done) de \(all) listos"),
                     more:all > rows.count ? String(localized:"y \(all-rows.count) más") : "",old:String(localized:"Sin noticias"))
    }
    /// The system gives the island 160 points: a heading and three rows.
    private static let rows = 3
    /// Who answered in a conversation or is that agent.
    private func client(_ room:Room,_ id:String) -> String? {
        if let job = room.round?.jobs.first(where:{ $0.id == id }) { return job.client }
        if let talk = room.talks.first(where:{ $0.id == id }) { let chosen = talk.engine?.client ?? ""; return chosen.isEmpty ? room.auto : chosen }
        return room.agents.first { $0.id == id }?.client
    }

    /// What waits for an answer comes first, then what is at work, then what has just ended.
    private func errand(_ room:Room) -> BruhAttributes.Errand? {
        func named(_ id:String) -> String { room.talks.first { $0.id == id }?.title ?? room.agents.first { $0.id == id }?.name ?? "Bruh" }
        let waiting = room.approvals.filter { !answered.contains($0.id) }
        // What would be run stays in the app: the lock screen is seen by anyone.
        if let first = waiting.first {
            return .init(kind:.asking,heading:String(localized:"Espera tu permiso"),title:first.title,place:named(first.talk),talk:first.talk,more:waiting.count-1,client:client(room,first.talk),button:String(localized:"Responder"))
        }
        if crew(room) != nil { return nil }
        if let run = room.runs.first(where:{ $0.working }), let routine = room.automations.first(where:{ $0.id == run.routine }) {
            return .init(kind:.working,heading:run.label(routine),title:String(routine.name.prefix(70)),place:room.name,talk:run.talk,more:room.runs.filter(\.working).count-1,
                         old:String(localized:"Sin noticias"),ask:String(localized:"Abre Bruh para ponerte al día"))
        }
        let working = room.talks.filter { $0.status == .working }.sorted { $0.at > $1.at }.map { (id:$0.id,title:$0.title,line:$0.line) } +
            room.agents.filter { $0.status == .working }.map { (id:$0.id,title:$0.name,line:$0.line) }
        if let first = working.first {
            return .init(kind:.working,heading:String(localized:"Trabajando"),title:first.title,place:first.line,talk:first.id,more:working.count-1,
                         old:String(localized:"Sin noticias"),ask:String(localized:"Abre Bruh para ponerte al día"))
        }
        if let result, let routine = room.automations.first(where:{ $0.id == result.routine }) {
            return .init(kind:.done,heading:result.label(routine),title:String(routine.name.prefix(70)),place:"",talk:result.talk,more:0,client:client(room,result.talk),button:String(localized:"Revisar"),failed:result.failed)
        }
        if let ended, room.talks.contains(where:{ $0.id == ended && $0.status == .ready }) {
            let failed = room.talks.first { $0.id == ended }?.failed == true
            return .init(kind:.done,heading:failed ? String(localized:"No se pudo completar") : String(localized:"Listo para revisar"),title:named(ended),place:room.round?.jobs.first { $0.id == ended }?.place ?? "",talk:ended,more:0,client:client(room,ended),button:String(localized:"Revisar"),failed:failed)
        }
        return nil
    }
    private func content(_ room:Room) -> ActivityContent<BruhAttributes.ContentState>? {
        let errand = errand(room), crew = errand == nil ? crew(room) : nil, tune = room.tune.flatMap { $0.over(Date.now.timeIntervalSince1970) ? nil : $0 }
        guard errand != nil || crew != nil || tune != nil else { return nil }
        // A paused song alone does not bring the island up, but one already there stays.
        if errand == nil && crew == nil && live == nil && tune?.playing != true { return nil }
        let endless = (tune?.duration ?? 0) < 1, long = max(1,tune?.duration ?? 1)
        let from = Date(timeIntervalSince1970:tune.map { $0.playing ? $0.began : Date.now.timeIntervalSince1970-$0.at } ?? Date.now.timeIntervalSince1970)
        let to = from.addingTimeInterval(long)
        let state = BruhAttributes.ContentState(title:tune?.title ?? "",artist:tune?.artist ?? "",playing:tune?.playing ?? false,from:from,to:to,endless:endless,
                                                share:min(1,(tune?.at ?? 0)/long),colors:(tune?.colors ?? []).map(Self.lit),step:step,errand:errand,crew:crew)
        let stale:Date? = switch errand?.kind {
        case .working: Date.now.addingTimeInterval(45)
        case .asking: Date.now.addingTimeInterval(900)
        case .done: nil
        case nil where crew != nil: Date.now.addingTimeInterval(45)
        case nil: state.playing && !endless ? to.addingTimeInterval(3) : nil
        }
        // With both there, the island takes the one with more to say.
        return ActivityContent(state:state,staleDate:stale,relevanceScore:errand?.kind == .asking ? 100 : errand != nil || crew != nil ? 50 : 10)
    }
    /// The island is black: a dark cover is brought up until it is seen.
    static func lit(_ hex:UInt32) -> UInt32 {
        let parts = [16,8,0].map { Double(hex >> UInt32($0) & 255) }, top = max(1,parts.max() ?? 1)
        return parts.reduce(0) { all,c in all << 8 | UInt32(min(255,c*max(1,190/top)+(top < 60 ? 40 : 0))) }
    }
}
