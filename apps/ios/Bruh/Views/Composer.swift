import SwiftUI

/// Where one writes, or speaks: one card that floats. It keeps the text until the computer has it.
struct Composer:View {
    let hint:String
    /// Whose draft it is: a conversation, or a new one.
    let draft:String
    /// The conversation it writes to; empty for a new one.
    var talk = ""
    var working = false
    /// In the foot of the lists: one line while nobody touches it, and with no glass of its own, for the foot is already its card.
    var docked = false
    var stop:(() -> Void)?
    /// The project a new conversation starts in; nil when it is not a new one.
    var project:Binding<String>?
    /// The model chosen for a new conversation; nil is the computer's.
    var engine:Binding<Engine?> = .constant(nil)
    /// The words being answered, over the field.
    var quote:Binding<Cite?> = .constant(nil)
    /// Where the words are on the screen, so that they can leave from there.
    var field:(CGRect) -> Void = { _ in }
    var focus:(Bool) -> Void = { _ in }
    /// Counts the times something else was touched: each one puts the keyboard away.
    var hush = 0
    /// The voice that is being heard, for whoever looks at the user meanwhile.
    var hears:(Hearing?) -> Void = { _ in }
    let send:(String,Cite?) async -> Bool
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var busy = false
    @State private var dictation = Dictation()
    @State private var writing = false
    @State private var cursor = 0
    /// The files the computer found for what is written after «@», and those already picked.
    @State private var files = [String]()
    @State private var looking = false
    @State private var picked = [String]()
    @ScaledMetric(relativeTo:.body) private var grow = 1.0

    private var text:String { get { store.drafts[draft,default:""] } nonmutating set { store.drafts[draft] = newValue } }
    private var empty:Bool { text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty }
    /// With its controls in sight, under the words.
    private var open:Bool { !docked || writing || dictation.on }
    /// What is round behind a sign: over the black of the foot, white alone, with no tint of the landscape.
    private var disc:Color { docked ? Color(day:0xEBEBED,night:0x242424) : .soft }
    private var stopping:Bool { working && empty && !dictation.on && stop != nil }
    private var side:CGFloat { 44*min(grow,1.4) }
    private var token:Token? { writing && store.editable ? Token(text,cursor:cursor) : nil }
    private var projects:[Project] { store.room?.projects ?? [] }
    private var chosenProject:Project? { projects.first { $0.id == project?.wrappedValue } }

    /// What gets painted in the field.
    private var marks:[String] {
        (store.skills ?? []).map { "/"+$0.name }+store.agents.map { "@"+$0.name }+(store.setup?.connectors ?? []).map { "@"+$0 }+picked
    }
    private var found:[Suggestion] {
        guard let token else { return [] }
        if token.kind == "/" {
            return (store.skills ?? []).compactMap { skill in closeness(skill.name,token.query).map { (skill,$0) } }
                .sorted { ($0.1,$0.0.name) < ($1.1,$1.0.name) }.prefix(30)
                .map { Suggestion(sign:.symbol("wand.and.stars"),title:$0.0.name,detail:$0.0.detail,insert:"/"+$0.0.name) }
        }
        var all = store.agents.compactMap { agent in closeness(agent.name,token.query) == nil ? nil : Suggestion(sign:.agent(agent.colors,client:agent.client),title:agent.name,detail:String(localized:"Agente · \(agent.model)"),insert:"@"+agent.name) }
        all += (store.setup?.connectors ?? []).filter { closeness($0,token.query) != nil }.map { Suggestion(sign:.app($0),title:$0,detail:String(localized:"Conector"),insert:"@"+$0) }
        all += files.map { path in
            let parts = path.split(separator:"/")
            return Suggestion(sign:.symbol("doc.text"),title:String(parts.last ?? ""),detail:parts.dropLast().joined(separator:"/"),insert:path.contains(" ") ? "@\"\(path)\"" : "@"+path)
        }
        return all
    }

