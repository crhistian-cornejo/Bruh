import SwiftUI

/// Every control gives under the finger and says so to the hand.
struct Press:ButtonStyle {
    var scale:CGFloat = 0.92
    @Environment(\.accessibilityReduceMotion) private var reduced
    func makeBody(configuration:Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed && !reduced ? scale : 1)
            .animation(reduced ? nil : .press,value:configuration.isPressed)
            .onChange(of:configuration.isPressed) { _,down in if down { Haptics.play(.tap) } }
    }
}

/// A row that darkens softly and gives a little.
struct RowPress:ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var reduced
    func makeBody(configuration:Configuration) -> some View {
        configuration.label
            .background(Color.primary.opacity(configuration.isPressed ? 0.055 : 0),in:.rect(cornerRadius:14,style:.continuous))
            .scaleEffect(configuration.isPressed && !reduced ? 0.985 : 1)
            .animation(reduced ? nil : .press,value:configuration.isPressed)
    }
}

/// Full of ink for what one came to do, soft grey for the other.
struct Pill:ButtonStyle {
    var filled = false
    @Environment(\.isEnabled) private var enabled
    @Environment(\.clean) private var clean
    @Environment(\.accessibilityReduceMotion) private var reduced
    func makeBody(configuration:Configuration) -> some View {
        configuration.label.font(.subheadline.weight(.semibold)).lineLimit(1).minimumScaleFactor(0.8)
            .foregroundStyle(filled ? Color.onAccent : .ink)
            .padding(.horizontal,20).padding(.vertical,8).frame(minHeight:44)
            .background(filled ? Color.accent : clean ? Color.primary.opacity(0.08) : .soft,in:.capsule)
            .contentShape(.capsule).opacity(enabled ? 1 : 0.35)
            .scaleEffect(configuration.isPressed && !reduced ? 0.95 : 1)
            .animation(reduced ? nil : .press,value:configuration.isPressed)
            .onChange(of:configuration.isPressed) { _,down in if down { Haptics.play(.tap) } }
    }
}

/// A round button that floats.
struct Orbit:View {
    let symbol:String, name:LocalizedStringKey
    var size:CGFloat = 46
    /// How much of the theme its glass carries.
    var glass:Double = 0.55
    let action:() -> Void
    @ScaledMetric(relativeTo:.body) private var grow = 1.0
    var body:some View {
        Button { Sounds.shared.play(.tap); action() } label: {
            Image(systemName:symbol).font(.system(size:18*min(grow,1.3),weight:.medium)).contentTransition(.symbolEffect(.replace))
                .frame(width:size,height:size).contentShape(.circle)
        }
        .buttonStyle(Press()).floating(.circle,glass:glass).accessibilityLabel(name)
    }
}

/// A section that folds: its name in grey with a small chevron, and at the right a count or what adds one.
struct Fold<Side:View,Content:View>:View {
    let title:Text
    @ViewBuilder var side:Side
    @ViewBuilder var content:Content
    @AppStorage private var folded:Bool
    @Environment(\.accessibilityReduceMotion) private var reduced
    /// One with a name of its own, a project, which is of no language.
    init(named name:String,@ViewBuilder side:() -> Side = { EmptyView() },@ViewBuilder content:() -> Content) {
        self.title = Text(verbatim:name); self.side = side(); self.content = content()
        _folded = AppStorage(wrappedValue:false,"fold.proyecto/"+name)
    }
    init(_ title:LocalizedStringResource,folded:Bool = false,@ViewBuilder side:() -> Side = { EmptyView() },@ViewBuilder content:() -> Content) {
        self.title = Text(title); self.side = side(); self.content = content()
        // By the key, so that what was folded stays so in any language.
        _folded = AppStorage(wrappedValue:folded,"fold."+title.key)
    }
    var body:some View {
        VStack(alignment:.leading,spacing:2) {
            HStack {
                Button { withAnimation(reduced ? nil : .snap) { folded.toggle() }; Haptics.play(.tap) } label: {
                    HStack(spacing:6) {
                        title.font(.subheadline.weight(.medium)).lineLimit(1)
                        Image(systemName:"chevron.down").font(.caption2.weight(.semibold)).rotationEffect(.degrees(folded ? -90 : 0))
                    }
                    .foregroundStyle(Color.ink2).frame(minHeight:38).contentShape(.rect)
                }
                .buttonStyle(Press(scale:0.96)).accessibilityAddTraits(.isHeader).accessibilityValue(folded ? "plegada" : "abierta")
                Spacer(minLength:8)
                side.font(.subheadline).foregroundStyle(Color.ink2)
            }
            .padding(.horizontal,8)
            if !folded { Unfolding { content } }
        }
        // What folds away goes under the name, not over what follows.
        .clipped()
    }
}

