import SwiftUI

/// The first place: the day at a glance, who works for the user, the folders and every conversation, those that wait first.
struct HomeView:View {
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    @State private var searching = false
    @State private var search = ""
    @State private var shown = 30
    /// The side of the marks inside the paragraph of the day, which grows with its text.
    @ScaledMetric(relativeTo:.callout) private var mark = 16.0
    /// What the list is narrowed to: a folder, or what was put away.
    @State private var filter = Filter.all
    /// And to one of the three tiles, while it is lit.
    @State private var only:Only?
    @FocusState private var typing:Bool
    @State private var editing:Editing?
    /// All the agents, and not only the first ones.
    @State private var crowd = false
    @Namespace private var glass
    @Environment(\.accessibilityReduceMotion) private var reduced
    enum Filter:Hashable { case all, done, auto, archived, project(String) }
    enum Only:Hashable, CaseIterable { case needs, working, ready }

    var body:some View {
        list.sheet(item:$editing) { AgentEditor(id:$0.id) }
    }
    private var list:some View {
        Screen { top } content: {
            if store.room == nil { Waiting() }
            else if searching && !search.isEmpty { results }
            else {
                greeting
                team
                tiles
                day
                chips
                if filter == .all && store.talks.isEmpty && store.agents.isEmpty { nothing } else { threads }
            }
        }
        // A folder that goes takes its filter with it.
        .onChange(of:store.room?.projects.map(\.name)) { _,names in if case .project(let name) = filter, names?.contains(name) != true { filter = .all } }
        // And so does the last one an automation opened, or a computer that keeps none.
        .onChange(of:automates) { _,some in if filter == .auto && !some { filter = .all } }
        .onChange(of:store.stores) { _,able in if filter == .archived && !able { filter = .all } }
        .onChange(of:filter) { shown = 30; nav.folder = folder }
        .onChange(of:typing) { nav.searching = typing }
        .onChange(of:store.order) { shown = 30 }
        #if DEBUG
        .task { if Demo.open("tile") { try? await Task.sleep(for:.seconds(2)); only = .needs } }
        .task { if Demo.open("archived") { try? await Task.sleep(for:.seconds(2)); filter = .archived } }
        .task { if Demo.open("automations") { try? await Task.sleep(for:.seconds(2)); filter = .auto } }
        .task { for one in Shelf.Order.allCases where Demo.open("by-"+one.rawValue) { store.order = one } }
        .task { if Demo.open("folder") { try? await Task.sleep(for:.seconds(2)); filter = .project("tienda-web") } }
        #endif
    }

    @ViewBuilder private var day:some View { if let today = store.room?.today, today.sent > 0 { recap(today) } }

    // MARK: Top

    /// The chosen folder, where a new conversation starts.
    private var folder:String {
        guard case .project(let name) = filter else { return "" }
        return store.room?.projects.first { $0.name == name }?.id ?? ""
    }
    private var top:some View {
        GlassEffectContainer(spacing:12) {
            HStack(spacing:10) {
                if searching {
                    HStack(spacing:10) {
                        Image(systemName:"magnifyingglass").foregroundStyle(Color.ink2)
                        TextField("Buscar",text:$search).focused($typing).submitLabel(.search).autocorrectionDisabled()
                    }
                    .padding(.horizontal,16).frame(height:46).floating(.capsule).glassEffectID("search",in:glass)
                    Orbit(symbol:"xmark",name:"Cerrar la búsqueda") { toggle() }
                } else {
                    Orbit(symbol:"gearshape",name:"Ajustes") { nav.settings = true }.accessibilityValue(LineBadge.words(store))
                    Spacer()
                    Orbit(symbol:"magnifyingglass",name:"Buscar") { toggle() }.glassEffectID("search",in:glass)
                }
            }
        }
        // Over the glass and not on the button: inside the container it was drawn under it, with half of it showing.
        .overlay(alignment:.topLeading) { if !searching && store.reach.lost { LineBadge().offset(x:30,y:30).transition(.scale) } }
    }
    private func toggle() {
        withAnimation(reduced ? nil : .snap) { searching.toggle() }
        if searching { typing = true } else { search = "" }
    }

    // MARK: The day

