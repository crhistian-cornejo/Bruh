import AVFoundation

/// The sounds of the computer (`system/sounds`, copied into the app as they are), played as it plays them: levelled and softened
/// on loading, as `system/src/chime.rs` does. A file that is not there is simply silent.
final class Sounds {
    static let shared = Sounds()
    static let key = "sounds"
    /// What there is to hear.
    nonisolated enum Kind:CaseIterable, Sendable {
        case send, queue, receive, ask, fail, stop
        case open, close, pick, on, off
        case react, erase, copy, link, tap, notice
        /// The recordings of each and how much higher or lower it is played.
        var source:(files:[String],rate:Float) {
            switch self {
            case .send: (["manda-0","manda-1"],1)
            case .queue: (["encola-0","encola-1"],1)
            case .receive: (["receive-0","receive-1"],1)
            case .ask: (["ask-0","ask-1"],1)
            case .fail: (["fail-0","fail-1"],1)
            case .stop: (["golpe-1"],1)
            case .open: (["abre-0","abre-1"],1)
            case .close: (["cierra-0","cierra-1"],1)
            case .pick: (["clic-0","clic-1"],1)
            case .on: (["enciende-0","enciende-1"],1)
            case .off: (["apaga-0","apaga-1"],1)
            case .react: (["reacciona-0","reacciona-1"],1)
            case .erase: (["borra-0","borra-1"],1)
            case .copy: (["copia-0","copia-1"],1)
            case .link: (["enlace-0","enlace-1"],1)
            case .tap: (["tap-2","tap-1"],1)
            case .notice: (["notice-0","notice-1"],1)
            }
        }
        /// In dB under full scale: what the hand does goes a little under the rest, and what waits for an answer a little over.
        var level:Double {
            switch self {
            case .pick, .queue, .tap, .on, .off, .open, .close, .erase, .copy, .react: -35
            case .ask, .fail: -30
            default: -32
            }
        }
        /// Of two at once only the weightier is heard.
        var weight:Int {
            switch self { case .ask, .fail: 3; case .receive, .send, .stop, .erase, .copy, .react, .link: 2; default: 1 }
        }
    }
    /// The timbre of each agent, in the order of the computer: one without a sound of its own takes it by its colour.
    nonisolated static let timbres:[(key:String,file:String)] = [
        ("gota","gota-0"),("kalimba","kalimba-0"),("cristal","cristal-0"),("madera","madera-0"),("arpa","glis-2"),
        ("robot","droide-0"),("pajaro","pajaro-0"),("piano","teclas-2"),("burbuja","burbuja-1"),("cuerda","cuerda-1"),
    ]
    private let box = Box()
    private init() {}
    /// Read before they are needed.
    func warm() { guard enabled else { return }; box.warm() }
    var enabled:Bool { UserDefaults.standard.object(forKey:Self.key) as? Bool ?? true }
    func play(_ kind:Kind) {
        guard enabled else { return }
        let (files,rate) = kind.source
        box.play(files,level:kind.level,rate:rate,weight:kind.weight)
    }
    /// An agent ended: its own timbre, or none if it was silenced.
    func agent(sound:String?,tone:Int) {
        let chosen = sound ?? ""
        guard enabled, chosen != "ninguno" else { return }
        let found = Self.timbres.first { $0.key == chosen } ?? Self.timbres[abs(tone)%Self.timbres.count]
        box.play([found.file],level:-32,rate:1,weight:2)
    }
}

/// Everything that touches the audio, on a queue of its own: never on the main thread.
private nonisolated final class Box:@unchecked Sendable {
    private let queue = DispatchQueue(label:"bruh.sounds",qos:.userInitiated)
    private var ready = [String:AVAudioPlayer?]()
    private var turn = 0
    private var last = (at:Date.distantPast,weight:0)

    func warm() {
        queue.async { [self] in
            for kind in Sounds.Kind.allCases { for file in kind.source.files { _ = player(file,level:kind.level) } }
        }
    }
    func play(_ files:[String],level:Double,rate:Float,weight:Int) {
        queue.async { [self] in
            let now = Date()
            if now.timeIntervalSince(last.at) < 0.07 && last.weight >= weight { return }
            last = (now,weight)
            turn += 1
            // Ambient: it keeps quiet with the silent switch and lets music go on. Dictation and the voice set their own, and leave it.
            let session = AVAudioSession.sharedInstance()
            if session.category == .record || session.category == .playback { return }
            if session.category != .ambient { try? session.setCategory(.ambient) }
            let there = files.compactMap { player($0,level:level) }
            guard !there.isEmpty else { return }
            let one = there[turn%there.count]
            one.rate = rate
            one.currentTime = 0
            one.play()
        }
    }
    private func player(_ name:String,level:Double) -> AVAudioPlayer? {
        let key = name+"\(level)"
        if let known = ready[key] { return known }
        let made = Bundle.main.url(forResource:name,withExtension:"wav",subdirectory:"Sounds")
            .flatMap { try? Data(contentsOf:$0) }.flatMap { Loud.levelled($0,level) }.flatMap { try? AVAudioPlayer(data:$0) }
        made?.enableRate = true
        made?.volume = 0.6
        made?.prepareToPlay()
        ready[key] = made
        return made
    }
}

