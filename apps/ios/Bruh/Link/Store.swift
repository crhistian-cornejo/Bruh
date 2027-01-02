import Network
import SwiftUI
import UIKit

/// What the screens look at. The computer is the one that knows: here there is only the last thing it said.
@Observable final class Store {
    enum Reach:Equatable {
        case finding, here, away(String), expired(String), stranger
        var lost:Bool { switch self { case .away, .expired, .stranger: true; case .finding, .here: false } }
        var isExpired:Bool { if case .expired = self { true } else { false } }
    }
    private(set) var pairing = Vault.read()
    /// The welcome is up: the first time, with no computer paired. It stays until a computer is paired.
    var welcoming = false
    private(set) var reach = Reach.finding
    private(set) var room:Room?
    private(set) var pages = [String:Page]()
    /// What went wrong with the last thing the user did, and what went right when it is worth saying.
    var notice:String?
    var toast:String?
    /// By which way the computer answers and how long it takes; nil while there is no line.
    private(set) var link:Wire.Health?
    /// The long explanation of why the computer is not found. It is shown the first time it happens and never again: after that
    /// the badge on the face says it.
    private(set) var explaining:String?
    /// Last access refusal when the computer supports one-click access requests.
    private(set) var accessPrompt:Wire.Fault?
    var hasLineCard:Bool { reach == .stranger || reach.isExpired || accessPrompt != nil || explaining != nil }
    /// A code that came in a link, waiting for the user to say yes.
    var invitation:String?
    /// What a new conversation and an agent can be set with, and the skills of the computer; asked for when a screen needs them.
    private(set) var setup:Setup?
    private(set) var skills:[Skill]?
    /// The conversations put away; nil until they are looked at.
    private(set) var archive:Archive?
    /// The approvals already answered from here, until the computer takes them away.
    private(set) var answered = Set<String>()
    /// The conversation of the first tab.
    var main:String? { didSet { UserDefaults.standard.set(main,forKey:"main") } }
    /// A new conversation was asked for and nothing has been sent yet.
    var fresh = false
    /// Puts a conversation in front, or a new one.
    func open(_ talk:String?) { fresh = talk == nil; if let talk { main = talk } }
    /// What is half written in each conversation: going from one to another does not lose it.
    var drafts = [String:String]()
    /// And what is half answered in each question.
    struct Reply { var chosen = [Int:Set<String>](), own = [Int:String]() }
    var replies = [String:Reply]()
    /// What has been touched in each `ask` block, and which ones have been sent.
    var forms = [Int:Form.Answers]()
    /// The one that was shown because nobody chose. It stays while the user looks, whatever moves in the others.
    private var held:String?
    /// Marks of this phone only: the link carries neither pins nor reactions.
    var pins = Set(UserDefaults.standard.stringArray(forKey:"pins") ?? []) { didSet { UserDefaults.standard.set(Array(pins),forKey:"pins") } }
    /// How the list goes: of this phone, as the computer has its own.
    var order = Shelf.Order(rawValue:UserDefaults.standard.string(forKey:"order") ?? "") ?? .project { didSet { UserDefaults.standard.set(order.rawValue,forKey:"order") } }
    var reactions = UserDefaults.standard.dictionary(forKey:"reactions") as? [String:String] ?? [:] { didSet { UserDefaults.standard.set(reactions,forKey:"reactions") } }
    /// Goes up when he has to look happy for a moment.
    private(set) var cheers = 0
    let notices = Notices()
    @ObservationIgnored let island = Island()

    @ObservationIgnored private var looking:Task<Void,Never>?
    @ObservationIgnored private var rest:UIBackgroundTaskIdentifier = .invalid
    @ObservationIgnored private var away = false
    @ObservationIgnored private let network = NWPathMonitor()
    @ObservationIgnored private var path:String?
    @ObservationIgnored private var whereabouts = Whereabouts(UserDefaults.standard.dictionary(forKey:"wrote") as? [String:String] ?? [:])
    @ObservationIgnored private lazy var locator = Locator()
    @ObservationIgnored private var locating = false

