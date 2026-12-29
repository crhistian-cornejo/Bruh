import SwiftUI
import UIKit

/// A chart of an answer. Holding or touching it reads each value, touching a name leaves that series alone, and its menu shows the
/// figures as a table, copies them or shares it as an image.
struct ChartBlock:View {
    let spec:ChartSpec
    /// The one series left alone.
    @State private var only:Int?
    @State private var listed = false
    @State private var copied = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorScheme) private var scheme
    private var seen:ChartSpec { spec.only(only) }
    private var figure:Bool { spec.kind == .stat || spec.kind == .stats }
    var body:some View {
        VStack(alignment:.leading,spacing:12) {
            // A single figure has its own head.
            if spec.kind != .stat { HStack(alignment:.top,spacing:8) { ChartHead(spec:spec); Spacer(minLength:0); options.padding(.top,-6).padding(.trailing,-8) } }
            if legend && !listed { names }
            if listed { ChartTable(spec:spec).transition(.opacity) } else { drawing.transition(.opacity) }
        }
        .overlay(alignment:.topTrailing) { if spec.kind == .stat { options.padding(.top,-6).padding(.trailing,-8) } }
        .card()
        .accessibilityElement(children:.contain).accessibilityLabel(spec.summary)
        .sensoryFeedback(.selection,trigger:only)
        #if DEBUG
        .onAppear { if Demo.open("data"), !figure { listed = true }; if Demo.open("series"), legend { only = 1 } }
        #endif
    }
    private var legend:Bool { spec.series.count > 1 && spec.axed }
    @ViewBuilder private var drawing:some View {
        switch spec.kind {
        case .line, .area, .bar, .scatter: ChartPlot(spec:seen).id(only).transition(.opacity)
        case .pie, .donut: ChartPie(spec:spec)
        case .sparkline: ChartSparks(spec:spec)
        case .stat: ChartFigure(spec:spec)
        case .stats: ChartFigures(spec:spec)
        }
    }
    private var names:some View {
        FlowLayout(spacing:4) {
            ForEach(spec.series.indices,id:\.self) { i in
                let off = only != nil && only != i
                Button { withAnimation(reduced ? nil : .easeOut(duration:0.22)) { only = only == i ? nil : i } } label: {
                    ChartName(spec:spec,i:i).opacity(off ? 0.38 : 1)
                        .padding(.horizontal,9).frame(minHeight:32).background(Color.ink.opacity(only == i ? 0.08 : 0),in:.capsule).contentShape(.capsule)
                }
                .buttonStyle(.plain).accessibilityAddTraits(only == i ? .isSelected : []).accessibilityHint(only == i ? String(localized:"Muestra todas las series") : String(localized:"Deja sola esta serie"))
            }
        }
        // The names stand under the title, whatever the room of their touch.
        .padding(.leading,-9).padding(.vertical,-6)
    }
    private var options:some View {
        Menu {
            if !figure {
                Button(listed ? String(localized:"Ver la gráfica") : String(localized:"Ver los datos"),systemImage:listed ? "chart.xyaxis.line" : "tablecells") { withAnimation(reduced ? nil : .easeOut(duration:0.22)) { listed.toggle() } }
            }
            Button("Copiar los datos",systemImage:"doc.on.doc") {
                UIPasteboard.general.string = spec.rows.map { $0.joined(separator:"\t") }.joined(separator:"\n")
                told()
            }
            if spec.axed || spec.kind == .pie || spec.kind == .donut {
                Button("Copiar como imagen",systemImage:"photo.on.rectangle") { if let image = Picturing.image(poster,scheme) { UIPasteboard.general.image = image; told() } }
                ShareLink(item:Picturing(name:spec.title ?? String(localized:"Gráfica"),scheme:scheme) { poster },preview:SharePreview(spec.title ?? String(localized:"Gráfica"))) { Label("Compartir como imagen",systemImage:"square.and.arrow.up") }
            }
        } label: { BlockMenuMark(copied:copied) }
            .buttonStyle(.plain).accessibilityLabel(copied ? String(localized:"Copiado") : String(localized:"Opciones de la gráfica"))
    }
    private var poster:some View {
        let spec = seen
        return VStack(alignment:.leading,spacing:12) {
            ChartHead(spec:spec)
            if legend { FlowLayout(spacing:14) { ForEach(spec.series.indices.filter { only == nil || only == $0 },id:\.self) { ChartName(spec:spec,i:$0) } } }
            if spec.axed { ChartPlot(spec:spec,still:true) } else { ChartPie(spec:spec,still:true) }
        }
    }
    private func told() {
        Haptics.play(.select); Sounds.shared.play(.copy)
        withAnimation(.snap) { copied = true }
        Task { try? await Task.sleep(for:.seconds(1.6)); withAnimation(.snap) { copied = false } }
    }
}

