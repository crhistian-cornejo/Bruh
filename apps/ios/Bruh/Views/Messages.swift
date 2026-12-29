import SwiftUI
import UIKit

/// The message about to be answered, while the field is being written.
struct Cite:Equatable { let id:String, author:String, text:String }

/// An author as it is read: «Tú» and «Lienzo» travel like that between the phone and the computer.
func authorShown(_ author:String) -> String { author == "Tú" ? String(localized:"Tú") : author == "Lienzo" ? String(localized:"Lienzo") : author }

/// The piece a message answers, over its words: a bar, who said it and two lines at most. Touching it goes there.
struct Cited:View {
    let quote:Quote
    var mine = false
    var go:((String) -> Void)?
    var body:some View {
        HStack(spacing:9) {
            if !mine { bar }
            VStack(alignment:mine ? .trailing : .leading,spacing:1) {
                if !quote.author.isEmpty { Text(authorShown(quote.author)).font(.caption.weight(.semibold)).foregroundStyle(Color.ink2) }
                Text(quote.text).font(.footnote).foregroundStyle(Color.ink2).lineLimit(2).truncationMode(.tail).multilineTextAlignment(mine ? .trailing : .leading)
            }
            if mine { bar }
        }
        .fixedSize(horizontal:false,vertical:true).contentShape(.rect)
        .onTapGesture { if let go, !quote.to.isEmpty { go(quote.to); Haptics.play(.select) } }
        .accessibilityElement(children:.ignore).accessibilityLabel("En respuesta a \(authorShown(quote.author)): \(quote.text)")
        .accessibilityAddTraits(go != nil && !quote.to.isEmpty ? .isButton : [])
    }
    private var bar:some View { Capsule().fill(Color.ink3).frame(width:2.5) }
}

/// The thin line where another model takes over. Each answer keeps the name of the one that gave it.
struct Handoff:View {
    let client:String, model:String
    /// Over the user's message at `index`, who answers it when it is not who answered last.
    static func after(_ items:[Item],_ index:Int) -> Item? {
        guard items[index].mine else { return nil }
        let speaks = { (i:Item) in !i.mine && !i.model.isEmpty && i.agent.isEmpty }
        guard let before = items[..<index].last(where:speaks), let next = items[(index+1)...].prefix(while:{ !$0.mine }).first(where:speaks) else { return nil }
        return next.model == before.model ? nil : next
    }
    var body:some View {
        HStack(spacing:10) {
            line
            HStack(spacing:5) {
                Text("Continúa con").foregroundStyle(Color.ink2)
                if !client.isEmpty { ClientMark(client:client,size:13) }
                Text(model).fontWeight(.medium).foregroundStyle(Color.ink2)
            }
            .font(.caption).lineLimit(1).fixedSize()
            line
        }
        .padding(.vertical,6).accessibilityElement(children:.ignore).accessibilityLabel("Continúa con \(model)")
    }
    private var line:some View { Rectangle().fill(Color.soft).frame(height:1) }
}

/// What one says, with the words it answers, if any, over it.
struct Mine:View {
    let text:String
    var reply:Quote?
    var go:((String) -> Void)?
    /// With a computer from before, a reply travels as a Markdown quote inside the words.
    private var parts:(quote:Quote?,words:String) {
        if let reply { return (reply,text) }
        guard text.hasPrefix("> "), let cut = text.range(of:"\n\n") else { return (nil,text) }
        return (Quote(to:"",author:"",text:String(text[..<cut.lowerBound].dropFirst(2))),String(text[cut.upperBound...]))
    }
    var body:some View {
        let (quote,words) = parts
        VStack(alignment:.trailing,spacing:6) {
            if let quote { Cited(quote:quote,mine:true,go:go).padding(.leading,24) }
            // A quote can go alone.
            if !words.isEmpty {
                Text(words).foregroundStyle(.white).padding(.horizontal,17).padding(.vertical,11)
                    .background(Color.bubble,in:.rect(cornerRadius:Radius.bubble,style:.continuous))
                    .contentShape(.contextMenuPreview,RoundedRectangle(cornerRadius:Radius.bubble,style:.continuous))
                    .accessibilityLabel("Tú: \(words)")
            }
        }
        .frame(maxWidth:.infinity,alignment:.trailing).padding(.leading,48)
    }
}

