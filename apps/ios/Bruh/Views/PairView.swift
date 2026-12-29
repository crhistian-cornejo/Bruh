import SwiftUI

/// How he looks while pairing, for whoever draws him.
struct PairFace:Equatable { var mood = Mood.warm, activity:Activity?, look = SIMD2<Float>.zero }

/// The first screen, and the sheet to pair with another computer: he says hello and asks for the code. It is also the last step
/// of the welcome.
struct PairView:View {
    /// Set when it is a sheet over the app: it closes itself when done.
    var close:(() -> Void)?
    /// As the last step of the welcome he is already there: only his place is kept here, and it is told where it is and how he
    /// should look. Nil is the screen on its own.
    var lent:Lent?
    struct Lent {
        /// The space his place is measured in.
        let space:String
        let seat:(CGRect) -> Void
        let face:(PairFace) -> Void
        let poke:() -> Void
    }
    @Environment(Store.self) private var store
    @State private var scanning = false
    @State private var code = ""
    @State private var busy = false
    @State private var problem:String?
    /// The computer answered: the finder closes on him.
    @State private var cheer = false
    @FocusState private var writing:Bool
    @State private var spot = Spot()
    /// Where things are when the keyboard comes. Not observed: nothing is drawn from it.
    private final class Spot { var field = CGRect.zero, height:CGFloat = 0, offset:CGFloat = 0; var keys:CGFloat? }
    @State private var scroll = ScrollPosition()
    /// The height of the page with no keyboard.
    @State private var tall:CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.dynamicTypeSize) private var type

    var body:some View {
        ScrollViewReader { page in
        ScrollView {
            VStack(spacing:22) {
                Group {
                    if let lent {
                        // The room the live face takes: its frame is the head's.
                        Color.clear.frame(width:128*1.01,height:128*1.09).contentShape(.circle).onTapGesture { lent.poke() }
                            .onGeometryChange(for:CGRect.self) { $0.frame(in:.named(lent.space)) } action: { lent.seat($0) }
                            .accessibilityElement().accessibilityLabel(Text(verbatim:"Bruh")).accessibilityAddTraits(.isButton)
                    } else {
                        // On a short phone he makes room, so that the field is seen without scrolling.
                        Finder(face:face,busy:busy,found:cheer,side:tall > 0 && tall < 720 ? 168 : 256).padding(.top,close != nil ? 52 : tall < 720 ? 18 : 46)
                    }
                }
                .padding(.top,lent == nil ? 0 : 80).padding(.bottom,6)
                VStack(spacing:8) {
                    // One word, in the welcome: with very large text it is made smaller before it is cut in two.
                    Text(close != nil ? "Emparejar" : lent != nil ? "Emparejemos" : "Hola, soy Bruh").font(.largeTitle.weight(.bold))
                        .lineLimit(lent != nil ? 1 : nil).minimumScaleFactor(lent != nil ? 0.6 : 1)
                    Text("Escanea el código de tu ordenador.").foregroundStyle(Color.ink2)
                }
                .multilineTextAlignment(.center)
                // Where the code is, as one path on one line: chips of their own would wrap and read as two paths.
                // With large text one line cannot hold it, so each step goes under the one before.
                VStack(spacing:6) {
                    let long = type > .xLarge
                    let layout = long ? AnyLayout(VStackLayout(alignment:.leading,spacing:6)) : AnyLayout(HStackLayout(spacing:6))
                    layout {
                        HStack(spacing:6) { Image(systemName:"gearshape"); Text("Ajustes") }
                        HStack(spacing:6) { arrow; Text("Automatizaciones") }
                        HStack(spacing:6) { arrow; Text("Desde el teléfono") }
                    }
                    .font(.footnote.weight(.medium)).lineLimit(long ? 2 : 1).minimumScaleFactor(0.7).padding(.horizontal,13).padding(.vertical,9)
                    .background(Color.soft,in:.rect(cornerRadius:long ? 18 : 40,style:long ? .continuous : .circular))
                    #if targetEnvironment(simulator)
                    Text("y «Conectar el simulador»").font(.footnote).foregroundStyle(Color.ink2).padding(.top,4)
                    #endif
                }
                .accessibilityElement(children:.combine).padding(.bottom,4).fixedSize(horizontal:false,vertical:true)
                // On a tall phone he and his words stay up, and what is touched goes down to the thumb.
                if lent == nil { Spacer(minLength:0) }
                Button { problem = nil; scanning = true } label: { Label("Escanear el código",systemImage:"qrcode.viewfinder").font(.body.weight(.semibold)).frame(maxWidth:.infinity,minHeight:38) }.buttonStyle(Pill(filled:true)).disabled(busy)
                    // Larger than this its words no longer fit on the button.
                    .dynamicTypeSize(...DynamicTypeSize.accessibility1)
                VStack(spacing:14) {
                    HStack(spacing:6) {
                        TextField("",text:$code,prompt:Text("o pega el código").font(.callout)).font(.callout.monospaced()).accessibilityLabel("Código").textInputAutocapitalization(.never).autocorrectionDisabled().submitLabel(.go).focused($writing).onSubmit { go(code) }
                            .padding(.leading,16).frame(minHeight:44).accessibilityIdentifier("code")
                        // The system's own button: it pastes without asking for permission, because it was the user who pressed it.
                        if code.isEmpty { PasteButton(payloadType:String.self) { texts in Task { @MainActor in code = texts.first ?? ""; go(code) } }.buttonBorderShape(.capsule).labelStyle(.titleOnly).tint(Color(.systemGray)).disabled(busy) }
                        else { Button("Emparejar") { go(code) }.buttonStyle(Pill(filled:true)).disabled(busy) }
                    }
                    .padding(5).floating(.capsule)
                    if let problem { Label(problem,systemImage:"exclamationmark.circle").font(.footnote).multilineTextAlignment(.leading).transition(.opacity) }
                }
                .id("code")
                .onGeometryChange(for:CGRect.self) { $0.frame(in:.global) } action: { spot.field = $0 }
                // In the welcome the step before has just said it.
                if lent == nil { Label("Cifrado de extremo a extremo.",systemImage:"lock").font(.footnote).foregroundStyle(Color.ink2) }
            }
            // In the welcome nothing is left under the field, so while writing there is room to bring it clear of the keyboard.
            .padding(.horizontal,24).padding(.bottom,lent != nil && writing ? 112 : 32).frame(maxWidth:520).frame(maxWidth:.infinity,minHeight:lent == nil ? tall : nil)
        }
        // Clear of the keyboard, with what went wrong under it.
        .onReceive(NotificationCenter.default.publisher(for:UIResponder.keyboardDidShowNotification)) { note in
            spot.keys = (note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect)?.minY
            bring(page)
        }
        // In the welcome the page itself may be made shorter for the keyboard, after that notice.
        .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { height in
            let resized = height != spot.height
            spot.height = height
            if !writing { tall = height }
            if resized && lent != nil && writing { Task { @MainActor in bring(page) } }
        }
        }
        // The welcome has its own ground under it.
        .background {
            if lent == nil {
                ZStack(alignment:.top) {
                    Color.paper
                    // The ground of the app, bright behind him and gone where one reads and writes.
                    if let land = Paint.shared.backdrop.land ?? Backdrop.first.land {
                        LandView(land:land).mask {
                            LinearGradient(stops:[.init(color:.black,location:0),.init(color:.black,location:0.24),.init(color:.black.opacity(0.5),location:0.36),.init(color:.clear,location:0.5)],startPoint:.top,endPoint:.bottom)
                        }
                    }
                }
                .ignoresSafeArea()
            }
        }
        .onChange(of:face,initial:true) { lent?.face(face) }
        .overlay(alignment:.topTrailing) { if let close { Orbit(symbol:"xmark",name:"Cerrar",size:40,action:close).padding(16) } }
        .scrollDismissesKeyboard(.interactively)
        .scrollPosition($scroll)
        .onScrollGeometryChange(for:CGFloat.self) { $0.contentOffset.y+$0.contentInsets.top } action: { _,y in spot.offset = y }
        #if DEBUG
        // For photographs with the keyboard up: `BRUH_OPEN=type`.
        .task { if Demo.open("type") { try? await Task.sleep(for:.seconds(3)); writing = true } }
        #endif
        .animation(.smooth(duration:0.25),value:problem)
        .sensoryFeedback(.error,trigger:problem) { $1 != nil }
        .fullScreenCover(isPresented:$scanning) { ScanView { found in scanning = false; go(found) } }
    }
    /// The field, centred. In the welcome only as far as the keyboard makes it: he is drawn over the page, and on a tall phone
    /// nothing has to move, as on the screen on its own. By distance, because an anchor misses on a page made shorter.
    private func bring(_ page:ScrollViewProxy) {
        let animation:Animation? = reduced ? nil : .smooth(duration:0.25)
        if lent == nil { withAnimation(animation) { page.scrollTo("code",anchor:.center) }; return }
        guard let keys = spot.keys else { return }
        let under = spot.field.maxY+14-keys
        if under > 0 { withAnimation(animation) { scroll.scrollTo(y:spot.offset+under) } }
    }
    private var face:PairFace {
        PairFace(mood:busy ? .thinking : problem == nil ? .warm : .unsure,activity:busy ? .thinking : nil,look:writing ? SIMD2(0,0.7) : .zero)
    }
    private var arrow:some View { Image(systemName:"chevron.right").font(.caption2.weight(.semibold)).foregroundStyle(Color.ink3).accessibilityHidden(true) }
    private func go(_ code:String) {
        writing = false; busy = true; problem = nil
        Task {
            do { try await store.pair(code); cheer = true; close?() } catch { problem = error.localizedDescription }
            busy = false
        }
    }
}

