//! The settings, in the place of the whole window, as `SettingsView.swift`: a bar with a search field and the pages, and the page
//! under its name with the buttons to go back and forward. Only the pages that have something to set are in the bar.
mod accounts;
pub mod automations;
mod bar;
mod browser;
mod computer;
mod git;
mod company;
mod connectors;
pub(crate) mod kit;
mod layout;
mod memory;
mod more_accounts;
mod pages;
mod roots;
mod trust;
pub mod vault;
mod bring;

use super::*;
use crate::feel::{Moving, ease_out};
use gpui_component::input::{InputEvent, InputState};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Accounts, General, Avatar, Look, Sound, Music, Trust, Memory, Projects, Companion, Connectors, Computer, Phone, Automations, Live, Keys }
/// The accounts go apart, over these. Each group with its title.
pub const GROUPS: [(&str, &[Page]); 4] = [
    (mark!("Personalizar"), &[Page::General, Page::Avatar, Page::Look, Page::Sound, Page::Music]),
    (mark!("Trabajo"), &[Page::Trust, Page::Memory, Page::Projects, Page::Companion]),
    (mark!("Conexiones"), &[Page::Connectors, Page::Computer, Page::Phone]),
    (mark!("Herramientas"), &[Page::Automations, Page::Live, Page::Keys]),
];
impl Page {
    pub fn title(self) -> &'static str { bruh_lang::tr(self.name()) }
    fn name(self) -> &'static str { match self { Page::Accounts => mark!("Cuentas"), Page::General => mark!("General"), Page::Avatar => mark!("Avatar"), Page::Look => mark!("Fondo"), Page::Sound => mark!("Voz y sonidos"), Page::Music => mark!("Música"), Page::Trust => mark!("Permisos"), Page::Memory => mark!("Memoria"), Page::Projects => mark!("Proyectos y Git"), Page::Companion => mark!("Compañía"), Page::Connectors => mark!("Conectores y contraseñas"), Page::Computer => mark!("Control del equipo"), Page::Phone => mark!("Acceso remoto"), Page::Automations => mark!("Automatizaciones"), Page::Live => mark!("En vivo"), Page::Keys => mark!("Atajos") } }
    pub fn symbol(self) -> &'static str { match self { Page::Accounts => "circle-user-round", Page::General => "settings", Page::Avatar => "face-slightly-smiling", Page::Look => "mountain", Page::Sound => "volume-2", Page::Music => "music", Page::Trust => "shield-check", Page::Memory => "brain", Page::Projects => "folder", Page::Companion => "eye", Page::Connectors => "puzzle", Page::Computer => "monitor", Page::Phone => "smartphone", Page::Automations => "calendar-clock", Page::Live => "audio-lines", Page::Keys => "keyboard" } }
    /// The page of that name, and what lights up in it when the name is of one of its parts.
    #[cfg(feature = "puppet")]
    pub fn named(name: &str) -> Option<(Page, Option<&'static str>)> {
        let all = ["accounts", "general", "avatar", "look", "sound", "music", "trust", "memory", "projects", "companion", "connectors", "computer", "phone", "automations", "live", "keys"];
        let order = [Page::Accounts, Page::General, Page::Avatar, Page::Look, Page::Sound, Page::Music, Page::Trust, Page::Memory, Page::Projects, Page::Companion, Page::Connectors, Page::Computer, Page::Phone, Page::Automations, Page::Live, Page::Keys];
        let part = ["vault", "git", "screen", "browser"].iter().position(|n| *n == name).map(|i| (PARTS[i].2, Some(PARTS[i].3)));
        part.or_else(|| all.iter().position(|n| *n == name).map(|i| (order[i], None)))
    }
}
/// What had a page of its own and is now a part of another: its name, its icon, where it is and what lights up there. It is still asked for by its name.
pub const PARTS: [(&str, &str, Page, &str); 4] = [
    (mark!("Contraseñas"), "key", Page::Connectors, "Contraseñas"), ("Git", "git-branch", Page::Projects, "Git"),
    (mark!("Pantalla"), "app-window", Page::Computer, "Pantalla"), (mark!("Navegador"), "globe", Page::Computer, "Permitir el uso del navegador"),
];

