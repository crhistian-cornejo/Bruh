//! What a message is, told by rules of this computer: no model reads it and nothing leaves. Every rule looks for whole words, with
//! the links taken out first, and prefers to leave something loose rather than hide a person or something that is still needed.
use super::{Item, Kind, Source, any, digits, folded, people, phone, talk};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Why something is of its kind, to say it beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sign { Provider, Lure, Code, Alarm, Parcel, Paid, Promo, List, Machine }
impl Sign {
    pub fn words(self) -> &'static str {
        match self {
            Sign::Provider => t!("Tu correo lo marcó como spam"), Sign::Lure => t!("Pide algo raro y trae un enlace"), Sign::Code => t!("Código vencido"),
            Sign::Alarm => t!("Aviso de seguridad"), Sign::Parcel => t!("Seguimiento de envío"), Sign::Paid => t!("Recibo o factura"),
            Sign::Promo => t!("Publicidad"), Sign::List => t!("Lista de correo"), Sign::Machine => t!("Mensaje automático"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Found {
    pub group: Option<Kind>, pub sign: Option<Sign>,
    /// When it stops being of any use; zero, never.
    pub ends: f64,
    pub weight: u8,
}
fn found(kind: Kind, sign: Sign, weight: u8) -> Found { Found { group: Some(kind), sign: Some(sign), ends: 0.0, weight } }

// --- Words ---

/// Whether `text` says one of these, as whole words: «sale» is not in «salen», nor «oferta» in «ofertar».
fn says(text: &str, words: &[&str]) -> bool { words.iter().any(|w| whole(text, w)) }
fn whole(text: &str, word: &str) -> bool {
    // Chinese writes its words together: there every place is the edge of one.
    let joins = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() && c < '\u{2e80}');
    text.match_indices(word).any(|(at, _)| {
        !(joins(word.chars().next()) && joins(text[..at].chars().next_back())) && !(joins(word.chars().next_back()) && joins(text[at + word.len()..].chars().next()))
    })
}
/// An address with no `https://`, as the messages of phones write them.
static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:[a-z0-9-]+\.)+[a-z]{2,}/\S*").unwrap());
fn unlinked(text: &str) -> String {
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for link in talk::links(text) { out.push_str(&text[at..link.start]); out.push(' '); at = link.end; }
    out.push_str(&text[at..]);
    BARE.replace_all(&out, " ").into_owned()
}
/// As it is compared: with no links, no accents and one space between words.
fn plain(text: &str) -> String { folded(&unlinked(text)).split_whitespace().collect::<Vec<_>>().join(" ") }
/// Where the links lead: only the host, without its port. One with a user before the `@` keeps it, since that is a trick.
fn hosts(text: &str) -> Vec<String> {
    let links = talk::links(text);
    let mut out: Vec<String> = links.iter().map(|r| text[r.clone()].split_once("://").map_or("", |p| p.1).to_owned()).collect();
    out.extend(BARE.find_iter(text).filter(|m| !links.iter().any(|r| r.start <= m.start() && m.start() < r.end)).map(|m| m.as_str().to_owned()));
    out.iter().map(|l| l.split(['/', '?', '#']).next().unwrap_or("").to_lowercase()).map(|h| if h.contains('@') { h } else { h.split(':').next().unwrap_or("").to_owned() }).filter(|h| !h.is_empty()).collect()
}

/// Whether it asks something. A `?` inside a link is not a question.
pub fn question(text: &str) -> bool { unlinked(text).contains(['?', '¿', '？']) }

/// The tags of mail that say something of what it is, by the name Bruh gives them. Those the user made say nothing here.
pub fn label(raw: &str) -> Option<&'static str> {
    Some(match raw.trim().to_ascii_uppercase().as_str() {
        "CATEGORY_PROMOTIONS" => "promotions", "CATEGORY_SOCIAL" => "social", "CATEGORY_UPDATES" => "updates", "CATEGORY_FORUMS" => "forums", "CATEGORY_PERSONAL" => "personal",
        "SPAM" => "spam", "JUNK" | "JUNK EMAIL" | "JUNKEMAIL" => "junk",
        _ => return None,
    })
}
/// It may come with its own name or already with Bruh's.
pub(super) fn tagged(item: &Item, name: &str) -> bool { item.labels.iter().any(|l| l == name || label(l) == Some(name)) }

