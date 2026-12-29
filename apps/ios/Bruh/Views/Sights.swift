import SwiftUI

/// What an agent sees while it works —a capture, a picture it reads—, as in the window of the computer. The newest is large under the
/// line of its work; when the work goes on it shrinks to a small one at the end of that line, and the conversation moves on. Three
/// are seen and the rest are counted; any of them opens the viewer.
struct Sights<Head:View>:View {
    let talk:String, item:Item
    /// Those of this stretch of its work, and the one it has in front while it is at it.
    let sights:[Sight], newest:Sight?
    /// The line of its work, that leaves this much free at its end.
    @ViewBuilder let head:(CGFloat) -> Head
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    /// The one that is large.
    @State private var large:String?
    @State private var loaded = [String:UIImage]()
    @State private var missing = Set<String>()
    @State private var wide:CGFloat = 0
    @State private var tall:CGFloat = 0
    @State private var opened:Opened?
    @Namespace private var grow
    struct Opened:Identifiable { let id:Int }

    /// With a computer that does not tell the stretches, all it saw are of one, and the last one is in front.
    init(talk:String,item:Item,live:Bool,@ViewBuilder head:@escaping (CGFloat) -> Head) {
        self.init(talk:talk,item:item,sights:item.sights,front:live ? item.sights.last?.id : nil,head:head)
    }
    init(talk:String,item:Item,sights:[Sight],front:String?,@ViewBuilder head:@escaping (CGFloat) -> Head) {
        (self.talk,self.item,self.sights,self.head) = (talk,item,sights,head)
        newest = sights.first { $0.id == front }
        // The message begins with what its turn left large, and shrinks it: nothing jumps when it ends.
        if let last = Before.front[talk], sights.contains(where:{ $0.id == last }) {
            _large = State(initialValue:last)
            _loaded = State(initialValue:Before.picture.map { [last:$0] } ?? [:])
        }
    }

    /// The one that is on its way has no place yet: it comes in large, not out of the line.
    private var small:[Sight] { sights.filter { $0.id != large && ($0.id != newest?.id || missing.contains($0.id)) } }
    private var hidden:Int { max(0,small.count-Flight.shown) }
    private var free:CGFloat { CGFloat(min(small.count,Flight.shown))*Flight.step+(hidden > 0 ? 34 : 0) }
    private func size(_ sight:Sight) -> CGSize { Flight.large(sight,wide:wide > 0 ? wide : 300) }

    var body:some View {
        let big = sights.first { $0.id == large }
        VStack(alignment:.leading,spacing:0) {
            head(free).frame(maxWidth:.infinity,minHeight:small.isEmpty ? nil : Flight.line,alignment:.leading)
                .onGeometryChange(for:CGSize.self) { $0.size } action:{ (wide,tall) = ($0.width,$0.height) }
            if let big { Color.clear.frame(height:size(big).height+Flight.gap) }
        }
        .overlay(alignment:.topLeading) { if wide > 0 { faces } }
        .overlay(alignment:.topTrailing) { if hidden > 0 { more } }
        .task(id:newest?.id) { await bring() }
        .fullScreenCover(item:$opened) { one in
            PictureViewer(names:sights.map(name),shown:one.id) { index in
                guard sights.indices.contains(index) else { return nil }
                return await store.sight(talk:talk,item:item.id,id:sights[index].id,side:Flight.whole)
            }
            .navigationTransition(.zoom(sourceID:sights.indices.contains(one.id) ? sights[one.id].id : "",in:grow))
        }
    }
    /// The large one and the last three; the one that leaves passes over the one that takes its place.
    private var faces:some View {
        let last = Array(small.suffix(Flight.shown))
        let seen = sights.filter { one in one.id == large || last.contains { $0.id == one.id } }
        return ZStack(alignment:.topLeading) {
            Color.clear
            ForEach(seen) { sight in
                let index = sights.firstIndex { $0.id == sight.id } ?? 0
                let after = last.firstIndex { $0.id == sight.id }.map { last.count-1-$0 } ?? 0
                Button { opened = Opened(id:index); Haptics.play(.tap) } label: { face(sight) }
                    .buttonStyle(Press(scale:0.97)).matchedTransitionSource(id:sight.id,in:grow)
                    .accessibilityLabel(name(sight)).accessibilityHint("La abre a pantalla completa")
                    .modifier(Flight(big:sight.id == large ? 1 : 0,end:wide-CGFloat(after)*Flight.step-Flight.small.width,large:size(sight),top:tall+Flight.gap))
                    .zIndex(sight.id == large ? 0 : Double(index+1))
                    .transition(reduced ? .opacity : .opacity.combined(with:.scale(scale:0.96)).combined(with:.offset(y:10)))
            }
        }
    }
    private func face(_ sight:Sight) -> some View {
        ZStack {
            Color.soft
            if let picture = loaded[sight.id] { Image(uiImage:picture).resizable().interpolation(.high).scaledToFill() }
            else if missing.contains(sight.id) { Image(systemName:"photo").font(.caption).foregroundStyle(Color.ink3) }
        }
        .task(id:"\(sight.id)/\(store.reach == .here)") { await load(sight) }
    }
    private var more:some View {
        Button { opened = Opened(id:max(0,hidden-1)); Haptics.play(.tap) } label: {
            Text("+\(hidden)").font(.caption.weight(.medium).monospacedDigit()).foregroundStyle(Color.ink2).contentTransition(.numericText())
                .frame(width:32,height:Flight.line).contentShape(.rect)
        }
        .buttonStyle(Press()).padding(.trailing,CGFloat(Flight.shown)*Flight.step).accessibilityLabel("Ver \(hidden) imágenes más")
    }
    private func name(_ sight:Sight) -> String { item.steps.indices.contains(sight.step) ? item.steps[sight.step] : String(localized:"Captura") }

