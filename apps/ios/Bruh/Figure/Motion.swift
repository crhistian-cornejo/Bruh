import SwiftUI

// Copied from the Mac app's Sources/Avatar/Motion.swift, so he moves the same on both screens. Here he never sits on an edge and
// always keeps the original outline; the music and the voice stay for when the phone has them.

struct Motion {
    /// How many vectors the shader takes.
    static let size = 46
    var u = [V](repeating:.zero,count:size)
    var target = [V](repeating:.zero,count:size)
    var started = false
    var morph:Float = 0
    var speed:Float = 0
    var clock:Float = 0
    var sphere = false
    var gaze = SIMD2<Float>.zero
    var rhythm = Rhythm()
    var intensity: Float = 0.85
    private var lastBeat = 0
    private var hue:Float = 0
    private var shoulder:Float = 0
    private var shoulderSpeed:Float = 0
    private var spin:Float = 0
    private var groove: Float = 0
    private var crest:Float = 0
    private var rebound:Float = 0
    private var shapeVelocity:Float = 0
    private var tiltImpulse:Float = 0
    private var hit: Float = 0
    private var grooveSide: Float = 1
    private var accentTurn: Float = 0
    private var colorPulse: Float = 0
    private var sway: Float = 0
    private var swaySpeed: Float = 0
    private var nod: Float = 0
    private var nodSpeed: Float = 0
    var answering = false
    var accent:Float = 0
    var still = false
    /// From 0, whole, to 1, turned into glyphs.
    var veil:Float = 0
    var contact: Float = 0
    /// The edge of the window he holds on to, in points of the canvas, the side he leans to and whether his hands are on it. Nil when he is loose.
    struct Hold:Equatable { var edge:Float; var side:Float; var hands = true }
    var hold:Hold? { didSet { if hold == nil { grip = 0; gripSpeed = 0 } } }
    private(set) var grip:Float = 0
    private var gripSpeed:Float = 0
    /// A live conversation: how loud it is now, who speaks and the last levels, the newest first.
    struct Talk { var level:Float = 0; var his = false; var bars = [Float](repeating:0,count:5) }
    var talk:Talk?
    private var blinkStart: Float = 1.9
    private var doubleBlink = false
    private var gazeVelocity = SIMD2<Float>.zero
    private var eyePosition = SIMD2<Float>.zero
    private var lastMood:Mood?
    private(set) var activity:Activity?
    private var activityStart:Float = 0
    private var breathPhase:Float = 0
    /// How far the colours have flowed while he works, from 0 to 1.
    /// Whose head it is: Bruh's unless told.
    var stance = Stance.bruh
    private var flowing:Float = 0
    private var completion:Float = 0
    private(set) var glitch:Float = 0
    private var glitchRest:Float = 0
    private var lastDropAge:Float = 10
    private var usualHit:Float = 0
    /// Tears the picture for an instant, never twice in a row.
    private mutating func flicker(_ force:Float,rest:Float = 1.1) {
        guard !still, glitchRest <= 0 else { return }
        glitch = force
        glitchRest = rest
    }
    mutating func set(mood:Mood, colors:[Color], dots:Bool, ascii:Bool, mono:Bool = false,
                      activity:Activity? = nil, adaptive:Bool = true) {
        let wasWorking = self.activity != nil
        if self.activity != activity {
            activityStart = clock
            completion = activity == nil && mood == .delighted && !still ? 1 : 0
        }
        self.activity = activity
        let pose = activity?.pose
        // At work the face is the one at rest, whatever the task.
        let mood = pose == nil ? mood : .calm
        let colors = adaptive ? (pose?.colors ?? colors) : colors
        for i in 0..<7 { target[i] = colors[i].vector }
        target[9] = mood.eyes
        target[10] = V(dots ? 1:0,ascii ? 1:0,mood == .thinking ? 1:0,0)
        target[41].w = pose == nil ? 0 : 1
        target[10].w = 0
        target[38].x = 0
        target[38].y = mono ? 1 : 0
        // In colour a new mood already shows as a change of palette.
        if started, let lastMood, lastMood != mood, mono, !wasWorking, activity == nil { flicker(0.8) }
        lastMood = mood
        let form = stance.form
        target[39] = form.head
        target[40] = .zero
        // One crest does not turn into another: it is there or it is not.
        target[38].w = form.crest; u[38].w = form.crest
        target[8].z = stance.tilt
        target[2].w = stance.dark ? 0 : 1
        target[11] = Mood.outline
        if !started { started = true; u = target }
    }
    /// The eyes open into waves and the colours move with the voices. Out of a conversation it fades away.
    private mutating func hearing(_ dt:Float) {
        guard talk != nil || u[42].x > 0.001 else { u[42].x = 0; return }
        let now = talk ?? Talk(), quick = 1-exp(-dt*22), slow = 1-exp(-dt*7)
        u[42].x += ((talk == nil ? 0 : 1)-u[42].x)*(still ? 1 : slow)
        // Up at once, down little by little, as a voice does.
        u[42].y += (now.level-u[42].y)*(now.level > u[42].y ? quick : slow)
        u[42].z += ((now.his ? 1 : 0)-u[42].z)*slow
        // The fronts go in while the user speaks and out when he does.
        if !still { u[42].w += dt*(0.25+2.3*u[42].y)*(now.his ? -1 : 1); if abs(u[42].w) > 512 { u[42].w -= 512*(u[42].w > 0 ? 1 : -1) } }
        for i in 0..<5 { let goal = i < now.bars.count ? now.bars[i] : 0; u[43+i/4][i%4] += (goal-u[43+i/4][i%4])*quick }
    }
    mutating func tick(_ dt:Float) {
        let f = still ? 1:1-exp(-dt*9)
        if !still { clock += dt }
        let goal:Float = sphere ? 1:0
        speed += ((goal-morph)*124-speed*18)*dt
        morph += dt*speed
        if still { morph = goal; speed = 0 }
        for i in [0,1,2,3,4,5,6,9,11,38,39,40] { u[i] += (target[i]-u[i])*f }
        hearing(dt)
        if let hold {
            let goal:Float = hold.hands ? 1 : 0
            gripSpeed += ((goal-grip)*95-gripSpeed*15)*dt
            grip = still ? goal : max(0,min(1.06,grip+gripSpeed*dt))
            u[45] = V(hold.edge,min(1,grip),u[45].w == 0 ? hold.side : u[45].z+(hold.side-u[45].z)*f,max(0.01,min(1,(84-hold.edge)/24)))
        } else { u[45] = .zero }
        u[10] += (target[10]-u[10])*f
        // Slow the breath without jumping its phase. A successful turn gets one nod.
        if !still { breathPhase += dt * (2 - 0.85*u[10].z) }
        completion = still ? 0 : max(0,completion-dt/0.72)
        let smile = sin(.pi*completion)
        // The colours arrive slowly: a task is seen in them, never in the outline.
        flowing = still ? 0 : flowing+(target[41].w-flowing)*(1-exp(-dt*2.2))
        u[41] = V(still ? 0 : sin(breathPhase),veil,smile*smile,flowing)
        if clock - blinkStart >= 0.22 {
            doubleBlink = !doubleBlink && Float.random(in: 0...1) < 0.18
            blinkStart = clock + (doubleBlink ? 0.1 : Float.random(in: 2.4...5.1))
        }
        let elapsed = clock - blinkStart
        let openness = elapsed < 0 ? 1 : min(1, abs(elapsed - 0.06) / (elapsed < 0.06 ? 0.06 : 0.155))
        contact = still ? 0 : max(0,contact - dt * 0.86)
        let nuzzle = sin(contact * Float.pi)
        let focus = activity?.gaze(at:clock-activityStart) ?? gaze
        if still {
            eyePosition = focus
            gazeVelocity = .zero
        } else {
            let acceleration = 132 * (focus - eyePosition) - 19 * gazeVelocity
            gazeVelocity += acceleration * dt
            eyePosition += gazeVelocity * dt
        }
        accent = max(0,accent-dt*1.45)
        let beat = answering ? 0.35 + 0.22*sin(clock*12) + 0.15*sin(clock*17):0
        let emphasis:Float = still ? 0:max(beat,sin(accent*Float.pi))
        // A bass onset pushes the head down. The neck springs back before the next beat.
        let sensitivity:Float = rhythm.section == .verse ? 0.72 : rhythm.section == .breakDown ? 0.56 : rhythm.section == .build ? 1.08 : 1
        let energy = still ? 0 : min(1, rhythm.level * 1.65) * intensity * sensitivity
        groove += (energy - groove) * (1 - exp(-dt * 6))
        hit *= exp(-dt * 10)
        if rhythm.beat != lastBeat {
            lastBeat = rhythm.beat
            if rhythm.age < 0.18 && !still {
                let drop = rhythm.dropAge < 0.21 ? rhythm.drop : 0
                let weight = 0.32 + rhythm.bass * 0.5 + rhythm.attack * 0.34 + drop * 0.26
                // A peak stands out from the beats before it, so a steady song never tears.
                if usualHit > 0 && weight > usualHit*1.28 { flicker(0.7,rest:2.6) }
                usualHit = usualHit == 0 ? weight : usualHit + (weight-usualHit)*0.16
                hit = intensity * min(1.08, weight)
                crest = hit
                let downbeat = rhythm.beat % 4 == 1
                let variation = 0.91 + 0.13 * sin(clock * 3.1)
                let mode = rhythm.style % 4
                let punch:Float = mode == 2 ? 0.73 : mode == 1 && !downbeat ? 0.60 : 1
                nodSpeed = (downbeat ? 27 : 21) * hit * variation * punch * sensitivity
                shoulderSpeed += (downbeat ? 15 : 9) * hit * grooveSide
                if downbeat || rhythm.beat % 7 != 0 { grooveSide *= -1 }
                accentTurn = grooveSide * min(1,0.23 + rhythm.treble + drop)
                colorPulse = min(1,hit)
            }
        }
        glitch = still ? 0 : max(0,glitch-dt*2.4)
        glitchRest -= dt
        if intensity > 0 && rhythm.level > 0.003 {
            if rhythm.drop > 0.2 && rhythm.dropAge < 0.25 && rhythm.dropAge < lastDropAge { glitchRest = 0; flicker(1) }
        } else { usualHit = 0 }
        lastDropAge = rhythm.dropAge
        let phase = min(1, rhythm.age / max(0.28, rhythm.period))
        let direction = grooveSide
        let lock = max(0, 1 - max(0, rhythm.age - rhythm.period) * 2.8)
        let lean = groove * (lock * direction * cos(.pi * phase * 0.65) + (1 - lock) * 0.42 * sin(clock * 3.8))
                 + accentTurn * hit * 0.34 + groove * 0.14 * sin(clock * 2.7)
        swaySpeed += ((lean - sway) * 105 - swaySpeed * 15) * dt
        sway += swaySpeed * dt
        nodSpeed += (-nod * 185 - nodSpeed * 10) * dt
        nod += nodSpeed * dt
        if still { nod = 0; nodSpeed = 0; sway = 0; swaySpeed = 0; groove = 0; hit = 0 }
        let high = still ? 0 : rhythm.treble * intensity
        u[12] = V(nod, sway, hit, high)
        let age = min(2,rhythm.dropAge)
        let burst = still ? 0 : max(0,1-age/1.65) * rhythm.drop * intensity
        let style = Float(rhythm.style)
        spin += dt * min(5, 1/max(0.25,rhythm.period)) * Float.pi
        if spin > 2 * .pi { spin -= 2 * .pi }
        let swing = sin(spin + style*0.7)
        let bass = rhythm.bass * intensity
        shoulderSpeed += dt * (80 * (groove * swing * 0.46 - shoulder) - 11 * shoulderSpeed)
        shoulder += dt * shoulderSpeed
        if still { shoulder = 0; shoulderSpeed = 0 }
        hue += dt * groove * (0.06 + 0.14*bass + 0.19*high + 0.33*burst)
        hue -= floor(hue)
        u[30] = V(style,hue,shoulder,still ? 0 : rhythm.peak * intensity)
        u[31] = V(sin(spin),cos(spin),bass,still ? 0:rhythm.vocal)
        // Separate release envelopes for the kick, metallic transients and
        // stereo accents. Spring back between beats instead of scaling on RMS.
        if rhythm.detailed && !still && intensity > 0 && rhythm.level > 0.003 {
            let detail = V(rhythm.sub,rhythm.snare,rhythm.sparkle,rhythm.side) * intensity
            let smooth = 1 - exp(-dt*28)
            u[33] += (detail-u[33])*smooth
            u[37] += (V(rhythm.pan,rhythm.hat,rhythm.vocal,rhythm.bass)*intensity-u[37]) * (1-exp(-dt*14))
            let force = min(1,0.42*detail.x + 0.40*hit + 0.91*burst)
            shapeVelocity += dt*(155*(force-rebound)-15*shapeVelocity)
            rebound += dt*shapeVelocity
            tiltImpulse += (grooveSide*detail.y - tiltImpulse) * (1-exp(-dt*17))
            u[34] = V(max(0,rebound),tiltImpulse,crest*max(0,1-phase),phase)
            u[35] = V(min(1,burst+hit*0.19),rhythm.pulse,rhythm.section == .build ? 1:0,1)
        } else {
            rebound = 0; shapeVelocity = 0; tiltImpulse = 0; crest = 0
            u[33] = .zero; u[34] = .zero; u[35] = .zero; u[37] = .zero
        }
        colorPulse *= exp(-dt * 3.8)
        u[13] = V(burst,age,still ? 0 : colorPulse,still ? 0 : rhythm.attack * intensity)
        if burst > 0 || groove > 0.01 {
            for i in 0..<16 {
                let k = i*4
                let v = V(rhythm.trace(k),rhythm.trace(k+1),rhythm.trace(k+2),rhythm.trace(k+3))
                u[14+i] += (v-u[14+i]) * 0.42
            }
        }
        u[7] = V(clock,morph,emphasis,groove)
        u[38].z = glitch
        let roll = target[8].z + (still ? 0 : sin(clock * 1.8) * 0.037) + sway * 0.38
        let angle = roll + tiltImpulse*0.24 + nuzzle * 0.22 - eyePosition.x * 0.045
        u[8] = V(eyePosition.x, eyePosition.y - nuzzle * 0.3, still ? angle : u[8].z + (angle - u[8].z) * f,
                 still ? 1 : max(0.07, openness * (1 - 0.83 * nuzzle) * (1 - min(0.76, max(0, nod) * 0.52))))
    }
}