    private var greeting:some View {
        let now = Date.now, hour = Calendar.current.component(.hour,from:now)
        let hello = hour >= 5 && hour < 12 ? String(localized:"Buenos días") : hour >= 12 && hour < 19 ? String(localized:"Buenas tardes") : String(localized:"Buenas noches")
        let date = now.formatted(.dateTime.weekday(.wide).day().month(.wide))
        let under = date.prefix(1).localizedUppercase+date.dropFirst()+(store.reach == .here ? "" : " · "+LineBadge.words(store))
        return VStack(alignment:.leading,spacing:6) {
            // Two tones of one sentence: who arrives, and what he is here for.
            VStack(alignment:.leading,spacing:0) {
                Text(hello+",").foregroundStyle(Color.ink)
                Text("¿en qué te ayudo?").foregroundStyle(Color.ink2)
            }
                .font(.system(.largeTitle).weight(.medium)).tracking(-0.8)
            Text(under).font(.subheadline).foregroundStyle(Color.ink2).contentTransition(.opacity)
        }
        .padding(.horizontal,8).padding(.top,6).accessibilityElement(children:.combine).accessibilityAddTraits(.isHeader)
    }
    private var tiles:some View {
        HStack(spacing:8) {
            ForEach(Only.allCases,id:\.self) { one in tile(one) }
        }
        .padding(.horizontal,4).dynamicTypeSize(...DynamicTypeSize.accessibility1)
    }
    private func tile(_ one:Only) -> some View {
        let count = kept(one).count+(one == .ready ? 0 : agents(one).count), lit = only == one
        let name:LocalizedStringKey = one == .needs ? "Te esperan" : one == .working ? "Trabajando" : "Por revisar"
        return Button { withAnimation(reduced ? nil : .snap) { only = lit ? nil : one }; Haptics.play(.select) } label: {
            VStack(alignment:.leading,spacing:4) {
                HStack {
                    Group {
                        if one == .working && count > 0 { Spinner(size:17) }
                        else { Image(systemName:one == .needs ? "hand.raised" : one == .working ? "circle.dashed" : "checkmark.circle") }
                    }
                    .font(.system(size:17,weight:.medium)).frame(height:20)
                    Spacer(minLength:4)
                    Text("\(count)").font(.figure(20)).contentTransition(.numericText(value:Double(count)))
                }
                Text(name).font(.footnote.weight(.medium)).lineLimit(1).minimumScaleFactor(0.75)
            }
            // With nothing in it, it steps back.
            .foregroundStyle(lit ? Color.paper : count == 0 ? .ink2 : .ink)
            .padding(.horizontal,12).padding(.vertical,10).frame(maxWidth:.infinity,alignment:.leading)
            .background(lit ? Color.ink : Color.slab,in:.rect(cornerRadius:20,style:.continuous))
            .contentShape(.rect)
        }
        .buttonStyle(Press(scale:0.96)).accessibilityElement(children:.combine).accessibilityAddTraits(lit ? .isSelected : [])
    }
    /// The day told in a paragraph: the words step back, and the figures and names stand out in the ink.
    private func recap(_ today:Day) -> some View {
        told(today,drawn:true).font(.callout).lineSpacing(4).foregroundStyle(Color.ink2)
            // Aloud without its drawings: the system reads the folder as «Transferir».
            .accessibilityLabel(told(today,drawn:false))
            .frame(maxWidth:.infinity,alignment:.leading).padding(.horizontal,8).padding(.top,-10)
    }
    private func told(_ today:Day,drawn:Bool) -> Text {
        func stands(_ text:Text) -> Text { text.fontWeight(.semibold).foregroundStyle(Color.ink) }
        /// A name with its drawing before it, which never part at the end of a line.
        func named(_ drawing:Image?,_ name:String) -> Text {
            stands(drawing.map { Text("\($0)\u{00A0}\(name)") } ?? Text(verbatim:name))
        }
        let folder = named(drawn ? Image(systemName:"folder") : nil,today.project)
        let model = stands((drawn ? Marks.menu(today.client,size:mark) : nil).map { Text("\(Text(Image(uiImage:$0)).baselineOffset(-mark*0.18))\u{00A0}\(today.model)") } ?? Text(verbatim:today.model))
        let time = stands(Text(verbatim:Duration.seconds(today.seconds).formatted(.units(allowed:[.hours,.minutes,.seconds],width:.narrow))))
        var told = [Text("Hoy enviaste \(stands(Text("\(today.sent) mensajes"))) en \(stands(Text("\(today.talks) chats"))).")]
        switch (today.project.isEmpty,today.model.isEmpty) {
        case (false,false): told.append(Text("La mayoría fue a \(folder), con \(model) haciendo el trabajo."))
        case (false,true): told.append(Text("La mayoría fue a \(folder)."))
        case (true,false): told.append(Text("El trabajo lo hizo sobre todo \(model)."))
        case (true,true): break
        }
        if today.seconds > 0 { told.append(Text("Tus agentes trabajaron \(time).")) }
        return told.dropFirst().reduce(told[0]) { Text("\($0) \($1)") }
    }

