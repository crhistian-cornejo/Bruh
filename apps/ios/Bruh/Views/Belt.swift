import SwiftUI

extension Animation {
    /// The one movement of the work, as on the computer: it leaves at once and takes its time to arrive.
    static let rise = Animation.timingCurve(0.22,1,0.36,1,duration:0.52)
    /// What folds goes faster than what comes.
    static let fold = Animation.timingCurve(0.4,0,0.2,1,duration:0.3)
}

/// Words that take the place of others: what leaves goes up out of focus and what comes rises into its place.
struct Rise:Transition {
    var far:CGFloat = 9
    func body(content:Content,phase:TransitionPhase) -> some View {
        content.offset(y:phase == .willAppear ? far : phase == .didDisappear ? -far : 0).blur(radius:phase.isIdentity ? 0 : 2.6).opacity(phase.isIdentity ? 1 : 0)
    }
}

/// The steps of some work going up as they come: each new one enters under the last and pushes the others, that fade until they leave
/// over the top. Three are seen. The sites a step looks at hang from it while it is the last one, and go up into its row with the next.
struct Belt:View {
    let strides:[Stride]
    @Environment(\.accessibilityReduceMotion) private var reduced
    @ScaledMetric(relativeTo:.footnote) private var row = 30.0
    /// How many have come into sight: several can arrive at once, and each waits for the one before to be on its way.
    @State private var came:Int
    static let seen = 3, tones = [1,0.72,0.46]

    /// Work that was already going when it is first seen is in its place, but for a first step that has just begun.
    init(strides:[Stride]) { self.strides = strides; _came = State(initialValue:strides.count > 1 ? strides.count : 0) }

    private var shown:Int { min(came,strides.count) }
    private var full:Int { min(shown,Self.seen) }
    private var hangs:Bool { shown > 0 && !strides[shown-1].sites.isEmpty }
    var body:some View {
        ZStack(alignment:.topLeading) {
            Color.clear
            // One more than are seen: the one that is leaving.
            ForEach(Array(strides.enumerated().prefix(shown).suffix(Self.seen+1)),id:\.element.id) { at,stride in
                let age = shown-1-at
                StrideRow(stride:stride,front:age == 0,tall:row)
                    .opacity(age < Self.seen ? Self.tones[age] : 0).blur(radius:age < Self.seen ? 0 : 1.5)
                    .offset(y:CGFloat(full-1-age)*row)
                    .transition(reduced ? .opacity : .asymmetric(insertion:.offset(y:row).combined(with:.opacity),removal:.identity))
                    .accessibilityHidden(age >= Self.seen)
            }
        }
        .frame(height:shown == 0 ? 0 : CGFloat(full)*row+(hangs ? 26 : 0),alignment:.topLeading)
        .task(id:strides.count) {
            while came < strides.count {
                withAnimation(reduced ? nil : .rise) { came += 1 }
                if came < strides.count { try? await Task.sleep(for:.milliseconds(strides.count-came > 4 ? 60 : 130)) }
                if Task.isCancelled { return }
            }
        }
    }
}

/// A step: what it is, what it does it to and what it brought.
struct StrideRow:View {
    let stride:Stride
    /// The last one of those that go up: its sites hang under it.
    var front = false
    var tall:CGFloat = 30
    @State private var named:CGFloat = 0
    private var words:Font { stride.typed ? .system(.caption,design:.monospaced) : .footnote }
    private static let hung:CGFloat = 20, small:CGFloat = 16, most = 5
    /// The room its sites take in the row.
    private var room:CGFloat { stride.sites.isEmpty || front ? 0 : Self.small+CGFloat(min(stride.sites.count,Self.most)-1)*11+8 }

    var body:some View {
        HStack(spacing:9) {
            sign.frame(width:18)
            HStack(spacing:0) {
                Text(verbatim:stride.name).font(words).lineLimit(1).truncationMode(.tail).onGeometryChange(for:CGFloat.self) { $0.size.width } action: { named = $0 }
                Color.clear.frame(width:room,height:1)
            }
            HStack(spacing:5) { ForEach(Array(stride.meta.enumerated()),id:\.offset) { _,one in Text(verbatim:one.text).foregroundStyle(one.tone == "good" ? Color.good : one.tone == "bad" ? .bad : .ink2) } }
                .font(.caption.monospacedDigit()).lineLimit(1).fixedSize().contentTransition(.opacity).animation(.easeOut(duration:0.18),value:stride.meta)
        }
        .foregroundStyle(Color.ink2).frame(height:tall).overlay(alignment:.topLeading) { sites }
        // It goes up as one piece, whatever changes inside meanwhile.
        .geometryGroup()
        .accessibilityElement(children:.combine)
    }
    @ViewBuilder private var sign:some View {
        // The file it changes, when its kind has a logo, says more than a pencil.
        if stride.kind == "edit", Marks.rules.languages[Marks.ending(stride.name)] != nil { LanguageMark(path:stride.name,size:16) }
        else { Image(systemName:Self.symbol(stride.kind)).font(.footnote).accessibilityHidden(true) }
    }
    /// They come one after the other. Each travels by itself from under the name to the end of it.
    private var sites:some View {
        ZStack(alignment:.topLeading) {
            ForEach(Array(stride.sites.enumerated()),id:\.element) { at,site in
                let side = front ? Self.hung : Self.small
                SiteMark(site:site,order:front ? at : 0).frame(width:side,height:side)
                    .offset(x:front ? 27+CGFloat(at)*26 : 27+named+8+CGFloat(min(at,Self.most-1))*11,y:front ? tall+1 : (tall-Self.small)/2)
                    .opacity(front || at < Self.most ? 1 : 0).zIndex(Double(-at))
            }
        }
        .accessibilityHidden(true)
    }
    static func symbol(_ kind:String) -> String {
        switch kind {
        case "think": "brain"; case "note": "text.bubble"; case "search": "magnifyingglass"; case "read": "doc.text"; case "edit": "pencil"; case "run": "terminal"
        case "look", "image": "photo"; case "web", "globe": "globe"; case "pages": "book"; case "skill": "sparkles"; case "folder": "folder"; case "list-checks": "checklist"
        case "smartphone": "iphone"; default: "wrench.adjustable"
        }
    }
}

/// The logo of a site on its white tile; its letter until it comes, or when it has none.
struct SiteMark:View {
    let site:String
    /// Its turn to come into sight.
    var order = 0
    @Environment(Store.self) private var store
    @Environment(\.talkID) private var talk
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var logo:UIImage?
    @State private var here = false
    var body:some View {
        GeometryReader { box in
            let side = box.size.width, shape = RoundedRectangle(cornerRadius:side*0.3,style:.continuous)
            ZStack {
                Color.white
                if let logo { Image(uiImage:logo).resizable().interpolation(.high).scaledToFit().padding(side*0.12) }
                else { Text(verbatim:site.prefix(1).uppercased()).font(.system(size:side*0.56,weight:.bold,design:.rounded)).foregroundStyle(Color(white:0.35)) }
            }
            .clipShape(shape).overlay { shape.strokeBorder(Color.black.opacity(0.12),lineWidth:0.5) }
        }
        .scaleEffect(here ? 1 : 0.4).opacity(here ? 1 : 0)
        .onAppear { withAnimation(reduced ? nil : .spring(duration:0.36,bounce:0.35).delay(Double(order)*0.12)) { here = true } }
        .task(id:store.reach == .here) { if logo == nil, let data = await store.site(site,of:talk) { logo = UIImage(data:data) } }
    }
}
