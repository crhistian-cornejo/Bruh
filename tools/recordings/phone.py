#!/usr/bin/env python3
"""Makes a phone animation for the README: telefono.py <name> <radius> <video> <from> <to> [<video> <from> <to>…]

The videos come from `xcrun simctl io <id> recordVideo --mask=black` or from `adb shell screenrecord`, with the app paired with the
made-up computer (`crates/link/examples/mac.rs`, with BRUH_SHOWCASE=1). The radius is that of the corners, in thousandths of the width.
"""
import pathlib, subprocess, sys, tempfile
from PIL import Image, ImageDraw

SALIDA = pathlib.Path(__file__).resolve().parents[2] / "docs/images/features"
ANCHO, POR_SEGUNDO, QUIETO = 340, 18, 1100

nombre, radio, tramos = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
cuadros = []
with tempfile.TemporaryDirectory() as t:
    for n in range(0, len(tramos), 3):
        video, de, a = tramos[n:n + 3]
        subprocess.run(["ffmpeg", "-v", "error", "-ss", de, "-to", a, "-i", video, "-vf", f"fps={POR_SEGUNDO},scale={ANCHO}:-2:flags=lanczos", f"{t}/{n:03}-%04d.png"], check=True)
    for f in sorted(pathlib.Path(t).glob("*.png")):
        im = Image.open(f).convert("RGB")
        if cuadros and cuadros[-1][0].size == im.size and cuadros[-1][0].tobytes() == im.tobytes(): cuadros[-1][1] += 1000 // POR_SEGUNDO
        else: cuadros.append([im, 1000 // POR_SEGUNDO])
# Nobody wants to watch the person recording make up their mind.
for c in cuadros: c[1] = min(c[1], QUIETO)
cuadros[-1][1] = 1600
ancho, alto = cuadros[0][0].size
mascara = Image.new("L", (ancho * 4, alto * 4))
ImageDraw.Draw(mascara).rounded_rectangle((0, 0, ancho * 4 - 1, alto * 4 - 1), ancho * 4 * radio // 1000, fill=255)
mascara = mascara.resize((ancho, alto), Image.LANCZOS)
for c in cuadros:
    c[0] = c[0].convert("RGBA"); c[0].putalpha(mascara)
SALIDA.mkdir(parents=True, exist_ok=True)
cuadros[0][0].save(SALIDA / f"{nombre}.webp", save_all=True, append_images=[c[0] for c in cuadros[1:]], duration=[c[1] for c in cuadros], loop=0, quality=62, method=5)
print(nombre, len(cuadros), "frames", round((SALIDA / f"{nombre}.webp").stat().st_size / 1e6, 2), "MB")
