import SwiftUI
import WidgetKit

/// The open pull requests of the project in use on the computer.
struct PullsWidget:Widget {
    var body:some WidgetConfiguration {
        StaticConfiguration(kind:WidgetKinds.pulls,provider:NewsProvider()) { TopicsView(entry:$0,kind:.pulls).widgetGround() }
            .configurationDisplayName("Pull requests").description("Las abiertas en el proyecto que usas en tu ordenador.").bruhSizes()
    }
}
/// Its open issues.
struct IssuesWidget:Widget {
    var body:some WidgetConfiguration {
        StaticConfiguration(kind:WidgetKinds.issues,provider:NewsProvider()) { TopicsView(entry:$0,kind:.issues).widgetGround() }
            .configurationDisplayName("Issues").description("Los abiertos en el proyecto que usas en tu ordenador.").bruhSizes()
    }
}

/// Both are the same list, with other words.
private struct TopicsView:View {
    @Environment(\.widgetFamily) private var family
    let entry:NewsEntry, kind:WidgetLink.Kind
    private var name:LocalizedStringKey { kind == .pulls ? "Pull requests" : "Issues" }
    private var symbol:String { kind == .pulls ? "arrow.triangle.pull" : "smallcircle.filled.circle" }
    var body:some View {
        if let hub = entry.news?.hub {
            let topics = kind == .pulls ? hub.pulls : hub.issues
            Group {
                switch family {
                case .accessoryRectangular: Lock(name:name,symbol:symbol,none:none,hub:hub,topics:topics,old:entry.hubOld)
                case .systemMedium: Wide(name:name,symbol:symbol,none:none,hub:hub,topics:topics,kind:kind,old:entry.hubOld)
                default: Small(name:name,symbol:symbol,none:none,hub:hub,topics:topics,old:entry.hubOld)
                }
            }
            .widgetURL(WidgetLink.github(hub.repo,kind))
        } else {
            Hint(name:name,symbol:symbol,text:entry.news == nil ? "Abre Bruh para ponerte al día" : "Sin datos de GitHub del proyecto en uso")
        }
    }
    private var none:LocalizedStringKey { kind == .pulls ? "Ninguna abierta" : "Ninguno abierto" }
}

/// How many: as many as the computer tells of may be more.
private struct Amount:View {
    let count:Int
    var body:some View {
        Text(verbatim:count >= WidgetNews.most ? "\(count)+" : "\(count)").monospacedDigit()
            .accessibilityLabel(count >= WidgetNews.most ? Text("\(count) o más") : Text(verbatim:"\(count)"))
    }
}
/// Those that wait for the user, by the same sign their rows have.
private struct Yours:View {
    let topics:[WidgetNews.Topic]
    var body:some View {
        let count = topics.filter(\.asked).count
        if count > 0 {
            HStack(spacing:3) { Image(systemName:"person.fill").accessibilityHidden(true); Text("\(count) para ti") }.lineLimit(1)
        }
    }
}
private struct Small:View {
    let name:LocalizedStringKey, symbol:String, none:LocalizedStringKey, hub:WidgetNews.Hub, topics:[WidgetNews.Topic], old:Bool
    var body:some View {
        VStack(alignment:.leading,spacing:2) {
            Title(name:name,symbol:symbol)
            Spacer(minLength:0)
            Amount(count:topics.count).font(.system(.largeTitle,weight:.semibold)).privacySensitive()
            if let first = topics.first { Text(first.title).font(.footnote).lineLimit(2).privacySensitive() }
            else { Text(none).font(.footnote).foregroundStyle(.secondary).lineLimit(1) }
            ViewThatFits(in:.horizontal) {
                HStack(spacing:6) { Yours(topics:topics); Age(date:hub.at,old:old) }
                Age(date:hub.at,old:old)
            }
            .font(.caption2).foregroundStyle(.secondary).padding(.top,2)
        }
        .frame(maxWidth:.infinity,maxHeight:.infinity,alignment:.leading).accessibilityElement(children:.combine)
    }
}
private struct Wide:View {
    let name:LocalizedStringKey, symbol:String, none:LocalizedStringKey, hub:WidgetNews.Hub, topics:[WidgetNews.Topic], kind:WidgetLink.Kind, old:Bool
    var body:some View {
        VStack(alignment:.leading,spacing:8) {
            HStack(spacing:6) {
                Title(name:name,symbol:symbol).layoutPriority(1)
                Amount(count:topics.count).font(.footnote.weight(.semibold)).foregroundStyle(.secondary).privacySensitive()
                Spacer(minLength:6)
                Yours(topics:topics).font(.caption2).foregroundStyle(.secondary).layoutPriority(1)
            }
            if topics.isEmpty { Text(none).font(.subheadline).foregroundStyle(.secondary) }
            else {
                // Large letters leave room for fewer.
                ViewThatFits(in:.vertical) { rows(3); rows(2); rows(1) }
            }
            Spacer(minLength:0)
            HStack(spacing:6) {
                Text(hub.repo).lineLimit(1).truncationMode(.middle).privacySensitive()
                Spacer(minLength:6)
                Age(date:hub.at,old:old).layoutPriority(1)
            }
            .font(.caption2).foregroundStyle(.secondary)
        }
        .frame(maxWidth:.infinity,maxHeight:.infinity,alignment:.topLeading)
    }
    private func rows(_ count:Int) -> some View {
        VStack(alignment:.leading,spacing:7) {
            ForEach(topics.prefix(count)) { topic in
                if let url = WidgetLink.github(hub.repo,kind,number:topic.number) { Link(destination:url) { row(topic) } } else { row(topic) }
            }
        }
    }
    private func row(_ topic:WidgetNews.Topic) -> some View {
        HStack(spacing:7) {
            Text(verbatim:"#\(topic.number)").font(.caption.monospacedDigit()).foregroundStyle(.secondary).layoutPriority(1)
            Text(topic.title).font(.subheadline).lineLimit(1)
            Spacer(minLength:0)
            if topic.asked { Image(systemName:"person.fill").font(.caption2).foregroundStyle(.secondary).accessibilityLabel("Para ti") }
        }
        .contentShape(.rect).privacySensitive().accessibilityElement(children:.combine)
    }
}
private struct Lock:View {
    let name:LocalizedStringKey, symbol:String, none:LocalizedStringKey, hub:WidgetNews.Hub, topics:[WidgetNews.Topic], old:Bool
    var body:some View {
        VStack(alignment:.leading,spacing:1) {
            HStack(spacing:5) {
                Title(name:name,symbol:symbol)
                Amount(count:topics.count).font(.footnote.weight(.semibold)).privacySensitive()
            }
            if let first = topics.first { Text(first.title).font(.footnote).lineLimit(1).privacySensitive() }
            else { Text(none).font(.footnote).lineLimit(1) }
            ViewThatFits(in:.horizontal) {
                HStack(spacing:6) { Yours(topics:topics); Age(date:hub.at,old:old) }
                Age(date:hub.at,old:old)
            }
            .font(.caption).foregroundStyle(.secondary)
        }
        .frame(maxWidth:.infinity,alignment:.leading).accessibilityElement(children:.combine)
    }
}
