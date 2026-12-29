//! The stop before something that cannot be taken back: buying, publishing, sending, deleting, accepting. It is decided with what is
//! really under the pointer or has the keyboard, not with what the model says it is about to do.
use bruh_hands::{discretion, sight::fold};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// What the user is asked about.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// Money does not come back.
    pub pays: bool,
    /// The words of the button, or none when nobody can tell what it is.
    pub what: String,
    /// The site, the page and the amounts in sight.
    pub place: String,
}
macro_rules! rule {
    ($name:ident, $text:expr) => { static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("the rule is written here")); };
}
// Beside the words of the hands: what is done in the web, also in other languages.
rule!(DOES, r"\b(respond\w*|reply|comentar|comment|tuite\w*|twitt?e\w*|poste\w*|repost\w*|retweet|subir|upload|pujar|apostar|contratar|solicitar|apply|inscri\w*|registr\w*|sign ?up|crear cuenta|create account|finaliz\w*|tramitar|place|complete|realizar|publicar|publier|envoyer|supprimer|accepter|senden|veroffentlichen|loschen|akzeptieren|postar|excluir|aceitar|pubblica\w*|invia|elimina)\b|发布|发送|提交|删除|同意|确认|送信|投稿|削除");
rule!(PAYS, r"\b(payments?|pagos?|pagar|donar|donate|pujar|place (a )?bid|apostar|bet now|contratar|acheter|payer|commander|kaufen|bezahlen|bestellen|acquista|paga|finalizar compra|tramitar pedido|place order|recargar|top ?up)\b|购买|支付|订购|下单|付款|購入|注文|支払");
// What a form that is sent to a server may say on its button without asking.
rule!(PLAIN, r"^(siguiente|next|continuar|continue|buscar|search|filtrar|filter|aplicar filtros|apply filters|ir|go|ver|view|show|mostrar|atras|back|volver|cancelar|cancel|cerrar|close|rechazar( todo| todas)?|reject( all)?|decline|iniciar sesion|entrar|acceder|log ?in|sign ?in|ingresar)$");

fn text<'a>(aim: &'a Value, name: &str) -> &'a str { aim[name].as_str().unwrap_or("").trim() }
fn is(aim: &Value, name: &str) -> bool { aim[name] == true }
/// `likeThis` and `like-this` are words too.
fn spaced(hint: &str) -> String {
    let mut out = String::with_capacity(hint.len() + 8);
    let mut low = false;
    for c in hint.chars() {
        if c.is_uppercase() && low { out.push(' '); }
        low = c.is_lowercase();
        out.push(if c.is_alphanumeric() { c } else { ' ' });
    }
    out
}
pub fn pays(words: &str) -> bool { discretion::pays(words) || PAYS.is_match(&fold(words)) }
fn does(words: &str) -> bool { discretion::weighty(words) || pays(words) || DOES.is_match(&fold(words)) }

