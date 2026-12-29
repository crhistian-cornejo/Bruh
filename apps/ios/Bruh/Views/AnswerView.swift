import QuickLook
import SwiftUI

extension EnvironmentValues {
    /// The conversation and the message an answer belongs to.
    @Entry var talkID = ""
    @Entry var itemID = ""
    /// Non-image attachments of the current answer, so citations to them can open right on the phone.
    @Entry var itemFiles = [Attachment]()
    /// What the user said right after it, if anything: an `ask` block reads there what it was answered.
    @Entry var followed:String?
    /// Sends these words to the conversation, leaving what is half written in the field as it is.
    @Entry var say:Say?
}
/// The same for one conversation however many times its screen is drawn, so that no answer is drawn again for it.
struct Say:Equatable {
    let talk:String, send:(String) async -> Bool
    static func == (a:Say,b:Say) -> Bool { a.talk == b.talk }
}

/// Each text is read once, not on every draw: the screen asks again often, the answer does not change.
private final class Read {
    private static let kept:NSCache<NSString,Read> = { let cache = NSCache<NSString,Read>(); cache.countLimit = 160; return cache }()
    let pieces:[Piece]
    private init(_ pieces:[Piece]) { self.pieces = pieces }
    static func pieces(_ text:String,writing:Bool) -> [Piece] {
        // The draft changes many times a second and each version is seen once: keeping them would push out the messages.
        if writing { return Answer.read(text,writing:true).map(styled) }
        if let found = kept.object(forKey:text as NSString) { return found.pieces }
        let made = Read(Answer.read(text).map(styled))
        kept.setObject(made,forKey:text as NSString)
        return made.pieces
    }
    /// Citations are drawn as small chips, and links keep the ink of the text, underlined.
    private static func ink(_ text:AttributedString) -> AttributedString {
        var made = text
        for run in text.runs {
            if let link = run.link {
                if link.scheme == "file" {
                    made[run.range].backgroundColor = .primary.opacity(0.09)
                    made[run.range].font = .footnote.weight(.semibold).monospacedDigit()
                } else { made[run.range].underlineStyle = .single }
            }
            if run.inlinePresentationIntent?.contains(.code) == true { made[run.range].backgroundColor = .primary.opacity(0.07) }
        }
        return made
    }
    private static func styled(_ piece:Piece) -> Piece {
        switch piece {
        case .words(let text): .words(ink(text))
        case .heading(let level,let text): .heading(level,ink(text))
        case .list(let entries): .list(entries.map { var entry = $0; entry.text = ink(entry.text); return entry })
        case .quote(let inner): .quote(inner.map(styled))
        case .table(let table): .table(.init(header:table.header.map(ink),align:table.align,rows:table.rows.map { $0.map(ink) },longest:table.longest))
        default: piece
        }
    }
}

/// An answer as it should be seen: Markdown and the blocks the model asks for.
struct Prose:View {
    let text:String
    /// The live draft: a block still open is a place that waits.
    var writing = false
    @Environment(Store.self) private var store
    @Environment(\.talkID) private var talk
    @Environment(\.itemID) private var item
    @Environment(\.itemFiles) private var files
    @State private var source:Citation?
    @State private var preview:URL?
    @State private var video:MessageFiles.LocalVideo?
    var body:some View {
        Pieces(pieces:Read.pieces(text,writing:writing),writing:writing)
            .environment(\.openURL,OpenURLAction { url in
                if let found = Citation(url) {
                    if let match = files.first(where:{ $0.name.compare(found.file,options:.caseInsensitive) == .orderedSame }) {
                        Task { await open(match) }
                    } else {
                        source = found
                    }
                    return .handled
                }
                return url.scheme?.lowercased() == "https" ? .systemAction : .discarded
            })
            .quickLookPreview($preview)
            .onChange(of:preview) { old,new in
                if old != nil, new == nil, let ext = old?.pathExtension.lowercased(), ["mp3","m4a","wav","aac","flac","aif","aiff","caf","ogg","opus","wma"].contains(ext) {
                    MediaSession.end()
                }
            }
            .fullScreenCover(item:$video) { one in VideoViewer(url:one.url,name:one.name) }
            .alert(source?.file ?? "",isPresented:Binding { source != nil } set: { if !$0 { source = nil } },presenting:source) { _ in Button("Entendido",role:.cancel) {} } message: { source in
                Text([source.place,source.find.map { "«\($0)»" } ?? "",String(localized:"El documento está en tu ordenador: ábrelo allí.")].filter { !$0.isEmpty }.joined(separator:"\n"))
            }
    }
    private func open(_ file:Attachment) async {
        guard let data = await store.attachment(talk:talk,item:item,index:file.index),
              let url = MediaStore.write(data,talk:talk,item:item,index:file.index,name:file.name) else { return }
        if file.isVideo { video = MessageFiles.LocalVideo(id:"\(item)/\(file.index)",url:url,name:file.name) }
        else {
            if file.isAudio { MediaSession.begin(movie:false) }
            preview = url
        }
    }
}

