import SwiftUI
import UIKit

/// The first series in the ink of the text, the rest apart from one another also for who does not tell red from green: the order is
/// part of it, and each has its step for the day and for the night. The same ones as on the computer (`app/src/cards/chart.rs`).
enum ChartInk {
    private static let day:[UInt32] = [0xF47230,0x00B894,0xF2A600,0xEE7FAC,0x008A17,0x6A4CE2,0xEC4647]
    private static let night:[UInt32] = [0xE76624,0x00A888,0xD28E05,0xE24D8B,0x0AAC23,0x9887EF,0xEB6263]
    static func color(_ index:Int,_ hex:String? = nil) -> Color {
        let asked = hex.flatMap { text -> UInt32? in let digits = text.drop { $0 == "#" }; return digits.count == 6 ? UInt32(digits,radix:16) : nil }
        // Without one of its own the first is the ink, which is not a colour of these.
        guard index > 0 || asked != nil else { return .ink }
        let place = (index+day.count-1) % day.count
        // A colour of the model that would be lost on this paper is not used.
        func pick(_ usual:UInt32,_ paper:Double) -> UInt32 { asked.flatMap { abs(light($0)-paper) > 0.15 ? $0 : nil } ?? (index == 0 ? (paper > 0.5 ? 0x1B1B1B : 0xECECEC) : usual) }
        return Color(day:pick(day[place],1),night:pick(night[place],0.09))
    }
    private static func light(_ hex:UInt32) -> Double {
        let parts = [hex>>16&255,hex>>8&255,hex&255]
        return Double(parts.max()!+parts.min()!)/510
    }
    static func slice(_ spec:ChartSpec,_ i:Int) -> Color { spec.rest(i) ? .ink3 : color(i,spec.slices[i].color) }
}

extension GraphicsContext {
    /// Words at a point: `side` is 0 for their left there, 0.5 for their middle and 1 for their right; the point is of their top.
    func write(_ text:String,_ at:CGPoint,_ side:CGFloat,_ size:CGFloat,_ weight:Font.Weight,_ ink:Color) {
        draw(Text(verbatim:text).font(.system(size:size,weight:weight).monospacedDigit()).foregroundStyle(ink),at:at,anchor:UnitPoint(x:side,y:0))
    }
    func write(_ text:String,_ at:CGPoint,_ side:CGFloat,_ size:CGFloat,_ ink:Color) { write(text,at,side,size,.regular,ink) }
    func rule(_ a:CGPoint,_ b:CGPoint,_ width:CGFloat,_ ink:Color,dash:CGFloat? = nil) {
        stroke(Path { $0.move(to:a); $0.addLine(to:b) },with:.color(ink),style:StrokeStyle(lineWidth:width,dash:dash.map { [$0,$0] } ?? []))
    }
}
/// The width one line of these words takes, to give it room before drawing it.
func wideness(_ text:String,_ size:CGFloat,_ weight:UIFont.Weight = .regular) -> CGFloat { (text as NSString).size(withAttributes:[.font:UIFont.monospacedDigitSystemFont(ofSize:size,weight:weight)]).width.rounded(.up) }

/// Where everything of a chart with axes falls in a rectangle, and its drawing. Made for each size: the finger and the picture that
/// is shared go through the same one.
@MainActor struct ChartPlan {
    let spec:ChartSpec, size:CGSize
    /// The size of the letters of the axes.
    let letter:CGFloat
    private let live:[Int], marks:[Double], xs:[CGFloat], side:CGFloat, across:[Double]
    private static let grid = 0.09, zero = 0.32, bar:CGFloat = 26, air:CGFloat = 2, round:CGFloat = 4

    /// The target of lying bars has a line for its name over them.
    private var top:CGFloat { spec.sideways ? spec.target == nil ? 2 : letter+8 : letter*0.6 }
    private var foot:CGFloat { letter+7 }
    private var wide:CGFloat { max(1,size.width-side) }
    private var tall:CGFloat { max(1,size.height-top-(spec.sideways && single ? 0 : foot)) }
    private var stacked:Bool { spec.stacked && live.count > 1 }
    /// Lying bars of one series say their figure at the end, and then a scale has nothing more to say.
    private var single:Bool { live.count == 1 }
    private var scatter:Bool { spec.kind == .scatter }
    private var band:CGFloat { tall/CGFloat(max(1,spec.labels.count)) }

