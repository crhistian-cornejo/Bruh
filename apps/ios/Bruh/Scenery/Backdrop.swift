import SwiftUI

/// A background of the window: a scene, which has something alive in it, or a gradient of grain, which never moves.
nonisolated struct Land:Decodable, Hashable, Sendable {
    struct Name:Decodable, Hashable, Sendable {
        let es:String, en:String, zh:String
        /// The words come with the drawing, from the computer's own tables, so they are not in the catalog of the phone.
        var said:String {
            let code = Bundle.main.preferredLocalizations.first ?? "es"
            return code.hasPrefix("zh") ? zh : code.hasPrefix("en") ? en : es
        }
    }
    let key:String, name:Name
    /// (in the dark, in the light)
    let accent:[UInt32], ground:[UInt32]
    let still:Bool
    /// Where the tree or the tower of some stands: a narrow frame looks that way.
    let aside:Double
    /// The colour of its air, which its whites and its blacks lean to: `Landscape::haze` on the computer, with its shares.
    func haze(dark:Bool) -> UInt32 { dark ? Tint.mix(ground[0],accent[0],0.24) : Tint.mix(ground[1],accent[1],0.22) }
}
/// Two colours from top to bottom, with nothing drawn.
nonisolated struct Wash:Decodable, Hashable, Sendable { let key:String, name:Land.Name, tint:UInt32, dark:[UInt32], light:[UInt32] }

/// The table and the shader that `marks.sh` makes out of the computer's own sources when the app is built.
nonisolated enum Gallery {
    private struct Table:Decodable { var places = [Land](), washes = [Wash]() }
    private static let table:Table = file("json").flatMap { try? JSONDecoder().decode(Table.self,from:$0) } ?? Table()
    static let places = table.places, washes = table.washes
    static let numbers = Dictionary(uniqueKeysWithValues:places.enumerated().map { ($1.key,$0) })
    static func file(_ kind:String) -> Data? { try? Data(contentsOf:Bundle.main.bundleURL.appending(path:"Marks/scenery."+kind)) }
}

/// What is behind the lists, the sheets and the chat. It is kept by its key, the same one the computer uses.
nonisolated struct Backdrop:Hashable, Sendable {
    let key:String
    static let store = "backdrop", landscapeKey = "landscape"
    static let plain = Backdrop(key:"liso")
    /// The one a phone starts with.
    static let first = Backdrop(key:"fluid")
    /// The pictures the phone drew before it had those of the computer, and what stands in their place for who had chosen them.
    private static let gone = ["trama":"lattice","lluvia":"rain","relieve":"terraces"]
    static func kept(_ said:String?) -> Backdrop {
        guard let said else { return first }
        let one = Backdrop(key:gone[said] ?? said)
        return one == plain || one.land != nil || one.wash != nil ? one : first
    }
    var land:Land? { Gallery.numbers[key].map { Gallery.places[$0] } }
    var wash:Wash? { Gallery.washes.first { $0.key == key } }
    var name:String { land?.name.said ?? wash?.name.said ?? String(localized:"Liso") }
    /// The colours it brings to everything over it; the plain one leaves those of the computer.
    var tones:RoomTheme? {
        if let land { return RoomTheme(light:Tone(accent:land.accent[1],ground:land.ground[1]),dark:Tone(accent:land.accent[0],ground:land.ground[0])) }
        if let wash { return RoomTheme(light:Tone(accent:nil,ground:wash.light[1]),dark:Tone(accent:nil,ground:wash.dark[1])) }
        return nil
    }
}

/// The chosen background, the whole screen. Over it goes some of its own ground, so that a bright patch never washes out the
/// words: the shares are those of `Landscape::focus` on the computer, with its usual presence.
struct Ground:View {
    /// Behind a conversation or a sheet, where there is more to read.
    var reading = false
    var body:some View {
        let backdrop = Paint.shared.backdrop
        ZStack {
            Color.paper
            if let land = backdrop.land {
                LandView(land:land,calm:true).id(land.key).transition(.opacity)
                Color.paper.opacity(Self.veil(land,reading:reading))
            } else if let wash = backdrop.wash { WashView(wash:wash) }
        }
        .animation(.calm,value:backdrop).ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }
    static func veil(_ land:Land,reading:Bool) -> Double {
        let bare = (1-0.7)*0.9, focus = 0.35+(reading ? land.still ? 0.06 : 0.13 : 0)
        return bare+(1-bare)*focus
    }
}

/// The ground of the lists: white by day and black by night, clean, and the chosen background only at the top, where it comes
/// apart grain by grain, as the light of the notch does. With nearly nothing over it, its colours are the real ones.
struct CleanGround:View {
    @State private var fall:CGImage?
    var body:some View {
        let backdrop = Paint.shared.backdrop
        GeometryReader { space in
            ZStack {
                Color(day:0xFFFFFF,night:0x000000)
                Group {
                    if let land = backdrop.land { LandView(land:land,calm:true).id(land.key).saturation(1.25) }
                    else if let wash = backdrop.wash { WashView(wash:wash) }
                }
                .mask { if let fall { Image(decorative:fall,scale:1).resizable().interpolation(.none) } }
                .transition(.opacity)
            }
            .task(id:space.size) {
                let size = space.size
                guard size.width > 0, size.height > 0 else { return }
                let made = await Task.detached(priority:.userInitiated) { Weave.fall(size,from:0.1,to:0.62,most:0.74) }.value
                if !Task.isCancelled { fall = made }
            }
        }
        .animation(.calm,value:backdrop).ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }
}