/// The three dots of a block that can do something else.
struct BlockMenuMark:View {
    var copied = false
    var body:some View {
        Image(systemName:copied ? "checkmark" : "ellipsis").font(.subheadline.weight(.semibold)).foregroundStyle(Color.ink2).contentTransition(.symbolEffect(.replace))
            .frame(width:40,height:32).contentShape(.rect)
    }
}

/// A drawing as a picture, made only when it is asked for.
struct Picturing:Transferable, Sendable {
    let name:String, make:@MainActor @Sendable () -> UIImage?
    init(name:String,scheme:ColorScheme,wide:CGFloat? = 480,content:@escaping @MainActor () -> some View) {
        self.name = name.replacing(/[\/\\:]/,with:"-")
        make = { Self.image(content(),scheme,wide:wide) }
    }
    static var transferRepresentation:some TransferRepresentation {
        DataRepresentation(exportedContentType:.png) { shot in
            guard let data = await shot.make()?.pngData() else { throw CocoaError(.fileWriteUnknown) }
            return data
        }
        .suggestedFileName { $0.name+".png" }
    }
    /// As it is seen now, by day or by night, on a page of its own. A drawing with its own width keeps it.
    @MainActor static func image(_ content:some View,_ scheme:ColorScheme,wide:CGFloat? = 480) -> UIImage? {
        let shot = ImageRenderer(content:content.frame(width:wide,alignment:.leading).padding(24).background(Color.surface).environment(\.colorScheme,scheme).dynamicTypeSize(.large))
        shot.scale = 3; shot.isOpaque = true
        return shot.uiImage
    }
}

private struct ChartHead:View {
    let spec:ChartSpec
    var body:some View {
        VStack(alignment:.leading,spacing:3) {
            if let title = spec.title { Text(title).font(.subheadline.weight(.semibold)) }
            if let subtitle = spec.subtitle { Text(subtitle).font(.caption).foregroundStyle(Color.ink2) }
        }
        .fixedSize(horizontal:false,vertical:true)
    }
}
private struct ChartName:View {
    let spec:ChartSpec, i:Int
    var body:some View {
        HStack(spacing:6) {
            ChartMark(shape:spec.kind == .scatter ? i : 0,color:ChartInk.color(i,spec.series[i].color))
            Text(spec.series[i].name).font(.caption).foregroundStyle(Color.ink2).lineLimit(1)
        }
    }
}
private struct ChartMark:View {
    let shape:Int, color:Color
    var body:some View { Canvas { context,size in context.fill(ChartPlan.shape(shape,CGPoint(x:size.width/2,y:size.height/2),4),with:.color(color)) }.frame(width:11,height:11).accessibilityHidden(true) }
}

// MARK: On axes

