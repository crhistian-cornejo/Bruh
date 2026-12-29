use super::*;
use super::{signs::{Sign, Ties}, sweep::*};

fn mail(id: &str, who: &str, address: &str, subject: &str, date: f64) -> Item {
    Item { id: id.into(), source: Source::Mail, who: who.into(), address: address.into(), subject: subject.into(), date, ..Item::default() }.sorted(false)
}
fn text(id: &str, address: &str, said: &str) -> Item { Item { id: id.into(), source: Source::IMessage, who: address.into(), address: address.into(), subject: said.into(), ..Item::default() }.sorted(false) }

#[test]
fn machines_are_grouped_and_people_are_not() {
    assert_eq!(mail("1", "Stripe", "receipts@stripe.com", "Recibo de tu pago", 1.0).group, Some(Kind::Receipts));
    assert_eq!(mail("2", "The Pragmatic", "newsletter@pragmatic.dev", "Esta semana", 1.0).group, Some(Kind::Newsletters));
    assert_eq!(mail("3", "GitHub", "notifications@github.com", "Build falló", 1.0).group, Some(Kind::Notices));
    // A person who writes about an invoice is still a person.
    let ana = mail("4", "Ana", "ana@example.com", "Te paso la factura, ¿la miras?", 1.0);
    assert_eq!((ana.group, ana.weight, ana.answers()), (None, 3, true));
    assert_eq!(mail("5", "Ana", "ana@example.com", "Gracias", 1.0).weight, 2);
    // Short codes and names are companies; numbers are people.
    assert_eq!(text("6", "262626", "Tu código es 1234").group, Some(Kind::Codes));
    assert_eq!(text("7", "BANCO", "Compra en tienda").group, Some(Kind::Receipts));
    assert_eq!(text("8", "+34 612 345 678", "¿Vienes?").group, None);
    assert!(text("8", "+34 612 345 678", "x").answers() && !text("7", "BANCO", "x").answers());
    // A group of messages is read, not answered.
    assert!(!Item { source: Source::WhatsApp, who: "Familia".into(), place: "grupo".into(), ..Item::default() }.sorted(false).answers());
}

#[test]
fn done_hides_until_something_newer() {
    let mut marks = Marks::default();
    let item = mail("m1", "Ana", "ana@example.com", "Hola", 1000.0);
    let before = marks.apply(std::slice::from_ref(&item), Deed::Done, 1100.0);
    assert_eq!(marks.closed(&item, 1100.0), Some(Why::Done));
    assert_eq!(marks.tab(&Item { date: 2000.0, ..item.clone() }, 2100.0), Tab::Needs);
    marks.undo(&before);
    assert_eq!(marks, Marks::default());
}

#[test]
fn muting_is_by_sender_and_later_comes_back() {
    let now = 1_700_000_000.0;
    let mut marks = Marks::default();
    let (one, two) = (mail("a", "News", "news@a.com", "Uno", now), mail("b", "News", "news@a.com", "Dos", now + 5.0));
    let before = marks.apply(&[one.clone(), two.clone()], Deed::Mute, now);
    assert_eq!(marks.closed(&mail("c", "News", "news@a.com", "Tres", now + 9.0), now), Some(Why::Muted));
    marks.undo(&before);
    assert!(marks.muted.is_empty(), "muting the same sender twice goes back whole");
    marks.apply(std::slice::from_ref(&one), Deed::Later, now);
    assert_eq!(marks.closed(&one, now), Some(Why::Later));
    assert_eq!(marks.closed(&one, now + 2.0 * 86400.0), None);
    marks.apply(std::slice::from_ref(&one), Deed::Reopen, now);
    assert_eq!(marks.closed(&one, now), None);
}

#[test]
fn what_is_opened_is_read_until_something_newer() {
    let now = 1_700_000_000.0;
    let mut marks = Marks::default();
    let item = mail("m1", "Ana", "ana@example.com", "Hola", now);
    assert!(marks.unread(&item, now));
    assert!(marks.open(std::slice::from_ref(&item), now) && !marks.open(std::slice::from_ref(&item), now), "the second time there is nothing to save");
    // Read, and still in its place: nothing has to be pressed for it to stay or to go.
    assert_eq!((marks.unread(&item, now), marks.tab(&item, now)), (false, Tab::Needs));
    assert!(marks.unread(&Item { date: now + 5.0, ..item.clone() }, now + 6.0));
    // Left for later it waits apart, and when it is back it asks again though it was read.
    marks.apply(std::slice::from_ref(&item), Deed::Later, now);
    assert_eq!(marks.tab(&item, now), Tab::Later);
    let back = now + 2.0 * 86400.0;
    assert_eq!((marks.tab(&item, back), marks.unread(&item, back)), (Tab::Needs, true));
    marks.open(std::slice::from_ref(&item), back);
    assert!(!marks.unread(&item, back));
    // An agent at work asks for nothing.
    assert!(!marks.unread(&Item { running: true, ..item }, back));
}

