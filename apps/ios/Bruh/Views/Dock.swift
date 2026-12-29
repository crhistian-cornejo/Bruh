import SwiftUI

/// The foot of the lists, always the other way round from the sheet over it: black by day, white by night, and with the grain of
/// the notch while somebody works. Above, where one writes; below, the four places with Bruh in the middle.
struct Dock:View {
    @Binding var place:Place
    var waiting:Bool
    @Environment(Store.self) private var store
    @Environment(Nav.self) private var nav
    @Namespace private var dot
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorScheme) private var sky
    private var night:Bool { sky == .dark }
    private var ground:Color { night ? .white : .black }
    private var ink:Color { night ? .black : .white }
    /// The last one he led to: with several waiting, each touch goes to another.
    @State private var led = ""
    var body:some View {
        VStack(spacing:10) {
            if store.room != nil { field }
            // While something is written the keyboard is where the places were.
            if !nav.writing {
                HStack(spacing:0) {
                    spot(.chats); spot(.tasks)
                    pulse.frame(maxWidth:.infinity)
                    spot(.limits); spot(.notices)
                }
                // The finger can also run along it.
                .simultaneousGesture(DragGesture(minimumDistance:12).onChanged { drag in
                    let index = Int(drag.location.x/max(1,wide/5))
                    if index != 2, (0..<5).contains(index) { go(Place.allCases[index > 2 ? index-1 : index]) }
                })
                .onGeometryChange(for:CGFloat.self) { $0.size.width } action: { wide = $0 }
                .transition(.opacity)
            }
        }
        .padding(.horizontal,16).padding(.top,12).padding(.bottom,nav.writing ? 10 : 5).frame(maxWidth:560).frame(maxWidth:.infinity)
        .background {
            Embers(clients:nav.writing ? nil : store.busy,ground:ground).ignoresSafeArea(edges:.bottom)
                // The corners of the screen above, painted over what scrolls there.
                .overlay(alignment:.top) { Foot().fill(ground,style:FillStyle(eoFill:true)).frame(height:Foot.radius).offset(y:-Foot.radius) }
        }
        // The text and the glass inside are those of its own light.
        .environment(\.colorScheme,night ? .light : .dark).dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
    @State private var wide:CGFloat = 0
    /// Where what is written goes and who answers it: the folder open in the list, until another is chosen.
    @State private var folder = ""
    @State private var engine:Engine?

    /// The same field as in a conversation, and it does here all it does there: what is sent opens the conversation it starts.
    private var field:some View {
        Composer(hint:String(localized:"Escríbele a \("Bruh")…"),draft:"nueva",docked:true,project:$folder,engine:$engine,focus:{ nav.writing = $0 },hush:nav.hush) { words,_ in
            Haptics.play(.send); Sounds.shared.play(.send)
            guard let made = await store.start(words,in:folder,engine:engine ?? Engine()) else { return false }
            engine = nil
            nav.open(.talk(made))
            return true
        }
        .onChange(of:nav.folder,initial:true) { folder = nav.folder }
    }
    /// Bruh himself, in the middle: how many wait, work or have finished, and one touch away from the first of them.
    private var pulse:some View {
        let now = store.pulse, waits = now.status == .needs, name:LocalizedStringKey = waits ? "Te esperan" : now.status == .working ? "Trabajando" : now.status == .ready ? "Por revisar" : "Última conversación"
        return Button {
            guard let to = now.talks.first(where:{ $0 != led }) ?? now.talks.first else { return }
            led = to; nav.open(.talk(to))
        } label: {
            HStack(spacing:5) {
                Face(mood:store.reach.lost ? .deflated : waits ? .curious : now.status == .working ? .thinking : .warm,size:36).allowsHitTesting(false)
                if now.status != .idle { Text("\(now.talks.count)").font(.figure(18)).contentTransition(.numericText(value:Double(now.talks.count))).padding(.trailing,3) }
            }
            .fixedSize().foregroundStyle(waits ? ground : ink).padding(.horizontal,9).frame(minWidth:62,minHeight:44)
            // Full only for what needs somebody.
            .background(ink.opacity(waits ? 1 : night ? 0.08 : 0.14),in:.capsule).frame(minHeight:50).contentShape(.rect)
        }
        .buttonStyle(Press(scale:0.9)).disabled(now.talks.isEmpty).animation(reduced ? nil : .snap,value:now)
        .accessibilityLabel(name).accessibilityValue(now.status == .idle ? "" : "\(now.talks.count)")
    }
    private func spot(_ one:Place) -> some View {
        let lit = one == place
        return Button { go(one) } label: {
            Image(systemName:one.symbol).symbolVariant(lit ? .fill : .none).font(.system(size:21,weight:.regular)).foregroundStyle(ink.opacity(lit ? 1 : 0.62))
                .overlay(alignment:.topTrailing) { if one == .notices && waiting { Circle().fill(ink).frame(width:9,height:9).overlay(Circle().strokeBorder(ground,lineWidth:1.5)).offset(x:3,y:-2) } }
                .frame(maxWidth:.infinity,minHeight:50)
                .overlay(alignment:.bottom) { if lit { Circle().fill(ink).frame(width:5,height:5).matchedGeometryEffect(id:"dot",in:dot) } }
                .contentShape(.rect)
        }
        .buttonStyle(Press(scale:0.88)).accessibilityLabel(one.name).accessibilityValue(one == .notices && waiting ? "hay avisos" : "")
        // The tick of the tasks says «selected» by itself, chosen or not.
        .accessibilityRemoveTraits(lit ? [] : .isSelected).accessibilityAddTraits(lit ? .isSelected : [])
    }
    private func go(_ one:Place) {
        guard one != place else { return }
        withAnimation(reduced ? nil : .spring(duration:0.42,bounce:0.3)) { place = one }
        Haptics.play(.select)
    }
}

/// The light of who works: a low halo behind Bruh, from side to side of the lower edge. Woven once for each crew and away from the
/// hand; at rest there is none.
private struct Embers:View {
    let clients:[String]?
    let ground:Color
    @State private var picture:UIImage?
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var wide:CGFloat = 0
    private struct Wanted:Equatable { let clients:[String]?, wide:CGFloat }
    var body:some View {
        ZStack(alignment:.bottom) {
            ground
            if clients != nil, let picture { Image(uiImage:picture).interpolation(.none).saturation(1.5).transition(.opacity) }
        }
        .animation(reduced ? nil : .calm,value:clients).animation(reduced ? nil : .calm,value:picture)
        .accessibilityHidden(true).allowsHitTesting(false)
        .onGeometryChange(for:CGFloat.self) { $0.size.width.rounded(.up) } action: { wide = $0 }
        .task(id:Wanted(clients:clients,wide:wide)) {
            guard let clients, wide > 0 else { return }
            let size = CGSize(width:wide,height:100)
            let made = await Task.detached(priority:.utility) { Weave.dawn(size,scale:1,cloth:.crew(clients),strength:0.8).map { UIImage(cgImage:$0) } }.value
            if !Task.isCancelled { picture = made }
        }
    }
}

/// What is left of a strip when the screen over the foot ends round.
struct Foot:Shape {
    static let radius:CGFloat = 40
    nonisolated func path(in rect:CGRect) -> Path {
        var path = Path(rect)
        path.addPath(UnevenRoundedRectangle(bottomLeadingRadius:rect.height,bottomTrailingRadius:rect.height,style:.continuous).path(in:CGRect(x:rect.minX,y:rect.minY-300,width:rect.width,height:rect.height+300)).intersection(Path(rect)))
        return path
    }
}
