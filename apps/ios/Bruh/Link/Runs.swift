import Foundation

/// Persist only event IDs. A background refresh might be the first time this process has seen the computer.
nonisolated struct RunHistory:Codable {
    private var seen = [String]()
    private var primed = false
    mutating func changes(_ runs:[AutomationRun]) -> [AutomationRun] {
        let previous = Set(seen)
        let events = runs.filter { !previous.contains($0.event) && (primed || $0.working) }
        let incoming = runs.map(\.event).filter { !previous.contains($0) }
        seen = Array((incoming + seen).prefix(128))
        primed = true
        return events
    }
}

nonisolated extension AutomationRun {
    var event:String { (working ? "start." : "end.") + id }
    func label(_ routine:Automation) -> String {
        if failed { return String(localized:"No se pudo completar") }
        if working { return routine.agent.isEmpty ? String(localized:"Automatización en curso") : String(localized:"\(routine.agent) inició la automatización") }
        return routine.agent.isEmpty ? String(localized:"Resultado listo") : String(localized:"\(routine.agent) tiene el resultado")
    }
}