    static func height(_ spec:ChartSpec,_ letter:CGFloat) -> CGFloat {
        if spec.kind == .scatter { return 240 }
        guard spec.sideways else { return 200 }
        let bars = spec.stacked ? 1 : max(1,spec.alive.count)
        return max(80,CGFloat(spec.labels.count)*(letter+10+(bars == 1 ? 24 : 14*CGFloat(bars)+8))+4+(spec.alive.count == 1 ? 0 : letter+7)+(spec.target == nil ? 0 : letter+6))
    }

    init(_ spec:ChartSpec,_ size:CGSize,letter:CGFloat) {
        (self.spec,self.size,self.letter) = (spec,size,letter)
        live = spec.alive
        let measure = { (texts:[String]) in texts.map { wideness($0,letter) }.max() ?? 0 }
        if spec.kind == .scatter {
            let dots = spec.series.flatMap(\.points)
            across = ChartSpec.ticks(dots.map(\.x).min() ?? 0,dots.map(\.x).max() ?? 1,5)
            marks = ChartSpec.ticks(dots.map(\.y).min() ?? 0,dots.map(\.y).max() ?? 1,5)
            side = measure(marks.map { spec.format($0,short:true) })+6; xs = []
            return
        }
        across = []
        guard !spec.sideways else {
            if live.count == 1 {
                let known = spec.series[live[0]].values.compactMap { $0 }
                side = measure(known.map { spec.format($0) })+8
                // The longest one takes all the room.
                let low = min(0,known.min() ?? 0,spec.target?.value ?? 0), high = max(0,known.max() ?? 0,spec.target?.value ?? 0)
                marks = [low,high > low ? high : low+1]
            } else { side = 0; marks = spec.domain }
            xs = []
            return
        }
        let domain = spec.domain
        marks = domain
        side = measure(domain.map { spec.format($0,short:true) })+6
        let wide = max(1,size.width-side), count = max(1,spec.labels.count)
        func spread(_ v:[Double]) -> [CGFloat] {
            let low = v.min() ?? 0, high = v.max() ?? 1, edge:CGFloat = 6
            return v.map { high > low ? edge+(wide-2*edge)*CGFloat(($0-low)/(high-low)) : wide/2 }
        }
        xs = switch spec.axis {
        case .dates(let dates): spread(dates.map(\.timeIntervalSince1970))
        case .numbers(let numbers): spread(numbers)
        case .names: (0..<count).map { wide*(CGFloat($0)+0.5)/CGFloat(count) }
        }
    }
    private func y(_ v:Double) -> CGFloat { top+tall*(1-CGFloat((v-marks[0])/(marks.last!-marks[0]))) }
    /// Along a lying bar.
    private func x(_ v:Double) -> CGFloat { wide*CGFloat((v-marks[0])/(marks.last!-marks[0])) }
    private func dot(_ p:ChartSpec.Dot) -> CGPoint { CGPoint(x:5+(wide-10)*CGFloat((p.x-across[0])/(across.last!-across[0])),y:y(p.y)) }
    /// Every loose point in one row: its series, itself and where it is.
    private var spots:[(s:Int,dot:ChartSpec.Dot,at:CGPoint)] { spec.series.indices.flatMap { s in spec.series[s].points.map { (s,$0,dot($0)) } } }

    // MARK: Under the finger

