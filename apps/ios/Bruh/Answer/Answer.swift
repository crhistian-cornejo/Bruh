import Foundation

// An answer cut into the pieces the screen draws: the Markdown a model writes and the named blocks of `Blocks.swift`.
// No interface here, so `check.sh` can try it on the Mac. It runs once per text, never per frame.

/// Where a `file://` link points inside a document. The phone cannot open it; it says where it comes from.
nonisolated struct Citation:Hashable, Sendable {
    let file:String, page:Int?, sheet:String?, cell:String?, find:String?
    init?(_ url:URL) {
        guard url.scheme == "file" else { return nil }
        var values = [String:String]()
        for pair in (url.fragment(percentEncoded:true) ?? "").split(separator:"&") {
            let parts = pair.split(separator:"=",maxSplits:1).map(String.init)
            if parts.count == 2 { values[parts[0]] = parts[1].removingPercentEncoding ?? parts[1] }
        }
        file = url.lastPathComponent; page = values["page"].flatMap(Int.init); sheet = values["sheet"]; cell = values["cell"]; find = values["find"]
    }
    var place:String {
        if let page { return String(localized:"página \(page)") }
        return [sheet.map { String(localized:"hoja \($0)") },cell.map { String(localized:"celda \($0)") }].compactMap { $0 }.joined(separator:", ")
    }
}

nonisolated enum Piece:Hashable, Sendable {
    nonisolated struct Entry:Hashable, Sendable {
        let depth:Int
        /// «•», «3.» or, in a task list, whether it is done.
        let marker:String, done:Bool?
        var text:AttributedString
    }
    nonisolated enum Align:Sendable { case leading, center, trailing }
    nonisolated struct Table:Hashable, Sendable {
        let header:[AttributedString], align:[Align], rows:[[AttributedString]]
        /// The longest cell of each column, to give it a width before drawing it.
        let longest:[Int]
    }
    case words(AttributedString)
    case heading(Int,AttributedString)
    case list([Entry])
    case quote([Piece])
    case code(language:String,text:String)
    case table(Table)
    /// A picture from the web, on a line of its own.
    case picture(url:URL,alt:String)
    case rule
    case chart(ChartSpec)
    case places(Places)
    case cards(Cards)
    case timeline(Timeline)
    case weather(Weather)
    case ask(Form)
    /// A process or a conversation written as Mermaid: what draws it is in the link, and without it its code is shown.
    case diagram(String)
    /// A block still being written.
    case pending(name:String)
    case broken(name:String,why:String,code:String)
}

