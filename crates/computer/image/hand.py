#!/usr/bin/env python3
"""The hand inside the computer. One order as JSON on standard input, one answer as JSON on standard output.

What presses goes in two orders: `aim` says what would be pressed, and `click` or `key` presses it only if it is still that. Between the
two Bruh decides whether the user has to say yes. It all goes through the page and never to the windows of the browser itself."""
import base64, hashlib, json, os, subprocess, sys, time, urllib.request
from websockets.sync.client import connect

LAST = "/run/bruh/last.json"
KIT = r"""
  const PICK = 'a[href],button,input:not([type=hidden]),textarea,select,summary,label,[role=button],[role=link],[role=tab],[role=checkbox],[role=menuitem],[role=option],[role=switch],[contenteditable=""],[contenteditable=true]';
  const flat = t => String(t ?? '').trim().replace(/\s+/g, ' ');
  // What is drawn there, also inside a component.
  const deep = (x, y) => { let t = document.elementFromPoint(x, y); for (let n; t?.shadowRoot && (n = t.shadowRoot.elementFromPoint(x, y)) && n !== t;) t = n; return t };
  const up = (e, what) => { for (; e; e = e.getRootNode().host) { const f = e.closest(what); if (f) return f } return null };
  const naming = e => { const own = flat(e.getAttribute('aria-label')); if (own) return own; const by = (e.getAttribute('aria-labelledby') || '').split(/\s+/).map(i => i && flat(e.getRootNode().getElementById?.(i)?.innerText)).filter(Boolean).join(' '); if (by) return by;
    const button = e.tagName === 'INPUT' && ['submit', 'button', 'reset', 'image'].includes(e.type); return flat((button ? e.value || e.alt || (e.type === 'submit' ? 'Submit' : '') : '') || e.labels?.[0]?.innerText || e.innerText || e.placeholder || e.title || e.name) };
  const clues = e => flat([e.id, e.name, e.title, ['submit', 'button', 'image'].includes(e.type) ? e.value : '', ...['data-testid', 'data-test', 'data-action', 'formaction', 'aria-describedby'].map(k => e.getAttribute(k)), ...[...e.querySelectorAll('title,img[alt],[aria-label]')].slice(0, 5).map(c => c.textContent || c.alt || c.getAttribute('aria-label'))].filter(v => typeof v === 'string').join(' ')).slice(0, 300);
"""
# What can be pressed and is in sight, and where it is.
FIND = "(() => {" + KIT + r"""
  const all = [];
  for (const e of document.querySelectorAll(PICK)) {
    if (e.tagName === 'LABEL' && e.control) continue;
    const r = e.getClientRects()[0]; if (!r || r.width < 3 || r.height < 3) continue;
    const x = r.x + r.width / 2, y = r.y + r.height / 2;
    if (x < 0 || y < 0 || x > innerWidth || y > innerHeight) continue;
    const top = document.elementFromPoint(x, y); if (!top || !(e.contains(top) || top.contains(e))) continue;
    all.push({kind: e.getAttribute('role') || e.tagName.toLowerCase(), name: naming(e).slice(0, 90), value: e.type === 'password' ? '' : String(e.value ?? '').slice(0, 90), x, y});
    if (all.length === 90) break;
  }
  return {url: location.href, title: document.title, text: (document.body?.innerText || '').replace(/\n{3,}/g, '\n\n').slice(0, 9000), more: scrollY + innerHeight < document.documentElement.scrollHeight - 4, all};
})()"""
# Everything that Bruh needs to know of what is under a point, or of what has the keyboard.
AIM = "(at => {" + KIT + r"""
  let e; if (at) e = deep(at[0], at[1]); else { e = document.activeElement; while (e?.shadowRoot?.activeElement) e = e.shadowRoot.activeElement }
  const bare = {tag: '', type: '', role: '', name: '', seen: '', hint: '', href: '', acts: false, editable: false, search: false, submits: null, post: false, card: false, secret: false, money: []};
  const page = {url: location.href, title: document.title};
  if (!e || e === document.body || e === document.documentElement) return {...bare, ...page};
  const hit = up(e, PICK), t = hit || e, form = t.form || up(t, 'form'), tag = t.tagName.toLowerCase(), type = tag === 'input' || tag === 'button' ? t.type : '';
  const send = form?.querySelector('button:not([type]),button[type=submit],input[type=submit],input[type=image]');
  const box = up(t, '[role=dialog],dialog,form,section,main') || document.body;
  const searching = [t.name, t.id, t.placeholder, t.getAttribute('aria-label'), form?.id, form?.className].map(v => typeof v === 'string' ? v : '').join(' ');
  return {...page, tag, type, role: t.getAttribute('role') || '', name: naming(t).slice(0, 200), seen: flat(t.innerText).slice(0, 200), hint: clues(t), href: tag === 'a' ? t.href : '',
    acts: !!hit || getComputedStyle(e).cursor === 'pointer', editable: t.isContentEditable,
    search: type === 'search' || !!up(t, '[role=search]') || t.getAttribute('role') === 'searchbox' || /^(q|query|s|k|search|buscar)$/i.test(t.name || '') || /\b(search|buscar|busca|busqueda|búsqueda)\b/i.test(searching),
    submits: send ? (naming(send) || clues(send)).slice(0, 200) : null, post: (form?.getAttribute('method') || '').toLowerCase() === 'post',
    card: !!form?.querySelector('[autocomplete^="cc-"]'), secret: t.type === 'password' || /^(cc-|one-time-code|current-password|new-password)/.test(t.autocomplete || ''),
    money: [...new Set((box.innerText || '').slice(0, 20000).match(/(?:[$€£¥]|US\$|S\/|USD|EUR|PEN|MXN)\s?\d[\d.,]*|\d[\d.,]*\s?(?:[€£¥]|USD|EUR|PEN|MXN)/g) || [])].slice(-6)};
})"""
KEYS = {"Return": ("Enter", 13, "\r"), "space": (" ", 32, " "), "Tab": ("Tab", 9, ""), "Escape": ("Escape", 27, ""), "BackSpace": ("Backspace", 8, ""), "Delete": ("Delete", 46, ""),
        "Left": ("ArrowLeft", 37, ""), "Up": ("ArrowUp", 38, ""), "Right": ("ArrowRight", 39, ""), "Down": ("ArrowDown", 40, ""),
        "Home": ("Home", 36, ""), "End": ("End", 35, ""), "Page_Up": ("PageUp", 33, ""), "Page_Down": ("PageDown", 34, "")}

