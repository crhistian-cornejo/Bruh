import QuickLook
import SwiftUI
import UIKit

/// What the sheet of the work opens on: a conversation and, when it is asked from a message, that answer.
struct WorkAt:Identifiable {
    let talk:String, item:String
    var id:String { talk+"/"+item }
}

/// Equal for the same conversation, so that the messages are not drawn again each time their chat is.
struct ShowWork:Equatable {
    let talk:String
    let show:(String) -> Void
    static func == (a:ShowWork,b:ShowWork) -> Bool { a.talk == b.talk }
    func callAsFunction(_ item:String) { show(item) }
}

extension EnvironmentValues {
    /// Opens what was done to answer a message. Nil with a computer that cannot tell it.
    @Entry var showWork:ShowWork?
}

/// What was done on the computer: the steps, what the terminal said, what changed and what was handed over.
struct WorkSheet:View {
    let at:WorkAt
    /// Where the composer keeps what is being written, to ask about a command.
    let draft:String
    @Environment(Store.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var work:Work?
    @State private var failed = false
    @State private var tab = Tab.steps
    @State private var path = [ChangedFile]()
    /// The ones a touch turned from how they start.
    @State private var turned = Set<Int>()
    @AppStorage("work.wrap") private var wrap = true
    @State private var shown:URL?
    @State private var fetching:String?
    enum Tab:Hashable { case steps, terminal, changes, files }

    private var working:Bool { store.talk(at.talk)?.status == .working }
    private var commands:[(Int,WorkStep)] { (work?.steps ?? []).enumerated().filter { $0.element.kind == "command" }.map { ($0.offset,$0.element) } }

    var body:some View {
        NavigationStack(path:$path) {
            ScrollView {
                VStack(alignment:.leading,spacing:10) {
                    if let work { content(work) }
                    else if failed { Missed { await load() } }
                    else { Spinner().padding(.top,80).frame(maxWidth:.infinity) }
                }
                .padding(.horizontal,16).padding(.top,4).padding(.bottom,24)
            }
            .background { Ground(reading:true) }
            .safeAreaBar(edge:.top) {
                Picker("Vista",selection:$tab) {
                    Text("Pasos").tag(Tab.steps)
                    Text("Terminal").tag(Tab.terminal)
                    Text("Cambios").tag(Tab.changes)
                    Text("Archivos").tag(Tab.files)
                }
                .pickerStyle(.segmented).padding(.horizontal,16).padding(.bottom,8)
            }
            .navigationTitle("Actividad").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement:.confirmationAction) { Button("Listo") { dismiss() } } }
            .navigationDestination(for:ChangedFile.self) { DiffView(talk:at.talk,item:work?.changed ?? "",file:$0) }
        }
        .tint(Color.ink)
        .quickLookPreview($shown)
        .onChange(of:shown) { old,new in
            if old != nil, new == nil, let ext = old?.pathExtension.lowercased(), Self.isPlayable(ext) { MediaSession.end() }
        }
        .overlay(alignment:.bottom) { NoticeView(edge:.bottom) }
        // Asked again and again while it works, and once more when it ends.
        .task(id:working) {
            repeat {
                await load()
                try? await Task.sleep(for:.seconds(1.5))
            } while working && !Task.isCancelled
        }
        .onDisappear { try? FileManager.default.removeItem(at:Self.folder) }
    }

    private func load() async {
        guard let found = await store.work(talk:at.talk,item:at.item) else { failed = work == nil; return }
        if work == nil {
            tab = found.steps.contains { $0.kind == "command" } ? .terminal : .steps
            #if DEBUG
            if Demo.open("steps-tab") { tab = .steps }
            if Demo.open("files-tab") { tab = .files }
            if Demo.open("changes-tab") { tab = .changes }
            #endif
        }
        (work,failed) = (found,false)
    }

    @ViewBuilder private func content(_ work:Work) -> some View {
        switch tab {
        case .steps:
            if work.steps.isEmpty { nothing("Todavía no hay pasos.") }
            else {
                older(work)
                ForEach(Array(work.steps.enumerated()),id:\.offset) { index,step in row(index,step) }
            }
        case .terminal:
            if commands.isEmpty { nothing("No ha ejecutado comandos.") }
            else {
                older(work)
                // The last one and what failed start open: it is what one comes to read.
                ForEach(commands,id:\.0) { index,step in terminal(index,step,open:(index == commands.last?.0 || step.failed) != turned.contains(index)) }
            }
        case .changes:
            if work.changed.isEmpty || !store.reviews { nothing("No ha cambiado archivos.") }
            else { ChangesList(talk:at.talk,item:work.changed).id(work.changed).padding(.horizontal,-12) }
        case .files:
            if work.files.isEmpty { nothing("No ha entregado archivos.") }
            else { ForEach(work.files) { file($0) } }
        }
    }
    private func nothing(_ text:LocalizedStringKey) -> some View {
        Text(text).font(.subheadline).foregroundStyle(Color.ink2).frame(maxWidth:.infinity).padding(.top,70)
    }
    @ViewBuilder private func older(_ work:Work) -> some View {
        if work.more > 0 { Text("Antes hubo \(work.more) pasos más: están en el ordenador.").font(.footnote).foregroundStyle(Color.ink2).padding(.horizontal,6) }
    }

    // MARK: Steps

    private static func symbol(_ kind:String) -> String {
        switch kind { case "command": "terminal"; case "edit": "pencil.line"; case "thinking", "note": "text.bubble"; default: "wrench.adjustable" }
    }
    private func toggle(_ index:Int) {
        withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .snap) { if turned.remove(index) == nil { turned.insert(index) } }
        Haptics.play(.select)
    }
    private func row(_ index:Int,_ step:WorkStep) -> some View {
        let more = step.hidden || !step.detail.isEmpty || !step.output.isEmpty, open = turned.contains(index)
        return VStack(alignment:.leading,spacing:8) {
            Button { toggle(index) } label: {
                HStack(spacing:12) {
                    Image(systemName:Self.symbol(step.kind)).frame(width:24).foregroundStyle(Color.ink2)
                    Text(step.title).font(.subheadline).foregroundStyle(Color.ink).multilineTextAlignment(.leading).lineLimit(open ? nil : 2)
                    Spacer(minLength:8)
                    if step.running { Spinner(size:14) }
                    else if step.failed { Text("falló").font(.caption.weight(.medium)).foregroundStyle(Color.bad) }
                    if more { Image(systemName:"chevron.right").font(.caption2.weight(.semibold)).foregroundStyle(Color.ink3).rotationEffect(.degrees(open ? 90 : 0)) }
                }
                .frame(minHeight:44).contentShape(.rect)
            }
            .buttonStyle(.plain).disabled(!more).accessibilityValue(open ? String(localized:"abierto") : "")
            if open {
                if step.hidden { quiet(String(localized:"Puede haber claves: míralo en el ordenador.")) }
                else {
                    let text = [step.detail,step.output].filter { !$0.isEmpty }.joined(separator:"\n\n")
                    Text(verbatim:text).font(step.kind == "thinking" || step.kind == "note" ? .footnote : .system(.caption,design:.monospaced))
                        .foregroundStyle(Color.ink).textSelection(.enabled)
                        .frame(maxWidth:.infinity,alignment:.leading).padding(12).background(Color.soft,in:.rect(cornerRadius:Radius.inner,style:.continuous))
                }
            }
        }
        .padding(.horizontal,6)
    }
    private func quiet(_ text:String) -> some View { Text(text).font(.footnote).foregroundStyle(Color.ink2).padding(.horizontal,6) }

    // MARK: Terminal

    private static let ground = Color(day:0x1C1B19,night:0x161618), words = Color(day:0xE6E1D8,night:0xE6E1D8), faint = Color(day:0x9D978C,night:0x8E8E95)

    private func terminal(_ index:Int,_ step:WorkStep,open:Bool) -> some View {
        let command = step.hidden ? step.title : step.detail.isEmpty ? step.title : step.detail
        let said = step.hidden ? String(localized:"Puede haber claves: míralo en el ordenador.")
            : !step.output.isEmpty ? step.output
            // What a command says arrives when it ends, not line by line.
            : step.running ? String(localized:"La salida llega cuando termine.") : String(localized:"Sin salida.")
        return VStack(alignment:.leading,spacing:10) {
            Button { toggle(index) } label: {
                HStack(alignment:.firstTextBaseline,spacing:8) {
                    Text(verbatim:"$").foregroundStyle(Self.faint)
                    Text(verbatim:command).lineLimit(open ? 6 : 1).truncationMode(.tail).multilineTextAlignment(.leading)
                    Spacer(minLength:6)
                    if step.running { Text("en marcha").foregroundStyle(Self.faint) }
                    else if step.failed { Text("falló").foregroundStyle(Color(day:0xFF8F85,night:0xFF8F85)) }
                    Image(systemName:"chevron.right").font(.caption2.weight(.semibold)).foregroundStyle(Self.faint).rotationEffect(.degrees(open ? 90 : 0))
                }
                .font(.system(.footnote,design:.monospaced).weight(.medium)).foregroundStyle(Self.words).frame(minHeight:26).contentShape(.rect)
            }
            .buttonStyle(.plain).accessibilityValue(open ? String(localized:"abierto") : String(localized:"plegado"))
            if open {
                let text = Text(verbatim:said).font(.system(.caption,design:.monospaced)).foregroundStyle(Self.words.opacity(0.86)).textSelection(.enabled).lineSpacing(2)
                if wrap { text.frame(maxWidth:.infinity,alignment:.leading) }
                else { ScrollView(.horizontal) { text.fixedSize(horizontal:true,vertical:false) }.scrollIndicators(.hidden) }
                if !step.hidden {
                    // They go to a second line with large text, never off the card.
                    ViewThatFits(in:.horizontal) {
                        HStack(spacing:6) { actions(step,command) }
                        VStack(alignment:.leading,spacing:6) { actions(step,command) }
                    }
                }
            }
        }
        .padding(14).frame(maxWidth:.infinity,alignment:.leading).background(Self.ground,in:.rect(cornerRadius:Radius.inner+4,style:.continuous))
    }
    @ViewBuilder private func actions(_ step:WorkStep,_ command:String) -> some View {
        chip("Copiar") {
            UIPasteboard.general.string = step.output.isEmpty ? command : "$ \(command)\n\(step.output)"
            store.toast = String(localized:"Copiado"); Sounds.shared.play(.copy)
        }
        chip(wrap ? "No ajustar" : "Ajustar líneas") { wrap.toggle() }
        chip("Preguntar por esto") {
            let first = command.split(whereSeparator:\.isNewline).first.map(String.init) ?? command
            let about = String(localized:"Sobre `\(String(first.prefix(80)))`: ")
            let old = store.drafts[draft,default:""]
            store.drafts[draft] = old.isEmpty ? about : old+"\n"+about
            dismiss()
        }
    }
    private func chip(_ name:LocalizedStringKey,run:@escaping () -> Void) -> some View {
        Button { Haptics.play(.tap); run() } label: {
            Text(name).font(.caption.weight(.medium)).lineLimit(1).fixedSize().foregroundStyle(Self.words)
                .padding(.horizontal,12).frame(minHeight:34).background(Color.white.opacity(0.1),in:.capsule).contentShape(.capsule)
        }
        .buttonStyle(Press())
    }

    // MARK: Files

    private static var folder:URL { URL.temporaryDirectory.appending(path:"hechos",directoryHint:.isDirectory) }

    private func file(_ made:Made) -> some View {
        Button { Task { await open(made) } } label: {
            HStack(spacing:12) {
                LanguageMark(path:made.name)
                VStack(alignment:.leading,spacing:1) {
                    Text(verbatim:made.name).lineLimit(1).truncationMode(.middle)
                    Text(Int64(made.size),format:.byteCount(style:.file)).font(.caption).foregroundStyle(Color.ink2)
                }
                Spacer(minLength:8)
                if fetching == made.id { Spinner(size:16) } else { Image(systemName:"chevron.right").font(.caption.weight(.semibold)).foregroundStyle(Color.ink3) }
            }
            .foregroundStyle(Color.ink).padding(.horizontal,6).padding(.vertical,8).frame(minHeight:52).contentShape(.rect)
        }
        .buttonStyle(RowPress()).disabled(fetching != nil)
    }
    private func open(_ made:Made) async {
        fetching = made.id
        defer { fetching = nil }
        guard let data = await store.file(talk:at.talk,made) else { return }
        // Only the name, whatever came: it is written inside our own folder.
        let name = (made.name as NSString).lastPathComponent
        let inside = Self.folder.appending(path:"\(made.item)-\(made.index)".replacing("/",with:"-"),directoryHint:.isDirectory)
        do {
            guard !name.isEmpty, name != "..", name != "." else { return }
            try FileManager.default.createDirectory(at:inside,withIntermediateDirectories:true)
            let url = inside.appending(path:name)
            try data.write(to:url,options:[.atomic,.completeFileProtection])
            let ext = url.pathExtension.lowercased()
            if Self.isPlayable(ext) { MediaSession.begin(movie:Self.isMovie(ext)) }
            shown = url
        } catch { store.notice = error.localizedDescription }
    }
    private static func isMovie(_ ext:String) -> Bool { ["mp4","mov","m4v","avi","mkv","webm","mpg","mpeg","wmv"].contains(ext) }
    private static func isPlayable(_ ext:String) -> Bool { isMovie(ext) || ["mp3","m4a","wav","aac","flac","aif","aiff","caf","ogg","opus","wma"].contains(ext) }
}
