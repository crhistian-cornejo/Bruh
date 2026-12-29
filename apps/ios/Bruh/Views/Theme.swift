import CoreHaptics
import SwiftUI
import UIKit

// The whole look is decided here: a near-white paper (near-black at night), almost no lines, pieces that float over it.

enum Space {
    /// From the edge of the screen to what is read.
    static let edge:CGFloat = 20
    static let gap:CGFloat = 12
    static let section:CGFloat = 26
}
enum Radius {
    static let card:CGFloat = 28
    static let bubble:CGFloat = 21
    static let field:CGFloat = 26
    static let inner:CGFloat = 16
}

extension Color {
    /// One colour by day and another by night. SwiftUI asks for it from its own threads too, so nothing here belongs to the main one.
    nonisolated init(day:UInt32,night:UInt32) {
        self.init(uiColor:UIColor { @Sendable trait in
            let hex = trait.userInterfaceStyle == .dark ? night : day
            return UIColor(red:CGFloat(hex>>16)/255,green:CGFloat(hex>>8&255)/255,blue:CGFloat(hex&255)/255,alpha:1)
        })
    }
    static var paper:Color { painted(0xFCFCFD,0x0A0A0B) { g,_ in g } }
    /// What lies on the paper: over a ground of the computer, a step towards white, longer by day.
    static var surface:Color { painted(0xFFFFFF,0x161618) { g,night in mix(g,0xFFFFFF,night ? 0.07 : 0.55) } }
    /// The boxes of the lists, on their white or their black: a clean grey, with nothing of the background in it.
    static let slab = Color(day:0xF2F3F5,night:0x1B1B1E)
    static var soft:Color { painted(0xF0F0F2,0x222225) { g,night in mix(g,night ? 0xFFFFFF : 0,night ? 0.11 : 0.06) } }
    /// The user's own words.
    static let bubble = Color(day:0x131316,night:0x2C2C31)
    static let ink = Color(uiColor:.label)
    /// A shade stronger over a painted ground, which leaves grey with less contrast than the near white.
    /// And over a background with something drawn, one more: they are read even on its brightest patch by night and its darkest
    /// by day, which are those of `Landscape::reach` on the computer.
    static var ink2:Color { Paint.shared.drawn ? Color(day:0x4B4B52,night:0xCACAD0) : Paint.shared.theme == nil ? Color(day:0x6C6C73,night:0x9B9BA2) : Color(day:0x55555C,night:0xB0B0B7) }
    static var ink3:Color { Paint.shared.drawn ? Color(day:0x6A6A71,night:0xA4A4AC) : Paint.shared.theme == nil ? Color(day:0xA6A6AD,night:0x67676E) : Color(day:0x8A8A91,night:0x7E7E86) }
    static let line = Color.primary.opacity(0.08)
    /// Lines added and removed, the computer's own green and red.
    static var good:Color { Paint.shared.drawn ? Color(day:0x14532A,night:0x9CDDAB) : Color(day:0x2C8A48,night:0x7AC58C) }
    static var bad:Color { Paint.shared.drawn ? Color(day:0x86200F,night:0xFFC2BB) : Color(day:0xC2412F,night:0xEF8A80) }
    /// The wave of what goes out, and that of what comes back: two, so one knows which was which without looking.
    static var outgoing:Color { accented ? accent : Color(day:0x7A6BFF,night:0x8D80FF) }
    static let incoming = Color(day:0xFF7A59,night:0xFF8A66)
    static let rose = Color(day:0xE0336A,night:0xF0548A)

    /// The colour of what is chosen on the computer, or the ink. White is read over it.
    static var accent:Color {
        guard let t = Paint.shared.theme, let day = t.light.accent, let night = t.dark.accent else { return ink }
        return Color(day:day,night:night)
    }
    static var accented:Bool { Paint.shared.theme.map { $0.light.accent != nil && $0.dark.accent != nil } ?? false }
    /// What is written over the accent.
    static var onAccent:Color { accented ? .white : paper }
    private static func painted(_ day:UInt32,_ night:UInt32,_ from:(UInt32,Bool) -> UInt32) -> Color {
        let t = Paint.shared.theme
        return Color(day:t?.light.ground.map { from($0,false) } ?? day,night:t?.dark.ground.map { from($0,true) } ?? night)
    }
    private static func mix(_ a:UInt32,_ b:UInt32,_ t:Double) -> UInt32 {
        [16,8,0].reduce(0) { all,shift in
            let x = Double(a>>shift&255), y = Double(b>>shift&255)
            return all | UInt32((x+(y-x)*t).rounded())<<shift
        }
    }
}

/// The background chosen on this phone and the colours that go with it. A plain one takes those of the computer, which are kept
/// here too, so that the app opens already painted.
@Observable final class Paint {
    static let shared = Paint()
    private(set) var backdrop = Backdrop.kept(UserDefaults.standard.string(forKey:Backdrop.store))
    var theme:RoomTheme? { backdrop.tones ?? sent }
    /// There is something drawn behind the words, and not one colour.
    var drawn:Bool { backdrop.land != nil }
    func choose(_ new:Backdrop) { backdrop = new; UserDefaults.standard.set(new.key,forKey:Backdrop.store) }
    private var sent = UserDefaults.standard.data(forKey:"paint").flatMap { try? JSONDecoder().decode(RoomTheme.self,from:$0) }
    func take(_ new:RoomTheme?) {
        guard new != sent else { return }
        sent = new
        UserDefaults.standard.set(new.flatMap { try? JSONEncoder().encode($0) },forKey:"paint")
    }
}