/// An agent over what it said: its head, its name and the model under it.
struct Signed:View {
    let agent:Agent?
    let name:String, model:String
    var client = ""
    var body:some View {
        HStack(spacing:11) {
            AgentHead(colors:agent?.colors ?? [],size:30)
            VStack(alignment:.leading,spacing:0) {
                Text(name).font(.subheadline.weight(.semibold))
                if !model.isEmpty {
                    HStack(spacing:4) {
                        if !client.isEmpty { ClientMark(client:client,size:12) }
                        Text(model).font(.caption).foregroundStyle(Color.ink2)
                    }
                }
            }
            .lineLimit(1)
        }
        .accessibilityElement(children:.combine)
    }
}

/// A message of the conversation. Holding it lifts it with what can be done; sliding it to the left quotes it.
struct Message:View {
    let item:Item
    let talk:String
    var go:((String) -> Void)?
    let quote:(Cite) -> Void
    @Environment(Store.self) private var store
    @Environment(\.showWork) private var showWork
    @State private var copied = false
    private var key:String { talk+"/"+item.id }
    /// The ones the computer has; with a computer from before, this phone's own.
    private var faces:[String] { store.synced ? ["👍","❤️","😂","😮","🎉","👀"] : ["👍","❤️","😂","🎯","👀"] }
    /// What is being written is not a message yet.
    private var made:Bool { !item.id.hasPrefix("vivo-") }
    private var mine:String {
        guard store.synced else { return store.reactions[key] ?? "" }
        return store.feeling[key] ?? item.reactions.first { $0.by.isEmpty }?.emoji ?? ""
    }
    private var felt:[Reaction] {
        item.reactions.filter { !$0.by.isEmpty }+(mine.isEmpty ? [] : [Reaction(by:"",emoji:mine)])
    }
    private var cite:Cite {
        let author = item.mine ? "Tú" : !item.agent.isEmpty ? item.agent : item.model.isEmpty ? "Bruh" : item.model
        return Cite(id:item.id,author:author,text:Self.cut(item.text))
    }
    var body:some View {
        VStack(alignment:item.mine ? .trailing : .leading,spacing:6) {
            if item.mine {
                if !item.pictures.isEmpty { MessagePictures(talk:talk,item:item) }
                if !item.files.isEmpty { MessageFiles(talk:talk,item:item) }
                Mine(text:item.text,reply:item.reply,go:go).contextMenu { menu }
                // On the corner of the bubble, as a sticker.
                if !felt.isEmpty { pills.padding(.top,-14).padding(.trailing,10) }
            }
            else { answer.contentShape(.contextMenuPreview,RoundedRectangle(cornerRadius:Radius.card,style:.continuous)).contextMenu { menu } }
        }
        .frame(maxWidth:.infinity,alignment:item.mine ? .trailing : .leading)
        .modifier(SwipeToQuote { if made { quote(cite) } })
        .accessibilityAction(named:"Responder") { if made { quote(cite) } }
    }
    /// One each: the user's goes away with a touch, and whoever else reacted is named.
    private var pills:some View {
        HStack(spacing:5) {
            ForEach(felt,id:\.by) { one in
                let own = one.by.isEmpty
                Button { if own { react("") } } label: {
                    HStack(spacing:4) {
                        Text(one.emoji)
                        if !own { Text(one.by).font(.caption2.weight(.medium)).foregroundStyle(Color.ink2) }
                    }
                    .font(.footnote).padding(.horizontal,9).padding(.vertical,4).background(Color.soft,in:.capsule)
                    .overlay(Capsule().strokeBorder(Color.paper,lineWidth:2))
                }
                .buttonStyle(Press()).allowsHitTesting(own)
                .accessibilityLabel(own ? String(localized:"Tu reacción \(one.emoji)") : String(localized:"\(one.by) reaccionó \(one.emoji)")).accessibilityHint(own ? String(localized:"Quitarla") : "")
                .transition(.scale(scale:0.3).combined(with:.opacity))
            }
        }
    }
    private func react(_ face:String) {
        if store.synced { store.react(talk,item.id,face) }
        else { withAnimation(.press) { store.reactions[key] = face.isEmpty ? nil : face } }
    }
    /// The beginning of what was said, enough to know which one.
    static func cut(_ text:String) -> String {
        // What is inside a fence (code, or a block that is drawn) says nothing when quoted.
        var fenced = false
        let lines = text.split(whereSeparator:\.isNewline).filter { line in
            if line.hasPrefix("```") { fenced.toggle(); return false }
            return !fenced && !line.hasPrefix(">")
        }
        .joined(separator:" ")
        // Without the marks of Markdown, as the computer cuts it.
        let flat = String(Answer.inline(lines).characters).trimmingCharacters(in:CharacterSet(charactersIn:"#-* \u{202F}"))
        return flat.count > 70 ? flat.prefix(70).trimmingCharacters(in:.whitespaces)+"…" : flat
    }
    @ViewBuilder private var menu:some View {
        if made {
            ControlGroup {
                // The one already there takes itself off.
                ForEach(faces,id:\.self) { face in Button(face) { react(mine == face ? "" : face); Haptics.play(.tap) } }
            }
            // A reaction is the whole errand: the menu leaves with it.
            .controlGroupStyle(.palette).menuActionDismissBehavior(.enabled)
            Button("Responder",systemImage:"arrowshape.turn.up.left") { quote(cite) }
        }
        Button("Copiar",systemImage:"doc.on.doc") { copy() }
        if !item.text.isEmpty { Button(reading ? String(localized:"Detener") : String(localized:"Escuchar"),systemImage:reading ? "stop.fill" : "speaker.wave.2") { listen() } }
    }
    private var reading:Bool { Voice.shared.reading == key }
    private func listen() { Voice.shared.toggle(key,item.text) }
    private func copy() {
        UIPasteboard.general.string = item.text; copied = true; Haptics.play(.select); Sounds.shared.play(.copy)
        Task { try? await Task.sleep(for:.seconds(1.6)); copied = false }
    }
    private var answer:some View {
        VStack(alignment:.leading,spacing:12) {
            if !item.agent.isEmpty { Signed(agent:store.agent(item.agent),name:item.agent,model:item.model,client:item.client) }
            if let reply = item.reply { Cited(quote:reply,go:go) }
            if !item.parts.isEmpty {
                ForEach(item.parts) { part in
                    if part.words.isEmpty { StretchView(talk:talk,item:item,part:part,show:showWork.map { show in { show(item.id) } }) }
                    else { Prose(text:part.words).environment(\.itemFiles,item.files) }
                }
            } else if !item.steps.isEmpty {
                let show = showWork.map { show in { show(item.id) } }
                if item.sights.isEmpty { Walk(steps:item.steps,show:show) }
                else { Sights(talk:talk,item:item,live:!made && store.pages[talk]?.draft.isEmpty != false) { free in Walk(steps:item.steps,show:show,free:free) } }
            }
            let quick = item.quick.filter { !$0.question.isEmpty }
            if !quick.isEmpty { QuickNotes(quick:quick) }
            if !item.close.isEmpty { Prose(text:item.close).environment(\.itemFiles,item.files) }
            if item.failed { Label("No terminó",systemImage:"exclamationmark.circle").font(.footnote.weight(.medium)) }
            if !item.pictures.isEmpty { MessagePictures(talk:talk,item:item) }
            if !item.files.isEmpty { MessageFiles(talk:talk,item:item) }
            if let changes = item.changes {
                ChangesButton(talk:talk,item:item.id) { opens in ChangesLabel(changes:changes,opens:opens).padding(.horizontal,14).padding(.vertical,9).background(Color.soft,in:.capsule) }
            }
            if !felt.isEmpty { pills }
            if !item.text.isEmpty {
                HStack(spacing:4) {
                    Button(action:copy) { Image(systemName:copied ? "checkmark" : "doc.on.doc").contentTransition(.symbolEffect(.replace)).frame(minWidth:24,minHeight:30,alignment:.leading).contentShape(.rect) }
                        .buttonStyle(Press()).accessibilityLabel(copied ? String(localized:"Copiado") : String(localized:"Copiar la respuesta"))
                    if made {
                        Button(action:listen) { Image(systemName:reading ? "stop.fill" : "speaker.wave.2").contentTransition(.symbolEffect(.replace)).frame(minWidth:24,minHeight:30).contentShape(.rect) }
                            .buttonStyle(Press()).accessibilityLabel(reading ? String(localized:"Detener") : String(localized:"Escuchar")).padding(.trailing,4)
                    }
                    Text(Date(timeIntervalSince1970:item.at),format:.dateTime.hour().minute()).monospacedDigit()
                    // A signed answer already says it over itself.
                    if !item.model.isEmpty && item.agent.isEmpty {
                        Text("·")
                        if !item.client.isEmpty { ClientMark(client:item.client,size:13) }
                        Text(item.model).lineLimit(1)
                    }
                }
                .font(.caption).foregroundStyle(Color.ink2).padding(.top,-4)
            }
        }
        .frame(maxWidth:.infinity,alignment:.leading)
    }
}

