import AVFoundation
import NaturalLanguage

/// Reads a message aloud, in its own language when it can tell and in that of the app when not, until told to stop.
@Observable final class Voice {
    static let shared = Voice()
    /// The message being read.
    private(set) var reading:String?
    @ObservationIgnored private let mouth = AVSpeechSynthesizer()
    @ObservationIgnored private var saying:ObjectIdentifier?
    @ObservationIgnored private let ears = Ears()

    private init() {
        mouth.delegate = ears
        ears.ended = { [weak self] ended in Task { @MainActor in if self?.saying == ended { self?.over() } } }
    }
    func toggle(_ id:String,_ text:String) {
        if reading == id { stop(); return }
        stop()
        let words = Self.plain(text)
        guard !words.isEmpty else { return }
        // Asked for by hand: it is heard with the silent switch on, and music only steps back.
        try? AVAudioSession.sharedInstance().setCategory(.playback,mode:.spokenAudio,options:.duckOthers)
        let utterance = AVSpeechUtterance(string:words)
        utterance.voice = AVSpeechSynthesisVoice(language:Self.language(words))
        saying = ObjectIdentifier(utterance)
        reading = id
        mouth.speak(utterance)
    }
    func stop() {
        guard reading != nil else { return }
        mouth.stopSpeaking(at:.immediate)
        over()
    }
    private func over() {
        reading = nil; saying = nil
        // Back to the quiet kind, and the music comes back up.
        try? AVAudioSession.sharedInstance().setActive(false,options:.notifyOthersOnDeactivation)
        try? AVAudioSession.sharedInstance().setCategory(.ambient)
    }
    /// What is read: the words, without the marks of Markdown nor what is inside a block of code.
    nonisolated static func plain(_ text:String) -> String {
        var fenced = false
        var lines = [String]()
        for line in text.split(whereSeparator:\.isNewline) {
            if line.trimmingCharacters(in:.whitespaces).hasPrefix("```") { fenced.toggle(); continue }
            if fenced { continue }
            let bare = String(line.drop { "#>-*| ".contains($0) })
            let read = (try? AttributedString(markdown:bare,options:.init(interpretedSyntax:.inlineOnlyPreservingWhitespace))).map { String($0.characters) } ?? bare
            if !read.isEmpty { lines.append(read) }
        }
        return lines.joined(separator:".\n").replacingOccurrences(of:"..\n",with:".\n").replacingOccurrences(of:":.\n",with:":\n")
    }
    nonisolated static func language(_ text:String) -> String {
        let found = NLLanguageRecognizer.dominantLanguage(for:String(text.prefix(600)))
        return switch found { case .english: "en-US"; case .french: "fr-FR"; case .german: "de-DE"; case .italian: "it-IT"; case .portuguese: "pt-BR"; case .simplifiedChinese, .traditionalChinese: "zh-CN"; case .spanish: "es-ES"; default: Bundle.main.preferredLocalizations.first ?? "es-ES" }
    }
}

/// The delegate is called from anywhere: it only passes on which one ended.
private nonisolated final class Ears:NSObject, AVSpeechSynthesizerDelegate, @unchecked Sendable {
    var ended:(@Sendable (ObjectIdentifier) -> Void)?
    func speechSynthesizer(_ synthesizer:AVSpeechSynthesizer,didFinish utterance:AVSpeechUtterance) { ended?(ObjectIdentifier(utterance)) }
}