// --- Who ---

const ROBOTS: [&str; 34] = ["noreply", "donotreply", "notification", "notifications", "notificacion", "notificaciones", "notify", "mailer", "daemon", "postmaster", "bounce", "bounces", "newsletter", "newsletters", "news", "boletin", "boletines", "digest", "marketing", "promo", "promos", "promociones", "ofertas", "billing", "receipt", "receipts", "invoice", "invoices", "facturacion", "alert", "alerts", "alertas", "updates", "automated"];
const NEWS: [&str; 11] = ["newsletter", "newsletters", "news", "boletin", "boletines", "digest", "marketing", "promo", "promos", "promociones", "ofertas"];
const BILLS: [&str; 6] = ["billing", "receipt", "receipts", "invoice", "invoices", "facturacion"];
/// The words an address is made of: what goes before the `@`, and the names before those of the domain itself.
fn parts(address: &str) -> Vec<String> {
    let address = folded(address.trim().trim_matches(['<', '>']));
    let Some((name, domain)) = address.rsplit_once('@') else { return vec![] };
    let labels: Vec<&str> = domain.split('.').collect();
    let name = name.split('+').next().unwrap_or(name);
    [name].into_iter().chain(labels[..labels.len().saturating_sub(2)].iter().copied()).flat_map(|p| p.split(|c: char| !c.is_alphanumeric())).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}
/// An address nobody reads. `info@` and `hello@` are not: there is somebody behind who can be answered.
pub fn robot(address: &str) -> bool {
    let run = parts(address).concat();
    any(&run, &["noreply", "donotreply", "norespond", "noresponder"]) || of(address, &ROBOTS)
}
fn of(address: &str, words: &[&str]) -> bool { parts(address).iter().any(|p| words.contains(&p.as_str())) }

/// Its subject says that it is an answer, or that somebody passed it on.
fn reply(item: &Item) -> bool { let s = folded(&item.subject); ["re:", "rv:", "fw:", "fwd:", "aw:", "res:", "回复:", "答复:"].iter().any(|p| s.trim_start().starts_with(p)) }
/// Its foot offers to leave the list. Said also at its head it is what the message is about, as somebody who asks to cancel.
fn leaves(item: &Item) -> bool {
    const OUT: [&str; 12] = ["unsubscribe", "darse de baja", "darte de baja", "date de baja", "cancelar la suscripcion", "cancelar suscripcion", "cancelar tu suscripcion", "email preferences", "manage preferences", "gestionar preferencias", "administrar preferencias", "opt out"];
    // The groups people write to put it at the foot of what a person wrote.
    const GROUPS: [&str; 3] = ["subscribed to the google groups", "suscrito al grupo", "suscrito a un grupo"];
    // Whoever asks to leave, which only a person does.
    const WANTS: [&str; 12] = ["darme de baja", "darnos de baja", "quiero cancelar", "queremos cancelar", "quisiera cancelar", "deseo cancelar", "necesito cancelar", "puedo cancelar", "podrian cancelar", "want to unsubscribe", "want to cancel", "please unsubscribe me"];
    // What is quoted is of another message.
    let body = plain(&item.body.lines().filter(|l| !l.trim_start().starts_with('>')).collect::<Vec<_>>().join("\n"));
    says(&body, &OUT) && !says(&body, &GROUPS) && !says(&body, &WANTS) && !says(&plain(&format!("{} {}", item.subject, item.detail)), &OUT)
}
const AUTOMATIC: [&str; 14] = ["no respondas a este", "no responder a este", "no responda a este", "no respondas este", "no responda este", "do not reply to this", "please do not reply", "mensaje automatico", "correo automatico", "automated message", "automatic message", "this is an automated", "responde baja", "reply stop"];

/// What is known of the sender apart from the message.
#[derive(Clone, Copy, Default)]
pub(super) struct Ties {
    /// Among the contacts of the user.
    pub known: bool,
    /// Surely nobody the user has dealt with.
    pub strange: bool,
}
fn ties(item: &Item) -> Ties {
    let known = !item.address.is_empty() && people::called(&item.address).is_some();
    Ties { known, strange: !known && (item.stranger || item.source == Source::Mail && item.address.contains('@') && people::ready()) }
}

