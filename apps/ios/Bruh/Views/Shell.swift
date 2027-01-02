import SwiftUI

/// The four places, at the bottom.
enum Place:String, CaseIterable {
    case chats, tasks, limits, notices
    var symbol:String { switch self { case .chats: "bubble.left"; case .tasks: "checkmark.circle"; case .limits: "chart.bar"; case .notices: "bell" } }
    var name:String { switch self { case .chats: String(localized:"Conversaciones"); case .tasks: String(localized:"Tareas"); case .limits: String(localized:"Límites"); case .notices: String(localized:"Avisos") } }
}

/// Where one is. An object and not closures in the environment, so that the rows are not redrawn for nothing.
@Observable final class Nav {
    var place = Place.chats
    var path = [Route]()
    /// On a wide screen the conversation stays at the side of the lists.
    var wide = false
    var detail = Route.new(project:"")
    var settings = false
    /// The folder that is open in the list, where a new conversation starts.
    var folder = ""
    /// Something is being written in the foot of the lists.
    var writing = false
    /// Something is being looked for in the list, with the keyboard up.
    var searching = false
    /// Counts the touches outside of that field: each one puts the keyboard away.
    var hush = 0
    func open(_ route:Route) { if wide { detail = route } else { path = [route] } }
    func go(_ to:Place) { withAnimation(.snap) { place = to } }
}

extension EnvironmentValues {
    /// Where the row and the screen that grows out of it find each other.
    @Entry var zoom:Namespace.ID?
}

extension View {
    func zoomSource(_ route:Route) -> some View { modifier(ZoomSource(route:route)) }
}
private struct ZoomSource:ViewModifier {
    let route:Route
    @Environment(\.zoom) private var zoom
    func body(content:Content) -> some View {
        if let zoom { content.matchedTransitionSource(id:route,in:zoom) } else { content }
    }
}

/// The lists and the bar that floats over them. A place is built the first time it is visited and then kept as it was.
struct Shell:View {
    @State private var seen:Set<Place> = []
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    var body:some View {
        @Bindable var nav = nav
        let place = nav.place
        VStack(spacing:0) {
            ZStack {
                ForEach(Place.allCases,id:\.self) { one in
                    if one == place || seen.contains(one) {
                        screen(one).opacity(one == place ? 1 : 0).allowsHitTesting(one == place).accessibilityHidden(one != place)
                    }
                }
            }
            .overlay { if nav.writing { Color.black.opacity(0.18).ignoresSafeArea().onTapGesture { nav.hush += 1 }.accessibilityHidden(true).transition(.opacity) } }
            .animation(reduced ? nil : .snap,value:nav.writing)
            if !nav.searching { Dock(place:$nav.place,waiting:!store.approvals.isEmpty).transition(.identity) }
        }
        // As large as the screen whatever the keyboard does: it is paper, and nobody prints it again to write a line.
        .background { CleanGround() }
        .environment(\.clean,true)
        .onChange(of:place,initial:true) { seen.insert(place) }
    }
    @ViewBuilder private func screen(_ one:Place) -> some View {
        switch one {
        case .chats: HomeView()
        case .tasks: TasksView()
        case .limits: LimitsView()
        case .notices: NoticesView()
        }
    }
}

/// A list screen: its title or whatever floats at the top, and what scrolls under it.
struct Screen<Top:View,Content:View>:View {
    @ViewBuilder var top:Top
    @ViewBuilder var content:Content
    @Environment(Store.self) private var store
    /// Where the header ends, and how much the bar at the foot takes.
    @State private var head:CGFloat = 110
    @State private var foot:CGFloat = 100
    var body:some View {
        ScrollView {
            VStack(alignment:.leading,spacing:Space.section) {
                if store.room != nil && store.hasLineCard { LineCard() }
                content
            }
            .padding(.horizontal,Space.edge-6).padding(.top,8).padding(.bottom,24).frame(maxWidth:640).frame(maxWidth:.infinity)
        }
        .scrollDismissesKeyboard(.interactively).scrollEdgeEffectHidden(true,for:.all)
        .onScrollGeometryChange(for:CGFloat.self) { $0.contentInsets.bottom } action: { _,now in foot = now }
        .modifier(Melts(top:head,bottom:foot))
        // A row left open closes as soon as the list moves.
        .onScrollPhaseChange { _,new in if new == .interacting { Swiped.shared.open = nil } }
        .safeAreaInset(edge:.top,spacing:0) { top.padding(.horizontal,16).padding(.bottom,6).frame(maxWidth:640).frame(maxWidth:.infinity).onGeometryChange(for:CGFloat.self) { $0.frame(in:.global).maxY } action: { head = $0 } }
        .refreshable { store.look() }
    }
}

/// What scrolls fades out under what floats, at both ends. It is the words that go, never the ground behind them: nothing is
/// painted over the picture, which reaches the edges of the screen.
struct Melts:ViewModifier {
    let top:CGFloat, bottom:CGFloat
    func body(content:Content) -> some View {
        content.mask {
            VStack(spacing:0) {
                LinearGradient(stops:[.init(color:.clear,location:0),.init(color:.black.opacity(0.06),location:0.6),.init(color:.black,location:1)],startPoint:.top,endPoint:.bottom).frame(height:max(0,top+8))
                Color.black
                LinearGradient(stops:[.init(color:.black,location:0),.init(color:.black.opacity(0.45),location:0.55),.init(color:.clear,location:1)],startPoint:.top,endPoint:.bottom).frame(height:max(0,bottom+44))
            }
            .ignoresSafeArea()
        }
    }
}

/// A title on the left and round buttons on the right.
struct TitleBar<Side:View>:View {
    let title:LocalizedStringKey
    @ViewBuilder var side:Side
    var body:some View {
        HStack(spacing:10) {
            Text(title).font(.title3.weight(.bold)).padding(.leading,6).accessibilityAddTraits(.isHeader)
            Spacer()
            side
        }
        .frame(minHeight:46)
    }
}
extension TitleBar where Side == EmptyView { init(title:LocalizedStringKey) { self.init(title:title) { EmptyView() } } }

/// Nothing has arrived from the computer yet: looking for it, or it is not there.
struct Waiting:View {
    @Environment(Store.self) private var store
    @State private var pairing = false
    var body:some View {
        Group {
            switch store.reach {
            case .finding: Empty(mood:.curious,title:String(localized:"Buscando"),text:store.pairing?.computer.name ?? "")
            // The long explanation, only the first time.
            case .away: Empty(mood:.deflated,title:String(localized:"Sin conexión"),text:store.explaining ?? "") { Button("Reintentar") { store.look() }.buttonStyle(Pill(filled:true)) }
            case .expired(let why): Empty(mood:.unsure,title:String(localized:"Acceso caducado"),text:why) { Button("Pedir renovación") { Task { await store.requestAccess("write",reason:String(localized:"Renovar acceso")) } }.buttonStyle(Pill(filled:true)) }
            case .stranger: Empty(mood:.unsure,title:String(localized:"Sin emparejar"),text:String(localized:"Tu ordenador ya no conoce este teléfono.")) { Button("Emparejar") { pairing = true }.buttonStyle(Pill(filled:true)) }
            case .here: Empty(title:String(localized:"Un momento"),text:String(localized:"Trayendo tus cosas."))
            }
        }
        // One state at a time: fading between them printed the two texts on top of each other.
        .transition(.identity).padding(.top,110)
        .sheet(isPresented:$pairing) { PairView(close:{ pairing = false }) }
    }
}
