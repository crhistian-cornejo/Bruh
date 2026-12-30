//! Orders of a script. The cards are opened as anyone would, with the pointer on their row; here is what they find, which is of nobody.
use super::{Hub, Work, bring};
use crate::room::Room;
use bruh_core::create::{Going, Repo};
use gpui::*;

/// `newproject demo` puts an invented list, `few` a short one, `none` an empty one, `wait` one on its way and `login` no session.
/// `newproject type x` writes in the card, `going 45 ana/cometa` and `failed ana/cometa words` say how one is, and `real /path`
/// brings a repository of this disk.
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "newproject" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let now = bruh_core::model::now();
    let repo = |name: &str, about: &str, language: &str, stars: u64, days: f64, private: bool| Repo { name: name.into(), about: about.into(), private, mine: name.starts_with("alex/"), stars, language: language.into(), pushed: now - days * 86400.0 };
    let hub = Hub::of(cx);
    let list = |hub: &Entity<Hub>, all: Option<Vec<Repo>>, cx: &mut Context<Room>| hub.update(cx, |hub, cx| { (hub.list, hub.trouble, hub.asking) = (all, None, false); cx.notify(); });
    match word {
        "demo" => {
            let mut all = vec![
                repo("alex/cometa", "Un reproductor de música que cabe en la barra de menús y no pide nada a nadie", "Rust", 1284, 0.05, false),
                repo("alex/recetas", "", "Swift", 0, 1.2, true),
                repo("estudio-norte/atlas", "Mapas de barrio dibujados a mano", "TypeScript", 312, 2.0, false),
                repo("alex/portafolio", "Mi web personal", "Astro", 3, 5.0, false),
                repo("alex/notas-de-campo", "", "", 0, 6.0, true),
                repo("colectivo-de-herramientas-abiertas/generador-de-tipografias-variables-para-pantallas", "Ajusta el peso y la anchura de una letra sin salir del navegador", "Python", 48_210, 21.0, true),
                repo("alex/semaforo", "Avisa cuando la compilación se rompe", "Go", 57, 64.0, false),
                repo("estudio-norte/guia-de-marca", "Colores, letras y logos", "", 0, 120.0, true),
                repo("alex/tetris-de-bolsillo", "Mi primer juego", "C", 12, 910.0, false),
            ];
            all.extend((1..14).map(|n| repo(&format!("alex/prueba-{n}"), "Un experimento de fin de semana", "JavaScript", 0, 1000.0 + n as f64 * 40.0, false)));
            list(&hub, Some(all), cx);
        }
        "few" => list(&hub, Some(vec![repo("alex/cometa", "Un reproductor de música", "Rust", 1284, 0.05, false), repo("alex/recetas", "", "Swift", 0, 1.2, true)]), cx),
        "none" => list(&hub, Some(vec![]), cx),
        "wait" => { list(&hub, None, cx); hub.update(cx, |hub, _| hub.asking = true); }
        "login" => { list(&hub, None, cx); hub.update(cx, |hub, _| hub.trouble = Some(t!("Entra en GitHub con «gh auth login».").into())); }
        "stale" => hub.update(cx, |hub, _| hub.trouble = Some(t!("No hay conexión con GitHub.").into())),
        "type" => if let Some(card) = hub.read(cx).card.as_ref().and_then(|c| c.upgrade()) { let field = card.read(cx).field.clone(); field.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)); },
        "going" | "failed" => if let Some((a, b)) = more.split_once(' ') {
            let (name, shown, failed) = if word == "going" { (b, a.parse().unwrap_or(0), None) } else { (a, 0, Some(b.to_owned())) };
            hub.update(cx, |hub, cx| {
                let known = hub.list.iter().flatten().find(|r| r.name == name).cloned();
                hub.works.retain(|w| w.repo.name != name);
                hub.works.push(Work { repo: known.unwrap_or_else(|| Repo { name: name.into(), ..Repo::default() }), going: Going::default(), shown, failed });
                cx.notify();
            });
        },
        "real" => {
            let (name, me) = (more.rsplit('/').next().unwrap_or(more).to_owned(), cx.entity().downgrade());
            let (repo, from) = (Repo { name: format!("alex/{name}"), ..Repo::default() }, (more.to_owned(), format!("{name}-copia")));
            // The room is being changed now, and it is asked where it goes.
            window.defer(cx, move |window, cx| bring(&me, repo, from, window, cx));
        }
        "say" => { let hub = hub.read(cx); eprintln!("newproject: {:?} | proyecto {:?} | aviso {:?}", hub.works.iter().map(|w| (&w.repo.name, w.shown, &w.failed)).collect::<Vec<_>>(), room.new.project, room.notice); }
        _ => {}
    }
    cx.notify();
    true
}
