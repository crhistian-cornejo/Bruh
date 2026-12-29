import SwiftUI

/// What is asked about before it is done to a conversation.
enum TalkDeed { case rename, erase, archive }

extension Talk {
    /// One at work, or that waits for an answer, is stopped before it is put away.
    var closable:Bool { status != .working && status != .needs }
}
extension Store {
    func pin(_ talk:String) { withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .snap) { if pins.remove(talk) == nil { pins.insert(talk) } } }
    func close(_ talk:Talk) { Task { await ask(.close(talk:talk.id,done:!talk.done)) } }
}

/// The questions of a conversation: its new name, whether it goes, and whether it goes with work that is nowhere else.
struct TalkDeeds:ViewModifier {
    let talk:Talk?
    @Binding var deed:TalkDeed?
    /// It is gone.
    var gone:() -> Void = {}
    @Environment(Store.self) private var store
    @State private var name = ""
    @State private var risky = false
    /// The same question about one that is put away: its messages come back, and what its copy had does not.
    @State private var leaving = false
    func body(content:Content) -> some View {
        content
            .onChange(of:deed) { _,now in
                if now == .rename { name = talk?.title ?? "" }
                // Nothing to ask unless something would be lost.
                if now == .archive { deed = nil; put(force:false) }
            }
            .confirmationDialog("Tiene cambios que no están en el proyecto",isPresented:$leaving,titleVisibility:.visible) {
                Button("Archivar sin los cambios",role:.destructive) { put(force:true) }
                Button("Cancelar",role:.cancel) {}
            } message: { Text("Si la archivas, ese trabajo se pierde.") }
            .alert("Cambiar nombre",isPresented:Binding { deed == .rename } set: { if !$0 { deed = nil } }) {
                TextField("Nombre",text:$name)
                Button("Guardar") { save() }
                Button("Cancelar",role:.cancel) {}
            }
            .confirmationDialog("¿Borrar esta conversación?",isPresented:Binding { deed == .erase } set: { if !$0 { deed = nil } },titleVisibility:.visible) {
                Button("Borrar conversación",role:.destructive) { erase(force:false) }
                Button("Cancelar",role:.cancel) {}
            } message: { Text("Se borra también en tu ordenador. No se puede deshacer.") }
            .confirmationDialog("Tiene cambios que no están en el proyecto",isPresented:$risky,titleVisibility:.visible) {
                Button("Borrar también los cambios",role:.destructive) { erase(force:true) }
                Button("Cancelar",role:.cancel) {}
            } message: { Text("Si la borras, ese trabajo se pierde.") }
    }
    private func save() {
        let words = name.trimmingCharacters(in:.whitespacesAndNewlines)
        guard let talk, !words.isEmpty, words != talk.title else { return }
        Task { await store.ask(.rename(talk:talk.id,title:words)) }
    }
    private func put(force:Bool) {
        guard let talk else { return }
        Task {
            switch await store.archive(talk.id,force:force) {
            case .gone: gone()
            case .kept: leaving = true
            case .refused: break
            }
        }
    }
    private func erase(force:Bool) {
        guard let talk else { return }
        Task {
            switch await store.erase(talk.id,force:force) {
            case .gone: gone()
            case .kept: risky = true
            case .refused: break
            }
        }
    }
}