    var body:some View {
        VStack(alignment:.leading,spacing:0) {
            if let token, !(token.kind == "@" && found.isEmpty && !looking) {
                SuggestionList(title:token.kind == "/" ? String(localized:"Skills") : String(localized:"Mencionar"),found:found,loading:token.kind == "/" ? store.skills == nil : looking,pick:pick)
                    .transition(.opacity.combined(with:.offset(y:12)))
            }
            if let said = quote.wrappedValue {
                HStack(spacing:10) {
                    Capsule().fill(Color.ink).frame(width:2.5,height:26)
                    VStack(alignment:.leading,spacing:0) {
                        Text(authorShown(said.author)).font(.caption.weight(.semibold))
                        Text(said.text).font(.footnote).foregroundStyle(Color.ink2).lineLimit(1)
                    }
                    .accessibilityElement(children:.combine).accessibilityLabel("Respondes a \(authorShown(said.author)): \(said.text)")
                    Spacer(minLength:0)
                    Button { quote.wrappedValue = nil } label: { Image(systemName:"xmark").font(.caption.weight(.semibold)).foregroundStyle(Color.ink2).frame(width:36,height:36).contentShape(.circle) }
                        .buttonStyle(Press()).accessibilityLabel("Quitar la cita")
                }
                .padding(.leading,18).padding(.trailing,8).padding(.top,6)
                .transition(.opacity.combined(with:.offset(y:10)))
            }
            // The words on top and what is chosen under them, as on the computer: who answers is always in sight.
            VStack(spacing:0) {
                // Whatever comes and goes around them, the words are always the same view: another one would lose the keyboard.
                HStack(alignment:.center,spacing:8) {
                    if !open { extras.transition(.opacity) }
                    words.padding(.horizontal,open ? 14 : 0).padding(.top,open ? 4 : 0)
                    if !open {
                        if empty { mic.transition(.opacity) } else { main.transition(.opacity) }
                    }
                }
                if dictation.on { voice.transition(.opacity) }
                else if open {
                    HStack(spacing:2) {
                        extras
                        // A row of controls: its words grow with the system's text only as far as they still fit side by side.
                        HStack(spacing:6) { chips }.dynamicTypeSize(...DynamicTypeSize.xLarge).layoutPriority(1)
                        Spacer(minLength:0)
                        mic
                        main
                    }
                }
            }
            // The field shrinks when it empties: its buttons move with the card, not after it.
            .geometryGroup().padding(docked ? 0 : 5)
        }
        // Glass that answers to touch keeps for itself the taps on a menu laid over it: the card stays still.
        .modifier(Glazed(on:!docked))
        .overlay { if dictation.on && !docked { VoiceGlow(meter:dictation.meter,radius:Radius.field+2).transition(.opacity) } }
        .animation(reduced ? nil : .snap,value:dictation.on)
        .animation(reduced ? nil : .snap,value:open)
        .animation(reduced ? nil : .snap,value:quote.wrappedValue)
        .animation(reduced ? nil : .snap,value:token?.kind)
        .onChange(of:dictation.words) { _,words in if dictation.on { text = words; cursor = (words as NSString).length } }
        .onChange(of:dictation.problem) { _,why in if let why { store.notice = why } }
        .onChange(of:writing) { focus(writing) }
        .onChange(of:hush) { writing = false }
        .onChange(of:dictation.on) { _,on in hears(on ? dictation.meter : nil) }
        .onChange(of:quote.wrappedValue) { _,said in if said != nil { writing = true } }
        // Asked for the first time they are needed.
        .onChange(of:token?.kind) { _,kind in
            if kind == "/" && store.skills == nil { Task { await store.loadSkills() } }
            if kind == "@" && store.setup == nil { Task { await store.loadSetup() } }
        }
        .task(id:token.flatMap { $0.kind == "@" ? (project?.wrappedValue ?? "")+"\n"+$0.query : nil }) {
            guard let token, token.kind == "@" else { files = []; looking = false; return }
            looking = true
            // Not one call for each letter.
            try? await Task.sleep(for:.milliseconds(180))
            if Task.isCancelled { return }
            let found = await store.files(talk:talk,project:project?.wrappedValue ?? "",matching:token.query)
            if !Task.isCancelled { files = Array(found.prefix(20)); looking = false }
        }
        .task(id:store.editable) { if store.editable && store.setup == nil { await store.loadSetup() } }
        .onAppear { cursor = (text as NSString).length }
        #if DEBUG
        .task { if Demo.open("voz") { try? await Task.sleep(for:.seconds(2)); await dictation.pretend() } }
        .task { if let typed = ProcessInfo.processInfo.environment["BRUH_TYPE"] { try? await Task.sleep(for:.seconds(2)); text = ""; write(typed) } }
        #endif
        .onDisappear { dictation.stop(); focus(false) }
        .sensoryFeedback(.selection,trigger:project?.wrappedValue)
    }

