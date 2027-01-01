import Foundation

// The phone's own Swift, with its Rust, talking to `link/examples/mac.rs`: pairs, looks, writes, answers and is refused.
// `check.sh` starts that computer and runs this; no simulator is needed.
var failed = false
@MainActor func check(_ what:String,_ good:Bool,_ detail:String = "") { print(good ? "✓ \(what)" : "✗ \(what) \(detail)"); if !good { failed = true } }

/// The first news that is what one waits for, or nil after some seconds.
func wait<T:Sendable>(_ stream:AsyncStream<Wire.News>,_ pick:@escaping @Sendable (Wire.News) -> T?) async -> T? {
    await withTaskGroup(of:T?.self) { group in
        group.addTask { for await news in stream { if let found = pick(news) { return found } }; return nil }
        group.addTask { try? await Task.sleep(for:.seconds(12)); return nil }
        defer { group.cancelAll() }
        return await group.next() ?? nil
    }
}
@MainActor func refusal(_ pairing:Pairing,_ ask:Ask) async -> Wire.Fault? {
    do { try await Wire.ask(pairing,ask); return nil } catch { return error as? Wire.Fault }
}

answers()
welcome()

let started = AutomationRun(id:"1",routine:"daily",talk:"agente:ana",at:1,working:true,failed:false)
let ready = AutomationRun(id:"1",routine:"daily",talk:"agente:ana",at:2,working:false,failed:false)
let broken = AutomationRun(id:"2",routine:"daily",talk:"agente:ana",at:3,working:false,failed:true)
var history = RunHistory()
check("No anuncia ejecuciones antiguas al emparejar",history.changes([broken]).isEmpty)
check("Anuncia el inicio una vez",history.changes([started]) == [started] && history.changes([started]).isEmpty)
history = try JSONDecoder().decode(RunHistory.self,from:JSONEncoder().encode(history))
check("Al despertar reconoce el resultado y evita repetirlo",history.changes([ready,broken]) == [ready] && history.changes([ready]).isEmpty)
var missed = RunHistory()
_ = missed.changes([])
check("Si el teléfono dormía distingue un fallo del éxito",missed.changes([broken,ready]) == [broken,ready])
let emptyRoom = try JSONDecoder().decode(Room.self,from:Data("{}".utf8))
check("Un ordenador anterior no tiene widgets de GitHub ni ejecuciones",emptyRoom.github == nil && emptyRoom.runs.isEmpty)
let pull = WidgetLink.github("acme/shop",.pulls,number:42)
check("El widget abre la PR elegida",pull?.absoluteString == "https://github.com/acme/shop/pull/42" && pull.flatMap(WidgetLink.page) == pull)
check("No acepta rutas externas ni enlaces manipulados",WidgetLink.github("a/..",.issues) == nil && WidgetLink.page(URL(string:"https://example.org/acme/shop/issues/2")!) == nil)

let code = try String(contentsOfFile:CommandLine.arguments[1],encoding:.utf8)
do { _ = try await Wire.pair(code:"bruh:nada",name:"x"); check("un código falso no vale",false) } catch { check("un código falso no vale",true) }
let pairing = try await Wire.pair(code:code,name:"iPhone de prueba")
check("empareja y sabe con quién",pairing.computer.name == "Mac de prueba",pairing.computer.name)
do { _ = try await Wire.pair(code:code,name:"Otro"); check("el código no vale dos veces",false) } catch { check("el código no vale dos veces",true) }

