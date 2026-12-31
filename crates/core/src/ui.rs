//! The interface a model asks for inside its answer (`docs/generated-ui.md`): `places`, `cards`, `timeline`, `weather` and `ask`.
//! Only reading and figures; each app draws it. It is lenient with what is optional, since a model writes it: a field of the
//! wrong kind is left out, never invented, and only `https` gets through.
use crate::model::Item;
use serde_json::Value;

/// The blocks read here. `chart` has its own reader in the app.
pub const LANGUAGES: [&str; 5] = ["places", "cards", "timeline", "weather", "ask"];
pub const LIMIT: usize = 24;
/// What the models are told once per session. It costs in every conversation, so it is short.
pub const HINT: &str = "Bruh dibuja en la respuesta bloques de código con nombre y JSON dentro; úsalos solo cuando ayuden a ver o elegir, sin repetir después lo que muestran:
chart cifras: {kind,title,subtitle,unit,…}. line o area, algo que cambia en el tiempo: {labels,series:[{name,values}],curve:straight|step,markers:true,target:{value,label}}; bar, comparar: lo mismo, con stacked:true si las partes suman y horizontal:true para un ranking o nombres largos; pie o donut, partes de un todo, seis como mucho: {slices:[{label,value}]}; scatter, si dos medidas van juntas: {series:[{name,points:[[x,y,nombre]]}],xunit}; stat, una sola cifra: {value,delta,caption,better:down si bajar es bueno,series:[{values}]}; stats, varias: {items:[{label,value,unit,delta,caption}]}. values son números, y null donde falta el dato; unit es $, S/, €, %… Nunca mezcles dos unidades en una gráfica. Si los datos salen de un Excel o CSV del usuario, no los copies: usa make_figure, que los calcula del archivo
mermaid un proceso o una conversación entre partes: solo flowchart y sequenceDiagram, con textos cortos
places sitios en un mapa: {title,places:[{name,lat,lon,address,category:restaurant|cafe|bar|hotel|shop|museum|park|beach|health|transport|other,rating,reviews,price,hours,phone,url,image,note,utc,week:[7 textos de lunes a domingo: \"08:00-13:00,15:00-19:00\" o \"\" si cierra]}],from:{name,lat,lon},by:walk|drive}
cards cosas que comparar: {title,cards:[{title,subtitle,price,before,rating,badge,facts:[[\"Peso\",\"1,2 kg\"]],image,url}]}
timeline pasos con hora: {title,steps:[{time,title,detail,lat,lon,done}]}
weather clima: solo si verificaste datos actuales para ese lugar en una fuente meteorológica fiable. Exige {location,temp,unit:C|F,condition}; opcionales {as_of,icon,min,max,daily:[{day,condition,icon,min,max}]} hasta 7 días. Temperaturas numéricas en la misma unidad, textos en el idioma del usuario, icon: sun|moon|partly_cloudy|cloud|rain|storm|snow|fog|wind. Cita la fuente fuera del bloque. Sin datos fiables no uses weather.
ask una pregunta que se responde tocando: {title,fields:[{id,label,kind:one|many|range|text,options,details:[por qué elegir cada una],min,max,step,unit,value}],send}; una field por decisión y cada label, una pregunta corta
En places, cards y timeline basta name o title (en ask, label). Nunca inventes datos, coordenadas, notas, precios, fotos ni enlaces: si no los sabes, omite el campo. Solo https.";
/// Added where places can be looked up for real.
pub const HINT_PLACES: &str = "Antes de un bloque places, busca los sitios con la herramienta places_search y usa sus coordenadas, direcciones y teléfonos. Si preguntan dónde está algo, cómo llegar o qué hay cerca, la respuesta lleva siempre un bloque places, aunque sea un solo sitio: el usuario lo ve en un mapa con su botón «Cómo llegar». No des en su lugar un enlace a un mapa ni abras el navegador. Bruh dibuja la ruta con su tiempo desde el punto from. Si dijo desde dónde sale, búscalo con places_search; si sale de donde está, o quiere algo cerca de él, usa my_location y pon ese punto en from: no lo deduzcas de su red ni de su IP. Con un punto en from no le preguntes además dónde está; pregúntaselo solo si my_location no lo da. Para un local concreto, busca en su web el horario (week) y una foto suya (image), y ponlos solo si los encontraste.";
/// Said again with what the search found: after many steps a model no longer has in mind what it was told at the start.
pub const FOUND_PLACES: &str = "Muestra en tu respuesta los sitios que elijas dentro de un bloque ```places con estos mismos campos: {\"title\":…,\"places\":[…]}. Bruh lo dibuja como un mapa. Conserva utc; añade week e image si los conoces de verdad, y from con el punto de salida si el usuario lo dijo.";

#[derive(Clone, Debug, PartialEq)]
pub enum Ui { Places(Places), Cards(Cards), Timeline(Timeline), Weather(Weather), Ask(Ask) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Category { Restaurant, Cafe, Bar, Hotel, Shop, Museum, Park, Beach, Health, Transport, Other }
impl Category {
    fn read(word: &str) -> Category {
        use Category::*;
        match word.to_lowercase().as_str() { "restaurant" => Restaurant, "cafe" | "café" => Cafe, "bar" => Bar, "hotel" => Hotel, "shop" => Shop, "museum" => Museum, "park" => Park, "beach" => Beach, "health" => Health, "transport" => Transport, _ => Other }
    }
    pub fn label(self) -> &'static str {
        use Category::*;
        match self { Restaurant => t!("Restaurante"), Cafe => t!("Café"), Bar => t!("Bar"), Hotel => t!("Hotel"), Shop => t!("Tienda"), Museum => t!("Museo"), Park => t!("Parque"), Beach => t!("Playa"), Health => t!("Salud"), Transport => t!("Transporte"), Other => t!("Sitio") }
    }
    /// The SF Symbol that stands for it.
    pub fn symbol(self) -> &'static str {
        use Category::*;
        match self { Restaurant => "fork.knife", Cafe => "cup.and.saucer", Bar => "wineglass", Hotel => "bed.double", Shop => "bag", Museum => "building.columns", Park => "tree", Beach => "beach.umbrella", Health => "cross.case", Transport => "tram", Other => "mappin" }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String, pub at: Option<(f64, f64)>, pub address: Option<String>, pub category: Option<Category>, pub rating: Option<f64>, pub reviews: Option<u64>,
    pub price: Option<String>, pub hours: Option<String>, pub phone: Option<String>, pub url: Option<String>, pub image: Option<String>, pub note: Option<String>,
    /// When it opens each day, from Monday, and how many hours its clock is from UTC.
    pub week: Option<Week>, pub utc: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places { pub title: Option<String>, pub places: Vec<Place>, pub from: Option<(String, (f64, f64))>, pub walk: bool }
/// The stretches each day is open, in minutes from its midnight. One that ends before it starts goes on into the next day.
#[derive(Clone, Debug, PartialEq)]
pub struct Week(pub [Vec<(u32, u32)>; 7]);
const DAYS: [&str; 7] = [mark!("Lun"), mark!("Mar"), mark!("Mié"), mark!("Jue"), mark!("Vie"), mark!("Sáb"), mark!("Dom")];
fn clock(minutes: i64) -> String { format!("{}:{:02}", minutes.rem_euclid(1440) / 60, minutes.rem_euclid(60)) }
/// The end of a stretch: midnight is the end of this day, not the start of the next.
fn until(minutes: i64) -> String { if minutes.rem_euclid(1440) == 0 { "24:00".into() } else { clock(minutes) } }
/// «a las 8:00», «a la 1:00».
fn at_the(time: String) -> String { if time.starts_with("1:") { tf!("a la {}", time) } else { tf!("a las {}", time) } }
impl Week {
    /// All or nothing: half a timetable would say it is closed when it is not known.
    fn read(v: &Value) -> Option<Week> {
        let all = v.as_array().filter(|a| a.len() == 7)?;
        let time = |t: &str| { let (h, m) = t.trim().split_once(':')?; let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?); (m < 60 && h * 60 + m <= 1440).then_some(h * 60 + m) };
        let day = |v: &Value| -> Option<Vec<(u32, u32)>> { v.as_str()?.split(',').filter(|r| !r.trim().is_empty()).map(|r| { let (a, b) = r.split_once(['-', '–'])?; let (a, b) = (time(a).filter(|a| *a < 1440)?, time(b)?); (a != b).then_some((a, b)) }).collect() };
        let days: Vec<_> = all.iter().map(day).collect::<Option<_>>()?;
        Some(Week(days.try_into().ok()?))
    }
    fn today(utc: f64, now: i64) -> (i64, i64) {
        let local = now + (utc * 3600.0) as i64;
        // The first of January of 1970 was a Thursday.
        ((local.div_euclid(86_400) + 3).rem_euclid(7), local.rem_euclid(86_400) / 60)
    }
    /// Whether it is open at `now` (seconds of UTC), in the time of the place, and until when or since when.
    pub fn open(&self, utc: f64, now: i64) -> (bool, String) {
        let (day, minute) = Week::today(utc, now);
        let at = day * 1440 + minute;
        let mut spans: Vec<(i64, i64)> = (-1..=1).flat_map(|w| self.0.iter().enumerate().flat_map(move |(d, all)| all.iter().map(move |&(a, b)| {
            let start = (w * 7 + d as i64) * 1440;
            (start + a as i64, start + b as i64 + if b <= a { 1440 } else { 0 })
        }))).collect();
        spans.sort();
        let mut whole: Vec<(i64, i64)> = vec![];
        for s in spans { match whole.last_mut() { Some(last) if s.0 <= last.1 => last.1 = last.1.max(s.1), _ => whole.push(s) } }
        if let Some(s) = whole.iter().find(|s| s.0 <= at && at < s.1) { return (true, if s.1 - s.0 >= 7 * 1440 { t!("Abierto las 24 horas").into() } else { tf!("Abierto · cierra {}", at_the(until(s.1))) }); }
        (false, whole.iter().find(|s| s.0 > at).map_or(t!("Cerrado").into(), |s| match s.0.div_euclid(1440) - day {
            0 => tf!("Cerrado · abre {}", at_the(clock(s.0))),
            1 => tf!("Cerrado · abre mañana {}", at_the(clock(s.0))),
            _ => tf!("Cerrado · abre el {} {}", bruh_lang::weekday(s.0.div_euclid(1440).rem_euclid(7) as usize), at_the(clock(s.0))),
        }))
    }
    /// The timetable for reading: days in a row that are alike share a line, and whether today is in it.
    pub fn lines(&self, today: Option<(f64, i64)>) -> Vec<(String, String, bool)> {
        let today = today.map(|(utc, now)| Week::today(utc, now).0 as usize);
        let mut out = vec![];
        let mut first = 0;
        for d in 0..7 {
            if d < 6 && self.0[d + 1] == self.0[first] { continue; }
            let hours: Vec<String> = self.0[first].iter().map(|&(a, b)| if (a, b) == (0, 1440) { t!("24 horas").into() } else { format!("{}–{}", clock(a as i64), until(b as i64)) }).collect();
            out.push((if first == d { bruh_lang::tr(DAYS[d]).to_owned() } else { format!("{}–{}", bruh_lang::tr(DAYS[first]), bruh_lang::tr(DAYS[d])) }, if hours.is_empty() { t!("Cerrado").into() } else { hours.join(", ") }, today.is_some_and(|t| (first..=d).contains(&t))));
            first = d + 1;
        }
        out
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub title: String, pub subtitle: Option<String>, pub image: Option<String>, pub price: Option<String>, pub before: Option<String>, pub rating: Option<f64>,
    pub badge: Option<String>, pub facts: Vec<(String, String)>, pub url: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Cards { pub title: Option<String>, pub cards: Vec<Card> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step { pub time: Option<String>, pub title: String, pub detail: Option<String>, pub at: Option<(f64, f64)>, pub done: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline { pub title: Option<String>, pub steps: Vec<Step> }
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub location: String, pub temp: f64, pub unit: &'static str, pub condition: String, pub icon: Option<String>,
    pub as_of: Option<String>, pub min: Option<f64>, pub max: Option<f64>, pub daily: Vec<Forecast>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Forecast { pub day: String, pub condition: Option<String>, pub icon: Option<String>, pub min: Option<f64>, pub max: Option<f64> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldKind { One, Many, Range, Text }
#[derive(Clone, Debug, PartialEq)]
pub struct Field { pub id: String, pub label: String, pub kind: FieldKind, /// Why one would choose each option, in the same order.
    pub details: Vec<String>, pub options: Vec<String>, pub min: f64, pub max: f64, pub step: f64, pub unit: Option<String>, pub value: Option<Said> }
#[derive(Clone, Debug, PartialEq)]
pub struct Ask { pub title: Option<String>, pub fields: Vec<Field>, pub send: String }
/// What one field of a question holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Said { One(Option<usize>), Many(Vec<usize>), Range(f64), Text(String) }

/// An answer that only links to a point of a map, with that point drawn after the paragraph that names it. Some models forget the
/// block however they are told; the coordinates are the ones of their link, so nothing is made up.
pub fn mapped(answer: &str) -> std::borrow::Cow<'_, str> {
    use regex::Regex;
    use std::sync::LazyLock;
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\[([^\]\n]*)\]\()?(https://(?:(?:www\.)?google\.[a-z.]+/maps|maps\.google\.[a-z.]+/|maps\.apple\.com/)[^\s)>\]]*)").unwrap());
    // The point itself comes before where the camera looked.
    static POINT: LazyLock<[Regex; 2]> = LazyLock::new(|| [r"(?:[?&](?:destination|query|daddr|ll|q|coordinate)=(?:loc:)?|!3d)(-?\d{1,2}\.\d+)(?:,|%2C|!4d)(?:\+|%20)?(-?\d{1,3}\.\d+)", r"/@(-?\d{1,2}\.\d+),(-?\d{1,3}\.\d+)"].map(|r| Regex::new(r).unwrap()));
    static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*([^*\n]+)\*\*").unwrap());
    if !(answer.contains("/maps") || answer.contains("//maps.")) || answer.contains("```places") { return answer.into(); }
    // A name, and not an hour, an amount or the start of a point of a list.
    let named = |part: &str, last: bool| {
        let mut all = BOLD.captures_iter(part).map(|c| c[1].trim().to_owned()).filter(|n| n.chars().filter(|c| c.is_alphabetic()).count() > 3 && n.starts_with(char::is_alphabetic) && !n.ends_with(':'));
        if last { all.last() } else { all.next() }
    };
    let (mut places, mut end, mut fenced, mut at) = (Vec::<Value>::new(), 0, false, 0);
    for line in answer.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if line.trim_start().starts_with("```") { fenced = !fenced; continue; }
        if fenced { continue; }
        for c in LINK.captures_iter(line) {
            let Some(p) = POINT.iter().find_map(|r| r.captures(&c[2])) else { continue };
            let (Ok(lat), Ok(lon)) = (p[1].parse::<f64>(), p[2].parse::<f64>()) else { continue };
            if lat.abs() > 90.0 || lon.abs() > 180.0 || places.len() == LIMIT || places.iter().any(|k| k["lat"] == lat && k["lon"] == lon) { continue; }
            let label = c.get(1).map(|l| l.as_str().replace('*', "")).filter(|l| { let l = l.to_lowercase(); !["llegar", "mapa", "maps", "ruta", "aquí", "ubicaci", "abrir", "ver ", "http", "direc", "here", "open"].iter().any(|w| l.contains(w)) && !l.trim().is_empty() });
            let name = label.or_else(|| named(&line[..c.get(0).map_or(0, |m| m.start())], true)).or_else(|| named(&answer[..start], false)).unwrap_or_else(|| t!("Destino").into());
            places.push(serde_json::json!({"name": name, "lat": lat, "lon": lon}));
            end = at;
        }
    }
    if places.is_empty() { return answer.into(); }
    // After the whole paragraph or list that has the last link.
    let end = answer[end.saturating_sub(1)..].find("\n\n").map_or(answer.len(), |n| end.saturating_sub(1) + n);
    format!("{}\n\n```places\n{}\n```{}", answer[..end].trim_end(), serde_json::json!({"places": places}), &answer[end..]).into()
}

/// A line of text that fits a card: without breaks and not endless.
fn text(v: &Value) -> Option<String> {
    let s = match v { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => return None };
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect();
    (!s.is_empty()).then_some(s)
}
/// A number, also when it came as text («4,5»).
fn number(v: &Value) -> Option<f64> {
    match v { Value::Number(n) => n.as_f64(), Value::String(s) => s.trim().replace(',', ".").parse().ok(), _ => None }.filter(|n| n.is_finite())
}
/// Only `https` with a host, and nothing that hides another one.
pub fn https(v: &str) -> Option<String> {
    let rest = v.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (!host.is_empty() && !host.contains(['@', '\\']) && v.len() <= 2000 && !v.chars().any(|c| c.is_whitespace() || c.is_control())).then(|| v.into())
}
fn link(v: &Value) -> Option<String> { v.as_str().and_then(https) }
fn rating(v: &Value) -> Option<f64> { number(v).filter(|r| (0.0..=5.0).contains(r)) }
fn at(v: &Value) -> Option<(f64, f64)> { Some((number(&v["lat"]).filter(|a| a.abs() <= 85.0)?, number(&v["lon"]).filter(|a| a.abs() <= 180.0)?)) }
/// The items of a block: at most `LIMIT`, and the ones without what is required are left out.
fn items<T>(v: &Value, key: &str, need: &str, make: impl Fn(&Value) -> Option<T>) -> Result<Vec<T>, String> {
    let all = v[key].as_array().ok_or_else(|| tf!("Falta «{key}».", key = key))?;
    let found: Vec<T> = all.iter().filter_map(make).take(LIMIT).collect();
    if found.is_empty() { return Err(if all.is_empty() { tf!("«{key}» está vacío.", key = key) } else { tf!("Ningún elemento de «{key}» tiene «{need}».", key = key, need = need) }); }
    Ok(found)
}

/// The block of that language, or why it cannot be drawn.
pub fn read(language: &str, source: &str) -> Result<Ui, String> {
    let source = source.trim();
    if source.is_empty() { return Err(t!("El bloque está vacío.").into()); }
    let v: Value = serde_json::from_str(source).map_err(|_| t!("No es un JSON válido.").to_owned())?;
    if !v.is_object() { return Err(t!("Tiene que ser un objeto JSON.").into()); }
    let title = text(&v["title"]);
    Ok(match language {
        "places" => Ui::Places(Places { title, places: items(&v, "places", "name", |p| Some(Place {
            name: text(&p["name"])?, at: at(p), address: text(&p["address"]), category: p["category"].as_str().map(Category::read), rating: rating(&p["rating"]),
            reviews: number(&p["reviews"]).filter(|n| *n >= 0.0).map(|n| n as u64), price: text(&p["price"]), hours: text(&p["hours"]), phone: text(&p["phone"]),
            url: link(&p["url"]), image: link(&p["image"]), note: text(&p["note"]), week: Week::read(&p["week"]), utc: number(&p["utc"]).filter(|h| (-12.0..=14.0).contains(h)),
        }))?, from: at(&v["from"]).map(|p| (text(&v["from"]["name"]).unwrap_or_else(|| t!("Salida").into()), p)), walk: v["by"] == "walk" }),
        "cards" => Ui::Cards(Cards { title, cards: items(&v, "cards", "title", |c| Some(Card {
            title: text(&c["title"])?, subtitle: text(&c["subtitle"]), image: link(&c["image"]), price: text(&c["price"]), before: text(&c["before"]), rating: rating(&c["rating"]),
            badge: text(&c["badge"]), url: link(&c["url"]),
            facts: c["facts"].as_array().into_iter().flatten().filter_map(|f| Some((text(&f[0])?, text(&f[1])?))).take(8).collect(),
        }))? }),
        "timeline" => Ui::Timeline(Timeline { title, steps: items(&v, "steps", "title", |s| Some(Step { time: text(&s["time"]), title: text(&s["title"])?, detail: text(&s["detail"]), at: at(s), done: s["done"] == true }))? }),
        "weather" => Ui::Weather(weather(&v)?),
        "ask" => Ui::Ask(Ask { title, send: text(&v["send"]).unwrap_or_else(|| t!("Responder").into()), fields: items(&v, "fields", "label", field)? }),
        other => return Err(tf!("«{other}» no es un bloque que se dibuje.", other = other)),
    })
}

/// Never guess a scale from the location or the size of a reading.
fn scale(unit: &str) -> Option<&'static str> {
    match unit.trim().trim_start_matches('°').trim().to_ascii_lowercase().as_str() {
        "c" | "celsius" | "℃" => Some("°C"), "f" | "fahrenheit" | "℉" => Some("°F"), _ => None,
    }
}

fn temperature(v: &Value, unit: &'static str) -> Option<f64> {
    let value = if let Some(s) = v.as_str() {
        let s = s.trim();
        let digits = s.trim_end_matches(|c: char| c.is_alphabetic() || matches!(c, '°' | '℃' | '℉') || c.is_whitespace());
        let suffix = s[digits.len()..].trim();
        if !suffix.is_empty() && suffix != "°" && scale(suffix) != Some(unit) { return None; }
        digits.replace('−', "-").replace(',', ".").parse::<f64>().ok()?
    } else { number(v)? };
    let bounds = if unit == "°C" { -100.0..=100.0 } else { -148.0..=212.0 };
    bounds.contains(&value).then_some(value)
}

fn weather(v: &Value) -> Result<Weather, String> {
    let words = |s: &Value| s.as_str().and_then(|_| text(s)).filter(|s| !s.chars().any(char::is_control));
    let required = |key: &str| words(&v[key]).ok_or_else(|| tf!("Falta «{key}».", key = key));
    let location = required("location")?;
    let condition = required("condition")?;
    let unit = v["unit"].as_str().and_then(scale).ok_or_else(|| t!("Usa «C» o «F» en «unit».").to_owned())?;
    let temp = temperature(v.get("temp").unwrap_or(&v["temperature"]), unit).ok_or_else(|| t!("Falta una temperatura válida en «temp».").to_owned())?;
    let range = |row: &Value| {
        let min = temperature(&row["min"], unit);
        let max = temperature(&row["max"], unit);
        if matches!((min, max), (Some(a), Some(b)) if a > b) { (None, None) } else { (min, max) }
    };
    let (min, max) = range(v);
    let daily = v["daily"].as_array().into_iter().flatten().filter_map(|row| {
        let day = words(&row["day"])?;
        if !row["unit"].is_null() && row["unit"].as_str().and_then(scale) != Some(unit) { return None; }
        let (min, max) = range(row);
        let condition = words(&row["condition"]);
        if min.is_none() && max.is_none() && condition.is_none() { return None; }
        Some(Forecast { day, condition, icon: words(&row["icon"]), min, max })
    }).take(7).collect();
    Ok(Weather { location, temp, unit, condition, icon: words(&v["icon"]), as_of: words(&v["as_of"]), min, max, daily })
}

fn field(f: &Value) -> Option<Field> {
    let label = text(&f["label"])?;
    // An option is its words, or its words and why: beside it, or in `details` by its place.
    let all: Vec<(String, String)> = f["options"].as_array().into_iter().flatten().enumerate().filter_map(|(i, o)| {
        let label = text(o).or_else(|| text(&o["label"]))?;
        Some((label, text(&o["detail"]).or_else(|| text(&o["description"])).or_else(|| text(&f["details"][i])).unwrap_or_default()))
    }).take(LIMIT).collect();
    let (options, details): (Vec<String>, Vec<String>) = all.into_iter().unzip();
    let kind = match f["kind"].as_str().unwrap_or("") { "many" => FieldKind::Many, "range" => FieldKind::Range, "text" => FieldKind::Text, "one" => FieldKind::One, _ => if options.is_empty() { FieldKind::Text } else { FieldKind::One } };
    // A choice with nothing to choose cannot be asked.
    if matches!(kind, FieldKind::One | FieldKind::Many) && options.is_empty() { return None; }
    let (min, max) = (number(&f["min"]).unwrap_or(0.0), number(&f["max"]).unwrap_or(100.0));
    let (min, max) = if max > min { (min, max) } else if kind == FieldKind::Range { return None } else { (0.0, 100.0) };
    let step = number(&f["step"]).filter(|s| *s > 0.0 && *s <= max - min).unwrap_or_else(|| if max - min > 20.0 { 1.0 } else { (max - min) / 20.0 });
    let chosen = |v: &Value| v.as_str().and_then(|s| options.iter().position(|o| o == s));
    let value = match kind {
        FieldKind::One => chosen(&f["value"]).map(|i| Said::One(Some(i))),
        FieldKind::Many => f["value"].as_array().map(|all| Said::Many(all.iter().filter_map(chosen).collect())),
        FieldKind::Range => number(&f["value"]).map(|v| Said::Range(snap(v, min, max, step))),
        FieldKind::Text => f["value"].as_str().map(|s| Said::Text(s.into())),
    };
    Some(Field { id: text(&f["id"]).unwrap_or_else(|| label.clone()), label, kind, details, options, min, max, step, unit: text(&f["unit"]), value })
}
/// The nearest step inside the range.
pub fn snap(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let v = min + ((value.clamp(min, max) - min) / step).round() * step;
    ((v * 1e6).round() / 1e6).clamp(min, max)
}
/// «S/ 80», «80 km» or «80».
pub fn amount(value: f64, unit: Option<&str>) -> String {
    let n = if value == value.round() { format!("{}", value as i64) } else { format!("{}", (value * 100.0).round() / 100.0).replace('.', ",") };
    match unit.map(str::trim).unwrap_or("") { "" => n, u @ ("S/" | "S/." | "$" | "US$" | "£" | "¥" | "MX$" | "R$" | "₹") => format!("{u} {n}"), u => format!("{n} {u}") }
}
impl Field {
    /// How its answer begins, once said.
    fn head(&self) -> String {
        let label = self.label.trim_end_matches([':', ' ']);
        if label.ends_with('?') { format!("{label} ") } else { format!("{label}: ") }
    }
    /// What the field starts with: what the model proposed, and for a range its middle.
    pub fn start(&self) -> Said {
        self.value.clone().unwrap_or_else(|| match self.kind {
            FieldKind::One => Said::One(None), FieldKind::Many => Said::Many(vec![]), FieldKind::Text => Said::Text(String::new()),
            FieldKind::Range => Said::Range(snap((self.min + self.max) / 2.0, self.min, self.max, self.step)),
        })
    }
}
impl Ask {
    /// Each answer on its line with its question: «Zona: Barranco». What was left blank is not said. With its question it is known
    /// that it came from the card, even when it was written by hand, and the chat does not say it twice (`touched`).
    pub fn compose(&self, said: &[Said]) -> String {
        self.fields.iter().zip(said).filter_map(|(f, s)| {
            let words = match s {
                Said::One(i) => f.options.get((*i)?)?.clone(),
                Said::Many(all) => { if all.is_empty() { return None; } let mut all = all.clone(); all.sort(); all.iter().filter_map(|i| f.options.get(*i).cloned()).collect::<Vec<_>>().join(", ") }
                Said::Range(v) => amount(*v, f.unit.as_deref()),
                Said::Text(t) => t.split_whitespace().collect::<Vec<_>>().join(" "),
            };
            (!words.is_empty()).then(|| f.head() + &words)
        }).collect::<Vec<_>>().join("\n")
    }
}

impl Ask {
    /// What each question was answered, read back from what `compose` wrote, now or when it put them all in one line with their
    /// full stops. Nothing if it was answered in other words.
    pub fn heard(&self, words: &str) -> Vec<(String, String)> {
        let mut found: Vec<(usize, usize, &str)> = vec![];
        for f in &self.fields {
            let (label, head) = (f.label.trim_end_matches([':', ' ']), f.head());
            let from = found.last().map_or(0, |l| l.1);
            // It has to start the message or follow the end of the answer before.
            if let Some(at) = words[from..].match_indices(&head).map(|(i, _)| i + from).find(|&i| i == 0 || words[..i].ends_with(". ") || words[..i].ends_with('\n')) { found.push((at, at + head.len(), label)); }
        }
        if found.first().is_none_or(|f| f.0 != 0) {
            // What follows one question alone, when it is short, is its answer.
            let short = words.trim();
            let alone = self.fields.len() == 1 && !short.is_empty() && !short.contains('\n') && short.chars().count() <= 160;
            return if alone { vec![(self.fields[0].label.trim_end_matches([':', ' ']).to_owned(), short.to_owned())] } else { vec![] };
        }
        // The stop at the end is of the old way only.
        let old = !words.contains('\n') && words.ends_with('.');
        found.iter().enumerate().map(|(i, &(_, from, label))| (label.to_owned(), { let t = words[from..found.get(i + 1).map_or(words.len(), |n| n.0)].trim(); if old { t.trim_end_matches('.') } else { t }.to_owned() })).collect()
    }
}

impl Ask {
    /// Whether these words came out of the card and not of the field. One question alone used to send only its options.
    fn sent(&self, words: &str) -> bool {
        let options = |f: &Field| f.options.iter().any(|o| o == words) || words.split(", ").all(|w| f.options.iter().any(|o| o == w));
        (self.fields.iter().any(|f| words.starts_with(&f.head())) || matches!(&self.fields[..], [one] if options(one))) && !self.heard(words).is_empty()
    }
}
/// Whether that message is only what was touched in the card just before it. The card already shows it, so the chat does not repeat
/// it as something the user wrote. With anything else on it, a file or a reaction, it is seen.
pub fn touched(items: &[Item], at: usize) -> bool {
    let Some(i) = items.get(at).filter(|i| i.mine && !i.auto && i.files.is_empty() && i.posts.is_empty() && i.source.is_none() && i.reactions.is_empty()) else { return false };
    answered(&items[..at], &i.text).next().is_some()
}
/// The messages with a card that those words, said after all of them, came out of. Only the first thing said after a card is what the
/// card shows.
pub fn answered<'a>(items: &'a [Item], words: &'a str) -> impl Iterator<Item = &'a Item> {
    items.iter().rev().take_while(|b| !b.mine || b.auto).filter(|b| !b.mine).filter(move |b| {
        b.text.split("```ask\n").skip(1).filter_map(|rest| rest.split("\n```").next()).any(|source| matches!(read("ask", source), Ok(Ui::Ask(a)) if a.sent(words.trim())))
    })
}

// MARK: Where things go

fn escape(words: &str) -> String {
    words.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~,".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// «Cómo llegar»: Apple Maps on a Mac and Google Maps on Windows. Nothing without a point or an address.
pub fn directions(at: Option<(f64, f64)>, name: &str, address: Option<&str>, windows: bool) -> Option<String> {
    let to = match (at, address) { (Some((lat, lon)), _) => format!("{lat},{lon}"), (None, Some(a)) => escape(&format!("{name}, {a}")), _ => return None };
    Some(if windows { format!("https://www.google.com/maps/dir/?api=1&destination={to}") } else { format!("maps://?daddr={to}&q={}", escape(name)) })
}
/// What is seen of a map, in the maps of the system: the way, the place that is chosen or, with several, that part of the world.
pub fn chart_of(from: Option<(f64, f64)>, to: Option<((f64, f64), &str)>, walk: bool, seen: Region, windows: bool) -> String {
    let p = |p: (f64, f64)| format!("{},{}", p.0, p.1);
    match (from, to) {
        (Some(a), Some((z, _))) if windows => format!("https://www.google.com/maps/dir/?api=1&origin={}&destination={}&travelmode={}", p(a), p(z), if walk { "walking" } else { "driving" }),
        (Some(a), Some((z, _))) => format!("maps://?saddr={}&daddr={}&dirflg={}", p(a), p(z), if walk { "w" } else { "d" }),
        (None, Some((z, _))) if windows => format!("https://www.google.com/maps/search/?api=1&query={}", p(z)),
        (None, Some((z, name))) => format!("maps://?ll={}&q={}", p(z), escape(name)),
        _ if windows => format!("https://www.google.com/maps/@{:.5},{:.5},{}z", seen.lat, seen.lon, (360.0 / seen.lon_span.max(1e-4)).log2().round().clamp(2.0, 20.0) as i64 + 1),
        _ => format!("maps://?ll={:.5},{:.5}&spn={:.5},{:.5}", seen.lat, seen.lon, seen.lat_span, seen.lon_span),
    }
}
/// «tel:+5112477274», only if there is a number in it.
pub fn call(phone: &str) -> Option<String> {
    let digits: String = phone.chars().enumerate().filter(|(i, c)| c.is_ascii_digit() || (*c == '+' && *i == 0)).map(|(_, c)| c).collect();
    (digits.len() >= 3).then(|| format!("tel:{digits}"))
}

/// The part of the world a picture shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region { pub lat: f64, pub lon: f64, pub lat_span: f64, pub lon_span: f64 }
/// The north of a Mercator map, stretched as it is drawn.
pub fn mercator(lat: f64) -> f64 { (std::f64::consts::FRAC_PI_4 + lat.to_radians() / 2.0).tan().ln().to_degrees() }
/// The latitude that north is of.
pub fn unmercator(y: f64) -> f64 { (y.to_radians().sinh()).atan().to_degrees() }
impl Region {
    /// Around all the points with air, in the shape of the picture (`aspect` is width over height), so the map does not move it.
    pub fn around(points: &[(f64, f64)], aspect: f64) -> Option<Region> {
        let (mut south, mut north, mut west, mut east) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &(lat, lon) in points { (south, north, west, east) = (south.min(lat), north.max(lat), west.min(lon), east.max(lon)); }
        if points.is_empty() { return None; }
        // The longest span that still is a town and not a continent cut in half.
        let lat = (south + north) / 2.0;
        let narrow = lat.to_radians().cos().max(0.05);
        let (mut tall, mut wide) = (((north - south) * 1.45).max(0.006), ((east - west) * 1.45).max(0.006));
        if wide * narrow / tall > aspect { tall = wide * narrow / aspect } else { wide = tall * aspect / narrow }
        Some(Region { lat, lon: (west + east) / 2.0, lat_span: tall.min(150.0), lon_span: wide.min(340.0) })
    }
    /// The same shape, so many times closer to a point.
    pub fn closer(&self, at: (f64, f64), times: f64) -> Region {
        // Never past the edges of the whole one: what is under the camera is all there.
        let (lat_room, lon_room) = (self.lat_span * (1.0 - 1.0 / times) / 2.0, self.lon_span * (1.0 - 1.0 / times) / 2.0);
        Region { lat: at.0.clamp(self.lat - lat_room, self.lat + lat_room), lon: at.1.clamp(self.lon - lon_room, self.lon + lon_room), lat_span: self.lat_span / times, lon_span: self.lon_span / times }
    }
    /// Where a point falls in the picture, from 0 to 1 and from its top left.
    pub fn place(&self, at: (f64, f64)) -> (f32, f32) {
        let (top, bottom) = (mercator(self.lat + self.lat_span / 2.0), mercator(self.lat - self.lat_span / 2.0));
        (((at.1 - self.lon) / self.lon_span + 0.5) as f32, ((top - mercator(at.0)) / (top - bottom).max(1e-9)) as f32)
    }
    /// Meters across the picture.
    pub fn meters(&self) -> f64 { self.lon_span * 111_320.0 * self.lat.to_radians().cos() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_timetable_says_if_it_is_open() {
        let week = |t: &str| places(&format!(r#"{{"places":[{{"name":"a","utc":-5,"week":{t}}}]}}"#)).places[0].week.clone();
        let w = week(r#"["08:00-13:00,15:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","18:00-02:00","",""]"#).unwrap();
        // Wednesday the 23rd of December of 2026 at 0:00 in Lima.
        let at = |day: i64, hour: i64| w.open(-5.0, 1_798_002_000 + day * 86_400 + hour * 3600);
        assert_eq!(at(0, 9), (true, "Abierto · cierra a las 19:00".into()));
        assert_eq!(at(0, 7), (false, "Cerrado · abre a las 8:00".into()));
        assert_eq!(at(0, 20), (false, "Cerrado · abre mañana a las 8:00".into()));
        assert_eq!(at(3, 1), (true, "Abierto · cierra a las 2:00".into()));
        assert_eq!(at(3, 3), (false, "Cerrado · abre el lunes a las 8:00".into()));
        assert_eq!(at(5, 14).1, "Cerrado · abre a las 15:00");
        assert_eq!(w.lines(Some((-5.0, 1_798_002_000))), [("Lun", "8:00–13:00, 15:00–19:00", false), ("Mar–Jue", "8:00–19:00", true), ("Vie", "18:00–2:00", false), ("Sáb–Dom", "Cerrado", false)].map(|l| (l.0.to_owned(), l.1.to_owned(), l.2)));
        assert_eq!(Week(std::array::from_fn(|_| vec![(0, 1440)])).open(0.0, 5), (true, "Abierto las 24 horas".into()));
        assert_eq!(Week(Default::default()).open(0.0, 5), (false, "Cerrado".into()));
        let night = week(r#"["13:00-24:00","","","","","","18:00-01:00"]"#).unwrap();
        assert_eq!(night.open(0.0, 1_798_416_000 + 14 * 3600).1, "Abierto · cierra a las 24:00");
        assert_eq!(night.open(0.0, 1_798_416_000 + 1800).1, "Abierto · cierra a la 1:00");
        for bad in [r#"["08:00-19:00"]"#, r#"["08:00-08:00","","","","","",""]"#, r#"["8 a 7","","","","","",""]"#, r#"["25:00-26:00","","","","","",""]"#, "3"] { assert_eq!(week(bad), None); }
    }
    #[test]
    fn a_way_needs_where_it_starts() {
        let p = places(r#"{"places":[{"name":"a"}],"from":{"name":"Casa","lat":-12.1,"lon":-77},"by":"walk"}"#);
        assert_eq!((p.from, p.walk), (Some(("Casa".into(), (-12.1, -77.0))), true));
        assert_eq!(places(r#"{"places":[{"name":"a"}],"from":{"name":"Casa"}}"#).from, None);
    }
    #[test]
    fn a_link_to_a_map_is_also_drawn() {
        let said = "La **Paviferia San Fernando** está en **Jr. San Lorenzo 1230**. Hoy, hasta las **7:00 p.m.**\n\nTe abrí la ruta. [Cómo llegar](https://www.google.com/maps/dir/?api=1&destination=-12.1077587,-77.0179504)\n\n- **Ojo:** lleva tu DNI.";
        let shown = mapped(said);
        let (before, rest) = shown.split_once("```places\n").unwrap();
        assert!(before.ends_with("77.0179504)\n\n") && rest.ends_with("```\n\n- **Ojo:** lleva tu DNI."));
        let p = places(rest.split("\n```").next().unwrap());
        assert_eq!((p.places.len(), p.places[0].name.as_str(), p.places[0].at), (1, "Paviferia San Fernando", Some((-12.1077587, -77.0179504))));
        let two = mapped("- [Canta Rana](https://maps.apple.com/?ll=-12.15,-77.02)\n- **La Red**: [mapa](https://www.google.com/maps/place/x/@-1.0,-2.0,17z/data=!3d-12.16!4d-77.03)");
        let p = places(two.split("```places\n").nth(1).unwrap().split("\n```").next().unwrap());
        assert_eq!(p.places.iter().map(|p| (p.name.as_str(), p.at.unwrap().0)).collect::<Vec<_>>(), [("Canta Rana", -12.15), ("La Red", -12.16)]);
        // What has no point, is code, or has its own map stays as it was said.
        for same in ["Mira https://www.google.com/maps/search/?api=1&query=pan", "```\nhttps://maps.apple.com/?ll=-12.15,-77.02\n```", "```places\n{}\n```\nhttps://maps.apple.com/?ll=-12.15,-77.02", "Hola"] { assert_eq!(mapped(same), same); }
    }
    fn places(t: &str) -> Places { match read("places", t).unwrap() { Ui::Places(p) => p, _ => panic!() } }
    fn ask(t: &str) -> Ask { match read("ask", t).unwrap() { Ui::Ask(a) => a, _ => panic!() } }
    #[test]
    fn weather_requires_the_observation_and_its_scale() {
        assert!(LANGUAGES.contains(&"weather") && HINT.contains("weather"));
        let valid = serde_json::json!({"location":"  San   José ","temp":"−2,5 °C","unit":"°c","condition":"Nieve"});
        let Ok(Ui::Weather(w)) = read("weather", &valid.to_string()) else { panic!() };
        assert_eq!((w.location.as_str(), w.temp, w.unit, w.condition.as_str()), ("San José", -2.5, "°C", "Nieve"));
        assert!(w.icon.is_none() && w.as_of.is_none() && w.daily.is_empty() && w.min.is_none() && w.max.is_none());
        for key in ["location", "temp", "unit", "condition"] {
            let mut v = valid.clone();
            v.as_object_mut().unwrap().remove(key);
            assert!(read("weather", &v.to_string()).is_err(), "{key}");
        }
        for (key, value) in [("unit","K"), ("location"," "), ("condition","\0"), ("temp","NaN"), ("temp","1e300"), ("temp","2°F"), ("temp","19 km/h")] {
            let mut v = valid.clone();
            v[key] = value.into();
            assert!(read("weather", &v.to_string()).is_err(), "{v}");
        }
    }
    #[test]
    fn weather_keeps_only_supplied_forecasts_in_the_same_unit() {
        let source = r#"{"location":"A","temperature":32,"unit":"Fahrenheit","condition":"Fog","icon":"fog",
            "min":34,"max":31,"daily":[null,{},{"day":"Mon"},{"day":"Tue","min":20,"max":30,"unit":"C"},
            {"day":"Wed","min":0,"max":"12°F","condition":"Snow","icon":"snow"},
            {"day":"Thu","min":"12°C","max":35},{"day":"Fri","condition":"Rain","min":42,"max":33}]}"#;
        let Ok(Ui::Weather(w)) = read("weather", source) else { panic!() };
        assert_eq!((w.temp, w.unit, w.min, w.max), (32.0, "°F", None, None));
        assert_eq!(w.daily.len(), 3);
        assert_eq!((w.daily[0].day.as_str(), w.daily[0].min, w.daily[0].max, w.daily[0].icon.as_deref()), ("Wed", Some(0.0), Some(12.0), Some("snow")));
        assert_eq!((w.daily[1].min, w.daily[1].max, w.daily[1].condition.as_deref()), (None, Some(35.0), None));
        assert_eq!((w.daily[2].min, w.daily[2].max, w.daily[2].condition.as_deref()), (None, None, Some("Rain")));
        let mut v: Value = serde_json::from_str(source).unwrap();
        v["daily"] = Value::Array(vec![v["daily"][4].clone(); 30]);
        let Ok(Ui::Weather(w)) = read("weather", &v.to_string()) else { panic!() };
        assert_eq!(w.daily.len(), 7);
    }
    #[test]
    fn the_least_that_is_needed() {
        let p = places(r#"{"places":[{"name":"Canta Rana"}]}"#);
        assert_eq!(p, Places { places: vec![Place { name: "Canta Rana".into(), ..Place::default() }], ..Places::default() });
        assert!(matches!(read("cards", r#"{"cards":[{"title":"Air"}]}"#), Ok(Ui::Cards(_))));
        assert!(matches!(read("timeline", r#"{"steps":[{"title":"Plaza"}]}"#), Ok(Ui::Timeline(_))));
        assert_eq!(ask(r#"{"fields":[{"label":"Algo"}]}"#).send, "Responder");
    }
    #[test]
    fn odd_fields_are_left_out_never_invented() {
        let p = places(r#"{"title":"  ","places":[{"name":"A","lat":"-12,1","lon":-77,"rating":"4,5","reviews":-3,"category":"volcano","url":"http://x.com","image":"https://a@b.com/i","phone":123,"extra":{}},{"lat":1},{"name":"B","lat":95,"lon":2,"rating":7,"url":"javascript:alert(1)","image":"https://x.com/i.jpg"}]}"#);
        let (a, b) = (&p.places[0], &p.places[1]);
        assert_eq!((p.title, a.at, a.rating, a.reviews, a.category, a.url.clone(), a.image.clone(), a.phone.as_deref()), (None, Some((-12.1, -77.0)), Some(4.5), None, Some(Category::Other), None, None, Some("123")));
        assert_eq!((b.at, b.rating, b.url.clone(), b.image.as_deref()), (None, None, None, Some("https://x.com/i.jpg")));
        let c = match read("cards", r#"{"cards":[{"title":"x","facts":[["Peso","1 kg"],["solo"],[1,2],"no"]}]}"#).unwrap() { Ui::Cards(c) => c, _ => panic!() };
        assert_eq!(c.cards[0].facts, [("Peso".into(), "1 kg".into()), ("1".into(), "2".into())]);
    }
    #[test]
    fn at_most_two_dozen() {
        let many = serde_json::json!({"places": (0..40).map(|i| serde_json::json!({"name": format!("s{i}")})).collect::<Vec<_>>()});
        assert_eq!(places(&many.to_string()).places.len(), LIMIT);
    }
    #[test]
    fn half_or_broken_says_why() {
        for half in ["{\"places\":[{\"name\":\"A\"", "{no", "[1]", ""] { assert!(read("places", half).is_err(), "{half}"); }
        assert_eq!(read("places", "{}").unwrap_err(), "Falta «places».");
        assert_eq!(read("cards", r#"{"cards":[]}"#).unwrap_err(), "«cards» está vacío.");
        assert_eq!(read("timeline", r#"{"steps":[{"time":"9"}]}"#).unwrap_err(), "Ningún elemento de «steps» tiene «title».");
        assert!(read("ask", r#"{"fields":[{"label":"x","kind":"one"}]}"#).is_err() && read("ask", r#"{"fields":[{"label":"x","kind":"range","min":5,"max":5}]}"#).is_err());
    }
    #[test]
    fn a_question_is_said_in_one_line() {
        let a = ask(r#"{"fields":[{"id":"zona","label":"Zona","kind":"one","options":["Barranco","Miraflores"]},{"label":"Te gusta:","kind":"many","options":["Ceviche","Parrilla"]},{"label":"Hasta","kind":"range","min":20,"max":200,"step":10,"unit":"S/","value":83},{"label":"¿Algo más?","kind":"text"}],"send":"Buscar"}"#);
        assert_eq!(a.fields[2].value, Some(Said::Range(80.0)));
        let said = [Said::One(Some(0)), Said::Many(vec![0]), a.fields[2].start(), Said::Text(" terraza  ".into())];
        assert_eq!(a.compose(&said), "Zona: Barranco\nTe gusta: Ceviche\nHasta: S/ 80\n¿Algo más? terraza");
        assert_eq!(a.compose(&[Said::One(None), Said::Many(vec![]), Said::Range(100.0), Said::Text(String::new())]), "Hasta: S/ 100");
        let heard = a.heard(&a.compose(&said));
        assert_eq!(heard.iter().map(|(l, w)| (l.as_str(), w.as_str())).collect::<Vec<_>>(), [("Zona", "Barranco"), ("Te gusta", "Ceviche"), ("Hasta", "S/ 80"), ("¿Algo más?", "terraza")]);
        assert!(a.heard("Mejor en Miraflores. Zona: tranquila.").is_empty());
        let a = ask(r#"{"fields":[{"label":"x","options":["A",{"label":"B","detail":"la b"},"C"],"details":["la a","no",3]}]}"#);
        assert_eq!((a.fields[0].options.join(","), a.fields[0].details.join(",")), ("A,B,C".into(), "la a,la b,3".into()));
        assert_eq!((amount(2.5, Some("km")).as_str(), amount(3.0, None).as_str()), ("2,5 km", "3"));
    }
    #[test]
    fn what_the_card_says_is_not_said_again() {
        let card = |fields: &str| Item::note(&format!("Listo.\n\n```ask\n{{\"fields\":[{fields}]}}\n```"), false);
        let (zone, food) = (r#"{"label":"¿Dónde?","options":["Barranco","Miraflores"]}"#, r#"{"label":"Comida","kind":"many","options":["Ceviche","Parrilla"]}"#);
        let two = card(&format!("{zone},{food}"));
        let seen = |all: &[Item]| !touched(all, all.len() - 1);
        assert!(!seen(&[two.clone(), Item::mine("¿Dónde? Barranco\nComida: Ceviche, Parrilla")]));
        assert!(!seen(&[two.clone(), Item::mine("Comida: Parrilla")]), "la primera, omitida");
        // One alone, by hand in the card, and as it was sent before.
        for said in ["¿Dónde? En Surco, cerca del parque", "Barranco"] { assert!(!seen(&[card(zone), Item::mine(said)]), "{said}"); }
        assert!(!seen(&[card(food), Item::mine("Ceviche, Parrilla")]));
        // What was written in the field stays, and so does what no card is there to show.
        for said in ["mejor otro día", "ok"] { assert!(seen(&[card(zone), Item::mine(said)]) && seen(&[two.clone(), Item::mine(said)]), "{said}"); }
        assert!(seen(&[Item::mine("¿Dónde? Barranco")]) && seen(&[card(zone), Item::mine("espera"), Item::note("Vale", false), Item::mine("¿Dónde? Barranco")]));
        assert!(seen(&[card(zone), Item { files: vec!["a.png".into()], ..Item::mine("¿Dónde? Barranco") }]));
    }
    #[test]
    fn ways_and_calls() {
        let r = Region { lat: 1.0, lon: 2.0, lat_span: 0.5, lon_span: 0.5 };
        assert_eq!(chart_of(Some((1.0, 2.0)), Some(((3.0, 4.0), "A")), true, r, false), "maps://?saddr=1,2&daddr=3,4&dirflg=w");
        assert_eq!(chart_of(None, Some(((3.0, 4.0), "A B")), false, r, false), "maps://?ll=3,4&q=A%20B");
        assert_eq!(chart_of(None, None, false, r, false), "maps://?ll=1.00000,2.00000&spn=0.50000,0.50000");
        assert!((unmercator(mercator(-12.1)) + 12.1).abs() < 1e-9);
        assert_eq!(directions(Some((-12.1, -77.0)), "Canta Rana", None, true).unwrap(), "https://www.google.com/maps/dir/?api=1&destination=-12.1,-77");
        assert_eq!(directions(None, "A & B", Some("Génova 101"), false).unwrap(), "maps://?daddr=A%20%26%20B,%20G%C3%A9nova%20101&q=A%20%26%20B");
        assert_eq!(directions(None, "A", None, false), None);
        assert_eq!((call("+51 1 247-7274").as_deref(), call("pide")), (Some("tel:+5112477274"), None));
    }
    #[test]
    fn a_region_holds_every_point_in_its_shape() {
        let points = [(-12.148, -77.021), (-12.150, -77.025), (-12.140, -77.010)];
        let r = Region::around(&points, 2.0).unwrap();
        for p in points { let (x, y) = r.place(p); assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y), "{x} {y}"); }
        assert!((r.lon_span * r.lat.to_radians().cos() / r.lat_span - 2.0).abs() < 1e-6);
        // North is up.
        assert!(r.place(points[2]).1 < r.place(points[1]).1);
        assert!(Region::around(&[], 1.0).is_none() && Region::around(&points[..1], 1.0).unwrap().lat_span >= 0.006);
    }
}