/// The steps he took, folded into one line.
private struct Walk:View {
    let steps:[String]
    /// To what each one ran and said; only with a computer that tells it.
    var show:(() -> Void)?
    /// Left at the end of its line for what was seen.
    var free:CGFloat = 0
    @State private var open = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        VStack(alignment:.leading,spacing:8) {
            Button { withAnimation(reduced ? nil : .snap) { open.toggle() }; Haptics.play(.select) } label: {
                HStack(spacing:6) {
                    Text("\(steps.count) pasos")
                    Image(systemName:"chevron.right").imageScale(.small).rotationEffect(.degrees(open ? 90 : 0))
                }
                .font(.subheadline.weight(.medium)).foregroundStyle(Color.ink2).lineLimit(1).frame(minHeight:free > 0 ? Flight.line : 28).contentShape(.rect)
            }
            .buttonStyle(Press(scale:0.96)).padding(.trailing,free).accessibilityValue(open ? String(localized:"abiertos") : String(localized:"plegados"))
            if open {
                VStack(alignment:.leading,spacing:8) {
                    ForEach(Array(steps.enumerated()),id:\.offset) { _,step in
                        HStack(alignment:.firstTextBaseline,spacing:10) { Circle().fill(Color.ink3).frame(width:5,height:5).alignmentGuide(.firstTextBaseline) { $0[.bottom]+3 }; Text(step) }
                    }
                    if let show {
                        Button { Haptics.play(.tap); show() } label: {
                            Label("Ver actividad",systemImage:"terminal").font(.footnote.weight(.semibold)).foregroundStyle(Color.ink).frame(minHeight:32).contentShape(.rect)
                        }
                        .buttonStyle(Press(scale:0.96))
                    }
                }
                .font(.footnote).foregroundStyle(Color.ink2).transition(.opacity.combined(with:.offset(y:-6)))
            }
        }
    }
}

/// Slide a message to the left and let go to answer it. A UIKit pan, so that it never fights the scroll, the sideways
/// tables or the swipe that goes back.
private struct SwipeToQuote:ViewModifier {
    let done:() -> Void
    @State private var pulled:CGFloat = 0
    @State private var armed = false
    func body(content:Content) -> some View {
        content.offset(x:pulled)
            .overlay(alignment:.trailing) {
                if pulled < 0 {
                    Image(systemName:"arrowshape.turn.up.left.fill").font(.footnote).foregroundStyle(armed ? Color.paper : .ink2)
                        .frame(width:32,height:32).background(armed ? Color.ink : .soft,in:.circle)
                        .scaleEffect(min(1,-pulled/56)).opacity(min(1,-pulled/40)).offset(x:10).animation(.press,value:armed)
                        .accessibilityHidden(true)
                }
            }
            .gesture(Sideways { x,over in
                if over {
                    if armed { done() }
                    armed = false
                    withAnimation(.snap) { pulled = 0 }
                } else {
                    // It resists more the further it goes.
                    pulled = x < 0 ? -90*(1-exp(x/120)) : 0
                    let now = pulled < -50
                    if now != armed { armed = now; if now { Haptics.play(.lift) } }
                }
            })
    }
}
