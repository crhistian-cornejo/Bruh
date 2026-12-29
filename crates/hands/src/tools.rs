//! The tools as the models see them, with the words of Bruh.
use crate::web;
use serde_json::{Value, json};

/// Everything this part answers. The window sends the rest to whom they belong.
pub const NAMES: [&str; 28] = [
    "read_screen",
    "do_steps",
    "change_setting",
    "screen_help",
    "look_at_screen",
    "point_at",
    "click",
    "type_text",
    "press_keys",
    "scroll",
    "window",
    "clipboard",
    "quit_app",
    "whats_in_front",
    "read_page",
    "search_site",
    "write_on_screen",
    "search_files",
    "open_item",
    "reveal_in_finder",
    "open_app",
    "open_settings",
    "open_link",
    "disk_usage",
    "mac_status",
    "remember",
    "recall",
    "forget",
];
/// The ones that need the user's pass: they look at the screen, press or write.
pub(crate) const SCREEN: [&str; 16] = [
    "read_screen",
    "do_steps",
    "screen_help",
    "look_at_screen",
    "point_at",
    "click",
    "type_text",
    "press_keys",
    "scroll",
    "window",
    "clipboard",
    "quit_app",
    "whats_in_front",
    "read_page",
    "search_site",
    "write_on_screen",
];
pub const KINDS: [&str; 10] = ["any", "audio", "document", "folder", "image", "pdf", "presentation", "spreadsheet", "text", "video"];

