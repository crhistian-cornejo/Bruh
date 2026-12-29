import SwiftUI

/// Where «+N −M» is read: a tap opens what changed, when the computer can tell. With one from before it stays a figure.
struct ChangesButton<Content:View>:View {
    let talk:String, item:String
    @ViewBuilder let content:(Bool) -> Content
    @Environment(Store.self) private var store
    @State private var open = false
    var body:some View {
        if store.reviews {
            Button { Haptics.play(.tap); open = true } label: { content(true).frame(minHeight:44).contentShape(.rect) }
                .buttonStyle(Press()).accessibilityHint("Ver los cambios")
                .sheet(isPresented:$open) { ChangesSheet(talk:talk,item:item) }
                #if DEBUG
                .task { if talk == "tienda" && item == "t2" && (Demo.open("changes") || Demo.open("diff")) { try? await Task.sleep(for:.seconds(2)); open = true } }
                #endif
        } else { content(false) }
    }
}

/// The files an answer changed; without an item, those of the last answer.
struct ChangesSheet:View {
    let talk:String, item:String
    @Environment(\.dismiss) private var dismiss
    @State private var path = [ChangedFile]()
    var body:some View {
        NavigationStack(path:$path) {
            ScrollView {
                ChangesList(talk:talk,item:item) { found in
                    #if DEBUG
                    if Demo.open("diff"), let first = found.files.first { try? await Task.sleep(for:.seconds(1)); path = [first] }
                    #endif
                }
            }
            .background { Ground(reading:true) }
            .navigationTitle("Cambios").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement:.confirmationAction) { Button("Listo") { dismiss() } } }
            .navigationDestination(for:ChangedFile.self) { DiffView(talk:talk,item:item,file:$0) }
        }
        // Back and «Listo» in the ink of the text, not in blue.
        .tint(Color.ink)
    }
}

/// The list itself, inside whatever navigation holds it: each file opens its lines.
struct ChangesList:View {
    let talk:String, item:String
    var loaded:(ChangedFiles) async -> Void = { _ in }
    @Environment(Store.self) private var store
    @State private var told:ChangedFiles?
    @State private var failed = false
    @Environment(\.dynamicTypeSize) private var type
    var body:some View {
        Group {
            if let told { list(told) }
            else if failed { Missed { await load() } }
            else { Spinner().padding(.top,80).frame(maxWidth:.infinity) }
        }
        .task { await load() }
    }
    private func load() async {
        failed = false
        let found = await store.changes(talk:talk,item:item)
        withAnimation(.calm) { (told,failed) = (found,found == nil) }
        if let found { await loaded(found) }
    }
    private func list(_ told:ChangedFiles) -> some View {
        LazyVStack(alignment:.leading,spacing:0) {
            HStack(spacing:8) {
                let count = told.files.count+told.more
                Text("\(count) archivos")
                Counts(added:told.files.reduce(0) { $0+$1.added },removed:told.files.reduce(0) { $0+$1.removed })
            }
            .font(.footnote.weight(.medium)).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.bottom,6).accessibilityElement(children:.combine)
            if told.undone { note(String(localized:"Estos cambios se deshicieron en el ordenador.")) }
            ForEach(told.files) { file in
                NavigationLink(value:file) { row(file) }.buttonStyle(RowPress())
            }
            if told.more > 0 { note(String(localized:"Y \(told.more) archivos más, en el ordenador.")) }
        }
        .padding(.horizontal,12).padding(.vertical,8)
    }
    private func note(_ text:String) -> some View { Text(text).font(.footnote).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,8) }
    private func row(_ file:ChangedFile) -> some View {
        let parts = file.path.split(separator:"/")
        let name = String(parts.last ?? ""), folder = parts.dropLast().joined(separator:"/")
        let state = file.kind == "A" ? String(localized:"Nuevo") : file.kind == "D" ? String(localized:"Borrado") : ""
        let under = [state,folder].filter { !$0.isEmpty }.joined(separator:" · ")
        // With large text the figures go under the name: beside it, the name was cut to a few letters.
        let stacked = type >= .xxLarge
        let counts = Counts(added:file.added,removed:file.removed).font(.footnote.weight(.medium))
        return HStack(spacing:12) {
            LanguageMark(path:file.path)
            VStack(alignment:.leading,spacing:2) {
                Text(name).strikethrough(file.kind == "D").lineLimit(1).truncationMode(.middle)
                if !under.isEmpty { Text(under).font(.caption).foregroundStyle(Color.ink2).lineLimit(1).truncationMode(.head) }
                if stacked { counts }
            }
            Spacer(minLength:8)
            if !stacked { counts.layoutPriority(1) }
            Image(systemName:"chevron.right").font(.caption.weight(.semibold)).foregroundStyle(Color.ink3)
        }
        .foregroundStyle(Color.ink).padding(.horizontal,8).padding(.vertical,8).frame(minHeight:52).contentShape(.rect)
        .accessibilityElement(children:.combine).accessibilityLabel(Text("\(name), \(state) \(folder), \(file.added) líneas nuevas y \(file.removed) quitadas"))
    }
}

