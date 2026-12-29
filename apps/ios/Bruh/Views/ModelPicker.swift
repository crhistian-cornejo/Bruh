import SwiftUI

/// Who answers, in sight in the composer: the client's mark, the model and how hard it thinks. It opens the same choice the
/// computer's picker offers. With no line, or a computer from before, it stays, dimmed, and says why.
struct ModelPill:View {
    /// The conversation it chooses for; empty for a new one, whose choice is `draft`.
    let talk:String
    @Binding var draft:Engine?
    var working = false
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var picking = false

    private var engine:Engine { talk.isEmpty ? draft ?? store.engine(of:"") : store.engine(of:talk) }
    private var model:ModelChoice? { store.setup?.model(engine) }
    /// Why it cannot be chosen now.
    private var locked:String? {
        if store.reach != .here { return String(localized:"Sin conexión con tu ordenador: el modelo se elige cuando vuelva.") }
        if talk.isEmpty ? !store.editable : !store.chooses { return String(localized:"Actualiza Bruh en tu ordenador para elegir el modelo aquí.") }
        return nil
    }
    private var client:String {
        if !engine.automatic { return engine.client }
        if let auto = store.room?.auto, !auto.isEmpty { return auto }
        return store.agent(talk)?.client ?? ""
    }
    private var name:String {
        if !engine.automatic, !engine.model.isEmpty {
            if let model { return model.name }
        } else if store.chooses || talk.isEmpty { return String(localized:"Auto") }
        // A computer from before says it only in words.
        let said = store.talk(talk)?.model ?? ""
        return said.isEmpty ? String(localized:"Auto") : said
    }
    private var effort:String { model?.levels.first { $0.id == engine.effort }?.name ?? "" }

    var body:some View {
        // With little room the effort goes and the name stays whole, as on the computer.
        ViewThatFits(in:.horizontal) {
            pill(short:false)
            pill(short:true)
        }
        .sheet(isPresented:$picking) { ModelPicker(talk:talk,draft:$draft,working:working) }
        #if DEBUG
        .task { if Demo.open("model") { try? await Task.sleep(for:.seconds(2)); picking = true } }
        #endif
    }
    private func pill(short:Bool) -> some View {
        Button {
            if let locked { store.notice = locked; return }
            Haptics.play(.tap); picking = true
        } label: {
            HStack(spacing:5) {
                if Marks.image(client) != nil { ClientMark(client:client,size:15) }
                else { Image(systemName:"cpu").font(.system(size:12,weight:.medium)) }
                Text(name).font(.footnote.weight(.semibold)).contentTransition(.opacity)
                if !effort.isEmpty && !short { Text(effort).font(.footnote).foregroundStyle(Color.ink2).contentTransition(.opacity) }
                Image(systemName:"chevron.down").font(.system(size:9,weight:.bold)).foregroundStyle(Color.ink3)
            }
            .lineLimit(1)
            .foregroundStyle(Color.ink).padding(.horizontal,10).frame(height:34).background(Color.primary.opacity(0.07),in:.capsule)
            .frame(height:44).contentShape(.rect)
        }
        .buttonStyle(Press()).opacity(locked == nil ? 1 : 0.4)
        .animation(reduced ? nil : .snap,value:engine)
        .accessibilityLabel("Modelo").accessibilityValue([name,effort].filter { !$0.isEmpty }.joined(separator:", ")).accessibilityHint(locked ?? "")
        .sensoryFeedback(.selection,trigger:engine)
    }
}

/// The computer's picker on a sheet: the families with their marks, the models of the one in sight and the effort under them.
struct ModelPicker:View {
    let talk:String
    @Binding var draft:Engine?
    var working = false
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var shown = ""
    @State private var tall:CGFloat = 500
    @State private var asked = false
    @Environment(\.dynamicTypeSize) private var type

    private var agent:Agent? { talk.isEmpty ? nil : store.agent(talk) }
    private var chosen:Engine { talk.isEmpty ? draft ?? store.engine(of:"") : store.engine(of:talk) }
    private var families:[Family] { store.setup?.families ?? [] }
    private var family:Family? { families.first { $0.id == shown } ?? families.first }
    private var model:ModelChoice? { store.setup?.model(chosen) }

