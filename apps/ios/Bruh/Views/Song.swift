import SwiftUI

extension Tune {
    /// What makes him dance. The computer says the beat when it listens; without it he follows a quiet one of his own.
    func rhythm(_ now:Double) -> Rhythm {
        var r = Rhythm()
        guard playing, !over(now) else { return r }
        let t = time(now), period = tempo > 0 ? 60/Double(tempo) : 60/104, phase = t.truncatingRemainder(dividingBy:period)
        let power:Float = tempo > 0 ? 0.6 : 0.4
        r.tempo = Float(60/period); r.interval = Float(period); r.beat = Int(t/period)+1; r.age = Float(phase); r.confidence = 5
        r.section = .groove; r.level = power; r.bass = power*exp(-Float(phase)*9); r.attack = power*exp(-Float(phase)*20); r.sub = r.bass
        r.treble = power*0.6*exp(-abs(Float(phase-period/2))*26); r.pulse = 0.7; r.peak = r.bass; r.dropAge = 10
        r.style = abs(title.unicodeScalars.reduce(0) { $0 &+ Int($1.value) }) % 4
        return r
    }
}

/// What plays on the computer: he dances on one side and the wave goes on the other.
struct SongStrip:View {
    let tune:Tune
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        HStack(spacing:12) {
            Face(mood:.warm,size:36,tune:tune)
            VStack(alignment:.leading,spacing:1) {
                Text(tune.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                if !tune.artist.isEmpty { Text(tune.artist).font(.caption).foregroundStyle(Color.ink2).lineLimit(1) }
            }
            Spacer(minLength:8)
            TimelineView(.animation(minimumInterval:1/30,paused:reduced || !tune.playing)) { time in
                let now = time.date.timeIntervalSince1970, share = tune.duration > 0 ? min(1,tune.time(now)/tune.duration) : 1
                Canvas { context,box in
                    let count = 14, cell = box.width/CGFloat(count), wide = cell*0.6
                    for i in 0..<count {
                        let h = max(3,box.height*(tune.playing ? Wave.height(i,tune.time(now),tempo:tune.tempo > 0 ? Double(tune.tempo) : 104) : 0.14))
                        let bar = Path(roundedRect:CGRect(x:CGFloat(i)*cell,y:(box.height-h)/2,width:wide,height:h),cornerRadius:wide/2)
                        context.fill(bar,with:.color(.ink.opacity(Double(i) < share*Double(count) ? 1 : 0.26)))
                    }
                }
            }
            .frame(width:74,height:24).accessibilityHidden(true)
        }
        .padding(.leading,12).padding(.trailing,18).padding(.vertical,9).surface(radius:28)
        .accessibilityElement(children:.ignore).accessibilityLabel("Suena en tu ordenador: \(tune.title), \(tune.artist)")
    }
}