/// «+N −M» in the computer's green and red.
struct Counts:View {
    let added:Int, removed:Int
    var body:some View {
        HStack(spacing:5) {
            Text("+\(added)").foregroundStyle(Color.good)
            Text("−\(removed)").foregroundStyle(Color.bad)
        }
        .monospacedDigit().lineLimit(1).fixedSize()
    }
}

struct Missed:View {
    let again:() async -> Void
    var body:some View {
        VStack(spacing:12) {
            Text("No pude leerlo. Mira que el ordenador siga a mano.").font(.subheadline).foregroundStyle(Color.ink2).multilineTextAlignment(.center)
            Button("Reintentar") { Task { await again() } }.buttonStyle(Pill())
        }
        .padding(.horizontal,40).padding(.top,60).frame(maxWidth:.infinity)
    }
}

/// One file: its lines with their numbers, the computer's colours, and what was left out folded.
struct DiffView:View {
    let talk:String, item:String
    let file:ChangedFile
    @Environment(Store.self) private var store
    @AppStorage("diff.wrap") private var wrap = false
    @State private var lines:[Line]?
    @State private var longer = false
    @State private var note = ""
    @State private var whole = false
    @State private var failed = false
    /// The first of the lines a tap unfolded, so that the whole file opens where the finger was.
    @State private var reveal = 0
    @ScaledMetric(relativeTo:.footnote) private var size = 13.0

    private struct Line:Identifiable {
        let id:Int, row:DiffRow, text:AttributedString
        /// Lines left out before a gap.
        var hidden = 0
    }

    private var name:String { String(file.path.split(separator:"/").last ?? "") }
    /// The width of one letter of the code, all the same.
    private var letter:CGFloat { ("0" as NSString).size(withAttributes:[.font:UIFont.monospacedSystemFont(ofSize:size,weight:.regular)]).width }