    // MARK: Who and where

    /// Only when the computer has agents, or takes new ones. They are in their box and they look over its edge.
    @ViewBuilder private var team:some View {
        if !store.agents.isEmpty || store.editable {
            let order:[Status] = [.needs,.working,.ready,.idle]
            let sorted = order.flatMap { one in store.agents.filter { $0.status == one } }, few = crowd || sorted.count <= 4 ? sorted : Array(sorted.prefix(3))
            VStack(alignment:.leading,spacing:0) {
                HStack {
                    Text("Agentes").font(.headline).accessibilityAddTraits(.isHeader)
                    Spacer()
                    if store.editable {
                        Button { editing = Editing(id:"") } label: { Image(systemName:"plus").font(.system(size:16,weight:.medium)).foregroundStyle(Color.ink).frame(width:44,height:44).contentShape(.circle) }
                            .buttonStyle(Press()).accessibilityLabel("Nuevo agente")
                    }
                }
                .padding(.leading,10).frame(minHeight:48)
                ForEach(few) { agent in
                    if agent.id != few.first?.id { Rectangle().fill(Color.line).frame(height:0.5).padding(.leading,66).padding(.trailing,10) }
                    AgentLine(agent:agent)
                        // Holding it shows who it is, as resting the pointer does on the computer.
                        .contextMenu {
                            Button("Abrir el chat",systemImage:"bubble.left") { nav.open(.talk(agent.id)) }
                            if store.editable { Button("Editar",systemImage:"slider.horizontal.3") { editing = Editing(id:agent.id) } }
                        } preview: {
                            AgentCard(agent:agent,named:true).padding(18).frame(width:300).background(Color.surface).environment(store)
                        }
                }
                if sorted.count > 4 {
                    Button { withAnimation(reduced ? nil : .snap) { crowd.toggle() }; Haptics.play(.tap) } label: {
                        HStack(spacing:8) {
                            if crowd { Text("Ver menos") } else { Text("Ver \(sorted.count-few.count) más") }
                            Image(systemName:"chevron.down").font(.caption.weight(.semibold)).rotationEffect(.degrees(crowd ? 180 : 0))
                        }
                        .font(.subheadline.weight(.medium)).foregroundStyle(Color.ink2).frame(maxWidth:.infinity,minHeight:44).contentShape(.rect)
                    }
                    .buttonStyle(RowPress())
                }
                if sorted.isEmpty {
                    Button { editing = Editing(id:"") } label: { Row(title:String(localized:"Nuevo agente")) { Image(systemName:"plus") } }.buttonStyle(RowPress())
                }
            }
            .padding(.horizontal,8).padding(.bottom,8)
            .background(Color.slab,in:.rect(cornerRadius:28,style:.continuous))
            // Sitting on the edge, drawn over it.
            .overlay(alignment:.topTrailing) {
                HStack(alignment:.bottom,spacing:4) {
                    ForEach(sorted.prefix(4)) { AgentHead(colors:$0.colors,size:40,working:$0.status == .working) }
                }
                .padding(.trailing,24).alignmentGuide(.top) { $0[.bottom]-5 }
            }
            .padding(.top,24)
        }
    }
    /// How the list goes, and the folders in a row that slides, each with its sign; what was put away goes at the end.
    @ViewBuilder private var chips:some View {
        let projects = store.room?.projects ?? [], done = store.talks.contains(where:\.done)
        if !store.talks.isEmpty || !projects.isEmpty || store.stores || automates {
            ScrollView(.horizontal) {
                HStack(spacing:8) {
                    if !store.talks.isEmpty { sorter }
                    chip(.all,"square.grid.2x2",String(localized:"Todo"))
                    // They are not said twice: in their boxes, only the one that is open goes on here.
                    ForEach(projects.filter { store.order != .project || filter == .project($0.name) }) { project in
                        chip(.project(project.name),"folder",project.name)
                            .modifier(ProjectActions(project:project,count:store.talks.count { $0.project == project.name },swipes:false) { nav.open(.new(project:project.id)) })
                    }
                    if automates { chip(.auto,"calendar.badge.clock",String(localized:"Automatizaciones")) }
                    if done { chip(.done,"checkmark.circle",String(localized:"Hechas")) }
                    if store.stores { chip(.archived,"archivebox",String(localized:"Archivadas")) }
                }
                .padding(.horizontal,4)
            }
            .scrollIndicators(.hidden).scrollClipDisabled().padding(.bottom,-10)
        }
    }
    /// The four ways of the list. Only its sign, so that the folders stay in sight.
    private var sorter:some View {
        @Bindable var store = store
        return Menu {
            Picker("Ordenar",selection:$store.order.animation(reduced ? nil : .snap)) {
                ForEach(Shelf.Order.allCases,id:\.self) { one in Label { Text(one.name) } icon: { Image(systemName:one.symbol) }.tag(one) }
            }
        } label: {
            Image(systemName:"arrow.up.arrow.down").imageScale(.small).font(.subheadline.weight(.medium)).foregroundStyle(Color.ink)
                .frame(width:44,height:38).background(Color.slab,in:.capsule).contentShape(.rect)
        }
        .tint(Color.ink).buttonStyle(Press(scale:0.95)).accessibilityLabel("Ordenar conversaciones").accessibilityValue(Text(store.order.name))
        .sensoryFeedback(.selection,trigger:store.order)
    }
    private func chip(_ one:Filter,_ symbol:String,_ name:String) -> some View {
        let lit = filter == one
        return Button { withAnimation(reduced ? nil : .snap) { filter = one; only = nil }; Haptics.play(.select) } label: {
            HStack(spacing:6) {
                Image(systemName:symbol).symbolVariant(lit ? .fill : .none).imageScale(.small)
                Text(verbatim:name).lineLimit(1)
            }
            .font(.subheadline.weight(.medium)).foregroundStyle(lit ? Color.paper : .ink)
            .padding(.horizontal,14).frame(minHeight:38).background(lit ? Color.ink : Color.slab,in:.capsule)
            .contentShape(.contextMenuPreview,Capsule()).contentShape(.rect)
        }
        .buttonStyle(Press(scale:0.95)).accessibilityAddTraits(lit ? .isSelected : [])
    }

