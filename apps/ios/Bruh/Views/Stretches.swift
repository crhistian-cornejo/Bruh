import SwiftUI

/// While something works, what is over it only goes up: the room that a folded list or a small picture leaves stays under it, and what
/// comes next takes it. Once it is over that room is given back slowly.
@Observable final class Steady {
    private(set) var least:CGFloat = 0
    @ObservationIgnored private var tall:CGFloat = 0
    func measured(_ now:CGFloat,working:Bool) { tall = now; if working { least = max(least,now) } }
    /// Something was opened or folded by hand: it pushes what comes after, as it was asked to.
    func byHand() { least = 0 }
    func over(still:Bool) {
        guard least > tall, !still else { least = 0; return }
        withAnimation(.timingCurve(0.4,0,0.2,1,duration:0.9).delay(0.42)) { least = tall } completion:{ self.least = 0 }
    }
}

/// A stretch of the work of an answer: a line that says what is being done or was done and under it its steps, that go up as they
/// come (`Belt`). When it is over it folds into its line, where it is. Touched, it opens all of them as a list.
struct StretchView:View {
    let talk:String, item:Item, part:Stretch
    /// To what each step ran and said; only with a computer that tells it.
    var show:(() -> Void)?
    @Environment(Store.self) private var store
    @Environment(Steady.self) private var steady:Steady?
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var open = false
    /// Its steps are going up. The message that takes the place of the turn begins as the turn was, and folds.
    @State private var going:Bool

    init(talk:String,item:Item,part:Stretch,show:(() -> Void)?) {
        (self.talk,self.item,self.part,self.show) = (talk,item,part,show)
        _going = State(initialValue:part.live || Going.last[talk] == part.id)
    }
    /// Without the whole process, only what it sees and where it looks goes up; the list always has them all.
    private var rising:[Stride] { part.strides.filter { $0.kind != "think" && (part.whole || !part.live || ["look","web","pages"].contains($0.kind)) } }
    /// What it has in front: the picture of its last step, or the one before while the next is being opened.
    private var front:String? {
        guard part.live else { return nil }
        for one in part.strides.reversed() where one.kind != "think" { if let last = one.sights.last { return last }; if one.kind != "look" { return nil } }
        return nil
    }
    var body:some View {
        let names = Set(part.strides.flatMap(\.sights))
        Sights(talk:talk,item:item,sights:item.sights.filter { names.contains($0.id) },front:front) { free in
            VStack(alignment:.leading,spacing:0) {
                Button { steady?.byHand(); withAnimation(reduced ? nil : .rise) { open.toggle() }; Haptics.play(.select) } label: { StretchLine(part:part,line:store.talk(talk)?.line ?? "",agent:store.agents.first { $0.id == talk },open:open,free:free) }
                    .buttonStyle(Press(scale:0.98)).disabled(part.strides.isEmpty)
                    .accessibilityValue(open ? String(localized:"abiertos") : String(localized:"plegados"))
                if open { list.transition(.opacity.combined(with:.offset(y:-8))) }
                else if going { Belt(strides:rising).padding(.top,2)
                    // Out of the way before what comes after goes up to its place.
                    .transition(.asymmetric(insertion:.opacity,removal:.opacity.animation(.easeIn(duration:0.13)))) }
            }
        }
        .onChange(of:part.live,initial:true) { _,live in
            if live { Going.last[talk] = part.id; going = true }
            else if going {
                if Going.last[talk] == part.id { Going.last[talk] = nil }
                withAnimation(reduced ? nil : .fold) { going = false }
            }
        }
    }
    private var list:some View {
        VStack(alignment:.leading,spacing:0) {
            if part.more > 0 { Text("Antes hubo \(part.more) pasos más: están en el ordenador.").font(.footnote).foregroundStyle(Color.ink2).padding(.vertical,6) }
            ForEach(part.strides) { StrideRow(stride:$0,tall:34) }
            if let show {
                Button { Haptics.play(.tap); show() } label: {
                    Label("Ver actividad",systemImage:"arrow.up.right").font(.footnote.weight(.semibold)).foregroundStyle(Color.ink).frame(minHeight:44).contentShape(.rect)
                }
                .buttonStyle(Press(scale:0.96))
            }
        }
    }
}

