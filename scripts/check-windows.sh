#!/bin/sh
# Checks the types for Windows from a Mac without its SDK. Two C libraries of others (ring, for TLS) only need four
# headers and an archiver to get through `cargo check`; nothing made here is linked or shipped.
# Usage: scripts/check-windows.sh [cargo check arguments], from anywhere.
set -e
cd "$(dirname "$0")/.."
tools="${CARGO_TARGET_DIR:-$HOME/Library/Caches/bruh-build/voice}/windows-tools"
mkdir -p "$tools/include"
for name in assert string stdlib stdio; do echo '#pragma once' > "$tools/include/$name.h"; done
echo '#define assert(x) ((void)0)' >> "$tools/include/assert.h"
cat >> "$tools/include/string.h" <<'H'
#include <stddef.h>
void *memcpy(void *, const void *, size_t); void *memmove(void *, const void *, size_t);
void *memset(void *, int, size_t); int memcmp(const void *, const void *, size_t);
H
cat > "$tools/lib" <<'H'
#!/bin/sh
# Speaks like lib.exe and works with the ar of macOS.
for word in "$@"; do shift; case "$word" in -out:*|/out:*|/OUT:*) out="${word#*:}";; -nologo|/nologo|/NOLOGO) ;; *) set -- "$@" "$word";; esac; done
rm -f "$out"; exec /usr/bin/ar -rcS "$out" "$@"
H
# The icon and the manifest of the program are for the linker: an empty file is enough to check.
cat > "$tools/llvm-rc" <<'H'
#!/bin/sh
[ "$1" = -V ] && { echo 'Resource Converter no-preprocess'; exit; }
while [ $# -gt 0 ]; do case "$1" in /fo|-fo|/FO) shift; : > "$1";; /fo*|-fo*|/FO*) : > "${1#???}";; esac; shift; done
H
# SQLite, inside the line to WhatsApp, wants the whole of the headers of Windows: for the types an empty object is enough.
cat > "$tools/clang" <<'H'
#!/bin/sh
case " $* " in *sqlite3.c*) while [ $# -gt 0 ]; do case "$1" in -o) shift; : > "$1";; -Fo*|/Fo*) : > "${1#???}";; -o*) : > "${1#-o}";; esac; shift; done; exit;; esac
exec /usr/bin/clang "$@"
H
chmod +x "$tools/lib" "$tools/llvm-rc" "$tools/clang"
export CFLAGS_x86_64_pc_windows_msvc="-I$tools/include" CC_x86_64_pc_windows_msvc="$tools/clang" AR_x86_64_pc_windows_msvc="$tools/lib" RC_x86_64_pc_windows_msvc="$tools/llvm-rc"
exec cargo check --target x86_64-pc-windows-msvc -j3 "$@"