    // MARK: Conversations

    private var narrowed:[Talk] {
        let all = store.talks.sorted { $0.at > $1.at }
        switch filter {
        case .all: return all.filter { !$0.done }
        case .done: return all.filter(\.done)
        case .auto: return all.filter(\.auto)
        case .archived: return []
        case .project(let name): return all.filter { $0.project == name && !$0.done }
        }
    }
    private func kept(_ one:Only) -> [Talk] {
        narrowed.filter {
            switch one {
            case .needs: $0.status == .needs
            case .working: $0.status == .working
            case .ready: $0.unread && $0.status != .needs && $0.status != .working
            }
        }
    }
    /// The agents that are at that; they are of no folder.
    private func agents(_ one:Only) -> [Agent] {
        guard filter == .all, one != .ready else { return [] }
        return store.agents.filter { $0.status == (one == .needs ? .needs : .working) }
    }
    private var nothing:some View {
        Empty(title:String(localized:"Nada todavía"),text:String(localized:"Escribe una tarea y empiezo en tu ordenador.")) { Button("Nueva tarea") { nav.open(.new(project:"")) }.buttonStyle(Pill(filled:true)) }.padding(.top,30)
    }
    private func quiet(_ text:LocalizedStringKey) -> some View {
        Text(text).font(.subheadline).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,10)
    }
    /// There is some automation, or something one of them left.
    private var automates:Bool { store.room?.automations.isEmpty == false || store.talks.contains(where:\.auto) }
    /// What starts by itself, which is only looked at, and the conversations it opened.
    @ViewBuilder private var automated:some View {
        let all = store.room?.automations ?? [], talks = narrowed
        if !all.isEmpty {
            Fold("Programadas") {
                ForEach(all) { AutomationRow(automation:$0) }
                Text("Se crean y se cambian en tu ordenador.").font(.footnote).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,6)
            }
        }
        if !talks.isEmpty { Fold("Conversaciones que abrieron") { first(talks) } }
    }
    /// The first ones, and the way to more.
    @ViewBuilder private func first(_ talks:[Talk]) -> some View {
        rows(Array(talks.prefix(shown)))
        if talks.count > shown { Button("Ver más") { withAnimation(.calm) { shown += 30 } }.buttonStyle(Pill()).padding(.top,10) }
    }
    private func rows(_ talks:[Talk]) -> some View { ForEach(talks) { TalkRow(talk:$0,detail:true) } }
    @ViewBuilder private var threads:some View {
        if let only {
            let talks = kept(only), team = agents(only)
            VStack(alignment:.leading,spacing:2) {
                ForEach(team) { AgentRow(agent:$0) }
                rows(talks)
                if talks.isEmpty && team.isEmpty { quiet("Nada por aquí.") }
            }
        } else if filter == .auto {
            automated
        } else if filter == .done {
            let all = narrowed
            VStack(alignment:.leading,spacing:2) { first(all) }
        } else if filter == .archived {
            Archived(shown:$shown)
        } else {
            // Inside a folder, by folder is what there already was.
            let order = store.order == .project && filter != .all ? .recent : store.order
            let pinned = narrowed.filter { store.pins.contains($0.id) }
            let rest = narrowed.filter { !store.pins.contains($0.id) }
            if !pinned.isEmpty { Fold("Fijados") { rows(pinned) } }
            if order == .project {
                // Each folder in a box of its own, and what belongs to none in the last one.
                VStack(spacing:Space.gap) {
                    ForEach(Shelf.ordered(rest,by:.project)) { shelf in
                        FolderBox(name:shelf.project,project:store.room?.projects.first { $0.name == shelf.project },talks:shelf.talks,total:store.talks.count { $0.project == shelf.project })
                    }
                }
            } else {
                ForEach(Shelf.ordered(rest,by:order)) { shelf in Fold(shelf.title) { first(shelf.talks) } }
            }
            if narrowed.isEmpty {
                if case .project = filter {
                    VStack(alignment:.leading,spacing:8) {
                        quiet("Nada en esta carpeta.")
                        Button("Nueva en esta carpeta") { nav.open(.new(project:folder)) }.buttonStyle(Pill(filled:true)).padding(.horizontal,8)
                    }
                } else if !store.talks.isEmpty { quiet("Todo está hecho") }
            }
        }
    }
    @ViewBuilder private var results:some View {
        let shelves = Shelf.of(store.talks,search:search)
        let found = store.agents.filter { agent in search.split(separator:" ").allSatisfy { word in [agent.name,agent.role].contains { $0.range(of:word,options:[.caseInsensitive,.diacriticInsensitive]) != nil } } }
        if !found.isEmpty { Fold("Agentes") { ForEach(found) { AgentRow(agent:$0) } } }
        ForEach(shelves) { shelf in Fold(shelf.title) { ForEach(shelf.talks) { TalkRow(talk:$0) } } }
        if shelves.isEmpty && found.isEmpty { Empty(mood:.unsure,title:String(localized:"Nada con «\(search)»"),text:String(localized:"Prueba con otra palabra.")).padding(.top,60) }
    }
    /// One face for each folder, and its own for what has none.
    static func seed(_ talk:Talk) -> String { talk.project.isEmpty ? talk.id : talk.project }
}