    private var words:some View {
        Field(text:Binding { text } set: { text = $0 },cursor:$cursor,writing:$writing,placeholder:dictation.on ? String(localized:"Te escucho…") : hint,marks:marks,lines:open ? 6 : 1,faint:docked ? UIColor(Color(day:0x6C6C73,night:0x98989F)) : .placeholderText)
            .onGeometryChange(for:CGRect.self) { $0.frame(in:.global) } action: { field($0) }
    }
    /// While one dictates: throw it away, the voice, leave it written or send it, as on the computer.
    private var voice:some View {
        HStack(spacing:8) {
            round("xmark","Descartar") { text = dictation.before; dictation.stop() }
            VoiceWave(meter:dictation.meter)
            round("checkmark","Escribirlo en el mensaje") { dictation.stop(); cursor = (text as NSString).length }
            Button { go() } label: {
                Image(systemName:"arrow.up").font(.system(size:17,weight:.bold)).foregroundStyle(empty ? Color.ink3 : .onAccent)
                    .frame(width:side-6,height:side-6).background(empty ? disc : .accent,in:.circle).frame(width:side,height:side).contentShape(.circle)
            }
            .buttonStyle(Press(scale:0.86)).disabled(empty || busy || store.reach != .here).accessibilityLabel("Enviar")
        }
    }
    private func round(_ symbol:String,_ name:LocalizedStringKey,run:@escaping () -> Void) -> some View {
        Button { run(); Haptics.play(.select) } label: {
            Image(systemName:symbol).font(.system(size:15,weight:.semibold)).foregroundStyle(Color.ink).frame(width:side-6,height:side-6).background(disc,in:.circle).frame(width:side,height:side).contentShape(.circle)
        }
        .buttonStyle(Press()).accessibilityLabel(name)
    }
    private var mic:some View {
        Button { talkAloud() } label: {
            Image(systemName:"mic").font(.system(size:18,weight:.medium)).frame(width:side-6,height:side-6).background(open ? .clear : disc,in:.circle)
                .frame(width:open ? side-4 : side,height:side).contentShape(.circle)
        }
        .buttonStyle(Press()).accessibilityLabel("Dictar")
    }

    // MARK: What is chosen

    /// The project it goes to and who answers.
    @ViewBuilder private var chips:some View {
        if let project {
            Menu {
                Picker("Proyecto",selection:project) {
                    Label("Sin proyecto",systemImage:"tray").tag("")
                    ForEach(projects) { Label($0.name,systemImage:"folder").tag($0.id) }
                }
                .pickerStyle(.inline)
            } label: { chip(chosenProject == nil ? "tray" : "folder.fill",chosenProject?.name ?? String(localized:"Sin proyecto")) }
            .menuOrder(.fixed).accessibilityLabel("Proyecto").accessibilityValue(chosenProject?.name ?? String(localized:"Sin proyecto"))
        }
        ModelPill(talk:talk,draft:engine,working:working).layoutPriority(1)
    }
    private func chip(_ symbol:String,_ name:String) -> some View {
        let icon = Image(systemName:symbol).font(.system(size:12,weight:.medium)).contentTransition(.symbolEffect(.replace))
        // Whole or not at all: a name cut to nothing says less than its folder alone.
        return ViewThatFits(in:.horizontal) {
            HStack(spacing:5) { icon; Text(name).font(.footnote.weight(.semibold)).lineLimit(1).contentTransition(.opacity) }
            HStack(spacing:5) { icon; Text(name).font(.footnote.weight(.semibold)).lineLimit(1).frame(minWidth:40,maxWidth:120) }
            icon
        }
        .foregroundStyle(Color.ink).padding(.horizontal,10).frame(height:34).background(Color.primary.opacity(0.07),in:.capsule)
        .frame(height:44).contentShape(.rect)
        .animation(reduced ? nil : .snap,value:name)
    }