let room = await wait(Wire.watch(pairing)) { if case .room(let room) = $0 { room } else { nil } }
check("Recibe la PR y el issue del ordenador",room?.github?.pulls.first?.asked == true && room?.github?.issues.first?.number == 51)
check("La ejecución abre el chat del agente",room?.runs.first?.talk == "agente:ana" && room?.runs.first?.routine == "ventas")
check("ve las tareas",room?.talks.count == 9 && room?.approvals.count == 4)
check("trae los colores del ordenador",room?.theme?.light.ground == 0xF1E6D3 && room?.theme?.dark.accent != nil)
check("y cuáles están hechas",room?.talks.filter(\.done).map(\.id) == ["boletin","factura"])
check("y el gasto de cada agente",room?.agents.first?.spent?.bars.count == 16 && room?.agents.first?.spent?.tasks == 23 && room?.agents.first?.sound == "cristal" && room?.agents.last?.spent?.total == 49_700)
let older = try JSONDecoder().decode(Room.self,from:Data(#"{"talks":[{"id":"a"}],"agents":[]}"#.utf8))
check("y de un ordenador de antes no echa nada en falta",older.theme == nil && older.talks.first?.done == false && older.talks.first?.auto == false && older.talks.first?.failed == false && older.automations.isEmpty)
let before = try JSONDecoder().decode(Page.self,from:Data(#"{"id":"a","items":[{"id":"1","mine":true,"text":"hola"}],"todos":[]}"#.utf8))
check("ni en una conversación",before.draft.isEmpty && (before.quick ?? []).isEmpty && (before.items.first?.quick ?? []).isEmpty)
check("Los aportes indican las líneas cambiadas",room?.agents.last?.changes == Changes(files:3,added:46,removed:12))
check("ve los agentes",room?.agents.map(\.name) == ["Ana","Rui"] && room?.agents.first?.colors.count == 7 && room?.agents.first?.status == .needs)
check("sabe que el ordenador guarda citas y reacciones",(room?.level ?? 0) >= 1)
check("ve lo que está sin leer y el plan",room?.talks.first { $0.id == "informe" }?.unread == true && room?.usage.first?.plan == "Max")
check("ve la cuota y los proyectos",room?.usage.count == 7 && room?.projects.count == 2)
let spans = room?.usage.map(\.length) ?? []
let short:Double = 18_000, long:Double = 604_800
let lasting:[Double?] = [short,long,short,short,long,short,long]
check("sabe cuánto dura cada ventana",spans == lasting,"\(spans)")
check("y ve los límites de los modelos de otros en Antigravity",room?.usage.filter { $0.name == "Antigravity" && $0.span.hasSuffix("· Otros") }.count == 2)
check("y a qué ritmo va",room?.usage.allSatisfy { ($0.even() ?? -1) >= 0 && ($0.even() ?? 2) <= 1 } == true)

let shop = await wait(Wire.watch(pairing,talk:"tienda")) { if case .page(let page) = $0 { page } else { nil } }
check("ve las citas y las reacciones",shop?.items.first { $0.id == "t3" }?.reply?.to == "t2" && shop?.items.first { $0.id == "t3" }?.reactions == [Reaction(by:"Claude",emoji:"👍")])
let ana = await wait(Wire.watch(pairing,talk:"agente:ana")) { if case .page(let page) = $0 { page } else { nil } }
check("abre la conversación de un agente",ana?.items.last?.agent == "Ana" && ana?.items.last?.reply?.text.isEmpty == false)

try await Wire.ask(pairing,.react(talk:"tienda",item:"t4",emoji:"❤️"))
let felt = await wait(Wire.watch(pairing,talk:"tienda")) { if case .page(let page) = $0 { page.items.first { $0.id == "t4" }?.reactions } else { nil } }
check("reacciona",felt == [Reaction(by:"",emoji:"❤️")],"\(felt ?? [])")

let answered = Wire.watch(pairing,talk:"agente:ana")
try await Wire.ask(pairing,.send(talk:"agente:ana",text:"Publícala",reply:"a2"))
let quoted = await wait(answered) { if case .page(let page) = $0, let mine = page.items.first(where:{ $0.mine && $0.text == "Publícala" }), page.items.last?.mine == false { mine.reply } else { nil } }
check("responde citando y el agente contesta",quoted?.to == "a2",quoted?.to ?? "nada")

check("sabe de archivadas y de preguntas aparte",(room?.level ?? 0) >= 8)
check("y qué abrió una automatización y qué acabó mal",room?.talks.filter(\.auto).isEmpty == false && room?.talks.filter(\.failed).map(\.id) == ["copia"])
check("ve las automatizaciones",room?.automations.map(\.id) == ["ventas","correo","precios"] && room?.automations.first?.next != nil && room?.automations.first?.agent == "Ana" && room?.automations[1].failed == true && room?.automations.last?.on == false && room?.automations.last?.cloud == true)
check("y qué dice el sí de cada permiso",room?.approvals.contains { $0.yes == "Publicar" } == true,"\(room?.approvals.map(\.yes) ?? [])")

// A question while it works goes apart, and the task does not stop for it.
let asides = Wire.watch(pairing,talk:"web")
try await Wire.ask(pairing,.send(talk:"web",text:"¿Cómo va?"))
let aside = await wait(asides) { if case .page(let page) = $0, let one = page.quick?.first(where:{ !$0.pending }), !page.items.contains(where:{ $0.text == "¿Cómo va?" }) { one } else { nil } }
check("una pregunta mientras trabaja se contesta aparte",aside?.question == "¿Cómo va?" && aside?.answer.isEmpty == false && aside?.client == "claude","\(String(describing:aside))")
try await Wire.ask(pairing,.promote(talk:"web",id:aside?.id ?? ""))
let passed = await wait(Wire.watch(pairing,talk:"web")) { if case .page(let page) = $0, (page.quick ?? []).isEmpty { page.items.last } else { nil } }
check("y se puede pasar a la tarea",passed?.text == "¿Cómo va?" && passed?.waiting == true && passed?.quick.first?.answer.isEmpty == false)
check("pero no dos veces",await refusal(pairing,.promote(talk:"web",id:aside?.id ?? ""))?.kind == .refused)

let page = Wire.watch(pairing,talk:"web")
try await Wire.ask(pairing,.send(talk:"web",text:"Sigue con el pie"))
let reply = await wait(page) { if case .page(let page) = $0, page.items.contains(where:{ $0.mine && $0.text == "Sigue con el pie" }), let last = page.items.last, !last.mine { last.text } else { nil } }
check("escribe y recibe la respuesta entera",reply?.hasSuffix("cuando esté.") == true,reply ?? "nada")

try await Wire.ask(pairing,.answer(approval:"pruebas",yes:true,choices:[]))
let left = try await Wire.room(pairing)
check("aprueba lo que no es delicado",left?.approvals.contains { $0.id == "pruebas" } == false)
try await Wire.ask(pairing,.answer(approval:"subir",yes:true,choices:[]))
check("y lo delicado también",try await Wire.room(pairing)?.approvals.contains { $0.id == "subir" } == false)
let twice = await refusal(pairing,.answer(approval:"subir",yes:true,choices:[]))
check("pero solo una vez",twice?.kind == .refused,twice?.error ?? "la aceptó dos veces")
check("una pregunta sin responder no vale",await refusal(pairing,.answer(approval:"fotos",yes:true,choices:[[]])) != nil)
check("ni un proyecto que no existe",await refusal(pairing,.new(project:"/",text:"hola")) != nil)
let new = try await Wire.ask(pairing,.new(project:"1",text:"Haz el de diciembre"))
check("abre una tarea nueva",new?.isEmpty == false)

check("el ordenador sabe de skills, archivos y agentes",(room?.level ?? 0) >= 2)
let setup:Setup = try await Wire.get(pairing,.setup)
check("ve los modelos, las apps y los sonidos",setup.families.map(\.id) == ["claude","codex"] && setup.families.first?.models.first?.levels.count == 4 && setup.connectors.prefix(2) == ["Linear","Notion"] && setup.sounds.count == 4)
check("sabe con qué logo va cada app",setup.key("ElevenLabs MCP") == "elevenlabs" && setup.key("Linear") == "linear" && setup.icons?["obsidian"].flatMap { Data(base64Encoded:$0) }?.starts(with:[0x89,0x50]) == true)
check("y de qué cliente y de qué app es cada cosa",room?.agents.map(\.client) == ["claude","codex"] && room?.approvals.first { $0.who == "@Ana" }?.app == "github")
struct Skills:Decodable { let skills:[Skill] }
let skills:Skills = try await Wire.get(pairing,.skills)
check("ve las skills",skills.skills.contains { $0.name == "revisar" && !$0.detail.isEmpty })
struct Files:Decodable { let files:[String] }
let files:Files = try await Wire.get(pairing,.files(talk:"web",project:"",query:"redondeo"))
check("busca archivos",files.files == ["src/pago/redondeo.ts","src/pago/redondeo.test.ts"],"\(files.files)")
let set = try await Wire.ask(pairing,.new(project:"1",text:"Con otro modelo",engine:Engine(client:"codex",model:"sol",effort:"high")))
check("elige modelo para una tarea nueva",try await Wire.room(pairing)?.talks.first { $0.id == set }?.model == "GPT-6.2 Sol")

var editing:Sheet = try await Wire.get(pairing,.sheet(id:"agente:ana"))
check("ve quién contesta en cada conversación",(room?.level ?? 0) >= 3 && room?.auto == "claude" && room?.talks.first { $0.id == "tienda" }?.engine == Engine(client:"claude",model:"opus",effort:"high") && room?.agents.map { $0.engine?.client } == ["claude","codex"])
check("y para qué es cada modelo",setup.families.first?.models.first?.about == "Trabajo complejo" && setup.model(Engine(client:"claude",model:"claude-sonnet-5-6"))?.id == "sonnet")
check("con el esfuerzo que toca al cambiar",setup.families.first?.models.first?.keep("max") == "max" && setup.families.first?.models.first?.keep("ultra") == "high" && setup.families.last?.models.first?.keep("max") == "high")
try await Wire.ask(pairing,.engine(talk:"tienda",Engine(client:"codex",model:"sol",effort:"medium")))
try await Wire.ask(pairing,.engine(talk:"web",Engine()))
let changed = try await Wire.room(pairing)
check("cambia el modelo de una conversación abierta",changed?.talks.first { $0.id == "tienda" }?.engine == Engine(client:"codex",model:"sol",effort:"medium"))
check("y lo deja otra vez en automático",changed?.talks.first { $0.id == "web" }?.engine?.automatic == true)
check("ve cómo está hecho un agente",editing.name == "Ana" && editing.effort == "high" && editing.folder == "0" && !editing.canEdit && editing.apps == ["Linear"] && editing.colors.count == 7)
editing.role = "Revisa los pagos"; editing.model = "sonnet"; editing.apps = nil
struct Saved:Decodable { let agent:String }
let saved:Saved = try await Wire.get(pairing,.save(editing))
check("lo cambia",saved.agent == "agente:ana")
let after = try await Wire.room(pairing)?.agents.first { $0.id == "agente:ana" }
check("y la lista lo dice",after?.role == "Revisa los pagos" && after?.model == "Sonnet 5.6","\(after?.role ?? "") \(after?.model ?? "")")
let again:Sheet = try await Wire.get(pairing,.sheet(id:"agente:ana"))
check("sin perder lo demás",again.soul == editing.soul && again.apps == nil && again.sound == "arpa")
var other = Sheet(); other.name = "Ana"
check("no admite dos con el mismo nombre",await refusal(pairing,.save(other))?.kind == .refused)
other.name = "Lia"
let made:Saved = try await Wire.get(pairing,.save(other))
check("crea un agente",try await Wire.room(pairing)?.agents.map(\.name) == ["Ana","Rui","Lia"])
try await Wire.ask(pairing,.remove(id:made.agent))
check("y lo elimina",try await Wire.room(pairing)?.agents.map(\.name) == ["Ana","Rui"])

check("el ordenador entrega los cambios",(room?.level ?? 0) >= 4)
let touched:ChangedFiles = try await Wire.get(pairing,.changes(talk:"tienda",item:"t2"))
check("ve qué archivos cambiaron",touched.files.map(\.path) == ["src/checkout.ts","src/pago/redondeo.ts","src/total.ts"] && touched.files.reduce(0) { $0+$1.added } == 84 && touched.files[1].kind == "A")
let lines:Diff = try await Wire.get(pairing,.diff(talk:"tienda",item:"t2",path:"src/checkout.ts",whole:false))
check("y sus líneas, con la parte que cambió",lines.rows.first?.kind == 3 && lines.rows.contains { $0.kind == 2 && $0.mark.count == 2 } && !lines.longer)
let whole:Diff = try await Wire.get(pairing,.diff(talk:"tienda",item:"t2",path:"src/checkout.ts",whole:true))
check("o el archivo entero",whole.rows.count > lines.rows.count && !whole.rows.contains { $0.kind == 3 })
check("de una conversación sin cambios no hay nada",await refusal(pairing,.changes(talk:"ideas",item:"")) != nil)
let seen = shop?.items.first { $0.id == "t2" }?.sights ?? []
check("dice qué vio, con su medida y el paso en que lo vio",seen.count == 5 && seen[1] == Sight(id:"1",wide:390,high:844,step:1),"\(seen)")
let told = ana?.items.first { $0.id == "a2" }
check("dice por tandas lo que hizo, con lo que dijo en medio",told?.parts.map(\.words.isEmpty) == [false,true,false,true] && told?.close == told?.text,"\(told?.parts.map(\.id) ?? [])")
let last = told?.parts.last
check("y de cada paso, qué trajo y dónde miró",last?.live == false && last?.strides.first?.sites.count == 4 && last?.strides.first?.meta.first?.text == "4 resultados" && last?.strides.flatMap(\.sights) == ["0","1"] && last?.errors == "1 error")
do {
    struct Logo:Decodable, Sendable { let data:String }
    let logo:Logo = try await Wire.get(pairing,.site(talk:"agente:ana",site:"w3.org")), none:Logo = try await Wire.get(pairing,.site(talk:"agente:ana",site:"webaim.org"))
    check("y entrega el logo de cada web, si lo tiene",Data(base64Encoded:logo.data)?.count ?? 0 > 100 && none.data.isEmpty)
} catch { check("y entrega el logo de cada web, si lo tiene",false,"\(error)") }
do {
    struct Told:Decodable, Sendable { let data:String }
    let told:Told = try await Wire.get(pairing,.sight(talk:"tienda",item:"t2",id:"1",side:1080))
    check("y entrega cada captura por su nombre",Data(base64Encoded:told.data)?.prefix(3) == Data("GIF".utf8))
} catch { check("y entrega cada captura por su nombre",false,"\(error)") }
check("el mensaje dice qué imágenes lleva",shop?.items.first { $0.id == "t2" }?.pictures == ["redondeo.gif"])
struct Pictured:Decodable { let data:String }
let pictured:Pictured = try await Wire.get(pairing,.picture(talk:"tienda",item:"t2",index:0))
check("y llega el GIF",Data(base64Encoded:pictured.data)?.starts(with:Array("GIF89a".utf8)) == true)
// The highlighter of the computer, inside the phone: the same words, in the same colours.
let painted = Wire.ink("const a = \"x\" // ñ",language:"ts")
check("colorea como el ordenador",painted.map { [$0[0],$0[1]] } == [[0,5],[10,13],[14,19]] && painted[0][2] == 0xff2d55 && painted[0][3] == 0xff375f && painted[2][2] == -1,"\(painted)")
let block = Wire.ink(rows:[DiffRow(kind:0,old:1,new:1,text:"/*",mark:[]),DiffRow(kind:1,old:0,new:2,text:"let y",mark:[])],path:"a.swift")
check("y un diff, por bloques enteros",block.count == 2 && block[1] == [[0,5,-1,-1]],"\(block)")

let drawn = Wire.diagram("flowchart LR\nA[Pedido] -->|pagado| B{¿Hay stock?}\nB -.-> C[(Almacén)]")
check("dibuja un diagrama con todo en su sitio",drawn?.nodes.map(\.shape) == [.box,.diamond,.store] && drawn?.edges.count == 2 && drawn?.edges[0].label == ["pagado"] && drawn?.edges[1].dashed == true && (drawn?.width ?? 0) > 100,"\(String(describing:drawn))")
check("lo que no entiende queda como código",Wire.diagram("gantt\n nada") == nil)

// Put away and brought back.
struct Kept:Decodable { let kept:Int }
struct Back:Decodable { let talk:String }
let none:Archive = try await Wire.get(pairing,.archived)
check("una que trabaja no se archiva",await refusal(pairing,.archive(talk:new ?? "",force:false))?.kind == .refused)
let risky:Kept = try await Wire.get(pairing,.archive(talk:"informe",force:false))
check("avisa si se perdería trabajo",risky.kept == 1 && !none.talks.contains { $0.id == "informe" })
let away:Kept = try await Wire.get(pairing,.archive(talk:"informe",force:true))
let stored:Archive = try await Wire.get(pairing,.archived)
check("se archiva y sale de la lista",away.kept == 0 && stored.talks.first?.id == "informe" && stored.talks.count == none.talks.count+1,"\(stored.talks.map(\.id))")
check("ya no está entre las demás",try await Wire.room(pairing)?.talks.contains { $0.id == "informe" } == false)
let back:Back = try await Wire.get(pairing,.restore(id:"informe"))
check("y vuelve entera",try await Wire.room(pairing)?.talks.contains { $0.id == back.talk } == true)

// Writing in a done one brings it back.
try await Wire.ask(pairing,.send(talk:"boletin",text:"Otra más"))
check("escribir en una hecha la trae de vuelta",try await Wire.room(pairing)?.talks.first { $0.id == "boletin" }?.done == false)
let healthy = await wait(Wire.watch(pairing)) { if case .link(let health) = $0 { health } else { nil } }
check("sabe cómo va la línea",healthy?.via == "127.0.0.1:\(ProcessInfo.processInfo.environment["BRUH_PORT"] ?? "38427")" && (healthy?.ms ?? 999) < 200,"\(healthy?.via ?? "nada") \(healthy?.ms ?? -1)")

await Wire.sleep()
check("vuelve después de dormir",try await Wire.room(pairing)?.talks.count == 11)
exit(failed ? 1 : 0)