/// The rows of something that opens: they spring into place one after another, from under what opened them. Closing is quicker
/// and all at once, and either can be turned round half way. They wait a moment for what follows to make room.
struct Unfolding<Content:View>:View {
    @ViewBuilder var content:Content
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        Group(subviews:content) { rows in
            ForEach(Array(rows.enumerated()),id:\.element.id) { index,row in
                row.transition(reduced ? .opacity : .asymmetric(
                    insertion:.offset(y:-14).combined(with:.scale(scale:0.96,anchor:.top)).combined(with:.opacity).animation(.spring(duration:0.42,bounce:0.3).delay(0.045+Double(min(index,8))*0.028)),
                    // Gone before what follows has slid up into its place: the two are never read one over the other.
                    removal:.offset(y:-8).combined(with:.opacity).animation(.easeOut(duration:0.09))))
            }
        }
    }
}

/// The face of a conversation or of a folder: a head of the team, the same every time for the same name.
struct AgentFace:View {
    let seed:String
    var size:CGFloat = 26
    var body:some View {
        // Not `hashValue`, which changes on every launch.
        AgentHead(colors:Stance.colors(seed.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) & 0xffff } % 10),size:size)
    }
}

/// What goes under a floating piece melts into the paper: with the system's blur under it, never a hard bar.
struct Veil:View {
    let edge:VerticalEdge
    /// Less over a picture, which should go on behind what floats.
    var strength = 1.0
    var body:some View {
        Group {
            if edge == .top {
                // What is read goes under a whole bar: the paper holds down to its foot, past the capsule with the title, and
                // gives way below it. Fading under the capsule left the words half hidden behind it.
                Color.paper.opacity(0.97*strength).padding(.bottom,-2)
                    .overlay(alignment:.bottom) {
                        LinearGradient(colors:[.paper.opacity(0.97*strength),.paper.opacity(0)],startPoint:.top,endPoint:.bottom).frame(height:18).offset(y:20)
                    }
            } else {
                LinearGradient(stops:[.init(color:.paper.opacity(strength),location:0),.init(color:.paper.opacity(0.96*strength*strength),location:0.77),.init(color:.paper.opacity(0),location:1)],
                               startPoint:.bottom,endPoint:.top)
                    .padding(.top,-18)
            }
        }
        .ignoresSafeArea(edges:edge == .top ? .top : .bottom).allowsHitTesting(false)
    }
}

/// How long ago, as short as it can be said.
func ago(_ date:Date,now:Date = .now) -> String {
    let seconds = max(0,now.timeIntervalSince(date))
    if seconds < 60 { return String(localized:"ahora") }
    if seconds < 3600 { return String(localized:"\(Int(seconds/60)) min") }
    if seconds < 86400 { return String(localized:"\(Int(seconds/3600)) h") }
    return String(localized:"\(Int(seconds/86400)) d")
}

extension Status {
    var title:String {
        switch self {
        case .working: String(localized:"En marcha")
        case .needs: String(localized:"Te necesita")
        case .ready: String(localized:"Lista para revisar")
        case .idle: String(localized:"Anterior")
        }
    }
}

