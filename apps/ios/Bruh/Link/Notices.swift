import BackgroundTasks
import SwiftUI
import UserNotifications

/// Notices of this phone, made by the app itself while iOS lets it look. There is no server that wakes it.
@Observable final class Notices {
    nonisolated static let refresh = "pe.corx.Bruh.movil.mirar"
    enum Level:String, CaseIterable {
        case all, asks, none
        var name:String { switch self { case .all: String(localized:"Todo"); case .asks: String(localized:"Solo permisos"); case .none: String(localized:"Nada") } }
    }
    /// The switch from before was on or off: on was everything.
    private(set) var level = UserDefaults.standard.string(forKey:"notices.level").flatMap(Level.init) ?? (UserDefaults.standard.bool(forKey:"notices") ? .all : .none)
    /// Only while nobody is at the computer: there they can already be seen.
    var onlyAway = UserDefaults.standard.bool(forKey:"notices.away") { didSet { UserDefaults.standard.set(onlyAway,forKey:"notices.away") } }
    /// The user said no in Settings: only there can it be changed.
    private(set) var blocked = false
    var on:Bool { level != .none }

    func choose(_ wanted:Level) async {
        if wanted != .none, !(await allow()) { level = .none }
        else { level = wanted }
        UserDefaults.standard.set(level.rawValue,forKey:"notices.level")
    }
    private func allow() async -> Bool {
        let allowed = (try? await UNUserNotificationCenter.current().requestAuthorization(options:[.alert,.sound,.badge])) ?? false
        blocked = !allowed
        return allowed
    }
    private static let runsKey = "notices.runs"
    private var history = UserDefaults.standard.data(forKey:Notices.runsKey).flatMap { try? JSONDecoder().decode(RunHistory.self,from:$0) } ?? RunHistory()
    func reset() {
        history = RunHistory()
        UserDefaults.standard.removeObject(forKey:Self.runsKey)
        Foreground.shared.destination = nil
        clear()
    }
    /// What is new of the automations, always kept as known. It is only told with the app behind: in front it is already seen.
    func runs(_ room:Room,away:Bool) -> [AutomationRun] {
        let events = history.changes(room.runs)
        if !events.isEmpty || UserDefaults.standard.data(forKey:Self.runsKey) == nil {
            UserDefaults.standard.set(try? JSONEncoder().encode(history),forKey:Self.runsKey)
        }
        guard away, level == .all, !(onlyAway && room.level >= 2 && !room.away) else { return events }
        for run in events {
            guard let routine = room.automations.first(where:{ $0.id == run.routine }) else { continue }
            let title = run.failed && !routine.agent.isEmpty ? "\(routine.agent) · \(run.label(routine))" : run.label(routine)
            post("run."+run.event,title,routine.name,room.approvals.count,talk:run.talk)
        }
        return events
    }
    func tell(_ room:Room,asks:[Approval],done:[Talk]) {
        guard on, !(onlyAway && room.level >= 2 && !room.away) else { return }
        let titles = Dictionary(room.talks.map { ($0.id,$0.title) }+room.agents.map { ($0.id,$0.name) }) { $1 }
        for ask in asks { post(ask.id,String(localized:"Bruh te necesita"),titles[ask.talk] ?? ask.title,room.approvals.count,talk:ask.talk) }
        if level == .all { for talk in done { post(talk.id,String(localized:"Listo para revisar"),talk.title,room.approvals.count,talk:talk.id) } }
    }
    /// One to see how they look and that they arrive. It comes a moment later, shown even with the app in front.
    func test() async {
        guard await allow() else { return }
        post("prueba","Bruh",String(localized:"Así te avisaré."),0,after:1)
    }
    private func post(_ id:String,_ title:String,_ text:String,_ badge:Int,after:Double = 0,talk:String? = nil) {
        let note = UNMutableNotificationContent()
        if let talk { note.userInfo = ["talk":talk]; note.threadIdentifier = talk }
        note.title = title; note.body = text; note.sound = .default; note.badge = NSNumber(value:badge)
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier:id,content:note,trigger:after > 0 ? UNTimeIntervalNotificationTrigger(timeInterval:after,repeats:false) : nil))
    }
    func clear() {
        UNUserNotificationCenter.current().removeAllDeliveredNotifications()
        UNUserNotificationCenter.current().setBadgeCount(0)
    }
    func schedule() {
        guard on else { return }
        let wake = BGAppRefreshTaskRequest(identifier:Self.refresh)
        wake.earliestBeginDate = Date(timeIntervalSinceNow:15*60)
        try? BGTaskScheduler.shared.submit(wake)
    }
}

/// Without it iOS keeps a notice quiet while the app is in front, and the test would seem not to arrive.
@Observable final class Foreground:NSObject, UNUserNotificationCenterDelegate {
    static let shared = Foreground()
    var destination:String?
    nonisolated func userNotificationCenter(_ center:UNUserNotificationCenter,didReceive response:UNNotificationResponse) async {
        guard response.actionIdentifier == UNNotificationDefaultActionIdentifier,
              let talk = response.notification.request.content.userInfo["talk"] as? String else { return }
        await MainActor.run { self.destination = talk }
    }
    nonisolated func userNotificationCenter(_ center:UNUserNotificationCenter,willPresent notification:UNNotification) async -> UNNotificationPresentationOptions { [.banner,.sound] }
}