/// Written by a machine or a list, not by a person who waits.
pub fn machine(item: &Item) -> bool { machine_as(item, ties(item)) }
fn machine_as(item: &Item, ties: Ties) -> bool {
    match item.source {
        Source::Agents => false,
        Source::Mail => {
            if item.bot || robot(&item.address) { return true; }
            // Somebody of the user's, an answer, what their mail calls personal and what waits for an answer are never a list.
            if ties.known || reply(item) || item.asks || tagged(item, "personal") { return false; }
            item.list || ["promotions", "social", "forums"].iter().any(|l| tagged(item, l)) || leaves(item) || says(&plain(&item.body), &AUTOMATIC)
        }
        Source::Slack => {
            let who = folded(&item.who);
            // «Talbot» is somebody; «DeployBot», «deploy-bot» and «Deploy bot» are not.
            item.bot || whole(&who, "bot") || item.who.trim_end().ends_with("Bot") || who.ends_with(" app") || says(&who, &["github", "linear", "jira", "sentry", "google calendar", "zapier", "slackbot", "dependabot"])
        }
        // Short codes and names instead of numbers are how companies send SMS.
        Source::IMessage | Source::WhatsApp => !item.many && item.place.is_empty() && !item.address.is_empty() && !item.address.contains('@') && (!phone(&item.address) || digits(&item.address) < 7),
    }
}

// --- What ---

const DAY: f64 = 86400.0;
/// How far back from the last one the messages of a chat still say what it is.
const RECENT: f64 = DAY;

const STRONG_CODE: [&str; 31] = ["codigo de verificacion", "codigo de acceso", "codigo de seguridad", "codigo de autenticacion", "codigo de autorizacion", "codigo de un solo uso", "codigo de inicio de sesion", "codigo para iniciar sesion", "codigo de ingreso", "codigo temporal", "codigo unico", "codigo sms", "clave dinamica", "clave digital", "clave temporal", "clave de un solo uso", "token digital", "otp", "2fa", "verification code", "security code", "authentication code", "access code", "login code", "log in code", "sign-in code", "sign in code", "one-time", "one time password", "passcode", "验证码"];
const WEAK_CODE: [&str; 6] = ["codigo", "code", "clave", "pin", "token", "contrasena temporal"];
/// Codes that are not to enter somewhere: they do not expire in minutes, and some are needed for days.
const NOT_CODE: [&str; 44] = ["codigo postal", "codigo promocional", "codigo promo", "codigo de promocion", "codigo de descuento", "codigo descuento", "codigo de cupon", "cupon", "codigo de regalo", "codigo de referido", "codigo de invitacion", "codigo de pedido", "codigo de compra", "codigo de seguimiento", "codigo de rastreo", "codigo de recojo", "codigo de recogida", "codigo de retiro", "codigo de entrega", "codigo de reserva", "codigo de reservacion", "codigo de cliente", "codigo de operacion", "codigo de pago", "codigo de barras", "codigo qr", "codigo de error", "codigo fuente", "codigo de vestimenta", "codigo de conducta", "zip code", "postal code", "area code", "promo code", "discount code", "coupon code", "gift code", "referral code", "tracking code", "booking code", "pickup code", "error code", "source code", "qr code"];
/// How a code is handed over. «Código» alone is also said of a shift at the doctor's, a flight or a line of a program.
const GIVEN: [&str; 24] = ["tu codigo", "su codigo", "tu clave", "su clave", "tu pin", "su pin", "tu token", "codigo es", "codigo:", "clave es", "clave:", "pin:", "pin es", "your code", "your pin", "code is", "code:", "pin is", "para entrar", "para ingresar", "para iniciar", "to sign in", "to log in", "no lo compartas"];
const ELSEWHERE: [&str; 14] = ["reserva", "reservacion", "reservation", "booking", "vuelo", "flight", "check-in", "turno", "cita", "appointment", "entradas", "pedido", "order", "operacion"];
const EXPIRES: [&str; 19] = ["valido", "valida", "validez", "vence", "vencera", "expira", "expirara", "caduca", "caducara", "vigente", "vigencia", "dura", "valid", "expires", "expire", "within", "dentro de", "en los proximos", "tienes"];
/// Money, the end of a card or of an account and the numbers of things: figures, but not a code.
static NOT_FIGURES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?x)
    (?: (?:\bs/\.?|\$|€|£|\b(?:usd|eur|pen|mxn|cop|clp|ars)) \s* \d[\d.,]* )
    | (?: \d[\d.,]* \s* (?:€|\$|usd|eur|pen|soles|dolares|euros|pesos|dollars|%|km|puntos|points)(?:\b|\s|$) )
    | (?: \d+ [.,:/] \d [\d.,:/]* )
    | (?: (?:termina(?:da|do)?\ en|terminacion|finaliza(?:da|do)?\ en|ending\ in|ending\ with|ends\ in|ending) \s* [*x.•]* \s* \d+ )
    | (?: \b(?:tarjeta|cuenta|card|account) \s* [*x.•]* \s* \d+ )
    | (?: [*•]{2,} \s* \d+ ) | (?: \# \s* \d+ ) | (?: \bx{2,}\d+ ) | (?: \+ \d[\d\ -]{6,} )").unwrap());
/// From four to eight figures, whole or in two halves, with the letter some put before («G-123456»).
static FIGURES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:[a-z]{1,3}-)?(\d{3}[ -]\d{3}|\d{4}[ -]\d{4}|\d{4,8})(?-u:\b)").unwrap());
static TERM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{1,4}|un|una|one|an) ?(min|mins|minuto|minutos|minute|minutes|h|hr|hrs|hora|horas|hour|hours)\b").unwrap());

