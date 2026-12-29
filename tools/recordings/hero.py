#!/usr/bin/env python3
"""Takes the two pictures of the README, light and dark, with made-up data in a folder of its own.

    python3 tools/recordings/hero.py

It needs Pillow and the app built with `--features puppet` (BRUH_APP says where it is). It writes `docs/images/chat-light.webp` and
`chat-dark.webp`.
"""
import json, os, pathlib, subprocess, sys, tempfile, time
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = os.environ.get("BRUH_APP", str(pathlib.Path.home() / "Library/Caches/bruh-build/native/debug/bruh-native"))
GIT = {f"GIT_{who}_{what}": value for who in ("AUTHOR", "COMMITTER") for what, value in (("NAME", "Alex"), ("EMAIL", "alex@example.com"))}

BEFORE = """import { sum, TAX } from "./total";

export function pay(cart: Cart) {
    const lines = cart.lines.filter(l => l.units > 0);
    const net = round(sum(lines));
    const total = round(net * (1 + TAX));
    return { total, currency: "EUR" };
}
"""
AFTER = """import { sum, TAX } from "./total";

/** Rounds once, at the end, so no cent is lost. */
export function pay(cart: Cart) {
    const lines = cart.lines.filter(l => l.units > 0);
    if (lines.length === 0) throw new Error("The cart is empty");
    const net = sum(lines);
    const total = round(net * (1 + TAX));
    return { total, currency: cart.currency ?? "EUR" };
}
"""
TEST = """import { pay } from "./pay";

test("does not lose a cent", () => {
    expect(pay(cart(19.99, 3)).total).toBe(72.56);
});
"""
ANSWER = """Fixed. The total was off by a cent because it was **rounded twice**: once before tax and once after.

### What changed

- `pay.ts` now rounds only at the end.
- An empty cart gives a clear error instead of charging 0.
- A new test covers the case you reported.

All 18 tests pass."""


def project(at):
    (at / "src").mkdir(parents=True)
    git = lambda *words: subprocess.run(["git", "-C", str(at), *words], check=True, stdout=subprocess.DEVNULL, env=dict(os.environ, **GIT))
    (at / "src/pay.ts").write_text(BEFORE)
    git("init", "-q", "-b", "main"); git("add", "."); git("commit", "-qm", "First version")
    (at / "src/pay.ts").write_text(AFTER)
    (at / "src/pay.test.ts").write_text(TEST)


def home(at, shop):
    now = time.time()
    (at / "chats").mkdir(parents=True)
    claude, codex = dict(client="claude", model="claude-opus-5-6", effort="high"), dict(client="codex", model="gpt-6.2-sol", effort="medium")

    def said(name, text, ago): return dict(id=f"{name}-{ago}", text=text, created=now - ago, client="claude", model="claude-opus-5-6")
    crew = [("reviewer", 0, "Reviews every change", "Two notes on the last change."), ("designer", 1, "Designs screens", "Three covers are ready."), ("docs", 2, "Keeps the guides up to date", "The guide is up to date.")]
    (at / "agentes.json").write_text(json.dumps([dict(profile=dict(id=n, name=n, client="claude", model="claude-opus-5-6", tone=tone, role=role), items=[said(n, text, 7200)]) for n, tone, role, text in crew]))
    step = lambda n, tool, kind, title: dict(id=f"s{n}", tool=tool, kind=kind, title=title, began=now - 120 + n * 9, ended=now - 112 + n * 9)
    steps = [step(1, "read", "tool", "Read pay.ts"), step(2, "edit", "edit", "Edited pay.ts"), step(3, "bash", "command", "Ran npm test")]
    talk = [dict(id="a", mine=True, text="The total is one cent off when I buy three of the same item. Can you fix it?", created=now - 130),
            dict(id="b", text=ANSWER, created=now - 60, seconds=64, steps=steps, **{k: claude[k] for k in ("client", "model")})]
    chats = [("pay", "Fix the rounding error", claude, talk, 60), ("mail", "Send receipts by email", codex, [dict(id="c", mine=True, text="Send the receipt by email", created=now - 1500), said("mail", "Receipts are sent when a payment ends.", 1200)], 1200)]
    for name, title, engine, items, ago in chats:
        (at / f"chats/{name}.json").write_text(json.dumps(dict(id=name, title=title, named=True, project=str(shop), engine=engine, access="ask", items=items, created=now - ago - 100, updated=now - ago)))
    (at / "ajustes.json").write_text(json.dumps(dict(projects=[str(shop)], quiet=True, apart=False)))


def shoot(name, look):
    with tempfile.TemporaryDirectory(prefix="bruh-hero-") as folder:
        t = pathlib.Path(folder)
        project(t / "shop"); home(t / "home", t / "shop"); (t / "copies").mkdir()
        shot, to = t / "shot.png", ROOT / f"docs/images/{name}.webp"
        (t / "script").write_text(f"grow\nmaterial solid\nwait 1.5\nsize 1280x760\nwait 1\nchat 0\nwait 1\nside changes\nwait 2.5\nshot {shot}\nquit\n")
        env = {k: v for k, v in os.environ.items() if not k.startswith("BRUH_")}
        env.update(BRUH_NATIVE_HOME=str(t / "home"), BRUH_NATIVE_COPIES=str(t / "copies"), BRUH_SCRIPT=str(t / "script"), BRUH_OWNER="Alex", BRUH_LANG="en", BRUH_LOOK=look)
        done = subprocess.run([APP], env=env, capture_output=True, text=True, timeout=90)
        for line in done.stderr.splitlines():
            if "panicked" in line or "no conozco" in line: print(line, file=sys.stderr)
        Image.open(shot).convert("RGB").save(to, quality=88, method=6)
        print(to)


if __name__ == "__main__":
    shoot("chat-light", "claro")
    shoot("chat-dark", "oscuro")