    /// The nearest point: its place among the labels or, loose, among all of them.
    func nearest(_ at:CGPoint) -> Int? {
        if scatter {
            let far = spots.enumerated().map { ($0.offset,hypot($0.element.at.x-at.x,$0.element.at.y-at.y)) }.min { $0.1 < $1.1 }
            return far.flatMap { $0.1 <= 36 ? $0.0 : nil }
        }
        if spec.sideways { return min(max(0,Int((at.y-top)/band)),spec.labels.count-1) }
        return xs.indices.min { abs(xs[$0]-at.x) < abs(xs[$1]-at.x) }
    }
    /// Where the card of its values does not lie under the finger.
    func corner(_ hot:Int) -> Alignment {
        if scatter { let at = spots[hot].at; return Alignment(horizontal:at.x > wide/2 ? .leading : .trailing,vertical:at.y > size.height/2 ? .top : .bottom) }
        if spec.sideways { return hot*2 >= spec.labels.count ? .topTrailing : .bottomTrailing }
        return xs[hot] > wide/2 ? .topLeading : .topTrailing
    }
    /// What that card says: a head and each figure with its mark.
    func reading(_ hot:Int) -> (head:String,rows:[(mark:(Int,Color)?,name:String,value:String)]) {
        if scatter {
            let (s,dot,_) = spots[hot], name = spec.series[s].name
            return ([dot.label,name].first { !$0.isEmpty } ?? "",[((s,ChartInk.color(s,spec.series[s].color)),spec.xunit ?? "x",Figures.shown(dot.x,spec.xunit)),(nil,spec.unit ?? "y",spec.format(dot.y))])
        }
        return (caption(hot),live.map { s in
            let line = spec.series[s]
            return ((0,ChartInk.color(s,line.color)),spec.series.count > 1 ? line.name : "",line.values[hot].map { spec.format($0) } ?? "—")
        })
    }
    private func caption(_ i:Int) -> String {
        guard case .dates(let days) = spec.axis else { return spec.labels[i] }
        return spec.timed ? days[i].formatted(.dateTime.day().month(.abbreviated).hour().minute()) : days[i].formatted(.dateTime.day().month(.abbreviated).year())
    }

    // MARK: Drawing

    /// `shown` goes from 0 to 1 as it comes in: bars grow and lines draw themselves from the left.
    func paint(_ context:GraphicsContext,shown:Double,hot:Int?) {
        if scatter { dots(context,shown,hot) } else if spec.sideways { lying(context,shown,hot) } else { series(context,shown,hot) }
    }
    private func ink(_ s:Int) -> Color { ChartInk.color(s,spec.series[s].color) }
    private func scale(_ context:GraphicsContext) {
        for mark in marks {
            context.rule(CGPoint(x:0,y:y(mark)),CGPoint(x:wide,y:y(mark)),0.7,.ink.opacity(Self.grid))
            context.write(spec.format(mark,short:true),CGPoint(x:size.width,y:y(mark)-letter*0.6),1,letter,.ink2)
        }
    }
    /// The mark of a series among loose points: each has its shape too, so that telling them apart does not hang on colour.
    static func shape(_ s:Int,_ c:CGPoint,_ r:CGFloat) -> Path {
        func poly(_ all:[(CGFloat,CGFloat)]) -> Path { Path { p in p.addLines(all.map { CGPoint(x:c.x+$0.0,y:c.y+$0.1) }); p.closeSubpath() } }
        switch s % 4 {
        case 0: return Path(ellipseIn:CGRect(x:c.x-r,y:c.y-r,width:2*r,height:2*r))
        case 1: return Path(roundedRect:CGRect(x:c.x-r*0.9,y:c.y-r*0.9,width:1.8*r,height:1.8*r),cornerRadius:1.5)
        case 2: let r = r*1.2; return poly([(0,-r),(r,r*0.8),(-r,r*0.8)])
        default: let r = r*1.25; return poly([(0,-r),(r,0),(0,r),(-r,0)])
        }
    }
    private func disc(_ context:GraphicsContext,_ s:Int,_ at:CGPoint,_ r:CGFloat,_ ink:Color,ring:CGFloat) {
        let shape = Self.shape(s,at,r)
        if ring > 0 { context.stroke(shape,with:.color(.surface),lineWidth:ring*2) }
        context.fill(shape,with:.color(ink))
    }
    /// The line to reach, with its name over a little of the paper so that nothing runs through it.
    private func aim(_ context:GraphicsContext) {
        guard let target = spec.target else { return }
        let words = target.label+" "+spec.format(target.value,short:true), long = wideness(words,letter,.medium), at:CGPoint
        if spec.sideways {
            let x = x(target.value)
            context.rule(CGPoint(x:x,y:letter+4),CGPoint(x:x,y:top+tall),1.2,.ink.opacity(0.62),dash:4)
            at = CGPoint(x:min(max(3,x-long/2),size.width-long-3),y:0)
        } else {
            let y = y(target.value)
            context.rule(CGPoint(x:0,y:y),CGPoint(x:wide,y:y),1.2,.ink.opacity(0.62),dash:4)
            at = CGPoint(x:3,y:y-letter-6 < 0 ? y+4 : y-letter-6)
        }
        context.fill(Path(roundedRect:CGRect(x:at.x-3,y:at.y-0.5,width:long+6,height:letter+4),cornerRadius:3),with:.color(.surface.opacity(0.86)))
        context.write(words,at,0,letter,.medium,.ink.opacity(0.8))
    }
    /// A bar whose end says the figure is round: the other rests on zero or on the one under it.
    private func slab(_ context:GraphicsContext,_ area:CGRect,end:UnitPoint?,_ ink:Color) {
        guard area.width > 0, area.height > 0 else { return }
        let r = min(Self.round,area.width/2,area.height/2)
        func at(_ corner:UnitPoint) -> CGFloat { guard let end else { return 0 }; return (end.x == 0.5 || end.x == corner.x) && (end.y == 0.5 || end.y == corner.y) ? r : 0 }
        context.fill(Path(roundedRect:area,cornerRadii:RectangleCornerRadii(topLeading:at(.topLeading),bottomLeading:at(.bottomLeading),bottomTrailing:at(.bottomTrailing),topTrailing:at(.topTrailing))),with:.color(ink))
    }
    /// Whether nothing is stacked over it.
    private func last(_ k:Int,_ i:Int) -> Bool { !stacked || live[(k+1)...].allSatisfy { (spec.series[$0].values[i] ?? 0) == 0 } }