/// How many seconds a code to enter somewhere is good for, when the text gives one. Never less than a quarter of an hour, which
/// is what it takes to look for it, nor more than a day.
fn code(text: &str) -> Option<f64> {
    let strong = says(text, &STRONG_CODE);
    let handed = || says(text, &WEAK_CODE) && (says(text, &GIVEN) || says(text, &EXPIRES)) && !says(text, &NOT_CODE) && !says(text, &ELSEWHERE);
    if !strong && !handed() { return None; }
    let clear = NOT_FIGURES.replace_all(text, " ¤ ");
    let near = |at: usize, end: usize| WEAK_CODE.iter().any(|w| clear.match_indices(w).any(|(p, _)| p.abs_diff(end) <= 45 || (p + w.len()).abs_diff(at) <= 45));
    let there = FIGURES.captures_iter(&clear).any(|c| {
        let (all, figures) = (c.get(0).unwrap(), &c[1]);
        // What looks like a year is only a code when it is given as one: «es 2024», «code: 2024».
        let before = clear[..all.start()].trim_end();
        let year = figures.len() == 4 && (figures.starts_with("19") || figures.starts_with("20")) && ![":", "=", " es", " is"].iter().any(|e| before.ends_with(e));
        (strong || near(all.start(), all.end())) && !year
    });
    if !there { return None; }
    let term = if !says(text, &EXPIRES) { 0.0 } else {
        TERM.captures_iter(text).map(|c| c[1].parse::<f64>().unwrap_or(1.0) * if c[2].starts_with('h') { 3600.0 } else { 60.0 }).fold(0.0, f64::max)
    };
    Some(term.clamp(900.0, DAY))
}