/// Every setting that can be looked for, with the other words it may be asked by.
const SETTINGS: [(&str, Page, &str); 138] = [
    (mark!("Seguir al servidor"), Page::Projects, mark!("git fetch pull origin remoto actualizar commits nuevos worktree")),
    (mark!("Sesiones"), Page::Accounts, mark!("cuenta iniciar sesión modelo claude chatgpt límite uso")),
    (mark!("Varias cuentas"), Page::Accounts, mark!("cuenta trabajo personal otra segunda cambiar turnarse cupo claude chatgpt")),
    (mark!("Preparar las copias"), Page::Projects, mark!("worktree script instalar dependencias npm setup copia apartada")),
    (mark!("Tope de los subagentes"), Page::General, mark!("gasto límite tokens cupo agentes presupuesto")),
    (mark!("Tema"), Page::General, mark!("apariencia claro oscuro color")),
    (mark!("Fondo del chat"), Page::General, mark!("aspecto apariencia paisaje")),
    (mark!("Zoom"), Page::General, mark!("tamaño escala letra texto grande pequeño agrandar porcentaje apariencia")),
    (mark!("Tipo de letra"), Page::General, mark!("fuente tipografía font inter geist letra apariencia")),
    (mark!("Ancho del chat"), Page::General, mark!("columna ancho estrecho completo lectura conversación apariencia")),
    (mark!("Esquinas"), Page::General, mark!("bordes redondos radio radius cuadrado curvas apariencia")),
    (mark!("Iconos"), Page::General, mark!("estilo phosphor duotone normal regular trazos apariencia")),
    (mark!("Puntero de Bruh"), Page::General, mark!("ratón cursor flecha mouse apariencia")),
    (mark!("Dock de agentes"), Page::General, mark!("agentes grupos barra lateral ocultar borde izquierdo notch")),
    (mark!("Disposición de la barra"), Page::General, mark!("barra lateral dividida dividir agentes hilos juntos mezclada sidebar split")),
    (mark!("Páginas de la barra"), Page::General, mark!("barra lateral ocultar quitar iconos bandeja música automatizaciones sidebar")),
    (mark!("Páginas arriba"), Page::General, mark!("barra lateral lista iconos pie sidebar")),
    (mark!("Intro"), Page::General, mark!("enter tecla enviar interrumpir cola salto de línea añadir")),
    (if cfg!(target_os = "macos") { mark!("⌘ Intro") } else { mark!("Ctrl Intro") }, Page::General, mark!("enter tecla enviar interrumpir cola salto de línea añadir")),
    (if cfg!(target_os = "macos") { mark!("⌥ Intro") } else { mark!("Alt Intro") }, Page::General, mark!("enter tecla enviar interrumpir cola salto de línea añadir")),
    (mark!("Tamaño del código"), Page::General, mark!("letra fuente grande pequeño diff font size")),
    (mark!("Vista de los cambios"), Page::General, mark!("diff una dos columnas unificada dividida código")),
    (mark!("Colores de los cambios"), Page::General, mark!("diff daltonismo verde rojo azul naranja accesibilidad código")),
    (mark!("Plegar en las pull requests"), Page::General, mark!("pr ocultar pruebas base de datos generados archivos diff código")),
    (mark!("Diseño de la app"), Page::General, mark!("interfaz nueva clásica anterior ui ux vieja volver aspecto")),
    (mark!("Idioma"), Page::General, mark!("lengua language español english inglés chino 语言 中文")),
    (mark!("Splash y bienvenida"), Page::General, mark!("splash again ver de nuevo inicio onboarding bienvenida apariencia intro seda")),
    (mark!("Abrir al iniciar sesión"), Page::General, mark!("arranque encender inicio")),
    (mark!("Avisarme cuando termine"), Page::General, mark!("notificaciones aviso")),
    (mark!("Abrir las pull requests en Bruh"), Page::General, mark!("pr prs github enlace navegador link")),
    (mark!("Hablar desde la terminal"), Page::General, mark!("consola comando orden shell cli agentes grupos")),
    (mark!("Retomar al abrir"), Page::General, mark!("reanudar continuar seguir tareas interrumpidas cierre fallo reinicio")),
    (mark!("Seguir cuando vuelva la cuota"), Page::General, mark!("cuota límite agotada esperar reanudar continuar sola")),
    (mark!("Mostrar el proceso"), Page::General, mark!("razonamiento comandos cambios detalle pensamiento")),
    (mark!("Juntar los pasos"), Page::General, mark!("agrupar compacto resumir pasos tiempo respuesta final proceso")),
    (mark!("Sugerencias de respuesta"), Page::General, mark!("sugerencias prompt siguientes mensajes ideas contexto tab")),
    (mark!("Compactar el contexto"), Page::General, mark!("autocompactar compactación automática resumir tokens ventana memoria porcentaje límite")),
    (mark!("Archivar por inactividad"), Page::General, mark!("archivar autoarchivar inactividad horas tiempo automatico conversaciones comprimidas")),
    (mark!("Archivar también los chats"), Page::General, mark!("archivar autoarchivar chats sueltos sin carpeta manual automatico")),
    (mark!("Archivos en el notch"), Page::Music, mark!("bandeja arrastrar soltar archivos guardar")),
    (mark!("Hilos y agentes en el notch"), Page::Music, mark!("isla dinámica dynamic island tareas trabajando subagentes progreso cámara")),
    (mark!("Música en el notch"), Page::Music, mark!("canción reproductor cámara spotify")),
    (mark!("Porcentaje de uso"), Page::General, mark!("barra de menús límite cuota")),
    (mark!("Icono en color"), Page::General, mark!("barra de menús")),
    (mark!("Avisos de reinicio y reserva"), Page::General, mark!("barra de menús reset reinicio cuota reserva créditos aviso")),
    (mark!("Crédito de Claude Duet"), Page::General, mark!("barra de menús promoción uso")),
    (mark!("Introducción de inicio"), Page::General, mark!("splash inicio presentacion seda animacion intro")),
    (mark!("Bienvenida"), Page::General, mark!("primeros pasos tutorial configurar")),
    (mark!("Forma"), Page::Avatar, mark!("figura silueta aspecto cara")),
    (mark!("Estilo"), Page::Avatar, mark!("colorido blanco y negro color")),
    (mark!("Cambiar con su expresión"), Page::Avatar, mark!("colores ánimo")),
    (mark!("Paleta"), Page::Avatar, mark!("colores")),
    (mark!("Textura"), Page::Avatar, mark!("puntos ascii lisa")),
    (mark!("Mostrar busto"), Page::Avatar, mark!("cuerpo cabeza hombros")),
    (mark!("Tamaño"), Page::Avatar, mark!("grande pequeño")),
    (mark!("Posición"), Page::Avatar, mark!("borde sitio esquina pantalla mover")),
    (mark!("Se esconde en"), Page::Avatar, mark!("esconder ocultar pestaña")),
    (mark!("Paisajes"), Page::Look, mark!("fondo chat escenas animadas aurora dunas")),
    (mark!("Gradientes"), Page::Look, mark!("fondo degradado grano textura color difuminado")),
    (mark!("Letras en las esquinas"), Page::Look, mark!("trama ascii texto fondo sólido")),
    (mark!("Temas"), Page::Look, mark!("fondo colores paletas tema editor")),
    (mark!("Arte ASCII"), Page::Look, mark!("tema estaciones primavera verano otoño invierno nieve montañas desierto dunas zen torii bosque niebla observatorio estrellas dibujo")),
    (mark!("Mantener en el chat"), Page::Look, mark!("paisaje landscape chat conversación fondo atenuado leer")),
    (mark!("Celebraciones"), Page::Look, mark!("navidad año nuevo halloween fiestas nieve fuegos artificiales")),
    (mark!("Material"), Page::Look, mark!("cristal transparente sólido liquid glass")),
    (mark!("Imagen propia"), Page::Look, mark!("foto fondo pantalla")),
    (mark!("Escuchar «Hey Bro»"), Page::Sound, mark!("micrófono hablar dictado frase")),
    (mark!("Leer respuestas en voz alta"), Page::Sound, mark!("voz hablar altavoz")),
    (mark!("Micrófono"), Page::Sound, mark!("audífonos bluetooth entrada")),
    (mark!("Sonidos del chat"), Page::Sound, mark!("efectos silencio ruido interfaz")), (mark!("Estilo de los sonidos"), Page::Sound, mark!("papel fieltro latón gota retro paquete tema")), (mark!("Toques de la interfaz"), Page::Sound, mark!("sonidos pulsar clic")), (mark!("Teclado al escribir"), Page::Sound, mark!("teclas mecanico asmr sonido")), (mark!("Oír los sonidos"), Page::Sound, mark!("agentes timbre")),
    (mark!("Volumen"), Page::Sound, mark!("sonidos bajo alto")),
    (mark!("Seguir lo que suena"), Page::Music, mark!("canción reproductor spotify apple music youtube")),
    (mark!("Spotify"), Page::Music, mark!("conectar cuenta playlists")),
    (mark!("Leer la pestaña del navegador"), Page::Music, mark!("youtube music safari chrome")),
    (mark!("Reproducir en"), Page::Music, mark!("reproductor spotify apple music youtube")),
    (mark!("Elegir con tu agente"), Page::Music, mark!("ia recomendaciones canciones sesión dj")),
    (mark!("Comentarios de Bruh"), Page::Music, mark!("burbuja voz canción")),
    (mark!("Sugerencias ocasionales"), Page::Music, mark!("canciones tempo parecido")),
    (mark!("En la pantalla de bloqueo"), Page::Music, mark!("widget canción bloquear")),
    (mark!("Letra en el busto"), Page::Music, mark!("karaoke canción pecho")),
    (mark!("Buscar en LRCLIB"), Page::Music, mark!("letra internet")),
    (mark!("Traducir a tu idioma"), Page::Music, mark!("letra canción traducción")),
    (mark!("Bailar con la música"), Page::Music, mark!("baile audio ritmo sonido")),
    (mark!("Intensidad"), Page::Music, mark!("baile fuerza")),
    (mark!("Guardar lo que escucho"), Page::Music, mark!("historial privacidad")),
    (mark!("Borrar el historial"), Page::Music, mark!("escuchas olvidar")),
    (mark!("Cuánto hace sin preguntar"), Page::Trust, mark!("acceso completo automático preguntar autorizar comandos")),
    (mark!("Plan rápido"), Page::Trust, mark!("tareas cortas modelo pequeño")),
    (mark!("Permitido para siempre"), Page::Trust, mark!("siempre apps comandos olvidar")),
    (mark!("Permisos de macOS"), Page::Trust, mark!("accesibilidad pantalla micrófono disco privacidad autorizar")),
    (mark!("Lo que recuerda de ti"), Page::Memory, mark!("recuerdos datos borrar olvidar")),
    (mark!("Caminos aprendidos"), Page::Memory, mark!("rutinas pasos apps olvidar")),
    (mark!("Proyecto activo"), Page::Projects, mark!("carpeta repositorio finder")),
    (mark!("Traer conversaciones"), Page::Projects, mark!("importar historial sesiones terminal claude code codex")),
    (mark!("Dónde buscar"), Page::Projects, mark!("carpeta raíz developer icloud")),
    (mark!("Copias para deshacer"), Page::Projects, mark!("espacio disco almacenamiento ocupa liberar limpiar cambios instantáneas")),
    (mark!("Avisar de errores en pantalla"), Page::Companion, mark!("mirar ventana ayuda")),
    (mark!("Modelo que mira"), Page::Companion, mark!("haiku apple intelligence privacidad")),
    (mark!("Cada cuánto revisa"), Page::Companion, mark!("frecuencia minutos")),
    (mark!("Leer avisos en voz alta"), Page::Companion, mark!("voz")),
    (mark!("Ventana activa"), Page::Companion, mark!("revisar ahora")),
    (mark!("Google Flow"), Page::Connectors, mark!("imágenes vídeos google")),
    (mark!("Perplexity"), Page::Connectors, mark!("investigar créditos modelos suscripción")),
    (mark!("Conectores"), Page::Connectors, mark!("conectados apps gmail drive mcp servidores")),
    (mark!("Skills"), Page::Connectors, mark!("habilidades instaladas")),
    (mark!("Importar contraseñas"), Page::Connectors, mark!("contraseñas claves csv llavero apple 1password nordpass chrome bitwarden")),
    (mark!("Tus accesos"), Page::Connectors, mark!("contraseñas claves usuarios sitios agentes entrar iniciar sesión permiso")),
    (mark!("Cómo exportarlas"), Page::Connectors, mark!("contraseñas exportar csv apple 1password nordpass")),
    (mark!("Programadas"), Page::Automations, mark!("agentes rutinas horario tareas")),
    (mark!("Mensajes"), Page::Automations, mark!("imessage número avisos")),
    (mark!("Añadir a Bruh como coautor"), Page::Projects, "git commits"),
    (mark!("Corregir automáticamente"), Page::Projects, "git pull requests checks auto-fix"),
    (mark!("Enlazar la conversación"), Page::Projects, mark!("git enlace hilo pull requests")),
    (mark!("Prefijo de las ramas"), Page::Projects, "git worktrees branches"),
    (mark!("Adjuntar la ventana activa"), Page::Computer, mark!("captura pantalla atajo grabación accesibilidad permisos")),
    (mark!("Permitir el uso del navegador"), Page::Computer, mark!("pestañas")),
    (mark!("Navegadores disponibles"), Page::Computer, "Safari Chrome Chromium Firefox"),
    (mark!("Sitios bloqueados"), Page::Computer, mark!("navegador sitios web bloqueados dominios pestañas")),
    (mark!("Permitir el control del ordenador"), Page::Computer, "Mac PC"),
    (mark!("Aplicaciones bloqueadas"), Page::Computer, mark!("apps bloqueadas aplicaciones mac ordenador pc")),
    (mark!("Acceso remoto"), Page::Phone, mark!("teléfono móvil emparejar iphone android dispositivos revocar")),
    (mark!("Fuera de casa"), Page::Phone, mark!("relevo cloudflare teléfono remoto wifi internet")),
    (mark!("Mantener la Mac despierta"), Page::Automations, mark!("dormir suspender cargador")),
    (mark!("Seguir con la tapa cerrada"), Page::Automations, mark!("tapa batería")),
    (mark!("Entorno en la nube"), Page::Automations, mark!("claude cloud")),
    (mark!("Clave de Phonic"), Page::Live, mark!("api llavero charla llamada")),
    (mark!("Dónde se habla"), Page::Live, mark!("llamada charla general global chat centro mascota hablar voz")),
    (mark!("Quién contesta"), Page::Live, mark!("llamada claude sonnet modelo chat voz")),
    (mark!("Saldo de Phonic"), Page::Live, mark!("dinero crédito minutos")),
    (mark!("Voz en Phonic"), Page::Live, mark!("valeria eduardo timbre")),
    (mark!("Clave de Gemini"), Page::Live, mark!("api llavero charla")),
    (mark!("Subir bajo el notch"), Page::Live, mark!("llamada arriba subtítulos")),
    (mark!("Desde cualquier app"), Page::Keys, mark!("teclado teclas atajos globales")),
    (mark!("En el chat"), Page::Keys, mark!("teclado teclas atajos")),
];
/// Those that have every word typed, whole or in part. The ones with them in their own name go first, and last those that only share the page.
pub fn search(text: &str) -> Vec<(&'static str, Page)> {
    let asked: Vec<String> = crate::sides::list::fold(text).split_whitespace().map(Into::into).collect();
    if asked.is_empty() { return vec![]; }
    // In Spanish and in the language of the app: whoever changed it may still ask by the old name.
    let has = |words: &[&'static str]| { let t = crate::sides::list::fold(&words.iter().flat_map(|&w| [w, bruh_lang::tr(w)]).collect::<Vec<_>>().join(" ")); asked.iter().all(|w| t.contains(w.as_str())) };
    let found: Vec<_> = SETTINGS.iter().filter(|s| {
        has(&[s.0, s.1.name(), s.2]) || (s.1 == Page::Look && crate::scenery::matches_card(s.0, &|title| has(&[s.0, s.1.name(), title])))
    }).collect();
    let mut found: Vec<_> = found.into_iter().map(|s| (if has(&[s.0]) { 0 } else if has(&[s.0, s.2]) { 1 } else { 2 }, s)).collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|(_, s)| (s.0, s.1)).collect()
}