/// A folder with its conversations, or the chats of none: its name folds it, the plus starts another one there, and only the
/// first few are shown until it is asked for the rest.
private struct FolderBox:View {
    let name:String?
    /// A folder that left the list still has its conversations, and nothing new starts there.
    let project:Project?
    let talks:[Talk]
    /// All it has, also the done ones: what goes if it is erased.
    let total:Int
    @AppStorage private var folded:Bool
    @State private var whole = false
    @Environment(Nav.self) private var nav
    @Environment(\.accessibilityReduceMotion) private var reduced
    init(name:String?,project:Project?,talks:[Talk],total:Int) {
        self.name = name; self.project = project; self.talks = talks; self.total = total
        _folded = AppStorage(wrappedValue:false,name.map { "fold.proyecto/"+$0 } ?? "fold.Chats")
    }
    var body:some View {
        let few = Shelf.preview(talks), busy = talks.contains { $0.status == .working }, asks = talks.contains { $0.status == .needs }
        VStack(alignment:.leading,spacing:2) {
            HStack(spacing:4) {
                Button { withAnimation(reduced ? nil : .snap) { folded.toggle() }; Haptics.play(.tap) } label: {
                    HStack(spacing:9) {
                        // The face the folder has in the other lists, which its rows do not repeat in here.
                        Group {
                            if let name { AgentFace(seed:name) } else { Image(systemName:"bubble.left.and.bubble.right").font(.system(size:16,weight:.medium)) }
                        }
                        .frame(width:28).accessibilityHidden(true)
                        (name.map { Text(verbatim:$0) } ?? Text("Chats")).font(.headline).lineLimit(1)
                        Text("\(talks.count)").font(.subheadline.monospacedDigit()).foregroundStyle(Color.ink2).contentTransition(.numericText(value:Double(talks.count)))
                        // Folded, it still says that something goes on inside.
                        if folded && asks { Image(systemName:"hand.raised.fill").font(.caption) } else if folded && busy { Matrix(size:14) }
                        Spacer(minLength:4)
                        Image(systemName:"chevron.down").font(.caption.weight(.semibold)).foregroundStyle(Color.ink2).rotationEffect(.degrees(folded ? -90 : 0))
                    }
                    .foregroundStyle(Color.ink).frame(minHeight:44).contentShape(.rect)
                }
                .buttonStyle(Press(scale:0.98)).accessibilityAddTraits(.isHeader).accessibilityValue(folded ? "plegada" : "abierta")
                if name == nil || project != nil {
                    Button { nav.open(.new(project:project?.id ?? "")) } label: { Image(systemName:"plus").font(.system(size:16,weight:.medium)).foregroundStyle(Color.ink).frame(width:44,height:44).contentShape(.circle) }
                        .buttonStyle(Press()).accessibilityLabel(name == nil ? "Nueva conversación" : "Nueva en esta carpeta")
                }
            }
            .padding(.leading,8)
            .modifier(Owned(project:project,count:total) { nav.open(.new(project:project?.id ?? "")) })
            if !folded {
                Unfolding {
                    ForEach(whole ? talks : few) { TalkRow(talk:$0,detail:true,inside:true) }
                    if few.count < talks.count {
                        Button { withAnimation(reduced ? nil : .snap) { whole.toggle() }; Haptics.play(.tap) } label: {
                            HStack(spacing:13) {
                                Image(systemName:"chevron.down").font(.caption.weight(.semibold)).rotationEffect(.degrees(whole ? 180 : 0)).frame(width:28)
                                if whole { Text("Ver menos") } else { Text("Ver \(talks.count-few.count) más") }
                                Spacer(minLength:0)
                            }
                            .font(.subheadline.weight(.medium)).foregroundStyle(Color.ink2).padding(.horizontal,8).frame(minHeight:44).contentShape(.rect)
                        }
                        .buttonStyle(RowPress())
                    }
                }
            }
        }
        .padding(.horizontal,6).padding(.vertical,4)
        .background(Color.slab,in:.rect(cornerRadius:24,style:.continuous))
        .clipShape(.rect(cornerRadius:24,style:.continuous))
    }
    /// What can be done with a folder; the chats of none have nothing of the kind.
    private struct Owned:ViewModifier {
        let project:Project?, count:Int, new:() -> Void
        func body(content:Content) -> some View {
            if let project { content.modifier(ProjectActions(project:project,count:count,swipes:false,new:new)) } else { content }
        }
    }
}

