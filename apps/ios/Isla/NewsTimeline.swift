import SwiftUI
import WidgetKit

/// What a widget draws at a moment: what the app left, and whether it is already old.
nonisolated struct NewsEntry:TimelineEntry {
    let date:Date, news:WidgetNews?
    var hubOld:Bool { news?.hubEnds.map { $0 <= date } ?? false }
    var workOld:Bool { news?.workEnds.map { $0 <= date } ?? false }
}
/// It reads what the app left and asks nobody. Another drawing is only needed when something in it gets old: the ages move by themselves.
nonisolated struct NewsProvider:TimelineProvider {
    func placeholder(in context:Context) -> NewsEntry { NewsEntry(date:.now,news:nil) }
    func getSnapshot(in context:Context,completion:@escaping (NewsEntry) -> Void) { completion(NewsEntry(date:.now,news:.read())) }
    func getTimeline(in context:Context,completion:@escaping (Timeline<NewsEntry>) -> Void) {
        let now = Date.now, news = WidgetNews.read()
        let turns = [news?.hubEnds,news?.workEnds].compactMap { $0 }.filter { $0 > now }.sorted()
        // With nothing to read it looks again later: a phone that has just started keeps it closed until it is unlocked.
        completion(Timeline(entries:([now]+turns).map { NewsEntry(date:$0,news:news) },policy:news == nil ? .after(now.addingTimeInterval(1800)) : .never))
    }
}

/// How long ago, which the system keeps up to date.
struct Age:View {
    let date:Date
    var old = false
    var body:some View {
        HStack(spacing:3) {
            if old { Image(systemName:"moon.zzz.fill").accessibilityLabel("Sin noticias") }
            Text(.currentDate,format:.reference(to:date,allowedFields:[.day,.hour,.minute],maxFieldCount:1,thresholdField:.year)).lineLimit(1)
        }
    }
}
/// The sign and the name of the widget.
struct Title:View {
    let name:LocalizedStringKey, symbol:String
    var body:some View {
        HStack(spacing:5) {
            Image(systemName:symbol).accessibilityHidden(true).widgetAccentable()
            Text(name).lineLimit(1).minimumScaleFactor(0.8)
        }
        .font(.footnote.weight(.semibold)).accessibilityElement(children:.combine).accessibilityAddTraits(.isHeader)
    }
}
/// A widget with no list: why, in one sentence.
struct Hint:View {
    @Environment(\.widgetFamily) private var family
    let name:LocalizedStringKey, symbol:String, text:LocalizedStringKey
    var body:some View {
        VStack(alignment:.leading,spacing:family == .accessoryRectangular ? 2 : 6) {
            Title(name:name,symbol:symbol)
            if family != .accessoryRectangular { Spacer(minLength:0) }
            Text(text).font(family == .accessoryRectangular ? .footnote : .subheadline).foregroundStyle(.secondary).lineLimit(family == .accessoryRectangular ? 2 : 4).minimumScaleFactor(0.8)
        }
        .frame(maxWidth:.infinity,maxHeight:.infinity,alignment:family == .accessoryRectangular ? .leading : .topLeading)
    }
}
extension View {
    /// What all three share: the ground, and letters that grow only as far as a widget can hold.
    func widgetGround() -> some View { dynamicTypeSize(...DynamicTypeSize.accessibility1).containerBackground(.background,for:.widget) }
}
extension WidgetConfiguration {
    func bruhSizes() -> some WidgetConfiguration { supportedFamilies([.systemSmall,.systemMedium,.accessoryRectangular]) }
}
