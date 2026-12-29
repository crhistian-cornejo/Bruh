import SwiftUI

/// Something that waits for the user: what it is, exactly what would be done, and the answer.
struct ApprovalCard:View {
    let approval:Approval
    /// The task it belongs to, when it is not already on the screen.
    var task:String?
    var place:String?
    /// Where its conversation is, when it can be opened from here.
    var open:(() -> Void)?
    @Environment(Store.self) private var store
    @Environment(\.dynamicTypeSize) private var type
    /// Kept in the store: the card goes away while one writes in the field below, and comes back as it was.
    private var chosen:[Int:Set<String>] { get { store.replies[approval.id]?.chosen ?? [:] } nonmutating set { store.replies[approval.id,default:.init()].chosen = newValue } }
    private var own:[Int:String] { get { store.replies[approval.id]?.own ?? [:] } nonmutating set { store.replies[approval.id,default:.init()].own = newValue } }

    private var answers:[[String]] {
        approval.questions.indices.map { index in
            let words = own[index,default:""].trimmingCharacters(in:.whitespacesAndNewlines)
            // In the order they are shown.
            return approval.questions[index].choices.map(\.label).filter { chosen[index]?.contains($0) == true }+(words.isEmpty ? [] : [words])
        }
    }
    var body:some View {
        VStack(alignment:.leading,spacing:12) {
            HStack(alignment:app.isEmpty ? .firstTextBaseline : .center,spacing:app.isEmpty ? 8 : 10) {
                // About an app, its logo leads; what can destroy or send keeps its lock beside the words.
                if app.isEmpty { sign } else { AppMark(name:app,size:30) }
                Text(approval.title).font(.headline)
                if !app.isEmpty && approval.delicate { sign.foregroundStyle(Color.ink2) }
                Spacer(minLength:0)
                if let place { Text(place).font(.caption.monospacedDigit()).foregroundStyle(.secondary) }
            }
            if let task {
                if let open {
                    Button(action:open) { HStack(spacing:5) { Text(task).lineLimit(2).multilineTextAlignment(.leading); Image(systemName:"chevron.right").imageScale(.small) }.font(.subheadline).foregroundStyle(Color.ink2).contentShape(.rect) }
                        .buttonStyle(Press(scale:0.97)).padding(.top,-6)
                } else { Text(task).font(.subheadline).foregroundStyle(Color.ink2).lineLimit(2).padding(.top,-6) }
            }
            if !approval.detail.isEmpty { Detail(text:approval.detail) }
            ForEach(Array(approval.questions.enumerated()),id:\.offset) { index,question in ask(question,index) }
            // With large text, one over the other: what is being allowed is never cut.
            (type > .xxLarge ? AnyLayout(VStackLayout(spacing:10)) : AnyLayout(HStackLayout(spacing:10))) {
                Button { Task { await store.answer(approval,yes:false) } } label: { Text(approval.questions.isEmpty ? String(localized:"No") : String(localized:"Omitir")).frame(maxWidth:.infinity) }.buttonStyle(Pill())
                Button { Task { await store.answer(approval,yes:true,choices:approval.questions.isEmpty ? [] : answers) } } label: { Text(approval.questions.isEmpty ? yes : String(localized:"Responder")).frame(maxWidth:.infinity) }.buttonStyle(Pill(filled:true)).disabled(answers.contains(where:\.isEmpty))
            }
        }
        .card()
        .sensoryFeedback(.selection,trigger:chosen)
        // The icon of an app Bruh brings no logo of comes with what the computer says of its setup.
        .task { if !app.isEmpty && Marks.image(app) == nil && store.setup == nil { await store.loadSetup() } }
    }
    private var app:String { approval.app ?? "" }
    /// What is about to happen, when the computer has a better word for it than allowing.
    private var yes:String { approval.yes.flatMap { $0.isEmpty ? nil : $0 } ?? String(localized:"Permitir una vez") }
    private var sign:some View {
        Image(systemName:approval.delicate ? "lock.fill" : approval.questions.isEmpty ? "hand.raised.fill" : "questionmark.bubble.fill").font(.footnote).accessibilityHidden(true)
    }
    private func ask(_ question:Question,_ index:Int) -> some View {
        VStack(alignment:.leading,spacing:8) {
            Text(question.text).font(.subheadline.weight(.medium)).fixedSize(horizontal:false,vertical:true)
            ForEach(question.choices,id:\.label) { choice in
                let on = chosen[index]?.contains(choice.label) == true
                Button {
                    if question.several { chosen[index,default:[]].formSymmetricDifference([choice.label]) } else { chosen[index] = on ? [] : [choice.label]; own[index] = "" }
                } label: {
                    HStack(spacing:10) {
                        Image(systemName:on ? "checkmark.circle.fill" : "circle").foregroundStyle(on ? .primary : .tertiary)
                        VStack(alignment:.leading,spacing:1) {
                            Text(choice.label).font(.subheadline.weight(.medium))
                            if !choice.detail.isEmpty { Text(choice.detail).font(.caption).foregroundStyle(.secondary) }
                        }
                        Spacer(minLength:0)
                    }
                    .padding(.horizontal,12).padding(.vertical,8).frame(minHeight:44).contentShape(.rect)
                    .background(.primary.opacity(on ? 0.09 : 0.04),in:.rect(cornerRadius:14,style:.continuous))
                }
                .buttonStyle(.plain).accessibilityAddTraits(on ? .isSelected : [])
            }
            TextField("Otra respuesta",text:Binding { own[index,default:""] } set: { own[index] = $0; if !$0.isEmpty && !question.several { chosen[index] = [] } },axis:.vertical)
                .font(.subheadline).lineLimit(1...3).padding(.horizontal,12).padding(.vertical,11).background(.primary.opacity(0.04),in:.rect(cornerRadius:14,style:.continuous))
        }
    }
    /// All of it can be read: a long one scrolls in its place.
    private struct Detail:View {
        let text:String
        @State private var tall:CGFloat = 0
        var body:some View {
            ScrollView {
                Text(text).font(.footnote.monospaced()).textSelection(.enabled).frame(maxWidth:.infinity,alignment:.leading).padding(12)
                    .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .frame(height:min(max(tall,42),150)).scrollBounceBehavior(.basedOnSize)
            .background(.primary.opacity(0.06),in:.rect(cornerRadius:14,style:.continuous))
        }
    }
}

/// The cards that wait, one beside the other, «1 de 3».
struct Deck:View {
    let approvals:[Approval]
    var titled = false
    /// The most it may take from the screen. A taller card scrolls in its place, so its buttons are always reachable.
    var limit:CGFloat = .infinity
    @Environment(Store.self) private var store
    @State private var place:String?
    @State private var tall = [String:CGFloat]()
    private func height(_ id:String) -> CGFloat { min(tall[id] ?? 200,max(limit,180)) }
    /// As tall as the card in front, not as the tallest: the others would cover the conversation for nothing.
    private var front:CGFloat { (approvals.first { $0.id == place } ?? approvals.first).map { height($0.id) } ?? 0 }
    var body:some View {
        ScrollView(.horizontal,showsIndicators:false) {
            HStack(alignment:.bottom,spacing:10) {
                ForEach(Array(approvals.enumerated()),id:\.element.id) { index,approval in
                    ScrollView {
                        ApprovalCard(approval:approval,task:titled ? store.talk(approval.talk)?.title : nil,place:approvals.count > 1 ? String(localized:"\(index+1) de \(approvals.count)") : nil)
                            .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { tall[approval.id] = $0 }
                    }
                        .scrollBounceBehavior(.basedOnSize).scrollEdgeEffectHidden(true,for:.all).frame(height:height(approval.id)).clipShape(.rect(cornerRadius:Radius.card,style:.continuous))
                        .containerRelativeFrame(.horizontal)
                        .lifted(1.6)
                        .transition(.scale(scale:0.92,anchor:.bottom).combined(with:.opacity))
                }
            }
            .scrollTargetLayout().frame(height:front,alignment:.bottom)
        }
        .scrollTargetBehavior(.viewAligned).scrollPosition(id:$place).contentMargins(.horizontal,16,for:.scrollContent).scrollClipDisabled().scrollEdgeEffectHidden(true,for:.all)
        .frame(height:front).animation(.smooth(duration:0.25),value:front)
        .sensoryFeedback(.selection,trigger:place) { $0 != nil && $1 != nil }
    }
}
