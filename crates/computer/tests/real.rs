//! With a real machine: `BRUH_COMPUTER_TEST=<folder> cargo test -p bruh_computer --test real -- --ignored`. It needs `container`, the
//! internet and, the first time, some minutes to make the image. The pages are put in the browser from the inside.
use bruh_computer::{Done, brake::Stop, keeper::{Keeper, Phase, SHARED}, rfb::{News, Screen}, tools::{self, User}};
use bruh_hands::Content;
use serde_json::{Value, json};
use std::{io::Write, path::PathBuf, process::{Command, Stdio}, sync::{Mutex, atomic::{AtomicBool, Ordering}, mpsc::channel}, time::{Duration, Instant}};

struct Someone { yes: AtomicBool, asked: Mutex<Vec<Stop>>, /** What happens in the page while they think. */ meanwhile: Mutex<Option<Box<dyn Fn() + Send>>> }
impl User for Someone {
    fn allows(&self, stop: &Stop) -> bool { self.asked.lock().unwrap().push(stop.clone()); if let Some(f) = self.meanwhile.lock().unwrap().take() { f(); } self.yes.load(Ordering::Relaxed) }
    fn opens(&self, _: &str) -> bool { self.yes.load(Ordering::Relaxed) }
    fn helps(&self, _: &str) -> bool { true }
    fn waits(&self) -> bool { true }
    fn patience(&self) -> Duration { Duration::from_secs(20) }
}
/// Puts a page in the browser, as whoever has the screen, and says what a script answers in it.
fn inside(id: &str, code: &str) -> String {
    let script = r#"
import json,sys,urllib.request
from websockets.sync.client import connect
t=next(t for t in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json/list")) if t["type"]=="page")
w=connect(t["webSocketDebuggerUrl"]); w.send(json.dumps({"id":1,"method":"Runtime.evaluate","params":{"expression":sys.stdin.read(),"returnByValue":True}}))
print(json.dumps(json.loads(w.recv())["result"]["result"].get("value")))"#;
    let mut child = Command::new("/opt/homebrew/bin/container").args(["exec", "--interactive", "--user", "1000:1000", id, "python3", "-c", script]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(code.as_bytes()).unwrap();
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap().trim().to_owned()
}
const SHOP: &str = r#"document.title='Tienda'; window.did=[]; document.body.innerHTML=`<main><p>Total: S/ 129.90</p><button id=b onclick="did.push('compra')">Comprar ahora</button>
<button onclick="did.push('mas')">Ver más</button><form onsubmit="did.push('busca');return false"><input type=search aria-label=Buscar></form>
<form onsubmit="did.push('publica');return false"><input aria-label=Estado><button>Publicar</button></form><input type=password aria-label=Clave>
<div style="cursor:pointer;width:200px" onclick="did.push('oculto')">Enviar mensaje</div></main>`; did.length"#;

#[test]
#[ignore = "needs a real machine"]
fn the_whole_computer() {
    let home = PathBuf::from(std::env::var("BRUH_COMPUTER_TEST").expect("a folder for the test"));
    let keeper = Keeper::new(&home, || ());
    if !keeper.prepared() { let since = Instant::now(); keeper.prepare(); eprintln!("imagen: {:?}, {:?}", keeper.making(), since.elapsed()); }
    assert!(keeper.prepared());
    let since = Instant::now();
    keeper.wake(SHARED).unwrap();
    eprintln!("encendida en {:?}", since.elapsed());
    let id = keeper.one(SHARED).machine.id().to_owned();
    let who = Someone { yes: false.into(), asked: Mutex::default(), meanwhile: Mutex::default() };
    let go = |input: Value| -> Done<String> { tools::run(&keeper, SHARED, "a", &input, true, |_| true, &who).map(|all| match &all[0] { Content::Text(t) => t.clone(), Content::Image(i) => format!("foto {}", i.len()) }) };
    let number = |label: &str| -> i64 { let page = go(json!({"action": "read"})).unwrap(); let row = page.lines().find(|l| l.starts_with('[') && l.contains(label)).unwrap_or_else(|| panic!("{label} no está en {page}")); row[1..row.find(']').unwrap()].parse().unwrap() };
    let did = || inside(&id, "JSON.stringify(did)");
    let asked = || who.asked.lock().unwrap().drain(..).collect::<Vec<_>>();
    inside(&id, SHOP);

    // What does nothing is not asked, and a purchase is not done without a yes.
    let since = Instant::now();
    go(json!({"action": "click", "number": number("Ver más")})).unwrap();
    eprintln!("leer y pulsar: {:?}", since.elapsed());
    assert!(asked().is_empty() && did().contains("mas"));
    assert!(go(json!({"action": "click", "number": number("Comprar")})).is_err());
    let stop = asked().remove(0);
    assert!(stop.pays && stop.place.contains("129.90"), "{stop:?}");
    assert!(!did().contains("compra"));
    // By its point on the screen it is the same button, and so is what is only a drawing of one.
    let at: Value = serde_json::from_str(&serde_json::from_str::<String>(&inside(&id, "(()=>{const r=b.getBoundingClientRect();return JSON.stringify([Math.round(screenX+r.x+20),Math.round(screenY+outerHeight-innerHeight+r.y+8)])})()")).unwrap()).unwrap();
    assert!(go(json!({"action": "click", "x": at[0], "y": at[1], "mark": "x"})).is_err() && asked()[0].pays);
    // Return in a field of a form that publishes, and in one that looks for something.
    go(json!({"action": "click", "number": number("Estado")})).unwrap();
    assert!(go(json!({"action": "type", "text": "Hola, ñandú", "enter": true})).unwrap_err().contains("escrito"));
    assert_eq!(asked()[0].what, "Publicar");
    go(json!({"action": "click", "number": number("Buscar")})).unwrap();
    go(json!({"action": "type", "text": "zapatos", "enter": true})).unwrap();
    assert!(asked().is_empty() && did().contains("busca") && !did().contains("publica"), "{}", did());
    // The keyboard goes to the button too.
    inside(&id, "b.focus()");
    for key in ["space", "Return"] { assert!(go(json!({"action": "key", "key": key})).is_err() && asked()[0].pays); }
    assert!(!did().contains("compra"));
    // Passwords are of the user.
    go(json!({"action": "click", "number": number("Clave")})).unwrap();
    assert!(go(json!({"action": "type", "text": "abc"})).is_err());

    // With a yes it is done, unless it is not the same any more.
    who.yes.store(true, Ordering::Relaxed);
    let page = id.clone();
    *who.meanwhile.lock().unwrap() = Some(Box::new(move || { inside(&page, "document.querySelector('p').innerText='Total: S/ 999.00'"); }));
    assert!(go(json!({"action": "click", "number": number("Comprar")})).unwrap_err().contains("cambió"));
    assert!(!did().contains("compra"));
    go(json!({"action": "click", "number": number("Comprar")})).unwrap();
    assert!(did().contains("compra"));
    who.yes.store(false, Ordering::Relaxed);

    // The terminal has neither the browser, nor its sessions, nor the internet.
    let shell = |command: &str, web: bool| go(json!({"action": "shell", "command": command, "web": web})).unwrap_or_else(|e| e);
    assert!(shell("id -u; echo hola > a.txt; cat a.txt", false).contains("1001\nhola"));
    for closed in ["curl -s -m 4 http://127.0.0.1:9222/json/version", "curl -s -m 4 http://[::1]:9222/json/version", "socat -T3 - TCP:127.0.0.1:5900", "ls /home/bruh/browser", "DISPLAY=:1 xdotool key Return", "cat /run/bruh/xauth", "curl -s -m 5 https://example.com", "curl -s -m 5 http://1.1.1.1", "pkill chromium", "setpriv --regid 1002 true"] {
        assert!(shell(closed, false).contains("código"), "{closed}: {}", shell(closed, false));
    }
    assert!(shell("curl -s -m 9 https://example.com", true).contains("no lo permitió"));
    who.yes.store(true, Ordering::Relaxed);
    assert!(shell("curl -s -m 20 https://example.com", true).contains("Example Domain"));
    for closed in ["curl -s -m 4 http://127.0.0.1:9222/json/version", "curl -s -m 4 http://$(ip route | awk '{print $3;exit}'):22", "curl -s -m 4 http://192.168.1.1"] { assert!(shell(closed, true).contains("código"), "{closed}"); }
    // What it left running with the internet ended with it.
    shell("(setsid sleep 300 &) ; true", true);
    assert!(shell("pgrep -a sleep", false).contains("código"));
    // A page of the terminal does not open in the browser with the sessions of the user.
    shell("(setsid python3 -m http.server 8000 >/dev/null 2>&1 &); sleep 1", false);
    assert!(shell("curl -s -m 4 http://127.0.0.1:8000", false).contains("a.txt"));
    assert!(go(json!({"action": "open", "url": "http://127.0.0.1:8000"})).is_err());
    assert!(go(json!({"action": "open", "url": "file:///etc/passwd"})).is_err());
    go(json!({"action": "open", "url": "https://example.com"})).unwrap();
    assert!(go(json!({"action": "look"})).unwrap().starts_with("foto"));

    // Its screen, live, and the mouse of the user.
    let (say, hear) = channel();
    let since = Instant::now();
    let screen = Screen::open(&keeper.one(SHARED).machine, move |n| { let _ = say.send(n); }).unwrap();
    assert_eq!(hear.recv_timeout(Duration::from_secs(20)), Ok(News::Picture));
    eprintln!("primera imagen en {:?}", since.elapsed());
    let f = screen.frame().unwrap();
    assert_eq!((f.width, f.height), (1280, 800));
    keeper.hold(SHARED, true);
    assert!(go(json!({"action": "read"})).unwrap_err().contains("control"));
    inside(&id, "document.body.innerHTML='<input id=i style=\"position:fixed;left:0;top:0;width:900px;height:300px\">'; window.did=[]; onclick=()=>did.push('clic'); 1");
    screen.point(300, 300, 0); screen.point(300, 300, 1); screen.point(300, 300, 0);
    std::thread::sleep(Duration::from_millis(500));
    screen.write("Año @ 5€");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(did().contains("clic"));
    assert_eq!(inside(&id, "i.value"), "\"A\\u00f1o @ 5\\u20ac\"");
    // Asking for a hand waits until it is given back.
    std::thread::scope(|s| {
        s.spawn(|| { std::thread::sleep(Duration::from_secs(1)); keeper.hold(SHARED, false); });
        assert!(go(json!({"action": "hand_over", "reason": "Inicia sesión"})).unwrap().contains("devolvió"));
    });
    // How many pictures while the page moves.
    inside(&id, "document.body.innerHTML='<div style=\"height:9000px;background:linear-gradient(red,blue,lime)\">'; let y=0; setInterval(()=>scrollTo(0,y=(y+20)%8000),16); 1");
    while hear.try_recv().is_ok() {}
    std::thread::sleep(Duration::from_secs(3));
    eprintln!("{:.1} imágenes por segundo", hear.try_iter().count() as f32 / 3.0);
    drop(screen);

    let since = Instant::now();
    keeper.sleep(SHARED);
    eprintln!("apagada en {:?}", since.elapsed());
    assert_eq!(keeper.one(SHARED).seen().phase, Phase::Off);
    // What it saved is still there.
    assert!(shell("cat a.txt", false).contains("hola"));
    keeper.erase(SHARED).unwrap();
}
