import Foundation

// The reader of answers and the list of conversations, with no computer and no screen.
@MainActor func answers() {
    func kinds(_ pieces:[Piece]) -> String {
        pieces.map { piece in
            switch piece {
            case .words: "texto"
            case .heading(let level,_): "h\(level)"
            case .list(let entries): "lista\(entries.count)"
            case .quote: "cita"
            case .code(let language,_): "código:\(language)"
            case .table(let table): "tabla\(table.align.count)x\(table.rows.count)"
            case .picture(_,let alt): "imagen:\(alt)"
            case .rule: "raya"
            case .chart: "chart"
            case .places: "places"
            case .cards: "cards"
            case .timeline: "timeline"
            case .weather: "weather"
            case .ask: "ask"
            case .diagram: "diagrama"
            case .pending(let name): "hueco:\(name)"
            case .broken(let name,_,_): "roto:\(name)"
            }
        }.joined(separator:" ")
    }
    defer {
        expect("una imagen sola en su línea","Mira:\n![gato](https://upload.wikimedia.org/g.gif \"Gato\")\nFin","texto imagen:gato texto")
        expect("sin https o entre palabras sigue siendo texto","![a](http://x.com/a.gif)\n\nesto ![b](https://x.com/b.gif)","texto texto")
    }
    func expect(_ what:String,_ text:String,_ wanted:String,writing:Bool = false) {
        let got = kinds(Answer.read(text,writing:writing))
        check(what,got == wanted,got)
    }
    let photo = { (address:String,allowed:Set<String>) in URL(string:address).map { photoFree($0,allowed:allowed) } ?? false }
    check("las fotos de sitios conocidos se cargan solas",photo("https://upload.wikimedia.org/a.jpg",[]) && photo("https://is1-ssl.mzstatic.com/x",[]))
    check("las demás esperan un toque",!photo("https://evil.example/a.png?dato=secreto",[]) && !photo("https://notmzstatic.com/x",[]) && !photo("https://i.ytimg.com.evil.example/x",[]) && photo("https://evil.example/a.png",["evil.example"]))
    check("ni sin cifrar ni con usuario en la dirección",!photo("http://upload.wikimedia.org/a.jpg",[]) && !photo("https://upload.wikimedia.org@evil.example/a",[]) && !photo("https://a@i.ytimg.com/x",[]))
    expect("títulos, párrafos y raya","# Uno\n\nDos\nlíneas\n\n---\n## Tres","h1 texto raya h2")
    expect("una almohadilla sin espacio no es título","#etiqueta","texto")
    expect("listas anidadas, numeradas y de tareas","- a\n  - b\n1. c\n\n- [x] d","lista4")
    if case .list(let entries) = Answer.read("- a\n  - b\n    más\n- [ ] c").first {
        check("la lista guarda niveles y casillas",entries.map(\.depth) == [0,1,0] && entries[2].done == false && String(entries[1].text.characters) == "b\nmás")
    } else { check("la lista guarda niveles y casillas",false) }
    expect("tabla con alineación","| a | b |\n|:--|--:|\n| 1 | 2 |\n| 3 \\| 4 |\n\ndespués","tabla2x2 texto")
    expect("una barra suelta no es tabla","a | b\nc","texto")
    expect("código y cita","```swift\nlet a = 1\n```\n> dicho\n> - y esto","código:swift cita")
    expect("una valla más larga guarda otra dentro","````md\n```\nx\n```\n````","código:md")
    expect("código a medias sigue siendo código","```sh\nls","código:sh",writing:true)
    expect("bloque a medias: hueco","Mira:\n```places\n{\"places\":[","texto hueco:places",writing:true)
    expect("bloque sin cerrar en un mensaje: roto","```chart\n{","roto:chart")
    expect("bloque que no es JSON: roto","```cards\n{no}\n```","roto:cards")

    let chart = "```chart\n{\"kind\":\"barras\",\"labels\":[\"a\",\"b\"],\"series\":[{\"name\":\"x\",\"values\":[1,null]}]}\n```"
    expect("chart",chart,"chart")
    expect("chart con las cuentas mal: lo que falta es un hueco","```chart\n{\"kind\":\"bar\",\"labels\":[\"a\"],\"series\":[{\"name\":\"x\",\"values\":[1,2]}]}\n```","chart")
    expect("diagrama","```mermaid\nflowchart TD\nA-->B\n```","diagrama")
    expect("diagrama a medias: hueco","```mermaid\nflowchart","hueco:mermaid",writing:true)
    charts(); figures(); tables(); asks(); where_()

    let places = "{\"title\":\"T\",\"otro\":1,\"places\":[{\"name\":\"A\",\"lat\":-12.1,\"lon\":-77,\"rating\":\"4,5\",\"url\":\"http://x.com\",\"image\":\"https://x.com/a.jpg\"},{\"name\":\"B\",\"lat\":200,\"lon\":0}]}"
    if let found = try? BlockReader.places(places) {
        check("sitios: número, punto y solo https",found.places.map(\.id) == [1,2] && found.places[0].spot != nil && found.places[1].spot == nil && found.places[0].rating == 4.5 && found.places[0].url == nil && found.places[0].image != nil && found.places[0].category == "other")
    } else { check("sitios: número, punto y solo https",false) }
    hours()
    check("sitios sin nombre no vale",(try? BlockReader.places("{\"places\":[{\"lat\":1}]}")) == nil)
    check("lista vacía no vale",(try? BlockReader.timeline("{\"steps\":[]}")) == nil)
    let many = "{\"cards\":["+(1...30).map { "{\"title\":\"\($0)\",\"price\":\($0)}" }.joined(separator:",")+"]}"
    let cards = try? BlockReader.cards(many)
    check("como mucho 24 y el precio puede ser número",cards?.cards.count == 24 && cards?.left == 6 && cards?.cards[0].price == "1")

    let cited = Answer.inline("Sube [p. 12](file:///x/informe.pdf#page=12&find=texto%20exacto) y [mal](javascript:alert(1)) [bien](https://a.com)")
    let links = cited.runs.compactMap(\.link)
    check("los enlaces que no son https ni cita se quedan sin destino",links.map(\.scheme) == ["file","https"],"\(links)")
    let source = links.first.flatMap(Citation.init)
    check("una cita dice de dónde sale",source?.file == "informe.pdf" && source?.page == 12 && source?.find == "texto exacto" && source?.place == "página 12")
    let cell = Citation(URL(string:"file:///x/cifras.xlsx#sheet=Ventas&cell=B7")!)
    check("y una celda",cell?.place == "hoja Ventas, celda B7")

    func talk(_ id:String,_ title:String,_ status:Status,_ at:Double) -> Talk { Talk(id:id,title:title,project:"",model:"",status:status,line:"",at:at,changes:nil) }
    var calendar = Calendar(identifier:.gregorian); calendar.timeZone = TimeZone(identifier:"UTC")!
    let now = Date(timeIntervalSince1970:1_800_000_000), day = 86400.0
    let list = [talk("a","Portada en modo oscuro",.idle,now.timeIntervalSince1970-day),talk("b","Fotos",.needs,0),talk("c","Ideas",.idle,now.timeIntervalSince1970),talk("d","Vieja",.idle,0)]
    let shelves = Shelf.of(list,now:now,calendar:calendar)
    check("la lista se agrupa por lo que pide y por fecha",shelves.map(\.title.key) == ["Te necesitan","Hoy","Ayer","Antes"],"\(shelves.map(\.title.key))")
    check("y se busca sin acentos ni orden",Shelf.of(list,search:"OSCÚRO portada",now:now,calendar:calendar).flatMap(\.talks).map(\.id) == ["a"])
    orders()
    weather()
    touches()
}