/// Lines, areas, bars and loose points. The finger resting on it reads the nearest one; a touch leaves it read.
private struct ChartPlot:View {
    let spec:ChartSpec
    /// For a picture: whole from the start.
    var still = false
    @State private var shown = false
    @State private var hot:Int?
    @State private var wide:CGFloat = 0
    @ScaledMetric(relativeTo:.caption2) private var letter = 11.0
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var size:CGFloat { min(letter,16) }
    var body:some View {
        let tall = ChartPlan.height(spec,size)
        Drawn(spec:spec,letter:size,hot:hot,shown:still || shown ? 1 : 0)
            .frame(height:tall)
            .overlay(alignment:corner(tall)) { if let hot, wide > 0 { ChartReading(plan:plan(tall),hot:hot).frame(maxWidth:wide*0.62,alignment:corner(tall)).allowsHitTesting(false).transition(.opacity) } }
            .contentShape(.rect)
            .gesture(Reading { at,ended in hot = ended ? nil : at.flatMap { plan(tall).nearest($0) } })
            .onTapGesture { at in
                let found = plan(tall).nearest(at)
                withAnimation(.easeOut(duration:0.15)) { hot = found == hot ? nil : found }
            }
            .onGeometryChange(for:CGFloat.self) { $0.size.width } action: { wide = $0; hot = nil }
            .onScrollVisibilityChange(threshold:0.2) { if $0 { enter() } }
            // Where nothing scrolls nobody says that it is seen.
            .task { try? await Task.sleep(for:.seconds(0.7)); enter() }
            .sensoryFeedback(.selection,trigger:hot) { $1 != nil }
            .accessibilityHidden(true)
            #if DEBUG
            .task { if Demo.open("reading") { try? await Task.sleep(for:.seconds(2)); hot = 2 } }
            #endif
    }
    private func enter() {
        guard !shown else { return }
        withAnimation(reduced ? nil : spec.kind == .bar || spec.kind == .scatter ? .smooth(duration:0.7) : .easeInOut(duration:0.9)) { shown = true }
    }
    private func plan(_ tall:CGFloat) -> ChartPlan { ChartPlan(spec,CGSize(width:wide,height:tall),letter:size) }
    private func corner(_ tall:CGFloat) -> Alignment { hot.map { plan(tall).corner($0) } ?? .topTrailing }