    init() {
        main = UserDefaults.standard.string(forKey:"main")
        welcoming = Greeting.due(paired:pairing != nil)
        // Another network, or the same one back: what was open is no good and there is no reason to wait.
        network.pathUpdateHandler = { [weak self] path in
            let now = "\(path.status) "+path.availableInterfaces.map(\.name).joined(separator:",")
            Task { @MainActor in self?.moved(now) }
        }
        network.start(queue:.global(qos:.utility))
    }
    private func moved(_ now:String) {
        let old = path
        path = now
        guard old != nil, old != now, !away, pairing != nil else { return }
        looking?.cancel()
        Task { await Wire.sleep(); look() }
    }

    var talks:[Talk] { erased.isEmpty ? room?.talks ?? [] : (room?.talks ?? []).filter { !erased.contains($0.id) } }
    /// Erased here, and still in what the computer said last.
    private var erased = Set<String>()
    var agents:[Agent] { room?.agents ?? [] }
    /// By its conversation or by the name it signs with.
    func agent(_ key:String?) -> Agent? { guard let key, !key.isEmpty else { return nil }; return agents.first { $0.id == key || $0.name == key } }
    /// The computer keeps replies and reactions. With one from before they stay on this phone.
    var synced:Bool { (room?.level ?? 0) >= 1 }
    /// It lists skills and files, takes a model and edits agents.
    var editable:Bool { (room?.level ?? 0) >= 2 }
    /// It says who answers in each conversation and takes a change of it.
    var chooses:Bool { (room?.level ?? 0) >= 3 }
    /// It hands over the files an answer changed, their lines and the pictures of a message.
    var reviews:Bool { (room?.level ?? 0) >= 4 }
    /// It erases, names and closes conversations, and lets projects go.
    var orders:Bool { (room?.level ?? 0) >= 6 }
    /// It hands over what was run and read to answer, with its output, and the files it made.
    var tells:Bool { (room?.level ?? 0) >= 7 }
    /// It keeps conversations put away, and passes to the task what was answered apart.
    var stores:Bool { (room?.level ?? 0) >= 8 }
    /// It hands over what an agent saw while it worked.
    var sees:Bool { (room?.level ?? 0) >= 9 }
    /// It gives the logos of the sites it looked at.
    var logos:Bool { (room?.level ?? 0) >= 10 }
    /// What matters most now, and where: what waits for somebody; if not, what works; if not, what has finished. At rest, the last one.
    struct Pulse:Equatable { var status = Status.idle, talks = [String]() }
    var pulse:Pulse {
        let all = agents.map { ($0.id,$0.status) }+talks.sorted { $0.at > $1.at }.map { ($0.id,$0.status) }
        for one in [Status.needs,.working,.ready] {
            let some = all.filter { $0.1 == one }.map(\.0)
            if !some.isEmpty { return Pulse(status:one,talks:some) }
        }
        return Pulse(talks:talks.max { $0.at < $1.at }.map { [$0.id] } ?? [])
    }
    /// Who answers in what is at work now, for the light of the foot; nil with nobody at work, or with no line to know it.
    var busy:[String]? {
        guard !reach.lost else { return nil }
        let some = talks.filter { $0.status == .working }.map { $0.engine?.client ?? "" }+agents.filter { $0.status == .working }.map { $0.client ?? "" }
        return some.isEmpty ? nil : Array(Set(some)).sorted()
    }
    /// Models chosen here that the computer does not show yet, by conversation.
    private(set) var choosing = [String:Engine]()
    /// Who was chosen in a conversation, or for a new one when there is none; what was just chosen here counts already.
    func engine(of talk:String) -> Engine {
        if talk.isEmpty { return room?.engine ?? setup?.engine ?? Engine() }
        return choosing[talk] ?? self.talk(talk)?.engine ?? Engine()
    }
    func choose(_ engine:Engine,for talk:String) {
        choosing[talk] = engine
        Task {
            let taken = await ask(.engine(talk:talk,engine))
            // Refused: it goes back to what the computer says. Taken: the next word from it shows it.
            if !taken { choosing[talk] = nil; return }
            try? await Task.sleep(for:.seconds(4))
            if choosing[talk] == engine { choosing[talk] = nil }
        }
    }
    /// Reactions given here that the conversation does not show yet, by conversation and message; empty is taking it off.
    private(set) var feeling = [String:String]()
    func react(_ talk:String,_ item:String,_ emoji:String) {
        let key = talk+"/"+item
        withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .press) { feeling[key] = emoji }
        Task {
            // A refusal leaves things as the computer has them.
            if await !ask(.react(talk:talk,item:item,emoji:emoji)) { withAnimation(.press) { feeling[key] = nil } }
        }
    }
    var approvals:[Approval] { (room?.approvals ?? []).filter { !answered.contains($0.id) } }
    func approvals(of talk:String) -> [Approval] { approvals.filter { $0.talk == talk } }
    func talk(_ id:String?) -> Talk? { talks.first { $0.id == id } ?? agents.first { $0.id == id }?.talk }
    /// The chosen one while it exists; if not, the last with something in it.
    var current:Talk? { talk(main) ?? talk(held) ?? newest }
    private var newest:Talk? { talks.max { $0.at < $1.at } }

    // MARK: Pairing

    func pair(_ code:String) async throws {
        let made = try await Wire.pair(code:code,name:UIDevice.current.name)
        guard Vault.write(made) else { throw Wire.Fault(kind:.refused,error:String(localized:"El teléfono no pudo guardar la clave.")) }
        looking?.cancel()
        await Wire.sleep()
        pairing = made
        Greeting.seen(); welcoming = false
        clear()
        look()
    }
    func forget() {
        looking?.cancel(); looking = nil
        Vault.write(nil)
        pairing = nil; clear()
        Task { await Wire.sleep() }
    }
    private func clear() {
        WidgetFeed.clear()
        notices.reset()
        island.clear()
        Paint.shared.take(nil)
        room = nil; pages = [:]; drafts = [:]; replies = [:]; forms = [:]; main = nil; held = nil; fresh = false
        whereabouts = Whereabouts(); UserDefaults.standard.removeObject(forKey:"wrote")
        setup = nil; skills = nil; archive = nil; choosing = [:]; link = nil; explaining = nil; reach = .finding
    }
    /// The link said yes to: the code of a link pairs only when the user agrees.
    func accept(_ code:String) async {
        invitation = nil
        do {
            try await pair(code)
            toast = String(localized:"Emparejado con \(pairing?.computer.name ?? String(localized:"tu ordenador"))")
            Haptics.play(.arrive)
        } catch { notice = error.localizedDescription }
    }

    // MARK: Looking

    /// Keeps the list up to date, and comes back by itself when the network does.
    func look() {
        looking?.cancel()
        guard pairing != nil else { return }
        if room == nil { reach = .finding }
        looking = Task { [weak self] in
            var wait = 1.0
            while !Task.isCancelled {
                guard let pairing = self?.pairing else { return }
                for await news in Wire.watch(pairing,notices:self?.notices.on) {
                    switch news {
                    case .room(let room): self?.hear(room); wait = 1
                    case .page: break
                    case .link(let health): self?.heard(health)
                    case .over(let why):
                        guard !Task.isCancelled else { return }
                        if why.kind == .stranger { withAnimation(.snap) { self?.link = nil; self?.reach = .stranger }; return }
                        if why.code == .linkExpired { withAnimation(.snap) { self?.link = nil; self?.reach = .expired(why.localizedDescription) } }
                        else { self?.lost(why.localizedDescription) }
                    }
                }
                try? await Task.sleep(for:.seconds(wait))
                // It never gives up, and never waits long: an attempt costs next to nothing.
                wait = min(5,wait*1.6)
            }
        }
    }
    private func lost(_ why:String) {
        if !UserDefaults.standard.bool(forKey:"told.away") {
            UserDefaults.standard.set(true,forKey:"told.away")
            explaining = why
        }
        withAnimation(.snap) { link = nil; reach = .away(why) }
    }
    func understood() { withAnimation(.snap) { explaining = nil } }
    private func heard(_ health:Wire.Health) {
        withAnimation(.snap) { link = health }
        if var pairing, let place = pairing.computer.addresses.firstIndex(of:health.via), place > 0 {
            // The one that answered goes first: next time it is tried before the others.
            pairing.computer.addresses.remove(at:place)
            pairing.computer.addresses.insert(health.via,at:0)
            keep(pairing)
        }
    }
    private func keep(_ new:Pairing) {
        pairing = new
        Vault.write(new)
    }
    private func hear(_ new:Room) {
        let old = room
        let came = reach != .here
        Paint.shared.take(new.theme)
        withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .smooth(duration:0.3)) { room = new; reach = .here; explaining = nil; if let need = accessPrompt?.needed, let have = new.permit?.access, have == "all" || have == need { accessPrompt = nil }; if talk(held) == nil { held = newest?.id } }
        answered.formIntersection(new.approvals.map(\.id))
        erased.formIntersection(new.talks.map(\.id))
        let events = notices.runs(new,away:away)
        WidgetFeed.update(new)
        island.show(new,answered:answered,front:UIApplication.shared.applicationState == .active,events:events)
        choosing = choosing.filter { id,engine in (new.talks.first { $0.id == id }?.engine ?? new.agents.first { $0.id == id }?.engine) != engine }
        let waiting = Set(new.approvals.map(\.id))
        if replies.keys.contains(where:{ !waiting.contains($0) }) { replies = replies.filter { waiting.contains($0.key) } }
        if came && !away { Sounds.shared.play(.link) }
        if let old {
            if !away { heard(since:old,new) }
            let was = Dictionary(old.talks.map { ($0.id,$0.status) }) { $1 }
            let done = new.talks.filter { $0.status == .ready && was[$0.id] != .ready }
            if !done.isEmpty { cheers += 1 }
            if away { notices.tell(new,asks:new.approvals.filter { ask in !old.approvals.contains { $0.id == ask.id } },done:done.filter { talk in !new.runs.contains { !$0.working && $0.talk == talk.id && abs($0.at-talk.at) < 2 } }) }
        }
        locate()
        guard var pairing, !new.addresses.isEmpty else { return }
        // The router may give it another address tomorrow. The loopback, which only the simulator has, is not told and stays,
        // and the one that answers now stays first.
        let local = pairing.computer.addresses.filter { $0.hasPrefix("127.0.0.1:") }
        var addresses = local+new.addresses.filter { !local.contains($0) }
        if let via = link?.via ?? pairing.computer.addresses.first, let place = addresses.firstIndex(of:via) { addresses.remove(at:place); addresses.insert(via,at:0) }
        guard pairing.computer.addresses != addresses || pairing.computer.name != new.name else { return }
        pairing.computer.addresses = addresses; pairing.computer.name = new.name
        keep(pairing)
    }
    /// What changed while the app is in front, as the computer would sound it: the weightiest wins when two come at once.
    private func heard(since old:Room,_ new:Room) {
        if new.approvals.contains(where:{ ask in !old.approvals.contains { $0.id == ask.id } }) { Sounds.shared.play(.ask) }
        let was = Dictionary(old.talks.map { ($0.id,$0.status) }) { $1 }
        if new.talks.contains(where:{ $0.status == .ready && was[$0.id] != nil && was[$0.id] != .ready }) { Sounds.shared.play(.receive) }
        for agent in new.agents where agent.status != .working && agent.status != .needs && old.agents.contains(where:{ $0.id == agent.id && $0.status == .working }) {
            Sounds.shared.agent(sound:agent.sound,tone:agent.tone)
        }
    }
    /// Opening a conversation counts as using it, as on the computer. Quietly: nobody asked for anything.
    func looked(_ talk:String) async {
        guard let pairing, reach == .here else { return }
        _ = try? await Wire.ask(pairing,.seen(talk:talk))
    }
    /// Follows a conversation while its screen is there.
    func follow(_ talk:String) async {
        while !Task.isCancelled {
            guard let pairing else { return }
            if reach == .here {
                for await news in Wire.watch(pairing,talk:talk) {
                    if case .page(let page) = news { pages[talk] = page; settle(page) }
                }
            }
            try? await Task.sleep(for:.seconds(1.2))
        }
    }

    /// What the computer already shows stops being remembered here.
    private func settle(_ page:Page) {
        guard !feeling.isEmpty else { return }
        for item in page.items {
            let key = page.id+"/"+item.id
            if let wanted = feeling[key], wanted == item.reactions.first(where:{ $0.by.isEmpty })?.emoji ?? "" { feeling[key] = nil }
        }
    }

    // MARK: Doing

    /// True if the computer took it. If not, the reason is in `notice`.
    @discardableResult func ask(_ ask:Ask) async -> Bool { await opened(ask) != nil }
    private func opened(_ ask:Ask) async -> String? {
        guard let pairing else { return nil }
        switch ask {
        case .stop: Sounds.shared.play(.stop)
        case .react(_,_,let emoji) where !emoji.isEmpty: Sounds.shared.play(.react)
        default: break
        }
        // Noted before it goes: the question of where one is may come back before the answer to this.
        let before = whereabouts.said
        if case .send(let talk,let text,_) = ask { wrote(text,in:talk) }
        do {
            let made = try await Wire.ask(pairing,ask) ?? ""
            if case .new(_,let text,_) = ask, !made.isEmpty { wrote(text,in:made) }
            return made
        } catch {
            if case .send = ask { whereabouts.said = before; UserDefaults.standard.set(before,forKey:"wrote") }
            failed(error)
            return nil
        }
    }
    private func wrote(_ text:String,in talk:String) {
        whereabouts.wrote(text,in:talk,agents:agents)
        UserDefaults.standard.set(whereabouts.said,forKey:"wrote")
        locate()
    }
    /// Says where this phone is when a task needs it and this is the phone that asked for the task. The position goes straight to the
    /// computer and stays nowhere.
    private func locate() {
        guard !locating, UIApplication.shared.applicationState != .background, let pairing, let asked = whereabouts.pending(room,away:away) else { return }
        locating = true
        Task {
            // Something else may have been asked meanwhile.
            defer { locating = false; locate() }
            // Another phone may have written there since.
            guard whereabouts.mine(asked,await page(asked.talk)) else { whereabouts.answered(asked); return }
            guard whereabouts.pending(room,away:away) == asked else { return }
            let found = await locator.ask()
            whereabouts.answered(asked)
            // Quietly: nobody pressed anything, and the computer says what it did with it. When the phone does not know where it is
            // nothing is said: it is not the user who refuses.
            switch found {
            case .here(let lat,let lon,let accuracy): _ = try? await Wire.ask(pairing,.here(id:asked.id,lat:lat,lon:lon,accuracy:accuracy))
            case .refused: _ = try? await Wire.ask(pairing,.hidden(id:asked.id))
            case .unknown: break
            }
        }
    }
    /// The conversation as the computer has it now, or the last one seen.
    private func page(_ talk:String) async -> Page? {
        guard let pairing else { return nil }
        let asked = Task { () -> Page? in
            for await news in Wire.watch(pairing,talk:talk) { if case .page(let page) = news { return page } }
            return nil
        }
        let limit = Task { try? await Task.sleep(for:.seconds(4)); asked.cancel() }
        defer { limit.cancel() }
        return await asked.value ?? pages[talk]
    }
    private func failed(_ error:Error) {
        if let fault = error as? Wire.Fault {
            if fault.kind == .stranger { withAnimation(.snap) { reach = .stranger } }
            else if fault.code == .linkExpired { withAnimation(.snap) { reach = .expired(fault.localizedDescription) } }
            else if fault.code == .linkAccess && (room?.capabilities.accessRequest == true || (room?.level ?? 0) >= 11) {
                withAnimation(.snap) { accessPrompt = fault }
            }
        }
        notice = error.localizedDescription
    }
    /// Asks the computer to show the one-click renewal or access-elevation card.
    func requestAccess(_ access:String,reason:String = "") async {
        guard let pairing else { return }
        do {
            _ = try await Wire.ask(pairing,.requestAccess(access:access,reason:reason))
            withAnimation(.snap) { accessPrompt = nil }
            toast = String(localized:"Solicitud enviada al ordenador")
        } catch {
            notice = error.localizedDescription
        }
    }
    func dismissAccessPrompt() { withAnimation(.snap) { accessPrompt = nil } }
    func start(_ text:String,in project:String,engine:Engine = Engine()) async -> String? {
        // A computer of level 2 takes a model, but not «auto».
        let asked = !editable || (engine.client == "auto" && !chooses) ? Engine() : engine
        return await opened(.new(project:project,text:text,engine:asked))
    }

    // MARK: Asked when a screen needs it

    private func get<Value:Decodable & Sendable>(_ ask:Ask,quiet:Bool = false) async -> Value? {
        guard let pairing, editable else { return nil }
        do { return try await Wire.get(pairing,ask) as Value }
        catch {
            if !quiet { failed(error) }
            return nil
        }
    }
    func loadSetup() async { if let found:Setup = await get(.setup,quiet:true) { setup = found } }
    func loadSkills() async {
        nonisolated struct Told:Decodable, Sendable { let skills:[Skill] }
        if let told:Told = await get(.skills,quiet:true) { skills = told.skills }
    }
    func files(talk:String,project:String,matching query:String) async -> [String] {
        nonisolated struct Told:Decodable, Sendable { let files:[String] }
        let told:Told? = await get(.files(talk:talk,project:project,query:query),quiet:true)
        return told?.files ?? []
    }
    /// What these answer is shown where it was asked, so they keep their failures to themselves.
    func changes(talk:String,item:String) async -> ChangedFiles? { await get(.changes(talk:talk,item:item),quiet:true) }
    func diff(talk:String,item:String,path:String,whole:Bool) async -> Diff? { await get(.diff(talk:talk,item:item,path:path,whole:whole),quiet:true) }
    func work(talk:String,item:String) async -> Work? { await get(.work(talk:talk,item:item),quiet:true) }
    /// Downloaded videos, audio and documents kept while there is room so reopening them does not fetch twice.
    private let fetched:NSCache<NSString,NSData> = { let cache = NSCache<NSString,NSData>(); cache.totalCostLimit = 64 << 20; return cache }()
    /// A file of a message (video, audio or document); the reason it cannot travel is said unless `quiet`.
    func attachment(talk:String,item:String,index:Int,quiet:Bool = false) async -> Data? {
        nonisolated struct Told:Decodable, Sendable { let data:String }
        let key = "\(pairing?.computer.pin ?? "")/\(talk)/\(item)/\(index)" as NSString
        if let found = fetched.object(forKey:key) { return found as Data }
        guard let told:Told = await get(.file(talk:talk,item:item,index:index),quiet:quiet), let data = Data(base64Encoded:told.data) else { return nil }
        fetched.setObject(data as NSData,forKey:key,cost:data.count)
        return data
    }
    /// A file an answer handed over; the reason it cannot travel is said.
    func file(talk:String,_ made:Made) async -> Data? {
        await attachment(talk:talk,item:made.item,index:made.index)
    }
    /// Kept while there is room: a conversation scrolled back and forth does not ask for the same one twice.
    private let pictured:NSCache<NSString,NSData> = { let cache = NSCache<NSString,NSData>(); cache.totalCostLimit = 48 << 20; return cache }()
    func picture(talk:String,item:String,index:Int) async -> Data? {
        nonisolated struct Told:Decodable, Sendable { let data:String }
        let key = "\(pairing?.computer.pin ?? "")/\(talk)/\(item)/\(index)" as NSString
        if let found = pictured.object(forKey:key) { return found as Data }
        guard let told:Told = await get(.picture(talk:talk,item:item,index:index),quiet:true), let data = Data(base64Encoded:told.data) else { return nil }
        pictured.setObject(data as NSData,forKey:key,cost:data.count)
        return data
    }
    /// What an agent saw, no longer than `side`. Its name is the same while it works and afterwards, so it is asked for once; one
    /// already here that is larger also serves.
    func sight(talk:String,item:String,id:String,side:Int) async -> Data? {
        nonisolated struct Told:Decodable, Sendable { let data:String }
        let base = "\(pairing?.computer.pin ?? "")/\(talk)/vista/\(id)/"
        for known in [Flight.tiny,Flight.near,Flight.whole] where known >= side {
            if let found = pictured.object(forKey:base+"\(known)" as NSString) { return found as Data }
        }
        guard let told:Told = await get(.sight(talk:talk,item:item,id:id,side:side),quiet:true), let data = Data(base64Encoded:told.data) else { return nil }
        pictured.setObject(data as NSData,forKey:base+"\(side)" as NSString,cost:data.count)
        return data
    }
    /// The logo of a site, kept for every conversation; nil when it has none.
    func site(_ site:String,of talk:String) async -> Data? {
        nonisolated struct Told:Decodable, Sendable { let data:String }
        let key = "sitio/\(site)" as NSString
        if let found = pictured.object(forKey:key) { return found.length > 0 ? found as Data : nil }
        guard logos, let told:Told = await get(.site(talk:talk,site:site),quiet:true), let data = Data(base64Encoded:told.data) else { return nil }
        pictured.setObject(data as NSData,forKey:key,cost:data.count)
        return data.isEmpty ? nil : data
    }
    func sheet(_ id:String) async -> Sheet? { await get(.sheet(id:id)) }
    /// Makes or changes an agent; its conversation's name, or nil with the reason in `notice`.
    func save(_ sheet:Sheet) async -> String? {
        nonisolated struct Made:Decodable, Sendable { let agent:String }
        let made:Made? = await get(.save(sheet))
        return made?.agent
    }
    /// How it ended: gone, still there because its copy has work that is nowhere else, or refused with the reason in `notice`.
    enum Erasing { case gone, kept(Int), refused }
    private nonisolated struct Kept:Decodable, Sendable { let kept:Int }
    func erase(_ talk:String,force:Bool = false) async -> Erasing {
        guard let told:Kept = await get(.erase(talk:talk,force:force)) else { return .refused }
        guard told.kept == 0 else { return .kept(told.kept) }
        Sounds.shared.play(.erase)
        withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .snap) { _ = erased.insert(talk) }
        pins.remove(talk); drafts[talk] = nil; pages[talk] = nil
        // It may have been one of those put away.
        archive?.talks.removeAll { $0.id == talk }
        return .gone
    }
    func loadArchive() async { if let told:Archive = await get(.archived) { archive = told } }
    /// Puts a conversation away. It ends as erasing does: one whose copy has work that is nowhere else is asked about first.
    func archive(_ talk:String,force:Bool = false) async -> Erasing {
        guard let told:Kept = await get(.archive(talk:talk,force:force)) else { return .refused }
        guard told.kept == 0 else { return .kept(told.kept) }
        Sounds.shared.play(.close)
        withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .snap) { _ = erased.insert(talk) }
        pins.remove(talk); pages[talk] = nil
        toast = String(localized:"Conversación archivada")
        // The list is asked for again when it is looked at.
        archive = nil
        return .gone
    }
    /// Brings one back; the conversation it is now, or nil with the reason in `notice`.
    func restore(_ stored:Stored) async -> String? {
        nonisolated struct Back:Decodable, Sendable { let talk:String }
        guard let back:Back = await get(.restore(id:stored.id)) else { return nil }
        Sounds.shared.play(.open)
        erased.remove(back.talk)
        withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .snap) { archive?.talks.removeAll { $0.id == stored.id } }
        return back.talk
    }
    /// Takes a project off the list of the computer, with its conversations or without; its folder stays there.
    func unlink(_ project:Project,erase:Bool,force:Bool = false) async -> Erasing {
        guard let told:Kept = await get(.unlink(project,erase:erase,force:force)) else { return .refused }
        guard told.kept == 0 else { return .kept(told.kept) }
        Sounds.shared.play(.erase)
        return .gone
    }
    func remove(agent id:String) async -> Bool {
        let gone = await ask(.remove(id:id))
        if gone { Sounds.shared.play(.erase) }
        return gone
    }
    func answer(_ approval:Approval,yes:Bool,choices:[[String]] = []) async {
        withAnimation(.smooth(duration:0.3)) { _ = answered.insert(approval.id) }
        if await !ask(.answer(approval:approval.id,yes:yes,choices:choices)) { withAnimation(.smooth(duration:0.3)) { _ = answered.remove(approval.id) } }
    }

    // MARK: In front and behind

    func enter() {
        away = false
        island.back()
        held = nil
        endRest()
        notices.clear()
        look()
    }
    /// iOS lets it go on for a few seconds. After that it only wakes when the system wants, so nothing here is a promise.
    func leave() {
        guard pairing != nil else { return }
        away = true
        island.leave()
        notices.schedule()
        guard rest == .invalid else { return }
        rest = UIApplication.shared.beginBackgroundTask { [weak self] in self?.doze() }
        Task { try? await Task.sleep(for:.seconds(25)); if away { doze() } }
    }
    private func doze() {
        looking?.cancel(); looking = nil
        island.rest()
        reach = .finding
        Task { await Wire.sleep(); endRest() }
    }
    private func endRest() {
        if rest != .invalid { UIApplication.shared.endBackgroundTask(rest); rest = .invalid }
    }
    /// One look, when the system wakes the app.
    func glance() async {
        // Opened by the system from nothing there was no `leave` to say it.
        if UIApplication.shared.applicationState == .background { away = true }
        notices.schedule()
        guard let pairing, let new = try? await Wire.room(pairing) else { return }
        hear(new)
        reach = .finding
        await Wire.sleep()
    }
}