nonisolated enum Answer {
    static let blocks = ["chart","places","cards","timeline","weather","ask"]

    /// `writing` is true for the live draft: there an unclosed block is on its way, not broken.
    static func read(_ text:String,writing:Bool = false) -> [Piece] {
        read(text.replacingOccurrences(of:"\r\n",with:"\n").split(separator:"\n",omittingEmptySubsequences:false).map(String.init),writing:writing,depth:0)
    }
    /// `![words](https://…)` and nothing else on the line.
    private static func picture(_ line:String) -> (url:URL,alt:String)? {
        guard line.hasPrefix("!["), line.hasSuffix(")"), let cut = line.range(of:"](") else { return nil }
        let inside = line[cut.upperBound..<line.index(before:line.endIndex)]
        // A title after the address is left aside.
        guard let address = inside.split(separator:" ").first.map(String.init), address.hasPrefix("https://"), !address.contains(")"), let url = URL(string:address) else { return nil }
        return (url,String(line[line.index(line.startIndex,offsetBy:2)..<cut.lowerBound]))
    }
    private static func read(_ lines:[String],writing:Bool,depth:Int) -> [Piece] {
        var pieces = [Piece](), paragraph = [String](), at = 0
        func close() {
            let joined = paragraph.joined(separator:"\n").trimmingCharacters(in:.whitespacesAndNewlines)
            if !joined.isEmpty { pieces.append(.words(inline(joined))) }
            paragraph = []
        }
        while at < lines.count {
            let line = lines[at], bare = line.trimmingCharacters(in:.whitespaces)
            if let fence = fence(bare) {
                close()
                at += 1
                var body = [String](), closed = false
                while at < lines.count {
                    let end = lines[at].trimmingCharacters(in:.whitespaces)
                    if end.hasPrefix(fence.mark) && end.allSatisfy({ $0 == fence.mark.first }) { closed = true; at += 1; break }
                    // Inside an indented fence the same indentation is not part of the code.
                    var kept = Substring(lines[at]); var spare = line.prefix { $0 == " " }.count
                    while spare > 0 && kept.first == " " { kept = kept.dropFirst(); spare -= 1 }
                    body.append(String(kept)); at += 1
                }
                pieces.append(block(fence.language,body.joined(separator:"\n"),closed:closed,writing:writing))
                continue
            }
            if bare.isEmpty { close(); at += 1; continue }
            if let found = picture(bare) { close(); pieces.append(.picture(url:found.url,alt:found.alt)); at += 1; continue }
            if let title = heading(bare) { close(); pieces.append(.heading(title.level,inline(title.text))); at += 1; continue }
            if bare.count >= 3, let mark = bare.first, "-*_".contains(mark), bare.allSatisfy({ $0 == mark || $0 == " " }), bare.count(where:{ $0 == mark }) >= 3 { close(); pieces.append(.rule); at += 1; continue }
            if bare.hasPrefix(">") && depth < 3 {
                close()
                var inner = [String]()
                while at < lines.count {
                    let next = lines[at].trimmingCharacters(in:.whitespaces)
                    guard next.hasPrefix(">") else { break }
                    inner.append(String(next.dropFirst().drop { $0 == " " })); at += 1
                }
                pieces.append(.quote(read(inner,writing:writing,depth:depth+1)))
                continue
            }
            if bare.contains("|"), at+1 < lines.count, let align = delimiter(lines[at+1]), cells(bare).count == align.count {
                close()
                let header = cells(bare)
                var rows = [[String]](), longest = header.map { plain($0).count }
                at += 2
                while at < lines.count {
                    let next = lines[at].trimmingCharacters(in:.whitespaces)
                    guard !next.isEmpty, next.contains("|") else { break }
                    var row = cells(next)
                    row = Array((row+Array(repeating:"",count:align.count)).prefix(align.count))
                    for (column,cell) in row.enumerated() { longest[column] = max(longest[column],plain(cell).count) }
                    rows.append(row); at += 1
                }
                pieces.append(.table(.init(header:header.map(inline),align:align,rows:rows.map { $0.map(inline) },longest:longest)))
                continue
            }
            if item(line) != nil {
                close()
                var entries = [(indent:Int,marker:String,done:Bool?,text:String)]()
                while at < lines.count {
                    let next = lines[at], trimmed = next.trimmingCharacters(in:.whitespaces)
                    if let found = item(next) { entries.append(found); at += 1; continue }
                    if trimmed.isEmpty {
                        // A blank line between two items does not start another list.
                        if at+1 < lines.count, item(lines[at+1]) != nil { at += 1; continue }
                        break
                    }
                    guard next.hasPrefix("  "), fence(trimmed) == nil else { break }
                    entries[entries.count-1].text += "\n"+trimmed; at += 1
                }
                var levels = [Int]()
                pieces.append(.list(entries.map { entry in
                    while let last = levels.last, entry.indent < last { levels.removeLast() }
                    if levels.last.map({ entry.indent > $0 }) ?? true { levels.append(entry.indent) }
                    return .init(depth:min(levels.count-1,4),marker:entry.marker,done:entry.done,text:inline(entry.text))
                }))
                continue
            }
            paragraph.append(line); at += 1
        }
        close()
        return pieces
    }

    private static func fence(_ bare:String) -> (mark:String,language:String)? {
        guard let first = bare.first, first == "`" || first == "~" else { return nil }
        let mark = bare.prefix { $0 == first }
        guard mark.count >= 3 else { return nil }
        let rest = bare.dropFirst(mark.count).trimmingCharacters(in:.whitespaces)
        // ```like this``` on one line is inline code, not a fence.
        if first == "`" && rest.contains("`") { return nil }
        return (String(mark),rest.split(separator:" ").first.map(String.init) ?? "")
    }
    private static func block(_ language:String,_ body:String,closed:Bool,writing:Bool) -> Piece {
        let name = language.lowercased()
        if name == "mermaid" { return !closed && writing ? .pending(name:name) : .diagram(body) }
        guard blocks.contains(name) else { return .code(language:language,text:body) }
        if !closed { return writing ? .pending(name:name) : .broken(name:name,why:String(localized:"El bloque no se cerró."),code:body) }
        do {
            switch name {
            case "chart":
                switch ChartSpec.read(body) {
                case .success(let spec): return .chart(spec)
                case .failure(let problem): return .broken(name:name,why:problem.errorDescription ?? String(localized:"No se puede dibujar."),code:body)
                }
            case "places": return .places(try BlockReader.places(body))
            case "cards": return .cards(try BlockReader.cards(body))
            case "timeline": return .timeline(try BlockReader.timeline(body))
            case "weather": return .weather(try BlockReader.weather(body))
            default: return .ask(try BlockReader.form(body))
            }
        } catch { return .broken(name:name,why:(error as? BlockReader.Problem)?.why ?? String(localized:"No se puede dibujar."),code:body) }
    }
    private static func heading(_ bare:String) -> (level:Int,text:String)? {
        let level = bare.prefix { $0 == "#" }.count
        guard (1...6).contains(level), bare.dropFirst(level).first == " " else { return nil }
        return (level,bare.dropFirst(level).trimmingCharacters(in:.whitespaces))
    }
    private static func item(_ line:String) -> (indent:Int,marker:String,done:Bool?,text:String)? {
        let indent = line.prefix { $0 == " " || $0 == "\t" }.reduce(0) { $0+($1 == "\t" ? 4 : 1) }
        var rest = Substring(line).drop { $0 == " " || $0 == "\t" }
        var marker = "•"
        if let first = rest.first, "-*+".contains(first) { rest = rest.dropFirst() }
        else {
            let digits = rest.prefix { $0.isASCII && $0.isNumber }
            guard (1...4).contains(digits.count), let after = rest.dropFirst(digits.count).first, after == "." || after == ")" else { return nil }
            marker = digits+"."; rest = rest.dropFirst(digits.count+1)
        }
        guard rest.first == " " else { return nil }
        rest = rest.drop { $0 == " " }
        var done:Bool?
        for (box,state) in [("[ ] ",false),("[x] ",true),("[X] ",true)] where rest.hasPrefix(box) { done = state; rest = rest.dropFirst(4) }
        return (indent,marker,done,String(rest))
    }
    /// The cells of a row; `\|` is a bar inside a cell.
    private static func cells(_ line:String) -> [String] {
        var bare = line.trimmingCharacters(in:.whitespaces).replacingOccurrences(of:"\\|",with:"\u{1}")
        if bare.hasPrefix("|") { bare.removeFirst() }
        if bare.hasSuffix("|") { bare.removeLast() }
        return bare.split(separator:"|",omittingEmptySubsequences:false).map { $0.trimmingCharacters(in:.whitespaces).replacingOccurrences(of:"\u{1}",with:"|") }
    }
    private static func delimiter(_ line:String) -> [Piece.Align]? {
        guard line.contains("-"), line.contains("|") else { return nil }
        let found = cells(line)
        guard found.allSatisfy({ cell in cell.contains("-") && cell.allSatisfy { "-: ".contains($0) } }) else { return nil }
        return found.map { $0.hasSuffix(":") ? ($0.hasPrefix(":") ? .center : .trailing) : .leading }
    }
    private static func plain(_ cell:String) -> String { String(inline(cell).characters) }

    /// Bold, italics, code and links inside a line. Links that are neither `https` nor a citation lose their target.
    static func inline(_ text:String) -> AttributedString {
        guard var made = try? AttributedString(markdown:text,options:.init(interpretedSyntax:.inlineOnlyPreservingWhitespace,failurePolicy:.returnPartiallyParsedIfPossible)) else { return AttributedString(text) }
        let links = made.runs.compactMap { run in run.link.map { (run.range,$0) } }
        // From the end: putting air around a citation moves everything after it.
        for (range,url) in links.reversed() {
            if url.scheme == "file" {
                // Narrow no-break spaces: the chip never leaves a sliver of itself at the end of a line.
                var label = AttributedString("\u{202F}")
                label.append(AttributedString(made[range])); label.append(AttributedString("\u{202F}"))
                label.link = url
                made.replaceSubrange(range,with:label)
            } else if url.scheme?.lowercased() != "https" { made[range].link = nil }
        }
        return made
    }
}
