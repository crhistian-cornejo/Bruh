#if DEBUG
import SwiftUI
import WidgetKit

// Made-up data, for the canvas of Xcode only: it is not in the app that is installed.
private let made = WidgetNews(
    at:.now,
    hub:.init(repo:"acme/tienda",at:.now.addingTimeInterval(-720),pulls:[
        .init(number:42,title:"Redondear el importe una sola vez, al final",asked:true),
        .init(number:39,title:"Portada en modo oscuro",asked:false),
        .init(number:35,title:"Quitar la dependencia de fechas",asked:false),
    ],issues:[
        .init(number:51,title:"El total no coincide con varios artículos",asked:true),
        .init(number:48,title:"Falta el texto alternativo de la foto",asked:true),
        .init(number:44,title:"La búsqueda distingue acentos",asked:false),
        .init(number:40,title:"Traducir los avisos",asked:false),
        .init(number:31,title:"Carga lenta en móviles",asked:false),
    ]),
    agents:[
        .init(id:"agente:ana",name:"Ana",colors:[0xffb38a,0xff7a59,0xd6305c],stage:.asking,at:.now.addingTimeInterval(-120),tasks:23),
        .init(id:"agente:rui",name:"Rui",colors:[0x9ad0ff,0x4f9dff,0x3550d6],stage:.failed,at:.now.addingTimeInterval(-2820),tasks:3),
        .init(id:"agente:eva",name:"Eva",colors:[0xb9f0c8,0x4fc98a,0x1f8a6b],stage:.quiet,at:.now.addingTimeInterval(-93_000),tasks:1),
    ])
private let bare = WidgetNews(at:.now,hub:nil,agents:[])
/// Fresh, old, with nothing to list and never paired.
private let moments = [NewsEntry(date:.now,news:made),NewsEntry(date:.now.addingTimeInterval(3*3600),news:made),NewsEntry(date:.now.addingTimeInterval(4*3600),news:bare),NewsEntry(date:.now.addingTimeInterval(5*3600),news:nil)]

#Preview("PR",as:.systemSmall) { PullsWidget() } timeline:{ for one in moments { one } }
#Preview("PR",as:.systemMedium) { PullsWidget() } timeline:{ for one in moments { one } }
#Preview("PR",as:.accessoryRectangular) { PullsWidget() } timeline:{ for one in moments { one } }
#Preview("Issues",as:.systemSmall) { IssuesWidget() } timeline:{ for one in moments { one } }
#Preview("Issues",as:.systemMedium) { IssuesWidget() } timeline:{ for one in moments { one } }
#Preview("Issues",as:.accessoryRectangular) { IssuesWidget() } timeline:{ for one in moments { one } }
#Preview("Agentes",as:.systemSmall) { AgentsWidget() } timeline:{ for one in moments { one } }
#Preview("Agentes",as:.systemMedium) { AgentsWidget() } timeline:{ for one in moments { one } }
#Preview("Agentes",as:.accessoryRectangular) { AgentsWidget() } timeline:{ for one in moments { one } }
#endif
