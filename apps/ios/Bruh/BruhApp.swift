import SwiftUI
import UserNotifications

@main struct BruhApp:App {
    @State private var store = Store()
    @Environment(\.scenePhase) private var phase
    init() {
        UNUserNotificationCenter.current().delegate = Foreground.shared
        // Apart, and before there is a screen: the first face to be drawn finds it done, or nearly.
        _ = Renderer.shared
    }
    var body:some Scene {
        WindowGroup {
            Root().environment(store)
                // The icons and the buttons go in the ink of the text.
                .tint(.primary)
        }
        .onChange(of:phase) { _,now in
            switch now {
            case .active: store.enter()
            case .background: store.leave()
            default: break
            }
        }
        .backgroundTask(.appRefresh(Notices.refresh)) { await store.glance() }
    }
}

struct Root:View {
    @Environment(Store.self) private var store
    @State private var nav = Nav()
    @Namespace private var zoom
    @Environment(\.horizontalSizeClass) private var width
    @AppStorage(Theme.key) private var theme = Theme.system
    var body:some View {
        @Bindable var nav = nav
        ZStack {
            if store.welcoming { WelcomeView().transition(.opacity) }
            else if store.pairing == nil { PairView().transition(.opacity) }
            else if width == .regular { Split().transition(.opacity) }
            else {
                NavigationStack(path:$nav.path) {
                    Shell().toolbar(.hidden,for:.navigationBar)
                        .navigationDestination(for:Route.self) { route in
                            TalkView(route:route,back:{ nav.path.removeLast() }).navigationTransition(.zoom(sourceID:route,in:zoom))
                        }
                }
                .environment(\.zoom,zoom)
                .transition(.opacity)
            }
        }
        .environment(nav)
        .animation(.calm,value:store.pairing == nil)
        .animation(.calm,value:store.welcoming)
        .onChange(of:store.pairing == nil) { nav.path = []; nav.place = .chats; nav.detail = .new(project:""); nav.settings = false }
        .sheet(isPresented:$nav.settings) { SettingsView() }
        .onChange(of:nav.settings) { _,open in Sounds.shared.play(open ? .open : .close) }
        // Once the first screen is there: making them ready is work, and one that is needed before makes itself ready.
        .task { try? await Task.sleep(for:.seconds(2)); if !Task.isCancelled { Sounds.shared.warm() } }
        .onChange(of:Foreground.shared.destination,initial:true) { _,talk in
            guard let talk else { return }
            Foreground.shared.destination = nil
            guard store.pairing != nil else { return }
            nav.settings = false; nav.place = .chats; nav.open(.talk(talk))
        }
        // A link with a code, from the camera or from the computer: it pairs only when the user says so.
        // A touch on the island opens its conversation.
        .onOpenURL { url in
            if let page = WidgetLink.page(url), store.pairing != nil { UIApplication.shared.open(page); return }
            guard url.scheme == "bruh" else { return }
            nav.settings = false
            if url.host() != "abrir" { store.invitation = url.absoluteString }
            else if store.pairing != nil, let talk = URLComponents(url:url,resolvingAgainstBaseURL:false)?.queryItems?.first(where:{ $0.name == "talk" })?.value { nav.place = .chats; nav.open(.talk(talk)) }
        }
        // The code goes with the alert: closing it forgets the invitation before anything the button starts gets to run.
        .alert(store.pairing == nil ? "¿Emparejar este teléfono?" : "¿Emparejar de nuevo?",isPresented:Binding { store.invitation != nil } set: { if !$0 { store.invitation = nil } },presenting:store.invitation) { code in
            Button("Emparejar") { Task { await store.accept(code) } }
            Button("Cancelar",role:.cancel) {}
        } message: { _ in Text(store.pairing.map { "Se sustituirá el enlace con \($0.computer.name)." } ?? "Con el ordenador que mostró el código.") }
        // On the window itself, so that sheets follow it too, and going back to the system's works.
        .onChange(of:theme,initial:true) {
            let style:UIUserInterfaceStyle = switch theme { case .system: .unspecified; case .light: .light; case .dark: .dark }
            for case let scene as UIWindowScene in UIApplication.shared.connectedScenes { for window in scene.windows { window.overrideUserInterfaceStyle = style } }
        }
        .onChange(of:width,initial:true) { nav.wide = width == .regular }
        .overlay(alignment:.top) { NoticeView() }
        .modifier(Splash())
        .sensoryFeedback(.error,trigger:store.notice) { $1 != nil }
        .sensoryFeedback(.warning,trigger:store.approvals.count) { $1 > $0 }
        #if DEBUG
        .task { await demo() }
        #endif
    }
    #if DEBUG
    /// For photographs in the simulator: `BRUH_CODE` pairs with the made-up computer and `BRUH_SCREEN` opens one screen
    /// (`settings`, a place, `new`, or a conversation). `BRUH_WELCOME` opens the welcome instead.
    private func demo() async {
        let asked = ProcessInfo.processInfo.environment
        if asked["BRUH_OPEN"] == "caras" { await faces(); return }
        if let code = asked["BRUH_CODE"] { store.forget(); try? await store.pair(code) }
        // The welcome, on a phone with nobody paired; it reads which step by itself.
        if asked["BRUH_WELCOME"] != nil { store.forget(); store.welcoming = true; return }
        guard let screen = asked["BRUH_SCREEN"] else { return }
        if screen == "pair" { store.forget(); store.welcoming = false; return }
        try? await Task.sleep(for:.seconds(1.5))
        if screen == "settings" { nav.settings = true }
        else if let to = Place(rawValue:screen) { nav.place = to }
        else { nav.open(screen == "new" ? .new(project:"") : .talk(screen)) }
    }
    /// His face for the island, which cannot run the figure: drawn here and kept in `Isla/Caras.xcassets`.
    private func faces() async {
        for (name,mood) in [("Baila",Mood.delighted),("Quieto",.calm)] {
            var motion = Motion()
            motion.sphere = true; motion.still = true
            motion.set(mood:mood,colors:Mood.calm.colors,dots:false,ascii:false)
            for _ in 0..<60 { motion.tick(1/60) }
            guard let made = try? await Renderer.shared.value.picture(motion.u,width:310,height:326) else { continue }
            // The air round the head stays out.
            guard let head = made.cropping(to:CGRect(x:51,y:59,width:208,height:208)) else { continue }
            try? UIImage(cgImage:head).pngData()?.write(to:.documentsDirectory.appending(path:name+".png"))
        }
    }
    #endif
}

/// On a wide screen: the lists at the side and one conversation open.
private struct Split:View {
    @Environment(Nav.self) private var nav
    var body:some View {
        NavigationSplitView {
            Shell().toolbar(.hidden,for:.navigationBar).navigationSplitViewColumnWidth(min:340,ideal:380)
        } detail: {
            TalkView(route:nav.detail).id(nav.detail)
        }
    }
}
#if DEBUG
/// For photographs in the simulator: `BRUH_OPEN` says what a finger would open on the screen asked for.
enum Demo {
    static func open(_ what:String) -> Bool { ProcessInfo.processInfo.environment["BRUH_OPEN"] == what }
}
#endif