/// What can be done with a conversation from its row: sliding it to a side, or holding it for everything.
struct TalkActions:ViewModifier {
    let talk:Talk
    @Environment(Store.self) private var store
    @State private var deed:TalkDeed?
    private var pinned:Bool { store.pins.contains(talk.id) }
    func body(content:Content) -> some View {
        content
            .contextMenu {
                Button(pinned ? "Quitar de fijados" : "Fijar en este teléfono",systemImage:pinned ? "pin.slash" : "pin") { store.pin(talk.id) }
                if store.orders {
                    Button("Cambiar nombre",systemImage:"pencil") { deed = .rename }
                    if talk.closable { Button(talk.done ? "Volver a activas" : "Marcar como hecha",systemImage:talk.done ? "arrow.uturn.backward" : "checkmark") { store.close(talk) } }
                }
                if talk.status == .working { Button("Parar",systemImage:"stop.fill") { stop() } }
                if store.stores && talk.closable { Button("Archivar",systemImage:"archivebox") { deed = .archive } }
                if store.orders && talk.closable { Divider(); Button("Borrar conversación",systemImage:"trash",role:.destructive) { deed = .erase } }
            }
            .modifier(SwipeRow(id:talk.id,leading:[SwipeAct(name:pinned ? "Quitar de fijados" : "Fijar en este teléfono",symbol:pinned ? "pin.slash" : "pin") { store.pin(talk.id) }],trailing:trailing))
            .modifier(TalkDeeds(talk:talk,deed:$deed))
    }
    private var trailing:[SwipeAct] {
        if talk.status == .working { return [SwipeAct(name:"Parar",symbol:"stop.fill") { stop() }] }
        guard store.orders, talk.closable else { return [] }
        return [SwipeAct(name:talk.done ? "Volver a activas" : "Marcar como hecha",symbol:talk.done ? "arrow.uturn.backward" : "checkmark") { store.close(talk) },
                SwipeAct(name:"Borrar conversación",symbol:"trash",strong:true) { deed = .erase }]
    }
    private func stop() { Task { await store.ask(.stop(talk:talk.id)) } }
}

/// The same for a project. Its folder is never touched, and the questions say so.
struct ProjectActions:ViewModifier {
    let project:Project
    let count:Int
    /// A row slides to show what can be done; a chip in a row that already slides does not.
    var swipes = true
    let new:() -> Void
    @Environment(Store.self) private var store
    @State private var letting = false
    @State private var erasing = false
    @State private var risky = 0
    func body(content:Content) -> some View {
        content
            .contextMenu {
                Button("Nueva en esta carpeta",systemImage:"plus",action:new)
                if store.orders {
                    Divider()
                    Button("Desvincular proyecto",systemImage:"folder.badge.minus") { letting = true }
                    Button("Borrar proyecto",systemImage:"trash",role:.destructive) { erasing = true }
                }
            }
            .modifier(Slides(on:swipes,id:"proyecto/"+project.name,acts:store.orders ? [
                SwipeAct(name:"Desvincular proyecto",symbol:"folder.badge.minus") { letting = true },
                SwipeAct(name:"Borrar proyecto",symbol:"trash",strong:true) { erasing = true }] : []))
            .confirmationDialog("¿Desvincular «\(project.name)»?",isPresented:$letting,titleVisibility:.visible) {
                Button("Desvincular proyecto") { go(erase:false,force:false) }
                Button("Cancelar",role:.cancel) {}
            } message: { Text("Sale de la lista de Bruh. Sus conversaciones y su carpeta se quedan.") }
            .confirmationDialog("¿Borrar «\(project.name)» de Bruh?",isPresented:$erasing,titleVisibility:.visible) {
                Button("Borrar proyecto",role:.destructive) { go(erase:true,force:false) }
                Button("Cancelar",role:.cancel) {}
            } message: { Text("Se borran sus \(count) conversaciones y no se puede deshacer. La carpeta de tu ordenador no se toca.") }
            .confirmationDialog("Tiene cambios que no están en el proyecto",isPresented:Binding { risky > 0 } set: { if !$0 { risky = 0 } },titleVisibility:.visible) {
                Button("Borrar también los cambios",role:.destructive) { go(erase:true,force:true) }
                Button("Cancelar",role:.cancel) {}
            } message: { Text("Quedan \(risky) conversaciones con trabajo sin llevar al proyecto. Si las borras, se pierde.") }
    }
    private struct Slides:ViewModifier {
        let on:Bool, id:String, acts:[SwipeAct]
        func body(content:Content) -> some View {
            if on { content.modifier(SwipeRow(id:id,trailing:acts)) } else { content }
        }
    }
    private func go(erase:Bool,force:Bool) {
        Task { if case .kept(let left) = await store.unlink(project,erase:erase,force:force) { risky = left } }
    }
}