/// The four ways of the list, with the parts of the computer.
@MainActor private func orders() {
    var calendar = Calendar(identifier:.gregorian); calendar.timeZone = TimeZone(identifier:"UTC")!
    // Ten in the morning, so that eleven hours ago was yesterday.
    let now = Date(timeIntervalSince1970:1_799_056_800), hour = 3600.0
    func talk(_ id:String,_ hours:Double,_ status:String = "idle",_ project:String = "",_ extra:String = "") -> Talk {
        try! JSONDecoder().decode(Talk.self,from:Data(#"{"id":"\#(id)","status":"\#(status)","project":"\#(project)","at":\#(now.timeIntervalSince1970-hours*hour)\#(extra)}"#.utf8))
    }
    func parts(_ talks:[Talk],_ order:Shelf.Order) -> [String] { Shelf.ordered(talks,by:order,now:now,calendar:calendar).map { ($0.project ?? $0.title.key)+": "+$0.talks.map(\.id).joined(separator:" ") } }
    let days = [talk("viejo",24*30),talk("hoy",1),talk("ayer",11),talk("seis",24*6),talk("siete",24*7),talk("ahora",0)]
    check("por fecha, con los días del calendario",parts(days,.date) == ["Hoy: ahora hoy","Ayer: ayer","Últimos 7 días: seis","Más antiguas: siete viejo"],"\(parts(days,.date))")
    let states = [talk("t",5),talk("l",4,"ready","",#","news":true"#),talk("e",3,"ready","",#","failed":true"#),talk("c",2,"working"),talk("n",1,"needs")]
    check("por estado",parts(states,.status) == ["Esperan tu respuesta: n","En curso: c","Con error: e","Sin leer: l","Terminadas: t"],"\(parts(states,.status))")
    let folders = [talk("a",3,"idle","Web"),talk("b",2),talk("c",1,"idle","Informes"),talk("d",9,"needs","Informes")]
    check("por proyecto, y sin proyecto al final",parts(folders,.project) == ["Informes: d c","Web: a","Sin proyecto: b"],"\(parts(folders,.project))")
    check("recientes, en una sola parte",parts(folders,.recent) == ["Recientes: d c b a"],"\(parts(folders,.recent))")
    let many = (0..<9).map { talk("\($0)",Double($0),$0 == 7 ? "needs" : $0 == 5 ? "working" : "idle","Web") }
    check("una carpeta enseña cuatro y nada que pida algo queda dentro",Shelf.preview(many).map(\.id) == ["0","1","2","3","5","7"],"\(Shelf.preview(many).map(\.id))")
    check("con cinco se ven todas",Shelf.preview(Array(many.prefix(5))).count == 5)
    check("sin nada no hay partes",Shelf.Order.allCases.allSatisfy { parts([],$0).isEmpty })
}
/// The weather, as strict as on the computer.
@MainActor private func weather() {
    func read(_ text:String) -> Weather? { try? BlockReader.weather(text) }
    let whole = read(#"{"location":"Lima","temp":"19","unit":"c","condition":"Nublado","min":16,"max":22,"daily":[{"day":"Lun","min":15,"max":21},{"day":"Mar","min":60,"max":70,"unit":"F"},{"day":"Mié","min":25,"max":17,"condition":"Sol"},{"day":""}]}"#)
    check("el tiempo, con sus días",whole?.location == "Lima" && whole?.temp == 19 && whole?.unit == "°C" && whole?.days.map(\.day) == ["Lun","Mié"] && whole?.scale == 15...21,"\(String(describing:whole))")
    check("un día al revés se queda sin cifras",whole?.days.last?.min == nil && whole?.days.last?.max == nil && whole?.days.last?.condition == "Sol")
    check("sin unidad, sin lugar o imposible no vale",read(#"{"location":"Lima","temp":19,"condition":"Sol"}"#) == nil && read(#"{"temp":19,"unit":"C","condition":"Sol"}"#) == nil && read(#"{"location":"Lima","temp":900,"unit":"C","condition":"Sol"}"#) == nil && read(#"{"location":"Lima","temp":"66 °F","unit":"C","condition":"Sol"}"#) == nil)
    check("dibujo por su icono o por lo que dice",Weather.symbol(icon:"https://x.com/a.png",condition:"Lluvia") == "cloud.rain" && Weather.symbol(icon:nil,condition:nil) == "thermometer.medium")
}
/// What was only touched in a card is not said twice.
@MainActor private func touches() {
    let card = "Elige:\n```ask\n{\"fields\":[{\"label\":\"Zona\",\"kind\":\"one\",\"options\":[\"Barranco\",\"Surco\"]}]}\n```"
    func items(_ said:String,_ extra:String = "") -> [Item] {
        let text = String(decoding:try! JSONEncoder().encode(card),as:UTF8.self), words = String(decoding:try! JSONEncoder().encode(said),as:UTF8.self)
        return try! JSONDecoder().decode([Item].self,from:Data(#"[{"id":"1","text":\#(text)},{"id":"2","mine":true,"text":\#(words)\#(extra)},{"id":"3","text":"Listo"},{"id":"4","mine":true,"text":"Barranco"}]"#.utf8))
    }
    check("lo tocado en una tarjeta no se repite",Form.touched(items("Barranco"),1))
    check("lo escrito con otras palabras sí se ve",!Form.touched(items("mejor en Miraflores"),1) && !Form.touched(items("Barranco"),3) && !Form.touched(items("Barranco"),0) && !Form.touched(items("Barranco"),9))
    check("y con una reacción también",!Form.touched(items("Barranco",#","reactions":[{"by":"","emoji":"❤️"}]"#),1))
}

// Where the user starts, the week of a place and whether it is open now.
@MainActor private func hours() {
    let week = ["08:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","08:00-13:00",""]
    func list(_ extra:String,_ block:String = "") -> Places? { try? BlockReader.places("{\(block)\"places\":[{\"name\":\"A\"\(extra)}]}") }
    let json = "["+week.map { "\"\($0)\"" }.joined(separator:",")+"]"
    let full = list(",\"week\":\(json),\"utc\":-5",#""from":{"name":"Casa","lat":-12.1,"lon":"-77"},"by":"walk","#)
    check("sitios: semana, huso, salida y modo",full?.places[0].week?.days.count == 7 && full?.places[0].utc == -5 && full?.from?.name == "Casa" && full?.from?.spot.lon == -77 && full?.by == .walk)
    let old = list("")
    check("sitios de antes: sin nada nuevo y en coche",old != nil && old?.places[0].week == nil && old?.places[0].utc == nil && old?.from == nil && old?.by == .drive)
    let wrong = list(#","week":"siempre","utc":{"h":1}"#,#""from":"casa","by":7,"#)
    check("lo nuevo mal escrito no rompe el bloque",wrong != nil && wrong?.places[0].week == nil && wrong?.places[0].utc == nil && wrong?.from == nil && wrong?.by == .drive)
    check("salida sin coordenadas y modo raro no valen",list("",#""from":{"name":"Casa","lat":200,"lon":0},"by":"bike","#).map { $0.from == nil && $0.by == .drive } == true)
    check("huso de -12 a 14",list(",\"utc\":5.5")?.places[0].utc == 5.5 && list(",\"utc\":15")?.places[0].utc == nil && list(",\"utc\":-13")?.places[0].utc == nil)
    let closed = Array(repeating:"",count:6)
    for bad in ["8:00-19:00","08:00","08:00-25:00","24:00-02:00","08:60-09:00","08:00-24:30","cerrado","08:00-08:00","08:00-09:00,"] {
        check("semana con «\(bad)» se ignora",Week([bad]+closed) == nil)
    }
    check("semana de seis días se ignora",Week(closed) == nil)

    // Monday 4 January 2027, at the minute given on the clock of a place at `utc`.
    func at(_ day:Int,_ hour:Int,_ minute:Int = 0,utc:Double = -5) -> Date { Date(timeIntervalSince1970:1_799_020_800+Double(day*86400+hour*3600+minute*60)-utc*3600) }
    func says(_ what:String,_ days:[String],_ date:Date,_ wanted:String,utc:Double = -5) {
        let got = openNow(Week(days),utc:utc,at:date)
        check(what,got?.text == wanted && got?.open == wanted.hasPrefix("Abierto"),got?.text ?? "nada")
    }
    says("abierto",week,at(0,10),"Abierto · cierra a las 19:00")
    says("al cerrar ya está cerrado",week,at(0,19),"Cerrado · abre mañana a las 8:00")
    says("antes de abrir",week,at(0,7,59),"Cerrado · abre a las 8:00")
    says("el sábado por la tarde, hasta el lunes",week,at(5,15),"Cerrado · abre el lunes a las 8:00")
    says("el huso es el del sitio",week,at(0,10,utc:5.5),"Abierto · cierra a las 19:00",utc:5.5)
    says("el mismo instante en otro huso",week,at(0,10),"Cerrado · abre mañana a las 8:00",utc:5.5)
    let night = ["","","","","","","18:00-02:00"]
    says("la noche del domingo sigue el lunes",night,at(0,1),"Abierto · cierra a las 2:00")
    says("y acaba",night,at(0,2),"Cerrado · abre el domingo a las 18:00")
    says("a la una en singular",["18:00-01:00"]+closed,at(0,20),"Abierto · cierra a la 1:00")
    says("tramos que se tocan son uno",["08:00-13:00,13:00-20:00"]+closed,at(0,9),"Abierto · cierra a las 20:00")
    says("tocan también de un día a otro",["20:00-24:00","00:00-03:00","","","","",""],at(0,23),"Abierto · cierra a las 3:00")
    says("medianoche",["08:00-24:00"]+closed,at(0,9),"Abierto · cierra a las 24:00")
    says("siempre abierto",Array(repeating:"00:00-24:00",count:7),at(3,12),"Abierto las 24 horas")
    says("ningún día",Array(repeating:"",count:7),at(3,12),"Cerrado")
    says("una vez por semana, ya pasada",["08:00-09:00"]+closed,at(0,10),"Cerrado · abre el lunes a las 8:00")
    check("sin semana o sin huso no se dice nada",openNow(Week(week),utc:nil,at:at(0,10)) == nil && openNow(nil,utc:-5,at:at(0,10)) == nil)
    check("la tabla junta los días iguales",Week(week)?.lines.map { "\($0.days) \($0.hours)" } == ["Lun–Vie 8:00–19:00","Sáb 8:00–13:00","Dom Cerrado"])
    check("el trayecto en palabras",tripText(seconds:1080,meters:6230) == "18 min · 6,2 km" && tripText(seconds:20,meters:84) == "1 min · 80 m" && tripText(seconds:3900,meters:120_400) == "1 h 5 min · 120 km",tripText(seconds:1080,meters:6230))
}

/// The charts are read as the computer reads them.
@MainActor private func charts() {
    func read(_ text:String) -> ChartSpec? { try? ChartSpec.read(text).get() }
    func why(_ text:String) -> String { if case .failure(let why) = ChartSpec.read(text) { why.errorDescription ?? "" } else { "" } }
    let gaps = read(#"{"kind":"línea","labels":["a","b","c","d",5],"series":[{"name":"x","values":["12","1.234,5",null,"82 %",""]}],"curve":"straight"}"#)
    check("los números entre comillas valen y lo vacío es un hueco",gaps?.series[0].values == [12,1234.5,nil,82,nil] && gaps?.labels.last == "5" && gaps?.kind == .line,"\(String(describing:gaps?.series))")
    check("«straight» es una línea recta",gaps?.curve == "linear")
    check("la línea se parte en los huecos",ChartSpec.runs(gaps?.series[0].values ?? []) == [0..<2,3..<4])
    let uneven = read(#"{"type":"bar","labels":["a"],"series":[{"values":[1,2,3]},{"values":[4]}]}"#)
    check("series desiguales: se completan con huecos",uneven?.labels == ["a","2","3"] && uneven?.series[1].values == [4,nil,nil])
    let many = read(#"{"kind":"dona","unit":"$","slices":[{"label":"A","value":50},{"label":"B","value":5},{"label":"C","value":40},{"label":"Otros","value":60},{"label":"D","value":30},{"label":"E","value":20},{"label":"F","value":10},{"label":"G","value":6},{"label":"H","value":4},{"label":"I","value":3}]}"#)
    check("las porciones pequeñas se juntan",many?.slices.count == 7 && many?.slices.last?.label == "Otros (4)" && many?.slices.last?.value == 72 && many?.rest(6) == true && many?.rest(5) == false,"\(many?.slices.map(\.label) ?? [])")
    check("y la tabla las dice todas",many?.rows.count == 11 && many?.total == 228)
    let dots = read(#"{"kind":"scatter","unit":"S/","xunit":"km","series":[{"name":"a","points":[[1,2],{"x":"3","y":4,"label":"tres"}]}]}"#)
    check("puntos sueltos",dots?.series[0].points == [.init(x:1,y:2),.init(x:3,y:4,label:"tres")] && dots?.rows.last == ["tres","a","3","4"] && dots?.dressed.last == ["tres","a","3\u{A0}km","S/\u{A0}4"],"\(dots?.dressed ?? [])")
    let stats = read(#"{"kind":"stat","items":[{"label":"Ventas","value":10,"delta":-3},{"label":"Espera","value":4,"delta":-3,"better":"down","unit":"min"}]}"#)
    check("varias cifras juntas",stats?.kind == .stats && stats?.figures.map(\.falls) == [false,true] && stats?.dressed.last?.last == "4\u{A0}min")
    let aim = read(#"{"kind":"bar","labels":["a"],"series":[{"values":[3]}],"target":{"value":"10","label":"Meta"}}"#)
    check("la meta entra en la escala",aim?.target == .init(value:10,label:"Meta") && aim?.domain.last == 10 && aim?.domain.first == 0)
    check("la meta suelta también",read(#"{"kind":"line","labels":["a"],"series":[{"values":[3]}],"target":10}"#)?.target?.label == "Objetivo")
    let stack = read(#"{"kind":"bar","stacked":true,"labels":["a","b"],"series":[{"name":"x","values":[30,null]},{"name":"y","values":[57,10]}]}"#)
    check("apiladas: suman",stack?.domain == [0,50,100] && stack?.span(1,0)?.from == 30 && stack?.span(1,1)?.from == 0)
    check("una serie sola tiene su propia escala",stack?.only(1).alive == [1] && stack?.only(1).domain.last == 60 && stack?.only(nil) == stack,"\(stack?.only(1).domain ?? [])")
    check("marcas redondas",ChartSpec.ticks(0,17,4) == [0,10,20] && ChartSpec.ticks(120,180,4) == [120,140,160,180] && ChartSpec.ticks(5,5,4).count > 1 && ChartSpec.ticks(1e17,1e17,4).count < 12)
    check("las barras van por nombre y las fechas por tiempo",read(#"{"kind":"bar","labels":["2026-01"],"series":[{"values":[1]}]}"#)?.axis == .names && { if case .dates = read(#"{"kind":"line","labels":["2026-01","2026-02"],"series":[{"values":[1,2]}]}"#)?.axis { true } else { false } }())
    check("dice por qué no",why("{no") == "No es un JSON válido." && why(#"{"kind":"radar"}"#).contains("scatter, stats") && why(#"{"kind":"line","series":[{"name":"x"}]}"#) == "Falta «values»." && why(#"{"kind":"line","labels":["a"],"series":[{"values":["doce"]}]}"#) == "Tipo equivocado en «series.values»." && why(#"{"kind":"line","labels":["a"],"series":[{"values":[null]}]}"#) == "Faltan valores numéricos.")
}
@MainActor private func figures() {
    func says(_ number:Double,_ unit:String?,_ wanted:String,short:Bool = false,_ spanish:Bool = true) { let got = Figures.shown(number,unit,short:short,spanish:spanish); check("cifra «\(wanted)»",got == wanted,got) }
    says(1234.5,"$","$1.234"); says(-3,"$","-$3"); says(21500,"$","$21,5 mil",short:true); says(2200,"€","2.200\u{A0}€"); says(2200,"S/","S/\u{A0}2.200"); says(2200,"ms","2200\u{A0}ms")
    says(12345,"$","$12,345",false); says(2200,"€","€2,200",false); says(2_500_000,nil,"2,5 M",short:true); says(-0.001,nil,"0")
    for (text,wanted) in [("$1,234,567",1_234_567),("-3,5 €",-3.5),("−4",-4),("0.125",0.125),("S/. 20",20),("S/.20",20),("-S/. 20,5",-20.5),("-$3",-3),("- 7",-7),("$-3",-3),("S/. 1.200",1200),("S/ 0.5",0.5),("1.200 €",1200),("82 %",82),("1.234,50",1234.5)] as [(String,Double)] { let got = Figures.read(text); check("lee «\(text)»",got == wanted,"\(String(describing:got))") }
    check("una cifra sola se escribe entera hasta el millón",Figures.alone(12450,"S/") == "S/\u{A0}12.450" && Figures.alone(2_500_000,"$") == "$2,5 M")
    check("no adivina «1.234» ni «doce»",Figures.read("1.234") == nil && Figures.read("doce") == nil && Figures.read("") == nil)
}
@MainActor private func tables() {
    func table(_ text:String) -> Piece.Table? { if case .table(let table) = Answer.read(text).first { table } else { nil } }
    let made = table("| Equipo | Avance | Crecimiento | Peso | Nota |\n|--|--|--:|--|--|\n| Álamo | 82 % | 15 % | 1.200 € | 7/10 |\n| zorro | 9 % | 3 % | 90 € | 10/10 |\n| Beta | — | 40 % | 1.000 € | — |\n| árbol | 100 % | -2 % | n/a | 3/10 |")
    check("se ordena por cifra y lo que falta va al final",made?.order(by:1,down:false) == [1,0,3,2] && made?.order(by:1,down:true) == [3,0,1,2] && made?.order(by:3,down:true) == [0,2,1,3],"\(made?.order(by:3,down:true) ?? [])")
    check("y por nombre sin acentos",made?.order(by:0,down:false) == [0,3,2,1],"\(made?.order(by:0,down:false) ?? [])")
    check("el medidor solo en avances y notas",made?.marks == [false,true,false,false,true],"\(made?.marks ?? [])")
    check("se copia como se ve",made?.tabbed([1]).hasSuffix("zorro\t9 %\t3 %\t90 €\t10/10") == true)
    check("con dos filas no hay nada que ordenar",table("| a |\n|--|\n| 1 |\n| 2 |")?.sortable == false && made?.sortable == true)
    check("no se comparan unidades distintas",!Tabled.sums(["2 GB","900 MB"]) && Tabled.sums(["2 GB","—","9 GB"]) && Tabled.amount("1.234,5 €") == 1234.5 && Tabled.score("11/10") == nil)
}
/// What an `ask` block sends, and how it is read back.
@MainActor private func asks() {
    let ask = #"{"title":"Cena","fields":[{"label":"Zona","kind":"one","options":["Barranco",{"label":"Miraflores","detail":"Cerca del mar"}]},{"label":"Te gusta:","kind":"many","options":["Ceviche","Parrilla"]},{"label":"Hasta","kind":"range","min":20,"max":200,"step":10,"unit":"S/","value":83},{"label":"¿Algo más?"}],"send":"Buscar"}"#
    guard let form = try? BlockReader.form(ask) else { return check("se lee la pregunta",false) }
    check("se lee la pregunta",form.fields.map(\.kind) == [.one,.many,.range,.text] && form.fields[0].details == ["","Cerca del mar"] && form.fields[2].start == .number(80))
    var said = Form.Answers()
    said.said = [0:.chosen([0]),1:.chosen([1,0]),3:.words("  terraza \n")]
    let whole = "Zona: Barranco\nTe gusta: Ceviche, Parrilla\nHasta: S/ 80\n¿Algo más? terraza"
    check("cada respuesta en su línea y sin punto",form.compose(said) == whole,form.compose(said))
    check("se vuelve a leer",form.heard(whole).map(\.answer) == ["Barranco","Ceviche, Parrilla","S/ 80","terraza"],"\(form.heard(whole))")
    check("también como se enviaba antes",form.heard("Zona: Barranco. Te gusta: Ceviche. Hasta: S/ 80.").map(\.answer) == ["Barranco","Ceviche","S/ 80"])
    check("lo que no se toca no se dice",form.compose(.init()) == "Hasta: S/ 80")
    check("si se siguió con otras palabras no se inventa",form.heard("Mejor en Miraflores. Zona: tranquila.").isEmpty && form.heard("déjalo").isEmpty)
    said.said[0] = .chosen([]); said.other = [0:"Surco",1:"Pizza"]
    check("lo escrito ocupa el sitio de la opción, o se suma",form.compose(said).hasPrefix("Zona: Surco\nTe gusta: Ceviche, Parrilla, Pizza\n"),form.compose(said))
    guard let one = try? BlockReader.form(#"{"fields":[{"label":"¿En qué distrito estás?","kind":"text"}]}"#) else { return check("una sola pregunta",false) }
    said = .init(); said.said = [0:.words("surquillo")]
    check("a una sola pregunta va solo la respuesta",one.compose(said) == "surquillo" && one.send == "Responder",one.compose(said))
    check("y se reconoce, ahora y como antes",one.heard("surquillo").map(\.answer) == ["surquillo"] && one.heard("¿En qué distrito estás? surquillo.").map(\.answer) == ["surquillo"] && one.heard("a\nb").isEmpty)
    check("un tipo que no existe es texto o elección",(try? BlockReader.form(#"{"fields":[{"label":"A","kind":"date"},{"label":"B","kind":"x","options":["1"]}]}"#))?.fields.map(\.kind) == [.text,.one])
    check("sin etiqueta, sin opciones o sin campos no vale",(try? BlockReader.form(#"{"fields":[{"kind":"text"},{"label":"A","kind":"one"}]}"#)) == nil && (try? BlockReader.form(#"{"fields":[]}"#)) == nil)
    check("cantidades",Form.amount(80,"km") == "80 km" && Form.amount(1500.5,"$") == "$ 1500,5" && Form.amount(3,"") == "3" && Form.snap(0.30000000000000004,0,1,0.1) == 0.3)
}
/// Only the phone that wrote last there says where it is, and once.
@MainActor private func where_() {
    func room(_ level:Int,_ id:String = "p1",_ talk:String = "a") -> Room? { try? JSONDecoder().decode(Room.self,from:Data(#"{"level":\#(level),"locate":{"id":"\#(id)","talk":"\#(talk)"}}"#.utf8)) }
    func page(_ texts:[String]) -> Page? { try? JSONDecoder().decode(Page.self,from:Data(#"{"id":"a","items":[\#(texts.enumerated().map { #"{"id":"\#($0)","mine":true,"text":"\#($1)"}"# }.joined(separator:","))],"todos":[],"draft":""}"#.utf8)) }
    var here = Whereabouts()
    check("quien no ha escrito no contesta",room(5)?.locate?.id == "p1" && here.pending(room(5),away:false) == nil)
    here.wrote("¿Dónde ceno?",in:"a")
    let asked = here.pending(room(5),away:false)
    check("quien escribió sí",asked == Locate(id:"p1",talk:"a"))
    check("ni a un ordenador de antes, ni con la app detrás, ni sin que pregunte",here.pending(room(4),away:false) == nil && here.pending(room(5),away:true) == nil && here.pending(try? JSONDecoder().decode(Room.self,from:Data(#"{"level":5}"#.utf8)),away:false) == nil && here.pending(room(5,"p1","b"),away:false) == nil)
    if let asked {
        check("si otro escribió después, no es este",here.mine(asked,page(["¿Dónde ceno?"])) && !here.mine(asked,page(["¿Dónde ceno?","Desde el Mac"])) && here.mine(asked,nil) && here.mine(asked,page(["Lo de antes"])))
        here.answered(asked)
        check("una sola vez por pregunta",here.pending(room(5),away:false) == nil && here.pending(room(5,"p2"),away:false)?.id == "p2")
    }
    check("no guarda lo que se dijo",!here.said.values.contains { $0.contains("ceno") } && Whereabouts(here.said).pending(room(5),away:false) != nil)
    let sent = (try? JSONSerialization.jsonObject(with:JSONEncoder().encode(Ask.here(id:"p1",lat:-12.1,lon:-77,accuracy:8)))) as? [String:Any]
    let hidden = (try? JSONSerialization.jsonObject(with:JSONEncoder().encode(Ask.hidden(id:"p1")))) as? [String:Any]
    check("dice dónde, o que no quiere",sent?["op"] as? String == "here" && sent?["lat"] as? Double == -12.1 && sent?["refused"] as? Bool == false && sent?.count == 6 && hidden?["refused"] as? Bool == true && hidden?.count == 6)
}