private struct Pieces:View {
    let pieces:[Piece]
    var writing = false
    var body:some View {
        VStack(alignment:.leading,spacing:12) {
            // By position: while it is being written only the last piece changes and new ones go at the end.
            ForEach(Array(pieces.enumerated()),id:\.offset) { place,piece in
                // Only the words at the very end are new.
                if writing, place == pieces.count-1, case .words(let text) = piece { Arriving(text:text).lineSpacing(3) } else { view(piece) }
            }
        }
        .frame(maxWidth:.infinity,alignment:.leading)
    }
    @ViewBuilder private func view(_ piece:Piece) -> some View {
        switch piece {
        case .words(let text): Text(text).lineSpacing(3)
        case .heading(let level,let text):
            Text(text).font(level == 1 ? .title2.bold() : level == 2 ? .title3.bold() : .headline).padding(.top,level < 3 ? 6 : 2).textSelection(.enabled).accessibilityAddTraits(.isHeader)
        case .list(let entries):
            VStack(alignment:.leading,spacing:7) {
                ForEach(Array(entries.enumerated()),id:\.offset) { _,entry in
                    HStack(alignment:.firstTextBaseline,spacing:8) {
                        Group {
                            if let done = entry.done { Image(systemName:done ? "checkmark.square.fill" : "square").accessibilityLabel(done ? String(localized:"Hecho") : String(localized:"Pendiente")) }
                            else { Text(entry.marker).monospacedDigit() }
                        }
                        .foregroundStyle(.secondary).frame(minWidth:18,alignment:.trailing)
                        Text(entry.text).lineSpacing(2).textSelection(.enabled)
                    }
                    .padding(.leading,CGFloat(entry.depth)*20).accessibilityElement(children:.combine)
                }
            }
        case .quote(let inner):
            AnyView(Pieces(pieces:inner)).foregroundStyle(.secondary).padding(.leading,14)
                .overlay(alignment:.leading) { Capsule().fill(.primary.opacity(0.2)).frame(width:3) }
        case .code(let language,let text): CodeBlock(language:language,text:text)
        case .table(let table): TableBlock(table:table)
        case .picture(let url,let alt): WebPicture(url:url,alt:alt)
        case .rule: Rectangle().fill(Color.line).frame(height:1).padding(.vertical,6)
        case .chart(let spec): ChartBlock(spec:spec)
        case .places(let places): PlacesBlock(places:places)
        case .cards(let cards): CardsBlock(cards:cards)
        case .timeline(let timeline): TimelineBlock(timeline:timeline)
        case .weather(let weather): WeatherBlock(weather:weather)
        case .ask(let form): AskBlock(form:form)
        case .diagram(let text): DiagramBlock(text:text)
        case .pending(let name): PendingBlock(name:name)
        case .broken(_,let why,let code):
            VStack(alignment:.leading,spacing:8) {
                Label(why,systemImage:"exclamationmark.triangle").font(.footnote.weight(.medium)).fixedSize(horizontal:false,vertical:true)
                CodeBlock(language:"",text:code)
            }
        }
    }
}

