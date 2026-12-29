//! Short orders that need no model: open an app, a key, the volume, the page. They answer at once.
//! Anything they do not understand goes on to the model as before.
use crate::hands::{GENERIC, Hands, named};
use crate::keys::{Chord, Key, Mods};
use crate::platform::{App, Grant, Installed, Place};
use crate::sight::fold;
use crate::web;
use regex::Regex;
use std::sync::LazyLock;

/// Words that name something of Bruh's own, which his other commands handle.
const OWN: [&str; 14] = [
    "ajustes",
    "musica",
    "la musica",
    "el chat",
    "la burbuja",
    "los agentes",
    "google flow",
    "flow",
    "proyecto",
    "el proyecto",
    "en finder",
    "bubble",
    "el bubble",
    "un bubble",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Music {
    Play,
    Pause,
    Next,
    Previous,
    Shuffle,
    Repeat,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Open(Installed),
    Quit(App),
    Keys(Chord, String),
    /// Lines, down when negative.
    Scroll(i32),
    /// The music is of another part of Bruh.
    Music(Music),
    Play(String),
    /// The favourite song of that number.
    Liked(usize),
    Volume(Option<u8>, i32),
    Lock,
    Web(String, String, String),
    Place(Place),
    /// What is in front.
    Look,
}
/// «Bruh, abre Safari por favor.» → «abre safari».
pub fn plain(text: &str) -> String {
    static MARKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[¡!¿?.,;:]").unwrap());
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(oye |hey )?bruh\b").unwrap());
    static PLEASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(por favor|porfa|porfavor)\b").unwrap());
    let line = fold(text);
    let line = MARKS.replace_all(&line, " ");
    let line = NAME.replace(&line, "");
    PLEASE.replace_all(&line, "").split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn matches(name: &str, wanted: &str) -> bool {
    let (a, b) = (plain(name), ["la app ", "la aplicacion ", "el ", "la "].iter().find_map(|s| wanted.strip_prefix(s)).unwrap_or(wanted));
    !b.is_empty() && (a == b || (b.chars().count() >= 4 && a.starts_with(b)))
}
fn chord(key: Key, mods: Mods) -> Chord {
    Chord { key, mods, name: String::new() }
}
/// «comando shift 4» → the key and its modifiers.
pub fn combo(words: &str) -> Option<Chord> {
    let (mut mods, mut key) = (Mods::NONE, None);
    for word in words.split(' ') {
        match word {
            "comando" | "command" | "cmd" | "cmnd" => mods.cmd = true,
            "shift" | "mayus" | "mayusculas" => mods.shift = true,
            "opcion" | "option" | "alt" => mods.alt = true,
            "control" | "ctrl" if cfg!(windows) => mods.cmd = true,
            "control" | "ctrl" => mods.ctrl = true,
            "mas" | "y" | "+" | "la" | "tecla" => {}
            _ => {
                let mut letters = word.chars();
                let found = match word {
                    "enter" | "intro" | "return" => Key::Return,
                    "tab" | "tabulador" => Key::Tab,
                    "espacio" => Key::Space,
                    "borrar" => Key::Delete,
                    "escape" | "esc" => Key::Escape,
                    "izquierda" => Key::Left,
                    "derecha" => Key::Right,
                    "abajo" => Key::Down,
                    "arriba" => Key::Up,
                    "coma" => Key::Letter(','),
                    "punto" => Key::Letter('.'),
                    _ => Key::Letter(letters.next().filter(|l| l.is_ascii_alphanumeric() && letters.next().is_none())?),
                };
                if key.replace(found).is_some() {
                    return None;
                }
            }
        }
    }
    key.map(|key| chord(key, mods))
}
fn pressed(line: &str) -> Option<(Chord, &'static str)> {
    let letter = |l: char| chord(Key::Letter(l), Mods::CMD);
    let win = cfg!(windows);
    let (back, on) = if win {
        (chord(Key::Left, Mods { alt: true, ..Mods::NONE }), chord(Key::Right, Mods { alt: true, ..Mods::NONE }))
    } else {
        (letter('['), letter(']'))
    };
    let whole = if win { chord(Key::F(11), Mods::NONE) } else { chord(Key::Letter('f'), Mods { ctrl: true, ..Mods::CMD }) };
    Some(match line {
        "pestana nueva" | "nueva pestana" | "abre una pestana" | "abre una pestana nueva" => (letter('t'), mark!("Pestaña nueva.")),
        "cierra la pestana" | "cierra esta pestana" => (letter('w'), mark!("Cerré la pestaña.")),
        "recarga" | "recarga la pagina" | "actualiza la pagina" => (letter('r'), mark!("Recargando.")),
        "atras" | "vuelve atras" | "pagina anterior" => (back, mark!("Atrás.")),
        "adelante" | "pagina siguiente" => (on, mark!("Adelante.")),
        "pantalla completa" | "ponlo en pantalla completa" => (whole, mark!("Pantalla completa.")),
        "sal de pantalla completa" => (whole, mark!("Fuera de pantalla completa.")),
        "guarda" | "guardalo" => (letter('s'), mark!("Guardado.")),
        "deshaz" | "deshacer" => (letter('z'), mark!("Deshecho.")),
        "copia" | "copialo" => (letter('c'), mark!("Copiado.")),
        "pega" | "pegalo" => (letter('v'), mark!("Pegado.")),
        "selecciona todo" => (letter('a'), mark!("Todo seleccionado.")),
        "busca en la pagina" => (letter('f'), mark!("Buscando en la página.")),
        "nueva ventana" => (letter('n'), mark!("Ventana nueva.")),
        "cierra la ventana" => (letter('w'), mark!("Cerré la ventana.")),
        "oculta la app" if !win => (letter('h'), mark!("Oculta.")),
        _ => return None,
    })
}
/// «busca recetas de pan en YouTube», «abre el canal de MrBeast», «abre YouTube».
fn site(line: &str, app: &dyn Fn(&str) -> Option<Installed>) -> Option<Order> {
    static CHANNEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:abre|abreme|pon|ponme|entra a|entra en|ve a) (?:el |un )?canal (?:de youtube )?(?:de |llamado )?(.+?)(?: en youtube| de youtube)?$",
        )
        .unwrap()
    });
    static IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:busca|buscame|busca me) (?:en|por) ([a-z ]+?) (.+)$").unwrap());
    static AT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:busca|buscame|busca me) (.+) en ([a-z ]+)$").unwrap());
    static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:abre|abreme|entra a|entra en|ve a) (.+)$").unwrap());
    let to = |site: &str, query: &str, what: &str| Some(Order::Web(site.into(), query.into(), what.into()));
    if let Some(p) = CHANNEL.captures(line).filter(|p| &p[1] != "youtube") {
        return to("YouTube", &p[1], "channel");
    }
    if let Some((site, p)) = IN.captures(line).and_then(|p| Some((web::site(&p[1])?, p))) {
        return to(site.name, &p[2], "results");
    }
    if let Some((site, p)) = AT.captures(line).and_then(|p| Some((web::site(&p[2])?, p))) {
        return to(site.name, &p[1], "results");
    }
    // An app of the computer with that name goes first.
    let p = OPEN.captures(line)?;
    let site = web::site(&p[1]).filter(|_| !["la web", "web", "internet", "buscador", "noticias"].contains(&&p[1]) && app(&p[1]).is_none())?;
    to(site.name, "", "results")
}
/// What the words ask for, or nothing to leave them to the model.
pub fn order(text: &str, app: &dyn Fn(&str) -> Option<Installed>, running: &dyn Fn(&str) -> Option<App>) -> Option<Order> {
    let line = plain(text);
    let line = line.as_str();
    let count = line.split(' ').count();
    if line.is_empty() || count > 16 {
        return None;
    }
    // Music. «Pon mi segunda canción favorita», «reproduce mis favoritas».
    static LIKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(favorit[ao]s?|me gusta|guardad[ao]s)\b").unwrap());
    static PUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(pon|ponme|reproduce|toca|dale|entra)").unwrap());
    if LIKED.is_match(line) && PUT.is_match(line) {
        const ORDINALS: [(&str, usize); 11] = [
            ("primera", 1),
            ("segunda", 2),
            ("tercera", 3),
            ("cuarta", 4),
            ("quinta", 5),
            ("sexta", 6),
            ("septima", 7),
            ("octava", 8),
            ("novena", 9),
            ("decima", 10),
            ("ultima", 1),
        ];
        let named = ORDINALS.iter().find(|o| line.contains(o.0)).map(|o| o.1);
        return Some(Order::Liked(named.or_else(|| line.split(' ').find_map(|w| w.parse().ok())).unwrap_or(1)));
    }
    if count > 9 {
        return None;
    }
    let rest = |starts: &[&str]| starts.iter().find_map(|s| line.strip_prefix(s)?.strip_prefix(' '));
    let is = |all: &[&str]| all.contains(&line);
    if let Some(web) = site(line, app) {
        return Some(web);
    }
    if let Some((chord, said)) = pressed(line) {
        return Some(Order::Keys(chord, bruh_lang::tr(said).into()));
    }
    if let Some((words, chord)) = rest(&["pulsa", "presiona", "aprieta", "teclea"]).and_then(|w| Some((w, combo(w)?))) {
        return Some(Order::Keys(chord, tf!("Pulsé {words}.", words = words)));
    }
    // The window.
    let place = match line {
        "minimiza" | "minimiza la ventana" | "oculta la app" => Some(Place::Minimized),
        "maximiza" | "maximiza la ventana" => Some(Place::Full),
        "mueve a la izquierda" => Some(Place::Left),
        "mueve a la derecha" => Some(Place::Right),
        "centra la ventana" => Some(Place::Center),
        _ => None,
    };
    if let Some(place) = place {
        return Some(Order::Place(place));
    }
    if is(&["que ves", "mira la pantalla"]) {
        return Some(Order::Look);
    }
    // The page.
    if is(&["baja", "baja la pagina", "desplaza abajo", "scroll abajo", "mas abajo", "sigue bajando", "bajale"]) {
        return Some(Order::Scroll(-8));
    }
    if is(&["sube", "sube la pagina", "desplaza arriba", "scroll arriba", "mas arriba", "subele"]) {
        return Some(Order::Scroll(8));
    }
    // Pause and play say which they want: a second «pausa» must not start the song again.
    let music: [(&[&str], Music); 6] = [
        (&["pausa", "pausa la musica", "para la musica", "deten la musica", "pausala", "pon pausa", "pausa la cancion"], Music::Pause),
        (&["reanuda", "reanuda la musica", "sigue la musica", "play", "dale play", "continua la musica", "pon play"], Music::Play),
        (
            &[
                "aleatorio",
                "modo aleatorio",
                "pon aleatorio",
                "quita el aleatorio",
                "mezcla las canciones",
                "activa el aleatorio",
                "desactiva el aleatorio",
            ],
            Music::Shuffle,
        ),
        (
            &["repite", "repetir", "modo repetir", "pon repetir", "quita el repetir", "repite la lista", "activa repetir", "desactiva repetir"],
            Music::Repeat,
        ),
        (&["siguiente", "siguiente cancion", "pasa la cancion", "salta la cancion", "otra cancion", "la siguiente"], Music::Next),
        (&["anterior", "cancion anterior", "la anterior", "vuelve a la cancion anterior"], Music::Previous),
    ];
    if let Some((_, what)) = music.iter().find(|m| is(m.0)) {
        return Some(Order::Music(*what));
    }
    if is(&["sube el volumen", "subele el volumen", "mas volumen", "sube volumen", "subele volumen"]) {
        return Some(Order::Volume(None, 15));
    }
    if is(&["baja el volumen", "bajale el volumen", "menos volumen", "baja volumen", "bajale volumen"]) {
        return Some(Order::Volume(None, -15));
    }
    if is(&["silencia", "silencio", "mutea", "silencia el mac", "silencia el pc", "quita el sonido"]) {
        return Some(Order::Volume(Some(0), 0));
    }
    if let Some(level) = rest(&["volumen al", "volumen a", "pon el volumen al", "pon el volumen a", "volumen"])
        .and_then(|l| l.replace('%', "").trim().parse::<i64>().ok())
    {
        return Some(Order::Volume(Some(level.clamp(0, 100) as u8), 0));
    }
    if let Some(song) = rest(&["pon", "reproduce", "ponme", "toca"]).filter(|s| !["pausa", "play", "la musica", "musica", "el volumen"].contains(s)) {
        static WHERE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+(en|de) (spotify|apple music|musica)$").unwrap());
        let what = WHERE.replace(song, "").into_owned();
        if !what.is_empty() && (!what.starts_with("el ") || what.chars().count() > 4) {
            return Some(Order::Play(what));
        }
    }
    if is(&["bloquea la pantalla", "bloquea el mac", "bloquea la mac", "bloquea el pc", "bloquea la pc", "bloquea"]) {
        return Some(Order::Lock);
    }
    // Apps.
    if let Some(found) = rest(&["abre", "abrir", "lanza", "inicia", "ve a", "cambia a", "pasa a", "vuelve a", "muestrame", "muestra"])
        .filter(|n| !OWN.contains(n))
        .and_then(app)
    {
        return Some(Order::Open(found));
    }
    rest(&["cierra", "sal de", "quita", "cierra la app", "cierra la aplicacion"]).filter(|n| !OWN.contains(n)).and_then(running).map(Order::Quit)
}

