import ImageIO
import SwiftUI

/// The pictures that go with a message, asked of the computer as they come into view. A GIF moves.
struct MessagePictures:View {
    let talk:String
    let item:Item
    /// The one that was touched, seen whole.
    @State private var opened:Opened?
    @Namespace private var grow
    @Environment(Store.self) private var store
    struct Opened:Identifiable { let id:Int }
    var body:some View {
        VStack(alignment:item.mine ? .trailing : .leading,spacing:8) {
            ForEach(Array(item.pictures.enumerated()),id:\.offset) { index,name in
                Sent(talk:talk,item:item.id,index:index,name:name,small:item.mine) { opened = Opened(id:index) }
                    .matchedTransitionSource(id:index,in:grow)
            }
        }
        .fullScreenCover(item:$opened) { one in PictureViewer(names:item.pictures,shown:one.id) { await store.picture(talk:talk,item:item.id,index:$0) }.navigationTransition(.zoom(sourceID:one.id,in:grow)) }
        #if DEBUG
        .task { if Demo.open("viewer"), !item.pictures.isEmpty { try? await Task.sleep(for:.seconds(4)); opened = Opened(id:0) } }
        #endif
    }
    private struct Sent:View {
        let talk:String, item:String, index:Int, name:String, small:Bool
        let open:() -> Void
        @Environment(Store.self) private var store
        @State private var shown:(data:Data,size:CGSize)?
        @State private var failed = false
        @State private var tries = 0
        var body:some View {
            let side:CGFloat = small ? 200 : 300
            Group {
                if let shown {
                    Button(action:open) {
                        Moving(data:shown.data).aspectRatio(shown.size,contentMode:.fit)
                            .clipShape(.rect(cornerRadius:Radius.inner,style:.continuous)).contentShape(.rect)
                    }
                    .buttonStyle(Press(scale:0.97)).frame(maxWidth:side,maxHeight:side,alignment:small ? .trailing : .leading)
                    .accessibilityLabel("Imagen \(name)").accessibilityHint("La abre a pantalla completa")
                } else {
                    // A quiet ground of its size while it comes, so the words do not jump much.
                    Button { failed = false; tries += 1 } label: {
                        VStack(spacing:6) {
                            Image(systemName:failed ? "arrow.clockwise" : "photo")
                            Text(failed ? String(localized:"No llegó. Tocar para repetir") : name).font(.caption).lineLimit(1).truncationMode(.middle)
                        }
                        .foregroundStyle(Color.ink2).padding(12).frame(width:200,height:small ? 120 : 150)
                        .background(Color.soft,in:.rect(cornerRadius:Radius.inner,style:.continuous))
                    }
                    .buttonStyle(Press()).disabled(!failed)
                }
            }
            // Asked again when the computer comes back.
            .task(id:"\(tries)/\(store.reviews)") {
                guard shown == nil, store.reviews else { return }
                guard let data = await store.picture(talk:talk,item:item,index:index), let size = UIImage(data:data)?.size, size.width > 0, size.height > 0 else { failed = !Task.isCancelled; return }
                withAnimation(.calm) { shown = (data,size) }
            }
        }
    }
}

/// A picture from its bytes. One with several frames plays, unless the system asks for less motion.
struct Moving:View {
    let data:Data
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.accessibilityPlayAnimatedImages) private var plays
    var body:some View { Reel(data:data,moving:plays && !reduced) }
}
private struct Reel:UIViewRepresentable {
    let data:Data, moving:Bool
    func makeUIView(context:Context) -> Film { Film() }
    func updateUIView(_ view:Film,context:Context) { view.show(data,moving:moving) }
    func sizeThatFits(_ proposal:ProposedViewSize,uiView:Film,context:Context) -> CGSize? { proposal.replacingUnspecifiedDimensions() }
    static func dismantleUIView(_ view:Film,coordinator:()) { view.stop() }
}
/// Frames are decoded one at a time as they are due, and none while it is out of sight.
final class Film:UIImageView {
    private var data:Data?
    private var moving = false
    /// Which playing is the live one: an older one ends at its next frame.
    private var run = 0
    func show(_ data:Data,moving:Bool) {
        guard data != self.data || moving != self.moving else { return }
        (self.data,self.moving,contentMode) = (data,moving,.scaleAspectFit)
        start()
    }
    func stop() { run += 1 }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stop() } else { start() }
    }
    private func start() {
        run += 1
        guard let data else { return }
        image = UIImage(data:data)
        guard moving, window != nil else { return }
        let mine = run
        CGAnimateImageDataWithBlock(data as CFData,nil) { [weak self] _,frame,stop in
            let live = MainActor.assumeIsolated { () -> Bool in
                guard let self, self.run == mine else { return false }
                self.image = UIImage(cgImage:frame)
                return true
            }
            if !live { stop.pointee = true }
        }
    }
}