/// The stretch each conversation had at work, for the message that takes the place of its turn.
private enum Going { static var last = [String:String]() }

/// The line of a stretch: the dots and what it does, that changes as it goes on; once over, what it did, how long it took and what failed.
private struct StretchLine:View {
    let part:Stretch
    /// What the conversation says of itself, for when the step has nothing to say.
    let line:String
    let agent:Agent?
    let open:Bool, free:CGFloat
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var said:String
    /// Since when it says it: what goes by in a blink is not read.
    @State private var since = Date.distantPast

    /// What it says at first is there, and does not come in.
    init(part:Stretch,line:String,agent:Agent?,open:Bool,free:CGFloat) {
        (self.part,self.line,self.agent,self.open,self.free) = (part,line,agent,open,free)
        _said = State(initialValue:Self.words(part,line))
    }
    private static func words(_ part:Stretch,_ line:String) -> String { !part.told.isEmpty ? part.told : line.isEmpty ? String(localized:"Trabajando") : line }
    private var wanted:String { Self.words(part,line) }
    var body:some View {
        HStack(spacing:8) {
            if part.live {
                Group { if let agent, !reduced { AgentHead(colors:agent.colors,size:22,working:true) } else { Matrix(size:15) } }
                    .transition(.opacity.combined(with:.scale(scale:0.5)))
            }
            ZStack(alignment:.leading) {
                if part.live { title.modifier(Shimmer()) } else { title }
            }
            if !part.errors.isEmpty { Text(verbatim:part.errors).foregroundStyle(Color.bad).fixedSize() }
            meta.font(.footnote.monospacedDigit()).foregroundStyle(Color.ink2).fixedSize().geometryGroup()
            if !part.strides.isEmpty { Image(systemName:"chevron.right").font(.caption2.weight(.semibold)).foregroundStyle(Color.ink3).rotationEffect(.degrees(open ? 90 : 0)).accessibilityHidden(true) }
        }
        .font(.subheadline.weight(.medium)).foregroundStyle(part.live ? Color.ink : .ink2).lineLimit(1)
        .frame(minHeight:Flight.line).padding(.trailing,free).contentShape(.rect)
        .animation(reduced ? nil : .rise,value:free).animation(reduced ? nil : .fold,value:part.live)
        .accessibilityElement(children:.combine)
        .task(id:"\(wanted)/\(part.live)") {
            // Between two steps there is a moment with nothing to tell: to say meanwhile that it thinks would be a flicker.
            let least = !part.live ? 0 : max(part.told.isEmpty ? 0.7 : 0,0.4+since.timeIntervalSinceNow)
            if least > 0 { try? await Task.sleep(for:.seconds(least)) }
            guard !Task.isCancelled, said != wanted else { return }
            withAnimation(reduced ? nil : .rise) { said = wanted }
            since = .now
        }
    }
    private var title:some View { Text(verbatim:said).id(said).transition(reduced ? AnyTransition.opacity : .asymmetric(insertion:AnyTransition(Rise()),removal:AnyTransition(Rise()).animation(.easeIn(duration:0.15)))) }
    @ViewBuilder private var meta:some View {
        if part.live {
            if part.since > 0 {
                TimelineView(.periodic(from:Date(timeIntervalSince1970:part.since),by:1)) { time in Text(verbatim:Self.long(Int(time.date.timeIntervalSince1970-part.since))) }
            }
        // Beside pictures, what it did matters more.
        } else if part.took > 0 && free == 0 { Text(verbatim:Self.long(part.took)) }
    }
    private static func long(_ seconds:Int) -> String { Duration.seconds(max(0,seconds)).formatted(.units(allowed:[.hours,.minutes,.seconds],width:.narrow)) }
}
