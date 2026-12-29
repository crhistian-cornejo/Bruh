import SwiftUI
import UIKit

/// A process or a conversation written as Mermaid, drawn with the ink of the text. The link says where each box and line goes; here
/// they are only painted. When it cannot be drawn, its code.
struct DiagramBlock:View {
    let text:String
    private let made:Drawing?
    @State private var coded = false
    @State private var copied = false
    @State private var room:CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorScheme) private var scheme
    /// Smaller than this its words are not read: from there on it is moved sideways.
    private static let least = 0.72

    init(text:String) { self.text = text; made = Drawings.of(text) }
    var body:some View {
        if let made {
            VStack(alignment:.leading,spacing:10) {
                HStack(alignment:.top,spacing:8) {
                    if let title = made.title { Text(title).font(.subheadline.weight(.semibold)).fixedSize(horizontal:false,vertical:true) }
                    Spacer(minLength:0)
                    options(made).padding(.top,-6).padding(.trailing,-8)
                }
                if coded { CodeBlock(language:"mermaid",text:text).transition(.opacity) } else { drawing(made).transition(.opacity) }
            }
            .card()
        } else { CodeBlock(language:"mermaid",text:text) }
    }
    private func drawing(_ made:Drawing) -> some View {
        let scale = min(1,max(Self.least,room/max(1,made.width))), wide = made.width*scale
        return ScrollView(.horizontal,showsIndicators:false) {
            DiagramArt(made:made,scale:scale).frame(width:max(wide,room))
        }
        .scrollBounceBehavior(.basedOnSize,axes:.horizontal)
        .onGeometryChange(for:CGFloat.self) { $0.size.width } action: { room = $0 }
        .accessibilityElement(children:.ignore).accessibilityLabel("Diagrama: \(made.words)")
    }
    private func options(_ made:Drawing) -> some View {
        Menu {
            Button(coded ? String(localized:"Ver el diagrama") : String(localized:"Ver el código"),systemImage:coded ? "point.3.connected.trianglepath.dotted" : "chevron.left.forwardslash.chevron.right") { withAnimation(reduced ? nil : .easeOut(duration:0.22)) { coded.toggle() } }
            Button("Copiar el código",systemImage:"doc.on.doc") { UIPasteboard.general.string = text; told() }
            Button("Copiar como imagen",systemImage:"photo.on.rectangle") { if let image = Picturing.image(poster(made),scheme,wide:nil) { UIPasteboard.general.image = image; told() } }
            ShareLink(item:Picturing(name:made.title ?? String(localized:"Diagrama"),scheme:scheme,wide:nil) { poster(made) },preview:SharePreview(made.title ?? String(localized:"Diagrama"))) { Label("Compartir como imagen",systemImage:"square.and.arrow.up") }
        } label: { BlockMenuMark(copied:copied) }
            .buttonStyle(.plain).accessibilityLabel(copied ? String(localized:"Copiado") : String(localized:"Opciones del diagrama"))
    }
    /// All of it at its size.
    private func poster(_ made:Drawing) -> some View {
        VStack(alignment:.leading,spacing:12) {
            if let title = made.title { Text(title).font(.subheadline.weight(.semibold)) }
            DiagramArt(made:made,scale:1)
        }
    }
    private func told() {
        Haptics.play(.select); Sounds.shared.play(.copy)
        withAnimation(.snap) { copied = true }
        Task { try? await Task.sleep(for:.seconds(1.6)); withAnimation(.snap) { copied = false } }
    }
}

/// Each one is placed once, not on every draw.
@MainActor private enum Drawings {
    private final class Kept { let made:Drawing?; init(_ made:Drawing?) { self.made = made } }
    private static let kept:NSCache<NSString,Kept> = { let cache = NSCache<NSString,Kept>(); cache.countLimit = 40; return cache }()
    static func of(_ text:String) -> Drawing? {
        if let found = kept.object(forKey:text as NSString) { return found.made }
        let made = Wire.diagram(text)
        kept.setObject(Kept(made),forKey:text as NSString)
        return made
    }
}

