//! A made-up computer whose answers use every block of docs/generated-ui.md, to look at them on the emulator:
//! `cargo run --example blocks -- [file where the code is written]`. The emulator sees this Mac at 10.0.2.2.
use bruh_link::{Desk, Host, Identity, Options, Page, State, Update, now, words::{Item, Locate, Status, Talk}};
use serde_json::{Value, json};
use std::{sync::{Arc, Mutex}, time::Duration};

const PLACES: &str = r#"Estas tres quedan cerca entre sí. Canta Rana es la de siempre.

```places
{"title":"Cevicherías en Barranco","from":{"name":"Casa","lat":-12.1425,"lon":-77.0262},"places":[
 {"name":"Canta Rana","lat":-12.148,"lon":-77.021,"address":"Génova 101","category":"restaurant","rating":4.5,"reviews":2100,"price":"$$","hours":"Abierto hasta las 17:00","phone":"+51 1 2477274","url":"https://example.com","note":"Pide el ceviche mixto"},
 {"name":"La 73","lat":-12.1445,"lon":-77.0196,"address":"Sáenz Peña 204","category":"restaurant","rating":4.3,"price":"$$$"},
 {"name":"El Muelle","lat":-12.1502,"lon":-77.0235,"category":"bar","note":"Sin reserva"}]}
```

```cards
{"title":"Portátiles","cards":[
 {"title":"Air 13","subtitle":"Apple","price":"1.199 €","before":"1.299 €","rating":4.7,"badge":"Mejor batería","facts":[["Peso","1,24 kg"],["Batería","18 h"]],"url":"https://example.com"},
 {"title":"Swift Go 14","subtitle":"Acer","price":"899 €","rating":4.2,"facts":[["Peso","1,32 kg"],["Batería","12 h"]]}]}
```"#;

const PLAN: &str = r#"```timeline
{"title":"Sábado en Cusco","steps":[
 {"time":"09:00","title":"Plaza de Armas","detail":"Media hora","lat":-13.516,"lon":-71.978,"done":true},
 {"time":"10:00","title":"Mercado de San Pedro","detail":"Jugo y pan chuta","lat":-13.521,"lon":-71.983},
 {"time":"15:00","title":"Sacsayhuamán"}]}
```

```ask
{"title":"Para afinar","fields":[
 {"id":"zona","label":"Zona","kind":"one","options":["Barranco","Miraflores"]},
 {"id":"gusto","label":"Te gusta","kind":"many","options":["Ceviche","Parrilla","Nikkei"]},
 {"id":"tope","label":"Hasta","kind":"range","min":20,"max":200,"step":10,"unit":"S/","value":80}],
 "send":"Buscar"}