    /// What can be put in the field without typing it.
    private var extras:some View {
        Menu {
            if store.editable {
                Button("Skills",systemImage:"wand.and.stars") { begin("/") }
                Button("Mencionar",systemImage:"at") { begin("@") }
            }
            Section("Pide que te enseñe") {
                Button("Sitios en un mapa",systemImage:"map") { write(String(localized:"Busca sitios para cenar cerca y enséñamelos en un mapa")) }
                Button("Cifras en una gráfica",systemImage:"chart.bar") { write(String(localized:"Resume mis cifras del mes en una gráfica")) }
                Button("Un plan con horas",systemImage:"list.bullet.rectangle") { write(String(localized:"Arma un itinerario para el sábado, con horas")) }
            }
            Button("Pegar",systemImage:"doc.on.clipboard") { if let found = UIPasteboard.general.string { write(found) } }
        } label: {
            // In a circle as large as the one that sends, so that both ends of the row weigh the same.
            Image(systemName:"plus").font(.system(size:18,weight:.medium)).foregroundStyle(Color.ink)
                .frame(width:side-6,height:side-6).background(disc,in:.circle).frame(width:side,height:side).contentShape(.circle)
        }
        .menuOrder(.fixed).accessibilityLabel("Añadir")
    }

    /// Send, which turns into stop while there is work and nothing written.
    private var main:some View {
        let live = stopping || (!empty && !busy && store.reach == .here)
        return Button { if stopping { stop?(); Haptics.play(.lift) } else { go() } } label: {
            Image(systemName:stopping ? "stop.fill" : "arrow.up").font(.system(size:stopping ? 13 : 17,weight:.bold)).contentTransition(.symbolEffect(.replace))
                .foregroundStyle(live ? Color.onAccent : .ink3)
                .frame(width:side-6,height:side-6).background(live ? Color.accent : disc,in:.circle)
                .scaleEffect(live ? 1 : 0.94).frame(width:side,height:side).contentShape(.circle)
        }
        .buttonStyle(Press(scale:0.86)).disabled(!live).animation(.press,value:live).animation(.snap,value:stopping).geometryGroup()
        .accessibilityLabel(stopping ? "Parar" : "Enviar")
    }

    // MARK: Doing

    private func pick(_ one:Suggestion) {
        guard let token else { return }
        if one.insert.hasPrefix("@") { picked.append(one.insert) }
        text = (text as NSString).replacingCharacters(in:token.range,with:one.insert+" ")
        cursor = token.range.location+(one.insert as NSString).length+1
        files = []
        Haptics.play(.select)
    }
    private func begin(_ sign:String) {
        let space = text.isEmpty || text.hasSuffix(" ") ? "" : " "
        text += space+sign
        cursor = (text as NSString).length
        writing = true
    }
    private func write(_ words:String) { text = empty ? words : text+" "+words; cursor = (text as NSString).length; writing = true }
    private func talkAloud() {
        if dictation.on { dictation.stop() } else { writing = false; Task { await dictation.start(after:text) } }
        Haptics.play(.select)
    }
    private func go() {
        dictation.stop()
        let words = text.trimmingCharacters(in:.whitespacesAndNewlines), said = quote.wrappedValue
        busy = true
        // It leaves the field at once; if the computer does not take it, it comes back.
        text = ""; cursor = 0; quote.wrappedValue = nil
        // Said: the room of the keyboard is for the answer.
        writing = false
        Task {
            if !(await send(words,said)) { text = words; cursor = (words as NSString).length; quote.wrappedValue = said }
            busy = false
        }
    }
}

private struct Glazed:ViewModifier {
    let on:Bool
    func body(content:Content) -> some View {
        if on { content.floating(RoundedRectangle(cornerRadius:Radius.field+2,style:.continuous),interactive:false,shadow:1.4) } else { content }
    }
}