struct WashView:View {
    let wash:Wash
    var body:some View {
        LinearGradient(colors:[Color(day:wash.light[0],night:wash.dark[0]),Color(day:wash.light[1],night:wash.dark[1])],startPoint:.top,endPoint:.bottom)
    }
}

/// A background as it is drawn: its still sheet, printed once for its size, and over it what is alive in a scene.
struct LandView:View {
    let land:Land
    /// Behind words nothing in it shines as much as they do.
    var calm = false
    /// A small one for choosing: nothing moves.
    var card = false
    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var display
    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.scenePhase) private var phase
    @State private var picture:CGImage?
    @State private var low = ProcessInfo.processInfo.isLowPowerModeEnabled
    var body:some View {
        GeometryReader { space in
            let sheet = Print(land:land,dark:scheme == .dark,calm:calm,points:space.size,display:display)
            let shown = Printer.kept(sheet) ?? picture
            ZStack {
                if let shown {
                    // The grain of a gradient falls on whole pixels of the screen: smoothed, it would turn into mist.
                    Image(decorative:shown,scale:1).resizable().interpolation(land.still ? .none : .high).transition(.opacity)
                }
                if !card && !land.still && shown != nil { Stirring(sheet:sheet,moving:!reduced && !low && phase == .active) }
            }
            .task(id:sheet) {
                guard sheet.wide > 0, sheet.tall > 0, Printer.kept(sheet) == nil else { return }
                // A window that is being resized, or a phone that turns, asks for many on its way.
                if picture != nil { try? await Task.sleep(for:.milliseconds(180)) }
                if Task.isCancelled { return }
                let made = await Printer.print(sheet)
                if !Task.isCancelled, let made { withAnimation(reduced ? nil : .easeOut(duration:0.45)) { picture = made } }
            }
        }
        .allowsHitTesting(false).accessibilityHidden(true)
        .onReceive(NotificationCenter.default.publisher(for:.NSProcessInfoPowerStateDidChange).receive(on:DispatchQueue.main)) { _ in low = ProcessInfo.processInfo.isLowPowerModeEnabled }
    }
}

/// The backgrounds to choose from, each as it looks: the gradients first, then the scenes, then the plain colours.
struct BackdropPicker:View {
    @State private var wide:CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        ScrollView {
            LazyVStack(alignment:.leading,spacing:26,pinnedViews:[]) {
                part("Gradientes",Gallery.places.filter(\.still).map { Backdrop(key:$0.key) })
                part("Paisajes",Gallery.places.filter { !$0.still }.map { Backdrop(key:$0.key) })
                part("Colores",[.plain]+Gallery.washes.map { Backdrop(key:$0.key) })
            }
            .padding(.horizontal,Space.edge).padding(.vertical,12)
        }
        .background { Ground(reading:true) }
        .navigationTitle("Fondo").navigationBarTitleDisplayMode(.inline)
    }
    private func part(_ name:LocalizedStringKey,_ all:[Backdrop]) -> some View {
        VStack(alignment:.leading,spacing:12) {
            Text(name).font(.headline).padding(.horizontal,4).accessibilityAddTraits(.isHeader)
            LazyVGrid(columns:[GridItem(.adaptive(minimum:100,maximum:170),spacing:12)],spacing:16) { ForEach(all,id:\.self) { card($0) } }
        }
    }
    private func card(_ one:Backdrop) -> some View {
        let on = one == Paint.shared.backdrop, shape = RoundedRectangle(cornerRadius:20,style:.continuous)
        return Button { withAnimation(reduced ? nil : .snap) { Paint.shared.choose(one) }; Haptics.play(.select); Sounds.shared.play(.pick) } label: {
            VStack(spacing:7) {
                Group {
                    if let land = one.land { ZStack { Color(day:land.ground[1],night:land.ground[0]); LandView(land:land,card:true) } }
                    else if let wash = one.wash { WashView(wash:wash) }
                    else { Color(day:0xFCFCFD,night:0x0A0A0B) }
                }
                .aspectRatio(0.72,contentMode:.fit).clipShape(shape)
                .overlay(shape.strokeBorder(on ? Color.ink : .line,lineWidth:on ? 2.5 : 1))
                .overlay(alignment:.bottomTrailing) {
                    if on {
                        Image(systemName:"checkmark").font(.caption.weight(.bold)).foregroundStyle(Color.paper).frame(width:26,height:26).background(Color.ink,in:.circle).padding(8)
                            .transition(.scale.combined(with:.opacity))
                    }
                }
                Text(verbatim:one.name).font(.footnote.weight(on ? .semibold : .regular)).lineLimit(1).minimumScaleFactor(0.8)
            }
        }
        .buttonStyle(Press(scale:0.96)).accessibilityAddTraits(on ? .isSelected : [])
    }
}
