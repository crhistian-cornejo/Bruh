import SwiftUI

/// What `Motion` takes from a song. On the phone nothing fills it in, so he stays as he is without music.
struct Rhythm {
    var style = 0
    var pulse:Float = 0
    var sub:Float = 0
    var snare:Float = 0
    var sparkle:Float = 0
    var side:Float = 0
    var pan:Float = 0
    var hat:Float = 0
    var detailed = true
    var section:SongSection = .quiet
    var vocal:Float = 0
    var peak:Float = 0
    var level: Float = 0
    var bass: Float = 0
    var treble: Float = 0
    var beat = 0
    var interval: Float = 0.48
    var age: Float = 2
    var confidence = 0
    /// Beats per minute, or zero until they are known.
    var tempo:Float = 0
    /// Seconds between beats.
    var period:Float { tempo > 0 ? 60/tempo : interval }
    var timestamp: Double = 0
    var drop: Float = 0
    var dropAge: Float = 10
    var attack: Float = 0
    var waveform = SIMD64<Float>.zero
    var traceIndex = 0
    func trace(_ i:Int) -> Float { waveform[(traceIndex+i) & 63] }
}

enum SongSection { case quiet, intro, verse, build, drop, breakDown, groove, instrumental }
