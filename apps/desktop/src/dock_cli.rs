//! Headless CLI mode (`bruh-native dock`) for Mac Mini and servers without launching GPUI.
//! Starts `Desk` + `Remote` (`bruh_link::Host`), prints a single-use pairing code + terminal QR, and exposes interactive
//! stdin commands (`invite`, `devices`, `allow`, `renew`, `revoke`, `quit`) to manage linked peers over SSH.
use crate::remote::Remote;
use bruh_core::{desk::Desk, store};
use bruh_link::{DeviceKind, invite::Qr, words::Access};
use std::{
    collections::HashMap,
    io::{BufRead, Write},
    path::PathBuf,
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockArgs {
    pub name: Option<String>,
    pub port: u16,
    pub relay: Option<String>,
    pub home: Option<PathBuf>,
    pub invite: bool,
    pub help: bool,
}

impl Default for DockArgs {
    fn default() -> Self {
        Self { name: None, port: 0, relay: None, home: None, invite: false, help: false }
    }
}

pub fn parse_args(args: &[String]) -> Result<DockArgs, String> {
    let mut out = DockArgs::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                out.help = true;
                return Ok(out);
            }
            "--invite" => out.invite = true,
            "--name" => {
                i += 1;
                let value = args.get(i).ok_or_else(|| "Falta el valor para --name.".to_owned())?;
                out.name = Some(value.clone());
            }
            "--port" => {
                i += 1;
                let value = args.get(i).ok_or_else(|| "Falta el valor para --port.".to_owned())?;
                out.port = value.parse().map_err(|_| format!("Puerto no válido: {value}"))?;
            }
            "--relay" => {
                i += 1;
                let value = args.get(i).ok_or_else(|| "Falta el valor para --relay.".to_owned())?;
                out.relay = Some(value.clone());
            }
            "--home" => {
                i += 1;
                let value = args.get(i).ok_or_else(|| "Falta el valor para --home.".to_owned())?;
                out.home = Some(PathBuf::from(value));
            }
            other => return Err(format!("Opción desconocida en dock: {other}")),
        }
        i += 1;
    }
    Ok(out)
}

/// Renders a compact UTF-8 half-block QR code for terminals (2 QR rows per terminal line).
pub fn render_qr(qr: &Qr) -> String {
    let mut out = String::new();
    let pad = 2usize;
    let total = qr.side + pad * 2;
    let dark = |x: usize, y: usize| -> bool {
        if x < pad || y < pad || x >= pad + qr.side || y >= pad + qr.side {
            false
        } else {
            qr.at(x - pad, y - pad)
        }
    };
    let mut y = 0;
    while y < total {
        for x in 0..total {
            let top = dark(x, y);
            let bottom = if y + 1 < total { dark(x, y + 1) } else { false };
            // White quiet zone on dark terminals uses inverted blocks so phones scan cleanly on dark or light themes.
            let ch = match (top, bottom) {
                (true, true) => ' ',
                (true, false) => '▄',
                (false, true) => '▀',
                (false, false) => '█',
            };
            out.push(ch);
        }
        out.push('\n');
        y += 2;
    }
    out
}

fn host_name(custom: Option<String>) -> String {
    if let Some(name) = custom.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) {
        return name;
    }
    std::env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::process::Command::new("hostname")
                .arg("-s")
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "Bruh Dock".into())
}

fn print_help() {
    println!(
        "Uso: bruh-native dock [opciones]\n\n\
         Arranca Bruh en modo headless (sin ventana) para enlazar este equipo desde otro Mac o desde el móvil.\n\n\
         Opciones:\n  \
           --name <nombre>    Nombre visible de este equipo\n  \
           --port <puerto>    Puerto UDP/QUIC (0 = por defecto)\n  \
           --relay <url>      URL del relevo Cloudflare propio\n  \
           --home <carpeta>   Carpeta de datos de Bruh (por defecto BRUH_NATIVE_HOME)\n  \
           --invite           Genera un código de emparejamiento al arrancar\n  \
           -h, --help         Muestra esta ayuda\n\n\
         Órdenes interactivas en marcha:\n  \
           invite             Genera un código nuevo (5 min, un solo uso)\n  \
           devices            Lista los dispositivos vinculados\n  \
           allow <id|nombre>  Concede acceso total a un dispositivo\n  \
           renew <id|nombre>  Renueva el plazo de un dispositivo\n  \
           revoke <id|nombre> Revoca un dispositivo\n  \
           quit               Cierra dock limpiamente"
    );
}

fn print_invite(remote: &Remote) {
    match remote.invite() {
        Ok(()) => {
            if let Some(inv) = remote.code.lock().unwrap().clone() {
                println!("\nCódigo de emparejamiento (un solo uso, 5 minutos):\n{}\n", inv.code);
                println!("{}", render_qr(&inv.qr));
            }
        }
        Err(why) => eprintln!("No se pudo generar el código: {why}"),
    }
}

fn print_devices(remote: &Remote) {
    let devices = remote.devices();
    if devices.is_empty() {
        println!("No hay dispositivos vinculados todavía.");
        return;
    }
    let now = bruh_link::now();
    for (d, here) in devices {
        let kind = if d.kind == DeviceKind::Computer { "ordenador" } else { "móvil" };
        let short_id: String = d.id.chars().take(10).collect();
        println!(
            "  - {} [{}] ({kind}) · acceso={} · estado={:?}",
            d.name,
            short_id,
            d.access.key(),
            d.health(here, now)
        );
    }
}