#[test]
fn old_files_are_read_and_saved_whole() {
    let old: Marks = serde_json::from_str(r#"{"done":{"x":1.0},"something":true}"#).unwrap();
    assert_eq!((old.done.len(), old.every, old.on.len()), (1, 0, 0));
    let dir = std::env::temp_dir().join(format!("bruh-inbox-{}", crate::model::id()));
    let mut marks = old.clone();
    marks.on.insert(Source::WhatsApp);
    marks.keep(&dir.join("bandeja.json")).unwrap();
    assert_eq!(Marks::read(&dir.join("bandeja.json")), marks);
    assert_eq!(Marks::read(&dir.join("nada.json")), Marks::default());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn urgent_then_people_then_machines_and_groups_folded() {
    let items = [
        mail("n1", "Boletín", "news@a.com", "Uno", 10.0), mail("r1", "Stripe", "receipts@s.com", "Recibo", 50.0),
        mail("p1", "Ana", "ana@x.com", "Gracias", 20.0), mail("p2", "Luis", "luis@x.com", "¿Vienes?", 5.0),
        mail("n2", "Boletín", "news@a.com", "Dos", 30.0),
    ];
    assert_eq!(lines(&items, &BTreeSet::new(), None, 60.0), [Line::One(3), Line::One(2), Line::One(1), Line::Group(Kind::Newsletters, vec![4, 0])]);
    // A group that was open stays a group while it empties.
    assert_eq!(lines(&items[1..2], &BTreeSet::from([Kind::Receipts]), None, 60.0), [Line::Group(Kind::Receipts, vec![0])]);
    assert_eq!(from(&[&items[0], &items[1], &items[2], &items[3]]), "De Boletín, Stripe y 2 más");
}

#[test]
fn chats_and_groups_are_laid_out_as_their_app_has_them() {
    let chat = |id: &str, many: bool, past: bool, date: f64| Item { id: id.into(), source: Source::WhatsApp, many, past, date, weight: if date < 3.0 { 3 } else { 2 }, ..Item::default() };
    let items = [chat("a", false, false, 1.0), chat("g1", true, false, 2.0), chat("b", false, true, 5.0), chat("g2", true, true, 9.0), chat("c", false, false, 7.0)];
    // Chosen its source: two sections, strictly by date, weight or not.
    assert_eq!(lines(&items, &BTreeSet::new(), Some(Source::WhatsApp), 10.0), [Line::Group(Kind::Chats, vec![4, 2, 0]), Line::Group(Kind::Groups, vec![3, 1])]);
    // In «Todo» the groups have a section of their own.
    assert_eq!(lines(&items[..2], &BTreeSet::new(), None, 10.0), [Line::One(0), Line::Group(Kind::Groups, vec![1])]);
    // What waits for nothing is only among its own.
    assert_eq!(items.iter().filter(|i| i.listed(None)).map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a", "g1", "c"]);
    assert!(items.iter().all(|i| i.listed(Some(Source::WhatsApp))));
    // The sections start open, the other kinds folded.
    assert!(Kind::Chats.opened(&BTreeSet::new()) && !Kind::Chats.opened(&BTreeSet::from([Kind::Chats])) && !Kind::Receipts.opened(&BTreeSet::new()));
}

#[test]
fn ages_are_short() {
    let now = 1_700_000_000.0;
    assert_eq!([age(now - 20.0, now), age(now - 300.0, now), age(now - 9.0 * 86400.0, now).split(' ').count().to_string()], ["ahora".to_owned(), "5 min".to_owned(), "2".to_owned()]);
}

// --- What each thing is ---

const NOW: f64 = 1_700_000_000.0;
const DAY: f64 = 86400.0;
/// A mail with its words in the body too.
fn letter(address: &str, subject: &str, body: &str) -> Item { Item { id: format!("mail:{subject}"), source: Source::Mail, who: address.into(), address: address.into(), subject: subject.into(), body: body.into(), date: NOW, ..Item::default() }.sorted(false) }
fn tagged(address: &str, subject: &str, label: &str) -> Item { Item { labels: vec![label.into()], ..letter(address, subject, "") }.sorted(false) }
/// A chat of two, by what was said in it: whether it is the user's, the words, and how long ago.
fn chat(address: &str, stranger: bool, said: &[(bool, &str, f64)]) -> Item {
    let talk: Vec<Message> = said.iter().enumerate().map(|(n, (mine, text, ago))| Message { id: n.to_string(), mine: *mine, text: (*text).into(), date: NOW - ago, ..Message::default() }).collect();
    let last = talk.last().unwrap().clone();
    let asks = !last.mine && signs::question(&last.text);
    Item { id: format!("whatsapp:{address}"), source: Source::WhatsApp, who: address.into(), address: address.into(), subject: last.text, date: last.date, stranger, talk: talk.into(), ..Item::default() }.sorted(asks)
}
fn sms(from: &str, said: &str) -> Item { Item { source: Source::IMessage, id: "imessage:x".into(), ..chat(from, false, &[(false, said, 0.0)]) }.sorted(false) }
fn told(item: &Item) -> (Option<Kind>, Option<Sign>) { (item.group, item.sign) }

#[test]
fn kinds_keep_their_order_and_their_names() {
    assert_eq!(Kind::ALL.map(Kind::key), ["receipts", "newsletters", "notices", "seen", "working", "chats", "groups", "codes", "parcels", "offers", "junk"]);
    for kind in Kind::ALL { assert_eq!((Kind::named(kind.key()), serde_json::to_string(&kind).unwrap()), (Some(kind), format!("\"{}\"", kind.key()))); }
    assert!(Kind::ALL.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(Kind::ALL.into_iter().filter(|k| k.apart()).collect::<Vec<_>>(), [Kind::Newsletters, Kind::Codes, Kind::Offers, Kind::Junk]);
    assert!(Kind::ALL.into_iter().filter(|k| k.cleanable() || k.apart()).all(Kind::made) && !Kind::Receipts.cleanable() && !Kind::Parcels.cleanable() && !Kind::Seen.made());
}

#[test]
fn an_address_nobody_reads() {
    for address in ["noreply@x.com", "no-reply@x.com", "no_reply+77@x.com", "do-not-reply@x.pe", "notifications@github.com", "MAILER-DAEMON@x.com", "news@a.com", "ana@newsletter.tienda.com", "facturacion@luz.pe", "<alerts@x.com>", "account-noreply@x.com"] { assert!(signs::robot(address), "{address}"); }
    for address in ["info@x.com", "hello@x.com", "ventas@x.com", "ana@example.com", "ana@marketing.com", "newson@x.com", "alertson@x.com", "", "C0042"] { assert!(!signs::robot(address), "{address}"); }
    // Somebody is behind them.
    assert!(letter("info@taller.pe", "Tu bici está lista", "Pasa cuando quieras.").answers() && letter("hello@estudio.com", "Tu propuesta", "").answers());
    assert!(!letter("noreply@x.com", "Cambio de términos", "").answers());
}

#[test]
fn a_question_is_not_the_mark_of_a_link() {
    assert!(signs::question("¿Vienes?") && signs::question("mira https://a.pe/x?b=1 ¿te gusta") && signs::question("来吗？"));
    assert!(!signs::question("mira https://a.pe/x?b=1") && !signs::question("bit.ly/x?y=2") && !signs::question("Voy"));
    assert_eq!((letter("ana@x.com", "Las fotos", "").weight, letter("ana@x.com", "Las fotos https://a.pe/x?b=1", "").weight, letter("ana@x.com", "¿Las fotos?", "").weight), (2, 2, 3));
}

#[test]
fn labels_have_one_name() {
    let all = [("CATEGORY_PROMOTIONS", "promotions"), ("CATEGORY_SOCIAL", "social"), ("CATEGORY_UPDATES", "updates"), ("CATEGORY_FORUMS", "forums"), ("CATEGORY_PERSONAL", "personal"), ("SPAM", "spam"), ("Junk Email", "junk")];
    for (raw, name) in all { assert_eq!(signs::label(raw), Some(name)); }
    for raw in ["INBOX", "Label_12", "Promociones", ""] { assert_eq!(signs::label(raw), None); }
}

#[test]
fn a_code_is_good_for_a_while() {
    let code = |said: &str| { let item = sms("262626", said); (item.group == Some(Kind::Codes)).then_some((item.ends - item.date) / 60.0) };
    for (said, minutes) in [
        ("Tu código es 1234", 15.0), ("G-482913 es tu código de verificación de Google", 15.0), ("*482913* es tu código de verificación. No lo compartas.", 15.0),
        ("Tu clave dinámica es 482 913, válida por 5 minutos", 15.0), ("Your verification code is 482913. It expires in 30 minutes.", 30.0), ("Tu código de acceso: 48291. Vence en 2 horas", 120.0),
        ("Código 4829 válido por 90 horas", 1440.0), ("Código: 2024", 15.0), ("您的验证码是482913", 15.0), ("Tu código de seguridad es 482913. Si no fuiste tú, cambia tu contraseña.", 15.0),
        ("Usa el PIN 4829 para entrar a tu cuenta terminada en 7788", 15.0),
    ] { assert_eq!(code(said), Some(minutes), "{said}"); }
    for said in [
        "Tu código postal es 15047", "Usa el código 2024 y ahorra", "Código de descuento 4829", "Your promo code: 482913", "Tu código de recojo es 482913", "Tu código de reserva es 482913", "Compra por S/ 4829 con tu tarjeta",
        "Nunca compartas tu código. Tu cuenta terminada en 4829", "Pedido #48291 en camino", "Tu código llegará pronto", "PR 4821: fix code path 12345", "Tu turno en la clínica: código 4821", "Tu reserva: código de confirmación 482913", "El código https://x.pe/482913 ya está", "Reunión en 2026 sobre el código",
    ] { assert_eq!(code(said), None, "{said}"); }
}

#[test]
fn a_code_asks_while_it_is_good_and_then_nothing() {
    let item = letter("noreply@x.com", "Tu código de verificación", "Escribe 482913 para entrar. Vence en 20 minutos.");
    assert_eq!((told(&item), item.weight, item.answers()), ((Some(Kind::Codes), Some(Sign::Code)), 3, false));
    let (now, later) = (NOW + 19.0 * 60.0, NOW + 21.0 * 60.0);
    assert_eq!((item.stale(now), item.urgency(now), item.quiet(now)), (false, 3, false));
    assert_eq!((item.stale(later), item.urgency(later), item.quiet(later)), (true, 0, true));
    // Good, in sight; expired, folded though it is alone.
    let items = [item];
    assert_eq!(lines(&items, &BTreeSet::new(), None, now), [Line::One(0)]);
    assert_eq!(lines(&items, &BTreeSet::new(), None, later), [Line::Group(Kind::Codes, vec![0])]);
    // What a friend passes on is not from a machine, and an unknown number sends codes too.
    assert_eq!(chat("+51987000001", false, &[(false, "el código es 4829", 0.0)]).group, None);
    assert_eq!(chat("+51987000001", true, &[(false, "Tu código de verificación es 482913", 0.0)]).group, Some(Kind::Codes));
}

#[test]
fn an_alarm_comes_before_a_code() {
    let both = sms("BANCO", "Nuevo inicio de sesión en tu cuenta. Código: 482913");
    assert_eq!((told(&both), both.weight), ((Some(Kind::Notices), Some(Sign::Alarm)), 3));
    let chatted = chat("BANCO", false, &[(false, "Tarjeta bloqueada por actividad sospechosa", 600.0), (false, "Tu código es 482913", 0.0)]);
    assert_eq!((chatted.sign, chatted.ends), (Some(Sign::Alarm), 0.0));
    // An old one no longer counts, and a code still good is not hidden by what came after it.
    assert_eq!(chat("BANCO", false, &[(false, "Tarjeta bloqueada", 3.0 * DAY), (false, "Tu código es 482913", 0.0)]).sign, Some(Sign::Code));
    let code = chat("BANCO", false, &[(false, "Tu código es 482913", 120.0), (false, "Aprovecha: 20% de descuento", 0.0)]);
    assert_eq!((code.sign, code.ends), (Some(Sign::Code), NOW - 120.0 + 900.0));
    // Those who sell security, and the letters that talk of it, do not alarm.
    assert_eq!(letter("noreply@vpn.com", "Alerta de seguridad: 60% de descuento en tu VPN", "").group, Some(Kind::Offers));
    assert_eq!(letter("newsletter@seguro.dev", "Nuevo inicio de sesión sin claves", "").group, Some(Kind::Newsletters));
}

#[test]
fn what_is_on_its_way_and_what_was_paid() {
    for said in ["Tu pedido está en camino", "Tu paquete llega hoy", "Your order has shipped", "Número de seguimiento 8842", "Tu código de recojo es 482913", "Tu pedido va en camino y con envío gratis"] {
        assert_eq!(told(&letter("noreply@tienda.com", said, "")), (Some(Kind::Parcels), Some(Sign::Parcel)), "{said}");
    }
    for said in ["Recibo de tu pago", "Tu factura de diciembre", "Compra en tienda por S/ 20", "Your receipt from Acme", "Reembolso aprobado", "Factura con descuento aplicado", "Gracias por tu compra", "Compra en Plaza Vea S/ 45 aprobada con 10% de descuento", "Tu pago de S/ 482913 fue recibido. Código de operación 991234"] {
        assert_eq!(told(&letter("noreply@tienda.com", said, "")), (Some(Kind::Receipts), Some(Sign::Paid)), "{said}");
    }
    assert_eq!((letter("noreply@luz.pe", "Tu factura vence mañana", "").weight, letter("noreply@luz.pe", "Tu factura de diciembre", "").weight), (3, 1));
    let failed = letter("noreply@nube.com", "Pago rechazado", "");
    assert_eq!((failed.group, failed.weight), (Some(Kind::Notices), 3));
}

#[test]
fn what_sells_and_what_only_looks_like_it() {
    for said in ["-30 % en zapatillas", "Ofertas de la semana", "Cyber Wow: hasta 50% en todo", "Free shipping this weekend", "2x1 en pizzas", "Compra en tienda con 20% de descuento", "OFER\u{200b}TA solo hoy"] {
        assert_eq!(told(&letter("noreply@tienda.com", said, "")), (Some(Kind::Offers), Some(Sign::Promo)), "{said}");
    }
    for said in ["Nueva oferta de trabajo para ti", "Tu oferta fue aceptada", "Batería al 20 %", "El tren sale a las 5", "Liquidación de haberes de mayo", "Resultados de tu prueba", "Your free trial started", "Tu cupón de pago ya está disponible", "Se aplicó un descuento a tu cuota", "Felicidades por tu promoción", "Recibiste una oferta por tu bicicleta", "Ana comentó tu documento: ¿está bien el descuento?", "Cambiamos la política de ofertas"] {
        assert_eq!(letter("noreply@x.com", said, "").group, Some(Kind::Notices), "{said}");
    }
    // The same word alone sells when it came by a list.
    assert_eq!(Item { list: true, ..letter("noreply@x.com", "Una promoción para ti", "") }.sorted(false).group, Some(Kind::Offers));
    // A person may speak of discounts, and one who writes for the first time too.
    assert_eq!(letter("luis@proveedor.pe", "Te envío la oferta con 10% de descuento", "").group, None);
    assert_eq!(chat("+51987000001", true, &[(false, "Hola, te paso la oferta con descuento", 0.0)]).group, None);
    let shop = "Ofertas de verano: 40% de descuento https://tienda.pe/verano";
    assert_eq!((chat("+51987000001", true, &[(false, shop, 0.0)]).group, chat("+51987000001", false, &[(false, shop, 0.0)]).group), (Some(Kind::Offers), None));
    // What the mail calls a promotion and sells nothing is a letter.
    assert_eq!((tagged("ana@tienda.com", "Ofertas de verano", "CATEGORY_PROMOTIONS").group, tagged("ana@tienda.com", "Cómo elegir zapatillas", "promotions").group), (Some(Kind::Offers), Some(Kind::Newsletters)));
}

#[test]
fn an_answer_is_never_of_a_list() {
    let list = |subject: &str, asks: bool| Item { list: true, ..letter("maria@empresa.com", subject, "Hola a todos") }.sorted(asks);
    assert_eq!((told(&list("Novedades", false)), told(&list("Re: Novedades", false)), list("La reunión", true).group), ((Some(Kind::Newsletters), Some(Sign::List)), (None, None), None));
    assert_eq!(tagged("maria@empresa.com", "RE: ofertas", "promotions").group, None);
    // Whoever asks to leave is a person; whoever offers it is a list; and a group of people is people.
    assert_eq!(letter("ana@x.com", "Quiero darme de baja", "Hola, quiero cancelar la suscripción.").group, None);
    assert_eq!(letter("ana@x.com", "Quiero cancelar la suscripción", "Quiero cancelar la suscripción").group, None);
    assert_eq!(letter("maria@empresa.com", "Lo que leí este mes", "Tres libros.\n\nUnsubscribe").group, Some(Kind::Newsletters));
    assert_eq!(letter("ana@x.com", "El paseo", "Salimos a las 9.\n\nYou received this because you are subscribed to the Google Groups group. To unsubscribe from this group, write to it.").group, None);
    assert_eq!(letter("ana@x.com", "Mira esto", "Qué opinas\n> Unsubscribe").group, None);
}

#[test]
fn traps_go_to_the_junk_and_friends_never() {
    let trap = "Tu cuenta será bloqueada, verifica tus datos en https://bcp-seguro.top/entrar";
    assert_eq!(told(&sms("BCP", trap)), (Some(Kind::Junk), Some(Sign::Lure)));
    assert_eq!(chat("+51987000001", true, &[(false, "Has ganado un premio, reclama tu regalo: bit.ly/x9", 0.0)]).group, Some(Kind::Junk));
    // Without a link, with an honest one, or from somebody who was answered, it is not one.
    assert_eq!(sms("BCP", "Verifica tu identidad en la agencia").group, Some(Kind::Notices));
    assert_eq!(letter("noreply@amazon.com.mx", "Verifica tu cuenta", "Entra en https://m.amazon.com.mx/x").group, Some(Kind::Notices));
    assert_eq!(chat("+51987000001", false, &[(false, "Has ganado un premio: bit.ly/x9", 0.0)]).group, None);
    let mail = |address: &str, body: &str| letter(address, "Tu cuenta ha sido suspendida", body);
    for link in ["http://10.0.0.7/x", "https://paypal.com.cuenta.info/x", "https://paypal-pagos.com", "https://google.com@malo.com/x", "https://xn--pypal-4ve.com"] { assert_eq!(mail("noreply@aviso.com", link).sign, Some(Sign::Lure), "{link}"); }
    // What the mail says is spam, unless it is a contact.
    let spam = tagged("ana@x.com", "Hola", "SPAM");
    assert_eq!((told(&spam), spam.weight, spam.quiet(NOW), spam.answers()), ((Some(Kind::Junk), Some(Sign::Provider)), 0, true, false));
    let friend = Ties { known: true, strange: false };
    assert_eq!(signs::read_as(&spam, friend).group, None);
    assert_eq!(signs::read_as(&Item { list: true, ..letter("ana@x.com", "Has ganado un premio", "https://bit.ly/x") }, friend).group, None);
    assert_ne!(signs::read_as(&sms("BCP", trap), friend).group, Some(Kind::Junk));
    // Among several, nobody's words hide the group.
    assert_eq!(Item { many: true, address: String::new(), ..chat("x", true, &[(false, trap, 0.0)]) }.sorted(false).group, None);
    // Direct WhatsApp junk never offers a reply box until spared.
    assert!(!Item { direct: true, ..chat("+51999007000", true, &[(false, trap, 0.0)]) }.sorted(false).answers());
    // A single newsletter stays folded instead of jumping among people.
    assert_eq!(lines(&[letter("news@a.com", "Esta semana", "")], &BTreeSet::new(), None, NOW), [Line::Group(Kind::Newsletters, vec![0])]);
}

#[test]
fn bots_of_slack_and_people_of_slack() {
    let slack = |who: &str| Item { source: Source::Slack, who: who.into(), address: "C1".into(), subject: "Listo".into(), ..Item::default() }.sorted(false).group;
    for who in ["DeployBot", "deploy-bot", "GitHub", "Encuestas App", "Google Calendar"] { assert_eq!(slack(who), Some(Kind::Notices), "{who}"); }
    for who in ["Ana Talbot", "Abbot", "Linearte", "Jiraiya"] { assert_eq!(slack(who), None, "{who}"); }
}

#[test]
fn what_waits_loses_its_hurry() {
    let mut item = letter("ana@x.com", "¿Vienes?", "");
    assert!(item.waits() && item.urgency(NOW + 2.0 * DAY) == 3 && item.urgency(NOW + 4.0 * DAY) == 2);
    let alarm = letter("noreply@x.com", "Nuevo inicio de sesión", "");
    assert!(!alarm.waits() && alarm.urgency(NOW) == 3 && alarm.urgency(NOW + 4.0 * DAY) == 1);
    // An agent waits as long as it takes.
    assert_eq!(Item { source: Source::Agents, weight: 3, date: NOW, ..Item::default() }.urgency(NOW + 30.0 * DAY), 3);
    item.past = true;
    assert_eq!(item.sorted(true).weight, 2);
}

#[test]
fn an_item_from_before_is_still_read() {
    let old: Item = serde_json::from_str(r#"{"id":"mail:1","source":"mail","group":"notices","weight":1}"#).unwrap();
    assert_eq!((old.group, old.sign, old.ends, old.verified, old.labels.len()), (Some(Kind::Notices), None, 0.0, false, 0));
    let new = Item { list: true, sessions: vec!["a@lid".into()], ..letter("noreply@x.com", "Tu código es 482913", "") };
    assert_eq!(serde_json::from_str::<Item>(&serde_json::to_string(&new).unwrap()).unwrap(), new);
}

// --- What the user did ---

#[test]
fn who_is_spared_is_not_hidden_again() {
    let mut marks = Marks::default();
    let (person, shop) = (tagged("ana@x.com", "Hola", "SPAM"), letter("noreply@tienda.com", "Ofertas de verano", ""));
    let before = marks.apply(&[person.clone(), shop.clone()], Deed::Spare, NOW);
    let mut items = [person.clone(), Item { id: "mail:otra".into(), ..letter("noreply@tienda.com", "2x1 en todo", "") }, letter("noreply@tienda.com", "Recibo de tu pago", "")];
    marks.place(&mut items, NOW);
    assert_eq!(items.iter().map(|i| (i.group, i.weight)).collect::<Vec<_>>(), [(None, 2), (Some(Kind::Notices), 1), (Some(Kind::Receipts), 1)]);
    // Not even before it is placed is it cleaned.
    assert_eq!((cause_of(&person, &marks, NOW), cause_of(&shop, &marks, NOW)), (None, None));
    // Only words are written: a version from before reads the file whole.
    let json = serde_json::to_value(&marks).unwrap();
    assert_eq!(json["spared"]["mail:ana@x.com"], "ana@x.com");
    assert_eq!(serde_json::from_value::<Marks>(json).unwrap(), marks);
    assert!(serde_json::from_str::<Marks>(r#"{"done":{"x":1.0}}"#).unwrap().spared.is_empty());
    marks.undo(&before);
    assert_eq!(marks, Marks::default());
    marks.place(&mut items, NOW);
    assert_eq!((items[0].group, items[1].group), (Some(Kind::Junk), Some(Kind::Offers)));
}

#[test]
fn what_was_read_is_placed_as_read() {
    let mut marks = Marks::default();
    let all = [letter("ana@x.com", "Gracias", ""), letter("ana@x.com", "¿Vienes?", ""), letter("noreply@x.com", "Nuevo inicio de sesión", ""), Item { source: Source::Agents, weight: 3, ..Item::default() }];
    let mut items = all.clone();
    marks.place(&mut items, NOW);
    assert_eq!(items, all, "with nothing done, nothing changes");
    marks.open(&all[..3], NOW);
    marks.place(&mut items, NOW);
    let placed = items.clone();
    assert_eq!(items.iter().map(|i| (i.group, i.weight)).collect::<Vec<_>>(), [(Some(Kind::Seen), 0), (None, 3), (Some(Kind::Notices), 1), (None, 3)]);
    marks.place(&mut items, NOW);
    assert_eq!(items, placed, "twice is as once");
    // Left for later and back, it asks again.
    let mut back = [Item { read: true, ..all[0].clone() }];
    marks.apply(&back, Deed::Later, NOW);
    marks.place(&mut back, NOW + 2.0 * DAY);
    assert_eq!((back[0].group, back[0].weight), (None, 2));
}

#[test]
fn what_is_of_use_is_folded_over_the_noise() {
    let made = |kind: Kind, date: f64| Item { group: Some(kind), date, weight: 1, ..Item::default() };
    let two = [(Kind::Junk, 90.0), (Kind::Receipts, 10.0), (Kind::Newsletters, 80.0), (Kind::Notices, 20.0), (Kind::Parcels, 30.0), (Kind::Offers, 95.0)];
    let mut items: Vec<Item> = two.iter().flat_map(|(k, d)| [made(*k, *d), made(*k, d - 1.0)]).collect();
    let kinds = |items: &[Item]| lines(items, &BTreeSet::new(), None, 100.0).into_iter().map(|l| match l { Line::Group(k, _) => k.key(), Line::One(i) => items[i].id.as_str() }).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(kinds(&items), ["parcels", "notices", "receipts", "offers", "junk", "newsletters"]);
    // Alone, an advertisement stays apart and a receipt goes loose, under the people. Junk is never loose, whatever it weighs.
    items = vec![made(Kind::Offers, 9.0), Item { id: "recibo".into(), ..made(Kind::Receipts, 8.0) }, Item { id: "ana".into(), weight: 2, date: 1.0, ..Item::default() }, Item { weight: 3, ..made(Kind::Junk, 7.0) }, Item { id: "alarma".into(), weight: 3, ..made(Kind::Notices, 2.0) }];
    assert_eq!(kinds(&items), ["alarma", "ana", "recibo", "offers", "junk"]);
}

// --- Cleaning ---

const ABLE: Capabilities = Capabilities { mail_real: true, whatsapp_direct: true };

#[test]
fn only_what_nobody_misses_can_be_cleaned() {
    let marks = Marks::default();
    let cause = |item: &Item, ago: f64| cause_of(&Item { date: NOW - ago, ends: if item.ends > 0.0 { item.ends - ago } else { 0.0 }, ..item.clone() }, &marks, NOW);
    let read = |item: &Item| Item { read: true, ..item.clone() };
    let (offer, junk) = (letter("noreply@t.com", "Ofertas de verano", ""), tagged("x@y.com", "Hola", "spam"));
    // An advertisement goes the moment it comes, and so does junk.
    assert_eq!((cause(&offer, 0.0), cause(&junk, 0.0)), (Some(Cause::Offers), Some(Cause::Junk)));
    let code = letter("noreply@t.com", "Tu código es 482913", "");
    assert_eq!((cause(&code, 60.0), cause(&code, 1000.0)), (None, Some(Cause::Codes)));
    let news = letter("news@a.com", "Mayo", "");
    assert_eq!((cause(&news, 0.0), cause(&read(&news), 0.0), cause(&news, 3.0 * DAY)), (None, Some(Cause::Newsletters), Some(Cause::Newsletters)));
    let notice = letter("noreply@a.com", "Cambio de términos", "");
    assert_eq!((cause(&notice, 3.0 * DAY), cause(&read(&notice), DAY), cause(&read(&notice), 3.0 * DAY)), (None, None, Some(Cause::Notices)));
    let alarm = letter("noreply@a.com", "Nuevo inicio de sesión", "");
    assert_eq!((cause(&read(&alarm), 2.5 * DAY), cause(&read(&alarm), 4.0 * DAY)), (None, Some(Cause::Notices)));
    let social = tagged("noreply@red.com", "Ana te sigue", "social");
    assert_eq!((cause(&social, 0.0), cause(&read(&social), 0.0), cause(&social, 3.0 * DAY)), (None, Some(Cause::Notices), Some(Cause::Notices)));
    // People, what was paid, what is on its way and what the user read of people, never; however old.
    for item in [letter("ana@x.com", "Hola", ""), letter("noreply@a.com", "Tu recibo", ""), letter("noreply@a.com", "Tu pedido está en camino", ""), Item { read: true, ..letter("ana@x.com", "Hola", "") }.sorted(false)] { assert_eq!(cause(&read(&item), 30.0 * DAY), None, "{:?}", item.group); }
    for kind in [Kind::Seen, Kind::Working, Kind::Chats, Kind::Groups] { assert_eq!(cause(&Item { group: Some(kind), read: true, ..offer.clone() }, 30.0 * DAY), None); }
    for item in [Item { source: Source::Agents, ..offer.clone() }, Item { running: true, ..offer.clone() }, Item { past: true, ..offer.clone() }, Item { many: true, ..offer.clone() }, Item { weight: 3, ..offer.clone() }] { assert_eq!(cause(&item, 0.0), None); }
    // What was already put away is not cleaned again.
    for deed in [Deed::Done, Deed::Later, Deed::Mute] { let mut marks = Marks::default(); marks.apply(std::slice::from_ref(&offer), deed, NOW); assert_eq!(cause_of(&offer, &marks, NOW), None, "{deed:?}"); }
}

#[test]
fn each_app_does_what_it_can() {
    use {LocalWhy as L, MailClean as M, RealAction as A, WaClean as W};
    let of = |source: Source| Item { source, verified: true, direct: true, ..Item::default() };
    let (mail, wa, usual) = (of(Source::Mail), of(Source::WhatsApp), Options::default());
    assert_eq!((usual.mail, usual.whatsapp_junk, usual.whatsapp_other), (M::Trash, W::Delete, W::Archive));
    let does = |item: &Item, cause: Cause| action_for(item, cause, ABLE, usual);
    assert_eq!(Cause::ALL.map(|c| does(&mail, c)), [A::Mail(M::Spam), A::Mail(M::Trash), A::Mail(M::Trash), A::Mail(M::Trash), A::Mail(M::Trash)]);
    assert_eq!(Cause::ALL.map(|c| does(&wa, c)), [A::WhatsApp(W::Delete), A::WhatsApp(W::Delete), A::WhatsApp(W::Archive), A::WhatsApp(W::Archive), A::WhatsApp(W::Archive)]);
    // Whoever only wants to archive throws nothing away, junk included.
    let gentle = Options { mail: M::Archive, whatsapp_junk: W::Mute, whatsapp_other: W::Mute };
    assert_eq!((action_for(&mail, Cause::Junk, ABLE, gentle), action_for(&wa, Cause::Junk, ABLE, gentle)), (A::Mail(M::Archive), A::WhatsApp(W::Mute)));
    assert_eq!((does(&of(Source::Agents), Cause::Offers), does(&of(Source::IMessage), Cause::Junk), does(&of(Source::Slack), Cause::Notices)), (A::AgentArchive, A::Local(L::MessagesNoApi), A::Local(L::SlackNoApi)));
    // Without the means, or without being sure of which one, it is only hidden here, and says so.
    let none = Capabilities::default();
    assert_eq!((action_for(&mail, Cause::Junk, none, usual), action_for(&wa, Cause::Junk, none, usual)), (A::Local(L::MailNoConnector), A::Local(L::WhatsAppNotLinked)));
    assert_eq!((does(&Item { verified: false, ..mail.clone() }, Cause::Junk), does(&Item { direct: false, ..wa.clone() }, Cause::Junk)), (A::Local(L::Unverified), A::Local(L::WhatsAppNotLinked)));
    // By hand, of any kind.
    assert_eq!((single_action(&mail, ABLE, usual), single_action(&Item { group: Some(Kind::Junk), ..mail }, ABLE, usual), single_action(&wa, ABLE, usual)), (A::Mail(M::Trash), A::Mail(M::Spam), A::WhatsApp(W::Archive)));
}

#[test]
fn a_chat_with_more_than_codes_is_not_deleted() {
    let with = |said: &[(bool, &str, f64)]| Item { direct: true, ..chat("+51987000001", true, said) };
    let (only, more) = (with(&[(false, "Tu código es 111222", DAY), (false, "Tu código es 482913", 2000.0)]), with(&[(false, "Recibo de tu pago", 9.0 * DAY), (false, "Tu código es 482913", 2000.0)]));
    let does = |item: &Item| candidates(std::slice::from_ref(item), &Marks::default(), ABLE, Options::default(), NOW).into_iter().map(|c| (c.cause, c.action)).collect::<Vec<_>>();
    assert_eq!((does(&only), does(&more)), (vec![(Cause::Codes, RealAction::WhatsApp(WaClean::Delete))], vec![(Cause::Codes, RealAction::WhatsApp(WaClean::Archive))]));
}

#[test]
fn the_plan_says_what_is_real_first() {
    let offer = |id: &str, verified: bool| Item { id: id.into(), verified, ..letter("noreply@t.com", "Ofertas de verano", "") };
    let items = [offer("a", false), Item { source: Source::IMessage, id: "s".into(), ..sms("TIENDA", "2x1 en pizzas") }, offer("b", true), offer("c", true), letter("ana@x.com", "Hola", ""), Item { id: "j".into(), verified: true, ..tagged("x@y.com", "Hola", "spam") }];
    let plan = candidates(&items, &Marks::default(), ABLE, Options::default(), NOW);
    assert_eq!(plan.iter().map(|c| (c.id.as_str(), c.reason)).collect::<Vec<_>>(), [("a", "Publicidad"), ("s", "Publicidad"), ("b", "Publicidad"), ("c", "Publicidad"), ("j", "Tu correo lo marcó como spam")]);
    let all = groups(&plan);
    assert_eq!(all.iter().map(|g| (g.cause, g.action.real(), g.ids.join(""))).collect::<Vec<_>>(), [(Cause::Junk, true, "j".to_owned()), (Cause::Offers, true, "bc".into()), (Cause::Offers, false, "s".into()), (Cause::Offers, false, "a".into())]);
    assert_eq!(all[1].sources, [Source::Mail]);
    assert!(groups(&[]).is_empty());
}

#[test]
fn what_is_done_is_said_as_it_is() {
    use RealAction as A;
    let real = [A::Mail(MailClean::Trash), A::Mail(MailClean::Spam), A::Mail(MailClean::Archive), A::WhatsApp(WaClean::Delete), A::WhatsApp(WaClean::Archive), A::WhatsApp(WaClean::Mute), A::AgentArchive];
    let local = [LocalWhy::MessagesNoApi, LocalWhy::SlackNoApi, LocalWhy::WhatsAppNotLinked, LocalWhy::MailNoConnector, LocalWhy::Unverified].map(A::Local);
    assert_eq!(real.map(A::destructive), [true, true, false, true, false, false, false]);
    assert!(real.iter().all(|a| a.real() && a.note().is_none()) && local.iter().all(|a| !a.real() && !a.destructive() && a.note().is_some()));
    assert_eq!((A::Mail(MailClean::Trash).done_words(3), A::WhatsApp(WaClean::Delete).done_words(1), local[0].done_words(2)), ("3 a la papelera en Gmail".into(), "1 chat eliminado en WhatsApp".into(), "2 ocultos solo en Bruh".into()));
    for a in real.iter().chain(&local) { for n in [1, 4] { assert!(a.done_words(n).starts_with(&n.to_string()) && !a.done_words(n).contains('{')); } }
    for cause in Cause::ALL { assert!(cause.kind().cleanable() && !cause.name().is_empty() && !cause.why().is_empty()); }
}

#[test]
fn silencing_a_trap_does_not_silence_the_bank() {
    let trap = "Verifica tus datos en https://bcp-seguro.top";
    assert!(mutes(&tagged("x@y.com", "Hola", "spam")) && mutes(&chat("+51987000001", true, &[(false, trap, 0.0)])));
    assert!(!mutes(&sms("BCP", trap)) && !mutes(&letter("noreply@t.com", "Ofertas de verano", "")) && !mutes(&letter("ana@x.com", "Hola", "")));
}

/// The chats of WhatsApp as Bruh's own line keeps them, with two addresses for one person and one deleted.
#[cfg(target_os = "macos")]
#[test]
fn the_chats_of_whatsapp_know_their_addresses_and_their_strangers() {
    let dir = std::env::temp_dir().join(format!("bruh-inbox-{}", crate::model::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let make = |name: &str, sql: &str| { let path = dir.join(name); let ran = crate::process::run("/usr/bin/sqlite3", &[path.to_str().unwrap(), sql], Path::new("/"), 20).unwrap(); assert!(ran.ok, "{}", ran.why()); path };
    let at = |ago: f64| (NOW - ago) as i64 - 978_307_200;
    let trap = "Has ganado un premio: https://bit.ly/x?a=1";
    let path = make("ChatStorage.sqlite", &format!("CREATE TABLE ZWACHATSESSION(Z_PK INTEGER PRIMARY KEY, ZCONTACTJID TEXT, ZPARTNERNAME TEXT, ZDELETED INTEGER);
        CREATE TABLE ZWAMESSAGE(Z_PK INTEGER PRIMARY KEY, ZCHATSESSION INTEGER, ZTEXT TEXT, ZMESSAGEDATE REAL, ZISFROMME INTEGER, ZMESSAGETYPE INTEGER);
        INSERT INTO ZWACHATSESSION VALUES(1,'51987000001@s.whatsapp.net',NULL,NULL),(2,'777@lid',NULL,0),(3,'51987000002@s.whatsapp.net',NULL,0),(4,'51987000003@s.whatsapp.net',NULL,1),(5,'51987000004@s.whatsapp.net',NULL,0),(6,'51987000005@s.whatsapp.net',NULL,0);
        INSERT INTO ZWAMESSAGE VALUES(1,1,'{trap}',{},0,0),(2,2,'Hola',{},0,0),(3,3,'{trap}',{},0,0),(4,4,'Borrado',{},0,0),(5,5,'Voy',{},1,0),(6,5,'{trap}',{},0,0),(7,6,'¿Comemos?',{},0,46);", at(10.0), at(20.0), at(30.0), at(5.0), at(50.0), at(40.0), at(60.0)));
    make("ContactsV2.sqlite", "CREATE TABLE ZWAADDRESSBOOKCONTACT(ZFULLNAME TEXT, ZWHATSAPPID TEXT, ZLID TEXT, ZPHONENUMBER TEXT); INSERT INTO ZWAADDRESSBOOKCONTACT VALUES('Marta','51987000001@s.whatsapp.net','777@lid','+51 987 000 001');");
    let all = local::read(Source::WhatsApp, &path, NOW).unwrap();
    // The contact, the stranger, the one who was answered, and a poll: its question is not to the user alone. The deleted one is not there.
    assert_eq!(all.iter().map(|i| (i.address.as_str(), i.stranger, i.group, i.weight)).collect::<Vec<_>>(),
        [("+51987000001", false, None, 2), ("+51987000002", true, Some(Kind::Junk), 0), ("+51987000004", false, None, 2), ("+51987000005", true, None, 2)]);
    assert_eq!((all[0].sessions.clone(), all[1].sessions.len()), (vec!["51987000001@s.whatsapp.net".to_owned(), "777@lid".into()], 1));
    // Without the column, as in the app of the Mac, nothing is missing.
    make("ChatStorage.sqlite", "ALTER TABLE ZWACHATSESSION DROP COLUMN ZDELETED;");
    assert_eq!(local::read(Source::WhatsApp, &path, NOW).unwrap().len(), 5);
    let _ = std::fs::remove_dir_all(dir);
}
