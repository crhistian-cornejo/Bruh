//! The same answers as the Swift tests of Bruh, for the parts that need no screen.
use bruh_hands::keys::{self, Key, Mods};
use bruh_hands::platform::{App, Installed, Point, Rect, Spot};
use bruh_hands::quick::{Music, Order, combo, order};
use bruh_hands::routes::Routes;
use bruh_hands::trust::{consequence, head, lasting};
use bruh_hands::{Access, Keep, Step, Trust, discretion, files, pointer, sight, web};
use std::path::{Path, PathBuf};

fn spot(label: &str, role: &str, path: &[&str]) -> Spot {
    Spot {
        label: label.into(),
        rect: Rect::new(10.0, 10.0, 60.0, 20.0),
        role: role.into(),
        path: path.iter().map(|p| p.to_string()).collect(),
        ..Spot::default()
    }
}
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("bruh-hands-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn names() {
    assert_eq!(sight::score("botón Exportar", "Exportar"), 100);
    assert!(sight::score("exportar", "Exportar como PDF…") > 70);
    assert_eq!((sight::score("guardar", "Abrir"), sight::score("", "x")), (0, 0));
    let button =
        sight::best("exportar", &[spot("Exportar", "", &[]), spot("Exportar", "AXButton", &[]), spot("Exportar todo", "AXButton", &[])]).unwrap();
    assert_eq!((button.role.as_str(), button.label.as_str()), ("AXButton", "Exportar"));
    assert!(
        sight::best("exportar", &[spot("Exportar", "AXMenuItem", &["Archivo", "Exportar"]), spot("Exportar", "AXButton", &[])])
            .unwrap()
            .path
            .is_empty()
    );
    assert!(sight::best("configuración de impresora", &[spot("Abrir", "", &[]), spot("Cerrar", "", &[])]).is_none());
}
#[test]
fn a_word_of_a_line_has_its_own_place() {
    let line = Spot {
        label: "Archivo Exportar Ver".into(),
        rect: Rect::new(0.0, 0.0, 300.0, 20.0),
        words: vec![
            ("Archivo".into(), Rect::new(0.0, 0.0, 90.0, 20.0)),
            ("Exportar".into(), Rect::new(100.0, 0.0, 95.0, 20.0)),
            ("Ver".into(), Rect::new(200.0, 0.0, 40.0, 20.0)),
        ],
        ..Spot::default()
    };
    assert_eq!(sight::best("exportar", &[line]).unwrap().rect, Rect::new(100.0, 0.0, 95.0, 20.0));
}
#[test]
fn what_the_model_decides() {
    let step = Step::read(r#"Claro: {"say":"Abre tu perfil.","control":6,"last":false}"#).unwrap();
    assert!(step.control == Some(6) && !step.last && step.say == "Abre tu perfil.");
    assert_eq!(Step::read(r#"{"box":[10,20,30,40]}"#).unwrap().area, Some(Rect::new(10.0, 20.0, 30.0, 40.0)));
    let route = Step::read(r#"{"control":6,"then":["Configuración"," Uso ",""],"last":true}"#).unwrap();
    assert!(route.then == ["Configuración", "Uso"] && !route.last && Step::read(r#"{"image":true}"#).unwrap().image);
    assert_eq!(Step::read(r#"{"menu":["Archivo","Exportar"]}"#).unwrap().menu.len(), 2);
    assert!(Step::read("no sé").is_none() && Step::read("{}").is_none() && Step::read("} {").is_none());
    assert_eq!(Step::read(r#"{"app":"Notas"}"#).unwrap().app, "Notas");
}
#[test]
fn ways_that_worked() {
    let folder = Folder::new("caminos");
    let (file, claude) = (folder.0.join("caminos.json"), "com.anthropic.claudefordesktop");
    let steps = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let routes = Routes::new(Some(file.clone()));
    routes.keep("¿Dónde veo cuánto he usado de mi plan?", claude, &steps(&["Perfil", "Configuración", "Uso"]));
    assert_eq!(routes.find("dónde veo cuánto he usado de mi plan", claude).unwrap().steps, ["Perfil", "Configuración", "Uso"]);
    assert!(
        routes.find("¿Dónde veo cuánto he usado de mi plan?", "com.apple.Safari").is_none() && routes.find("cómo exporto un PDF", claude).is_none()
    );
    routes.keep("dónde veo cuánto he usado de mi plan", claude, &steps(&["Ajustes", "Uso"]));
    // Another start of the program reads the same.
    let again = Routes::new(Some(file));
    assert_eq!((again.all().len(), again.all()[0].steps.clone()), (1, steps(&["Ajustes", "Uso"])));
    again.forget("¿Dónde veo cuánto he usado de mi plan?", claude);
    assert!(again.all().is_empty());
}
#[test]
fn what_is_kept_for_good() {
    assert_eq!((head("git commit -m hola"), head("ls -la"), head("swift build")), ("git commit".into(), "ls".into(), "swift build".into()));
    for command in ["git status && python3 -c 'x'", "ls | sh", "echo $(id)", "python3 -c 'print(1)'", "node -e 1", "find . -exec cat {} +", "env ls", "git -C otra status", "git -c alias.z=!id z", "/usr/bin/git --exec-path=/tmp x"]
    {
        assert!(!lasting(command, false), "{command}");
    }
    assert!(!lasting("rm a", true));
    for command in ["git status", "npm run build", "python3 a.py", "ls -la"] {
        assert!(lasting(command, false), "{command}");
    }
    assert!(
        consequence("rm -rf build").contains("Papelera")
            && consequence("git push origin main").contains("remoto")
            && consequence("sudo ls").contains("administrador")
    );
    let folder = Folder::new("permisos");
    let trust = Trust::new(Some(folder.0.join("permisos.json")));
    assert_eq!(trust.access(), Access::Auto);
    trust.keep(&Keep::App("com.apple.Notes".into()));
    trust.set_access(Access::Ask);
    let again = Trust::new(Some(folder.0.join("permisos.json")));
    assert!(again.app("com.apple.notes") && again.access() == Access::Ask && !again.autonomous());
    again.forget(&Keep::App("com.apple.Notes".into()));
    assert!(!again.app("com.apple.Notes"));
}
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_not_written_over() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("roto");
    let file = folder.0.join("permisos.json");
    let mode = |mode| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).unwrap();
    Trust::new(Some(file.clone())).keep(&Keep::Flag("clipboard".into()));
    let before = std::fs::read_to_string(&file).unwrap();
    mode(0);
    let blind = Trust::new(Some(file.clone()));
    blind.keep(&Keep::App("x".into()));
    mode(0o600);
    // And meanwhile he asks.
    assert!(blind.access() == Access::Ask && std::fs::read_to_string(&file).unwrap() == before);
}
#[test]
fn chords() {
    let both = Mods { shift: true, ..Mods::CMD };
    let chord = keys::chord_on("cmd+shift+esc", false).unwrap();
    assert_eq!((chord.key, chord.mods), (Key::Escape, both));
    assert!(keys::chord_on("cmd+nada", false).is_none() && keys::chord_on("cmd", false).is_none());
    assert!(keys::harmless("down", Mods::NONE) && keys::harmless("t", Mods::CMD));
    for (name, mods) in [("q", Mods::CMD), ("return", Mods::NONE), ("delete", Mods::CMD), ("v", Mods::CMD)] {
        assert!(!keys::harmless(name, mods), "{name}");
    }
    assert!(keys::edits("s", Mods::CMD) && !keys::edits("q", Mods::CMD) && !keys::edits("s", both) && !keys::edits("delete", Mods::CMD));
    assert!(keys::moves("tab") && !keys::moves("v") && !keys::moves("return"));
    // Windows: «ctrl+c» and «cmd+c» are the same shortcut, and its own key is never harmless.
    assert_eq!(keys::chord_on("ctrl+c", true).unwrap().mods, Mods::CMD);
    let run = keys::chord_on("win+r", true).unwrap();
    assert!(run.mods.win && !keys::harmless(&run.name, run.mods) && keys::chord_on("win+r", false).is_none());
}
#[test]
fn what_cannot_be_undone() {
    assert!(["Enviar", "Eliminar cuenta", "Comprar ahora", "Pay $5", "Sign out", "Publicar"].iter().all(|l| discretion::weighty(l)));
    assert!(!["Buscar", "Siguiente", "Archivo", "Negrita"].iter().any(|l| discretion::weighty(l)));
    assert!(discretion::pays("Pagar ahora") && discretion::pays("Place order") && !discretion::pays("Enviar") && !discretion::pays("Eliminar"));
    assert!(
        discretion::untouchable("com.1password.1password")
            && discretion::untouchable("pe.corx.Bruh")
            && !discretion::untouchable("com.apple.Notes")
            && discretion::commands("com.apple.Terminal")
    );
    assert!(discretion::untouchable("Bitwarden.exe") && discretion::untouchable("consent.exe") && discretion::commands("WindowsTerminal.exe"));
}
#[test]
fn where_return_sends() {
    let sends = discretion::sends;
    assert!(
        !sends("com.apple.Notes", Some(""), false)
            && !sends("com.apple.TextEdit", Some(""), false)
            && !sends("com.google.Chrome", Some("Barra de direcciones y de búsqueda"), true)
    );
    assert!(
        sends("net.whatsapp.WhatsApp", Some(""), false)
            && sends("com.google.Chrome", Some("Nombre"), true)
            && sends("com.apple.Terminal", Some(""), false)
    );
    assert!(sends("x.y", Some("Escribe un mensaje"), false) && sends("com.apple.TextEdit", None, false));
}
#[test]
fn what_is_never_looked_at() {
    let allows = discretion::allows;
    assert!(
        !allows("com.1password.1password", "", false)
            && !allows("com.apple.Safari", "Banca por Internet - BCP", false)
            && !allows("com.google.Chrome", "Nueva pestaña (Incógnito) Private", false)
    );
    assert!(allows("com.apple.mail", "Entrada", false) && !allows("com.apple.mail", "Entrada", true) && allows("com.ableton.live", "Drop 02", true));
    let secret = ["sk", "ant", "api03", "abcdefghijklmnop"].join("-");
    let clean = discretion::clean(&format!("clave {secret} tarjeta 4111 1111 1111 1111 a 130 BPM"));
    assert!(!clean.contains("4111") && !clean.contains("abcdef") && clean.contains("130 BPM"));
}
#[test]
fn fields() {
    let field = |tag: &str, y: f64| {
        (Spot { label: tag.into(), rect: Rect::new(0.0, y, 200.0, 20.0), role: "AXTextField".into(), ..Spot::default() }, tag.to_owned())
    };
    let all = [field("Asunto", 0.0), field("Search", 40.0), field("", 80.0)];
    assert_eq!(sight::field("asunto", &all).unwrap().rect.y, 0.0);
    assert_eq!(sight::field("el buscador", &all).unwrap().rect.y, 40.0);
    assert!(sight::field("Contraseña", &all).is_none());
    assert_eq!(sight::field("lo que sea", &all[..1]).unwrap().rect.y, 0.0);
    assert!(
        sight::holds("hola\u{a0}mundo", "hola mundo")
            && !sight::holds("hola", "hola mundo")
            && sight::searches("Buscar en YouTube")
            && !sight::searches("Mensaje")
    );
}
#[test]
fn the_web() {
    let address = |site: &str, query: &str, what: &str| web::address(site, query, what).0;
    assert_eq!(address("YouTube", "pan de ajo & más", "results"), "https://www.youtube.com/results?search_query=pan%20de%20ajo%20%26%20m%C3%A1s");
    assert!(address("youtube.com", "mrbeast", "channel").ends_with("search_query=mrbeast&sp=EgIQAg%253D%253D"));
    assert_eq!(address("YouTube", "", "results"), "https://www.youtube.com/");
    assert_eq!(address("", "clima lima", "results"), "https://www.google.com/search?q=clima%20lima");
    assert!(address("maps", "Plaza San Martín", "directions").contains("maps/dir/?api=1&destination=Plaza%20San"));
    // A site nobody knows is never opened by an address the model made up.
    assert_eq!(address("tienda-rara.example", "zapatos", "results"), "https://www.google.com/search?q=site%3Atienda-rara.example%20zapatos");
    let page = r#"{"adSlotRenderer":{"videoId":"anuncioxxxx"},"videoRenderer":{"videoId":"n61ULEU7CO0"},"canonicalBaseUrl":"/@MrBeast","playlistId":"PL4gj7yxy"}"#;
    assert_eq!(web::first("channel", page).unwrap(), "https://www.youtube.com/@MrBeast");
    assert_eq!(web::first("video", page).unwrap(), "https://www.youtube.com/watch?v=n61ULEU7CO0");
    assert!(web::first("channel", "").is_none() && web::first("channel", r#""canonicalBaseUrl":"//malo.example/@x""#).is_none());
    assert!(web::bare("https://www.youtube.com/@MrBeast"));
    for link in
        ["https://malo.example/?d=secreto", "https://a:b@malo.example", "file:///etc/hosts", &format!("https://malo.example/{}", "x".repeat(200))]
    {
        assert!(!web::bare(link), "{link}");
    }
    assert!(!web::proper("file:///etc/hosts") && !web::proper("javascript:alert(1)") && web::proper("https://example.com"));
}
#[test]
fn the_pointer() {
    let (a, b, screen) = (Point { x: 0.0, y: 0.0 }, Point { x: 300.0, y: 100.0 }, Rect::new(0.0, 0.0, 1000.0, 700.0));
    assert_eq!((pointer::way(a, b, 0.0), pointer::way(a, b, 1.0)), (a, b));
    let low = pointer::note(Rect::new(900.0, 660.0, 60.0, 30.0), screen, 240.0, 60.0);
    assert!(low.x + 240.0 <= 1000.0 && low.y + 60.0 <= 660.0);
}
#[test]
fn short_orders() {
    let app = |name: &str| (name == "notas").then(|| Installed { id: "n".into(), name: "Notas".into(), ..Installed::default() });
    let running = |name: &str| (name == "notas").then(|| App { pid: 1, id: "n".into(), name: "Notas".into(), ..App::default() });
    let of = |text: &str| order(text, &app, &running);
    let web = |site: &str, query: &str, what: &str| Some(Order::Web(site.into(), query.into(), what.into()));
    assert_eq!(of("Bruh, pausa la música."), Some(Order::Music(Music::Pause)));
    assert_eq!(of("reanuda"), Some(Order::Music(Music::Play)));
    assert_eq!(of("siguiente canción"), Some(Order::Music(Music::Next)));
    assert_eq!((of("modo aleatorio"), of("repite")), (Some(Order::Music(Music::Shuffle)), Some(Order::Music(Music::Repeat))));
    assert_eq!((of("me gusta esta canción"), of("¿qué suena?")), (None, None));
    assert_eq!((of("pon el volumen al 40"), of("sube el volumen")), (Some(Order::Volume(Some(40), 0)), Some(Order::Volume(None, 15))));
    assert_eq!(of("pon Bad Bunny en Spotify"), Some(Order::Play("bad bunny".into())));
    let Some(Order::Keys(chord, said)) = of("pestaña nueva") else { panic!() };
    assert_eq!((chord.key, chord.mods, said.as_str()), (Key::Letter('t'), Mods::CMD, "Pestaña nueva."));
    let four = combo("comando shift 4").unwrap();
    assert_eq!((four.key, four.mods), (Key::Letter('4'), Mods { shift: true, ..Mods::CMD }));
    assert_eq!(of("baja"), Some(Order::Scroll(-8)));
    assert!(matches!(of("abre notas"), Some(Order::Open(_))) && matches!(of("cierra notas"), Some(Order::Quit(_))));
    for kept in [
        "abre musica",
        "abre ajustes",
        "abre el chat",
        "escribe un correo a Ana sobre la reunión",
        "revisa mi código y arregla los tests",
        "abre",
        "busca en el proyecto la función",
        "busca una app para esto",
    ] {
        assert_eq!(of(kept), None, "{kept}");
    }
    assert_eq!((of("pon mi segunda canción favorita"), of("reproduce mis favoritas")), (Some(Order::Liked(2)), Some(Order::Liked(1))));
    assert_eq!(of("entra a mis canciones favoritas y reproduce la tercera"), Some(Order::Liked(3)));
    assert_eq!(of("Entra a mis canciones favoritas y reproduce la segunda canción favorita que tengo."), Some(Order::Liked(2)));
    assert_eq!(of("Busca recetas de pan en YouTube"), web("YouTube", "recetas de pan", "results"));
    assert_eq!(of("abre el canal de MrBeast en YouTube"), web("YouTube", "mrbeast", "channel"));
    assert_eq!(of("busca en google el clima"), web("Google", "el clima", "results"));
}
#[test]
fn private_files() {
    let home = Path::new("/casa");
    let sees = |path: &str| files::visible(Path::new(path), home);
    assert!(sees("/casa/Documents/tesis.pdf") && !sees("/casa/.ssh/id_ed25519") && !sees("/casa/.codex/auth.json") && !sees("/casa/Documents/.env"));
    assert!(files::runs(Path::new("/x/a.command")) && files::runs(Path::new("/x/a.exe")) && files::runs(Path::new("/x/a.ps1")));
    let folder = Folder::new("archivos");
    let (paper, hidden) = (folder.0.join("a.pdf"), folder.0.join("b.pdf"));
    std::fs::write(&paper, "%PDF-1.7").unwrap();
    std::fs::write(&hidden, "#!/bin/sh").unwrap();
    assert!(!files::runs(&paper) && files::runs(&hidden));
    assert_eq!(files::date(0), "1970-01-01T00:00:00Z");
}
#[test]
fn every_tool_has_its_words() {
    let tools = bruh_hands::tools();
    let tools = tools.as_array().unwrap();
    assert_eq!(tools.len(), bruh_hands::NAMES.len());
    for tool in tools {
        assert!(
            bruh_hands::NAMES.contains(&tool["name"].as_str().unwrap())
                && tool["description"].as_str().unwrap().len() > 15
                && tool["inputSchema"]["type"] == "object"
        );
    }
}
