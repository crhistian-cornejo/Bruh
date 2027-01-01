import SwiftUI
import WidgetKit

/// The agents of the user: who waits, who works and how the last task of the others ended. What they say stays in the app.
struct AgentsWidget:Widget {
    var body:some WidgetConfiguration {
        StaticConfiguration(kind:WidgetKinds.agents,provider:NewsProvider()) { AgentsView(entry:$0).widgetGround() }
            .configurationDisplayName("Agentes").description("En qué está cada uno y cómo acabó lo último que hizo.").bruhSizes()
    }
}

private struct AgentsView:View {
    @Environment(\.widgetFamily) private var family
    let entry:NewsEntry
    var body:some View {
        if let news = entry.news, let first = news.agents.first {
            Group {
                switch family {
                case .accessoryRectangular:
                    fitting(news.agents) { all in
                        VStack(alignment:.leading,spacing:2) { ForEach(all) { LockRow(agent:$0,old:entry.workOld) } }
                    }
                    .frame(maxWidth:.infinity,alignment:.leading)
                case .systemMedium:
                    home(news,spacing:9) { agent in
                        let row = WideRow(agent:agent,old:entry.workOld)
                        if let url = WidgetLink.talk(agent.id) { Link(destination:url) { row } } else { row }
                    }
                default: home(news,spacing:7) { SmallRow(agent:$0,old:entry.workOld) }
                }
            }
            .widgetURL(WidgetLink.talk(first.id))
        } else {
            Hint(name:"Agentes",symbol:"person.2.fill",text:entry.news == nil ? "Abre Bruh para ponerte al día" : "Aún no tienes agentes")
        }
    }
    private func home(_ news:WidgetNews,spacing:CGFloat,@ViewBuilder row:@escaping (WidgetNews.Helper) -> some View) -> some View {
        VStack(alignment:.leading,spacing:8) {
            Title(name:"Agentes",symbol:"person.2.fill")
            fitting(news.agents) { all in VStack(alignment:.leading,spacing:spacing) { ForEach(all) { row($0) } } }
            Spacer(minLength:0)
        }
        .frame(maxWidth:.infinity,maxHeight:.infinity,alignment:.topLeading)
    }
    /// Three, or as many as the size of the letters lets in.
    private func fitting(_ all:[WidgetNews.Helper],@ViewBuilder _ list:([WidgetNews.Helper]) -> some View) -> some View {
        ViewThatFits(in:.vertical) { list(all); list(Array(all.prefix(2))); list(Array(all.prefix(1))) }
    }
}

private extension WidgetNews.Helper {
    /// What the phone stopped hearing of is not said to go on.
    func words(old:Bool) -> LocalizedStringKey {
        switch stage {
        case .asking where old,.working where old: "Sin noticias"
        case .asking: "Te espera"
        case .working: "Trabajando"
        case .done: "Terminó"
        case .failed: "Falló"
        case .quiet: "Última actividad"
        case .new: "Sin estrenar"
        }
    }
    func symbol(old:Bool) -> String {
        switch stage {
        case .asking where old,.working where old: "moon.zzz.fill"
        case .asking: "hand.raised.fill"
        case .working: "ellipsis"
        case .done: "checkmark"
        case .failed: "exclamationmark.circle"
        case .quiet: "clock"
        case .new: "sparkle"
        }
    }
}
/// Its colours, which are how it is told apart on the computer.
private struct Dot:View {
    let agent:WidgetNews.Helper, size:CGFloat
    var body:some View {
        let colors = agent.colors.prefix(3).map { Color(hex:$0) }
        Circle().fill(LinearGradient(colors:colors.isEmpty ? [.secondary] : colors,startPoint:.topLeading,endPoint:.bottomTrailing))
            .frame(width:size,height:size).widgetAccentable().accessibilityHidden(true)
    }
}
private struct SmallRow:View {
    let agent:WidgetNews.Helper, old:Bool
    var body:some View {
        HStack(spacing:8) {
            Dot(agent:agent,size:20)
            VStack(alignment:.leading,spacing:0) {
                Text(agent.name).font(.footnote.weight(.semibold)).lineLimit(1)
                HStack(spacing:4) {
                    Image(systemName:agent.symbol(old:old)).accessibilityHidden(true)
                    // «Última actividad» with its age does not fit, and the clock already says it.
                    if agent.stage == .quiet { Age(date:agent.at) } else { Text(agent.words(old:old)).lineLimit(1) }
                }
                .font(.caption2).foregroundStyle(.secondary)
            }
        }
        .privacySensitive().accessibilityElement(children:.combine)
    }
}
private struct WideRow:View {
    let agent:WidgetNews.Helper, old:Bool
    var body:some View {
        HStack(spacing:9) {
            Dot(agent:agent,size:20)
            Text(agent.name).font(.subheadline.weight(.medium)).lineLimit(1).layoutPriority(1)
            HStack(spacing:4) {
                Image(systemName:agent.symbol(old:old)).accessibilityHidden(true)
                Text(agent.words(old:old)).lineLimit(1)
            }
            .font(.caption).foregroundStyle(.secondary)
            Spacer(minLength:4)
            ViewThatFits(in:.horizontal) {
                if !agent.busy, let added = agent.added, let removed = agent.removed {
                    Text(verbatim:"+\(added)  −\(removed)").lineLimit(1)
                }
                HStack(spacing:8) { if agent.tasks > 0 { Text("\(agent.tasks) tareas").lineLimit(1) }; age }
                age
            }
            .font(.caption.monospacedDigit()).foregroundStyle(.secondary)
        }
        .contentShape(.rect).privacySensitive().accessibilityElement(children:.combine)
    }
    @ViewBuilder private var age:some View { if agent.stage != .new { Age(date:agent.at) } }
}
private struct LockRow:View {
    let agent:WidgetNews.Helper, old:Bool
    var body:some View {
        HStack(spacing:5) {
            Image(systemName:agent.symbol(old:old)).font(.caption2.weight(.semibold)).frame(width:14).accessibilityHidden(true).widgetAccentable()
            Text(agent.name).font(.footnote.weight(.semibold)).lineLimit(1).layoutPriority(1)
            Group { if agent.stage == .quiet { Age(date:agent.at) } else { Text(agent.words(old:old)).lineLimit(1) } }
                .font(.footnote).foregroundStyle(.secondary)
        }
        .privacySensitive().accessibilityElement(children:.combine)
    }
}
