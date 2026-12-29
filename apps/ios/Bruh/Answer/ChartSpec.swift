import Foundation

// What is read is the same as in the computer (`app/src/cards/spec.rs`), so that both draw the same chart.

/// A chart the model asks for in a ```chart block of its answer.
/// Only these kinds exist. Anything else is refused with the reason, so the model can fix it.
nonisolated struct ChartSpec:Equatable, Hashable, Sendable {
    nonisolated enum Kind:String, CaseIterable, Sendable { case line, area, bar, pie, donut, sparkline, stat, scatter, stats }
    nonisolated struct Dot:Hashable, Sendable { var x:Double, y:Double, label = "" }
    nonisolated struct Series:Hashable, Sendable {
        var name = "", values = [Double?](), color:String?
        /// Only of a `scatter`: across, up and what it is.
        var points = [Dot]()
    }
    nonisolated struct Slice:Hashable, Sendable { var label:String, value:Double, color:String? = nil }
    /// One of the figures of `stats`.
    nonisolated struct Figure:Hashable, Sendable { var label:String, value:Double, unit:String?, delta:Double?, caption:String?, falls = false }
    /// A line to reach or to compare with.
    nonisolated struct Target:Hashable, Sendable { var value:Double, label:String }
    /// Where the points lie: in time, on a scale of numbers, or by name.
    nonisolated enum Axis:Equatable, Sendable { case dates([Date]), numbers([Double]), names }

    var kind:Kind
    var title:String?, subtitle:String?
    /// «$», «€», «%», «ms», «kg»…
    var unit:String?
    /// One per point, shared by every series.
    var labels = [String](), series = [Series](), slices = [Slice]()
    var stacked = false, horizontal = false
    /// linear, step, natural or the soft one.
    var curve = "", markers = false
    /// The figure of a `stat`, its change in percent and a line under it.
    var value:Double?, delta:Double?, caption:String?
    /// Going down is the good news: a cost, a delay.
    var falls = false
    var target:Target?, xunit:String?, figures = [Figure]()
    /// What the small slices folded into «Otros» were, for who copies the figures.
    var folded = [Slice]()

    static let limitSeries = 8, limitPoints = 2000, limitSlices = 200, limitFigures = 8
    /// More parts than these are not told apart: the smallest go together.
    static let parts = 7
    private static let aliases = ["doughnut":"donut","dona":"donut","column":"bar","columns":"bar","barras":"bar","linea":"line","línea":"line","área":"area","pastel":"pie","tarta":"pie","kpi":"stat","metric":"stat","number":"stat","puntos":"scatter","dispersion":"scatter","dispersión":"scatter","kpis":"stats"]

    nonisolated struct Problem:LocalizedError, Sendable { let errorDescription:String?; init(_ why:String) { errorDescription = why } }
    private static func missing(_ key:String) -> Problem { Problem(String(localized:"Falta «\(key)».")) }
    private static func wrong(_ key:String) -> Problem { Problem(String(localized:"Tipo equivocado en «\(key)».")) }

    /// The chart in a JSON text, made whole, or why it cannot be drawn.
    static func read(_ text:String) -> Result<ChartSpec,Problem> {
        guard !text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty else { return .failure(Problem(String(localized:"El bloque está vacío."))) }
        guard let v = Json(text) else { return .failure(Problem(String(localized:"No es un JSON válido."))) }
        do { return .success(try ChartSpec(v).checked()) } catch { return .failure(error) }
    }
    private init(kind:Kind) { self.kind = kind }
    /// Forgiving where it costs nothing: kinds and fields by other names, numbers between quotes. What is optional and comes of
    /// the wrong kind is left out: a slip in a detail does not cost the chart.
    private init(_ v:Json) throws(Problem) {
        guard let said = v["kind","type"].words?.lowercased() else { throw Self.missing("kind") }
        guard let kind = Kind(rawValue:Self.aliases[said] ?? said) else {
            throw Problem(String(localized:"«\(said)» no es un tipo de gráfica. Usa: ")+Kind.allCases.map(\.rawValue).joined(separator:", "))
        }
        self.kind = kind
        for one in try Self.list(v["labels","categories"],"labels") { guard let label = one.words ?? Self.blank(one) else { throw Self.wrong("labels") }; labels.append(label) }
        for one in try Self.list(v["series","datasets"],"series") {
            // One series alone needs no name: the title says it.
            var made = Series(name:one["name","label"].words ?? "",color:one["color"].words)
            if kind == .scatter { for dot in try Self.list(one["points","data"],"series.points") { made.points.append(try Self.dot(dot)) } }
            else {
                let values = one["values","data"]
                if values.missing { throw Self.missing("values") }
                for one in try Self.list(values,"series.values") { made.values.append(try Self.value(one)) }
            }
            series.append(made)
        }
        for one in try Self.list(v["slices","segments"],"slices") {
            guard let label = one["label","name"].words else { throw Self.missing("label") }
            guard let value = one["value","amount"].figure else { throw Self.missing("value") }
            slices.append(Slice(label:label,value:value,color:one["color"].words))
        }
        for one in try Self.list(v["items","stats"],"items") {
            guard let label = one["label","name"].words else { throw Self.missing("label") }
            guard let value = one["value","amount"].figure else { throw Self.missing("value") }
            figures.append(Figure(label:label,value:value,unit:one["unit"].words,delta:one["delta"].figure,caption:one["caption"].words,falls:Self.falls(one)))
        }
        if kind == .stat && !figures.isEmpty { self.kind = .stats }
        let aim = v["target","goal"]
        if let value = aim.figure ?? aim["value"].figure { target = Target(value:value,label:aim["label","name"].words ?? String(localized:"Objetivo")) }
        title = v["title"].words; subtitle = v["subtitle"].words; unit = v["unit"].words; xunit = v["xunit"].words
        stacked = v["stacked"].yes; horizontal = v["horizontal"].yes; markers = v["markers"].yes
        // The drawing says «linear»; the models are told «straight».
        curve = v["curve"].words.map { $0 == "straight" ? "linear" : $0 } ?? ""
        value = v["value"].figure; delta = v["delta"].figure; caption = v["caption"].words; falls = Self.falls(v)
    }
    private static func list(_ v:Json,_ key:String) throws(Problem) -> [Json] {
        if v.missing { return [] }
        guard let all = v.list else { throw wrong(key) }
        return all
    }
    /// An empty name is a name too: an axis may leave some without one.
    private static func blank(_ v:Json) -> String? { if case .text = v { "" } else { nil } }
    private static func falls(_ v:Json) -> Bool { ["down","lower"].contains(v["better"].words ?? "") }
    /// One value of a series: nothing, a number, or why not.
    private static func value(_ v:Json) throws(Problem) -> Double? {
        if v.missing { return nil }
        if case .text(let text) = v, ["","-","—","–","null","N/A"].contains(text.trimmingCharacters(in:.whitespaces)) { return nil }
        guard let number = v.figure else { throw wrong("series.values") }
        return number
    }
    private static func dot(_ v:Json) throws(Problem) -> Dot {
        let (x,y,label) = v.list == nil ? (v["x"],v["y"],v["label","name"]) : (v[0],v[1],v[2])
        guard let x = x.figure, let y = y.figure else { throw wrong("series.points") }
        return Dot(x:x,y:y,label:label.words ?? "")
    }

    /// Ready to draw: a pie's slices from its labels and first series, and every count checked.
    private func checked() throws(Problem) -> ChartSpec {
        var spec = self
        switch kind {
        case .pie, .donut:
            if spec.slices.isEmpty, let first = series.first { spec.slices = zip(labels,first.values).compactMap { label,value in value.map { Slice(label:label,value:$0) } } }
            guard !spec.slices.isEmpty else { throw Problem(String(localized:"Una gráfica \(kind.rawValue) necesita «slices»: [{\"label\":…,\"value\":…}].")) }
            guard spec.slices.count <= Self.limitSlices else { throw Problem(String(localized:"Como mucho \(Self.limitSlices) porciones; junta las pequeñas en «Otros».")) }
            guard spec.slices.allSatisfy({ $0.value >= 0 }) else { throw Problem(String(localized:"Las porciones no pueden ser negativas.")) }
            guard spec.total.isFinite else { throw Problem(String(localized:"Faltan valores numéricos.")) }
            guard spec.total > 0 else { throw Problem(String(localized:"Todas las porciones valen cero.")) }
            spec.fold()
        case .stats:
            guard !figures.isEmpty else { throw Problem(String(localized:"Una gráfica stats necesita «items»: [{\"label\":…,\"value\":…}].")) }
            spec.figures = Array(figures.prefix(Self.limitFigures))
        case .scatter:
            guard series.contains(where:{ !$0.points.isEmpty }) else { throw Problem(String(localized:"Una gráfica scatter necesita «series»: [{\"name\":…,\"points\":[[x,y],…]}].")) }
            guard series.count <= Self.limitSeries else { throw Problem(String(localized:"Como mucho \(Self.limitSeries) series.")) }
            guard series.reduce(0,{ $0+$1.points.count }) <= Self.limitPoints else { throw Problem(String(localized:"Como mucho \(Self.limitPoints) puntos por serie.")) }
        case .stat:
            guard value != nil else { throw Problem(String(localized:"Una gráfica stat necesita «value», un número.")) }
            // A trend needs two points at least.
            if (series.first?.values.count { $0 != nil } ?? 0) < 2 { spec.series = [] }
        case .line, .area, .bar, .sparkline:
            guard let first = series.first else { throw Problem(String(localized:"Una gráfica \(kind.rawValue) necesita «series»: [{\"name\":…,\"values\":[…]}].")) }
            guard series.count <= Self.limitSeries else { throw Problem(String(localized:"Como mucho \(Self.limitSeries) series.")) }
            // Lists of different length: what is missing at the end is not known, and is a hole as any other.
            let count = max(labels.count,series.map(\.values.count).max() ?? 0)
            guard count > 0 else { throw Problem(String(localized:"La serie «\(first.name)» no tiene valores.")) }
            guard count <= Self.limitPoints else { throw Problem(String(localized:"Como mucho \(Self.limitPoints) puntos por serie.")) }
            guard series.contains(where:{ $0.values.contains { $0 != nil } }) else { throw Problem(String(localized:"Faltan valores numéricos.")) }
            for s in spec.series.indices { spec.series[s].values += Array(repeating:nil,count:count-spec.series[s].values.count) }
            for i in spec.labels.count..<count { spec.labels.append(String(i+1)) }
        }
        return spec
    }
    /// The smallest slices go together once there are more than can be told apart. The ones that stay keep their order.
    private mutating func fold() {
        guard slices.count > Self.parts else { return }
        let rest = { (s:Slice) in ["otros","otras","other","others","resto","其他"].contains(s.label.lowercased()) }
        // What the model already called «Otros» goes in first.
        let order = slices.indices.sorted { a,b in
            let (x,y) = (rest(slices[a]),rest(slices[b]))
            return x != y ? !x : slices[a].value != slices[b].value ? slices[a].value > slices[b].value : a < b
        }
        let small = Set(order[(Self.parts-1)...])
        folded = slices.indices.filter(small.contains).map { slices[$0] }
        slices = slices.indices.filter { !small.contains($0) }.map { slices[$0] }
        slices.append(Slice(label:String(localized:"Otros (\(folded.count))"),value:folded.reduce(0) { $0+$1.value }))
    }
    /// Whether that slice is the one of the small ones: it is drawn in grey, not as one more.
    func rest(_ i:Int) -> Bool { !folded.isEmpty && i == slices.count-1 }
    var total:Double { slices.reduce(0) { $0+$1.value } }

    /// Dates for points in time, numbers on a scale, names otherwise. Bars always go by name.
    var axis:Axis {
        guard kind != .bar, !labels.isEmpty else { return .names }
        let dates = labels.compactMap(Self.date)
        if dates.count == labels.count { return .dates(dates) }
        let numbers = labels.compactMap { Double($0.replacingOccurrences(of:",",with:".")) }
        if numbers.count == labels.count && numbers == numbers.sorted() { return .numbers(numbers) }
        return .names
    }
    private static let days:[DateFormatter] = ["yyyy-MM-dd'T'HH:mm:ssXXXXX","yyyy-MM-dd'T'HH:mm:ss","yyyy-MM-dd'T'HH:mm","yyyy-MM-dd HH:mm","yyyy-MM-dd","yyyy-MM"].map { pattern in
        let format = DateFormatter()
        format.locale = Locale(identifier:"en_US_POSIX")
        format.timeZone = .current
        format.dateFormat = pattern
        return format
    }
    static func date(_ text:String) -> Date? {
        let text = text.trimmingCharacters(in:.whitespaces)
        guard text.count >= 7, text.first?.isNumber == true, text.contains("-") else { return nil }
        for format in days { if let date = format.date(from:text) { return date } }
        return nil
    }
    /// Whether the label of a date carries an hour worth showing.
    var timed:Bool { labels.contains { $0.contains(":") } }

    /// «$1.234», «1.234 €», «82 %», «12,5 ms».
    func format(_ number:Double,short:Bool = false) -> String { Figures.shown(number,unit,short:short) }

    /// Its figures as a table, to paste them in a spreadsheet.
    var rows:[[String]] {
        let text = { (value:Double?) in value.map(Figures.written) ?? "" }, name = title ?? String(localized:"Valor")
        if !figures.isEmpty { return [["",name]]+figures.map { [$0.label,text($0.value)] } }
        if kind == .scatter { return [["",String(localized:"Serie"),xunit ?? "x",unit ?? "y"]]+series.flatMap { s in s.points.map { [$0.label,s.name,text($0.x),text($0.y)] } } }
        if !slices.isEmpty { return [["",name]]+((folded.isEmpty ? slices : slices.dropLast())+folded).map { [$0.label,text($0.value)] } }
        if series.isEmpty { return [[name,text(value)]] }
        return [[""]+series.map(\.name)]+(0..<(series.map(\.values.count).max() ?? 0)).map { i in
            [labels.indices.contains(i) ? labels[i] : String(i+1)]+series.map { text($0.values.indices.contains(i) ? $0.values[i] : nil) }
        }
    }
    /// The same, each figure with its unit, as the screen shows it.
    var dressed:[[String]] {
        let lead = lead
        return rows.enumerated().map { i,row in
            i == 0 ? row : row.enumerated().map { j,cell in
                guard j >= lead else { return cell }
                guard let number = Double(cell) else { return cell.isEmpty ? "—" : cell }
                return Figures.shown(number,kind == .scatter && j == 2 ? xunit : figures.isEmpty ? unit : figures[i-1].unit ?? unit)
            }
        }
    }
    /// How many of its columns are names.
    var lead:Int { kind == .scatter ? 2 : 1 }

    /// What the chart says, for VoiceOver.
    var summary:String {
        let name = title.map { "«\($0)»" } ?? String(localized:"sin título")
        switch kind {
        case .stats: return String(localized:"Datos \(name): ")+figures.map { "\($0.label) \(Figures.shown($0.value,$0.unit ?? unit))" }.joined(separator:", ")
        case .scatter:
            let points = series.reduce(0) { $0+$1.points.count }
            return String(localized:"Gráfica de puntos \(name), \(points) puntos")
        case .stat: return String(localized:"Dato \(name): \(format(value ?? 0))")+(delta.map { ", "+Self.change($0) } ?? "")
        case .pie, .donut:
            let total = total
            return String(localized:"Reparto \(name): ")+slices.map { "\($0.label) \(Int(($0.value/max(total,1e-12)*100).rounded())) %" }.joined(separator:", ")
        default:
            let points = labels.count
            let head = kind == .bar ? String(localized:"Gráfica de barras \(name), \(points) puntos: ") : kind == .area ? String(localized:"Gráfica de áreas \(name), \(points) puntos: ") : String(localized:"Gráfica de líneas \(name), \(points) puntos: ")
            return head+series.map { line in
                let known = line.values.compactMap { $0 }
                return String(localized:"\(line.name) de \(format(known.min() ?? 0)) a \(format(known.max() ?? 0))")
            }.joined(separator:"; ")
        }
    }
    /// «+3,5 %».
    static func change(_ delta:Double) -> String { (delta > 0 ? "+" : "")+Figures.number(delta,1)+" %" }
}