/// `chime.rs` in Swift: the files are raw, 16 bits, one channel, 44.1 kHz.
private nonisolated enum Loud {
    static let rate = 44_100.0
    static func levelled(_ wav:Data,_ level:Double) -> Data? {
        guard wav.count > 46 else { return nil }
        let body = wav.dropFirst(44)
        var samples = [Double]()
        samples.reserveCapacity(body.count/2)
        var at = body.startIndex
        while at+1 < body.endIndex {
            samples.append(Double(Int16(bitPattern:UInt16(body[at]) | UInt16(body[at+1])<<8))/32768)
            at += 2
        }
        let count = samples.count
        for n in 0..<count {
            samples[n] *= min(1,Double(n)/(0.0015*rate))*min(1,Double(count-1-n)/(0.030*rate))
        }
        // Nothing under 70 Hz, and the edge taken off above 5 kHz.
        let low = exp(-2 * .pi*70/rate), high = 1-exp(-2 * .pi*5000/rate)
        var floor = 0.0, before = 0.0, round = 0.0
        for n in 0..<count {
            floor = low*(floor+samples[n]-before); before = samples[n]
            round += high*(floor-round); samples[n] = round
        }
        let peak = samples.reduce(0) { max($0,abs($1)) }, loud = loudness(samples)
        guard peak > 0, loud > 0 else { return nil }
        let gain = min(pow(10,level/20)/loud,0.2/peak)
        var out = Data(wav.prefix(44))
        for n in 0..<count {
            let fade = min(1,Double(n)/22)*min(1,Double(count-1-n)/220)
            let value = Int16(max(-1,min(1,samples[n]*gain*fade))*32767)
            out.append(UInt8(truncatingIfNeeded:value)); out.append(UInt8(truncatingIfNeeded:value>>8))
        }
        let size = UInt32(count*2)
        for (place,number) in [(4,size+36),(40,size)] { for byte in 0..<4 { out[place+byte] = UInt8(truncatingIfNeeded:number>>(8*byte)) } }
        return out
    }
    /// The loudest tenth of a second, weighed as the ear does (BS.1770).
    private static func loudness(_ samples:[Double]) -> Double {
        var weighed = samples
        filter(&weighed,shelf:true); filter(&weighed,shelf:false)
        let window = Int(0.1*rate), hop = Int(0.01*rate)
        var most = 0.0, start = 0
        repeat {
            let end = min(start+window,weighed.count)
            var sum = 0.0
            for n in start..<end { sum += weighed[n]*weighed[n] }
            most = max(most,(sum/Double(window)).squareRoot())
            start += hop
        } while start+window <= weighed.count
        return most
    }
    private static func filter(_ x:inout [Double],shelf:Bool) {
        let frequency = shelf ? 1681.974450955533 : 38.13547087602444, q = shelf ? 0.7071752369554196 : 0.5003270373238773
        let k = tan(.pi*frequency/rate), a0 = 1+k/q+k*k
        let gain = pow(10,3.999843853973347/20), mid = pow(gain,0.4996667741545416)
        let b = shelf ? [(gain+mid*k/q+k*k)/a0,2*(k*k-gain)/a0,(gain-mid*k/q+k*k)/a0] : [1,-2,1]
        let a1 = 2*(k*k-1)/a0, a2 = (1-k/q+k*k)/a0
        var x1 = 0.0, x2 = 0.0, y1 = 0.0, y2 = 0.0
        for n in x.indices {
            let y = b[0]*x[n]+b[1]*x1+b[2]*x2-a1*y1-a2*y2
            x2 = x1; x1 = x[n]; y2 = y1; y1 = y; x[n] = y
        }
    }
}
