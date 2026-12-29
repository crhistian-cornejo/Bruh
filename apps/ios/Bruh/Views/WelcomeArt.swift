import SwiftUI

// What the steps of the welcome show: pieces of the app itself, not drawings of something else.

/// The agent of the sample, the same on the card and on the drawn phone.
private enum Sample { static let ana:[UInt32] = [0xffeadb,0xfa9f78,0xf08335,0xffc157,0xfff0a3,0xd65e4d,0xfff1cc] }

/// A moment of work seen from the phone: an agent busy, a permission to give, and a word each way. The permission can be tried.
struct TasksSample<Seat:View>:View {
    @Binding var answer:Bool?
    /// How far the finger still is from this step: the pieces arrive one behind another.
    let away:Double
    /// Its ring turns only while it is looked at.
    let live:Bool
    /// Where he stands, answering.
    @ViewBuilder var seat:Seat

    var body:some View {
        VStack(spacing:10) {
            working.modifier(Behind(away:away,place:0))
            permission.modifier(Behind(away:away,place:1))
            mine.modifier(Behind(away:away,place:2))
            his.modifier(Behind(away:away,place:3))
        }
        .frame(width:344)
        // It is a picture of the app: the words of the step grow without limit, this one only a little.
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
    }

    private var working:some View {
        HStack(spacing:12) {
            AgentHead(colors:Sample.ana,size:30)
            VStack(alignment:.leading,spacing:1) {
                Text(verbatim:"Ana").font(.subheadline.weight(.semibold))
                Text("Ejecutando las pruebas").font(.footnote).foregroundStyle(Color.ink2)
            }
            Spacer(minLength:8)
            if live { Matrix(size:16) } else { Circle().stroke(Color.line,lineWidth:2).frame(width:16,height:16) }
        }
        .padding(.horizontal,16).padding(.vertical,12).surface(radius:24)
        .accessibilityElement(children:.combine)
    }

    private var permission:some View {
        VStack(alignment:.leading,spacing:12) {
            HStack(spacing:8) {
                Image(systemName:"hand.raised.fill").font(.footnote)
                Text("Subir los cambios").font(.headline)
            }
            // The hand says nothing by itself, and hiding only the picture is undone by the page's own flag.
            .accessibilityElement(children:.ignore).accessibilityLabel("Subir los cambios").accessibilityAddTraits(.isStaticText)
            Text(verbatim:"git push origin main").font(.footnote.monospaced()).frame(maxWidth:.infinity,alignment:.leading).padding(12)
                .background(.primary.opacity(0.06),in:.rect(cornerRadius:14,style:.continuous))
            ZStack {
                if let answer {
                    // Touching it again puts the question back.
                    Button { withAnimation(.snap) { self.answer = nil } } label: {
                        Label(answer ? "Permitido" : "No permitido",systemImage:answer ? "checkmark.circle.fill" : "xmark.circle")
                            .font(.subheadline.weight(.semibold)).frame(maxWidth:.infinity,minHeight:44).contentShape(.rect)
                    }
                    .buttonStyle(Press(scale:0.97)).transition(.scale(scale:0.9).combined(with:.opacity))
                } else {
                    HStack(spacing:10) {
                        Button { withAnimation(.snap) { answer = false } } label: { Text("No").frame(maxWidth:.infinity) }.buttonStyle(Pill())
                        Button { withAnimation(.snap) { answer = true }; Haptics.play(.arrive) } label: { Text("Permitir una vez").frame(maxWidth:.infinity) }.buttonStyle(Pill(filled:true))
                    }
                    .transition(.opacity)
                }
            }
        }
        .card(16)
    }

    private var mine:some View {
        HStack {
            Spacer(minLength:40)
            Text("¿Cómo va?").foregroundStyle(.white).padding(.horizontal,16).padding(.vertical,10)
                .background(Color.bubble,in:.rect(cornerRadius:Radius.bubble,style:.continuous))
        }
    }