/// The conversations put away, the last one first. They are asked for each time they are looked at: the list of the computer does
/// not carry them.
private struct Archived:View {
    @Binding var shown:Int
    @Environment(Store.self) private var store
    @State private var asked = false
    var body:some View {
        VStack(alignment:.leading,spacing:2) {
            if let archive = store.archive {
                ForEach(archive.talks.prefix(shown)) { StoredRow(stored:$0) }
                if archive.talks.count > shown { Button("Ver más") { withAnimation(.calm) { shown += 30 } }.buttonStyle(Pill()).padding(.top,10) }
                else if archive.more > 0 { Text("Hay \(archive.more) más en tu ordenador.").font(.footnote).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,10) }
                if archive.talks.isEmpty { Text("No hay conversaciones archivadas").font(.subheadline).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,10) }
            } else if store.reach == .here && !asked { Spinner(size:20).frame(maxWidth:.infinity).padding(.vertical,24) }
            else { Text("La lista llegará cuando vuelva el ordenador.").font(.subheadline).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,10) }
        }
        .task(id:store.reach == .here) { guard store.reach == .here else { return }; asked = false; await store.loadArchive(); asked = true }
    }
}
/// One of them. Touching it asks what for: it cannot be read here until it is back.
private struct StoredRow:View {
    let stored:Stored
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    @State private var asking = false
    @State private var deed:TalkDeed?
    var body:some View {
        Button { asking = true } label: {
            Row(title:stored.title,under:[stored.project,stored.line].filter { !$0.isEmpty }.joined(separator:" · ")) {
                AgentFace(seed:HomeView.seed(stored.talk)).opacity(0.6)
            } side: { Text(ago(stored.date)).monospacedDigit() }
        }
        .buttonStyle(RowPress()).accessibilityElement(children:.combine)
        .contextMenu {
            Button("Desarchivar y abrir",systemImage:"arrow.up.bin") { bring(open:true) }
            Button("Desarchivar",systemImage:"tray.and.arrow.up") { bring(open:false) }
            Divider()
            Button("Borrar conversación",systemImage:"trash",role:.destructive) { deed = .erase }
        }
        .modifier(SwipeRow(id:"archivada/"+stored.id,trailing:[
            SwipeAct(name:"Desarchivar",symbol:"tray.and.arrow.up") { bring(open:false) },
            SwipeAct(name:"Borrar conversación",symbol:"trash",strong:true) { deed = .erase }]))
        .confirmationDialog(stored.title,isPresented:$asking,titleVisibility:.visible) {
            Button("Desarchivar y abrir") { bring(open:true) }
            Button("Desarchivar") { bring(open:false) }
            Button("Cancelar",role:.cancel) {}
        }
        .modifier(TalkDeeds(talk:stored.talk,deed:$deed))
    }
    private func bring(open:Bool) {
        Task { if let talk = await store.restore(stored), open { nav.open(.talk(talk)) } }
    }
}

