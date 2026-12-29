#!/usr/bin/env python3
"""Writes the licences of everything that goes inside the program: licenses.py <target> <output>.
They have to travel with it. A crate that brings no text of its own is named with the licence it declares."""
import json, pathlib, re, subprocess, sys

here = pathlib.Path(__file__).resolve().parent.parent
target, out = sys.argv[1], pathlib.Path(sys.argv[2])
cargo = lambda *a: subprocess.run(["cargo", *a, "--locked"], cwd=here, check=True, capture_output=True, text=True, encoding="utf8").stdout
# Only what is linked on that system: neither the tests nor what builds it.
used = set(cargo("tree", "-p", "bruh-native", "-p", "bruh_whatsapp", "-e", "normal", "--target", target, "--prefix", "none", "-f", "{p}").split("\n"))
used = {" ".join(line.split()[:2]) for line in used if line.strip()}
packages = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", target))["packages"]
texts, bare = {}, []
for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
    name = f'{p["name"]} v{p["version"]}'
    if name not in used: continue
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(?i)(licen[sc]e|copying|notice|unlicense|copyright)", f.name))
    if not files and folder.is_relative_to(here): continue
    for f in files: texts.setdefault(f.read_text("utf8", "replace").replace("\r\n", "\n").strip(), []).append(name)
    if not files: bare.append(f'{name}: {p["license"] or "not declared"}. {p["repository"] or ""}'.rstrip())
parts = [(here / "NOTICE").read_text("utf8").strip(), (here / "LICENSE").read_text("utf8").strip()]
for f in sorted((here / "apps/desktop/assets").rglob("*")):
    if f.is_file() and (f.name.startswith("LICENSE") or f.parent.name == "licenses"): texts.setdefault(f.read_text("utf8").strip(), []).append(f.stem)
parts += [", ".join(dict.fromkeys(names)) + "\n\n" + text for text, names in texts.items()]
if bare: parts.append("No licence text in their package. This is the licence they declare:\n\n" + "\n".join(bare))
out.write_text(("\n\n" + "-" * 78 + "\n\n").join(parts) + "\n", "utf8")
print(f"{len(used)} packages, {len(texts)} texts, {len(bare)} without their own text")