/// A ring that turns while something works. It only asks for frames while it is there.
struct Spinner:View {
    var size:CGFloat = 16
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(Store.self) private var store:Store?
    /// Without a line to the computer nobody knows whether it still works: the ring stays where it is.
    private var live:Bool {
        if reduced { return false }
        switch store?.reach { case .away?, .expired?, .stranger?: return false; default: return true }
    }
    var body:some View { Ring(size:size,live:live).id(live) }
}

private struct Ring:View {
    let size:CGFloat
    let live:Bool
    @State private var turned = false
    var body:some View {
        Circle().stroke(Color.line,lineWidth:2)
            .overlay { Circle().trim(from:0,to:0.3).stroke(Color.ink,style:StrokeStyle(lineWidth:2,lineCap:.round)).rotationEffect(.degrees(turned ? 270 : -90)) }
            .frame(width:size,height:size)
            // Turned by the render server: the app draws nothing for it.
            .onAppear { if live { withAnimation(.linear(duration:1).repeatForever(autoreverses:false)) { turned = true } } }
            .accessibilityHidden(true)
    }
}

struct ChangesLabel:View {
    let changes:Changes
    /// It opens something.
    var opens = false
    private var files:String { String(localized:"\(changes.files) archivos") }
    var body:some View {
        HStack(spacing:8) {
            Image(systemName:"plus.forwardslash.minus").imageScale(.small)
            Text(files)
            Text("+\(changes.added)").foregroundStyle(Color.ink)
            if changes.removed > 0 { Text("−\(changes.removed)") }
            if opens { Image(systemName:"chevron.right").font(.caption2.weight(.semibold)) }
        }
        .font(.footnote.weight(.medium).monospacedDigit()).foregroundStyle(Color.ink2).lineLimit(1).minimumScaleFactor(0.7)
        .accessibilityElement(children:.ignore).accessibilityLabel(changes.removed > 0 ? Text("\(files), \(changes.added) líneas nuevas y \(changes.removed) quitadas") : Text("\(files), \(changes.added) líneas nuevas"))
    }
}

/// What went wrong, or what has just been done, for a few seconds and out of the way.
struct NoticeView:View {
    @Environment(Store.self) private var store
    /// Where it comes in from: a sheet keeps its title at the top, so there it rises from the bottom.
    var edge = Edge.top
    var body:some View {
        ZStack {
            if let text = store.notice { line(text,"exclamationmark.circle",seconds:5) { store.notice = nil } }
            else if let text = store.toast { line(text,"checkmark.circle.fill",seconds:3) { store.toast = nil } }
        }
        .animation(.snap,value:store.notice).animation(.snap,value:store.toast)
    }
    private func line(_ text:String,_ symbol:String,seconds:Double,gone:@escaping () -> Void) -> some View {
        Label(text,systemImage:symbol).font(.subheadline.weight(.medium)).padding(.horizontal,18).padding(.vertical,12)
            .floating(RoundedRectangle(cornerRadius:22,style:.continuous)).padding(.horizontal,16)
            .onTapGesture(perform:gone)
            .transition(.move(edge:edge).combined(with:.opacity))
            .task(id:text) {
                AccessibilityNotification.Announcement(text).post()
                try? await Task.sleep(for:.seconds(seconds))
                if !Task.isCancelled { gone() }
            }
    }
}

/// A screen with nothing in it: him, what is the matter and what can be done.
struct Empty<Action:View>:View {
    var mood:Mood = .calm
    let title:String, text:String
    @ViewBuilder var action:Action
    var body:some View {
        VStack(spacing:14) {
            Face(mood:mood,size:92).padding(.bottom,6)
            Text(title).font(.title3.weight(.semibold))
            Text(text).font(.subheadline).foregroundStyle(Color.ink2)
            action.padding(.top,6)
        }
        .multilineTextAlignment(.center).padding(.horizontal,40).frame(maxWidth:.infinity)
    }
}
extension Empty where Action == EmptyView {
    init(mood:Mood = .calm,title:String,text:String) { self.init(mood:mood,title:title,text:text) { EmptyView() } }
}
