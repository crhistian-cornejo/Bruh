#!/usr/bin/env python3
"""Records the README animations with the real app and made-up data: record.py <scene> [<scene>…]

Each scene is a script in `scenes/`, with the orders of `apps/desktop/src/room/puppet.rs`, and there are more here:
  graba <ms>          films for that long
  escribe <text>      types it letter by letter, filming
  notch-foto <ms>     the camera island over a desktop, held still for that long
  web <ms>            the window with the browser page put in its place, held still for that long
It writes `docs/images/features/<scene>.webp`. It needs Pillow and the app built with
`--features puppet` (BRUH_APP says where it is). It never opens the conversations of whoever runs it.
"""
import json, os, pathlib, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from PIL import Image

AQUI = pathlib.Path(__file__).resolve().parent
SALIDA = AQUI.parents[1] / "docs/images/features"
APP = os.environ.get("BRUH_APP", str(pathlib.Path.home() / "Library/Caches/bruh-build/native/debug/bruh-native"))
ANCHO = 960
PASO = 50  # ms: with less, the file grows and nobody notices
ENTRADA = """wait 1.2
accounts
lists
conectores demo
grow
size 964x640
material solid
hello 0
landscape live
mouse 5 655
wait 0.8"""


def guion(texto, cuadros):
    """The script with the orders from here turned into the app's. Also returns the header values (`# key: value`)."""
    fuera, cabeza, n = ENTRADA.splitlines(), {}, 0
    for linea in texto.splitlines():
        if linea.startswith("#"):
            clave, _, valor = linea[1:].partition(":")
            cabeza[clave.strip()] = valor.strip()
            continue
        orden, _, resto = linea.strip().partition(" ")
        if orden == "graba":
            fuera.append(f"film {cuadros}/{n:04} {resto}"); n += 1
        elif orden == "escribe":
            previo, _, nuevo = resto.rpartition("|")
            for i in range(1, len(nuevo) + 1):
                fuera += [f"type {previo}{nuevo[:i]}", f"film {cuadros}/{n:04} 1"]; n += 1
        elif orden == "notch-foto":
            fuera += [f"notch shot {cuadros}/{n:04}-0000={resto}.png", "wait 0.4"]; n += 1
        elif orden == "web":
            fuera += [f"web-shot {cuadros}/{n:04}-0000={resto}.png", "wait 1.4"]; n += 1
        elif orden:
            fuera.append(linea.strip())
    return "\n".join(fuera) + "\nquit\n", cabeza


def monta(cuadros, nombre, zona):
    """Joins the stretches: each frame lasts as long as the next one really took to arrive."""
    tramos = {}
    for f in sorted(cuadros.glob("*.png")):
        tramo, ms = f.stem.split("-")
        ms, _, quieto = ms.partition("=")
        tramos.setdefault(tramo, []).append((int(ms), f, int(quieto or 0)))
    todos = []
    for uno in tramos.values():
        uno.sort()
        paso = max(30, (uno[-1][0] - uno[0][0]) // max(1, len(uno) - 1)) if len(uno) > 1 else 45
        for i, (ms, f, quieto) in enumerate(uno):
            todos.append([f, quieto or ((uno[i + 1][0] - ms) if i + 1 < len(uno) else paso)])

    # Frames that come too close together give their time to the one before; the last one always stays.
    pocos = []
    for i, (f, dura) in enumerate(todos):
        if pocos and pocos[-1][1] < PASO and i + 1 < len(todos): pocos[-1][1] += dura
        else: pocos.append([f, dura])
    todos = pocos

    def abre(f):
        im = Image.open(f).convert("RGB")
        im = im.crop((round(im.width * zona[0]), round(im.height * zona[1]), round(im.width * zona[2]), round(im.height * zona[3])))
        return im.resize((ANCHO, round(im.height * ANCHO / im.width)), Image.LANCZOS)
    with ThreadPoolExecutor(8) as varios:
        imagenes = list(varios.map(abre, [t[0] for t in todos]))
    # A window that is still growing gives a first frame of another size, and an animation has only one.
    imagenes = [im if im.size == imagenes[-1].size else im.resize(imagenes[-1].size) for im in imagenes]
    # What does not change is a single, longer frame.
    limpios = []
    for im, (_, dura) in zip(imagenes, todos):
        if limpios and limpios[-1][0].size == im.size and limpios[-1][0].tobytes() == im.tobytes():
            limpios[-1][1] += dura
        else:
            limpios.append([im, dura])
    SALIDA.mkdir(parents=True, exist_ok=True)
    limpios[0][0].save(SALIDA / f"{nombre}.webp", save_all=True, append_images=[i for i, _ in limpios[1:]], duration=[d for _, d in limpios],
                       loop=0, quality=62, method=5, minimize_size=False, allow_mixed=True)
    peso = (SALIDA / f"{nombre}.webp").stat().st_size
    print(f"{nombre}: {len(limpios)} frames, {sum(d for _, d in limpios) / 1000:.1f} s, {peso / 1e6:.2f} MB", flush=True)


def graba(nombre):
    with tempfile.TemporaryDirectory(prefix=f"bruh-{nombre}-") as t:
        t = pathlib.Path(t)
        cuadros = t / "cuadros"
        for d in (cuadros, t / "casa/chats", t / "copias"): d.mkdir(parents=True)
        texto, cabeza = guion((AQUI / f"scenes/{nombre}.bruh").read_text().replace("$ESCENAS", str(AQUI / "scenes")).replace("$CASA", str(t)), cuadros)
        (t / "guion").write_text(texto)
        (t / "casa/ajustes.json").write_text(json.dumps(dict(projects=[], quiet=True, apart=False)))
        if cabeza.get("antes"):
            subprocess.run(["sh", str(AQUI / "scenes" / cabeza["antes"]), str(t)], check=True, stdout=subprocess.DEVNULL, env=dict(os.environ, PYTHON=sys.executable))
        env = {k: v for k, v in os.environ.items() if not k.startswith("BRUH_")}
        env.update(BRUH_NATIVE_HOME=str(t / "casa"), BRUH_NATIVE_COPIES=str(t / "copias"), BRUH_SCRIPT=str(t / "guion"), BRUH_OWNER="Alex", BRUH_LOOK=cabeza.get("tema", "claro"))
        for par in cabeza.get("entorno", "").split():
            clave, _, valor = par.partition("="); env[clave] = valor.replace("$CASA", str(t))
        sitio = None
        if cabeza.get("web"):
            sitio = subprocess.Popen([sys.executable, "-m", "http.server", "8765", "--bind", "127.0.0.1", "-d", str(AQUI / "scenes" / cabeza["web"])], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            with (t / "log").open("w") as log: subprocess.run([APP], env=env, stdout=log, stderr=log, timeout=150)
        finally:
            if sitio: sitio.terminate()
        quejas = [l for l in (t / "log").read_text().splitlines() if "no conozco" in l or "panicked" in l or "sin foto" in l]
        if quejas: print(nombre, *quejas[:5], sep="\n  ", file=sys.stderr)
        if os.environ.get("GUARDA"): shutil.copytree(t, pathlib.Path(os.environ["GUARDA"]) / nombre, dirs_exist_ok=True)
        monta(cuadros, nombre, [float(v) for v in cabeza.get("zona", "0 0 1 1").split()])


if __name__ == "__main__":
    for nombre in sys.argv[1:] or sorted(p.stem for p in (AQUI / "scenes").glob("*.bruh")): graba(nombre)