private struct DiagramArt:View {
    let made:Drawing, scale:Double
    var body:some View {
        Canvas { context,_ in
            var context = context
            context.scaleBy(x:scale,y:scale)
            paint(context)
        }
        .frame(width:made.width*scale,height:made.height*scale)
    }
    // As the computer paints it (`app/src/cards/diagram.rs`): the boxes come measured for these letters.
    private static let letter = 12.5, line = 16.0, small = 11.0, step = 14.0

    /// A piece of ink over the ground of the card, whole, so that no line shows through it.
    private func fill(_ context:GraphicsContext,_ path:Path,_ much:Double) {
        context.fill(path,with:.color(.surface))
        context.fill(path,with:.color(.ink.opacity(much)))
    }
    private func paint(_ context:GraphicsContext) {
        for g in made.groups {
            let box = Path(roundedRect:CGRect(x:g.x,y:g.y,width:g.w,height:g.h),cornerRadius:8)
            context.fill(box,with:.color(.ink.opacity(0.035)))
            context.stroke(box,with:.color(.ink.opacity(0.16)),lineWidth:1)
            context.write(g.title,CGPoint(x:g.x+10,y:g.y+5),0,Self.small,.medium,.ink2)
        }
        for e in made.edges { edge(context,e) }
        for n in made.nodes { node(context,n) }
        // Last, so that no line crosses the words of another.
        for e in made.edges where !e.label.isEmpty {
            let wide = (e.label.map { wideness($0,Self.small) }.max() ?? 0)+6, tall = Double(e.label.count)*Self.step, at = e.spot
            if e.curved { context.fill(Path(roundedRect:CGRect(x:at.x-wide/2,y:at.y-tall/2,width:wide,height:tall),cornerRadius:3),with:.color(.surface)) }
            for (i,text) in e.label.enumerated() { context.write(text,CGPoint(x:at.x,y:at.y-tall/2+Double(i)*Self.step),0.5,Self.small,.ink2) }
        }
    }
    private func edge(_ context:GraphicsContext,_ e:Drawing.Edge) {
        let points = e.path
        guard points.count > 1, let first = points.first, let last = points.last else { return }
        var path = Path(), next = points[1], before = points[points.count-2]
        path.move(to:first)
        if e.curved {
            // Smooth, going on in the way the whole of it goes, so that it leaves and arrives straight.
            let way = CGSize(width:last.x-first.x,height:last.y-first.y)
            let down = abs(way.height) >= abs(way.width)*0.35 && zip(points,points.dropFirst()).allSatisfy { ($1.y-$0.y)*way.height > 0 }
            for (i,(p,q)) in zip(points,points.dropFirst()).enumerated() {
                let half = CGSize(width:down ? 0 : (q.x-p.x)/2,height:down ? (q.y-p.y)/2 : 0)
                let a = CGPoint(x:p.x+half.width,y:p.y+half.height), b = CGPoint(x:q.x-half.width,y:q.y-half.height)
                path.addCurve(to:q,control1:a,control2:b)
                if i == 0 { next = a }
                before = b
            }
        } else { path.addLines(points) }
        // The line of life of who speaks stays behind.
        let faint = e.dashed && e.end == .none && e.label.isEmpty
        context.stroke(path,with:.color(.ink.opacity(faint ? 0.22 : 0.55)),style:StrokeStyle(lineWidth:e.thick ? 2.4 : 1.3,lineJoin:.round,dash:e.dashed ? [4,4] : []))
        tip(context,e.end,before,last)
        tip(context,e.start,next,first)
    }
    /// The end of a line, looking where it goes.
    private func tip(_ context:GraphicsContext,_ kind:Drawing.Tip,_ from:CGPoint,_ to:CGPoint) {
        let long = hypot(to.x-from.x,to.y-from.y)
        guard kind != .none, long > 0.01 else { return }
        let x = (to.x-from.x)/long, y = (to.y-from.y)/long
        func at(_ back:CGFloat,_ side:CGFloat) -> CGPoint { CGPoint(x:to.x-(x*back+y*side),y:to.y-(y*back-x*side)) }
        var path = Path()
        switch kind {
        case .none: break
        case .arrow: path.addLines([to,at(8,4),at(8,-4)]); path.closeSubpath(); fill(context,path,0.75)
        case .open: path.addLines([at(8,4.5),to,at(8,-4.5)]); context.stroke(path,with:.color(.ink.opacity(0.75)),lineWidth:1.3)
        case .cross: path.addLines([at(10,4),at(2,-4)]); path.addLines([at(10,-4),at(2,4)]); context.stroke(path,with:.color(.ink.opacity(0.75)),lineWidth:1.5)
        case .dot: let c = at(4,0); path.addEllipse(in:CGRect(x:c.x-4,y:c.y-4,width:8,height:8)); fill(context,path,0.75)
        }
    }
    private func node(_ context:GraphicsContext,_ n:Drawing.Node) {
        let box = CGRect(x:n.x,y:n.y,width:n.w,height:n.h), note = n.shape == .note
        func poly(_ all:[(Double,Double)]) -> Path { Path { p in p.addLines(all.map { CGPoint(x:n.x+$0.0,y:n.y+$0.1) }); p.closeSubpath() } }
        let path:Path = switch n.shape {
        case .diamond: poly([(n.w/2,0),(n.w,n.h/2),(n.w/2,n.h),(0,n.h/2)])
        case .hexagon: poly([(14,0),(n.w-14,0),(n.w,n.h/2),(n.w-14,n.h),(14,n.h),(0,n.h/2)])
        case .slant: poly([(14,0),(n.w,0),(n.w-14,n.h),(0,n.h)])
        case .store: Path { p in
            // A drum: its lid is seen from above.
            p.move(to:CGPoint(x:n.x,y:n.y+7))
            p.addQuadCurve(to:CGPoint(x:box.midX,y:n.y),control:CGPoint(x:n.x+n.w*0.1,y:n.y)); p.addQuadCurve(to:CGPoint(x:box.maxX,y:n.y+7),control:CGPoint(x:n.x+n.w*0.9,y:n.y))
            p.addLine(to:CGPoint(x:box.maxX,y:box.maxY-7))
            p.addQuadCurve(to:CGPoint(x:box.midX,y:box.maxY),control:CGPoint(x:n.x+n.w*0.9,y:box.maxY)); p.addQuadCurve(to:CGPoint(x:n.x,y:box.maxY-7),control:CGPoint(x:n.x+n.w*0.1,y:box.maxY))
            p.closeSubpath()
        }
        case .pill, .circle: Path(roundedRect:box,cornerRadius:n.h/2,style:.circular)
        case .round: Path(roundedRect:box,cornerRadius:12)
        case .note: Path(roundedRect:box,cornerRadius:4)
        case .box, .bar: Path(roundedRect:box,cornerRadius:7)
        }
        fill(context,path,note ? 0.12 : 0.07)
        if !note { context.stroke(path,with:.color(.ink.opacity(0.38)),lineWidth:1) }
        if n.shape == .store {
            let lid = Path { p in
                p.move(to:CGPoint(x:n.x,y:n.y+7))
                p.addQuadCurve(to:CGPoint(x:box.midX,y:n.y+14),control:CGPoint(x:n.x+n.w*0.1,y:n.y+14)); p.addQuadCurve(to:CGPoint(x:box.maxX,y:n.y+7),control:CGPoint(x:n.x+n.w*0.9,y:n.y+14))
            }
            context.stroke(lid,with:.color(.ink.opacity(0.38)),lineWidth:1)
        }
        let step = note ? Self.step : Self.line, top = n.y+(n.h-Double(n.lines.count)*step)/2+(n.shape == .store ? 4 : 0)
        for (i,text) in n.lines.enumerated() { context.write(text,CGPoint(x:box.midX,y:top+Double(i)*step),0.5,note ? Self.small : Self.letter,note ? .regular : .medium,.ink) }
    }
}
