import AVFoundation
import Speech

/// Turns what one says into text, in the phone itself when the language allows it.
@Observable final class Dictation {
    private(set) var on = false
    private(set) var words = ""
    private(set) var problem:String?
    @ObservationIgnored let meter = Hearing()
    /// What there was before speaking, to leave it as it was.
    @ObservationIgnored private(set) var before = ""
    @ObservationIgnored private let engine = AVAudioEngine()
    @ObservationIgnored private var request:SFSpeechAudioBufferRecognitionRequest?
    @ObservationIgnored private var task:SFSpeechRecognitionTask?

    func start(after text:String) async {
        problem = nil
        let speech = await withCheckedContinuation { done in SFSpeechRecognizer.requestAuthorization { @Sendable in done.resume(returning:$0 == .authorized) } }
        let voice = speech ? await AVAudioApplication.requestRecordPermission() : false
        guard speech, voice else { problem = String(localized:"Permite el micrófono y el dictado en Ajustes."); return }
        guard let ear = SFSpeechRecognizer(locale:.current) ?? SFSpeechRecognizer(locale:Locale(identifier:"es-ES")), ear.isAvailable else { problem = String(localized:"El dictado no está disponible ahora."); return }
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.addsPunctuation = true
        request.requiresOnDeviceRecognition = ear.supportsOnDeviceRecognition
        do {
            try AVAudioSession.sharedInstance().setCategory(.record,mode:.measurement,options:.duckOthers)
            try AVAudioSession.sharedInstance().setActive(true,options:.notifyOthersOnDeactivation)
            let format = engine.inputNode.outputFormat(forBus:0)
            guard format.sampleRate > 0, format.channelCount > 0 else { throw CocoaError(.featureUnsupported) }
            meter.clear()
            Self.tap(engine.inputNode,format,request,meter)
            engine.prepare()
            try engine.start()
        } catch { stop(); problem = String(localized:"No pude abrir el micrófono."); return }
        self.request = request
        on = true
        self.before = text
        words = ""
        let before = text.isEmpty ? "" : text+" "
        task = ear.recognitionTask(with:request) { @Sendable [weak self] result,error in
            let said = result?.bestTranscription.formattedString, over = result?.isFinal == true || error != nil
            Task { @MainActor in
                guard let self, self.on else { return }
                if let said { self.words = before+said }
                if over { self.stop() }
            }
        }
    }
    /// The sound arrives on a thread of its own.
    private nonisolated static func tap(_ node:AVAudioInputNode,_ format:AVAudioFormat,_ request:SFSpeechAudioBufferRecognitionRequest,_ meter:Hearing) {
        nonisolated(unsafe) let request = request
        node.installTap(onBus:0,bufferSize:1024,format:format) { buffer,_ in
            request.append(buffer)
            if let data = buffer.floatChannelData { meter.add(UnsafeBufferPointer(start:data[0],count:Int(buffer.frameLength)),rate:format.sampleRate) }
        }
    }
    func stop() {
        guard on || engine.isRunning else { return }
        on = false
        engine.stop()
        engine.inputNode.removeTap(onBus:0)
        request?.endAudio(); request = nil
        task?.finish(); task = nil
        try? AVAudioSession.sharedInstance().setActive(false,options:.notifyOthersOnDeactivation)
    }
    #if DEBUG
    /// A made up voice, for the photographs: a simulator has nobody to listen to.
    func pretend() async {
        on = true; words = String(localized:"Resume mis cifras del mes en una gráfica")
        var t = 0.0
        while on {
            let samples = (0..<640).map { i in Float(sin(Double(i)*0.2)*pow(abs(sin(t*3.1)*sin(t*1.3+0.5)),1.6)*0.35) }
            samples.withUnsafeBufferPointer { meter.add($0,rate:16000) }
            t += 0.04; try? await Task.sleep(for:.milliseconds(40))
        }
    }
    #endif
}
