import ActivityKit
import SwiftUI

/// What the island and the lock screen show of the computer: a task that wants attention, or else its song.
nonisolated struct BruhAttributes:ActivityAttributes {
    /// A task, with its words already in the language of the app: the island has no words of its own.
    struct Errand:Codable, Hashable {
        enum Kind:String, Codable { case asking, working, done }
        var kind:Kind
        var heading:String, title:String, place:String
        /// The conversation a touch opens.
        var talk:String
        /// Others that are the same way.
        var more:Int
        /// What is said when Bruh has slept too long to know.
        var old = "", ask = ""
        /// Who did it, by the name of its mark, and the words of the button that goes to it.
        var client:String? = nil, button:String? = nil, failed:Bool? = nil
    }
    /// Those at work, each in a row. What ended stays in its own until the last one does.
    struct Crew:Codable, Hashable {
        enum Stage:String, Codable { case working, asking, done, failed }
        struct Row:Codable, Hashable, Identifiable {
            var id:String, talk:String, title:String, place:String, client:String, stage:Stage
            var share:Double?
        }
        /// The ones there is room for; `stages` are all of them, for the ring.
        var rows:[Row], stages:[Stage]
        var from:Date
        /// The heading, «y 2 más» and what is said without news, in the language of the app.
        var heading:String, more:String, old:String
        var done:Int { stages.filter { $0 == .done || $0 == .failed }.count }
    }
    struct ContentState:Codable, Hashable {
        var title:String, artist:String, playing:Bool
        /// From when to when it sounds: the system moves the wave between both by itself, with Bruh closed.
        var from:Date, to:Date
        /// Without a length there is no way to walk: the wave is lit whole.
        var endless:Bool
        /// Where it stopped, from 0 to 1.
        var share:Double
        var colors:[UInt32]
        /// Goes up while Bruh can tell: the wave takes another shape and he another pose.
        var step:Int
        var errand:Errand? = nil
        var crew:Crew? = nil
    }
    var computer:String
}

/// The shape of the wave of a song. Nobody lets a phone hear what plays, so it is drawn from the beat and not from the sound.
nonisolated enum Wave {
    /// The bar `i`, from 0 to 1, `t` seconds into a song of `tempo` beats a minute.
    static func height(_ i:Int,_ t:Double,tempo:Double) -> Double {
        let x = Double(i), period = 60/tempo
        let beat = exp(-(t/period).truncatingRemainder(dividingBy:1)*3.2)
        let sway = 0.5+0.5*sin(x*1.9+t*2.3)*cos(x*0.7-t*3.1)
        return 0.2+0.8*min(1,sway*(0.45+0.55*beat)+0.18*beat)
    }
}
extension Color {
    nonisolated init(hex:UInt32) { self.init(red:Double(hex>>16 & 255)/255,green:Double(hex>>8 & 255)/255,blue:Double(hex & 255)/255) }
}