/// Something happened to an account that only its owner can say was right.
const ALARM: [&str; 48] = ["alerta de seguridad", "aviso de seguridad", "security alert", "security notice", "security warning", "nuevo inicio de sesion", "inicio de sesion nuevo", "inicio de sesion desde un", "inicio de sesion sospechoso", "intento de inicio de sesion", "nuevo acceso", "acceso no reconocido", "acceso sospechoso", "nuevo dispositivo", "actividad sospechosa", "actividad inusual", "unusual activity", "suspicious activity", "unusual sign-in", "suspicious sign-in", "new sign-in", "new sign in", "new login", "new device", "sign-in attempt", "login attempt", "contrasena cambiada", "cambiaste tu contrasena", "se cambio tu contrasena", "se cambio la contrasena", "tu contrasena ha cambiado", "tu contrasena se cambio", "tu contrasena fue cambiada", "password changed", "password was changed", "password has been changed", "operacion no reconocida", "compra no reconocida", "cargo no reconocido", "operacion sospechosa", "tarjeta bloqueada", "cuenta bloqueada", "cuenta suspendida", "bloqueamos tu", "account locked", "account suspended", "account has been locked", "account has been suspended"];
/// It ends soon, or a payment did not go through.
const NOW_DUE: [&str; 13] = ["vence hoy", "vence manana", "caduca hoy", "caduca manana", "expira hoy", "expira manana", "expires today", "expires tomorrow", "due today", "due tomorrow", "past due", "ultimo aviso", "final notice"];
const DUE: [&str; 12] = ["vence el", "vence en", "vencera", "vencido", "vencida", "caduca el", "caduca en", "caducara", "expires in", "expires on", "will expire", "corte de servicio"];
const FAILED: [&str; 13] = ["pago fue rechazado", "pago fallo", "payment due", "is due", "pago fallido", "pago rechazado", "pago no procesado", "payment failed", "payment declined", "payment was declined", "no pudimos procesar", "could not process", "couldn't process"];

const THINGS: [&str; 12] = ["paquete", "pedido", "envio", "compra", "orden", "encomienda", "order", "package", "parcel", "shipment", "entrega", "reparto"];
const MOVES: [&str; 45] = ["en camino", "en reparto", "en ruta", "en transito", "entregado", "entregada", "entregamos", "llega hoy", "llega manana", "llegara", "llego", "ha sido enviado", "ha sido enviada", "fue enviado", "fue enviada", "enviado", "enviada", "hemos enviado", "enviamos tu", "ha salido", "salio", "despachado", "despachada", "listo para recoger", "lista para recoger", "listo para recojo", "listo para retirar", "recoger", "en aduana", "retenido", "out for delivery", "on its way", "on the way", "delivered", "shipped", "has shipped", "is arriving", "arriving", "arrives", "arrived", "ready for pickup", "ready to pick up", "in transit", "reprogramada", "reprogramado"];
const TRACKED: [&str; 14] = ["numero de seguimiento", "codigo de seguimiento", "codigo de rastreo", "tracking number", "tracking code", "track your package", "track your order", "codigo de recojo", "codigo de recogida", "codigo de retiro", "pickup code", "seguimiento de tu", "sigue tu pedido", "sigue tu envio"];
/// Wanted at the door today.
const COMES: [&str; 12] = ["en reparto", "llega hoy", "listo para recoger", "lista para recoger", "listo para recojo", "listo para retirar", "recoger", "retenido", "en aduana", "out for delivery", "ready for pickup", "ready to pick up"];
const YOURS: [&str; 10] = ["tu pedido", "tu paquete", "tu envio", "tu compra", "tu orden", "su pedido", "su paquete", "su envio", "your order", "your package"];

const PAID: [&str; 42] = ["compra aprobada", "compra realizada", "compra exitosa", "compra por", "realizaste una compra", "realizaste un consumo", "consumo de", "consumo por", "recibo", "factura", "boleta", "comprobante", "pago recibido", "pago confirmado", "pago exitoso", "pago realizado", "recibimos tu pago", "constancia de pago", "constancia de transferencia", "confirmacion de pago", "confirmacion de compra", "gracias por tu compra", "reembolso", "consumo con tu", "transferencia recibida", "transferencia realizada", "transferencia exitosa", "pedido confirmado", "confirmacion de pedido", "confirmacion de tu pedido", "receipt", "invoice", "refund", "payment received", "payment confirmation", "payment confirmed", "payment successful", "thanks for your purchase", "thank you for your order", "thank you for your purchase", "order confirmation", "order confirmed"];
/// The purchase is done, though it says how much was saved.
const DONE: [&str; 10] = ["aprobada", "aprobado", "realizada", "realizado", "exitosa", "exitoso", "procesada", "procesado", "recibido", "con tu tarjeta"];
/// Said by shops when they charge and also when they sell.
const MAYBE_PAID: [&str; 14] = ["tu pedido", "pedido #", "pedido n", "compra en", "tu pago", "pago de", "tu compra", "your order", "order #", "your purchase", "payment", "consumo", "cargo de", "cobro"];