    var body:some View {
        GeometryReader { room in
            if let lines {
                // Room for the longest number and, without wrapping, for the longest line.
                let digits = CGFloat(String(lines.map { max($0.row.old,$0.row.new) }.max() ?? 1).count)*letter
                let longest = CGFloat(lines.filter { $0.row.kind != 3 }.map { columns($0.row.text) }.max() ?? 0)*letter
                if wrap { page(lines,digits:digits,width:room.size.width) }
                else { ScrollView(.horizontal) { page(lines,digits:digits,width:max(room.size.width,digits+letter+longest+44)) } }
            } else if failed { Missed { await load() } }
            else { Spinner().padding(.top,80).frame(maxWidth:.infinity) }
        }
        .background(Color.paper)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement:.principal) {
                VStack(spacing:0) {
                    Text(name).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle)
                    Counts(added:file.added,removed:file.removed).font(.caption2.weight(.medium))
                }
            }
            ToolbarItem(placement:.topBarTrailing) {
                Button { wrap.toggle(); Haptics.play(.select) } label: { Image(systemName:wrap ? "arrow.left.and.right" : "arrow.turn.down.left") }
                    .accessibilityLabel(wrap ? String(localized:"No ajustar las líneas") : String(localized:"Ajustar las líneas"))
            }
        }
        .task { await load() }
    }
    private func columns(_ text:String) -> Int { text.unicodeScalars.reduce(0) { $0+($1.value < 0x1100 ? 1 : 2) } }

    private func page(_ lines:[Line],digits:CGFloat,width:CGFloat) -> some View {
        ScrollViewReader { reader in
            ScrollView(.vertical) {
                LazyVStack(alignment:.leading,spacing:0) {
                    ForEach(lines) { line in
                        if line.row.kind == 3 { gap(line) } else { code(line,digits:digits) }
                    }
                    if !note.isEmpty { quiet(note) }
                    if longer { quiet(String(localized:"El archivo sigue: el resto, en el ordenador.")) }
                }
                .padding(.vertical,6).frame(width:width,alignment:.leading)
            }
            .onChange(of:lines.count) {
                // Under the first few lines the unfolded ones start at the top anyway.
                if reveal > 8, let line = lines.first(where:{ $0.row.new >= reveal }) { reader.scrollTo(line.id,anchor:UnitPoint(x:0,y:0.2)) }
            }
        }
        .frame(width:width)
        .font(.system(size:size,design:.monospaced))
    }
    private func quiet(_ text:String) -> some View {
        Text(text).font(.footnote).foregroundStyle(Color.ink2).fixedSize(horizontal:false,vertical:true).padding(16).modifier(Pinned())
    }
    private func code(_ line:Line,digits:CGFloat) -> some View {
        let row = line.row
        let tint:Color? = row.kind == 1 ? .good : row.kind == 2 ? .bad : nil
        return HStack(alignment:.top,spacing:0) {
            HStack(spacing:4) {
                Text(verbatim:String(row.kind == 2 ? row.old : row.new)).foregroundStyle(tint ?? Color.ink3).frame(width:digits,alignment:.trailing)
                Text(row.kind == 1 ? "+" : row.kind == 2 ? "−" : " ").foregroundStyle(tint ?? Color.ink3).frame(width:letter)
            }
            .padding(.leading,8).padding(.trailing,6).padding(.vertical,1.5)
            .frame(maxHeight:.infinity,alignment:.top)
            // Solid under the numbers: the code goes under them when it is moved sideways.
            .background { ZStack { Color.paper; tint?.opacity(0.11) } }
            .overlay(alignment:.leading) { if let tint { tint.opacity(0.8).frame(width:3) } }
            .modifier(Pinned()).zIndex(1)
            Text(line.text).textSelection(.enabled).fixedSize(horizontal:!wrap,vertical:true).padding(.vertical,1.5).padding(.trailing,12)
                .frame(maxWidth:.infinity,alignment:.leading)
        }
        .fixedSize(horizontal:false,vertical:true)
        .background(tint?.opacity(0.11) ?? .clear)
        .accessibilityElement(children:.ignore)
        .accessibilityLabel("\(row.kind == 1 ? String(localized:"Añadida") : row.kind == 2 ? String(localized:"Quitada") : String(localized:"Línea")) \(row.kind == 2 ? row.old : row.new): \(row.text)")
    }
    private func gap(_ line:Line) -> some View {
        let words = [line.hidden == 0 ? "" : String(localized:"\(line.hidden) líneas sin cambios"),line.row.text.trimmingCharacters(in:.whitespaces)].filter { !$0.isEmpty }.joined(separator:"  ·  ")
        return Button { reveal = line.row.new-line.hidden; whole = true; Task { await load() } } label: {
            HStack(spacing:8) {
                if line.hidden > 0 { Image(systemName:"arrow.up.and.down").font(.caption2.weight(.semibold)) }
                Text(words.isEmpty ? "···" : words).font(.caption).lineLimit(1)
            }
            .foregroundStyle(Color.ink2).padding(.horizontal,12).modifier(Pinned())
            .frame(maxWidth:.infinity,minHeight:line.hidden > 0 ? 44 : 30,alignment:.leading).background(Color.ink.opacity(0.04)).contentShape(.rect)
        }
        .buttonStyle(.plain).disabled(line.hidden == 0).accessibilityHint(line.hidden > 0 ? String(localized:"Ver el archivo completo") : "")
    }

    private func load() async {
        failed = false
        guard let diff = await store.diff(talk:talk,item:item,path:file.path,whole:whole) else { failed = lines == nil; return }
        let rows = diff.rows, path = file.path, drawn = Paint.shared.drawn
        // Off the thread of the screen: a long file has many lines to colour.
        let spans = await Task.detached { Wire.ink(rows:rows,path:path) }.value
        var made = [Line](), last = 0
        for (at,row) in diff.rows.enumerated() {
            let tint:Color? = row.kind == 1 ? .good : row.kind == 2 ? .bad : nil
            var line = Line(id:at,row:row,text:Painted.paint(row.text,row.kind == 3 || at >= spans.count ? [] : spans[at],mark:row.mark,tint:tint,drawn:drawn))
            if row.kind == 3 { line.hidden = max(0,row.new-last-1) } else if row.new > 0 { last = row.new }
            made.append(line)
        }
        withAnimation(.calm) { (lines,longer,note) = (made,diff.longer,diff.note) }
    }
}
/// Stays at the left edge while the code moves sideways.
private struct Pinned:ViewModifier {
    func body(content:Content) -> some View {
        // How far the horizontal scroll has gone, told by where this row's own left edge is inside it.
        content.visualEffect { view,place in view.offset(x:max(0,-place.frame(in:.scrollView(axis:.horizontal)).minX)) }
    }
}