    private struct Drawn:View, Animatable {
        let spec:ChartSpec, letter:CGFloat, hot:Int?
        var shown:Double
        nonisolated var animatableData:Double { get { shown } set { shown = newValue } }
        var body:some View { Canvas { context,size in ChartPlan(spec,size,letter:letter).paint(context,shown:min(1,max(0,shown)),hot:hot) } }
    }
}
/// What is under the finger, on a small card away from it.
private struct ChartReading:View {
    let plan:ChartPlan, hot:Int
    var body:some View {
        let said = plan.reading(hot)
        VStack(alignment:.leading,spacing:4) {
            if !said.head.isEmpty { Text(said.head).font(.caption2.weight(.semibold)).foregroundStyle(Color.ink2).lineLimit(1) }
            ForEach(Array(said.rows.enumerated()),id:\.offset) { _,row in
                HStack(spacing:6) {
                    if let mark = row.mark { ChartMark(shape:mark.0,color:mark.1) } else if said.rows.contains(where:{ $0.mark != nil }) { Color.clear.frame(width:11,height:1) }
                    if !row.name.isEmpty { Text(row.name).foregroundStyle(Color.ink2).lineLimit(1) }
                    Text(row.value).fontWeight(.semibold).monospacedDigit().lineLimit(1).layoutPriority(1)
                }
                .font(.caption2)
            }
        }
        .padding(.horizontal,10).padding(.vertical,8).background(Color.surface,in:.rect(cornerRadius:11,style:.continuous))
        .overlay(RoundedRectangle(cornerRadius:11,style:.continuous).strokeBorder(Color.ink.opacity(0.1),lineWidth:0.7)).lifted()
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
}
/// The finger that rests and moves over a drawing. A UIKit press, so that it never fights the scroll or the swipe that quotes.
private struct Reading:UIGestureRecognizerRepresentable {
    let moved:(CGPoint?,Bool) -> Void
    func makeUIGestureRecognizer(context:Context) -> UILongPressGestureRecognizer {
        let press = UILongPressGestureRecognizer()
        press.minimumPressDuration = 0.18
        return press
    }
    func handleUIGestureRecognizerAction(_ press:UILongPressGestureRecognizer,context:Context) {
        switch press.state {
        case .began, .changed: moved(context.converter.localLocation,false)
        default: moved(nil,true)
        }
    }
}

// MARK: Parts of a whole

private struct ChartPie:View {
    let spec:ChartSpec
    var still = false
    @State private var hot:Int?
    @State private var open = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var total:Double { max(spec.total,1e-12) }
    var body:some View {
        VStack(spacing:14) {
            Canvas { context,size in paint(context,size) }
                .frame(width:190,height:190).contentShape(.circle)
                .overlay {
                    if spec.kind == .donut {
                        VStack(spacing:1) {
                            Text(spec.format(hot.map { spec.slices[$0].value } ?? spec.total)).font(.title3.weight(.semibold)).monospacedDigit()
                            Text(hot.map { spec.slices[$0].label } ?? String(localized:"Total")).font(.caption).foregroundStyle(Color.ink2)
                        }
                        .frame(width:100).lineLimit(1).minimumScaleFactor(0.6).allowsHitTesting(false)
                    }
                }
                .onTapGesture { at in choose(slice(CGPoint(x:at.x-95,y:at.y-95))) }
                .frame(maxWidth:.infinity).accessibilityHidden(true)
            VStack(spacing:0) {
                ForEach(spec.slices.indices,id:\.self) { i in
                    Button { choose(i) } label: { row(spec.slices[i].label,spec.slices[i].value,ChartInk.slice(spec,i),fold:spec.rest(i)).fontWeight(hot == i ? .semibold : .regular).contentShape(.rect) }
                        .buttonStyle(.plain).accessibilityAddTraits(hot == i ? .isSelected : [])
                    // The small ones, for who wants to see them.
                    if spec.rest(i) && (open || still) { ForEach(Array(spec.folded.enumerated()),id:\.offset) { _,s in row(s.label,s.value,nil).transition(.opacity) } }
                }
            }
        }
        .sensoryFeedback(.selection,trigger:hot)
    }
    private func choose(_ i:Int?) {
        withAnimation(reduced ? nil : .easeOut(duration:0.2)) {
            hot = hot == i ? nil : i
            if let i, spec.rest(i) { open.toggle() }
        }
    }
    private func row(_ label:String,_ value:Double,_ color:Color?,fold:Bool = false) -> some View {
        HStack(alignment:.firstTextBaseline,spacing:8) {
            Circle().fill(color ?? .clear).frame(width:9,height:9)
            Text(label).font(color == nil ? .footnote : .subheadline).foregroundStyle(color == nil ? Color.ink2 : .ink).multilineTextAlignment(.leading)
            if fold && !still { Image(systemName:"chevron.down").font(.caption2.weight(.semibold)).foregroundStyle(Color.ink2).rotationEffect(.degrees(open ? 180 : 0)).accessibilityHidden(true) }
            Spacer(minLength:8)
            Text(spec.format(value)).font(color == nil ? .footnote : .subheadline).monospacedDigit().foregroundStyle(color == nil ? Color.ink2 : .ink)
            // Parts that already are percentages are not said twice.
            if !(spec.unit == "%" && abs(total-100) < 1.5) { Text(Figures.number(value/total*100,1)+" %").font(.caption).monospacedDigit().foregroundStyle(Color.ink2).frame(minWidth:46,alignment:.trailing) }
        }
        .padding(.vertical,6).accessibilityElement(children:.combine)
    }
    /// The slice under a point measured from the middle, or none in the hole and outside.
    private func slice(_ at:CGPoint) -> Int? {
        let far = hypot(at.x,at.y)
        guard far <= 97, far >= (spec.kind == .donut ? 50 : 0) else { return nil }
        var turn = atan2(at.y,at.x)/(2 * .pi)+0.25, sum = 0.0
        if turn < 0 { turn += 1 }
        return spec.slices.indices.first { sum += spec.slices[$0].value; return turn*total <= sum }
    }
    private func paint(_ context:GraphicsContext,_ size:CGSize) {
        let middle = CGPoint(x:size.width/2,y:size.height/2), out = size.width/2, hole = spec.kind == .donut ? out*0.64 : 0, some = spec.slices.count { $0.value > 0 }
        var from = -90.0
        for (i,slice) in spec.slices.enumerated() where slice.value > 0 {
            let to = from+slice.value/total*360
            var path = Path()
            if some == 1 {
                path.addEllipse(in:CGRect(x:middle.x-out,y:middle.y-out,width:out*2,height:out*2))
                if hole > 0 { path.addEllipse(in:CGRect(x:middle.x-hole,y:middle.y-hole,width:hole*2,height:hole*2)) }
            } else {
                path.addArc(center:middle,radius:out,startAngle:.degrees(from),endAngle:.degrees(to),clockwise:false)
                if hole > 0 { path.addArc(center:middle,radius:hole,startAngle:.degrees(to),endAngle:.degrees(from),clockwise:true) } else { path.addLine(to:middle) }
                path.closeSubpath()
            }
            context.fill(path,with:.color(ChartInk.slice(spec,i).opacity(hot == nil || hot == i ? 1 : 0.3)),style:FillStyle(eoFill:true))
            // The air between two is of the card, so that they are told apart without their colour.
            if some > 1 { for angle in [from,to] { let turn = angle * .pi/180; context.rule(CGPoint(x:middle.x+cos(turn)*(hole-1),y:middle.y+sin(turn)*(hole-1)),CGPoint(x:middle.x+cos(turn)*(out+1),y:middle.y+sin(turn)*(out+1)),2,.surface) } }
            from = to
        }
    }
}

// MARK: Figures

/// Each series on a line: its name, how it went and where it is.
private struct ChartSparks:View {
    let spec:ChartSpec
    var body:some View {
        VStack(spacing:14) {
            ForEach(spec.series.indices,id:\.self) { s in
                let line = spec.series[s], last = line.values.last { $0 != nil } ?? nil
                HStack(spacing:12) {
                    if spec.series.count > 1 { Text(line.name).font(.subheadline).foregroundStyle(Color.ink2).lineLimit(2).frame(width:92,alignment:.leading) }
                    Canvas { context,size in paint(context,size,line.values,ChartInk.color(s,line.color)) }.frame(height:spec.series.count > 1 ? 34 : 56).accessibilityHidden(true)
                    if let last { Text(spec.format(last)).font(spec.series.count > 1 ? .subheadline.weight(.semibold) : .title2.weight(.semibold)).monospacedDigit() }
                }
                .accessibilityElement(children:.combine)
            }
        }
    }
    private func paint(_ context:GraphicsContext,_ size:CGSize,_ values:[Double?],_ ink:Color) {
        let known = values.compactMap { $0 }
        guard let low = known.min(), let high = known.max() else { return }
        let at = { (i:Int) in CGPoint(x:4+(size.width-8)*CGFloat(i)/CGFloat(max(1,values.count-1)),y:high > low ? 4+(size.height-8)*CGFloat((high-values[i]!)/(high-low)) : size.height/2) }
        for run in ChartSpec.runs(values) {
            let points = run.map(at)
            var path = Path()
            path.move(to:points[0]); ChartPlan.follow(&path,points,spec.curve)
            context.stroke(path,with:.color(ink),style:StrokeStyle(lineWidth:2,lineCap:.round,lineJoin:.round))
            if points.count == 1 || run.upperBound == (values.lastIndex { $0 != nil } ?? 0)+1 { context.fill(ChartPlan.shape(0,points.last!,3),with:.color(ink)) }
        }
    }
}

/// How much it changed: the arrow says which way and the colour whether that is good.
private struct ChartDelta:View {
    let delta:Double, falls:Bool
    var body:some View {
        let good = delta == 0 || (delta > 0) != falls
        Label(ChartSpec.change(delta),systemImage:delta == 0 ? "arrow.right" : delta > 0 ? "arrow.up.right" : "arrow.down.right")
            .font(.footnote.weight(.semibold).monospacedDigit()).labelStyle(.titleAndIcon).lineLimit(1).foregroundStyle(delta == 0 ? Color.ink2 : good ? .good : .bad)
            .padding(.horizontal,9).padding(.vertical,4).background(Color.soft,in:.capsule).fixedSize()
    }
}
private struct ChartFigures:View {
    let spec:ChartSpec
    @ScaledMetric(relativeTo:.title2) private var least = 128.0
    var body:some View {
        LazyVGrid(columns:[GridItem(.adaptive(minimum:least),spacing:16,alignment:.topLeading)],alignment:.leading,spacing:20) {
            ForEach(Array(spec.figures.enumerated()),id:\.offset) { _,figure in
                VStack(alignment:.leading,spacing:4) {
                    Text(figure.label).font(.caption).foregroundStyle(Color.ink2)
                    Text(Figures.alone(figure.value,figure.unit ?? spec.unit)).font(.title2.weight(.semibold)).monospacedDigit().lineLimit(1).minimumScaleFactor(0.6)
                    if let delta = figure.delta { ChartDelta(delta:delta,falls:figure.falls) }
                    if let caption = figure.caption { Text(caption).font(.caption).foregroundStyle(Color.ink2) }
                }
                .accessibilityElement(children:.combine)
            }
        }
    }
}

/// One big number that rolls into place and, under it, its history as a field of dots that fills column by column.
private struct ChartFigure:View {
    let spec:ChartSpec
    @State private var shown = false
    @ScaledMetric(relativeTo:.largeTitle) private var big = 46.0
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        let values = spec.series.first?.values ?? []
        VStack(alignment:.leading,spacing:4) {
            if let title = spec.title {
                HStack(spacing:8) { Circle().fill(Color.rose).frame(width:9,height:9); Text(title).font(.subheadline).foregroundStyle(Color.ink2) }.padding(.trailing,36)
            }
            HStack(alignment:.firstTextBaseline,spacing:10) {
                Text(spec.format(shown ? spec.value ?? 0 : 0)).font(.figure(min(big,72))).contentTransition(.numericText(value:shown ? spec.value ?? 0 : 0)).minimumScaleFactor(0.5).lineLimit(1)
                if let delta = spec.delta { ChartDelta(delta:delta,falls:spec.falls) }
            }
            if let caption = spec.caption { Text(caption).font(.subheadline.weight(.medium)).foregroundStyle(Color.rose) }
            if values.count > 1 {
                Dots(values:values,filled:shown ? 1 : 0).frame(height:104).padding(.top,12).accessibilityHidden(true)
                if spec.labels.count == values.count, let first = spec.labels.first, let last = spec.labels.last {
                    HStack { Text(first); Spacer(); Text(last) }.font(.caption).foregroundStyle(Color.ink2).padding(.top,4)
                }
            }
        }
        .onAppear { if reduced { shown = true } else { withAnimation(.smooth(duration:1.1).delay(0.1)) { shown = true } } }
    }