/// Code with its language and a way to take it away. Long lines move sideways, never cut.
struct CodeBlock:View {
    let language:String, text:String
    @State private var copied = false
    var body:some View {
        VStack(alignment:.leading,spacing:0) {
            HStack {
                Text(language.isEmpty ? String(localized:"código") : language).font(.caption.weight(.medium).monospaced()).foregroundStyle(.secondary)
                Spacer()
                Button {
                    UIPasteboard.general.string = text
                    copied = true
                    Task { try? await Task.sleep(for:.seconds(1.6)); copied = false }
                } label: {
                    Label(copied ? String(localized:"Copiado") : String(localized:"Copiar"),systemImage:copied ? "checkmark" : "doc.on.doc").font(.caption.weight(.medium)).contentTransition(.symbolEffect(.replace))
                        .frame(minHeight:36).contentShape(.rect)
                }
                .buttonStyle(.plain).foregroundStyle(.secondary).sensoryFeedback(.success,trigger:copied) { !$0 && $1 }
            }
            .padding(.horizontal,12)
            Divider()
            Mono(text:text,language:language,framed:false)
        }
        .background(.primary.opacity(0.05),in:.rect(cornerRadius:16,style:.continuous))
    }
}

/// Exact text: a command or code.
struct Mono:View {
    let text:String
    /// With one, its words take the colours of the computer.
    var language = ""
    var framed = true
    var body:some View {
        ScrollView(.horizontal,showsIndicators:false) { Text(Painted.text(text,language:language)).font(.footnote.monospaced()).textSelection(.enabled).padding(12) }
            .frame(maxWidth:.infinity,alignment:.leading).background(.primary.opacity(framed ? 0.06 : 0),in:.rect(cornerRadius:14,style:.continuous))
    }
}