const PROMO: [&str; 24] = ["% off", "% de descuento", "% descuento", "% dto", "% menos", "rebajas", "black friday", "cyber monday", "cyber wow", "cyber day", "cyber days", "2x1", "3x2", "envio gratis", "free shipping", "codigo promocional", "codigo de descuento", "promo code", "hasta agotar stock", "compra ahora", "shop now", "buy now", "save up to", "limited time"];
/// They sell when they open the message, when there are two, or when it came by a list. Alone in the middle of a sentence, a bank
/// or a friend's comment says them too.
const MAYBE_PROMO: [&str; 28] = ["descuento", "descuentos", "dcto", "oferta", "ofertas", "promo", "promos", "promocion", "promociones", "rebaja", "liquidacion", "cupon", "cupones", "coupon", "discount", "aprovecha", "ahorra", "solo hoy", "ultimas horas", "ultimos dias", "sale", "deal", "deals", "exclusivo", "exclusiva", "gratis", "no te lo pierdas", "last chance"];
/// Of those, the ones that by themselves are enough at the start or by a list.
const SELLS: usize = 15;
/// The same words said of something that is not an advertisement.
const NOT_PROMO: [&str; 38] = ["descuento aplicado", "se aplico un descuento", "cupon de pago", "tu promocion", "liquidacion mensual", "liquidacion de tarjeta", "liquidacion de tu", "oferta recibida", "recibiste una oferta", "nueva oferta por tu", "new offer on your", "descuento por planilla", "descuento en tu boleta", "descuento por pronto pago", "nota de credito", "oferta de trabajo", "ofertas de trabajo", "oferta de empleo", "ofertas de empleo", "oferta laboral", "ofertas laborales", "carta oferta", "oferta formal", "oferta economica", "oferta academica", "oferta publica", "oferta y demanda", "tu oferta", "job offer", "job offers", "offer letter", "your offer", "promocion interna", "promocion de curso", "liquidacion de haberes", "liquidacion de beneficios", "liquidacion de sueldo", "liquidacion de gastos"];
/// «-30 %», «hasta 50%»: a percentage that takes away, not one that measures.
static CUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\s(])(?:-\s?|hasta (?:un |el )?|up to )\d{1,2} ?%").unwrap());
/// How much it sells: nothing at zero. `massive`, that it came by a list.
fn promo(text: &str, massive: bool) -> usize {
    if says(text, &NOT_PROMO) { return 0; }
    let sure = PROMO.iter().filter(|w| whole(text, w)).count() + usize::from(CUT.is_match(text));
    let maybe = MAYBE_PROMO.iter().filter(|w| whole(text, w)).count();
    let first = text.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or("");
    let enough = maybe > 1 || MAYBE_PROMO[..SELLS].iter().any(|w| *w == first || massive && whole(text, w));
    if sure > 0 || enough { sure + maybe } else { 0 }
}
const LETTERS: [&str; 10] = ["newsletter", "boletin", "digest", "weekly", "resumen semanal", "resumen de la semana", "novedades", "edicion semanal", "roundup", "lecturas de la semana"];