/// What a short order did.
#[derive(Clone, Debug, PartialEq)]
pub enum Quick {
    /// It is done, and this is what to say.
    Said(String),
    /// It is of the music: `Music`, `Play` or `Liked`.
    Music(Order),
}
impl Hands {
    /// Every app, by the name the user sees.
    fn called(&self, wanted: &str) -> Option<Installed> {
        if GENERIC.contains(&wanted) {
            return self.0.os.standard();
        }
        let exact = wanted.strip_prefix("la app ").or_else(|| wanted.strip_prefix("la aplicacion ")).unwrap_or(wanted);
        let all = self.0.os.installed();
        let by = |test: &dyn Fn(&str) -> bool| all.iter().find(|a| test(&a.name) || a.others.iter().any(|n| test(n))).cloned();
        by(&|n| plain(n) == exact).or_else(|| by(&|n| matches(n, wanted)))
    }
    /// Every app of this computer, for «@».
    pub fn installed(&self) -> Vec<Installed> { self.0.os.installed() }
    pub fn order(&self, text: &str) -> Option<Order> {
        order(text, &|name| self.called(name), &|name| {
            self.0.os.apps().into_iter().find(|a| !crate::discretion::own(&a.id) && matches(&a.name, name))
        })
    }
    /// What the user said, done if it was a short order.
    pub fn quick(&self, text: &str) -> Option<Quick> {
        let order = self.order(text)?;
        Some(match order {
            Order::Music(_) | Order::Play(_) | Order::Liked(_) => Quick::Music(order),
            order => Quick::Said(self.obey(order)),
        })
    }
    /// Does an order that is not of the music and says what happened. It may launch or press: not on the thread that draws.
    pub fn obey(&self, order: Order) -> String {
        let os = &self.0.os;
        let able = |what: &str| {
            if os.has(Grant::Accessibility) { None } else { Some(tf!("Para {what} necesito Accesibilidad, en Ajustes → Permisos.", what = what)) }
        };
        match order {
            Order::Open(app) => {
                if let Err(why) = self.check_app(&app.id) { return why; }
                if os.launch(&app) {
                    tf!("Abriendo {}.", app.name)
                } else {
                    tf!("No se pudo abrir {}.", app.name)
                }
            }
            Order::Quit(app) => {
                if let Err(why) = self.check_window(&app) { return why; }
                if os.quit(&app) {
                    tf!("Cerrando {}.", named(&app, t!("la app")))
                } else {
                    t!("No se dejó cerrar.").into()
                }
            }
            Order::Keys(chord, said) => match (able(t!("pulsar teclas")), self.front()) {
                (Some(why), _) => why,
                (_, Err(_)) => t!("No hay una app delante.").into(),
                (_, Ok(app)) if os.keys(&app, &chord) => said,
                _ => t!("No pude pulsar esas teclas.").into(),
            },
            Order::Scroll(lines) => match (able(t!("mover la página")), self.front()) {
                (Some(why), _) => why,
                (_, Err(_)) => t!("No hay una app delante.").into(),
                (_, Ok(app)) => {
                    let moved = os
                        .window(&app)
                        .map(|w| w.rect.middle())
                        .filter(|m| os.covers(&app, *m))
                        .is_some_and(|m| os.scroll(&app, m, lines > 0, f64::from(lines.abs()) * 40.0));
                    if !moved {
                        t!("No pude mover la página.").into()
                    } else if lines < 0 {
                        t!("Bajando.").into()
                    } else {
                        t!("Subiendo.").into()
                    }
                }
            },
            Order::Volume(level, change) => {
                if !os.volume(level, change) {
                    return t!("No pude cambiar el volumen.").into();
                }
                match level {
                    Some(0) => t!("Silenciado.").into(),
                    Some(level) => tf!("Volumen al {level} %.", level = level),
                    None if change > 0 => t!("Más volumen.").into(),
                    None => t!("Menos volumen.").into(),
                }
            }
            Order::Web(site, query, what) => {
                let me = self.clone();
                let said = match (query.is_empty(), what.as_str()) {
                    (true, _) => tf!("Abriendo {site}.", site = site),
                    (_, "channel") => tf!("Abriendo el canal «{query}».", query = query),
                    _ => tf!("Buscando «{query}» en {site}.", query = query, site = site),
                };
                std::thread::spawn(move || me.site(&site, &query, &what, None));
                said
            }
            Order::Lock => {
                if let Some(why) = able(t!("bloquear la pantalla")) {
                    return why;
                }
                if os.lock() { t!("Pantalla bloqueada.").into() } else { t!("No pude bloquear la pantalla.").into() }
            }
            Order::Place(place) => self.arrange(place),
            Order::Look => {
                let Ok(app) = self.front() else { return t!("No hay una aplicación activa.").into() };
                let name = named(&app, t!("una app"));
                if !os.has(Grant::Accessibility) {
                    return tf!("Está abierta {name}. Para ver sus controles necesito el permiso de Accesibilidad.", name = name);
                }
                match os.window(&app).map(|w| w.title) {
                    None => tf!("La aplicación activa es {name}.", name = name),
                    Some(title) if title.is_empty() => tf!("Estás en {name}.", name = name),
                    Some(title) => tf!("Estás en {name}, en la ventana {title}.", name = name, title = title),
                }
            }
            Order::Music(_) | Order::Play(_) | Order::Liked(_) => String::new(),
        }
    }
}