    private func series(_ context:GraphicsContext,_ shown:Double,_ hot:Int?) {
        scale(context)
        places(context)
        let count = spec.labels.count
        if spec.kind == .bar {
            let n = CGFloat(stacked ? 1 : live.count), slot = wide/CGFloat(count)
            let air = slot < 8*n ? 0.5 : Self.air, thick = min(Self.bar,max(1,(slot*0.72-air*(n-1))/n)), group = thick*n+air*(n-1)
            for i in 0..<count {
                for (k,s) in live.enumerated() {
                    guard let (from,to) = spec.span(s,i) else { continue }
                    let a = y(from*shown), z = y(to*shown), end = last(k,i), gap = !end && abs(a-z) > Self.air+1 ? Self.air : 0
                    let area = CGRect(x:xs[i]-group/2+(stacked ? 0 : CGFloat(k)*(thick+air)),y:min(a,z)+(to >= from ? gap : 0),width:thick,height:abs(a-z)-gap)
                    slab(context,area,end:end ? (to >= from ? .top : .bottom) : nil,ink(s).opacity(hot == nil || hot == i ? 1 : 0.3))
                }
            }
            context.rule(CGPoint(x:0,y:y(0)),CGPoint(x:wide,y:y(0)),1,.ink.opacity(Self.zero))
            aim(context)
            return
        }
        if marks[0] < 0, marks.last! > 0 { context.rule(CGPoint(x:0,y:y(0)),CGPoint(x:wide,y:y(0)),1,.ink.opacity(Self.zero)) }
        var inside = context
        if shown < 1 { inside.clip(to:Path(CGRect(x:-20,y:-20,width:(wide+40)*shown,height:size.height+40))) }
        for s in live {
            let ink = ink(s), spans = (0..<count).map { spec.span(s,$0) }
            for run in ChartSpec.runs(spec.series[s].values) {
                let line = run.map { CGPoint(x:xs[$0],y:y(spans[$0]!.to)) }
                if line.count == 1 { disc(inside,0,line[0],3,ink,ring:0); continue }
                if spec.kind == .area {
                    let base = run.map { CGPoint(x:xs[$0],y:y(max(spans[$0]!.from,marks[0]))) }
                    var under = Path()
                    under.move(to:line[0]); Self.follow(&under,line,spec.curve)
                    under.addLine(to:base.last!); Self.follow(&under,base.reversed(),spec.curve); under.closeSubpath()
                    let box = under.boundingRect, deep = stacked ? 0.34 : 0.2
                    inside.fill(under,with:.linearGradient(Gradient(colors:[ink.opacity(deep),ink.opacity(stacked ? deep*0.6 : 0.01)]),startPoint:CGPoint(x:0,y:box.minY),endPoint:CGPoint(x:0,y:box.maxY)))
                }
                var path = Path()
                path.move(to:line[0]); Self.follow(&path,line,spec.curve)
                inside.stroke(path,with:.color(ink),style:StrokeStyle(lineWidth:spec.kind == .area ? 2 : 2.2,lineCap:.round,lineJoin:.round))
                if spec.markers { for at in line { disc(inside,0,at,4,ink,ring:1.5) } }
            }
        }
        aim(context)
        guard let hot, xs.indices.contains(hot) else { return }
        context.rule(CGPoint(x:xs[hot],y:top),CGPoint(x:xs[hot],y:top+tall),1,.ink.opacity(0.3))
        for s in live { if let (_,to) = spec.span(s,hot) { disc(context,0,CGPoint(x:xs[hot],y:y(to)),5,ink(s),ring:2) } }
    }
    /// The names along the bottom, as many as fit.
    private func places(_ context:GraphicsContext) {
        let texts:[String] = if case .dates(let days) = spec.axis {
            // Months, when there is one point for each.
            days.map { day in spec.timed ? day.formatted(.dateTime.hour().minute()) : spec.labels.allSatisfy { $0.count == 7 } ? day.formatted(.dateTime.month(.abbreviated).year(.twoDigits)) : day.formatted(.dateTime.day().month(.abbreviated)) }
        } else { spec.labels }
        let count = texts.count, longest = min(texts.map { wideness($0,letter) }.max() ?? 0,letter*7)+8
        let step = max(1,Int((CGFloat(count)*longest/wide).rounded(.up))), room = wide/CGFloat(count)*CGFloat(step)-4
        var end = -CGFloat.infinity
        for i in stride(from:0,to:count,by:step) {
            let words = Self.brief(texts[i],room,letter), long = wideness(words,letter)
            let left = min(max(0,xs[i]-long/2),max(0,wide-long))
            // Points in time do not come evenly: one that would touch the last is left out.
            guard left >= end+3 else { continue }
            context.write(words,CGPoint(x:left,y:top+tall+4),0,letter,.ink2)
            end = left+long
        }
    }
    /// A name that fits in so much room.
    private static func brief(_ name:String,_ room:CGFloat,_ letter:CGFloat) -> String {
        guard wideness(name,letter) > room else { return name }
        var cut = name
        while cut.count > 1, wideness(cut+"…",letter) > room { cut.removeLast() }
        return cut.trimmingCharacters(in:.whitespaces)+"…"
    }

