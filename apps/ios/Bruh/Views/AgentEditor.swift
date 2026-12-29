import SwiftUI

/// The same things the computer's editor changes of an agent, to make one, change it or take it away.
struct AgentEditor:View {
    /// Its conversation; empty makes a new one.
    let id:String
    /// Called after it has been taken away: whoever was looking at it has to leave.
    var removed:() -> Void = {}
    @Environment(Store.self) private var store
    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var agent:Sheet?
    /// As it came, to know whether there is something to keep.
    @State private var before:Sheet?
    @State private var busy = false
    @State private var deleting = false

    private enum Apps:String, CaseIterable {
        case all, role, none, these
        var name:String { switch self { case .all: String(localized:"Todas"); case .role: String(localized:"Según su función"); case .none: String(localized:"Ninguna"); case .these: String(localized:"Solo estas") } }
    }

    var body:some View {
        NavigationStack {
            Group {
                if let agent = Binding($agent) { form(agent) }
                else { VStack { Spinner(size:24) }.frame(maxWidth:.infinity,maxHeight:.infinity).background(Paint.shared.theme == nil ? Color(.systemGroupedBackground) : .paper) }
            }
            .navigationTitle(id.isEmpty ? String(localized:"Nuevo agente") : before?.name ?? String(localized:"Agente")).navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement:.topBarLeading) { Button("Cancelar",systemImage:"xmark") { dismiss() } }
                ToolbarItem(placement:.topBarTrailing) {
                    Button("Listo") { save() }.fontWeight(.semibold)
                        .disabled(busy || agent?.name.trimmingCharacters(in:.whitespaces).isEmpty != false)
                }
            }
        }
        .overlay(alignment:.bottom) { NoticeView(edge:.bottom) }
        .interactiveDismissDisabled(agent != before)
        .task {
            if store.setup == nil { await store.loadSetup() }
            let found = id.isEmpty ? Sheet() : await store.sheet(id)
            if let found { before = found; agent = found } else { dismiss() }
        }
    }

    private func form(_ agent:Binding<Sheet>) -> some View {
        let value = agent.wrappedValue
        let family = store.setup?.family(value.client)
        let model = family?.models.first { $0.id == value.model }
        return List {
            Group {
            Section {
                Group {
                    if value.colors.isEmpty { Face(mood:.warm,size:84) }
                    else { AgentHead(colors:value.colors,size:84).client(value.client,size:84) }
                }
                .frame(maxWidth:.infinity).listRowBackground(Color.clear).listRowInsets(EdgeInsets())
            }
            Section {
                TextField("Nombre",text:agent.name).textInputAutocapitalization(.words).autocorrectionDisabled().font(.body.weight(.semibold))
                TextField("Función",text:agent.role,axis:.vertical).lineLimit(1...3)
            }
            if let shapes = store.setup?.shapes, let skins = store.setup?.skins, !value.colors.isEmpty { looks(agent,shapes,skins) }
            Section("Alma") {
                TextField("Cómo trabaja y qué no hace",text:agent.soul,axis:.vertical).lineLimit(3...10)
            }
            Section("Modelo") {
                pick("sparkles","Cliente",client:value.client,Binding { value.client } set: { agent.wrappedValue.client = $0; agent.wrappedValue.model = ""; agent.wrappedValue.effort = "" }) {
                    ForEach(store.setup?.families ?? []) { family in
                        Group {
                            if let mark = Marks.menu(family.id) { Label { Text(family.name) } icon: { Image(uiImage:mark) } }
                            else { Text(family.name) }
                        }
                        .tag(family.id)
                    }
                    // One that is no longer there is still shown as its own.
                    if family == nil { Text(value.client.capitalized).tag(value.client) }
                }
                pick("cpu","Modelo",Binding { value.model } set: { agent.wrappedValue.model = $0; agent.wrappedValue.effort = "" }) {
                    Text("Automático").tag("")
                    ForEach(family?.models ?? []) { Text($0.name).tag($0.id) }
                    if !value.model.isEmpty && model == nil { Text(value.model).tag(value.model) }
                }
                if let levels = model?.levels, !levels.isEmpty {
                    pick("gauge.with.needle","Esfuerzo",agent.effort) {
                        Text("Normal").tag("")
                        ForEach(levels) { Text($0.name).tag($0.id) }
                    }
                }
            }
            Section {
                pick("folder","Carpeta",agent.folder) {
                    Text("La del chat").tag("")
                    ForEach(store.room?.projects ?? []) { Text($0.name).tag($0.id) }
                    // Only the computer can choose a folder outside the projects.
                    if value.folder == "*" { Text(value.folderName).tag("*") }
                }
                Toggle(isOn:agent.canEdit) { line("pencil","Puede hacer cambios") }.tint(Color(.systemGreen))
                pick("speaker.wave.2","Sonido",agent.sound) {
                    Text("El suyo").tag("")
                    ForEach(store.setup?.sounds ?? []) { Text($0.name).tag($0.id) }
                }
            }
            if let connectors = store.setup?.connectors, !connectors.isEmpty, value.client != "devin", value.client != "cursor" { apps(agent,connectors) }
            if !id.isEmpty {
                Section {
                    Button(role:.destructive) { deleting = true } label: { line("trash","Eliminar agente").foregroundStyle(.red) }
                        .confirmationDialog("¿Eliminar a \(before?.name ?? String(localized:"este agente")) y su chat?",isPresented:$deleting,titleVisibility:.visible) {
                            Button("Eliminar",role:.destructive) { remove() }
                        }
                }
            }
            }
            .themedRows()
        }
        .themedList()
        .listStyle(.insetGrouped).listSectionSpacing(.compact).scrollDismissesKeyboard(.interactively)
        .animation(reduced ? nil : .snap,value:model?.levels.isEmpty)
    }
    /// Its face: the silhouettes in its own colour, and the colours. The one above changes at once.
    private func looks(_ agent:Binding<Sheet>,_ shapes:[Named],_ skins:[Skin]) -> some View {
        let value = agent.wrappedValue, now = Stance(colors:value.colors).form
        return Section("Cara") {
            HStack(spacing:0) {
                ForEach(shapes) { shape in
                    if let form = Silhouette(key:shape.id) {
                        Button { agent.wrappedValue.shape = shape.id; agent.wrappedValue.colors = Stance.colors(value.colors,as:form); Haptics.play(.tap) } label: {
                            AgentHead(colors:Stance.colors(value.colors,as:form),size:36).frame(maxWidth:.infinity).padding(.vertical,7)
                                .background(Color.primary.opacity(form == now ? 0.09 : 0),in:.rect(cornerRadius:12))
                        }
                        .buttonStyle(.plain).accessibilityLabel(shape.name).accessibilityAddTraits(form == now ? .isSelected : [])
                    }
                }
            }
            LazyVGrid(columns:Array(repeating:GridItem(.flexible(),spacing:4),count:7),spacing:8) {
                ForEach(skins) { skin in
                    let on = skin.colors.dropFirst().elementsEqual(value.colors.dropFirst())
                    Button { agent.wrappedValue.skin = skin.id; agent.wrappedValue.shape = shapes.first { Silhouette(key:$0.id) == now }?.id ?? value.shape; agent.wrappedValue.colors = Stance.colors(skin.colors,as:now); Haptics.play(.tap) } label: {
                        Circle().fill(LinearGradient(colors:[1,3].map { Color(day:skin.colors[$0],night:skin.colors[$0]) },startPoint:.topLeading,endPoint:.bottomTrailing)).frame(width:26,height:26)
                            .padding(4).overlay { Circle().strokeBorder(Color.primary.opacity(on ? 0.85 : 0),lineWidth:2) }
                    }
                    .buttonStyle(.plain).accessibilityLabel(skin.name).accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .padding(.vertical,3)
        }
    }
    private func apps(_ agent:Binding<Sheet>,_ connectors:[String]) -> some View {
        let value = agent.wrappedValue
        let mode = Binding<Apps> {
            value.allApps ? .all : value.apps == nil ? .role : value.apps!.isEmpty ? .none : .these
        } set: { wanted in
            withAnimation(reduced ? nil : .snap) {
                agent.wrappedValue.allApps = wanted == .all
                switch wanted {
                case .all,.role: agent.wrappedValue.apps = nil
                case .none: agent.wrappedValue.apps = []
                case .these: agent.wrappedValue.apps = Array(connectors.prefix(1))
                }
            }
        }
        return Section("Apps") {
            pick("square.grid.2x2","Puede usar",mode) { ForEach(Apps.allCases,id:\.self) { Text($0.name).tag($0) } }
            if mode.wrappedValue == .these {
                ForEach(connectors,id:\.self) { app in
                    let on = value.apps?.contains(app) == true
                    Button {
                        var list = value.apps ?? []
                        if on { list.removeAll { $0 == app } } else { list.append(app) }
                        agent.wrappedValue.apps = list; Haptics.play(.select)
                    } label: {
                        HStack {
                            AppMark(name:app,size:28)
                            Text(app).padding(.leading,6)
                            Spacer()
                            Image(systemName:on ? "checkmark.circle.fill" : "circle").foregroundStyle(on ? Color.ink : .ink3).contentTransition(.symbolEffect(.replace))
                        }
                        .contentShape(.rect)
                    }
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
    }
    private func pick<Value:Hashable,Choices:View>(_ symbol:String,_ name:LocalizedStringKey,client:String = "",_ value:Binding<Value>,@ViewBuilder choices:() -> Choices) -> some View {
        HStack(spacing:14) {
            Group {
                if Marks.image(client) != nil { ClientMark(client:client,size:22) }
                else { Image(systemName:symbol).font(.system(size:18)) }
            }
            .frame(width:28).accessibilityHidden(true)
            Picker(name,selection:value,content:choices).pickerStyle(.menu).tint(Color.ink2)
        }
    }
    private func line(_ symbol:String,_ name:LocalizedStringKey) -> some View {
        HStack(spacing:14) {
            Image(systemName:symbol).font(.system(size:18)).frame(width:28).accessibilityHidden(true)
            Text(name)
        }
    }
    private func save() {
        guard let agent else { return }
        busy = true
        Task {
            if await store.save(agent) != nil {
                Haptics.play(.arrive)
                store.toast = String(localized:"Guardado")
                dismiss()
            }
            busy = false
        }
    }
    private func remove() {
        busy = true
        Task {
            if await store.remove(agent:id) {
                Haptics.play(.lift)
                dismiss(); removed()
            }
            busy = false
        }
    }
}