extension View {
    /// A list or a form over the computer's ground; without one it stays the system's.
    func themedList() -> some View { scrollContentBackground(.hidden).background { Ground(reading:true) } }
    /// A sheet over the same ground.
    func themedSheet() -> some View { presentationBackground { Ground(reading:true) } }
    /// The boxes of the rows of a list.
    func themedRows() -> some View { listRowBackground(Color.surface.opacity(0.86)) }
}

extension Animation {
    /// Under the finger.
    static let press = Animation.spring(duration:0.32,bounce:0.5)
    /// Something that changes place or shape.
    static let snap = Animation.spring(duration:0.4,bounce:0.24)
    static let calm = Animation.smooth(duration:0.45)
}

extension Font {
    /// Big figures: round, and every digit as wide as the next, so they roll in place.
    static func figure(_ size:CGFloat) -> Font { .system(size:size,weight:.semibold,design:.rounded).monospacedDigit() }
}

extension View {
    /// Soft and wide, barely there: it says that something floats, not that it has an edge.
    func lifted(_ strength:Double = 1) -> some View {
        shadow(color:.black.opacity(0.055*strength),radius:18,y:8).shadow(color:.black.opacity(0.03*strength),radius:3,y:1)
    }
    /// The system's glass, and something solid for who cannot read through it. `glass` is how much of a painted theme it carries: little of it lets what passes behind be seen.
    func floating(_ shape:some InsettableShape,interactive:Bool = true,shadow:Double = 1,glass:Double = 0.55) -> some View {
        modifier(Floating(shape:shape,interactive:interactive,shadow:shadow,tint:glass))
    }
    /// The box of a card: white over the paper, a hair of rim and a shadow.
    func surface(radius:CGFloat = Radius.card) -> some View { modifier(Boxed(radius:radius)) }
    func card(_ padding:CGFloat = 18) -> some View {
        self.padding(padding).frame(maxWidth:.infinity,alignment:.leading).surface()
    }
}

extension EnvironmentValues {
    /// On the clean ground of the lists, where the boxes are grey and flat.
    @Entry var clean = false
}
private struct Boxed:ViewModifier {
    let radius:CGFloat
    @Environment(\.clean) private var clean
    func body(content:Content) -> some View {
        let shape = RoundedRectangle(cornerRadius:radius,style:.continuous)
        if clean { content.background(Color.slab,in:shape).clipShape(shape) }
        else { content.background(Color.surface,in:shape).clipShape(shape).overlay(shape.strokeBorder(Color.line.opacity(0.7),lineWidth:0.6)).compositingGroup().lifted() }
    }
}

private struct Floating<S:InsettableShape>:ViewModifier {
    let shape:S
    let interactive:Bool
    let shadow:Double
    let tint:Double
    @Environment(\.accessibilityReduceTransparency) private var solid
    func body(content:Content) -> some View {
        if solid { content.background(Color.surface,in:shape).overlay(shape.strokeBorder(Color.line,lineWidth:1)).lifted(shadow) }
        else { content.glassEffect((interactive ? Glass.regular.interactive() : .regular).tint(Paint.shared.theme == nil ? nil : Color.surface.opacity(tint)),in:shape).lifted(shadow) }
    }
}

/// What the hand feels. Core Haptics for the two moments that have a shape of their own, the system's taps for the rest.
enum Haptics {
    enum Kind { case tap, select, lift, send, arrive }
    private static let engine:CHHapticEngine? = {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics, let made = try? CHHapticEngine() else { return nil }
        made.isAutoShutdownEnabled = true
        made.playsHapticsOnly = true
        return made
    }()
    static func play(_ kind:Kind) {
        switch kind {
        case .tap: UIImpactFeedbackGenerator(style:.light).impactOccurred(intensity:0.7)
        case .select: UISelectionFeedbackGenerator().selectionChanged()
        case .lift: UIImpactFeedbackGenerator(style:.medium).impactOccurred()
        // It swells and lets go, as the wave that goes up.
        case .send: pattern([hum(0,0.28,from:0.15,to:0.6),knock(0.27,0.8,0.55)])
        // Two soft knocks, the second one firmer: something was put down.
        case .arrive: pattern([knock(0,0.35,0.3),knock(0.11,0.65,0.6)])
        }
    }
    private static func knock(_ at:Double,_ force:Float,_ sharp:Float) -> CHHapticEvent {
        CHHapticEvent(eventType:.hapticTransient,parameters:[.init(parameterID:.hapticIntensity,value:force),.init(parameterID:.hapticSharpness,value:sharp)],relativeTime:at)
    }
    private static func hum(_ at:Double,_ long:Double,from:Float,to:Float) -> CHHapticEvent {
        CHHapticEvent(eventType:.hapticContinuous,parameters:[.init(parameterID:.hapticIntensity,value:(from+to)/2),.init(parameterID:.hapticSharpness,value:0.25),.init(parameterID:.attackTime,value:Float(long)*0.8)],relativeTime:at,duration:long)
    }
    private static func pattern(_ events:[CHHapticEvent]) {
        guard let engine, let made = try? CHHapticPattern(events:events,parameters:[]) else { return }
        try? engine.start()
        try? engine.makePlayer(with:made).start(atTime:CHHapticTimeImmediate)
    }
}