/// An automation: who does it, when, and the next time. Nothing is touched here.
private struct AutomationRow:View {
    let automation:Automation
    @Environment(Store.self) private var store
    /// «hoy, 19:00», «mañana, 9:00», in the words of the system.
    private static let clock:DateFormatter = { let one = DateFormatter(); one.dateStyle = .short; one.timeStyle = .short; one.doesRelativeDateFormatting = true; one.formattingContext = .standalone; return one }()
    var body:some View {
        Row(title:automation.name,under:[automation.when,automation.agent,automation.cloud ? String(localized:"En la nube") : ""].filter { !$0.isEmpty }.joined(separator:" · ")) {
            Group {
                if let agent = store.agent(automation.agent) { AgentHead(colors:agent.colors,size:28) }
                else { Image(systemName:"calendar.badge.clock").foregroundStyle(Color.ink) }
            }
            .opacity(automation.on ? 1 : 0.45)
        } side: {
            if automation.failed { Image(systemName:"exclamationmark.circle").foregroundStyle(Color.ink).accessibilityLabel("Con error") }
            if !automation.on { Text("En pausa") } else if let next = automation.next { Text(Self.clock.string(from:Date(timeIntervalSince1970:next))).monospacedDigit() }
        }
        .accessibilityElement(children:.combine)
    }
}