// MARK: Where it is drawn

nonisolated extension ChartSpec {
    /// Only that series, when one is asked for: the figures of the rest go, and with them their room in the axis and among the bars.
    func only(_ s:Int?) -> ChartSpec {
        guard let s else { return self }
        var spec = self
        for i in spec.series.indices where i != s { spec.series[i].values = spec.series[i].values.map { _ in nil }; spec.series[i].points = [] }
        return spec
    }
    /// The series that still have something to draw.
    var alive:[Int] { series.indices.filter { series[$0].values.contains { $0 != nil } } }
    var sideways:Bool { kind == .bar && horizontal }
    /// Whether it is drawn on axes.
    var axed:Bool { [.line,.area,.bar,.scatter].contains(kind) }

    /// Round figures for about `count` marks, and the domain they close.
    static func ticks(_ low:Double,_ high:Double,_ count:Int) -> [Double] {
        // All the same, or so nearly that no step would tell them apart.
        let least = max(abs(low),abs(high))*1e-9, (low,high) = high-low > least ? (low,high) : (low-max(1,least),high+max(1,least))
        let rough = (high-low)/Double(max(count,2)-1), power = pow(10,log10(rough).rounded(.down))
        let step = power*([1,2,2.5,5,10].first { $0*power >= rough } ?? 10)
        return (Int((low/step).rounded(.down))...Int((high/step).rounded(.up))).map { Double($0)*step }
    }
    /// Where each series starts and ends at each point, stacked or not.
    func span(_ s:Int,_ i:Int) -> (from:Double,to:Double)? {
        guard let value = series[s].values[i] else { return nil }
        guard stacked && series.count > 1 else { return (0,value) }
        let below = series[..<s].reduce(0.0) { $0+($1.values[i] ?? 0) }
        return (below,below+value)
    }
    var domain:[Double] {
        var low = Double.infinity, high = -Double.infinity
        for s in series.indices { for i in series[s].values.indices { if let (from,to) = span(s,i) { low = min(low,to); high = max(high,to); if stacked { low = min(low,from) } } } }
        if let target { low = min(low,target.value); high = max(high,target.value) }
        // A line keeps its detail; areas and bars stand on zero.
        if kind != .line { low = min(low,0); high = max(high,0) }
        guard low.isFinite, high.isFinite else { return [0,1] }
        return Self.ticks(low,high,4)
    }
    /// The stretches where a series is known: a missing value leaves a hole, for what is not known is not drawn as if it were.
    static func runs(_ values:[Double?]) -> [Range<Int>] {
        var made = [Range<Int>](), from:Int?
        for (i,value) in values.enumerated() {
            if value != nil { from = from ?? i } else if let start = from { made.append(start..<i); from = nil }
        }
        if let from { made.append(from..<values.count) }
        return made
    }
}
