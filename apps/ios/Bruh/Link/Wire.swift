import Foundation

/// The door to the link, which is the same Rust as the computer's (`crates/link`).
nonisolated enum Wire {
    nonisolated struct Fault:LocalizedError, Sendable, Equatable {
        enum Kind:String, Codable, Sendable { case away, stranger, refused }
        enum Reason:String, Codable, Sendable { case linkMissing = "link_missing", linkExpired = "link_expired", linkAccess = "link_access" }
        let kind:Kind, error:String, code:Reason?, needed:String?
        init(kind:Kind,error:String,code:Reason? = nil,needed:String? = nil) {
            self.kind = kind; self.error = error; self.code = code; self.needed = needed
        }
        /// The library says its errors in Spanish and the catalog has them; one that is not there goes as it came.
        var errorDescription:String? { Bundle.main.localizedString(forKey:error,value:error,table:nil) }
    }
    /// By which address the computer answers and how long the trip there and back takes.
    nonisolated struct Health:Decodable, Equatable, Sendable { let via:String, ms:Int }
    nonisolated enum News:Sendable { case room(Room), page(Page), link(Health), over(Fault) }

    private struct Order<Body:Encodable>:Encodable {
        let op:String
        var identity:Pairing.Identity?, computer:Pairing.Computer?
        var code:String?, name:String?, id:String?, talk:String?, watch:Int?, notices:Bool?
        var ask:Body?
    }
    private struct Reply<Value:Decodable>:Decodable { let ok:Bool, value:Value?, error:String?, kind:Fault.Kind?, code:Fault.Reason?, needed:String? }
    private struct Nothing:Codable {}
    /// Any answer, when only that there was one matters.
    nonisolated struct Whatever:Decodable, Sendable { let talk:String?; init(from decoder:Decoder) throws { talk = try? decoder.container(keyedBy:Key.self).decode(String.self,forKey:.talk) }; private enum Key:CodingKey { case talk } }

    /// Each call waits for the network on a thread of its own, never on one that others need.
    private static let queue = DispatchQueue(label:"bruh.wire",qos:.userInitiated,attributes:.concurrent)

    private static func call<Body:Encodable,Value:Decodable & Sendable>(_ order:Order<Body>) async throws -> Value? {
        let text = String(decoding:try JSONEncoder().encode(order),as:UTF8.self)
        return try await withCheckedThrowingContinuation { done in
            queue.async {
                let raw = bruh_link(text)
                defer { bruh_link_free(raw) }
                do {
                    let reply = try JSONDecoder().decode(Reply<Value>.self,from:Data(bytes:raw,count:strlen(raw)))
                    if reply.ok { done.resume(returning:reply.value) }
                    else { done.resume(throwing:Fault(kind:reply.kind ?? .refused,error:reply.error ?? String(localized:"Algo falló."),code:reply.code,needed:reply.needed)) }
                } catch { done.resume(throwing:Fault(kind:.refused,error:String(localized:"No entendí la respuesta. ¿Tienes la misma versión en los dos?"))) }
            }
        }
    }

    static func pair(code:String,name:String) async throws -> Pairing {
        guard let made:Pairing = try await call(Order<Nothing>(op:"pair",code:code,name:name)) else { throw Fault(kind:.refused,error:String(localized:"No se pudo emparejar.")) }
        return made
    }
    /// Answers with the conversation it opened, if it opened one.
    @discardableResult static func ask(_ pairing:Pairing,_ ask:Ask) async throws -> String? {
        let value:Whatever? = try await call(Order(op:"ask",identity:pairing.identity,computer:pairing.computer,id:UUID().uuidString,ask:ask))
        return value?.talk
    }
    /// Something asked for when a screen needs it: a setup, the skills, the files, an agent.
    static func get<Value:Decodable & Sendable>(_ pairing:Pairing,_ ask:Ask) async throws -> Value {
        guard let value:Value = try await call(Order(op:"ask",identity:pairing.identity,computer:pairing.computer,id:UUID().uuidString,ask:ask)) else { throw Fault(kind:.refused,error:String(localized:"El ordenador no contestó nada.")) }
        return value
    }
    static func room(_ pairing:Pairing) async throws -> Room? {
        try await call(Order(op:"ask",identity:pairing.identity,computer:pairing.computer,id:UUID().uuidString,ask:Ask.state))
    }
    /// Lets every connection go, and ends whatever was watching.
    static func sleep() async {
        for stream in desk.empty() { stream.finish() }
        let _:Nothing? = try? await call(Order<Nothing>(op:"sleep"))
    }

    /// The colours of code, from the computer's own highlighter, built into the app with the link: start, end (in bytes), the
    /// colour by day and by night, -1 where it is the soft ink. It touches no network, so it can be asked while drawing.
    static func ink(_ text:String,language:String) -> [[Int]] { local(["op":"ink","language":language,"text":text]) ?? [] }
    /// The same for the rows of a change, one list for each, read by whole blocks as the computer reads its two columns. The
    /// language is told by the file's name.
    static func ink(rows:[DiffRow],path:String) -> [[[Int]]] { local(["op":"ink","path":path,"lines":rows.map(\.text),"kinds":rows.map(\.kind)]) ?? [] }
    /// A diagram of Mermaid with everything in its place, or nothing when it cannot be drawn. No network either.
    static func diagram(_ text:String) -> Drawing? { local(["op":"diagram","text":text]) }
    private static func local<Value:Decodable>(_ order:[String:Any]) -> Value? {
        guard let asked = try? JSONSerialization.data(withJSONObject:order) else { return nil }
        let raw = bruh_link(String(decoding:asked,as:UTF8.self))
        defer { bruh_link_free(raw) }
        return (try? JSONDecoder().decode(Reply<Value>.self,from:Data(bytes:raw,count:strlen(raw))))?.value
    }

    // MARK: Watching

    private final class Desk:@unchecked Sendable {
        let lock = NSLock()
        var count = 0
        var open = [Int:AsyncStream<News>.Continuation]()
        init() { bruh_link_hear { text in Wire.hear(Data(bytes:text,count:strlen(text))) } }
        func take(_ stream:AsyncStream<News>.Continuation) -> Int { lock.withLock { count += 1; open[count] = stream; return count } }
        func drop(_ number:Int) -> AsyncStream<News>.Continuation? { lock.withLock { open.removeValue(forKey:number) } }
        func empty() -> [AsyncStream<News>.Continuation] { lock.withLock { defer { open = [:] }; return Array(open.values) } }
        func find(_ number:Int) -> AsyncStream<News>.Continuation? { lock.withLock { open[number] } }
    }
    private static let desk = Desk()
    private struct Told:Decodable { let watch:Int, state:Room?, page:Page?, link:Health?, over:String?, kind:Fault.Kind?, code:Fault.Reason?, needed:String? }

    private static func hear(_ data:Data) {
        guard let told = try? JSONDecoder().decode(Told.self,from:data), let stream = desk.find(told.watch) else { return }
        if let room = told.state { stream.yield(.room(room)) }
        if let page = told.page { stream.yield(.page(page)) }
        if let link = told.link { stream.yield(.link(link)) }
        if let why = told.over { stream.yield(.over(Fault(kind:told.kind ?? .away,error:why,code:told.code,needed:told.needed))); stream.finish() }
    }

    /// The list or, with a conversation, its page: first as it is and then each change. It ends with the reason.
    static func watch(_ pairing:Pairing,talk:String? = nil,notices:Bool? = nil) -> AsyncStream<News> {
        // Only the last ones matter: what the screen did not get to draw is old. Room for the list and for how the line is.
        let (stream,tell) = AsyncStream.makeStream(of:News.self,bufferingPolicy:.bufferingNewest(talk == nil ? 3 : 1))
        let number = desk.take(tell)
        tell.onTermination = { _ in
            _ = desk.drop(number)
            Task { let _:Nothing? = try? await call(Order<Nothing>(op:"close",watch:number)) }
        }
        Task {
            do { let _:Nothing? = try await call(Order<Nothing>(op:"watch",identity:pairing.identity,computer:pairing.computer,talk:talk,watch:number,notices:notices)) }
            catch { tell.yield(.over(error as? Fault ?? Fault(kind:.away,error:error.localizedDescription))); tell.finish() }
        }
        return stream
    }
}