/// A table that moves sideways when it does not fit, each column as wide as what it holds. Touching a head puts it in order.
struct TableBlock:View {
    let table:Piece.Table
    /// What it takes to look through every cell: once for each draw, and passed on.
    private struct Plan { let marks:[Bool], widths:[CGFloat] }
    /// The column it is in order of; without one, as it was written.
    @State private var order:(column:Int,down:Bool)?
    @ScaledMetric(relativeTo:.subheadline) private var letter = 15.0
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var places:[Int] { order.map { table.order(by:$0.column,down:$0.down) } ?? Array(table.rows.indices) }
    private var plan:Plan {
        let marks = table.marks
        return Plan(marks:marks,widths:table.header.indices.map { column in
            // Measured, not guessed from the count: a figure must never break in two. The header may, between its words.
            let cells = table.rows.map { wideness(String($0[column].characters),letter) }.max() ?? 0
            let header = table.header[column].characters.split(separator:" ").map { wideness(String($0),letter,.semibold) }.max() ?? 0
            return min(max(cells,header,letter*2)+3,letter*14)+(marks[column] ? 56 : 0)
        })
    }
    var body:some View {
        let places = places, plan = plan
        ScrollView(.horizontal,showsIndicators:false) {
            VStack(alignment:.leading,spacing:0) {
                head(plan).background(.primary.opacity(0.06))
                // Each row is who it is: in another order it moves to its new place.
                ForEach(places,id:\.self) { row in
                    VStack(spacing:0) { Divider(); cells(table.rows[row],plan) }
                }
            }
            .fixedSize(horizontal:true,vertical:false)
            .background(.primary.opacity(0.03))
            .clipShape(.rect(cornerRadius:14,style:.continuous))
            .overlay(RoundedRectangle(cornerRadius:14,style:.continuous).strokeBorder(.primary.opacity(0.1)))
        }
        .scrollBounceBehavior(.basedOnSize,axes:.horizontal)
        .contextMenu { Button("Copiar la tabla",systemImage:"doc.on.doc") { UIPasteboard.general.string = table.tabbed(places); Haptics.play(.select) } }
    }
    private func side(_ column:Int,_ plan:Plan) -> Alignment { plan.marks[column] ? .leading : table.align[column] == .trailing ? .trailing : table.align[column] == .center ? .center : .leading }
    private func text(_ cell:AttributedString,_ side:Alignment,bold:Bool) -> some View {
        Text(cell).font(.subheadline.weight(bold ? .semibold : .regular).monospacedDigit())
            .multilineTextAlignment(side == .trailing ? .trailing : side == .center ? .center : .leading).fixedSize(horizontal:false,vertical:true)
    }
    private func head(_ plan:Plan) -> some View {
        HStack(alignment:.top,spacing:0) {
            ForEach(table.header.indices,id:\.self) { column in
                let on = order?.column == column, side = side(column,plan), wide = plan.widths[column]
                if table.sortable {
                    Button { withAnimation(reduced ? nil : .snappy(duration:0.3)) { turn(column) }; Haptics.play(.select) } label: {
                        text(table.header[column],side,bold:true).frame(width:wide,alignment:side)
                        .overlay(alignment:side == .trailing ? .topLeading : .topTrailing) {
                            if on { Image(systemName:"chevron.up").font(.system(size:9,weight:.bold)).foregroundStyle(Color.ink2).rotationEffect(.degrees(order?.down == true ? 180 : 0)).offset(x:side == .trailing ? -9 : 9,y:5) }
                        }
                        .padding(.horizontal,10).padding(.vertical,9).contentShape(.rect)
                    }
                    .buttonStyle(.plain).accessibilityValue(on ? order?.down == true ? String(localized:"de mayor a menor") : String(localized:"de menor a mayor") : "").accessibilityHint("Ordena la tabla")
                } else { text(table.header[column],side,bold:true).textSelection(.enabled).frame(width:wide,alignment:side).padding(.horizontal,10).padding(.vertical,9) }
            }
        }
    }
    /// First up, then down, then as it was.
    private func turn(_ column:Int) { order = order?.column != column ? (column,false) : order?.down == false ? (column,true) : nil }
    private func cells(_ row:[AttributedString],_ plan:Plan) -> some View {
        HStack(alignment:.top,spacing:0) {
            ForEach(row.indices,id:\.self) { column in
                let side = side(column,plan)
                Group {
                    if plan.marks[column], let score = Tabled.score(String(row[column].characters)) {
                        HStack(spacing:8) { Meter(part:score.value/score.most); text(row[column],side,bold:false) }
                    } else { text(row[column],side,bold:false).textSelection(.enabled) }
                }
                .frame(width:plan.widths[column],alignment:side).padding(.horizontal,10).padding(.vertical,9)
            }
        }
        .accessibilityElement(children:.combine)
    }
}
/// How much of the maximum, in ten steps: red under two fifths, orange until seven tenths and green from there.
private struct Meter:View {
    let part:Double
    var body:some View {
        let color = part < 0.4 ? Color(day:0xFF3B30,night:0xFF453A) : part < 0.7 ? Color(day:0xFF9500,night:0xFF9F0A) : Color(day:0x28CD41,night:0x30D158)
        HStack(spacing:2) { ForEach(0..<10,id:\.self) { step in Capsule().fill(Double(step) < (part*10).rounded() ? color : Color.ink.opacity(0.12)).frame(width:3,height:11) } }.accessibilityHidden(true)
    }
}

/// The place of a block that is still being written, with a light that crosses it.
struct PendingBlock:View {
    let name:String
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var title:String {
        switch name {
        case "chart": String(localized:"Preparando la gráfica…")
        case "places": String(localized:"Buscando los sitios…")
        case "cards": String(localized:"Preparando las fichas…")
        case "timeline": String(localized:"Armando el itinerario…")
        case "weather": String(localized:"Mirando el tiempo…")
        case "mermaid": String(localized:"Dibujando el diagrama…")
        default: String(localized:"Preparando las preguntas…")
        }
    }
    var body:some View {
        RoundedRectangle(cornerRadius:22,style:.continuous).fill(.primary.opacity(0.05)).frame(height:name == "places" ? 220 : 150)
            .overlay {
                if !reduced {
                    TimelineView(.animation(minimumInterval:1/30)) { time in
                        let at = time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy:1.6)/1.6*2-0.5
                        LinearGradient(colors:[.clear,.primary.opacity(0.06),.clear],startPoint:.init(x:at-0.4,y:0.3),endPoint:.init(x:at+0.4,y:0.7))
                    }
                }
            }
            .clipShape(.rect(cornerRadius:22,style:.continuous))
            .overlay { Text(title).font(.subheadline.weight(.medium)).foregroundStyle(.secondary) }
    }
}
