#!/bin/sh
# The words of the app: every text the compiler finds in the code is in its catalog, every entry has English and Chinese,
# and no language loses a value on the way. No network, no simulator; half a minute.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp -d "${TMPDIR:-/tmp}/bruh-words.XXXXXX")
find "$here/Bruh" "$here/Compartido" -name '*.swift' | sed 's/.*/"&"/' > "$out/files"
(cd "$out" && xcrun -sdk iphonesimulator swiftc -c -parse-as-library -module-name Bruh -target arm64-apple-ios26.0-simulator -swift-version 6 \
    -default-isolation MainActor -D DEBUG -suppress-warnings -import-objc-header "$here/../../crates/link/bruh_link.h" \
    -emit-localized-strings -emit-localized-strings-path "$out" @files)
python3 -I - "$here" "$out" <<'PY'
import collections, glob, json, re, sys
here, out = sys.argv[1], sys.argv[2]
bad = []
def read(name): return json.load(open(f'{here}/Bruh/{name}.xcstrings'))['strings']
HOLE = re.compile(r'%(?:(\d+)\$)?(#@\w+@|arg|@|lld|llu|ld|lf|d|f|%)')
def holes(text, subs={}):
    """What a text takes, by the place of each value."""
    found, next_ = collections.Counter(), 0
    for place, kind in HOLE.findall(text):
        if kind == '%': continue
        next_ += 1
        if kind.startswith('#@'):
            sub = subs.get(kind[2:-1])
            if sub is None: found['missing ' + kind] += 1
            else: found[(sub['argNum'], sub['formatSpecifier'])] += 1
        else: found[(int(place or next_), kind)] += 1
    return found
def leaves(one):
    if 'stringUnit' in one: yield one['stringUnit']
    for forms in one.get('variations', {}).values():
        for form in forms.values(): yield from leaves(form)
    for sub in one.get('substitutions', {}).values(): yield from leaves(sub)
for name in ('Localizable', 'InfoPlist'):
    for key, entry in read(name).items():
        if entry.get('shouldTranslate') is False: continue
        for lang in ('en', 'zh-Hans'):
            one = entry.get('localizations', {}).get(lang)
            units = list(leaves(one or {}))
            if not units or any(u.get('state') != 'translated' or not u.get('value') for u in units):
                bad.append(f'{name}: falta {lang} en «{key}»'); continue
            if name != 'Localizable': continue
            subs = one.get('substitutions', {})
            if 'stringUnit' in one: values = [one['stringUnit']['value']]
            else: values = [u['value'] for u in units]
            for value in values:
                if holes(value, subs) != holes(key): bad.append(f'{name}: los huecos de {lang} no son los de «{key}»: «{value}»')
            for sub in subs.values():
                if any('%arg' not in u['value'] for u in leaves(sub)): bad.append(f'{name}: falta %arg en {lang}, «{key}»')
catalog, seen = read('Localizable'), set()
files = glob.glob(f'{out}/*.stringsdata')
for file in files:
    data = json.load(open(file))
    for table, items in data.get('tables', {}).items():
        for item in items:
            seen.add(item['key'])
            if item['key'] not in catalog: bad.append(f"no está en el catálogo: «{item['key']}» ({data.get('source', '').split('/')[-1]})")
if not seen: bad.append('el compilador no dio ningún texto')
# What no code says any more; what is marked as manual is said by the link.
bad += [f'ya no se usa: «{key}»' for key, entry in catalog.items() if key not in seen and entry.get('extractionState') != 'manual']
# A Spanish text handed around as a plain String is one the compiler does not see: it is told by its letters. Left out are
# the names nobody reads (moods, activities), what is compared with what the computer says, and each language's own name.
PLAIN = {'Activity.swift', 'Mood.swift', 'Marks.swift', 'Pace.swift', 'Weather.swift'}
def bare(text): return re.sub(r'\\\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)|%(\d\$)?(@|lld)', '%', text).replace('\\"', '"')
known = {bare(key) for key in catalog}
for path in glob.glob(f'{here}/Bruh/**/*.swift', recursive=True):
    name = path.split('/')[-1]
    if name in PLAIN: continue
    for number, line in enumerate(open(path), 1):
        if line.lstrip().startswith('//') or 'let aliases' in line: continue
        for text in re.findall(r'"((?:\\\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)|\\.|[^"\\])*)"', line):
            if re.search('[áéíóúñÁÉÍÓÚÑ¿¡]', bare(text)) and bare(text) not in known and text != 'Español':
                bad.append(f'texto sin traducir en {name}:{number}: «{text}»')
for line in sorted(set(bad)): print('✗', line)
print(f'{len(seen)} textos en el código, {len(catalog)} en el catálogo' + ('' if bad else ': completos'))
sys.exit(1 if bad else 0)
PY