    private var his:some View {
        HStack(spacing:8) {
            seat
            Text("Casi está.").padding(.horizontal,16).padding(.vertical,10)
                .background(Color.surface,in:.rect(cornerRadius:Radius.bubble,style:.continuous)).lifted()
            Spacer(minLength:40)
        }
    }
}

/// Each piece a little further behind than the one before while the step comes in or goes.
private struct Behind:ViewModifier {
    let away:Double
    let place:Int
    func body(content:Content) -> some View {
        content.offset(x:away > 0 ? away*Double(place)*64 : away*Double(3-place)*34)
    }
}

/// His computer and the phone, and the thread between them that nobody else holds.
struct LinkSample<Seat:View>:View {
    /// Something runs along the thread.
    let live:Bool
    /// Where he stands: inside the computer, which is where he lives.
    @ViewBuilder var seat:Seat

    private static var from:CGPoint { CGPoint(x:124,y:74) }
    private static var over:CGPoint { CGPoint(x:206,y:-22) }
    private static var to:CGPoint { CGPoint(x:276,y:80) }
    private static func along(_ t:Double) -> CGPoint {
        let u = 1-t
        return CGPoint(x:u*u*from.x+2*u*t*over.x+t*t*to.x,y:u*u*from.y+2*u*t*over.y+t*t*to.y)
    }

    var body:some View {
        ZStack(alignment:.topLeading) {
            computer
            seat.position(x:110,y:141)
            phone
            thread
            Image(systemName:"lock.fill").font(.system(size:15,weight:.semibold)).frame(width:38,height:38)
                .floating(.circle,interactive:false).position(Self.along(0.5))
                .accessibilityHidden(true)
        }
        .frame(width:320,height:214)
        .accessibilityElement(children:.contain)
    }

    private var computer:some View {
        ZStack(alignment:.topLeading) {
            box(18).frame(width:188,height:124).position(x:110,y:140)
            UnevenRoundedRectangle(bottomLeadingRadius:8,bottomTrailingRadius:8,style:.continuous).fill(Color.ink).frame(width:220,height:8).position(x:110,y:207)
        }
        .accessibilityHidden(true)
    }

    private var phone:some View {
        ZStack(alignment:.topLeading) {
            box(18).frame(width:68,height:128).position(x:276,y:147)
            Capsule().fill(Color.ink).frame(width:22,height:6).position(x:276,y:92)
            // What arrives there, as short as a glance.
            AgentHead(colors:Sample.ana,size:17).position(x:258,y:116)
            ForEach(Array([(270.0,26.0,112.0),(270,19,122),(250,44,142),(250,36,155)].enumerated()),id:\.offset) { _,bar in
                Capsule().fill(Color.primary.opacity(0.16)).frame(width:bar.1,height:6).position(x:bar.0+bar.1/2,y:bar.2)
            }
            Capsule().fill(Color.ink).frame(width:44,height:14).position(x:276,y:188)
        }
        .accessibilityHidden(true)
    }

    private func box(_ radius:CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius:radius,style:.continuous)
        return shape.fill(Color.surface).overlay(shape.strokeBorder(Color.ink,lineWidth:2.5)).lifted()
    }

    /// Dots, as the landscape is drawn. A swell goes each way along them, twelve times a second and only while it is seen.
    private var thread:some View {
        TimelineView(.animation(minimumInterval:1.0/12,paused:!live)) { time in
            Canvas { context,_ in
                let turn = (time.date.timeIntervalSinceReferenceDate*0.4).truncatingRemainder(dividingBy:1)
                for n in 0...22 {
                    let t = Double(n)/22, at = Self.along(t)
                    let swell = live ? max(0,1-abs(t-turn)*8,1-abs(t-(1-turn))*8) : 0
                    let side = 3+2.6*swell
                    context.fill(Path(ellipseIn:CGRect(x:at.x-side/2,y:at.y-side/2,width:side,height:side)),with:.color(Color.ink.opacity(0.3+0.7*swell)))
                }
            }
        }
        .frame(width:320,height:214)
        .allowsHitTesting(false).accessibilityHidden(true)
    }
}
