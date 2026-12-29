import SwiftUI

/// The first time: who he is, what is done from here, how the two are linked, and pairing. It is one scene that the finger
/// moves along: the landscape of the chat behind, the cat walking on it, and him going from one place to the next.
struct WelcomeView:View {
    /// Set when it is seen again from the settings: it closes itself, and there is nothing to pair at the end.
    var close:(() -> Void)?
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.scenePhase) private var phase
    @Environment(\.dynamicTypeSize) private var type
    /// Where the sun stands, which goes down as the words over it grow.
    @ScaledMetric(relativeTo:.largeTitle) private var skyline = 204.0
    @State private var position = ScrollPosition()
    /// In steps: 1.5 is half way from the second to the third. The whole scene is drawn from it.
    @State private var progress = 0.0
    @State private var width:CGFloat = 0
    /// The step it last stood on, for when the screen turns.
    @State private var resting = 0
    /// His place in each step, in that step's own space.
    @State private var seats = [Int:CGRect]()
    /// Skipping goes straight to the end: from where, so that he does not call at every step on the way.
    @State private var leap:Double?
    @State private var pokes = 0
    /// What was answered to the sample of a permission.
    @State private var answer:Bool?
    @State private var pairFace = PairFace()
    @State private var arrived = false
    @State private var touch:Touch?
    @State private var low = ProcessInfo.processInfo.isLowPowerModeEnabled
    @AccessibilityFocusState private var read:Int?

    private var steps:Int { close == nil ? 4 : 3 }
    private var step:Int { min(max(Int(progress.rounded()),0),steps-1) }
    /// From 0 to 1 while it goes into pairing: the ground steps down and the controls of the welcome leave.
    private var leaving:Double { close == nil ? Engraving.smooth(progress-2) : 0 }
    /// The size he is drawn at; smaller places shrink him, so he is sharp everywhere.
    private static let big:CGFloat = 188
    nonisolated private static func space(_ step:Int) -> String { "welcome\(step)" }

    private struct Room { let size:CGSize, insets:EdgeInsets
        var wide:Bool { size.width > size.height }
        /// Kept clear under the steps for the dots and the button.
        var bar:CGFloat { wide ? 62 : 108 }
    }

    var body:some View {
        GeometryReader { outer in
            let insets = outer.safeAreaInsets
            GeometryReader { space in
                let room = Room(size:space.size,insets:insets)
                ZStack(alignment:.topLeading) {
                    pages(room)
                    him(room)
                    corner(room)
                    foot(room)
                }
            }
            .ignoresSafeArea(.container,edges:.horizontal)
        }
        .background { ground }
        .background(Color.paper.ignoresSafeArea())
        .simultaneousGesture(SpatialTapGesture(coordinateSpace:.global).onEnded { touch = Touch(at:$0.location,when:.now) })
        .sensoryFeedback(.selection,trigger:step)
        .onChange(of:step) { _,now in
            read = now
            if now == 0 { answer = nil }
            // Whoever got as far as pairing has seen it, even if the app is closed there.
            if now == 3 { Greeting.seen() }
        }
        .onReceive(NotificationCenter.default.publisher(for:.NSProcessInfoPowerStateDidChange).receive(on:DispatchQueue.main)) { _ in low = ProcessInfo.processInfo.isLowPowerModeEnabled }
        .onAppear { withAnimation(reduced ? .easeOut(duration:0.5) : .spring(duration:0.8,bounce:0.3).delay(0.1)) { arrived = true } }
        #if DEBUG
        .task { await demo() }
        #endif
    }

    private var ground:some View {
        GeometryReader { space in
            let bottom = space.safeAreaInsets.bottom, top = space.safeAreaInsets.top
            let wide = space.size.width > space.size.height
            // Nothing moves under the pairing form, as it does not on that screen by itself.
            Panorama(progress:progress,rise:bottom+(wide ? 70 : 104),orbTop:top+(wide ? 40 : skyline),still:reduced || low,paused:phase != .active || leaving > 0.99,tap:touch,sky:1-leaving)
                .opacity((1-0.66*leaving)*(type.isAccessibilitySize ? 0.3 : 1))
                .offset(y:reduced ? 0 : 130*leaving)
                .ignoresSafeArea()
        }
        // The keyboard of the last step does not move the land.
        .ignoresSafeArea(.keyboard)
    }

    // MARK: Steps

    private func pages(_ room:Room) -> some View {
        ScrollView(.horizontal) {
            HStack(spacing:0) {
                ForEach(0..<steps,id:\.self) { one in
                    page(one,room)
                        .frame(width:room.size.width,height:room.size.height)
                        .coordinateSpace(.named(Self.space(one)))
                        .modifier(Pinned(on:reduced))
                        .accessibilityHidden(one != step)
                }
            }
        }
        .scrollTargetBehavior(.paging).scrollIndicators(.hidden).scrollPosition($position)
        .onScrollGeometryChange(for:Double.self) { $0.containerSize.width > 0 ? $0.contentOffset.x/$0.containerSize.width : 0 } action: { _,now in
            progress = now
            if abs(now-now.rounded()) < 0.01 { resting = Int(now.rounded()); leap = nil }
        }
        .onScrollPhaseChange { _,now in if now == .interacting { leap = nil } }
        .onChange(of:room.size.width,initial:true) { old,now in
            width = now
            if old != now { position.scrollTo(x:CGFloat(resting)*now) }
        }
    }

    @ViewBuilder private func page(_ one:Int,_ room:Room) -> some View {
        if one == 3 {
            PairView(lent:.init(space:Self.space(3),seat:{ seats[3] = $0 },face:{ pairFace = $0 },poke:poke))
        } else {
            // With very large text the step scrolls; otherwise everything has its room and nothing moves up or down.
            if type.isAccessibilitySize {
                ScrollView {
                    VStack(spacing:24) {
                        words(one,leading:false)
                        picture(one).frame(height:one == 0 ? 180 : 300)
                    }
                    .padding(.horizontal,max(24,room.insets.leading)).padding(.top,62).padding(.bottom,28)
                }
                .scrollBounceBehavior(.basedOnSize)
                // It ends over the controls, fading: there is more underneath.
                .mask { VStack(spacing:0) { Color.black; LinearGradient(colors:[.black,.clear],startPoint:.top,endPoint:.bottom).frame(height:28) } }
                .padding(.bottom,room.bar+(room.wide ? 0 : 20))
            } else {
                // The same views either way round: with others, the ones leaving would have the last word on where he stands.
                let layout = room.wide ? AnyLayout(HStackLayout(spacing:24)) : AnyLayout(VStackLayout(spacing:0))
                layout {
                    words(one,leading:room.wide)
                        .padding(.horizontal,room.wide ? 0 : 28).padding(.top,room.wide ? 0 : room.size.height < 700 ? 48 : 64)
                        .frame(maxWidth:.infinity,alignment:room.wide ? .leading : .center)
                    picture(one).padding(.vertical,8)
                        // Lying down, the picture keeps clear of the button at the top right.
                        .padding(.trailing,room.wide ? 84 : 0)
                        .frame(maxWidth:.infinity,maxHeight:.infinity)
                }
                .padding(.leading,room.wide ? max(32,room.insets.leading+12) : 0).padding(.trailing,room.wide ? max(20,room.insets.trailing) : 0)
                .padding(.bottom,room.bar)
                .frame(maxWidth:room.wide ? .infinity : 640).frame(maxWidth:.infinity)
            }
        }
    }

    private static let titles:[LocalizedStringKey] = ["Hola, soy Bruh","Mira, aprueba y pide","Solo entre nosotros"]
    private static let lines:[LocalizedStringKey] = ["Vivo en tu ordenador. Desde aquí me llevas contigo.","Ves lo que hago, me das permiso y me mandas tareas.","Va cifrado y directo a tu ordenador, sin cuentas ni servidores."]

    private func words(_ one:Int,leading:Bool) -> some View {
        VStack(alignment:leading ? .leading : .center,spacing:10) {
            Text(Self.titles[one]).font(.largeTitle.weight(.bold)).accessibilityAddTraits(.isHeader).accessibilityFocused($read,equals:one)
            Text(Self.lines[one]).font(.body).foregroundStyle(Color.ink2)
        }
        .multilineTextAlignment(leading ? .leading : .center)
        .fixedSize(horizontal:false,vertical:true)
        // Two headlines are never read one over the other.
        .opacity(arrived ? max(0,1-1.5*abs(progress-Double(one))) : 0)
        .offset(y:arrived || reduced ? 0 : 14)
    }

    @ViewBuilder private func picture(_ one:Int) -> some View {
        switch one {
        case 0:
            GeometryReader { space in
                let side = max(60,min(Self.big,space.size.height*0.62,space.size.width*0.52))
                seat(0,side).position(x:space.size.width/2,y:space.size.height*0.48)
            }
        case 1:
            Fitted { TasksSample(answer:$answer,away:reduced ? 0 : 1-progress,live:step == 1) { seat(1,46) } }
        default:
            Fitted { LinkSample(live:step == 2 && !reduced && !low && phase == .active) { seat(2,66) } }
        }
    }

    // MARK: Him

    /// An empty place with his measures. He is drawn over the steps, so that he can go from one to the next.
    private func seat(_ one:Int,_ side:CGFloat) -> some View {
        Color.clear.frame(width:side*1.01,height:side*1.09)
            .onGeometryChange(for:CGRect.self) { $0.frame(in:.named(Self.space(one))) } action: { seats[one] = $0 }
            .contentShape(.circle).onTapGesture(perform:poke)
            .accessibilityElement().accessibilityLabel(Text(verbatim:"Bruh")).accessibilityAddTraits(.isButton)
    }

    private func poke() { pokes += 1; Haptics.play(.tap) }

    private var mood:Mood {
        switch step {
        case 0: .warm
        case 1: answer.map { $0 ? .delighted : .unsure } ?? .curious
        case 2: .calm
        default: pairFace.mood
        }
    }
    /// At what the step shows, and ahead of the finger while it moves.
    private var look:SIMD2<Float> {
        let base:SIMD2<Float> = switch step { case 1: SIMD2(0.6,-0.1); case 2: SIMD2(0.8,0.2); case 3: pairFace.look; default: .zero }
        let lean = (max(-0.5,min(0.5,progress-Double(step)))*20).rounded()/10
        return SIMD2(base.x+Float(lean),base.y)
    }

    private struct Place { var centre:CGPoint, side:CGFloat, opacity:Double }
    private func place(_ room:Room) -> Place? {
        let last = Double(steps-1), at = min(max(progress,0),last)
        var from = min(Int(at),steps-1), to = min(from+1,steps-1), part = at-Double(from)
        if let leap, last-leap > 0.5 { from = Int(leap.rounded()); to = steps-1; part = min(max((at-leap)/(last-leap),0),1) }
        guard let a = seats[from] ?? seats[step], let b = seats[to] ?? seats[from] else { return nil }
        func centre(_ rect:CGRect) -> CGPoint { CGPoint(x:rect.midX,y:rect.midY) }
        if reduced {
            // No journey: he fades out of one place and into the other.
            let near = part < 0.5 ? a : b
            return Place(centre:centre(near),side:near.width/1.01,opacity:abs(1-2*part))
        }
        let t = Engraving.smooth(part)
        var x = a.midX+(b.midX-a.midX)*t
        // Past either end he goes with the page.
        x -= (progress-at)*room.size.width
        // A hop, not a straight line.
        let y = a.midY+(b.midY-a.midY)*t-28*sin(.pi*part)
        return Place(centre:CGPoint(x:x,y:y),side:(a.width+(b.width-a.width)*t)/1.01,opacity:1)
    }

    /// He is drawn over everything, so when his place scrolls out of sight he has to go with it: under the controls, with very
    /// large text, or past the top.
    private func shown(_ place:Place,_ room:Room) -> Double {
        // Over the top too: pairing scrolls up for the keyboard.
        let above = min(max(1+(place.centre.y-place.side/2)/(place.side/2),0),1)
        guard type.isAccessibilitySize, step < 3 else { return above }
        return above*min(max((room.size.height-room.bar-(room.wide ? 0 : 20)-place.centre.y)/24,0),1)
    }

    @ViewBuilder private func him(_ room:Room) -> some View {
        if let place = place(room) {
            Face(mood:mood,activity:step == 3 ? pairFace.activity : nil,size:Self.big,look:look,poked:pokes)
                .scaleEffect(place.side/Self.big*(arrived || reduced ? 1 : 0.6))
                .position(place.centre)
                .opacity(place.opacity*shown(place,room))
                .allowsHitTesting(false)
        }
    }

    // MARK: Controls

    /// Skip while there is something to skip; seen again, the way out.
    private func corner(_ room:Room) -> some View {
        HStack {
            Spacer()
            if let close { Orbit(symbol:"xmark",name:"Cerrar",size:40,action:close) }
            else {
                Button { skip() } label: { Text("Saltar").font(.subheadline.weight(.medium)).padding(.horizontal,16).frame(minHeight:40).contentShape(.capsule) }
                    .buttonStyle(Press()).floating(.capsule).dynamicTypeSize(...DynamicTypeSize.accessibility1)
                    .accessibilityHint("Va directo a emparejar")
            }
        }
        .padding(.top,room.insets.top > 0 ? 6 : 12).padding(.trailing,max(16,room.insets.trailing))
        .opacity(1-leaving).allowsHitTesting(leaving < 0.5).accessibilityHidden(leaving > 0.5)
        // Read first: it is at the top.
        .accessibilitySortPriority(1)
    }

    private func foot(_ room:Room) -> some View {
        let layout = room.wide ? AnyLayout(HStackLayout(spacing:24)) : AnyLayout(VStackLayout(spacing:18))
        let label:LocalizedStringKey = step == 0 ? "Empezar" : close != nil && step == steps-1 ? "Listo" : "Seguir"
        return layout {
            dots
            Button { next() } label: { Text(label).font(.body.weight(.semibold)).frame(maxWidth:.infinity,minHeight:38).contentTransition(.opacity) }
                .buttonStyle(Pill(filled:true)).frame(maxWidth:room.wide ? 240 : 420)
                .dynamicTypeSize(...DynamicTypeSize.accessibility2)
        }
        .padding(.horizontal,24).padding(.bottom,room.insets.bottom > 0 ? 6 : 16)
        .frame(maxWidth:.infinity,maxHeight:.infinity,alignment:.bottom)
        .animation(.smooth(duration:0.25),value:step)
        .opacity((arrived ? 1 : 0)*(1-leaving)).offset(y:reduced ? 0 : 40*leaving)
        .allowsHitTesting(leaving < 0.5).accessibilityHidden(leaving > 0.5)
    }

    /// The one being read is long; it stretches from one to the next with the finger.
    private var dots:some View {
        HStack(spacing:6) {
            ForEach(0..<steps,id:\.self) { one in
                let near = max(0,1-abs(progress-Double(one)))
                Capsule().fill(Color.ink).opacity(0.2+0.8*near).frame(width:6+14*near,height:6)
            }
        }
        .frame(height:8)
        .accessibilityElement().accessibilityLabel(Text("Paso \(step+1) de \(steps)"))
    }

    private func next() {
        if step < steps-1 { go(step+1) } else { close?() }
    }
    private func skip() { leap = progress; go(steps-1) }
    private func go(_ one:Int) {
        withAnimation(reduced ? .easeInOut(duration:0.45) : .smooth(duration:0.6)) { position.scrollTo(x:CGFloat(one)*width) }
    }

    #if DEBUG
    /// For photographs in the simulator: `BRUH_WELCOME` is the step to stand on, from 1, and may be in between two («2.5»).
    /// `BRUH_OPEN=approved` answers the sample, `wide` turns the screen and `play` walks through it by itself, for recordings.
    private func demo() async {
        let asked = ProcessInfo.processInfo.environment
        try? await Task.sleep(for:.milliseconds(700))
        if Demo.open("approved") { answer = true }
        if Demo.open("wide"), let scene = UIApplication.shared.connectedScenes.first as? UIWindowScene {
            scene.requestGeometryUpdate(.iOS(interfaceOrientations:.landscapeRight))
            try? await Task.sleep(for:.seconds(1.5))
        }
        if let at = asked["BRUH_WELCOME"].flatMap(Double.init), at > 1 { position.scrollTo(x:CGFloat(at-1)*width) }
        guard Demo.open("play") else { return }
        try? await Task.sleep(for:.seconds(3))
        for one in 1..<steps { go(one); try? await Task.sleep(for:.seconds(2)) }
    }
    #endif
}

/// With Reduce Motion the steps do not travel: each stays where it is and one fades into the other.
private struct Pinned:ViewModifier {
    let on:Bool
    func body(content:Content) -> some View {
        if on {
            content.visualEffect { view,proxy in
                let away = proxy.frame(in:.scrollView(axis:.horizontal)).minX
                return view.offset(x:-away).opacity(max(0,1-1.6*abs(away)/max(proxy.size.width,1)))
            }
        } else { content }
    }
}

/// A picture drawn at its own size and made smaller when the room is short, never bigger.
private struct Fitted<Content:View>:View {
    @ViewBuilder var content:Content
    @State private var natural = CGSize.zero
    var body:some View {
        GeometryReader { space in
            let scale = natural.width > 0 && natural.height > 0 ? min(1,space.size.width/natural.width,space.size.height/natural.height) : 1
            content.fixedSize()
                .onGeometryChange(for:CGSize.self) { $0.size } action: { natural = $0 }
                .scaleEffect(scale)
                .frame(width:space.size.width,height:space.size.height)
        }
    }
}