/// Where the settings are, where they were and what is being looked for.
pub struct Nav {
    pub past: Vec<Page>, pub next: Vec<Page>, pub lit: Option<&'static str>, pub picked: usize,
    /// The page goes to what is lit, until a hand moves it.
    pub seek: bool,
    /// The page of the passwords.
    pub vault: vault::View,
    /// What there is to bring from a terminal.
    pub(crate) bring: bring::View,
    /// The keys being changed.
    pub recording: Option<crate::hotkeys::Recording>,
    /// The keys are of the settings while they are open, not of the field of the chat under them.
    pub seat: Option<FocusHandle>,
    pub open: bool, pub shown: Moving, pub search: Option<Entity<InputState>>,
    pub login: bruh_system::login::Login,
    /// Where Messages writes to, while it is typed.
    pub number: Option<Entity<InputState>>,
    /// Where the server for the phone far away is written.
    pub relay: Option<Entity<InputState>>,
    /// How far down the page is.
    pub scroll: ScrollHandle,
    /// The page of the automations.
    pub auto: automations::Auto,
    /// Of the page of the browser: the site being blocked, what is wrong with it and the browsers there are.
    pub(crate) domain_field: Option<Entity<InputState>>, pub(crate) domain_error: Option<&'static str>, pub(crate) browsers: Vec<(String, String)>,
}
impl Default for Nav {
    fn default() -> Nav { Nav { domain_field: None, domain_error: None, browsers: vec![], vault: Default::default(), bring: Default::default(), past: vec![], next: vec![], lit: None, seek: false, picked: 0, recording: None, seat: None, open: false, shown: Moving::new(0.0), search: None, login: bruh_system::login::Login::Off, auto: Default::default(), scroll: ScrollHandle::new(), number: None, relay: None } }
}