class Page:
    def __enter__(self):
        for _ in range(60):
            try:
                tabs = json.load(urllib.request.urlopen("http://127.0.0.1:9222/json/list", timeout=2))
                tab = next(t for t in tabs if t["type"] == "page" and not t["url"].startswith("devtools:"))
                self.wire, self.n, self.tab = connect(tab["webSocketDebuggerUrl"], max_size=None, open_timeout=5), 0, tab["id"]
                return self
            except Exception: time.sleep(.25)
        raise SystemExit("El navegador no responde")
    def __exit__(self, *_): self.wire.close()
    def ask(self, method, **params):
        self.n += 1
        self.wire.send(json.dumps({"id": self.n, "method": method, "params": params}))
        end = time.time() + 15
        while True:
            try: said = json.loads(self.wire.recv(timeout=max(.1, end - time.time())))
            except TimeoutError: raise RuntimeError("La página no contesta. Puede tener un aviso abierto: pide la mano del usuario.")
            if said.get("id") == self.n:
                if "error" in said: raise RuntimeError(said["error"]["message"])
                return said["result"]
    def js(self, code): return self.ask("Runtime.evaluate", expression=code, returnByValue=True)["result"].get("value")
    def settle(self, most=12):
        end = time.time() + most
        time.sleep(.4)
        while time.time() < end:
            try:
                if self.js("document.readyState") == "complete": break
            except Exception: pass
            time.sleep(.2)
        time.sleep(.3)
    def aim(self, at=None):
        # Where the pointer goes is seen on the screen, and what a page changes under it has changed before it is looked at.
        if at: self.ask("Input.dispatchMouseEvent", type="mouseMoved", x=at[0], y=at[1]); follow(self, at); time.sleep(.15)
        seen = self.js(f"{AIM}({json.dumps(at)})")
        if not isinstance(seen, dict): raise RuntimeError("No se puede ver qué hay ahí")
        seen["mark"] = hashlib.sha256(json.dumps([self.tab, at, seen], sort_keys=True).encode()).hexdigest()
        return seen

def follow(page, at):
    """The drawn pointer goes along. It presses nothing."""
    where = page.js("[screenX + (outerWidth - innerWidth) / 2, screenY + outerHeight - innerHeight]")
    subprocess.run(["xdotool", "mousemove", str(int(where[0] + at[0])), str(int(where[1] + at[1]))], capture_output=True)

def read(page):
    seen = page.js(FIND)
    json.dump(seen, open(LAST, "w"))
    rows = [f"[{i}] {e['kind']} «{e['name']}»" + (f" = {e['value']}" if e["value"] else "") for i, e in enumerate(seen["all"], 1)]
    return {"text": f"{seen['title']}\n{seen['url']}\n\n{seen['text']}\n\nSe puede pulsar:\n" + "\n".join(rows) + ("\n\nHay más abajo." if seen["more"] else "")}