```"#;

const SALES: &str = r#"## Ventas de noviembre

Subieron un **8 %**; el detalle está en [p. 12](file:///ruta/informe.pdf#page=12&find=texto%20exacto) y en [Ventas!B7](file:///ruta/cifras.xlsx#sheet=Ventas&cell=B7).

1. El sábado fue el mejor día
2. La tienda *en línea* creció más
   - sobre todo por la tarde

- [x] Revisar las cifras
- [ ] Mandar el informe

| Canal | Octubre | Noviembre |
|---|---:|---:|
| Tienda | 12.400 | 13.100 |
| En línea | 8.200 | 9.350 |

```chart
{"kind":"bar","title":"Ventas por semana","subtitle":"Noviembre de 2026","unit":"S/","target":{"value":3500,"label":"Meta"},"labels":["S1","S2","S3","S4"],"series":[{"name":"Tienda","values":[3100,3300,2900,3800]},{"name":"En línea","values":[2000,2250,2400,2700]}]}
```

```chart
{"kind":"line","title":"Visitas","labels":["2026-11-01","2026-11-08","2026-11-15","2026-11-22","2026-11-29"],"series":[{"name":"2026","values":[120,180,null,240,300]},{"name":"2025","values":[90,110,150,170,200]}]}
```

```chart
{"kind":"donut","title":"Reparto","slices":[{"label":"Tienda","value":58},{"label":"En línea","value":35},{"label":"Otros","value":7},{"label":"Ferias","value":6},{"label":"Teléfono","value":5},{"label":"Mayoristas","value":4},{"label":"Regalos","value":3},{"label":"Canje","value":2}]}
```

```chart
{"kind":"stat","title":"Total","unit":"S/","value":22450,"delta":8.9,"series":[{"name":"t","values":[18000,19500,19000,21000,22450]}]}
```

```chart
{"kind":"radar"}
```

```python
total = sum(ventas.values())  # una línea larga que no cabe en la pantalla del teléfono
```"#;

const CHARTS: &str = r#"```chart
{"kind":"stats","title":"Noviembre","unit":"S/","items":[{"label":"Ventas","value":1224500,"delta":8.4,"caption":"frente a octubre"},{"label":"Costo por envío","value":12.5,"delta":-6.2,"better":"down"},{"label":"Devoluciones","value":38,"unit":"pedidos","delta":12,"better":"down"},{"label":"Clientes nuevos","value":412,"unit":"personas"}]}
```

```chart
{"kind":"scatter","title":"Peso y precio de cada portátil","unit":"$","xunit":"kg","series":[{"name":"Apple","points":[[1.24,1199,"Air 13"],[1.55,1999,"Pro 14"],[2.1,2499,"Pro 16"]]},{"name":"Otros","points":[[1.32,899,"Swift Go"],[1.19,1399,"XPS 13"],[1.7,749,"Aspire 5"],[2.4,999]]}]}
```

```chart
{"kind":"bar","horizontal":true,"title":"Horas por proyecto","unit":"h","labels":["Aplicación del teléfono","Servidor","Diseño de marca","Reuniones"],"series":[{"name":"Horas","values":[42.5,31,12,7.5]}],"target":{"value":35}}
```

```chart
{"kind":"area","stacked":true,"title":"Energía por fuente","unit":"GWh","labels":["2019","2020","2021","2022","2023","2024"],"series":[{"name":"Hidráulica","values":[30,29,31,30,28,33]},{"name":"Gas","values":[20,18,22,24,26,23]},{"name":"Solar","values":[2,3,4,6,9,14]}]}
```

```chart
{"kind":"bar","title":"Ganancia por mes","unit":"€","labels":["Ene","Feb","Mar","Abr","May","Jun","Jul","Ago","Sep","Oct","Nov","Dic"],"series":[{"name":"Ganancia","values":[1200,-800,300,2100,2600,-1500,900,null,1800,2300,2900,3400]}]}
```

```chart
{"kind":"line","curve":"straight","markers":true,"title":"Ocho a la vez","labels":["a","b","c","d"],"series":[{"name":"Uno","values":[1,2,3,4]},{"name":"Dos","values":[2,3,4,5]},{"name":"Tres","values":[3,4,5,6]},{"name":"Cuatro","values":[4,5,6,7]},{"name":"Cinco","values":[5,6,7,8]},{"name":"Seis","values":[6,7,8,9]},{"name":"Siete","values":[7,8,9,10]},{"name":"Ocho","values":[8,9,10,11]}]}
```

```chart
{"kind":"sparkline","title":"Pulso","unit":"lpm","series":[{"name":"Reposo","values":[62,61,63,60,58,59,57]},{"name":"Media","values":[78,80,79,84,82,81,85]}]}
```

| Portátil | Precio | Nota | Batería |
|---|---|---|---|
| Air 13 | 1.199 € | 9,1/10 | 92 % |
| Swift Go 14 | 899 € | 7,4/10 | 61 % |
| Aspire 5 | 749 € | 3,5/10 | 38 % |
| XPS 13 | — | 8,2/10 | 74 % |"#;

const DIAGRAMS: &str = r#"```mermaid
flowchart TD
  A([Pedido]) --> B{¿Hay stock?}
  B -- Sí --> C[Preparar el envío]
  B -- No --> D[Avisar al cliente]
  C --> E[(Almacén)]
  D -.-> F[Pedir más]
  F ==> B
```

```mermaid
sequenceDiagram
  participant T as Teléfono
  participant O as Ordenador
  participant M as Modelo
  T->>O: Mensaje
  O->>M: Pregunta
  M-->>O: Respuesta
  O-->>T: Página