fn tool(name: &str, text: &str, fields: Value, needed: &[&str], reads: bool) -> Value {
    json!({"name": name, "description": text, "inputSchema": {"type": "object", "properties": fields, "required": needed},
           "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": name == "open_link"}, "_meta": {"anthropic/alwaysLoad": true}})
}
fn with(mut a: Value, b: Value) -> Value {
    if let (Value::Object(a), Value::Object(b)) = (&mut a, b) {
        a.extend(b);
    }
    a
}
pub(crate) fn list(panes: Vec<&str>) -> Value {
    let win = cfg!(windows);
    let path = json!({"path": {"type": "string", "description": "Ruta absoluta"}});
    let target = json!({"target": {"type": "string", "description": "El nombre tal como se lee en la pantalla, o su número en la última read_screen o look_at_screen"},
                        "x": {"type": "number", "description": "Píxeles de la última imagen, si no tiene nombre"}, "y": {"type": "number"}});
    let status = if win {
        "Batería, volumen, apariencia, apps abiertas y versión de Windows."
    } else {
        "Batería, volumen, apariencia, apps abiertas y versión de macOS."
    };
    let files = if win {
        "Busca por nombre en los archivos del usuario: sus carpetas personales, OneDrive y discos externos. Sin texto, con kind o days, lista lo más reciente."
    } else {
        "Busca en todos los archivos del usuario: carpetas personales, iCloud Drive y discos externos, por nombre, título, autor, álbum o contenido. Sin texto, con kind o days, lista lo más reciente."
    };
    json!([
        tool(
            "remember",
            "Guarda algo que el usuario quiere que recuerdes de él: gustos, nombres, proyectos, costumbres. Nunca contraseñas ni claves.",
            json!({"fact": {"type": "string", "description": "Una frase corta en tercera persona"}}),
            &["fact"],
            false
        ),
        tool("recall", "Lo que el usuario te pidió recordar de él.", json!({"about": {"type": "string", "description": "Un tema, para traer solo lo que trata de eso"}}), &[], true),
        tool("forget", "Olvida algo que guardaste del usuario.", json!({"fact": {"type": "string"}}), &["fact"], false),
        tool(
            "search_files",
            files,
            json!({"query": {"type": "string", "description": "Palabras del nombre o contenido. Pocas y distintivas"}, "kind": {"type": "string", "enum": KINDS},
                    "days": {"type": "integer", "description": "Solo lo modificado en estos días"}, "limit": {"type": "integer", "description": "Hasta 50, 12 si se omite"}}),
            &[],
            true
        ),
        tool("open_item", "Abre un archivo o carpeta con su app habitual.", path.clone(), &["path"], false),
        tool(
            "reveal_in_finder",
            if win {
                "Muestra un archivo o carpeta seleccionado en el Explorador de archivos."
            } else {
                "Muestra un archivo o carpeta seleccionado en Finder."
            },
            path,
            &["path"],
            false
        ),
        tool(
            "open_app",
            "Abre una app instalada por su nombre. Para el navegador di «navegador»: se abre el predeterminado del usuario. No elijas uno que él no nombró.",
            json!({"name": {"type": "string"}}),
            &["name"],
            false
        ),
        tool(
            "open_settings",
            if win { "Abre un panel de Configuración de Windows." } else { "Abre un panel de Ajustes del Sistema." },
            json!({"pane": {"type": "string", "enum": panes}}),
            &["pane"],
            false
        ),
        tool(
            "disk_usage",
            "Espacio libre y en qué se usa el disco. Muestra en el chat un gráfico como el de Ajustes. Tarda unos segundos.",
            json!({}),
            &[],
            true
        ),
        tool("mac_status", status, json!({}), &[], true),
        tool("change_setting", "Cambia un ajuste: volume de 0 a 100, brightness de 0 a 100, mute 0 o 1, dark_mode 0 o 1.",
             json!({"setting": {"type": "string", "enum": ["volume", "brightness", "mute", "dark_mode"]}, "value": {"type": "integer"}}), &["setting", "value"], false),
        tool(
            "screen_help",
            "Responde cualquier pregunta sobre lo que hay en la pantalla o cómo y dónde se hace algo en una app, aunque el usuario no sepa el nombre del botón o no esté a la vista. Bruh entiende la app, pulsa él mismo los pasos intermedios y señala el último.",
            json!({"question": {"type": "string", "description": "La pregunta completa del usuario"}, "app": {"type": "string", "description": "La app de la que habla, si no es la que está delante"},
                    "do_it": {"type": "boolean", "description": "true si pidió que lo hagas: pulsa también el último paso, salvo enviar, borrar o pagar"}}),
            &["question"],
            true
        ),
        tool(
            "point_at",
            "Señala algo cuyo nombre se lee en la app que está delante: un botón, un menú, un enlace o un texto. Un puntero sale de Bruh, lo rodea y muestra la nota. No hace clic.",
            with(target.clone(), json!({"note": {"type": "string", "description": "Qué hacer ahí, en una frase corta"}})),
            &[],
            true
        ),
        tool(
            "read_screen",
            "Los controles de la ventana que está delante, numerados, tal como los describe el sistema, sin imagen. Es lo primero para saber qué hay y es mucho más rápido que look_at_screen. Luego click o type_text con el número o el nombre.",
            json!({"find": {"type": "string", "description": "Solo lo que se parezca a esto, buscando también en los menús"}}),
            &[],
            true
        ),
        tool(
            "do_steps",
            "Varios pasos seguidos en una sola llamada, cuando ya sabes cuáles son: abrir una app, pulsar, escribir, teclas, desplazar. Cada uno pide el mismo permiso que por separado y se detiene en el primero que falle. Con read devuelve al final los controles que quedaron.",
            json!({"steps": {"type": "array", "maxItems": 8, "items": {"type": "object", "properties": {"tool": {"type": "string", "enum": ["click", "type_text", "press_keys", "scroll", "open_app", "window"]}}, "required": ["tool"], "additionalProperties": true},
                    "description": "Cada paso lleva tool y los campos de esa herramienta, como {\"tool\":\"click\",\"target\":\"Nueva nota\"}"}, "read": {"type": "boolean"}}),
            &["steps"],
            false
        ),
        tool(
            "look_at_screen",
            "Mira la ventana que está delante: devuelve la imagen y la lista numerada de controles y textos con su posición. Solo si read_screen no basta: un dibujo, un color, o una app que no se describe.",
            json!({}),
            &[],
            true
        ),
        tool(
            "click",
            "Hace clic en la app que está delante. El usuario ve dónde y lo aprueba la primera vez.",
            with(target, json!({"button": {"type": "string", "enum": ["left", "right"]}, "double": {"type": "boolean"}})),
            &[],
            false
        ),
        tool(
            "type_text",
            "Escribe en la app que está delante y comprueba que el texto entró. Con target busca ese campo, pone el cursor y escribe; sin él, donde esté el cursor. Con enter pulsa Intro al final.",
            json!({"text": {"type": "string"}, "target": {"type": "string", "description": "El nombre del campo, como «Buscar» o «Asunto»"}, "enter": {"type": "boolean"},
                    "replace": {"type": "boolean", "description": "true para cambiar lo que ya había. En un buscador se cambia siempre"}}),
            &["text"],
            false
        ),
        tool(
            "press_keys",
            if win { "Pulsa una tecla o un atajo, como ctrl+t, esc o down." } else { "Pulsa una tecla o un atajo, como cmd+t, esc o down." },
            json!({"keys": {"type": "string"}}),
            &["keys"],
            false
        ),
        tool(
            "scroll",
            "Sube o baja por la ventana que está delante.",
            json!({"direction": {"type": "string", "enum": ["up", "down"]}, "pages": {"type": "number", "description": "1 si se omite"}}),
            &["direction"],
            false
        ),
        tool(
            "window",
            "Coloca la ventana que está delante: en media pantalla, grande, centrada o minimizada.",
            json!({"action": {"type": "string", "enum": ["left", "right", "maximize", "center", "minimize"]}}),
            &["action"],
            false
        ),
        tool(
            "clipboard",
            "Con text, lo copia al portapapeles. Sin text, lee lo copiado y el usuario lo aprueba.",
            json!({"text": {"type": "string"}}),
            &[],
            false
        ),
        tool(
            "search_site",
            "Busca en una web o la abre, en el navegador predeterminado del usuario: YouTube, Google, Maps, Amazon, Spotify, Netflix, TikTok, Instagram, GitHub, Wikipedia, Gmail, Drive… Es como escribir en su buscador, al instante. Para un canal o un vídeo concreto de YouTube usa what: channel o video, y se abre directamente. Sin query abre la portada.",
            json!({"site": {"type": "string", "description": "El nombre de la web, como YouTube. Google si se omite"}, "query": {"type": "string", "description": "Lo que hay que buscar, o el nombre del canal"},
                    "what": {"type": "string", "enum": web::WHATS, "description": "results si se omite. channel, video y playlist son de YouTube; images de Google; directions de Maps"},
                    "browser": {"type": "string", "description": "Solo si el usuario nombró uno"}}),
            &[],
            false
        ),
        tool(
            "whats_in_front",
            "Qué tiene delante el usuario ahora mismo: la app, la página con su dirección, el texto que ha seleccionado y el campo donde está el cursor. Úsala cuando diga «esto», «aquí», «esta página» o «lo que seleccioné». Es inmediata.",
            json!({}),
            &[],
            true
        ),
        tool(
            "read_page",
            "Lee la página abierta en el navegador de delante, sea cual sea: dirección, título y texto. Más barato y exacto que mirar la pantalla.",
            json!({}),
            &[],
            true
        ),
        tool(
            "write_on_screen",
            "Escribe un texto corto sobre la pantalla, como en un cristal, para explicar o enseñar algo. Con target, el puntero va a ese botón o texto y escribe la nota a su lado.",
            json!({"text": {"type": "string"}, "target": {"type": "string", "description": "Lo que se lee en la pantalla, si la nota es sobre algo concreto"},
                    "seconds": {"type": "number", "description": "6 si se omite"}}),
            &["text"],
            true
        ),
        tool(
            "quit_app",
            "Cierra una app abierta por su nombre. La app avisa si hay algo sin guardar.",
            json!({"name": {"type": "string"}}),
            &["name"],
            false
        ),
        tool("open_link", "Abre una dirección web en el navegador. El usuario lo confirma.", json!({"url": {"type": "string"}}), &["url"], false),
    ])
}
