import SwiftUI

// What is asked while a task works and answered at once, without touching the task.

/// Who answered apart: a model, or the computer by itself from what it sees of the task.
private struct Apart:View {
    let quick:Quick
    var body:some View {
        HStack(spacing:5) {
            if quick.client.isEmpty { Image(systemName:"bolt").imageScale(.small) } else { ClientMark(client:quick.client,size:13) }
            // Until it is known who, nobody is named.
            if !(quick.client.isEmpty && quick.pending) { Text(quick.model.isEmpty ? String(localized:"Resumen en vivo") : quick.model).fontWeight(.semibold).lineLimit(1) }
        }
        .foregroundStyle(Color.ink2)
    }
}
/// The question and its answer, under the work.
struct QuickCard:View {
    let quick:Quick, talk:String
    @Environment(Store.self) private var store
    @State private var passing = false
    var body:some View {
        VStack(alignment:.trailing,spacing:8) {
            Text(quick.question).font(.subheadline).padding(.horizontal,14).padding(.vertical,9)
                .background(Color.soft,in:.rect(cornerRadius:Radius.bubble,style:.continuous))
                .frame(maxWidth:.infinity,alignment:.trailing).padding(.leading,48).accessibilityLabel("Tú: \(quick.question)")
            VStack(alignment:.leading,spacing:8) {
                HStack(spacing:8) {
                    Apart(quick:quick)
                    Text("Mientras trabaja").font(.caption2.weight(.medium)).foregroundStyle(Color.ink2).padding(.horizontal,8).padding(.vertical,3).background(Color.soft,in:.capsule)
                    Spacer(minLength:0)
                }
                .font(.caption)
                if quick.answer.isEmpty { Text("Respondiendo…").foregroundStyle(Color.ink2).modifier(Shimmer()) }
                else { Text(Answer.inline(quick.answer)).lineSpacing(2).textSelection(.enabled) }
                if store.stores && !quick.pending {
                    Button { pass() } label: {
                        Label("Pasar a la tarea",systemImage:"arrow.turn.down.right").font(.footnote.weight(.semibold)).foregroundStyle(Color.ink).frame(minHeight:32).contentShape(.rect)
                    }
                    .buttonStyle(Press(scale:0.96)).disabled(passing).opacity(passing ? 0.4 : 1)
                }
            }
            .font(.subheadline).card(14)
        }
    }
    private func pass() {
        passing = true; Haptics.play(.tap)
        // Refused, it can be tried again; taken, the card leaves with the next word of the computer.
        Task { if await !store.ask(.promote(talk:talk,id:quick.id)) { passing = false } }
    }
}
/// The same ones once the answer is done, folded into one line.
struct QuickNotes:View {
    let quick:[Quick]
    @State private var open = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        VStack(alignment:.leading,spacing:8) {
            Button { withAnimation(reduced ? nil : .snap) { open.toggle() }; Haptics.play(.select) } label: {
                HStack(spacing:6) {
                    Text("\(quick.count) consultas rápidas durante el turno").multilineTextAlignment(.leading)
                    Image(systemName:"chevron.right").imageScale(.small).rotationEffect(.degrees(open ? 90 : 0))
                }
                .font(.subheadline.weight(.medium)).foregroundStyle(Color.ink2).frame(minHeight:28).contentShape(.rect)
            }
            .buttonStyle(Press(scale:0.96)).accessibilityValue(open ? String(localized:"abiertos") : String(localized:"plegados"))
            if open {
                VStack(alignment:.leading,spacing:14) {
                    ForEach(quick) { one in
                        VStack(alignment:.leading,spacing:4) {
                            Text(one.question).fontWeight(.medium)
                            Apart(quick:one).font(.caption)
                            Text(Answer.inline(one.answer)).textSelection(.enabled)
                        }
                    }
                }
                .font(.footnote).transition(.opacity.combined(with:.offset(y:-6)))
            }
        }
    }
}