const BAIT: [&str; 52] = ["has ganado", "ganaste", "eres el ganador", "eres la ganadora", "fuiste seleccionado", "has sido seleccionado", "reclama tu", "reclama ahora", "premio", "sera bloqueada", "sera suspendida", "cuenta bloqueada", "cuenta suspendida", "cuenta ha sido bloqueada", "cuenta ha sido suspendida", "tarjeta bloqueada", "evita el bloqueo", "verifica tu cuenta", "verifica tus datos", "verifica tu identidad", "actualiza tus datos", "confirma tus datos", "confirma tu cuenta", "paquete retenido", "paquete esta retenido", "no se pudo entregar", "no pudimos entregar", "tasa de aduana", "gastos de aduana", "direccion incorrecta", "trabajo desde casa", "gana dinero", "ingresos extra", "herencia", "inversion garantizada", "bitcoin", "criptomonedas", "multa pendiente", "you have won", "you won", "claim your", "verify your account", "verify your identity", "account suspended", "account locked", "account has been", "update your payment", "unpaid toll", "package is on hold", "could not be delivered", "work from home", "gift card"];
const SHORT: [&str; 14] = ["bit.ly", "tinyurl.com", "cutt.ly", "t.ly", "is.gd", "rb.gy", "goo.su", "goo.gl", "ow.ly", "shorturl.at", "shorturl.gg", "tiny.cc", "s.id", "acortar.link"];
const CHEAP: [&str; 16] = ["top", "xyz", "click", "icu", "cyou", "vip", "sbs", "cfd", "buzz", "rest", "bond", "lol", "zip", "mov", "quest", "monster"];
const BRANDS: [&str; 26] = ["paypal", "netflix", "amazon", "apple", "icloud", "google", "microsoft", "facebook", "instagram", "whatsapp", "bbva", "bcp", "interbank", "scotiabank", "santander", "caixabank", "yape", "plin", "correos", "serpost", "dhl", "fedex", "ups", "usps", "sunat", "binance"];
/// Where nobody honest sends anybody who has something of theirs at stake.
fn shady(host: &str) -> bool {
    if host.contains('@') || host.contains("xn--") || host.parse::<std::net::Ipv4Addr>().is_ok() { return true; }
    let host = host.strip_prefix("www.").unwrap_or(host);
    let labels: Vec<&str> = host.split('.').collect();
    if SHORT.contains(&host) || labels.last().is_some_and(|l| CHEAP.contains(l)) { return true; }
    // «bcp-seguro.com»: a brand with something stuck to it. The brand's own domain is its name alone.
    labels[..labels.len().saturating_sub(1)].iter().any(|l| l.contains('-') && l.split('-').any(|p| BRANDS.contains(&p)))
        // «paypal.com.cuenta.info»: the brand before a domain of somebody else.
        || labels.len() > 3 && labels.windows(2).take(labels.len() - 3).any(|w| BRANDS.contains(&w[0]) && w[1] == "com")
}
fn lure(raw: &str, text: &str) -> bool { says(text, &BAIT) && hosts(raw).iter().any(|h| shady(h)) }

// --- All together ---