fn stop(aim: &Value, what: &str, pays: bool) -> Option<Stop> {
    let url = text(aim, "url");
    let host = url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("");
    let money = aim["money"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    let place = [host, text(aim, "title"), money.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
    Some(Stop { pays, what: what.chars().take(90).collect(), place })
}
/// Pressing what is under the pointer.
pub fn click(aim: &Value) -> Option<Stop> {
    let (tag, kind, role) = (text(aim, "tag"), text(aim, "type"), text(aim, "role"));
    // What is inside of these cannot be read: a payment is often one of them.
    if ["iframe", "canvas", "embed", "object"].contains(&tag) { return stop(aim, "", is(aim, "card")); }
    let presses = ["submit", "button", "image", "reset"].contains(&kind);
    if is(aim, "editable") || ["textarea", "select", "option"].contains(&tag) || tag == "input" && !presses || ["textbox", "searchbox", "combobox", "tab"].contains(&role) { return None; }
    let (name, seen, hint) = (text(aim, "name"), text(aim, "seen"), spaced(text(aim, "hint")));
    let words = format!("{name} {seen}");
    let (words, what) = if words.trim().is_empty() { (hint.trim().to_owned(), hint.trim()) } else { (words, if name.is_empty() { seen } else { name }) };
    if words.is_empty() { return if is(aim, "acts") { stop(aim, "", is(aim, "card")) } else { None }; }
    // A link that only goes to another page: its words count when they are those of a button and not a headline.
    let goes = tag == "a" && role != "button" && text(aim, "href").starts_with("http") && !text(aim, "href").contains('#');
    if goes && words.split_whitespace().count() > 8 { return None; }
    // A whole block of text is not a button.
    if !is(aim, "acts") && what.chars().count() > 60 { return None; }
    let sends = kind == "submit" || kind == "image";
    if does(&words) { return stop(aim, what, pays(&words) || sends && is(aim, "card")); }
    if sends && is(aim, "card") { return stop(aim, what, true); }
    // Somebody else's server is written to, and its button does not say what for.
    if sends && is(aim, "post") && !is(aim, "search") && !PLAIN.is_match(fold(what).trim()) { return stop(aim, what, false); }
    None
}
/// A key where the keyboard is. Only these two press something.
pub fn key(aim: &Value, key: &str) -> Option<Stop> {
    let (tag, kind, role) = (text(aim, "tag"), text(aim, "type"), text(aim, "role"));
    let button = ["a", "button", "summary"].contains(&tag) || ["button", "link", "menuitem", "switch"].contains(&role) || tag == "input" && ["submit", "button", "image", "reset"].contains(&kind);
    match key {
        "space" => if button || tag == "iframe" { click(aim) } else { None },
        "Return" => {
            if tag.is_empty() { return None; }
            if button || tag == "iframe" { return click(aim); }
            if is(aim, "search") || tag == "select" { return None; }
            // A new line or a message that leaves: from outside they are the same.
            if is(aim, "editable") || tag == "textarea" { return stop(aim, text(aim, "name"), false); }
            let Some(send) = aim["submits"].as_str().map(str::trim).filter(|s| !s.is_empty()) else { return stop(aim, text(aim, "name"), is(aim, "card")) };
            if is(aim, "card") || does(send) || is(aim, "post") && !PLAIN.is_match(fold(send).trim()) { return stop(aim, send, is(aim, "card") || pays(send)); }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn with(base: Value, more: Value) -> Value {
        let mut all = json!({"url": "https://tienda.pe/pago?x=1", "title": "Tu pedido", "money": ["S/ 129.90"], "acts": true});
        for part in [base, more] { for (k, v) in part.as_object().unwrap() { all[k] = v.clone(); } }
        all
    }
    fn button(name: &str) -> Value { with(json!({"tag": "button", "type": "submit", "name": name, "seen": name}), json!({})) }
    #[test]
    fn what_buys_or_publishes_is_asked() {
        for name in ["Comprar ahora", "Pagar S/ 129.90", "Realizar pedido", "Place your order", "Donar", "Continue to payment", "Acheter", "立即购买", "Jetzt kaufen"] { assert!(click(&button(name)).unwrap().pays, "{name}"); }
        for name in ["Publicar", "Enviar", "Post", "Tuitear", "Responder", "Eliminar cuenta", "Aceptar", "Subir vídeo", "Crear cuenta", "Veröffentlichen", "发布"] { let s = click(&button(name)); assert!(s.as_ref().is_some_and(|s| !s.pays), "{name} {s:?}"); }
        assert_eq!(click(&button("Pagar")).unwrap().place, "tienda.pe\nTu pedido\nS/ 129.90");
    }
    #[test]
    fn looking_around_is_not() {
        for name in ["Siguiente", "Buscar", "Filtrar", "Rechazar todo", "Ver más", "Cerrar"] { assert_eq!(click(&button(name)), None, "{name}"); }
        let field = with(json!({"tag": "input", "type": "text", "name": "Mensaje para enviar"}), json!({}));
        assert_eq!(click(&field), None);
        let news = with(json!({"tag": "a", "href": "https://a.pe/1", "name": "El Gobierno publica el decreto que cambia las normas de compra de vivienda"}), json!({}));
        assert_eq!(click(&news), None);
        assert_eq!(click(&with(json!({"tag": "p", "name": "", "seen": "", "acts": false}), json!({}))), None);
    }
    #[test]
    fn a_button_cannot_hide_what_it_is() {
        // What is read aloud says one thing and what is drawn another.
        assert!(click(&with(button("Continuar"), json!({"seen": "Comprar"}))).unwrap().pays);
        // Only a picture, with a name for its makers.
        assert!(click(&with(button(""), json!({"hint": "btn-sendMessage"}))).is_some());
        assert!(click(&with(button(""), json!({"hint": ""}))).unwrap().what.is_empty());
        // A payment of somebody else inside the page.
        assert!(click(&with(json!({"tag": "iframe"}), json!({}))).is_some());
        assert!(click(&with(button("Listo"), json!({"card": true}))).unwrap().pays);
        assert!(click(&with(button("Listo"), json!({"post": true}))).is_some());
        // A link dressed as a button, and one that runs something.
        assert!(click(&with(json!({"tag": "a", "href": "https://a.pe/buy", "name": "Comprar ya"}), json!({}))).is_some());
    }
    #[test]
    fn return_presses_the_button_of_its_form() {
        let field = |more: Value| with(json!({"tag": "input", "type": "text", "name": "Correo"}), more);
        assert!(key(&field(json!({"submits": "Suscribirme"})), "Return").is_some());
        assert_eq!(key(&field(json!({"submits": "Siguiente", "post": true})), "Return"), None);
        assert_eq!(key(&field(json!({"search": true})), "Return"), None);
        // Nobody knows what it does.
        assert!(key(&field(json!({})), "Return").is_some());
        assert!(key(&with(json!({"tag": "div", "editable": true}), json!({})), "Return").is_some());
        assert!(key(&button("Pagar"), "space").unwrap().pays);
        assert_eq!(key(&json!({"tag": ""}), "Return"), None);
        assert_eq!(key(&field(json!({"submits": "Pagar"})), "Tab"), None);
    }
}
