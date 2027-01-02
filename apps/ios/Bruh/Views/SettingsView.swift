import SwiftUI

/// The settings, as a sheet: the clean boxes of the home, one icon and one short name for each thing.
struct SettingsView:View {
    @Environment(Store.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var path = [Page]()
    @State private var leaving = false
    @State private var pairing = false
    @State private var welcome = false
    @State private var editing:Editing?
    @AppStorage(Island.key) private var island = true
    @AppStorage(Theme.key) private var theme = Theme.system
    @AppStorage(Backdrop.landscapeKey) private var landscape = true
    enum Page:Hashable { case backdrop }

    var body:some View {
        NavigationStack(path:$path) {
            ScrollView {
                VStack(alignment:.leading,spacing:26) {
                    computer
                    if store.editable { agents }
                    looks
                    notices
                    about
                    card { Button(role:.destructive) { leaving = true } label: { line("rectangle.portrait.and.arrow.right","Desconectar",tint:.bad) } }
                }
                .buttonStyle(Pales()).padding(.horizontal,16).padding(.top,8).padding(.bottom,32).frame(maxWidth:640).frame(maxWidth:.infinity)
            }
            .background { CleanGround() }
            .navigationTitle("Ajustes").navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement:.topBarTrailing) { Button("Listo") { dismiss() }.fontWeight(.semibold) } }
            .navigationDestination(for:Page.self) { _ in BackdropPicker() }
            #if DEBUG
            .task {
                if Demo.open("backdrop") { path = [.backdrop] }
                if Demo.open("welcome") { try? await Task.sleep(for:.seconds(1)); welcome = true }
            }
            #endif
        }
        .environment(\.clean,true)
        .presentationDragIndicator(.hidden).presentationBackground(Color(day:0xFFFFFF,night:0x000000))
        .overlay(alignment:.bottom) { NoticeView(edge:.bottom) }
        .sheet(isPresented:$pairing) { PairView(close:{ pairing = false }) }
        .sheet(item:$editing) { AgentEditor(id:$0.id) }
        .fullScreenCover(isPresented:$welcome) { WelcomeView(close:{ welcome = false }) }
        .confirmationDialog("¿Desconectar \(store.pairing?.computer.name ?? String(localized:"este ordenador"))?",isPresented:$leaving,titleVisibility:.visible) {
            Button("Desconectar",role:.destructive) { dismiss(); store.forget() }
        } message: { Text("Para volver habrá que emparejar otra vez.") }
        .sensoryFeedback(.selection,trigger:theme)
        .onChange(of:theme) { Sounds.shared.play(.pick) }
        .onChange(of:landscape) { _,on in Sounds.shared.play(on ? .on : .off) }
        .onChange(of:store.notices.onlyAway) { _,on in Sounds.shared.play(on ? .on : .off) }
        .onChange(of:store.notices.level) { Sounds.shared.play(.pick) }
    }

    private var linkDot:Color {
        switch store.reach {
        case .expired: return .bad
        case .here:
            switch store.room?.permit?.health {
            case "expired": return .bad
            case "expiring": return Color(.systemOrange)
            default: return Color(.systemGreen)
            }
        default: return .ink3
        }
    }

    /// Who is on the other side, first of all: he sleeps when there is no line.
    private var computer:some View {
        card {
            Button { store.look() } label: {
                HStack(spacing:14) {
                    Face(mood:store.reach.lost ? .deflated : .warm,size:46).allowsHitTesting(false).frame(width:52)
                    VStack(alignment:.leading,spacing:3) {
                        Text(store.pairing?.computer.name ?? "").font(.headline).lineLimit(1)
                        HStack(spacing:6) {
                            Circle().fill(linkDot).frame(width:8,height:8)
                            Text(LineBadge.words(store)).font(.subheadline).foregroundStyle(Color.ink2).contentTransition(.opacity)
                        }
                    }
                    Spacer(minLength:8)
                    Image(systemName:"arrow.clockwise").font(.body.weight(.semibold)).foregroundStyle(Color.ink2).accessibilityHidden(true)
                }
                .padding(.vertical,6).contentShape(.rect)
            }
            .animation(.snap,value:store.reach).accessibilityHint("Vuelve a buscarlo")
            rule
            Button { pairing = true } label: { line("qrcode.viewfinder","Emparejar un ordenador…") }
        }
    }
    /// The team in a row of faces, as in the home: a touch opens the settings of each.
    private var agents:some View {
        part("Agentes") {
            card(padded:false) {
                ScrollView(.horizontal,showsIndicators:false) {
                    HStack(alignment:.top,spacing:6) {
                        ForEach(store.agents) { agent in
                            Button { editing = Editing(id:agent.id) } label: {
                                VStack(spacing:8) {
                                    AgentHead(colors:agent.colors,size:46).client(agent.client,size:46).frame(width:52,height:52)
                                    Text(agent.name).font(.footnote.weight(.medium)).lineLimit(1)
                                }
                                .frame(width:76).contentShape(.rect)
                            }
                        }
                        Button { editing = Editing(id:"") } label: {
                            VStack(spacing:8) {
                                Image(systemName:"plus").font(.system(size:19,weight:.medium)).frame(width:52,height:52).background(Color.primary.opacity(0.08),in:.circle)
                                Text("Nuevo").font(.footnote.weight(.medium)).lineLimit(1)
                            }
                            .frame(width:76).contentShape(.rect)
                        }
                        .accessibilityLabel("Nuevo agente")
                    }
                    .padding(.horizontal,10).padding(.vertical,14)
                }
                .buttonStyle(Press(scale:0.94)).dynamicTypeSize(...DynamicTypeSize.xxLarge)
            }
        }
    }
    private var notices:some View {
        part("Avisos") {
            card {
                HStack(spacing:14) {
                    icon(store.notices.on ? "bell" : "bell.slash").contentTransition(.symbolEffect(.replace))
                    Text("Avísame").accessibilityHidden(true)
                    Spacer(minLength:8)
                    Picker("Avísame",selection:Binding { store.notices.level } set: { wanted in Task { await store.notices.choose(wanted) } }) {
                        ForEach(Notices.Level.allCases,id:\.self) { Text($0.name).tag($0) }
                    }
                    .labelsHidden().pickerStyle(.menu).tint(Color.ink2).padding(.trailing,-12)
                }
                .frame(minHeight:52)
                // A computer from before does not say whether somebody is at it.
                if (store.room?.level ?? 0) >= 2 {
                    rule
                    Toggle(isOn:Binding { store.notices.onlyAway } set: { store.notices.onlyAway = $0 }) { line("figure.walk","Solo cuando no estoy") }
                        .tint(Color(.systemGreen)).disabled(!store.notices.on)
                }
                rule
                Button { Haptics.play(.lift); Task { await store.notices.test() } } label: { line("paperplane","Enviar un aviso de prueba") }
                if store.notices.blocked {
                    rule
                    Button { if let url = URL(string:UIApplication.openNotificationSettingsURLString) { UIApplication.shared.open(url) } } label: { line("gear","Permitir avisos en iOS") }
                }
            }
        }
    }
    private var looks:some View {
        part("Aspecto") {
            card {
                HStack(spacing:10) { ForEach(Theme.allCases,id:\.self) { light($0) } }.padding(.vertical,14).buttonStyle(Press(scale:0.95))
                rule
                NavigationLink(value:Page.backdrop) { line("photo","Fondo",value:Paint.shared.backdrop.name,goes:true) }
                // Only over a plain background; one with something drawn is already in the chat.
                if !Paint.shared.drawn { rule; Toggle(isOn:$landscape) { line("mountain.2","Paisaje en el chat") }.tint(Color(.systemGreen)) }
                rule
                Toggle(isOn:Binding { island } set: { island = $0; store.island.refresh(front:true) }) { line("platter.filled.top.iphone","Tareas y música en la isla") }.tint(Color(.systemGreen))
                rule
                // iOS keeps the language of each app, on its page of the system's Settings.
                Button { if let url = URL(string:UIApplication.openSettingsURLString) { UIApplication.shared.open(url) } } label: { line("globe","Idioma",value:Self.language,goes:true) }
            }
        }
    }
    /// A light, as the app looks in it: the sheet and its foot, always the other way round.
    private func light(_ one:Theme) -> some View {
        let on = one == theme, shape = RoundedRectangle(cornerRadius:16,style:.continuous)
        return Button { theme = one } label: {
            VStack(spacing:8) {
                HStack(spacing:0) {
                    if one != .dark { sample(.white,.black) }
                    if one != .light { sample(.black,.white) }
                }
                .frame(height:74).clipShape(shape).overlay(shape.strokeBorder(Color.primary.opacity(0.14),lineWidth:1))
                .padding(4).overlay(RoundedRectangle(cornerRadius:20,style:.continuous).strokeBorder(Color.ink,lineWidth:on ? 2.5 : 0))
                Text(one.name).font(.footnote.weight(on ? .semibold : .regular)).foregroundStyle(on ? Color.ink : .ink2).lineLimit(1).minimumScaleFactor(0.8)
            }
            .frame(maxWidth:.infinity).contentShape(.rect)
        }
        .animation(.snap,value:theme).accessibilityAddTraits(on ? .isSelected : [])
    }
    private func sample(_ sheet:Color,_ foot:Color) -> some View {
        foot.overlay(alignment:.top) {
            VStack(alignment:.leading,spacing:5) {
                Capsule().fill(foot.opacity(0.9)).frame(width:24,height:5)
                Capsule().fill(foot.opacity(0.35)).frame(width:16,height:5)
            }
            .padding(9).frame(maxWidth:.infinity,maxHeight:.infinity,alignment:.topLeading).background(sheet,in:.rect(bottomLeadingRadius:9,bottomTrailingRadius:9)).padding(.bottom,20)
        }
    }
    /// The language the app is in, in its own words.
    private static var language:String {
        let code = Bundle.main.preferredLocalizations.first ?? "es"
        return code.hasPrefix("zh") ? "简体中文" : code.hasPrefix("en") ? "English" : "Español"
    }
    private var about:some View {
        part("Acerca de") {
            card {
                line("info.circle","Versión",value:Bundle.main.object(forInfoDictionaryKey:"CFBundleShortVersionString") as? String ?? "").accessibilityElement(children:.combine)
                if let version = store.room?.version, !version.isEmpty { rule; line("desktopcomputer","En el ordenador",value:version).accessibilityElement(children:.combine) }
                rule
                Button { welcome = true } label: { line("hand.wave","Ver la bienvenida") }
            }
        }
    }

    private func part(_ name:LocalizedStringKey,@ViewBuilder _ content:() -> some View) -> some View {
        VStack(alignment:.leading,spacing:10) {
            Text(name).font(.headline).padding(.leading,6).accessibilityAddTraits(.isHeader)
            content()
        }
    }
    private func card(padded:Bool = true,@ViewBuilder _ content:() -> some View) -> some View {
        VStack(alignment:.leading,spacing:0,content:content).padding(.horizontal,padded ? 16 : 0).frame(maxWidth:.infinity,alignment:.leading)
            .background(Color.slab,in:.rect(cornerRadius:26,style:.continuous)).clipShape(.rect(cornerRadius:26,style:.continuous))
    }
    private var rule:some View { Color.primary.opacity(0.08).frame(height:1).padding(.leading,42) }
    private func icon(_ symbol:String) -> some View { Image(systemName:symbol).font(.system(size:19)).frame(width:28).accessibilityHidden(true) }
    private func line(_ symbol:String,_ name:LocalizedStringKey,value:String = "",goes:Bool = false,tint:Color = .ink) -> some View {
        HStack(spacing:14) {
            icon(symbol)
            Text(name)
            Spacer(minLength:8)
            if !value.isEmpty { Text(verbatim:value).foregroundStyle(Color.ink2).lineLimit(1) }
            if goes { Image(systemName:"chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Color.ink2).accessibilityHidden(true) }
        }
        .foregroundStyle(tint).frame(minHeight:52).contentShape(.rect)
    }
}

/// A row that is touched: it only pales, it does not move.
private struct Pales:ButtonStyle {
    func makeBody(configuration:Configuration) -> some View { configuration.label.opacity(configuration.isPressed ? 0.5 : 1).animation(.press,value:configuration.isPressed) }
}

/// Which agent the editor is for; empty is a new one.
struct Editing:Identifiable { let id:String }

/// The light of the app, the system's unless one is chosen.
enum Theme:String, CaseIterable {
    case system, light, dark
    static let key = "theme"
    var name:String { switch self { case .system: String(localized:"Sistema"); case .light: String(localized:"Claro"); case .dark: String(localized:"Oscuro") } }
    var scheme:ColorScheme? { switch self { case .system: nil; case .light: .light; case .dark: .dark } }
}
