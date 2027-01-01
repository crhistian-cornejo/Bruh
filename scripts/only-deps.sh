#!/bin/sh
# Takes our own code and removed dependencies out of a build folder, for CI to keep: scripts/only-deps.sh <build folder>.
set -e
cd "$(dirname "$0")/.."
target="${1:?which build folder}"
if command -v python3 >/dev/null 2>&1 && python3 -c '' 2>/dev/null; then
    py=python3
else
    py=python
fi
# Workspace crates and patched vendor crates change with our code; also prune external crates no longer in Cargo.lock
# so caches restored via restore-keys never grow unbounded.
cargo metadata --locked --no-deps --format-version 1 | "$py" -c '
import json, os, re, shutil, sys

target = sys.argv[1]
meta = json.load(sys.stdin)
ours = {p["name"] for p in meta["packages"]}
if os.path.isdir("vendor"):
    ours.update(e for e in os.listdir("vendor") if os.path.isdir(os.path.join("vendor", e)))
ours_under = {n.replace("-", "_") for n in ours}

locked = set()
if os.path.isfile("Cargo.lock"):
    with open("Cargo.lock", encoding="utf-8") as f:
        locked = set(re.findall(r"(?m)^\[\[package\]\]\s*\nname = \"([^\"]+)\"", f.read()))
keep = locked - ours

def is_legacy_hashed(name, allowed):
    return len(name) > 17 and name[-17] == "-" and all(c in "0123456789abcdef" for c in name[-16:]) and name[:-17] in allowed

for kind in ("debug", "release", "small"):
    root = os.path.join(target, kind)
    if not os.path.isdir(root):
        continue
    for sub in ("incremental", "examples"):
        shutil.rmtree(os.path.join(root, sub), ignore_errors=True)
    build = os.path.join(root, "build")
    if os.path.isdir(build):
        for entry in os.listdir(build):
            if entry not in keep and not is_legacy_hashed(entry, keep):
                shutil.rmtree(os.path.join(build, entry), ignore_errors=True)
    # Legacy Cargo layout fallback (deps/ and .fingerprint/), harmless when absent.
    for sub in ("deps", ".fingerprint"):
        d = os.path.join(root, sub)
        if not os.path.isdir(d):
            continue
        for entry in os.listdir(d):
            stem = entry[3:] if entry.startswith("lib") else entry
            stem = stem.split("-", 1)[0]
            if stem in ours or stem in ours_under:
                p = os.path.join(d, entry)
                if os.path.isdir(p):
                    shutil.rmtree(p, ignore_errors=True)
                else:
                    try:
                        os.unlink(p)
                    except OSError:
                        pass
    for entry in os.listdir(root):
        p = os.path.join(root, entry)
        if os.path.isfile(p) or os.path.islink(p):
            try:
                os.unlink(p)
            except OSError:
                pass

for extra in ("Bruh Native.app", "Bruh Native", "cargo-timings"):
    shutil.rmtree(os.path.join(target, extra), ignore_errors=True)
' "$target"
