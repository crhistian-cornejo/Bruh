//! Opens a window of its own, looks at it, presses and writes in it, and closes. It never touches another app, and it asks the system for nothing.
//!
//! `cargo run --release --example look`. What needs a permission that this program does not have is skipped and said.
#[cfg(target_os = "macos")]
fn main() {
    mac::main()
}
#[cfg(not(target_os = "macos"))]
fn main() {
    println!("Esta prueba es solo del Mac.");
}

#[cfg(target_os = "macos")]
mod mac {
    use bruh_hands::mac::Mac;
    use bruh_hands::platform::{App, Grant, Platform, Rect};
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSTextField, NSWindow, NSWindowStyleMask};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::time::{Duration, Instant};

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }
    fn time<T>(name: &str, turns: u32, mut work: impl FnMut() -> T) -> T {
        let mut all = Vec::new();
        let mut last = None;
        for _ in 0..turns {
            let start = Instant::now();
            last = Some(work());
            all.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        all.sort_by(f64::total_cmp);
        println!("{name}: mediana {:.1} ms, primera o peor {:.1} ms, {turns} veces", all[all.len() / 2], all[all.len() - 1]);
        last.unwrap()
    }
    pub fn main() {
        let mark = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(mark);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        // SAFETY: the window is kept until the program ends, and is not let go by its own button.
        let window = unsafe {
            let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mark),
                rect(200.0, 200.0, 640.0, 420.0),
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str("Prueba de las manos de Bruh"));
        let page = window.contentView().unwrap();
        for (i, name) in ["Exportar vídeo", "Guardar copia", "Eliminar proyecto", "Configuración"].iter().enumerate() {
            // SAFETY: a button without a target does nothing.
            let button = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(name), None, None, mark) };
            button.setFrame(rect(30.0, 340.0 - 44.0 * i as f64, 200.0, 32.0));
            page.addSubview(&button);
        }
        let field = NSTextField::textFieldWithString(&NSString::from_str(""), mark);
        field.setPlaceholderString(Some(&NSString::from_str("Asunto")));
        field.setFrame(rect(260.0, 340.0, 300.0, 28.0));
        page.addSubview(&field);
        for i in 0..8 {
            let line = NSTextField::labelWithString(&NSString::from_str(&format!("Línea {i}: el rápido zorro marrón salta sobre el perro")), mark);
            line.setFrame(rect(260.0, 290.0 - 26.0 * f64::from(i), 360.0, 20.0));
            page.addSubview(&line);
        }
        window.orderFrontRegardless();
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(900));
            look();
            std::process::exit(0);
        });
        app.run();
    }
    fn look() {
        let os = Mac::new();
        let me = App { pid: std::process::id(), id: "prueba".into(), name: "Prueba".into(), ..App::default() };
        let (tree, screen) = (os.has(Grant::Accessibility), os.has(Grant::Screen));
        println!("Pantalla dormida: {}", objc2_core_graphics::CGDisplayIsAsleep(objc2_core_graphics::CGMainDisplayID()));
        println!("Accesibilidad: {tree}. Grabación de pantalla: {screen}. Delante: {:?}", os.front().map(|a| a.id));
        let window = time("lista de ventanas", 20, || os.shown(&me));
        println!("ventana propia: {window:?}");
        println!("teclas de este teclado: cmd+a {}, cmd+z {}", os.writes('a'), os.writes('z'));
        time("ratón y teclado, una mirada", 200, || os.input());
        time("apps abiertas", 20, || os.apps().len());
        println!("apps instaladas: {}", time("apps instaladas, sin guardar y guardadas", 3, || os.installed().len()));
        if let (true, Some(window)) = (screen, window) {
            println!("se recibiría un clic en la ventana propia: {}", os.covers(&me, window.rect.middle()));
            let mut lost = 0;
            let picture = time("foto de la ventana", 25, || {
                os.shoot(&window, 1440).or_else(|| {
                    lost += 1;
                    None
                })
            });
            println!("fotos que el sistema no dio: {lost} de 25");
            if let Some(picture) = picture {
                println!(
                    "foto de {} × {}, JPEG de {} KB",
                    picture.width,
                    picture.height,
                    time("JPEG", 8, || picture.jpeg(0)).map_or(0, |j| j.len() / 1024)
                );
                let words = time("leer las palabras", 4, || os.words(&picture, window.rect));
                words.iter().for_each(|w| println!("  {} {:?}", w.label, short(w.rect)));
                if let Some(part) = bruh_hands::sight::best("zorro", &words) {
                    println!("  «zorro» está en {:?}", short(part.rect));
                }
            } else {
                println!("El sistema no dio la foto.");
            }
        }
        println!("disco: {:?}, sistema {} GB", os.disk(), os.taken() / 1_000_000_000);
        println!("búsqueda: {} en «Applications»", time("Spotlight", 3, || os.search(&["Safari".into()], "any", None).len()));
        if !tree {
            println!("Sin Accesibilidad no se leen controles, no se pulsa y no se escribe: esa parte no se probó.");
            return;
        }
        // Only on its own window: the task is asked for this app alone, which is in front of nothing else.
        let spots = time("controles de la ventana propia", 10, || os.controls(&me, true));
        spots.iter().for_each(|s| println!("  {} {} {:?}", s.role, s.label, short(s.rect)));
        let button = spots.iter().find(|s| s.label == "Guardar copia").and_then(|s| s.node.clone());
        println!("pulsar «Guardar copia»: {:?}", button.map(|n| os.press(&n)));
        let field = spots.iter().find(|s| s.role == "AXTextField").and_then(|s| s.node.clone());
        if let Some(field) = field {
            os.focus(&field);
            std::thread::sleep(Duration::from_millis(100));
            os.write(&me, "Hola 😀 ñ");
            std::thread::sleep(Duration::from_millis(150));
            println!("escrito: {:?}", os.facts(&field).and_then(|f| f.value));
        }
    }
    fn short(r: Rect) -> (i64, i64, i64, i64) {
        (r.x as i64, r.y as i64, r.w as i64, r.h as i64)
    }
}