    var body:some View {
        ScrollView {
            VStack(spacing:14) {
                Text(agent.map { String(localized:"Modelo de \($0.name)") } ?? String(localized:"Modelo")).font(.headline).accessibilityAddTraits(.isHeader)
                if families.isEmpty {
                    Group {
                        if asked { Text("No pude leer los modelos del ordenador.").font(.subheadline).foregroundStyle(Color.ink2) }
                        else { Spinner() }
                    }
                    .frame(maxWidth:.infinity,minHeight:160)
                } else {
                    // An agent always has a client of its own.
                    if agent == nil { automatic }
                    rail
                    models
                    if let model, !model.levels.isEmpty { effort(model) }
                    if working { note(String(localized:"La tarea en curso sigue con su modelo; este contesta lo siguiente.")) }
                    else if agent != nil { note(String(localized:"Contesta así en todos sus encargos.")) }
                }
            }
            .padding(.horizontal,Space.edge).padding(.top,24).padding(.bottom,12)
            .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { tall = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .presentationDetents([.height(tall),.large])
        .presentationDragIndicator(.visible)
        .presentationBackground(Color.paper)
        .task {
            await store.loadSetup()
            asked = true
        }
        .onChange(of:families.map(\.id),initial:true) { if shown.isEmpty { shown = chosen.automatic ? store.room?.auto ?? "" : chosen.client } }
    }

    private func take(_ engine:Engine) {
        Sounds.shared.play(.pick)
        withAnimation(reduced ? nil : .snap) {
            if talk.isEmpty { draft = engine } else { store.choose(engine,for:talk) }
        }
    }
    private func note(_ words:String) -> some View {
        Text(words).font(.footnote).foregroundStyle(Color.ink2).multilineTextAlignment(.center).frame(maxWidth:.infinity).padding(.horizontal,6)
    }
    private var automatic:some View {
        // For a new one, the computer may have a model of its own: «none» has to be said.
        let on = chosen.automatic
        return Button {
            take(Engine(client:talk.isEmpty && !(store.room?.engine.automatic ?? true) ? "auto" : ""))
        } label: {
            row(mark:AnyView(Image(systemName:"sparkles").font(.system(size:15,weight:.medium))),name:String(localized:"Automático"),about:String(localized:"Bruh elige"),on:on)
        }
        .buttonStyle(RowPress()).padding(4).surface(radius:Radius.inner+4)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
    private var rail:some View {
        HStack(spacing:4) {
            ForEach(families) { one in
                let on = one.id == family?.id
                Button { withAnimation(reduced ? nil : .snap) { shown = one.id }; Haptics.play(.select) } label: {
                    VStack(spacing:5) {
                        ClientMark(client:one.id,size:22).frame(height:28)
                        Text(one.name).font(.caption2.weight(on ? .semibold : .regular)).foregroundStyle(on ? Color.ink : .ink2).lineLimit(1).minimumScaleFactor(0.75)
                    }
                    .frame(maxWidth:.infinity,minHeight:58)
                    .background(Color.primary.opacity(on ? 0.08 : 0),in:.rect(cornerRadius:Radius.inner,style:.continuous))
                    .contentShape(.rect)
                }
                .buttonStyle(Press()).accessibilityLabel(one.name).accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(4).surface(radius:Radius.inner+4)
    }
    private var models:some View {
        VStack(spacing:0) {
            ForEach(family?.models ?? []) { one in
                let on = !chosen.automatic && chosen.client == family?.id && model?.id == one.id
                Button {
                    take(Engine(client:family?.id ?? "",model:one.id,effort:one.keep(chosen.effort)))
                } label: {
                    row(mark:AnyView(ClientMark(client:family?.id ?? "",size:17)),name:one.name,about:one.about ?? "",on:on)
                }
                .buttonStyle(RowPress()).accessibilityAddTraits(on ? .isSelected : [])
            }
            if family?.models.isEmpty == true { note(String(localized:"No pude leer sus modelos.")).padding(.vertical,16) }
        }
        .padding(4).surface(radius:Radius.inner+4)
    }
    private func row(mark:AnyView,name:String,about:String,on:Bool) -> some View {
        // With large text what it is for goes under the name: beside it, it was cut to a few letters.
        let stacked = type >= .xxLarge
        let said = Text(about).font(.footnote).foregroundStyle(Color.ink2)
        return HStack(spacing:12) {
            mark.frame(width:24)
            VStack(alignment:.leading,spacing:1) {
                Text(name).font(.body.weight(on ? .semibold : .regular))
                if stacked && !about.isEmpty { said }
            }
            .layoutPriority(1)
            Spacer(minLength:8)
            if !stacked { said.lineLimit(1) }
            // The place of the check is kept, so that what each is for stands in one column.
            Image(systemName:"checkmark").font(.subheadline.weight(.bold)).opacity(on ? 1 : 0).frame(minWidth:20)
        }
        .foregroundStyle(Color.ink).padding(.horizontal,12).padding(.vertical,6).frame(minHeight:48).contentShape(.rect)
    }
    private func effort(_ model:ModelChoice) -> some View {
        let place = model.levels.firstIndex { $0.id == chosen.effort }
        return VStack(spacing:10) {
            HStack {
                Text("Esfuerzo").foregroundStyle(Color.ink2)
                Spacer()
                Text(place.map { model.levels[$0].name } ?? String(localized:"Auto")).fontWeight(.semibold).contentTransition(.opacity)
            }
            .font(.subheadline).accessibilityHidden(true)
            EffortTrack(levels:model.levels,place:place ?? model.levels.firstIndex { $0.id == model.keep("") } ?? 0) { level in
                take(Engine(client:chosen.client,model:chosen.model,effort:level))
            }
        }
        .padding(16).surface(radius:Radius.inner+4)
    }
}

/// The track of the effort, in the colours the computer paints it with: it fills from blue to amber as it climbs.
private struct EffortTrack:View {
    let levels:[Named]
    let place:Int
    let set:(String) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var dragged:Int?
    private static let colors = [0x5A9BFF,0x7B78FB,0xC574EC,0xFF7BA6,0xFFA65C].map { Color(day:UInt32($0),night:UInt32($0)) }
    private let thick:CGFloat = 30

    var body:some View {
        GeometryReader { space in
            let at = dragged ?? place
            let step = levels.count < 2 ? 0 : (space.size.width-thick)/CGFloat(levels.count-1)
            let x = thick/2+step*CGFloat(at)
            ZStack(alignment:.leading) {
                Capsule().fill(Color.primary.opacity(0.08))
                LinearGradient(colors:Self.colors,startPoint:.leading,endPoint:.trailing)
                    .mask(alignment:.leading) { Capsule().frame(width:x+thick/2) }
                ForEach(levels.indices,id:\.self) { i in
                    Circle().fill(i <= at ? Color.white.opacity(0.65) : Color.primary.opacity(0.22)).frame(width:5,height:5).position(x:thick/2+step*CGFloat(i),y:thick/2)
                }
                Circle().fill(.white).shadow(color:.black.opacity(0.25),radius:3,y:1).frame(width:thick-4,height:thick-4).position(x:x,y:thick/2)
            }
            .frame(height:thick).frame(maxHeight:.infinity)
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance:0).onChanged { touch in
                guard step > 0 else { return }
                let near = min(levels.count-1,max(0,Int(((touch.location.x-thick/2)/step).rounded())))
                if near != dragged { Haptics.play(.select); withAnimation(reduced ? nil : .press) { dragged = near } }
            }.onEnded { _ in
                if let dragged, levels.indices.contains(dragged) { set(levels[dragged].id) }
                dragged = nil
            })
        }
        .frame(height:44)
        .accessibilityElement().accessibilityLabel("Esfuerzo").accessibilityValue(levels.indices.contains(place) ? levels[place].name : "")
        .accessibilityAdjustableAction { way in
            let next = place+(way == .increment ? 1 : -1)
            if levels.indices.contains(next) { set(levels[next].id) }
        }
    }
}
