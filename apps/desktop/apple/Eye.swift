// «En tu Mac»: Apple's model is only reachable from Swift. This is `Companion.think` with `eye == .local`, behind three C calls.
import CoreGraphics
import Foundation
import FoundationModels
import ImageIO

@available(macOS 27.0, *)
@Generable struct ScreenTip {
    @Guide(description:"Fragmento literal del error actual, o vacío si no hay un bloqueo claro") var evidencia:String
    @Guide(description:"Qué falló, en el idioma que piden las instrucciones y en menos de 80 caracteres, o vacío") var problema:String
    @Guide(description:"Una acción concreta y segura para resolverlo, en menos de 120 caracteres, o vacío") var paso:String
}

private final class Box:@unchecked Sendable { var reply:String? }

@_cdecl("bruh_eye_ready")
public func bruhEyeReady() -> Bool {
    guard #available(macOS 27.0, *) else { return false }
    return SystemLanguageModel.default.isAvailable
}

/// Waits for the answer, so never on the main thread. It gives the three fields as JSON, or nothing.
@_cdecl("bruh_eye_look")
public func bruhEyeLook(_ instructions:UnsafePointer<CChar>, _ brief:UnsafePointer<CChar>, _ jpeg:UnsafePointer<UInt8>, _ length:Int) -> UnsafeMutablePointer<CChar>? {
    guard #available(macOS 27.0, *), SystemLanguageModel.default.isAvailable else { return nil }
    let system = String(cString:instructions), words = String(cString:brief), data = Data(bytes:jpeg,count:length)
    let done = DispatchSemaphore(value:0), box = Box()
    Task.detached(priority:.utility) {
        defer { done.signal() }
        guard let source = CGImageSourceCreateWithData(data as CFData,nil), let image = CGImageSourceCreateImageAtIndex(source,0,nil) else { return }
        let session = LanguageModelSession(instructions:system)
        let response = try? await session.respond(generating:ScreenTip.self,options:GenerationOptions(temperature:0.2)) { words; Attachment(image) }
        guard let tip = response?.content,
              let json = try? JSONSerialization.data(withJSONObject:["evidencia":tip.evidencia,"problema":tip.problema,"paso":tip.paso]) else { return }
        box.reply = String(decoding:json,as:UTF8.self)
    }
    done.wait()
    return box.reply.flatMap { strdup($0) }
}

@_cdecl("bruh_eye_done")
public func bruhEyeDone(_ reply:UnsafeMutablePointer<CChar>?) { free(reply) }