    private func dots(_ context:GraphicsContext,_ shown:Double,_ hot:Int?) {
        scale(context)
        for (i,mark) in across.enumerated() {
            let x = 5+(wide-10)*CGFloat((mark-across[0])/(across.last!-across[0])), words = Figures.shown(mark,spec.xunit,short:true)
            context.rule(CGPoint(x:x,y:top),CGPoint(x:x,y:top+tall),0.7,.ink.opacity(Self.grid))
            if across.count > 5 && i % 2 == 1 { continue }
            context.write(words,CGPoint(x:i == 0 ? 0 : min(x,wide),y:top+tall+4),i == 0 ? 0 : i == across.count-1 ? 1 : 0.5,letter,.ink2)
        }
        let spots = spots
        for (k,spot) in spots.enumerated() { disc(context,spot.s,spot.at,4.5*shown+(hot == k ? 1.5 : 0),ink(spot.s).opacity(hot == nil || hot == k ? 1 : 0.45),ring:1.5) }
        // Their names, while they are few and none falls on another.
        let named = spots.filter { !$0.dot.label.isEmpty }
        guard named.count <= 16, shown > 0.9 else { return }
        var taken = spots.map { CGRect(x:$0.at.x-6,y:$0.at.y-6,width:12,height:12) }
        for spot in named {
            let long = wideness(spot.dot.label,letter), box = { (x:CGFloat) in CGRect(x:x,y:spot.at.y-letter*0.6,width:long,height:letter*1.2) }
            guard let free = [box(spot.at.x+8),box(spot.at.x-8-long)].first(where:{ area in area.minX >= 0 && area.maxX <= wide && !taken.contains { $0.intersects(area) } }) else { continue }
            context.write(spot.dot.label,free.origin,0,letter,.ink2)
            taken.append(free)
        }
    }

