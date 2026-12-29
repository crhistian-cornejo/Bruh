import SwiftUI
import UIKit

/// Which row is open to a side: one at a time in the whole app.
@Observable final class Swiped {
    static let shared = Swiped()
    var open:String?
}

/// Something a row offers at its side.
struct SwipeAct:Identifiable {
    let name:LocalizedStringResource, symbol:String
    /// What cannot be taken back goes in full ink.
    var strong = false
    let run:() -> Void
    var id:String { symbol }
}

/// A row that slides to both sides and leaves its actions in sight. Sliding it on to the end does the outermost one.
struct SwipeRow:ViewModifier {
    let id:String
    var leading = [SwipeAct](), trailing = [SwipeAct]()
    @State private var pulled:CGFloat = 0
    @State private var from:CGFloat?
    @State private var full = false
    @State private var wide:CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduced
    private let each:CGFloat = 62
    private var side:[SwipeAct] { pulled > 0 ? leading : trailing }
    func body(content:Content) -> some View {
        content
            // While it is open a touch closes it, and does not open the conversation.
            .allowsHitTesting(pulled == 0)
            .offset(x:pulled)
            .overlay { if pulled != 0 { Color.clear.contentShape(.rect).onTapGesture { close() }.accessibilityHidden(true) } }
            .overlay(alignment:pulled > 0 ? .leading : .trailing) { if pulled != 0 { buttons } }
            .onGeometryChange(for:CGFloat.self) { $0.size.width } action: { wide = $0 }
            .gesture(Sideways(both:true,on:!leading.isEmpty || !trailing.isEmpty) { x,over in over ? letGo() : pull(x) })
            .onChange(of:Swiped.shared.open) { _,open in if open != id, pulled != 0, from == nil { close() } }
            .onDisappear { if Swiped.shared.open == id { Swiped.shared.open = nil } }
            .accessibilityActions { ForEach(leading+trailing) { act in Button { act.run() } label: { Text(act.name) } } }
            #if DEBUG
            .task { if Demo.open("swipe:"+id) { try? await Task.sleep(for:.seconds(2)); Swiped.shared.open = id; withAnimation(.snap) { pulled = -each*CGFloat(trailing.count) } } }
            #endif
    }
    private var buttons:some View {
        let all = pulled > 0 ? leading : trailing, room = abs(pulled), last = pulled > 0 ? all.first?.id : all.last?.id
        return HStack(spacing:0) {
            ForEach(all) { act in
                let alone = full && act.id == last
                if !full || alone {
                    Button { close(); act.run() } label: {
                        Image(systemName:act.symbol).font(.system(size:17,weight:.medium)).foregroundStyle(act.strong ? Color.paper : .ink)
                            .frame(maxWidth:alone ? .infinity : 46,minHeight:46,maxHeight:46).background(act.strong ? Color.ink : .soft,in:.capsule)
                            .frame(maxWidth:.infinity)
                    }
                    .buttonStyle(Press()).accessibilityLabel(Text(act.name))
                }
            }
        }
        .padding(.horizontal,full ? 6 : 0)
        .frame(width:max(room,1)).opacity(min(1,Double(room)/40)).scaleEffect(min(1,0.6+room/CGFloat(max(all.count,1))/each*0.4))
        .animation(reduced ? nil : .press,value:full)
    }
    private func pull(_ x:CGFloat) {
        if from == nil { from = pulled; Swiped.shared.open = id }
        var to = (from ?? 0)+x
        // Where there is nothing it only gives a little.
        if to > 0 && leading.isEmpty || to < 0 && trailing.isEmpty { to = to > 0 ? 14*(1-exp(-to/60)) : -14*(1-exp(to/60)) }
        pulled = to
        let now = wide > 0 && abs(to) > max(wide*0.55,each*CGFloat(side.count)+40)
        if now != full { full = now; Haptics.play(now ? .lift : .select) }
    }
    private func letGo() {
        from = nil
        let acts = side
        if full, let act = pulled > 0 ? acts.first : acts.last { full = false; close(); act.run(); return }
        full = false
        let room = each*CGFloat(acts.count)
        guard !acts.isEmpty, abs(pulled) > room*0.45 else { return close() }
        withAnimation(reduced ? nil : .snap) { pulled = pulled > 0 ? room : -room }
    }
    private func close() {
        withAnimation(reduced ? nil : .snap) { pulled = 0 }
        if Swiped.shared.open == id { Swiped.shared.open = nil }
    }
}

/// A pan to the sides only, so that it never fights the scroll, the sideways tables or the swipe that goes back.
struct Sideways:UIGestureRecognizerRepresentable {
    /// Also to the right, for what opens to both sides.
    var both = false
    var on = true
    let moved:(CGFloat,Bool) -> Void
    func makeCoordinator(converter:CoordinateSpaceConverter) -> Guard { Guard(both:both) }
    func makeUIGestureRecognizer(context:Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.delegate = context.coordinator
        pan.isEnabled = on
        return pan
    }
    func updateUIGestureRecognizer(_ pan:UIPanGestureRecognizer,context:Context) { if pan.isEnabled != on { pan.isEnabled = on } }
    func handleUIGestureRecognizerAction(_ pan:UIPanGestureRecognizer,context:Context) {
        moved(pan.translation(in:pan.view).x,pan.state == .ended || pan.state == .cancelled || pan.state == .failed)
    }
    final class Guard:NSObject, UIGestureRecognizerDelegate {
        let both:Bool
        init(both:Bool) { self.both = both }
        func gestureRecognizerShouldBegin(_ gesture:UIGestureRecognizer) -> Bool {
            guard let pan = gesture as? UIPanGestureRecognizer else { return false }
            let speed = pan.velocity(in:pan.view)
            guard both || speed.x < 0, abs(speed.x) > abs(speed.y)*1.6 else { return false }
            // What scrolls sideways under the finger keeps it.
            var view = pan.view.flatMap { $0.hitTest(pan.location(in:$0),with:nil) }
            while let here = view {
                if let scroll = here as? UIScrollView, scroll.contentSize.width > scroll.bounds.width+1 { return false }
                view = here.superview
            }
            return true
        }
    }
}