    private struct Dots:View, Animatable {
        let values:[Double?]
        var filled:Double
        nonisolated var animatableData:Double { get { filled } set { filled = newValue } }
        var body:some View {
            Canvas { context,size in
                let rows = 8, step = size.height/Double(rows), columns = max(2,Int(size.width/step)), known = values.compactMap { $0 }
                let wide = size.width/Double(columns), dot = min(step,wide)*0.7
                let top = max(known.max() ?? 1,1e-9), low = min(0,known.min() ?? 0)
                for column in 0..<columns {
                    // The history is spread over as many columns as fit; what is not known stays empty.
                    let at = Double(column)/Double(columns-1)*Double(values.count-1), before = Int(at), after = min(before+1,values.count-1), part = at-Double(before)
                    let value:Double? = if let a = values[before], let b = values[after] { a+(b-a)*part } else { part < 0.5 ? values[before] : values[after] }
                    let reached = max(0,min(1,filled*Double(columns)*1.35-Double(column)*1.2))
                    let height = value.map { Int((Double(rows)*($0-low)/(top-low)*reached).rounded()) } ?? 0
                    for row in 0..<rows {
                        let on = row < height, side = on ? dot : dot*0.3
                        let spot = CGRect(x:wide*(Double(column)+0.5)-side/2,y:size.height-step*(Double(row)+0.5)-side/2,width:side,height:side)
                        context.fill(Path(ellipseIn:spot),with:.color(on ? Color.rose.opacity(0.5+0.5*Double(row+1)/Double(rows)) : .primary.opacity(0.13)))
                    }
                }
            }
        }
    }
}

// MARK: As a table

/// The figures of a chart, for who wants to read each one.
private struct ChartTable:View {
    private static let most = 200
    let table:Piece.Table, more:Int
    init(spec:ChartSpec) {
        let rows = spec.dressed, head = rows[0], body = Array(rows.dropFirst().prefix(Self.most)), lead = spec.lead
        more = max(0,rows.count-1-Self.most)
        table = Piece.Table(header:head.map { AttributedString($0) },align:head.indices.map { $0 < lead ? .leading : .trailing },rows:body.map { $0.map { AttributedString($0) } },
                            longest:head.indices.map { j in ([head]+body).map { $0[j].count }.max() ?? 0 })
    }
    var body:some View {
        VStack(alignment:.leading,spacing:8) {
            // A long one moves inside its own room instead of making the answer endless.
            if table.rows.count > 9 { ScrollView(.vertical) { TableBlock(table:table) }.frame(height:340) } else { TableBlock(table:table) }
            if more > 0 { Text("Y \(more) filas más: cópialas para verlas todas.").font(.caption).foregroundStyle(Color.ink2) }
        }
    }
}