/// An agent in the box of the team: who it is, what it is at or who answers for it, and how it is, said in the ink.
private struct AgentLine:View {
    let agent:Agent
    @Environment(\.dynamicTypeSize) private var type
    @Environment(Nav.self) private var nav
    private var under:String { agent.status != .idle && !agent.line.isEmpty ? agent.line : agent.model.isEmpty ? agent.role : agent.model }
    var body:some View {
        Button { nav.open(.talk(agent.id)) } label: {
            HStack(spacing:14) {
                AgentHead(colors:agent.colors,size:42,working:agent.status == .working).client(agent.client,size:42).frame(width:44)
                VStack(alignment:.leading,spacing:2) {
                    Text(agent.name).font(.body.weight(.semibold))
                    Text(under).font(.footnote).foregroundStyle(agent.status == .needs ? Color.ink : .ink2)
                }
                .lineLimit(type.isAccessibilitySize ? 3 : 1).multilineTextAlignment(.leading)
                Spacer(minLength:4)
                state.layoutPriority(1)
            }
            .foregroundStyle(Color.ink).padding(.horizontal,8).padding(.vertical,8).frame(maxWidth:.infinity,minHeight:62,alignment:.leading).contentShape(.rect)
        }
        .buttonStyle(RowPress()).zoomSource(.talk(agent.id)).accessibilityElement(children:.combine)
    }
    /// The words of the computer for somebody, not those of a conversation.
    private var word:String {
        switch agent.status {
        case .needs: String(localized:"Te necesita")
        case .working: String(localized:"Trabajando")
        case .ready: String(localized:"Listo")
        case .idle: String(localized:"Libre")
        }
    }
    /// Full of ink only for the one that waits: it is the one that needs somebody.
    private var state:some View {
        HStack(spacing:6) {
            switch agent.status {
            case .needs: Image(systemName:"hand.raised.fill").font(.system(size:11,weight:.bold))
            case .working: Spinner(size:11)
            case .ready: Circle().frame(width:7,height:7)
            case .idle: Circle().strokeBorder(lineWidth:1.5).frame(width:8,height:8).opacity(0.6)
            }
            Text(word).font(.footnote.weight(.medium)).lineLimit(1)
        }
        .foregroundStyle(agent.status == .needs ? Color.paper : agent.status == .idle ? .ink2 : .ink)
        .padding(.horizontal,12).frame(minHeight:32).background(agent.status == .needs ? Color.ink : .primary.opacity(0.07),in:.capsule).dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
}

/// A row: a small sign, the name and whatever goes at the right. No lines and no boxes.
struct Row<Icon:View,Side:View>:View {
    let title:String
    var under = ""
    var lines = 1
    var strong = false
    @ViewBuilder var icon:Icon
    @ViewBuilder var side:Side
    @ScaledMetric(relativeTo:.body) private var sign = 28.0
    @Environment(\.dynamicTypeSize) private var type
    var body:some View {
        HStack(spacing:13) {
            icon.frame(width:min(sign,44))
            VStack(alignment:.leading,spacing:1) {
                Text(title).fontWeight(strong ? .semibold : .regular).lineLimit(type.isAccessibilitySize ? 3 : lines)
                if !under.isEmpty { Text(under).font(.footnote).foregroundStyle(Color.ink2).lineLimit(type.isAccessibilitySize ? 2 : 1) }
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength:8)
            HStack(spacing:8) { side }.font(.subheadline).foregroundStyle(Color.ink2).layoutPriority(1)
        }
        .padding(.horizontal,8).padding(.vertical,6).frame(maxWidth:.infinity,minHeight:48,alignment:.leading).contentShape(.rect)
    }
}
extension Row where Side == EmptyView { init(title:String,@ViewBuilder icon:() -> Icon) { self.init(title:title,icon:icon) { EmptyView() } } }

/// A conversation as a row: who, what and when, and a sign when it asks for something.
struct TalkRow:View {
    let talk:Talk
    var selected = false
    /// With what it is at, or how it ended, under its title.
    var detail = false
    /// In the box of its folder, whose face would be the same in every row: how it goes takes that place.
    var inside = false
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    @ViewBuilder private var sign:some View {
        switch talk.status {
        case .working: Matrix(size:16)
        case .needs: Image(systemName:"hand.raised.fill").foregroundStyle(Color.ink)
        case .ready, .idle: if talk.failed { Image(systemName:"exclamationmark.circle").foregroundStyle(Color.ink) } else if inside { Image(systemName:"bubble.left").foregroundStyle(talk.unread ? Color.ink : .ink2) }
        }
    }
    var body:some View {
        Button { nav.open(.talk(talk.id)) } label: {
            Row(title:talk.title,under:detail ? talk.line : "",strong:talk.unread) {
                if inside { sign.font(.system(size:16)) } else { AgentFace(seed:HomeView.seed(talk)) }
            } side: {
                if !inside { sign }
                if talk.unread { Circle().fill(Color.ink).frame(width:8,height:8) }
                Text(ago(talk.date)).monospacedDigit()
            }
            .background(Color.primary.opacity(selected ? 0.07 : 0),in:.rect(cornerRadius:14,style:.continuous))
        }
        .buttonStyle(RowPress()).zoomSource(.talk(talk.id))
        .accessibilityElement(children:.combine).accessibilityValue(([talk.failed ? String(localized:"Con error") : talk.status == .idle ? "" : talk.status.title]+(talk.news && talk.status != .ready ? [String(localized:"sin leer")] : [])).filter { !$0.isEmpty }.joined(separator:", "))
        .modifier(TalkActions(talk:talk))
    }
}

private extension Agent {
    /// What it is at, or what it is for while it rests.
    var doing:String { status != .idle && !line.isEmpty ? line : role.isEmpty ? model : role }
}

/// An agent as a row: its head, its name and, under it, what it is doing or what it is for.
struct AgentRow:View {
    let agent:Agent
    @Environment(Nav.self) private var nav
    @Environment(\.dynamicTypeSize) private var type
    @Environment(\.accessibilityReduceMotion) private var reduced
    @ScaledMetric(relativeTo:.body) private var sign = 28.0
    var body:some View {
        Button { nav.open(.talk(agent.id)) } label: {
            HStack(spacing:13) {
                AgentHead(colors:agent.colors,size:30,working:agent.status == .working).client(agent.client,size:30).frame(width:min(sign,44))
                VStack(alignment:.leading,spacing:1) {
                    Text(agent.name)
                    Text(agent.doing).font(.footnote).foregroundStyle(agent.status == .needs ? Color.ink : .ink2)
                }
                .lineLimit(type.isAccessibilitySize ? 3 : 1).multilineTextAlignment(.leading)
                Spacer(minLength:8)
                Group {
                    if agent.status == .working && reduced { Matrix(size:16) }
                    else if agent.status == .needs { Image(systemName:"hand.raised.fill") }
                }
                .font(.subheadline)
            }
            .padding(.horizontal,8).padding(.vertical,8).frame(maxWidth:.infinity,minHeight:56,alignment:.leading).contentShape(.rect)
        }
        .buttonStyle(RowPress()).zoomSource(.talk(agent.id))
        .accessibilityElement(children:.combine).accessibilityValue(agent.status == .idle ? "" : agent.status.title)
    }
}