    /// One just taken waits until it is here, and the one before stays large meanwhile: there is no empty frame, nor a gap.
    private func bring() async {
        guard let newest else {
            if let large { if Before.front[talk] == large { Before.front[talk] = nil }; withAnimation(reduced ? nil : Flight.land) { self.large = nil } }
            return
        }
        guard newest.id != large else { return }
        await load(newest)
        guard !Task.isCancelled, let picture = loaded[newest.id] else { return }
        (Before.front[talk],Before.picture) = (newest.id,picture)
        withAnimation(reduced ? nil : large == nil ? .smooth(duration:0.34) : Flight.land) { large = newest.id }
    }
    private func load(_ sight:Sight) async {
        guard loaded[sight.id] == nil, store.sees else { return }
        let side = sight.id == newest?.id ? Flight.near : Flight.tiny
        guard let data = await store.sight(talk:talk,item:item.id,id:sight.id,side:side) else { if !Task.isCancelled { missing.insert(sight.id) }; return }
        // Read out of the way: a capture of a whole screen takes its time.
        guard let picture = await UIImage(data:data)?.byPreparingForDisplay() else { missing.insert(sight.id); return }
        missing.remove(sight.id)
        if loaded[sight.id] == nil { loaded[sight.id] = picture }
    }
}

/// What each conversation had large, for the message that takes the place of its turn.
private enum Before {
    static var front = [String:String]()
    static var picture:UIImage?
}

/// Where a picture is on its way from large to small, the same path the window draws. It draws in where it was, crosses to the end of
/// the line and only then goes up into it: an arc, not a slide. As it only depends on `big`, it can turn back half way.
struct Flight:ViewModifier, Animatable {
    var big:CGFloat, end:CGFloat
    let large:CGSize, top:CGFloat
    var animatableData:AnimatablePair<CGFloat,CGFloat> { get { .init(big,end) } set { (big,end) = (newValue.first,newValue.second) } }

    static let small = CGSize(width:46,height:30), line:CGFloat = 34, step:CGFloat = 51, gap:CGFloat = 6, shown = 3
    /// The longest side asked for the line, for under it and for the viewer.
    static let tiny = 240, near = 1080, whole = 2800
    static let land = Animation.spring(duration:0.42,bounce:0.26)
    /// Never more than it measures, and a page as long as a street is seen by its middle.
    static func large(_ sight:Sight,wide:CGFloat) -> CGSize {
        let ratio = min(4,max(0.45,sight.high > 0 ? CGFloat(sight.wide)/CGFloat(sight.high) : 1))
        let w = min(420,wide,260*ratio,max(CGFloat(sight.wide),small.width))
        return CGSize(width:w,height:w/ratio)
    }
    /// Left, top, width and height.
    static func frame(_ big:CGFloat,_ large:CGSize,top:CGFloat,end:CGFloat) -> CGRect {
        let b = min(1,max(0,big)), size = b*b, across = pow(b,2.6), rise = 1-pow(1-b,2.4)
        // It gives under its own speed, and comes back.
        let dip = 1+min(0,big)*1.5
        func mix(_ from:CGFloat,_ to:CGFloat,_ t:CGFloat) -> CGFloat { from+(to-from)*t }
        let w = mix(small.width,large.width,size)*dip, h = mix(small.height,large.height,size)*dip
        let x = mix(end+small.width/2,large.width/2,across), y = mix(line/2,top+large.height/2,rise)
        return CGRect(x:x-w/2,y:y-h/2,width:w,height:h)
    }
    func body(content:Content) -> some View {
        let at = Self.frame(big,large,top:top,end:end), b = min(1,max(0,big)), lift = sin(b*Double.pi)
        let shape = RoundedRectangle(cornerRadius:7+7*b,style:.continuous)
        content.frame(width:max(1,at.width),height:max(1,at.height)).clipShape(shape)
            // A white page on a white chat has an edge.
            .overlay { shape.strokeBorder(Color.ink.opacity(0.1),lineWidth:1).allowsHitTesting(false) }
            .contentShape(shape).shadow(color:.black.opacity(0.10*b+0.12*lift),radius:4+7*lift,y:2+4*lift)
            .offset(x:at.minX,y:at.minY)
    }
}