fn find_device(remote: &Remote, query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    remote
        .devices()
        .into_iter()
        .find(|(d, _)| d.id.to_lowercase().starts_with(&q) || d.name.to_lowercase() == q)
        .map(|(d, _)| d.id)
}

/// Runs headless `bruh-native dock`. Returns process exit code.
pub fn run(args: &[String]) -> i32 {
    let parsed = match parse_args(args) {
        Ok(p) => p,
        Err(why) => {
            eprintln!("bruh dock: {why}");
            return 2;
        }
    };
    if parsed.help {
        print_help();
        return 0;
    }
    let home = parsed.home.unwrap_or_else(store::home);
    bruh_lang::set(bruh_lang::choose(&bruh_system::prefs::Prefs::at(home.join("sistema.json")).text("language")));
    let name = host_name(parsed.name);
    let desk = Desk::open(home.clone(), HashMap::new());
    // Headless mode avoids interactive keychain prompts over SSH by persisting its key in `movil.json` (0600).
    let remote = Remote::new(desk.clone(), name.clone(), None);
    if let Err(why) = remote.turn_at(parsed.port, parsed.relay) {
        eprintln!("bruh dock: no se pudo iniciar el host: {why}");
        return 1;
    }
    let addrs = remote
        .host
        .lock()
        .unwrap()
        .as_ref()
        .map(|h| h.addresses())
        .unwrap_or_default();
    println!("Bruh Dock en marcha: {name}");
    println!("Carpeta: {}", home.display());
    if !addrs.is_empty() {
        println!("Direcciones: {}", addrs.join(", "));
    }
    print_devices(&remote);
    if parsed.invite || remote.devices().is_empty() {
        print_invite(&remote);
    }
    println!("Escribe «invite», «devices», «allow <nombre>», «renew <nombre>», «revoke <nombre>» o «quit».");
    let _ = std::io::stdout().flush();

    let stdin = std::io::stdin();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (cmd, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
        match cmd {
            "invite" | "i" => print_invite(&remote),
            "devices" | "d" => print_devices(&remote),
            "allow" | "a" => match find_device(&remote, rest) {
                Some(id) => match remote.limit(&id, |d| d.access = Access::All) {
                    Ok(()) => println!("Acceso total concedido."),
                    Err(why) => eprintln!("Error: {why}"),
                },
                None => eprintln!("No encontré el dispositivo «{}».", rest.trim()),
            },
            "renew" => match find_device(&remote, rest) {
                Some(id) => match remote.renew(&id, 7) {
                    Ok(()) => println!("Plazo renovado."),
                    Err(why) => eprintln!("Error: {why}"),
                },
                None => eprintln!("No encontré el dispositivo «{}».", rest.trim()),
            },
            "revoke" => match find_device(&remote, rest) {
                Some(id) => match remote.remove(&id) {
                    Ok(()) => println!("Dispositivo revocado."),
                    Err(why) => eprintln!("Error: {why}"),
                },
                None => eprintln!("No encontré el dispositivo «{}».", rest.trim()),
            },
            "quit" | "exit" | "q" => break,
            "help" | "h" => print_help(),
            other => eprintln!("Orden desconocida: {other} (escribe «help»)"),
        }
    }
    shutdown(desk, remote);
    0
}

fn shutdown(desk: Arc<Desk>, remote: Arc<Remote>) {
    let old = remote.host.lock().unwrap().take();
    if let Some(h) = old {
        h.stop();
    }
    desk.save();
    desk.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peers::Peers;

    #[test]
    fn parses_dock_flags_and_renders_terminal_qr() {
        let parsed = parse_args(&[
            "--name".into(),
            "Mac Mini".into(),
            "--port".into(),
            "41234".into(),
            "--relay".into(),
            "https://relay.example.com".into(),
            "--home".into(),
            "/tmp/bruh-dock".into(),
            "--invite".into(),
        ])
        .unwrap();
        assert_eq!(parsed.name.as_deref(), Some("Mac Mini"));
        assert_eq!(parsed.port, 41234);
        assert_eq!(parsed.relay.as_deref(), Some("https://relay.example.com"));
        assert_eq!(parsed.home, Some(PathBuf::from("/tmp/bruh-dock")));
        assert!(parsed.invite && !parsed.help);

        let qr = Qr::of("bruh:test-code").unwrap();
        let art = render_qr(&qr);
        assert!(art.lines().count() >= qr.side / 2);
        assert!(art.contains('█') && art.contains(' '));
    }

    #[test]
    fn headless_dock_boots_without_gui_and_accepts_peer_pair() {
        let dir_dock = std::env::temp_dir().join(format!("bruh-dock-{}", bruh_core::model::id()));
        let dir_client = std::env::temp_dir().join(format!("bruh-dock-cli-{}", bruh_core::model::id()));
        std::fs::create_dir_all(&dir_dock).unwrap();
        std::fs::create_dir_all(&dir_client).unwrap();

        let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
        let desk_dock = Desk::open(dir_dock, HashMap::new());
        let remote_dock = Remote::new(desk_dock.clone(), "Mini Headless".into(), None);
        remote_dock.turn_at(port, None).unwrap();
        let inv = remote_dock.host.lock().unwrap().as_ref().unwrap().invite_here().unwrap();

        let desk_client = Desk::open(dir_client, HashMap::new());
        let peers = Peers::open(desk_client, "Laptop".into());
        let paired = peers.pair(&inv.code).expect("laptop pairs with headless dock");
        assert_eq!(paired.name, "Mini Headless");
        assert!(paired.capabilities.peer_link);
        assert_eq!(find_device(&remote_dock, "Laptop").is_some(), true);

        shutdown(desk_dock, remote_dock);
    }
}
