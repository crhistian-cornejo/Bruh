import SwiftUI

/// What waits for the user, each with its answer, and what finished and nobody has looked at.
struct NoticesView:View {
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    var body:some View {
        Screen {
            TitleBar(title:"Avisos")
        } content: {
            let asks = store.approvals, done = store.talks.filter { $0.status == .ready }.sorted { $0.at > $1.at }
            if store.room == nil { Waiting() }
            else if asks.isEmpty && done.isEmpty { Empty(title:String(localized:"Nada te espera"),text:String(localized:"Cuando necesite un sí o algo esté listo, aparece aquí.")).padding(.top,110) }
            else {
                if !asks.isEmpty {
                    VStack(spacing:14) {
                        ForEach(asks) { approval in
                            ApprovalCard(approval:approval,task:store.talk(approval.talk)?.title,open:{ nav.open(.talk(approval.talk)) })
                                .zoomSource(.talk(approval.talk))
                                .transition(.asymmetric(insertion:.opacity,removal:.scale(scale:0.9).combined(with:.opacity)))
                        }
                    }
                    .padding(.horizontal,2)
                }
                if !done.isEmpty { Fold("Listas para revisar") { ForEach(done) { TalkRow(talk:$0) } } }
            }
        }
    }
}