```

```mermaid
esto no es un diagrama
```"#;

const ASK: &str = r#"Para buscar cerca necesito saber una cosa.

```ask
{"fields":[{"label":"¿En qué distrito estás?","kind":"one","options":[{"label":"Surquillo","detail":"Mercado y huariques"},{"label":"Barranco","detail":"Más caro, junto al mar"}]}]}
```"#;

fn item(id: &str, mine: bool, text: &str) -> Item {
    Item { id: id.into(), mine, text: text.into(), model: if mine { "" } else { "Opus 5.6" }.into(), at: now(), ..Item::default() }
}

/// The conversations, and what it still wants to know of where the phone is.
struct Made(Mutex<(Vec<(Talk, Page)>, Option<Locate>)>);
impl Made {
    fn state(&self) -> State {
        let all = self.0.lock().unwrap();
        State { version: "0.0.1".into(), talks: all.0.iter().map(|(talk, _)| talk.clone()).collect(), locate: all.1.clone(), ..State::default() }
    }
}
impl Desk for Made {
    fn answer(&self, ask: Value) -> Result<Value, String> {
        println!("{ask}");
        match ask["op"].as_str() {
            Some("state") => Ok(json!(self.state())),
            // What is sent stays said; the conversation of what is near then wants to know where one is.
            Some("send") => {
                let mut all = self.0.lock().unwrap();
                if let Some((talk, page)) = all.0.iter_mut().find(|(talk, _)| talk.id == ask["talk"]) {
                    let id = (page.items.len() + 1).to_string();
                    page.items.push(item(&id, true, ask["text"].as_str().unwrap_or_default()));
                    if talk.id == "cerca" { all.1 = Some(Locate { id: format!("w{id}"), talk: "cerca".into() }); }
                }
                Ok(Value::Null)
            }
            Some("here") => {
                let mut all = self.0.lock().unwrap();
                all.1 = None;
                if let Some((_, page)) = all.0.iter_mut().find(|(talk, _)| talk.id == "cerca") {
                    let id = (page.items.len() + 1).to_string();
                    page.items.push(item(&id, false, if ask["refused"] == true { "Sin tu ubicación, busco en todo el distrito." } else { "Ya sé dónde estás." }));
                }
                Ok(Value::Null)
            }
            Some("page") => self.0.lock().unwrap().0.iter().find(|(talk, _)| talk.id == ask["talk"]).map(|(_, page)| json!(page)).ok_or("Esa conversación ya no está.".into()),
            _ => Ok(Value::Null),
        }
    }
    fn devices(&self, _: &[bruh_link::Device]) {}
}

fn main() -> Result<(), String> {
    let talk = |id: &str, title: &str, status, ago: u64, mine: &str, reply: &str, draft: &str| {
        let mut items = vec![item("1", true, mine)];
        if !reply.is_empty() {
            items.push(item("2", false, reply));
        }
        (Talk { id: id.into(), title: title.into(), status, line: if status == Status::Working { "Escribiendo la respuesta".into() } else { String::new() }, at: now() - ago, ..Talk::default() },
         Page { id: id.into(), items, draft: draft.into(), ..Page::default() })
    };
    let desk = Arc::new(Made(Mutex::new((vec![
        talk("sitios", "Dónde comer ceviche", Status::Idle, 10, "¿Dónde como ceviche en Barranco? Y compara dos portátiles.", PLACES, ""),
        talk("plan", "Plan del sábado", Status::Idle, 100, "Arma mi sábado en Cusco.", PLAN, ""),
        talk("ventas", "Informe de ventas", Status::Idle, 200, "¿Cómo fueron las ventas?", SALES, ""),
        talk("graficas", "Todas las gráficas", Status::Idle, 210, "Enséñame todo lo que dibujas.", CHARTS, ""),
        talk("diagramas", "Diagramas", Status::Idle, 220, "Dibuja cómo va un pedido.", DIAGRAMS, ""),
        talk("cerca", "Algo cerca", Status::Idle, 230, "¿Qué hay para comer cerca?", ASK, ""),
        talk("borrador", "Gráfica en camino", Status::Working, 300, "Dibuja las ventas.", "", "Aquí va la gráfica:\n\n```chart\n{\"kind\":\"bar\",\"labels\":[\"a\""),
    ], None))));
    let options = Options { name: "Mac de prueba".into(), port: 38428, address: Some("10.0.2.2".into()) };
    let host = Host::start(Identity::new()?, vec![], options, desk.clone())?;
    let code = host.invite()?.code;
    println!("{code}");
    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(path, &code).map_err(|why| why.to_string())?;
    }
    loop {
        let (list, open) = host.watching();
        if list {
            host.push(Update::State(desk.state()));
        }
        // Copied first: the host may be waiting for this same lock to answer a phone.
        let pages: Vec<Page> = desk.0.lock().unwrap().0.iter().filter(|(talk, _)| open.contains(&talk.id)).map(|(_, page)| page.clone()).collect();
        for page in pages {
            host.push(Update::Page(page));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
