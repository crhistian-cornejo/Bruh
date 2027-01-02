import SwiftUI

/// How the line with the computer is, at a corner: bars that search, or a cross when there is none. With a line there is nothing to say.
struct LineBadge:View {
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var symbol:String {
        switch store.reach {
        case .here,.finding: "cellularbars"
        case .away,.expired,.stranger: "xmark"
        }
    }
    var body:some View {
        Image(systemName:symbol)
            .font(.system(size:symbol == "xmark" ? 8 : 9,weight:.black))
            .symbolEffect(.variableColor.iterative,isActive:store.reach == .finding && !reduced)
            .contentTransition(.symbolEffect(.replace))
            .foregroundStyle(store.reach == .here || store.reach == .finding ? Color.ink2 : .paper)
            .frame(width:17,height:17)
            .background(store.reach == .here || store.reach == .finding ? Color.surface : .ink,in:.circle)
            .overlay(Circle().strokeBorder(Color.paper,lineWidth:1.5))
            .lifted(0.6)
            .animation(reduced ? nil : .snap,value:store.reach)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
    static func words(_ store:Store) -> String {
        switch store.reach {
        case .here: String(localized:"Conectado")+(store.link.map { " · "+way($0.via) } ?? "")
        case .finding: String(localized:"Buscando…")
        case .away: String(localized:"Sin conexión")
        case .expired: String(localized:"Acceso caducado")
        case .stranger: String(localized:"Sin emparejar")
        }
    }
    /// Which way the computer is reached, said shortly. Tailscale gives addresses of 100.64.0.0/10.
    static func way(_ address:String) -> String {
        let parts = address.split(separator:":").first?.split(separator:".").compactMap { Int($0) } ?? []
        if parts.count == 4 && parts[0] == 100 && (64...127).contains(parts[1]) || address.contains(".ts.net") { return "Tailscale" }
        // A room of the user's own relay: `link/src/relay.rs`.
        if address.hasPrefix("r-") { return String(localized:"Desde fuera") }
        return String(localized:"En esta red")
    }
}

/// What has to be said about the line on a screen: the long explanation the first time it fails, and, when the computer no longer
/// knows this phone, the way straight to pairing again. The rest of the time the badge says it all.
struct LineCard:View {
    @Environment(Store.self) private var store
    @State private var pairing = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        Group {
            if store.reach == .stranger {
                card("qrcode.viewfinder","Sin emparejar",String(localized:"Tu ordenador ya no conoce este teléfono."),action:"Emparejar") { pairing = true }
            } else if case .expired(let why) = store.reach {
                card("clock.badge.exclamationmark","Acceso caducado",why,action:"Pedir renovación") { Task { await store.requestAccess("write",reason:String(localized:"Renovar acceso")) } }
            } else if let prompt = store.accessPrompt {
                card("lock.shield","Permiso insuficiente",prompt.localizedDescription,action:"Pedir permiso") { Task { await store.requestAccess(prompt.needed ?? "all") } }
            } else if let why = store.explaining {
                card("wifi.slash","Sin conexión",why,action:"Entendido") { store.understood() }
            }
        }
        .transition(.asymmetric(insertion:.scale(scale:0.95,anchor:.top).combined(with:.opacity),removal:.opacity))
        .animation(reduced ? nil : .snap,value:store.explaining)
        .sheet(isPresented:$pairing) { PairView(close:{ pairing = false }) }
    }
    private func card(_ symbol:String,_ title:LocalizedStringKey,_ text:String,action:LocalizedStringKey,run:@escaping () -> Void) -> some View {
        HStack(alignment:.top,spacing:13) {
            Image(systemName:symbol).font(.system(size:19,weight:.medium)).frame(width:28).padding(.top,2)
            VStack(alignment:.leading,spacing:3) {
                Text(title).font(.body.weight(.semibold))
                Text(text).font(.subheadline).foregroundStyle(Color.ink2).fixedSize(horizontal:false,vertical:true)
                Button(action,action:run).buttonStyle(Pill(filled:true)).padding(.top,8)
            }
            Spacer(minLength:0)
        }
        .card()
    }
}
