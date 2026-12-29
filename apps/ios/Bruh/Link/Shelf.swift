import Foundation

/// The list of conversations in sections: first what asks something of the user, then the rest by when it moved.
nonisolated struct Shelf:Identifiable, Sendable {
    let title:LocalizedStringResource, talks:[Talk]
    /// A project goes by its own name, which is of no language.
    var project:String? = nil
    var id:String { project.map { "proyecto/"+$0 } ?? title.key }

    /// How the list goes, with the same four ways as on the computer.
    nonisolated enum Order:String, CaseIterable, Sendable {
        case recent, date, status, project
        var name:LocalizedStringResource { switch self { case .recent: "Recientes"; case .date: "Por fecha"; case .status: "Por estado"; case .project: "Por proyecto" } }
        var symbol:String { switch self { case .recent: "clock.arrow.circlepath"; case .date: "calendar"; case .status: "circle.dotted.circle"; case .project: "folder" } }
    }
    /// The conversations in the parts of that order, the newest first in each. What is empty is left out. The rules are those of
    /// `app/src/sides/list.rs`: the days are of the calendar, so yesterday at night is yesterday though it was three hours ago.
    static func ordered(_ talks:[Talk],by order:Order,now:Date = .now,calendar:Calendar = .current) -> [Shelf] {
        let newest = talks.sorted { $0.at > $1.at }
        // Waiting comes first within a day or folder, without changing which folder moved last.
        let sorted = newest.filter { $0.status == .needs } + newest.filter { $0.status != .needs }
        func parts(_ names:[LocalizedStringResource],_ place:(Talk) -> Int) -> [Shelf] {
            let grouped = Dictionary(grouping:sorted,by:place)
            return names.indices.compactMap { at in grouped[at].map { Shelf(title:names[at],talks:$0) } }
        }
        switch order {
        case .recent: return sorted.isEmpty ? [] : [Shelf(title:"Recientes",talks:sorted)]
        case .date:
            let today = calendar.startOfDay(for:now)
            func ago(_ days:Int) -> Date { calendar.date(byAdding:.day,value:-days,to:today)! }
            let yesterday = ago(1), week = ago(6)
            return parts(["Hoy","Ayer","Últimos 7 días","Más antiguas"]) { $0.date >= today ? 0 : $0.date >= yesterday ? 1 : $0.date >= week ? 2 : 3 }
        case .status:
            return parts(["Esperan tu respuesta","En curso","Con error","Sin leer","Terminadas"]) { talk in
                switch talk.status { case .needs: 0; case .working: 1; case .ready, .idle: talk.failed ? 2 : talk.unread ? 3 : 4 }
            }
        case .project:
            // The project that moved last goes first, and those of none at the end.
            var names = [String]()
            for talk in newest where !talk.project.isEmpty && !names.contains(talk.project) { names.append(talk.project) }
            let grouped = Dictionary(grouping:sorted,by:\.project)
            return names.map { Shelf(title:"Proyecto",talks:grouped[$0]!,project:$0) }+(grouped[""].map { [Shelf(title:"Sin proyecto",talks:$0)] } ?? [])
        }
    }

    /// What a folder shows before it is opened whole: the first four, and none that asks for something is left inside.
    static func preview(_ talks:[Talk]) -> [Talk] {
        guard talks.count > 5 else { return talks }
        return talks.enumerated().filter { $0.offset < 4 || $0.element.status == .needs || $0.element.status == .working || $0.element.unread }.map(\.element)
    }

    static func of(_ talks:[Talk],search:String = "",now:Date = .now,calendar:Calendar = .current) -> [Shelf] {
        let wanted = search.trimmingCharacters(in:.whitespaces)
        let found = talks.filter { talk in
            // Every word somewhere, without accents mattering: «portada oscuro» finds «Pasar la portada a modo oscuro».
            wanted.split(separator:" ").allSatisfy { word in
                [talk.title,talk.project,talk.line].contains { $0.range(of:word,options:[.caseInsensitive,.diacriticInsensitive]) != nil }
            }
        }
        .sorted { $0.at > $1.at }
        let today = calendar.startOfDay(for:now)
        let yesterday = calendar.date(byAdding:.day,value:-1,to:today)!, week = calendar.date(byAdding:.day,value:-7,to:today)!
        let order:[LocalizedStringResource] = ["Te necesitan","Trabajando","Listas para revisar","Hoy","Ayer","Esta semana","Antes"]
        func place(_ talk:Talk) -> Int {
            switch talk.status {
            case .needs: 0
            case .working: 1
            case .ready: 2
            case .idle: talk.date >= today ? 3 : talk.date >= yesterday ? 4 : talk.date >= week ? 5 : 6
            }
        }
        let grouped = Dictionary(grouping:found,by:place)
        return order.indices.compactMap { at in grouped[at].map { Shelf(title:order[at],talks:$0) } }
    }
}
