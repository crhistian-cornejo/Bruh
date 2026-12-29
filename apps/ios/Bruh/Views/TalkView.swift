import SwiftUI

/// Which conversation a screen is about: one that exists, or one about to start in a folder.
enum Route:Hashable { case talk(String), new(project:String) }

/// A conversation: pieces that float over what is read, and the field below.
struct TalkView:View {
    let route:Route
    /// Nil where there is nothing to go back to: the wide screen.
    var back:(() -> Void)?
    @Environment(Store.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var id:String?
    @State private var folder = ""
    @State private var place = ScrollPosition(edge:.bottom)
    /// While the user reads something above, nothing moves it from there.
    @State private var last = true
    @State private var near = true
    @State private var shown = 30
    @State private var surge = Surge()
    /// What has been sent and the computer has not yet put in the conversation.
    @State private var pending:Sent?
    @State private var field:CGRect?
    @State private var quote:Cite?
    /// The message one was taken to, lit for a moment.
    @State private var lit:String?
    @State private var writing = false
    @State private var hush = 0
    @State private var voice:Hearing?
    @State private var asking:TalkDeed?
    @State private var cheering = false
    @State private var panel = false
    /// The sheet of what was done, and the one asked for from the details, which opens when those have gone.
    @State private var work:WorkAt?
    @State private var after:WorkAt?
    @State private var tall:CGFloat = 0
    @State private var engine:Engine?
    @State private var editing:Editing?
    @State private var touch:Touch?
    /// Where the card of the composer and the header end, on the screen: the landscape stands on one and hangs from the other.
    @State private var fieldTop:CGFloat = 0
    /// The messages on screen, for the rail of prompts.
    @State private var visible = [String]()
    @State private var headTall:CGFloat = 60
    @State private var full:CGFloat = 0
    @AppStorage(Backdrop.landscapeKey) private var landscape = true
    /// The engraved land is for a plain background: over a scene there would be two pictures at once.
    private var engraved:Bool { landscape && !Paint.shared.drawn }
    @Environment(\.accessibilityReduceTransparency) private var solid
    struct Sent:Equatable { let text:String, reply:Quote?, before:Set<String>, from:CGRect?, at = Date.now }

    init(route:Route,back:(() -> Void)? = nil) {
        self.route = route; self.back = back
        switch route {
        case .talk(let talk): _id = State(initialValue:talk)
        case .new(let project): _folder = State(initialValue:project)
        }
    }
    @State private var steady = Steady()
    private var talk:Talk? { store.talk(id) }
    /// Who this conversation is with, when it is one of the agents.
    private var agent:Agent? { store.agents.first { $0.id == id } }
    private var page:Page? { id.flatMap { store.pages[$0] } }
    private var draftKey:String { if case .talk(let talk) = route { talk } else { "nueva" } }
    private var working:Bool { talk?.status == .working }
    /// While there is something left to do the list waits over the field, in sight wherever one reads.
    private var pinned:Bool { talk?.status == .working || talk?.status == .needs }

    private var mood:Mood {
        switch store.reach {
        case .away, .stranger: .deflated
        case .finding: .curious
        case .here: cheering ? .delighted : talk?.status == .needs ? .listening : voice != nil ? .listening : writing ? .curious : .calm
        }
    }
    /// While he works or listens he does not dance.
    private var song:Tune? { activity == nil && voice == nil && store.reach == .here ? store.room?.tune : nil }
    private var activity:Activity? {
        guard store.reach == .here, !cheering else { return nil }
        if talk?.status == .needs { return .approval }
        guard working else { return nil }
        return page?.writing.isEmpty == false ? .writing : .thinking
    }

    var body:some View {
        ScrollViewReader { reader in
            screen(reader)
        }
    }
    /// To the message a quote came from.
    private func go(_ to:String,_ reader:ScrollViewProxy,anchor:UnitPoint = .center) {
        guard let items = self.page?.items, let at = items.firstIndex(where:{ $0.id == to }) else { return }
        shown = max(shown,items.count-at)
        last = false
        Task {
            try? await Task.sleep(for:.milliseconds(30))
            withAnimation(reduced ? nil : .calm) { reader.scrollTo(to,anchor:anchor); lit = to }
            try? await Task.sleep(for:.seconds(1.4))
            if lit == to { withAnimation(.calm) { lit = nil } }
        }
    }

    /// What is last is seen. The height of `bounds` comes without the bars already: taking them away again, the end never came.
    private nonisolated static func ended(_ seen:ScrollGeometry) -> Bool { seen.visibleRect.maxY-seen.contentInsets.bottom >= seen.contentSize.height-40 }

    private func screen(_ reader:ScrollViewProxy) -> some View {
        ScrollView {
            // Not lazy: a lazy stack guesses the heights and, following the end of a tall answer, it showed an empty screen. A long
            // conversation shows its latest messages, and the maps wait until they are looked at.
            VStack(alignment:.leading,spacing:22) { messages(reader) }
                .scrollTargetLayout()
                .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { steady.measured($0,working:working && !reduced) }
                // Its own height always: offered only the room that is kept, its texts would be cut to fit.
                .fixedSize(horizontal:false,vertical:true).frame(minHeight:steady.least,alignment:.top)
                .environment(steady).onChange(of:working) { _,now in if !now { steady.over(still:reduced) } }
                .padding(.horizontal,Space.edge).padding(.top,10).padding(.bottom,18).frame(maxWidth:720).frame(maxWidth:.infinity)
        }
        .onScrollTargetVisibilityChange(idType:String.self,threshold:0.2) { visible = $0 }
        .environment(\.talkID,draftKey).environment(\.say,Say(talk:draftKey) { await send($0,nil,touched:true) })
        .environment(\.showWork,store.tells ? ShowWork(talk:id ?? "") { item in work = WorkAt(talk:id ?? "",item:item) } : nil)
        .defaultScrollAnchor(.bottom,for:.initialOffset).defaultScrollAnchor(.bottom,for:.sizeChanges).defaultScrollAnchor(.top,for:.alignment)
        .scrollPosition($place)
        // The keyboard, a card that comes or a longer answer: what is last goes on being seen.
        .onScrollGeometryChange(for:[CGFloat].self) { [$0.contentSize.height,$0.visibleRect.height-$0.contentInsets.top-$0.contentInsets.bottom] } action: { _,_ in if last { place.scrollTo(edge:.bottom) } }
        .onScrollGeometryChange(for:Bool.self) { Self.ended($0) } action: { _,now in near = now }
        .onScrollPhaseChange { old,new,now in
            guard old == .interacting || old == .decelerating, new == .idle else { return }
            last = Self.ended(now.geometry)
        }
        .scrollDismissesKeyboard(.interactively).scrollEdgeEffectStyle(.soft,for:.all)
        .background {
            ZStack {
                Ground(reading:true)
                if engraved && !solid && fieldTop > 0 {
                    // Fainter once there is something to read over it.
                    LandscapeView(foot:fieldTop-4,moonTop:headTall+12,touch:touch).opacity(page?.items.isEmpty == false || pending != nil ? 0.62 : 1)
                        .animation(.calm,value:page?.items.isEmpty == false || pending != nil)
                }
                WaveField(surge:surge)
            }
            .ignoresSafeArea()
        }
        .simultaneousGesture(SpatialTapGesture(coordinateSpace:.global).onEnded { touch = Touch(at:$0.location,when:.now); if writing { hush += 1 } })
        // An inset and not a bar: a bar blurs all that goes under it, and here only the clock needs it.
        .safeAreaInset(edge:.top,spacing:0) { header.onGeometryChange(for:CGFloat.self) { $0.frame(in:.global).maxY } action: { headTall = $0 } }
        // Over what is read and not in the bar: it moves nothing when it comes, and a bar takes no touches out of its own bounds.
        .overlay(alignment:.bottom) {
            ZStack {
                if !last && !near {
                    Orbit(symbol:"arrow.down",name:"Ir al final",size:40) { last = true; withAnimation(reduced ? nil : .calm) { place.scrollTo(edge:.bottom) } }
                        .transition(.scale.combined(with:.opacity)).padding(.bottom,8)
                }
            }
            .animation(reduced ? nil : .snap,value:!last && !near)
        }
        .safeAreaBar(edge:.bottom) { bottom }
        .overlay(alignment:.trailing) { rail(reader) }
        .onGeometryChange(for:CGFloat.self) { $0.size.height } action: { tall = $0 }
        .toolbar(.hidden,for:.navigationBar)
        .onChange(of:panel) { _,open in Sounds.shared.play(open ? .open : .close) }
        .onDisappear { Voice.shared.stop(); AudioDeck.shared.stopAll() }
        // Opening it counts as using it.
        .task(id:id) { if let id, agent == nil { try? await Task.sleep(for:.seconds(0.8)); if !Task.isCancelled { await store.looked(id) } } }
        // An answer that could not end.
        .onChange(of:page?.items.last { $0.failed }?.id) { old,new in if old != nil || working, new != nil { Sounds.shared.play(.fail) } }
        .sheet(isPresented:$panel,onDismiss:{ if let next = after { after = nil; work = next } }) {
            Panel(talk:talk,page:page,agent:agent,ask:{ panel = false; asking = $0 },work:store.tells ? { after = WorkAt(talk:id ?? "",item:""); panel = false } : nil) { panel = false; editing = Editing(id:id ?? "") }
        }
        .sheet(item:$work) { WorkSheet(at:$0,draft:draftKey) }
        .modifier(TalkDeeds(talk:talk,deed:$asking) { back?() })
        .sheet(item:$editing) { AgentEditor(id:$0.id) { back?() } }
        .task(id:id) { if let id { await store.follow(id) } }
        #if DEBUG
        .task { if Demo.open("agent") { try? await Task.sleep(for:.seconds(1.5)); if let agent { editing = Editing(id:agent.id) } } }
        .task { if Demo.open("panel") { try? await Task.sleep(for:.seconds(1.5)); panel = true } }
        .task { if ["work","steps-tab","files-tab","changes-tab"].contains(where:Demo.open) { try? await Task.sleep(for:.seconds(2)); work = WorkAt(talk:id ?? "",item:"") } }
        .task { if Demo.open("picture") { try? await Task.sleep(for:.seconds(3)); reader.scrollTo("t2",anchor:.center) } }
        #endif
        .task(id:talk?.unread) { if let talk, talk.unread { try? await Task.sleep(for:.seconds(1.5)); if !Task.isCancelled { await store.ask(.seen(talk:talk.id)) } } }
        // An agent has nothing left to review: when it ends it simply rests.
        .onChange(of:talk?.status) { old,new in if old == .working && (new == .ready || new == .idle && agent != nil) { answered() } }
        .task(id:landed) {
            guard let sent = pending, landed else { return }
            // The flight ends before the real one takes its place.
            try? await Task.sleep(for:.seconds(max(0,0.6+sent.at.timeIntervalSinceNow)))
            if !Task.isCancelled { pending = nil }
        }
    }
    /// Only with something to go between.
    @ViewBuilder private func rail(_ reader:ScrollViewProxy) -> some View {
        let items = page?.items ?? [], prompts = items.indices.filter { items[$0].mine && !Form.touched(items,$0) }.map { items[$0] }
        if prompts.count > 1 {
            // At the end it is the last one; above, the last asked before what is at the top.
            let top = visible.compactMap { id in items.firstIndex { $0.id == id } }.min() ?? items.count
            let current = near ? prompts.count-1 : max(items.prefix(top+1).count(where:\.mine)-1,0)
            PromptRail(prompts:prompts,current:current) { go($0,reader,anchor:UnitPoint(x:0.5,y:0.25)) }
        }
    }
    /// It is in the conversation, or it was a question that is answered apart.
    private var landed:Bool { page.map { $0.items.contains(where:landing) || ($0.quick ?? []).contains(where:landing) } ?? false }
    private func landing(_ quick:Quick) -> Bool { pending.map { quick.question == $0.text.trimmingCharacters(in:.whitespacesAndNewlines) && !$0.before.contains(quick.id) } ?? false }
    private func landing(_ item:Item) -> Bool { pending.map { item.mine && item.text == $0.text && !$0.before.contains(item.id) } ?? false }

    /// He celebrates, and the other colour falls from the top.
    private func answered() {
        surge = Surge(count:surge.count+1,rising:false)
        Haptics.play(.arrive)
        cheering = true
        Task { try? await Task.sleep(for:.seconds(2.6)); cheering = false }
    }

    // MARK: Messages

    @ViewBuilder private func messages(_ reader:ScrollViewProxy) -> some View {
        if let page {
            // While the sent words fly, their copy in the conversation waits, so that they are never seen twice.
            let all = page.items
            let items = all.indices.suffix(shown).filter { !landing(all[$0]) && !all[$0].waiting }.map { all[$0] }
            // What was only touched in a card is already told by the card.
            let told = Set(all.indices.suffix(shown).filter { Form.touched(all,$0) }.map { all[$0].id })
            if page.items.count > shown { Button("Ver los anteriores") { shown += 30 }.buttonStyle(Pill()).frame(maxWidth:.infinity) }
            if page.items.isEmpty, pending == nil, let agent { hello(agent) }
            ForEach(Array(items.enumerated()),id:\.element.id) { index,item in
                if index == 0 || item.at-items[index-1].at > 3600 { stamp(item.at) }
                if let next = Handoff.after(items,index) { Handoff(client:next.client,model:next.model) }
                if !told.contains(item.id) {
                    Message(item:item,talk:page.id,go:{ go($0,reader) }) { quote = $0 }
                        .environment(\.itemID,item.id).environment(\.followed,items[(index+1)...].first(where:\.mine)?.text)
                        .background { if lit == item.id { RoundedRectangle(cornerRadius:Radius.bubble,style:.continuous).fill(Color.soft).padding(-10) } }
                        .swell(surge,place:surge.rising ? items.count-1-index : index,reduced:reduced)
                        .id(item.id)
                }
            }
            if let pending, !working { sending(pending) }
            // They give way at once: fading out, they were printed over the finished answer.
            // Under what its turn already said, as close as one paragraph to the next.
            let turn = items.last { $0.id.hasPrefix("vivo-") && !$0.parts.isEmpty }
            if !page.writing.isEmpty { Prose(text:page.writing,writing:true).padding(.top,turn == nil ? 0 : -10).transition(.identity) }
            // What it does now is told by the line of its steps, where they are.
            if working && turn?.parts.last?.live != true { doing.transition(.identity) }
            // What was asked meanwhile and answered apart. It goes with the answer when that is done.
            ForEach((page.quick ?? []).filter { !landing($0) }) { QuickCard(quick:$0,talk:page.id) }
            // What was said meanwhile has not been read: it waits under the work, and goes up to its place when it is.
            ForEach(page.items.filter { $0.waiting && !landing($0) }) { held($0) }
            if let pending, working { sending(pending) }
            // Over, the list stays with what was said, folded.
            if !pinned && !page.todos.isEmpty { Steps(todos:page.todos,tall:tall).padding(.top,-6) }
        } else if let pending {
            Mine(text:pending.text,reply:pending.reply).launched(from:pending.from)
        } else if id == nil {
            // It steps aside once there are words: with the keyboard and a list open it would lie over the picture.
            Text("¿Qué hacemos?").font(.title2.weight(.semibold))
                .multilineTextAlignment(.center).frame(maxWidth:.infinity).padding(.top,max(20,tall*0.18))
                .opacity(store.drafts[draftKey,default:""].isEmpty ? 1 : 0).animation(.easeOut(duration:0.18),value:store.drafts[draftKey,default:""].isEmpty)
        } else {
            VStack(spacing:14) {
                if store.reach == .here { Spinner(size:22) } else { Text("La conversación llegará cuando vuelva el ordenador.").font(.subheadline).foregroundStyle(Color.ink2).multilineTextAlignment(.center) }
            }
            .frame(maxWidth:.infinity).padding(.top,60)
        }
    }
    private func sending(_ sent:Sent) -> some View { Mine(text:sent.text,reply:sent.reply).launched(from:sent.from).transition(.identity) }
    private func held(_ item:Item) -> some View {
        VStack(alignment:.trailing,spacing:5) {
            Mine(text:item.text).opacity(0.62)
            Label("En espera",systemImage:"clock").font(.caption).foregroundStyle(Color.ink2)
            // Somebody already said it was heard.
            if let ack = item.quick.last {
                HStack(alignment:.firstTextBaseline,spacing:5) {
                    if ack.client.isEmpty { Image(systemName:"bolt").imageScale(.small) } else { ClientMark(client:ack.client,size:12) }
                    if ack.answer.isEmpty { Text("Anotando…").modifier(Shimmer()) } else { Text(ack.answer).multilineTextAlignment(.trailing) }
                }
                .font(.caption).foregroundStyle(Color.ink2).padding(.leading,48)
            }
        }
        .frame(maxWidth:.infinity,alignment:.trailing).accessibilityElement(children:.combine).id(item.id)
    }
    private func hello(_ agent:Agent) -> some View {
        VStack(spacing:8) {
            Text("Escríbele a \(agent.name)").font(.title2.weight(.semibold))
            if !agent.role.isEmpty { Text(agent.role).font(.subheadline).foregroundStyle(Color.ink2) }
        }
        .multilineTextAlignment(.center).frame(maxWidth:.infinity).padding(.top,max(20,tall*0.22))
    }
    private func stamp(_ at:Double) -> some View {
        let date = Date(timeIntervalSince1970:at), calendar = Calendar.current
        let day = calendar.isDateInToday(date) ? String(localized:"Hoy") : calendar.isDateInYesterday(date) ? String(localized:"Ayer") : date.formatted(.dateTime.day().month(.wide))
        return Text("\(day) \(date.formatted(.dateTime.hour().minute()))").font(.footnote.weight(.medium)).foregroundStyle(Color.ink3).frame(maxWidth:.infinity).padding(.bottom,-6)
    }
    private var doing:some View {
        HStack(spacing:10) {
            // The face of an agent already says it works.
            if let agent, !reduced { AgentHead(colors:agent.colors,size:24,working:true) } else { Matrix() }
            Text(talk?.line.isEmpty == false ? talk!.line : String(localized:"Trabajando")).font(.subheadline).foregroundStyle(Color.ink).contentTransition(.opacity).modifier(Shimmer())
        }
        .animation(.calm,value:talk?.line).accessibilityElement(children:.combine)
        // It looks the same; touching it shows what the terminal says.
        .contentShape(.rect).onTapGesture { if store.tells, let id { Haptics.play(.tap); work = WorkAt(talk:id,item:"") } }
        .accessibilityAddTraits(store.tells ? .isButton : [])
    }

    // MARK: Pieces that float

    /// Under the title: who answers an agent, or the project a conversation works in.
    private var under:(String,String)? {
        if let agent { return ("cpu",agent.model) }
        let name = talk?.project ?? (id == nil ? store.room?.projects.first { $0.id == folder }?.name : nil) ?? ""
        return name.isEmpty ? nil : ("folder",name)
    }
    /// One row of glass over the conversation, which is seen passing behind and between: nothing else covers it.
    private var header:some View {
        VStack(spacing:8) {
            GlassEffectContainer(spacing:6) {
                HStack(spacing:10) {
                    if let back { Orbit(symbol:"chevron.left",name:"Atrás",size:Self.row,glass:Self.glass,action:back) } else { Color.clear.frame(width:Self.row,height:1) }
                    title.frame(maxWidth:.infinity)
                    Orbit(symbol:"dock.rectangle",name:"Detalles de la tarea",size:Self.row,glass:Self.glass) { panel = true }.opacity(id == nil ? 0 : 1).disabled(id == nil)
                }
            }
            .padding(.horizontal,16)
            if store.reach == .stranger || store.explaining != nil { LineCard().padding(.horizontal,16) }
        }
        .dynamicTypeSize(...DynamicTypeSize.accessibility1).padding(.top,2).padding(.bottom,6).frame(maxWidth:.infinity)
    }
    private static let row:CGFloat = 44, glass = 0.2
    private var title:some View {
        HStack(spacing:8) {
            if let agent {
                // Alive, as Bruh's own: he looks at what he does, listens and dances.
                Button { if store.editable { editing = Editing(id:agent.id) } } label: { figure(agent.colors) }
                    .buttonStyle(Press()).accessibilityLabel("Editar a \(agent.name)")
            } else {
                figure([]).overlay(alignment:.bottomTrailing) { if store.reach != .here { LineBadge().scaleEffect(0.8).offset(x:4,y:3).transition(.scale) } }
            }
            VStack(alignment:.leading,spacing:0) {
                HStack(spacing:5) {
                    if talk?.status == .needs { Image(systemName:"hand.raised.fill").font(.caption2) }
                    Text(talk?.title ?? String(localized:"Nueva tarea")).font(.subheadline.weight(.semibold)).lineLimit(1)
                }
                if let under {
                    // An agent is told apart by the mark of who it answers with.
                    if let client = agent?.client, Marks.image(client) != nil {
                        HStack(spacing:4) { ClientMark(client:client,size:11); Text(under.1) }.font(.caption2).foregroundStyle(Color.ink2).lineLimit(1)
                    } else {
                        Label(under.1,systemImage:under.0).labelStyle(Under()).font(.caption2).foregroundStyle(Color.ink2).lineLimit(1)
                    }
                }
            }
            .accessibilityElement(children:.combine).accessibilityAddTraits(.isHeader)
        }
        .padding(.leading,6).padding(.trailing,16).frame(minHeight:Self.row).floating(.capsule,interactive:false,shadow:0.8,glass:Self.glass)
    }
    private func figure(_ tints:[UInt32]) -> some View {
        Face(mood:mood,activity:activity,size:34,look:writing ? SIMD2(0,0.7) : .zero,tints:tints,meter:voice,tune:song).allowsHitTesting(false)
    }

    private var bottom:some View {
        VStack(spacing:10) {
            if pinned, let todos = page?.todos, !todos.isEmpty {
                Steps(todos:todos,tall:tall,over:true,writing:writing).padding(.horizontal,16).frame(maxWidth:720)
                    .transition(reduced ? .opacity : .opacity.combined(with:.offset(y:14)))
            }
            // What waits for an answer stays in sight after sending, keyboard and all; it makes room only for a half written message.
            if let id, !writing || store.drafts[draftKey,default:""].isEmpty {
                let asks = store.approvals(of:id)
                if !asks.isEmpty { Deck(approvals:asks,limit:tall*0.5).frame(maxWidth:720) }
            }
            Composer(hint:id == nil ? String(localized:"Nueva tarea…") : String(localized:"Escríbele a \(agent?.name ?? "Bruh")…"),draft:draftKey,talk:id ?? "",working:working,
                     stop:id.map { id in { Task { await store.ask(.stop(talk:id)) } } },
                     project:id == nil ? $folder : nil,engine:$engine,quote:$quote,field:{ field = $0 },focus:{ writing = $0 },hush:hush,hears:{ voice = $0 },send:{ await send($0,$1) })
                .onGeometryChange(for:CGFloat.self) { $0.frame(in:.global).minY } action: { fieldTop = $0 }
                // The same edge as the cards over it and the round buttons at the top.
                .padding(.horizontal,16).frame(maxWidth:720)
        }
        // The landscape goes on behind the field; only what scrolls has to fade.
        .padding(.top,8).padding(.bottom,8).frame(maxWidth:.infinity).background { Veil(edge:.bottom,strength:engraved || Paint.shared.drawn ? 0.55 : 1) }
        .animation(.calm,value:writing)
        .animation(reduced ? nil : .snap,value:pinned && page?.todos.isEmpty == false)
    }

    /// `touched` is what a card sends: it folds into its answer, and nothing flies.
    private func send(_ words:String,_ cite:Cite?,touched:Bool = false) async -> Bool {
        let synced = store.synced
        // A computer from before gets the quote inside the words, as Markdown.
        let text = synced ? words : cite.map { "> \($0.text)\n\n\(words)" } ?? words
        let sent = Sent(text:text,reply:synced ? cite.map { Quote(to:$0.id,author:$0.author,text:$0.text) } : nil,before:Set((page?.items.map(\.id) ?? [])+(page?.quick ?? []).map(\.id)),from:field)
        last = true
        if !touched || working { pending = sent }
        surge = Surge(count:surge.count+1,rising:true)
        Haptics.play(.send)
        Sounds.shared.play(working ? .queue : .send)
        let taken:Bool
        if let id { taken = await store.ask(.send(talk:id,text:text,reply:synced ? cite?.id ?? "" : "")) }
        else if let made = await store.start(text,in:folder,engine:engine ?? Engine()) { id = made; taken = true }
        else { taken = false }
        if !taken { pending = nil }
        return taken
    }
}

/// A sign and a word, close together.
private struct Under:LabelStyle {
    func makeBody(configuration:Configuration) -> some View {
        HStack(spacing:4) { configuration.icon.imageScale(.small); configuration.title }
    }
}

/// What is behind a conversation: where it works, with what and how much it has touched.
private struct Panel:View {
    let talk:Talk?, page:Page?
    var agent:Agent?
    var ask:(TalkDeed) -> Void = { _ in }
    var work:(() -> Void)?
    var edit:() -> Void = {}
    @Environment(Store.self) private var store
    @Environment(\.dismiss) private var dismiss
    var body:some View {
        ScrollView {
            VStack(alignment:.leading,spacing:18) {
                Text(talk?.title ?? String(localized:"Tarea")).font(.title3.weight(.semibold)).padding(.top,26)
                if talk != nil, let work { act("Actividad","terminal",run:work) }
                if let agent { AgentCard(agent:agent).card() }
                VStack(spacing:0) {
                    row("circle.lefthalf.filled","Estado",agent != nil && talk?.status == .idle ? String(localized:"Libre") : talk?.status.title ?? "")
                    // The card of an agent already says what it is for and who it answers with.
                    if agent == nil {
                        row("folder","Proyecto",talk?.project.isEmpty == false ? talk!.project : String(localized:"Sin proyecto"))
                        row("cpu","Modelo",talk?.model ?? "")
                    }
                    row("desktopcomputer","En",store.pairing?.computer.name ?? "")
                }
                if let talk, let changes = talk.changes { ChangesButton(talk:talk.id,item:"") { opens in ChangesLabel(changes:changes,opens:opens).card() } }
                if let talk, talk.status == .working {
                    Button { Task { await store.ask(.stop(talk:talk.id)); dismiss() } } label: { Label("Parar",systemImage:"stop.fill").frame(maxWidth:.infinity) }.buttonStyle(Pill(filled:true))
                }
                if agent != nil && store.editable {
                    Button(action:edit) { Label("Editar agente",systemImage:"slider.horizontal.3").frame(maxWidth:.infinity) }.buttonStyle(Pill())
                }
                if let talk, agent == nil {
                    VStack(spacing:10) {
                        let kept = store.pins.contains(talk.id)
                        act(kept ? "Quitar de fijados" : "Fijar en este teléfono",kept ? "pin.slash" : "pin") { store.pin(talk.id) }
                        if store.orders {
                            if talk.closable { act(talk.done ? "Volver a activas" : "Marcar como hecha",talk.done ? "arrow.uturn.backward" : "checkmark") { store.close(talk) } }
                            act("Cambiar nombre","pencil") { ask(.rename) }
                            if store.stores && talk.closable { act("Archivar","archivebox") { ask(.archive) } }
                            if talk.closable { act("Borrar conversación","trash") { ask(.erase) } }
                        }
                    }
                }
            }
            .padding(.horizontal,Space.edge).padding(.bottom,20)
        }
        .presentationDetents([.medium,.large]).presentationDragIndicator(.visible).presentationBackground { Ground(reading:true) }
    }
    private func act(_ name:LocalizedStringKey,_ symbol:String,run:@escaping () -> Void) -> some View {
        Button(action:run) { Label(name,systemImage:symbol).frame(maxWidth:.infinity) }.buttonStyle(Pill())
    }
    private func row(_ symbol:String,_ name:LocalizedStringKey,_ value:String) -> some View {
        HStack(spacing:12) {
            Image(systemName:symbol).frame(width:24)
            Text(name)
            Spacer(minLength:12)
            Text(value).foregroundStyle(Color.ink2).multilineTextAlignment(.trailing)
        }
        .frame(minHeight:46).accessibilityElement(children:.combine)
    }
}