impl Room {
    /// Goes to a page, remembering where it was.
    pub fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        let nav = &mut self.parts.sides.nav;
        nav.lit = None;
        if page != self.page { nav.vault.leave(); nav.auto.removing = None; nav.auto.places.leave(); nav.scroll.set_offset(point(px(0.0), px(0.0))); nav.past.push(self.page); nav.next.clear(); self.page = page; }
        cx.notify();
    }
    pub fn step_page(&mut self, back: bool, cx: &mut Context<Self>) {
        let nav = &mut self.parts.sides.nav;
        let Some(to) = (if back { nav.past.pop() } else { nav.next.pop() }) else { return };
        if back { nav.next.push(self.page) } else { nav.past.push(self.page) }
        nav.vault.leave();
        (nav.lit, self.page) = (None, to);
        cx.notify();
    }
    /// The one just found lights up for a moment.
    pub(super) fn find_setting(&mut self, name: &'static str, page: Page, cx: &mut Context<Self>) {
        self.open_page(page, cx);
        (self.parts.sides.nav.lit, self.parts.sides.nav.seek) = (Some(name), true);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            let _ = this.update(cx, |room, cx| if room.parts.sides.nav.lit == Some(name) { room.parts.sides.nav.lit = None; cx.notify(); });
        }).detach();
    }
    pub fn configure(&mut self, page: Option<Page>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = page { self.open_page(page, cx); }
        self.side = Some(Side::Settings);
        // They have the big window.
        if !self.parts.stage.roomy() { crate::stage::grow(self, window, cx); }
        window.refresh();
        cx.notify();
    }
    /// Opens settings directly on a page and briefly highlights a specific setting row.
    pub fn configure_setting(&mut self, name: &'static str, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.configure(Some(page), window, cx);
        self.find_setting(name, page, cx);
    }
    /// The page of an order of a script, by its name or by the one it had.
    #[cfg(feature = "puppet")]
    pub(crate) fn configure_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        match Page::named(name) { Some((page, Some(part))) => self.configure_setting(part, page, window, cx), at => self.configure(at.map(|a| a.0), window, cx) }
    }
    /// On the way in: the field to search, the name of the user and what is on this computer.
    fn enter_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The system takes a tenth of a second to say it, and nobody waits for a switch to open a page.
        let asked = cx.background_spawn(async { bruh_system::login::state() });
        cx.spawn(async move |room, cx| { let login = asked.await; let _ = room.update(cx, |room, cx| if room.parts.sides.nav.login != login { room.parts.sides.nav.login = login; cx.notify(); }); }).detach();
        self.parts.sides.nav.auto.places.leave();
        self.parts.sides.nav.vault.leave();
        crate::clients::load_skills(self, false, cx);
        self.placeholders(window, cx);
        self.parts.sides.nav.seat.get_or_insert_with(|| cx.focus_handle()).focus(window, cx);
        if self.parts.sides.nav.search.is_none() {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar ajustes…")));
            cx.subscribe(&field, |room, _, e: &InputEvent, cx| match e {
                InputEvent::Change => { room.parts.sides.nav.picked = 0; cx.notify() }
                InputEvent::PressEnter { .. } => {
                    let text = room.parts.sides.nav.search.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default();
                    if let Some(&(name, page)) = search(&text).get(room.parts.sides.nav.picked) { room.find_setting(name, page, cx) }
                }
                _ => {}
            }).detach();
            self.parts.sides.nav.search = Some(field);
        }
        self.ensure_address_fields(window, cx);
    }
    /// Ensures the Messages address and cloud relay fields exist, whether reached from Settings or the standalone Automations page.
    pub(crate) fn ensure_address_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.parts.sides.nav.number.is_none() {
            let number = cx.new(|cx| InputState::new(window, cx).placeholder("+34 600 000 000"));
            cx.subscribe(&number, |room, _, e: &InputEvent, cx| match e { InputEvent::Change => cx.notify(), InputEvent::PressEnter { .. } => room.save_messages(cx), _ => {} }).detach();
            self.parts.sides.nav.number = Some(number);
        }
        if self.parts.sides.nav.relay.is_none() {
            let relay = cx.new(|cx| InputState::new(window, cx).placeholder("relevo.workers.dev"));
            cx.subscribe(&relay, |room, _, e: &InputEvent, cx| match e { InputEvent::Change => cx.notify(), InputEvent::PressEnter { .. } => room.save_relay(cx), _ => {} }).detach();
            self.parts.sides.nav.relay = Some(relay);
        }
    }
    /// Another language for the app, or the one of the computer.
    pub(crate) fn speak(&mut self, choice: &str, cx: &mut Context<Self>) {
        self.body.prefs.set("language", choice);
        bruh_lang::set(bruh_lang::choose(choice));
        self.say_in_the_new_language(cx);
    }
    /// What was written once is written again: the menus of the Mac, the words of the components and the fields of these pages.
    pub(crate) fn say_in_the_new_language(&mut self, cx: &mut Context<Self>) {
        crate::set_component_locale();
        crate::shortcuts::menus(cx);
        if let Some(voice) = self.body.awake_voice() { voice.follow_language(); }
        let nav = &mut self.parts.sides.nav;
        (nav.search, nav.number, nav.vault.search, nav.open) = (None, None, None, false);
        cx.refresh_windows();
    }
    /// Back to the chat.
    pub fn leave_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.parts.sides.nav.auto.places.leave();
        self.side = self.parts.sides.beside();
        self.fields.text.update(cx, |f, cx| f.focus(window, cx));
        cx.notify();
    }
    /// The settings over the whole window, fading in and out. Nothing while they are away.
    pub fn settings_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let on = self.side == Some(Side::Settings);
        if on && !self.parts.sides.nav.open { self.enter_settings(window, cx); }
        if std::mem::replace(&mut self.parts.sides.nav.open, on) && !on { crate::scenery::left(cx); }
        if !on || self.page != Page::Keys && !(self.page == Page::Computer && self.parts.sides.nav.recording.as_ref().is_some_and(|r| r.act == crate::hotkeys::Act::Capture)) { self.parts.sides.nav.recording = None; }
        let shown = &mut self.parts.sides.nav.shown;
        // In the frame the page of the chat takes the place of this one at once: crossing them would be two pages one over the other.
        if cx.reduce_motion() || !on && crate::interface::new() { shown.jump(if on { 1.0 } else { 0.0 }) } else { shown.ease(if on { 1.0 } else { 0.0 }, 0.14, ease_out) }
        let (value, moving) = (shown.value(), shown.moving());
        if moving { window.request_animation_frame(); }
        if value <= 0.001 && !on { return None; }
        let l = Look::of(cx);
        let bar = self.settings_bar(cx);
        let sheet = self.settings_sheet(window, cx);
        let sheet = if crate::interface::new() {
            let inset = px(crate::sides::geometry::SHELL_INSET);
            // While it comes in the page under it has the background: one is not drawn in two places.
            let backdrop = self.parts.sides.hides_room().then(|| crate::scenery::behind(self, window, cx));
            div().flex_1().min_w_0().h_full().relative().child(div().absolute().top(inset).bottom(inset).right(inset).left_0().overflow_hidden().when_some(crate::scenery::page_ground(true, cx), |d, ground| d.bg(ground))
                .children(backdrop).child(div().size_full().p(px(1.0)).flex().child(sheet)).child(crate::sides::shell::plain(cx))).into_any_element()
        } else { sheet };
        Some(div().id("settings").when_some(self.parts.sides.nav.seat.as_ref(), |d, seat| d.track_focus(seat)).absolute().inset_0().occlude().flex().text_color(l.ink).opacity(value)
            .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
                let k = &e.keystroke;
                let command = k.modifiers.platform || k.modifiers.control;
                match k.key.as_str() {
                    "escape" => { let field = room.parts.sides.nav.search.clone(); match field.filter(|f| !f.read(cx).value().is_empty()) { Some(f) => f.update(cx, |f, cx| f.set_value("", window, cx)), None => room.leave_settings(window, cx) } cx.stop_propagation(); }
                    "f" if command => if let Some(f) = room.parts.sides.nav.search.clone() { f.update(cx, |f, cx| f.focus(window, cx)) },
                    "[" if command => room.step_page(true, cx),
                    "]" if command => room.step_page(false, cx),
                    _ => {}
                }
            }))
            .child(div().w(px(crate::sides::geometry::BAR)).h_full().flex_none().child(bar))
            .child(sheet).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{GROUPS, PARTS, Page, SETTINGS, search};
    #[test]
    fn agent_settings_are_searchable() {
        for (query, page) in [("coautor", Page::Projects), ("captura", Page::Computer), ("dominios", Page::Computer), ("csv", Page::Connectors), ("apps bloqueadas", Page::Computer), ("teléfono", Page::Phone), ("dock", Page::General)] {
            assert!(search(query).iter().any(|s| s.1 == page), "{query}");
        }
    }
    #[test]
    fn the_pages_that_were_joined_are_found_by_their_old_names() {
        for (name, _, page, lit) in PARTS {
            assert!(GROUPS.iter().any(|g| g.1.contains(&page)), "{name}");
            assert!(lit == name || SETTINGS.iter().any(|s| s.0 == lit && s.1 == page), "{name}");
            assert!(search(name).iter().any(|s| s.1 == page), "{name}");
        }
        // What only shares the page does not go before what was asked for.
        for (query, first) in [("git", "Seguir al servidor"), ("contraseñas", "Importar contraseñas"), ("conectores", "Conectores")] { assert_eq!(search(query)[0].0, first); }
        assert!(search("navegador").contains(&("Sitios bloqueados", Page::Computer)));
    }
    #[test]
    fn the_gallery_is_searchable_by_card_name() {
        for (query, target) in [("ascii", "Arte ASCII"), ("garua", "Temas"), ("tema nord", "Temas"), ("medianoche", "Temas"), ("paletas", "Temas"), ("jacaranda", "Paisajes"), ("cobalto", "Gradientes"), ("estuario", "Paisajes"), ("andenes", "Paisajes"), ("grano", "Gradientes"), ("pradera", "Gradientes"), ("globos", "Arte ASCII")] {
            assert!(search(query).contains(&(target, Page::Look)), "{query}");
        }
    }
    #[test]
    fn the_copies_to_undo_are_found_by_the_room_they_take() {
        for asked in ["espacio", "liberar disco", "copias deshacer", "Almacenamiento"] { assert!(search(asked).contains(&("Copias para deshacer", Page::Projects)), "{asked}"); }
        assert!(search("carpeta").iter().all(|found| found.0 != "Copias para deshacer"));
    }
}
