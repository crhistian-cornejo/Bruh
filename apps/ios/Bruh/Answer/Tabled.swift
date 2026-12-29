import Foundation

// What a table of an answer lets one do: put its rows in order by a column, and see a mark out of a maximum as a meter. The same
// rules as the computer's (`app/src/cards/table.rs`).

nonisolated extension Piece.Table {
    /// From this many rows on there is something to put in order.
    var sortable:Bool { rows.count >= 3 }
    private func text(_ row:Int,_ column:Int) -> String { String(rows[row][column].characters).trimmingCharacters(in:.whitespaces) }

    /// The places of the rows in order of a column. What is not known stays at the end either way.
    func order(by column:Int,down:Bool) -> [Int] {
        let cells = rows.indices.map { text($0,column).lowercased() }
        let known = Tabled.sums(cells), figures = cells.map { known ? Tabled.amount($0) ?? 0 : 0 }, words = cells.map(Tabled.folded)
        return rows.indices.sorted { a,b in
            let (x,y) = (Tabled.gone(cells[a]),Tabled.gone(cells[b]))
            if x || y { return x == y ? a < b : y }
            if known ? figures[a] == figures[b] : words[a] == words[b] { return a < b }
            return (known ? figures[a] < figures[b] : words[a] < words[b]) != down
        }
    }
    /// The columns whose figures are a mark out of a maximum. «15 %» alone may be a growth or a discount, where more is not better:
    /// a percentage counts only under a title that says it is one.
    var marks:[Bool] {
        header.indices.map { column in
            let title = Tabled.folded(String(header[column].characters).lowercased())
            let cells = rows.indices.map { text($0,column) }.filter { !Tabled.gone($0) }
            return !cells.isEmpty && cells.allSatisfy { Tabled.score($0) != nil && (!$0.hasSuffix("%") || Tabled.graded(title)) }
        }
    }
    /// Its rows as they are seen, to paste them in a sheet.
    func tabbed(_ order:[Int]) -> String {
        ([header]+order.map { rows[$0] }).map { $0.map { String($0.characters).replacingOccurrences(of:"\t",with:" ").replacingOccurrences(of:"\n",with:" ") }.joined(separator:"\t") }.joined(separator:"\n")
    }
}

nonisolated enum Tabled {
    static func gone(_ cell:String) -> Bool { ["","-","—","–","n/a","N/A"].contains(cell) }
    static func folded(_ text:String) -> String { text.folding(options:.diacriticInsensitive,locale:Locale(identifier:"es")) }
    /// Whether every cell of a column is a figure that can be compared: in the same unit, for 2 GB and 900 MB are not put in
    /// order by their figures.
    static func sums(_ cells:[String]) -> Bool {
        let known = cells.filter { !gone($0) }, unit = { (cell:String) in cell.filter(\.isLetter) }
        return !known.isEmpty && known.allSatisfy { amount($0) != nil && unit($0) == unit(known[0]) }
    }
    // Read only, and made once.
    private nonisolated(unsafe) static let figure = /^[^\d+−\-]{0,4}([+−\-]?)[^\d]{0,4}(\d[\d.,\s\u{A0}]*)\s?(?:\/\s?\d+|[^\d]{0,8})$/
    private nonisolated(unsafe) static let mark = /^(\d{1,3}(?:[.,]\d+)?)\s?(?:%|\/\s?(5|10|20|100))$/
    private nonisolated(unsafe) static let titles = /avance|progres|complet|puntua|puntaje|\bnotas?\b|score|rating|valoraci|calificaci|cobertura|coverage|acierto|accuracy|calidad|quality|bateria|battery|satisfac|cumplim|进度|完成|评分/
    static func graded(_ title:String) -> Bool { title.contains(titles) }

    /// The figure of a cell as it is written: «1.234,5 €», «−3 %», «7/10».
    static func amount(_ cell:String) -> Double? {
        guard let found = cell.trimmingCharacters(in:.whitespaces).wholeMatch(of:figure) else { return nil }
        var text = String(found.2.filter { !$0.isWhitespace })
        while let last = text.last, last == "." || last == "," { text.removeLast() }
        let signs = text.count { $0 == "." || $0 == "," }, both = text.contains(".") && text.contains(","), many = signs > 1 && !both
        // One sign with three figures after it is of thousands; any other, of decimals.
        if let at = text.lastIndex(where:{ $0 == "." || $0 == "," }), both || !many && (text.distance(from:at,to:text.endIndex) != 4 || text.hasPrefix("0")) {
            text = text[..<at].filter { $0 != "." && $0 != "," }+"."+text[text.index(after:at)...]
        } else { text = text.filter { $0 != "." && $0 != "," } }
        return Double(text).map { found.1.isEmpty || found.1 == "+" ? $0 : -$0 }
    }
    /// A value with its maximum: «82 %», «7/10» or «4,5 / 5».
    static func score(_ cell:String) -> (value:Double,most:Double)? {
        guard let found = cell.trimmingCharacters(in:.whitespaces).wholeMatch(of:mark), let value = Double(found.1.replacingOccurrences(of:",",with:".")) else { return nil }
        let most = found.2.flatMap { Double($0) } ?? 100
        return value <= most ? (value,most) : nil
    }
}
