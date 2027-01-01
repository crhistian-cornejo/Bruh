#!/usr/bin/env python3
"""Seed a manually created Mac worktree before its first Cargo command. Bruh copies already do this."""
import contextlib
import ctypes
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def seed(root):
    if sys.platform != "darwin" or not (root / ".git").is_file():
        return "No linked Mac worktree."
    if any(os.environ.get(key) for key in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_BUILD_BUILD_DIR")):
        return "Keeping the configured Cargo directories."
    target = root / "target"
    if os.path.lexists(target):
        return "Keeping the existing target."
    # Git lists the main worktree first. Never trust artifacts from an arbitrary sibling.
    listing = subprocess.check_output(["git", "worktree", "list", "--porcelain", "-z"], cwd=root)
    main = Path(os.fsdecode(listing.split(b"\0", 1)[0][len(b"worktree "):]))
    source = main / "target"
    debug = source / "debug"
    if source.is_symlink() or debug.is_symlink() or not debug.is_dir() or not (source / "CACHEDIR.TAG").is_file():
        return "No local debug cache to clone."

    import fcntl
    libc = ctypes.CDLL(None, use_errno=True)
    with contextlib.ExitStack() as stack:
        for name in (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"):
            try:
                lock = stack.enter_context((debug / name).open("rb"))
            except FileNotFoundError:
                continue
            fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
        # Clone only debug. No hard links, recursive copy fallback, or partial target on failure.
        stage = Path(stack.enter_context(tempfile.TemporaryDirectory(dir=root))) / "target"
        stage.mkdir()
        for name in ("CACHEDIR.TAG", ".rustc_info.json", "debug"):
            if libc.clonefile(os.fsencode(source / name), os.fsencode(stage / name), 3):  # NOFOLLOW | NOOWNERCOPY
                raise OSError(ctypes.get_errno(), "clonefile")
        if libc.renamex_np(os.fsencode(stage), os.fsencode(target), 4):  # RENAME_EXCL
            raise OSError(ctypes.get_errno(), "renamex_np")
    return "Cloned target/debug. Cargo will validate the artifacts."


if __name__ == "__main__":
    try:
        print(seed(Path(__file__).resolve().parents[1]))
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"No snapshot ({error}). Use Cargo normally.", file=sys.stderr)