def spot(page, o):
    if "number" not in o:
        bar = page.js("[screenX + (outerWidth - innerWidth) / 2, screenY + outerHeight - innerHeight, innerWidth, innerHeight]")
        x, y = o["x"] - bar[0], o["y"] - bar[1]
        if not (0 <= x < bar[2] and 0 <= y < bar[3]): raise RuntimeError("Ese punto no es de la página. Para ir a una dirección usa open; para volver, la tecla back.")
        return [x, y]
    old = json.load(open(LAST)) if os.path.exists(LAST) else {"all": [], "url": ""}
    i = o["number"] - 1
    if not 0 <= i < len(old["all"]): raise RuntimeError("Ese número no está. Lee la página otra vez.")
    now, was = page.js(FIND), old["all"][i]
    # The page may have moved: what is pressed is what was read, or nothing.
    same = [e for e in now["all"] if (e["kind"], e["name"]) == (was["kind"], was["name"])]
    if now["url"] != old["url"] or not same: raise RuntimeError("La página cambió. Léela otra vez.")
    best = min(same, key=lambda e: abs(e["x"] - was["x"]) + abs(e["y"] - was["y"]))
    return [best["x"], best["y"]]

def still(page, at, mark):
    if page.aim(at)["mark"] != mark: raise RuntimeError("Lo que ibas a pulsar cambió. Lee la página otra vez.")

def key(page, name):
    if name in ("back", "forward"):
        past = page.ask("Page.getNavigationHistory")
        i = past["currentIndex"] + (1 if name == "forward" else -1)
        if not 0 <= i < len(past["entries"]): raise RuntimeError("No hay más páginas en esa dirección")
        page.ask("Page.navigateToHistoryEntry", entryId=past["entries"][i]["id"])
        return page.settle(8)
    if name in ("ctrl+a", "ctrl+z"):
        letter = name[-1]
        page.ask("Input.dispatchKeyEvent", type="rawKeyDown", key=letter, code=f"Key{letter.upper()}", windowsVirtualKeyCode=ord(letter.upper()), modifiers=2, commands=["selectAll" if letter == "a" else "undo"])
        page.ask("Input.dispatchKeyEvent", type="keyUp", key=letter, code=f"Key{letter.upper()}", windowsVirtualKeyCode=ord(letter.upper()), modifiers=2)
        return
    shift = name == "shift+Tab"
    what, code, text = KEYS["Tab" if shift else name]
    both = dict(key=what, code="Space" if name == "space" else what, windowsVirtualKeyCode=code, modifiers=8 if shift else 0)
    page.ask("Input.dispatchKeyEvent", type="keyDown" if text else "rawKeyDown", **both, **({"text": text} if text else {}))
    page.ask("Input.dispatchKeyEvent", type="keyUp", **both)

def main():
    o = json.load(sys.stdin)
    do = o["do"]
    if do == "look":
        shot = subprocess.run(["import", "-window", "root", "-quality", "80", "jpg:-"], check=True, capture_output=True).stdout
        return {"image": base64.b64encode(shot).decode()}
    with Page() as page:
        if do == "open":
            if not o["url"].lower().startswith(("https://", "http://")): return {"error": "Solo direcciones http o https"}
            wrong = page.ask("Page.navigate", url=o["url"]).get("errorText")
            if wrong: return {"error": f"No se pudo abrir: {wrong}"}
            page.settle()
        elif do == "aim":
            page.ask("Page.bringToFront")
            at = spot(page, o) if "number" in o or "x" in o else None
            return {**page.aim(at), "at": at}
        elif do == "click":
            still(page, o["at"], o["mark"])
            for n in range(1, 3 if o.get("double") else 2):
                for kind in ("mousePressed", "mouseReleased"): page.ask("Input.dispatchMouseEvent", type=kind, x=o["at"][0], y=o["at"][1], button="left", clickCount=n)
        elif do == "type":
            if page.aim()["secret"]: return {"error": "Contraseñas, códigos y tarjetas los escribe el usuario. Pide su mano."}
            page.ask("Input.insertText", text=o["text"])
        elif do == "key":
            if "mark" in o: still(page, None, o["mark"])
            key(page, o["key"])
        elif do == "scroll":
            page.ask("Input.dispatchMouseEvent", type="mouseWheel", x=640, y=350, deltaX=0, deltaY=120 * max(1, min(int(o.get("times", 5)), 30)) * (1 if o.get("down", True) else -1))
            time.sleep(.4)
        elif do != "read": return {"error": "Orden desconocida"}
    if do in ("click", "key"):
        # What was pressed may have opened another tab, which is then the one to read.
        with Page() as page: page.settle(8)
    with Page() as page: return read(page)

try: out = main()
except (Exception, SystemExit) as wrong: out = {"error": str(wrong)[:400] or "Falló"}
print(json.dumps(out, ensure_ascii=False))
