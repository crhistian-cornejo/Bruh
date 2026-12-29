import SwiftUI

/// Everything he has in hand, by what it asks of the user.
struct TasksView:View {
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    var body:some View {
        Screen {
            TitleBar(title:"Tareas")
        } content: {
            if store.room == nil { Waiting() }
            else if store.talks.isEmpty { Empty(title:String(localized:"Nada en marcha"),text:String(localized:"Escribe una tarea y empiezo en tu ordenador.")) { Button("Nueva tarea") { nav.open(.new(project:"")) }.buttonStyle(Pill(filled:true)) }.padding(.top,90) }
            else {
                group("Te necesita",.needs)
                group("En marcha",.working)
                group("Listas",.ready)
                group("Anteriores",.idle,folded:true)
            }
        }
    }
    @ViewBuilder private func group(_ title:LocalizedStringResource,_ status:Status,folded:Bool = false) -> some View {
        let all = store.talks.filter { $0.status == status }.sorted { $0.at > $1.at }
        if !all.isEmpty {
            Fold(title,folded:folded) { Text("\(all.count)").monospacedDigit().contentTransition(.numericText(value:Double(all.count))) } content: {
                ForEach(all.prefix(30)) { TaskRow(talk:$0) }
            }
        }
    }
}

/// A task: two lines of what it is, what it is doing, and the folder as a small tag.
private struct TaskRow:View {
    let talk:Talk
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    @State private var reviewing = false
    @Environment(\.dynamicTypeSize) private var type
    var body:some View {
        Button { nav.open(.talk(talk.id)) } label: {
            HStack(alignment:.top,spacing:13) {
                AgentFace(seed:HomeView.seed(talk),size:30).padding(.top,2)
                VStack(alignment:.leading,spacing:5) {
                    Text(talk.title).lineLimit(2)
                    if !talk.line.isEmpty { Text(talk.line).font(.subheadline).foregroundStyle(Color.ink2).lineLimit(2).contentTransition(.opacity) }
                    if !talk.project.isEmpty || talk.changes != nil {
                        // Side by side while both can be read whole; with large text, one under the other.
                        let beside = type < .xxLarge
                        let tags = beside ? AnyLayout(HStackLayout(spacing:8)) : AnyLayout(VStackLayout(alignment:.leading,spacing:6))
                        tags {
                            if !talk.project.isEmpty { tag(talk.project) }
                            // Its own touch, over the row's: the files open and the conversation does not.
                            if let changes = talk.changes {
                                tag("+\(changes.added) −\(changes.removed)",opens:store.reviews).monospacedDigit()
                                    .contentShape(Rectangle().inset(by:-10))
                                    .highPriorityGesture(TapGesture().onEnded { Haptics.play(.tap); reviewing = true },including:store.reviews ? .all : .subviews)
                            }
                        }
                        .padding(.top,2)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength:4)
                let asks = store.approvals(of:talk.id).count
                if asks > 0 { Text("\(asks)").font(.footnote.weight(.semibold).monospacedDigit()).frame(minWidth:28,minHeight:28).overlay(Circle().strokeBorder(Color.line,lineWidth:1.2)).accessibilityLabel("\(asks) por responder") }
                else if talk.status == .working { Matrix(size:16).padding(.top,4) }
                else { Text(ago(talk.date)).font(.subheadline.monospacedDigit()).foregroundStyle(Color.ink2) }
            }
            .padding(.horizontal,8).padding(.vertical,10).frame(maxWidth:.infinity,alignment:.leading).contentShape(.rect)
        }
        .buttonStyle(RowPress()).zoomSource(.talk(talk.id))
        .accessibilityElement(children:.combine).accessibilityValue(talk.status.title)
        .accessibilityActions { if store.reviews && talk.changes != nil { Button("Ver los cambios") { reviewing = true } } }
        .modifier(TalkActions(talk:talk))
        .sheet(isPresented:$reviewing) { ChangesSheet(talk:talk.id,item:"") }
    }
    private func tag(_ text:String,opens:Bool = false) -> some View {
        HStack(spacing:5) {
            Text(text)
            if opens { Image(systemName:"chevron.right").font(.caption2.weight(.semibold)) }
        }
        .font(.footnote).foregroundStyle(Color.ink2).lineLimit(1).padding(.horizontal,9).padding(.vertical,4).background(Color.slab,in:.rect(cornerRadius:8,style:.continuous))
    }
}
