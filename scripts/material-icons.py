#!/usr/bin/env python3
"""Gathers the Material Icon Theme (MIT) in one file for the explorer: which icon goes with each name, and its drawing.

    npm pack material-icon-theme && tar xzf material-icon-theme-*.tgz
    scripts/material-icons.py package
"""
import json, pathlib, re, sys

package = pathlib.Path(sys.argv[1])
out = pathlib.Path(__file__).parent.parent / "apps/desktop/assets/material"
theme = json.loads((package / "dist/material-icons.json").read_text())
drawing = {name: pathlib.Path(icon["iconPath"]).name for name, icon in theme["iconDefinitions"].items()}

# What the editor knows by its language and not by its ending.
LANGUAGES = {"metal": "wgsl", "mm": "objective-cpp", "m": "objective-c", "bat": "bat", "cmd": "bat", "awk": "awk"}

def opened(icon):
    """The drawing of the same folder, open. The app builds the name the same way."""
    return icon.removesuffix("_light") + "-open" + ("_light" if icon.endswith("_light") else "")

def tables(of):
    files = {k.lower(): v for k, v in of["fileNames"].items() if "/" not in k}
    exts = {k.lower(): v for k, v in of["fileExtensions"].items()}
    folders = {k.lower(): v for k, v in of["folderNames"].items() if "/" not in k}
    for name, icon in of["folderNames"].items():
        assert of["folderNamesExpanded"][name] == opened(icon), name
    return {"files": files, "exts": exts, "folders": folders}

names = tables(theme)
for ending, language in LANGUAGES.items():
    names["exts"].setdefault(ending, theme["languageIds"][language])
# On a light ground some of them are drawn with another ink.
names["light"] = tables(theme["light"])

def drawn(icon):
    """All of one size: some say they are a thousand points wide, and would be kept in memory that large."""
    text = (package / "icons" / drawing[icon]).read_text().strip()
    root = re.search(r"<svg[^>]*>", text)[0]
    box = re.search(r'viewBox="[^"]+"', root) or re.search(r'width="([\d.]+)(?:px)?"', root)
    bare = re.sub(r'\s(width|height)="[^"]*"', "", root)
    if box[0].startswith("width"): bare = bare.replace("<svg", f'<svg viewBox="0 0 {box[1]} {box[1]}"', 1)
    return text.replace(root, bare.replace("<svg", '<svg width="16" height="16"', 1), 1)

used = {"file", "folder", "folder-open"}
for table in (names, names["light"]):
    used.update(table["files"].values(), table["exts"].values(), table["folders"].values())
    used.update(map(opened, table["folders"].values()))
names["drawings"] = {icon: drawn(icon) for icon in sorted(used)}

out.mkdir(parents=True, exist_ok=True)
(out / "icons.json").write_text(json.dumps(names, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n")
(out.parent / "licenses/MaterialIconTheme.txt").write_text((package / "LICENSE").read_text())
print({k: len(v) for k, v in names.items()}, (out / "icons.json").stat().st_size)