    /// Bars lying down: the name over each one and, with one series, the figure at its end.
    private func lying(_ context:GraphicsContext,_ shown:Double,_ hot:Int?) {
        let n = stacked ? 1 : max(1,live.count), head = letter+6
        var said = [(String,CGPoint)]()
        if !single {
            for (i,mark) in marks.enumerated() {
                context.rule(CGPoint(x:x(mark),y:top),CGPoint(x:x(mark),y:top+tall),0.7,.ink.opacity(Self.grid))
                context.write(spec.format(mark,short:true),CGPoint(x:x(mark),y:top+tall+4),i == 0 ? 0 : i == marks.count-1 ? 1 : 0.5,letter,.ink2)
            }
        }
        for i in spec.labels.indices {
            let start = top+CGFloat(i)*band+head, inner = band-head-5
            let thick = min(Self.bar,n == 1 ? min(18,inner) : inner/CGFloat(n))
            context.write(Self.brief(spec.labels[i],size.width,letter+1),CGPoint(x:0,y:start-head+1),0,letter+1,.ink2)
            for (k,s) in live.enumerated() {
                guard let (from,to) = spec.span(s,i) else { continue }
                let a = x(from*shown), z = x(to*shown), end = last(k,i), gap = !end && abs(z-a) > Self.air+1 ? Self.air : 0
                let y = start+(stacked ? 0 : CGFloat(k)*thick)
                slab(context,CGRect(x:min(a,z),y:y,width:abs(z-a)-gap,height:thick-(n > 1 ? Self.air : 0)),end:end ? (to >= from ? .trailing : .leading) : nil,ink(s).opacity(hot == nil || hot == i ? 1 : 0.3))
                if single { said.append((spec.format(to),CGPoint(x:max(a,z)+6,y:y+thick/2-letter*0.6))) }
            }
        }
        if marks[0] < 0 || !single { context.rule(CGPoint(x:x(0),y:top+head-2),CGPoint(x:x(0),y:top+tall),1,.ink.opacity(Self.zero)) }
        aim(context)
        // Over the line of the target, which would cross them out.
        for (words,at) in said {
            context.fill(Path(CGRect(x:at.x-2,y:at.y,width:wideness(words,letter,.medium)+4,height:letter+3)),with:.color(.surface))
            context.write(words,at,0,letter,.medium,.ink.opacity(shown))
        }
    }

    // MARK: Curves

    /// Goes along the points from where the path is.
    static func follow(_ path:inout Path,_ points:[CGPoint],_ kind:String) {
        switch kind {
        case "linear": for point in points.dropFirst() { path.addLine(to:point) }
        case "step":
            for (a,b) in zip(points,points.dropFirst()) { let mid = (a.x+b.x)/2; path.addLine(to:CGPoint(x:mid,y:a.y)); path.addLine(to:CGPoint(x:mid,y:b.y)); path.addLine(to:b) }
        default: for (i,bend) in bends(points,natural:kind == "natural").enumerated() { path.addCurve(to:points[i+1],control1:bend.0,control2:bend.1) }
        }
    }
    /// The control points of a curve that never goes past its points, or of one through every point. In either direction.
    static func bends(_ points:[CGPoint],natural:Bool) -> [(CGPoint,CGPoint)] {
        guard points.count > 1 else { return [] }
        // Two points on the same place across have no slope between them.
        func slope(_ i:Int,_ j:Int) -> CGFloat { let wide = points[j].x-points[i].x; return abs(wide) < 0.0001 ? 0 : (points[j].y-points[i].y)/wide }
        let end = points.count-1
        let tangents = points.indices.map { i -> CGFloat in
            if i == 0 { return slope(0,1) }
            if i == end { return slope(end-1,end) }
            if natural { return slope(i-1,i+1) }
            let a = slope(i-1,i), b = slope(i,i+1)
            guard a*b > 0 else { return 0 }
            let ha = abs(points[i].x-points[i-1].x), hb = abs(points[i+1].x-points[i].x), p = (a*hb+b*ha)/(ha+hb)
            return (a > 0 ? 2 : -2)*min(abs(a),abs(b),0.5*abs(p))
        }
        return (0..<end).map { i in
            let h = (points[i+1].x-points[i].x)/3
            return (CGPoint(x:points[i].x+h,y:points[i].y+tangents[i]*h),CGPoint(x:points[i+1].x-h,y:points[i+1].y-tangents[i+1]*h))
        }
    }
}