/// He, in the finder that will look for the code: a light goes over him once when he arrives and he follows it with his eyes, and
/// the corners close in while it connects.
private struct Finder:View {
    let face:PairFace, busy:Bool, found:Bool, side:CGFloat
    @State private var pass:CGFloat = 0
    @State private var lit = false
    @State private var eyes = SIMD2<Float>.zero
    @State private var arrived = false
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorScheme) private var scheme
    var body:some View {
        ZStack {
            Face(mood:found ? .delighted : face.mood,activity:face.activity,size:side*0.67,look:eyes == .zero ? face.look : eyes)
            // Thin, bright in the middle, as the light of a reader.
            Capsule().fill(LinearGradient(colors:[.clear,light,light,.clear],startPoint:.leading,endPoint:.trailing))
                .frame(width:side-36,height:2.5).shadow(color:light.opacity(0.9),radius:9)
                .offset(y:(pass-0.5)*(side-44)).opacity(lit ? 0.95 : 0).allowsHitTesting(false)
            Corners(radius:side*0.156,arm:side*0.133).stroke(Color.ink,style:StrokeStyle(lineWidth:3.5,lineCap:.round))
                .scaleEffect(found ? 0.8 : busy ? 0.88 : arrived || reduced ? 1 : 1.18).opacity(arrived || reduced ? 1 : 0)
                .animation(reduced ? nil : .spring(duration:0.55,bounce:0.3),value:busy).animation(reduced ? nil : .spring(duration:0.4,bounce:0.35),value:found)
                .allowsHitTesting(false).accessibilityHidden(true)
        }
        .frame(width:side,height:side)
        .task {
            guard !reduced else { arrived = true; return }
            try? await Task.sleep(for:.milliseconds(350))
            withAnimation(.spring(duration:0.7,bounce:0.28)) { arrived = true }
            try? await Task.sleep(for:.milliseconds(600))
            await sweep()
        }
        .onChange(of:busy) { _,now in if now && !reduced { Task { await sweep() } } }
    }
    /// White is not seen over a light ground.
    private var light:Color { scheme == .dark ? .white : .accent }
    /// Down and back up, and it goes out: nothing is left moving.
    private func sweep() async {
        guard !lit else { return }
        pass = 0; eyes = SIMD2(0,-0.8)
        withAnimation(.easeOut(duration:0.2)) { lit = true }
        for way in [1,0] as [CGFloat] {
            withAnimation(.easeInOut(duration:0.95)) { pass = way }
            for one in 1...8 {
                try? await Task.sleep(for:.milliseconds(119))
                if Task.isCancelled { lit = false; eyes = .zero; return }
                let along = Float(one)/8, eased = along*along*(3-2*along)
                eyes = SIMD2(0,(way == 1 ? eased : 1-eased)*1.6-0.8)
            }
        }
        withAnimation(.easeIn(duration:0.25)) { lit = false }
        eyes = .zero
    }
}
/// The four corners of a rounded square.
private struct Corners:Shape {
    let radius:CGFloat, arm:CGFloat
    nonisolated func path(in rect:CGRect) -> Path {
        var path = Path()
        for turn in 0..<4 {
            var one = Path()
            one.move(to:CGPoint(x:0,y:radius+arm))
            one.addLine(to:CGPoint(x:0,y:radius))
            one.addArc(center:CGPoint(x:radius,y:radius),radius:radius,startAngle:.degrees(180),endAngle:.degrees(270),clockwise:false)
            one.addLine(to:CGPoint(x:radius+arm,y:0))
            let half = rect.width/2
            path.addPath(one,transform:CGAffineTransform(translationX:rect.midX,y:rect.midY).rotated(by:.pi/2*CGFloat(turn)).translatedBy(x:-half,y:-half))
        }
        return path
    }
}