/// One thing that was said: as it came, and as it is compared. `head` is what names it; `all`, with its body.
struct Said { raw: String, head: String, all: String, date: f64 }
/// What there is to look at: a mail or a message of Slack is one; of a chat, what the others said the last day it spoke.
fn said(item: &Item) -> Vec<Said> {
    let one = |raw: String, head: &str, date: f64| Said { head: plain(head), all: plain(&raw), raw, date };
    let theirs = |m: &&talk::Message| !m.mine && !m.note && !m.text.trim().is_empty();
    if let Some(last) = item.talk.iter().rev().find(theirs) {
        return item.talk.iter().filter(theirs).filter(|m| last.date - m.date <= RECENT).map(|m| one(m.text.clone(), &m.text, m.date)).collect();
    }
    // With a conversation and no words of theirs, its line is Bruh's or the user's own: it says nothing of who writes.
    if !item.talk.is_empty() { return vec![]; }
    let head = format!("{}\n{}", item.subject, item.detail);
    vec![one(format!("{head}\n{}", item.body), &head, item.date)]
}
/// The group of an item, why, until when it is of use, and its weight. Those of the agents are told by the desk.
pub fn read(item: &Item) -> Found { read_as(item, ties(item)) }
pub(super) fn read_as(item: &Item, ties: Ties) -> Found {
    if item.source == Source::Agents { return Found { group: item.group, sign: item.sign, ends: item.ends, weight: item.weight }; }
    let said = said(item);
    let mut out = automatic(item, &said, ties).unwrap_or_else(|| person(item, &said));
    // What waits for nothing is never urgent.
    if item.past { out.weight = out.weight.min(2); }
    out
}
fn person(item: &Item, said: &[Said]) -> Found {
    if item.source == Source::Mail && item.read && !item.asks { return Found { group: Some(Kind::Seen), ..Found::default() }; }
    let urgent = said.iter().any(|s| says(&s.head, &["urgente", "urgent", "asap", "hoy mismo", "cuanto antes"]));
    // In a chat `asks` already looked at everything since the last answer, and its line may be of the user's.
    let asks = item.asks || item.talk.is_empty() && question(&format!("{}\n{}", item.subject, item.detail));
    Found { weight: if asks || urgent { 3 } else { 2 }, ..Found::default() }
}
fn automatic(item: &Item, said: &[Said], ties: Ties) -> Option<Found> {
    let mail = item.source == Source::Mail;
    // What several say is of people.
    if item.many || item.source.local() && !item.place.is_empty() { return None; }
    if mail && !ties.known && (tagged(item, "spam") || tagged(item, "junk")) { return Some(found(Kind::Junk, Sign::Provider, 0)); }
    let machine = machine_as(item, ties);
    // Only of who cannot be told from a stranger is a trap believed: a contact never ends in the junk.
    let shown = ties.strange || machine || mail && item.address.rsplit_once('@').is_some_and(|a| shady(&a.1.to_lowercase()));
    let Some(last) = said.last() else { return machine.then(|| found(Kind::Notices, Sign::Machine, 1)) };
    if item.source != Source::Slack && !ties.known && shown && !(mail && reply(item)) && lure(&last.raw, &last.all) { return Some(found(Kind::Junk, Sign::Lure, 0)); }
    let coded = |s: &Said| code(&s.all).map(|good| Found { ends: s.date + good, ..found(Kind::Codes, Sign::Code, 3) });
    if !machine {
        // A number nobody knows: only what no person would write.
        if mail || item.source == Source::Slack || !ties.strange { return None; }
        let sells = promo(&last.all, false);
        return coded(last).or_else(|| (sells > 0 && says(&last.all, &AUTOMATIC) || sells > 1 && !hosts(&last.raw).is_empty()).then(|| found(Kind::Offers, Sign::Promo, 0)));
    }
    let news = mail && (of(&item.address, &NEWS) || tagged(item, "forums") || says(&folded(&item.who), &LETTERS));
    let massive = mail && (news || item.list || tagged(item, "promotions") || leaves(item));
    let sold = |s: &Said| item.source != Source::Slack && promo(&s.head, massive) > 0;
    // Before a code: of the two, it is the one that cannot be missed.
    if !news && !tagged(item, "promotions") && said.iter().any(|s| says(&s.head, &ALARM) && !sold(s)) { return Some(found(Kind::Notices, Sign::Alarm, 3)); }
    let what = one(item, last, news, sold(last));
    // One code among the last ones is still good, though something that asks for nothing came after.
    let quiet = matches!(what.sign, Some(Sign::Promo | Sign::List | Sign::Machine));
    Some(coded(last).or_else(|| if quiet && what.weight < 3 { said.iter().rev().filter_map(coded).find(|c| c.ends > last.date) } else { None }).unwrap_or(what))
}
/// What a machine said, when it is neither a trap, nor an alarm, nor a code.
fn one(item: &Item, said: &Said, news: bool, sold: bool) -> Found {
    let head = said.head.as_str();
    let yours = says(head, &YOURS);
    if (says(head, &TRACKED) || says(head, &THINGS) && says(head, &MOVES)) && (!sold || yours) { return found(Kind::Parcels, Sign::Parcel, if says(head, &COMES) { 2 } else { 1 }); }
    if says(head, &PAID) || item.source == Source::Mail && of(&item.address, &BILLS) || says(head, &MAYBE_PAID) && (!sold || says(head, &DONE)) { return found(Kind::Receipts, Sign::Paid, if says(head, &NOW_DUE) || says(head, &FAILED) { 3 } else { 1 }); }
    // What the mail calls a promotion is one when it also sells; if not, it is only a letter.
    if sold || tagged(item, "promotions") && promo(&said.all, true) > 0 { return found(Kind::Offers, Sign::Promo, 0); }
    let listed = item.source == Source::Mail && (tagged(item, "promotions") || !tagged(item, "updates") && !tagged(item, "social") && !robot(&item.address) && (item.list || leaves(item)));
    if news || listed || item.source != Source::Slack && says(head, &LETTERS) { return found(Kind::Newsletters, Sign::List, 0); }
    found(Kind::Notices, Sign::Machine, if says(head, &NOW_DUE) || says(head, &DUE) || says(head, &FAILED) { 3 } else { 1 })
}
/// Whether all that the others said in a chat were codes. What is not a chat has only what it says.
pub(super) fn only_codes(item: &Item) -> bool { item.talk.iter().filter(|m| !m.mine).all(|m| code(&plain(&m.text)).is_some()) }
