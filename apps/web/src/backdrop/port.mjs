// Writes glsl-*.js from the shaders of the app and places.js from its lists: `node src/backdrop/port.mjs`, after changing
// any scenes_*.wgsl or place.rs.
// It is a small reader of the WGSL those files use, not of all of it: it works out the type of each `let` and leaves the
// sums as they are, so the web draws with the very numbers of the app. It is not part of the site: nothing imports it.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
const HERE = new URL('.', import.meta.url), FROM = new URL('../../../desktop/src/scenery/', HERE);
const read = n => readFileSync(new URL(`scenes_${n}.wgsl`, FROM), 'utf8');

const TYPES = { f32: 'float', i32: 'int', u32: 'uint', bool: 'bool', vec2f: 'vec2', vec3f: 'vec3', vec4f: 'vec4', vec3u: 'uvec3', mat2x2f: 'mat2' };
const RESERVED = new Set(['out', 'in', 'long', 'half', 'short', 'flat', 'smooth', 'active', 'filter', 'input', 'output', 'common', 'partition', 'sample', 'fixed', 'mix1', 'union', 'using', 'template', 'this', 'cast', 'goto', 'patch', 'sizeof', 'interface', 'resource', 'extern', 'static', 'public', 'inline', 'volatile', 'typedef', 'class', 'enum', 'unsigned', 'superp', 'noinline', 'namespace', 'asm', 'double']);
const LOOK = { size: 'vec2', kind: 'uint', dark: 'uint', front: 'uint', time: 'float', crop: 'vec2', straight: 'uint', shift: 'float', calm: 'uint', haze: 'uint' };
/// The ones whose answer has the type of what they are given; the rest say it here.
const SAME = new Set(['abs', 'sin', 'cos', 'asin', 'acos', 'exp', 'floor', 'ceil', 'fract', 'pow', 'min', 'max', 'clamp', 'mix', 'step', 'sign', 'sqrt', 'normalize', 'saturate', 'atan2', 'select']);
const OTHER = { dot: 'float', length: 'float' };
const name = n => RESERVED.has(n) ? n + '_' : n;

let toks, at, fns = {}, globals = { pixel: 'vec2' }, scopes;
const tokenise = src => src.replace(/\/\/.*$/gm, '').match(/0x[0-9a-fA-F]+u?|\d+\.\d*(?:e[+-]?\d+)?|\d+u?|[A-Za-z_]\w*|->|&&|\|\||[=!<>]=|[-+*\/]=|\+\+|--|[^\s\w]/g);
const peek = (n = 0) => toks[at + n], next = () => toks[at++];
const want = t => { const got = next(); if (got !== t) throw Error(`«${t}» expected, «${got}» came: ${toks.slice(at - 14, at + 6).join(' ')}`); };
const has = t => peek() === t && (at++, true);
const find = n => { for (const s of scopes) if (n in s) return s[n]; if (n in globals) return globals[n]; throw Error(`who is ${n}? ${toks.slice(at - 14, at + 6).join(' ')}`); };

function type() {
    const t = next();
    if (t === 'array') { want('<'); const of = type(); want(','); const n = next(); want('>'); return { of, n }; }
    if (t === 'ptr') { want('<'); want('function'); want(','); const of = type(); want('>'); return { inout: of }; }
    if (!TYPES[t]) throw Error('type ' + t);
    return TYPES[t];
}
const float = s => { let [a, b] = s.split('.'); a = a.replace(/^0+(?=\d)/, ''); b = b.replace(/0+$/, ''); return b ? (a === '0' ? '' : a) + '.' + b : a + '.'; };
// An integer without a suffix takes the type of what it goes with.
const fit = (e, t) => e.t === 'free' ? { s: t === 'float' || /^vec|^mat/.test(t) ? e.s + '.' : t === 'uint' ? e.s + 'u' : e.s, t: /^vec|^mat/.test(t) ? 'float' : t } : e;
const known = e => e.t === 'free' ? { s: e.s, t: 'int' } : e;
function args() { const all = []; want('('); while (!has(')')) { all.push(expr()); has(','); } return all; }
function atom() {
    const t = next();
    if (t === '(') { const e = expr(); want(')'); return { s: `(${e.s})`, t: e.t }; }
    if (t === '-') { const e = post(); return { s: '-' + e.s, t: e.t }; }
    if (t === '!') { const e = post(); return { s: '!' + e.s, t: 'bool' }; }
    // Pointers are `inout` here: neither taking one nor following it is written.
    if (t === '&' || t === '*') return post();
    if (/^0x|^\d+u$/.test(t)) return { s: t, t: 'uint' };
    if (/^\d+$/.test(t)) return { s: t, t: 'free' };
    if (/^\d/.test(t)) return { s: float(t), t: 'float' };
    if (t === 'array') { at--; const ty = type(); const a = args(); return { s: `${ty.of}[${ty.n}](${a.map(x => x.s)})`, t: ty }; }
    if (peek() === '(') {
        let a = args();
        if (TYPES[t]) { const g = TYPES[t]; if (a.length === 1 && a[0].t === g) return a[0]; return { s: `${g}(${a.map(x => /^vec/.test(g) ? fit(x, 'float').s : x.s)})`, t: g }; }
        if (fns[t]) return { s: `${name(t)}(${a.map((x, i) => fit(x, fns[t].params[i]).s)})`, t: fns[t].t };
        const lead = a.find(x => /vec/.test(x.t)) || a.find(x => x.t !== 'free' && x.t !== 'bool') || a[0];
        a = a.map(x => fit(x, lead.t));
        // GLSL has no `min(float, vec)`, and what it does have is written the same.
        if (t === 'select') return { s: `(${a[2].s}?${a[1].s}:${a[0].s})`, t: lead.t };
        if (t === 'saturate') return { s: `clamp(${a[0].s},0.,1.)`, t: a[0].t };
        if (t === 'atan2') return { s: `atan(${a.map(x => x.s)})`, t: lead.t };
        if (SAME.has(t)) return { s: `${t}(${a.map(x => x.s)})`, t: lead.t };
        if (OTHER[t]) return { s: `${t}(${a.map(x => x.s)})`, t: OTHER[t] };
        throw Error('function ' + t);
    }
    if (t === 'look') { want('.'); const f = next(); return { s: 'u_' + f, t: LOOK[f] }; }
    if (t === 'true' || t === 'false') return { s: t, t: 'bool' };
    const ty = find(t);
    return { s: name(t), t: ty.inout || ty };
}
function post() {
    let e = atom();
    for (;;) {
        if (has('.')) { const f = next(); e = { s: `${e.s}.${f}`, t: f.length === 1 ? (e.t[0] === 'u' ? 'uint' : 'float') : (e.t[0] === 'u' ? 'uvec' : 'vec') + f.length }; }
        else if (has('[')) { const i = known(expr()); want(']'); e = { s: `${e.s}[${i.s}]`, t: e.t.of }; }
        else return e;
    }
}
const LEVELS = [['||'], ['&&'], ['|'], ['^'], ['&'], ['==', '!='], ['<', '>', '<=', '>='], ['<<', '>>'], ['+', '-'], ['*', '/', '%']];
const op = level => { const two = peek() + peek(1); if (LEVELS[7].includes(two) && level === 7) { at += 2; return two; } if (LEVELS[level].includes(peek()) && !(two === '<<' || two === '>>')) return next(); };
function expr(level = 0) {
    if (level === LEVELS.length) return post();
    let a = expr(level + 1);
    for (let o; (o = op(level));) {
        let b = expr(level + 1);
        if (level !== 7) { const [x, y] = [a, b]; a = fit(x, y.t === 'free' ? 'free' : y.t); b = fit(y, x.t === 'free' ? 'free' : x.t); }
        else b = known(b);
        if (a.t === undefined || b.t === undefined) throw Error('untyped ' + a.s + o + b.s);
        // Its remainder keeps the sign of what is divided. All that is divided here is positive, so `mod` is the same.
        if (o === '%' && (a.t === 'float')) { a = { s: `mod(${a.s},${b.s})`, t: 'float' }; continue; }
        const t = level === 5 || level === 6 || level < 2 ? 'bool' : level === 7 ? a.t : a.t === 'mat2' && b.t === 'vec2' ? 'vec2' : /vec/.test(b.t) ? b.t : a.t;
        a = { s: a.s + o + (b.s[0] === '-' && o === '-' ? ' ' : '') + b.s, t };
    }
    return a;
}
const declare = (n, t) => { scopes[0][n] = t; };
const written = (t, n) => t.of ? `${t.of} ${n}[${t.n}]` : `${t} ${n}`;
function simple() {
    if (peek() === 'let' || peek() === 'var' || peek() === 'const') {
        next(); const n = next(); let t; if (has(':')) t = type();
        if (!has('=')) { declare(n, t); return written(t, name(n)); }
        let e = expr(); e = t ? fit(e, t) : known(e); declare(n, t || e.t);
        return `${written(t || e.t, name(n))}=${e.s}`;
    }
    const e = post(), o = next();
    if (o === ';' || o === ')') { at--; return e.s; }
    if (o === '++' || o === '--') return e.s + o;
    if (!/^[-+*\/]?=$/.test(o)) throw Error('statement ' + e.s + ' ' + o);
    return e.s + o + fit(expr(), e.t).s;
}
function block() { want('{'); scopes.unshift({}); let s = ''; while (!has('}')) s += statement(); scopes.shift(); return `{${s}}`; }
// Braces round a single statement that declares nothing are only weight.
const slim = b => { const inner = b.slice(1, -1); return inner && !/[{}]|\bif\b|\belse\b|\bfor\b/.test(inner) && inner.indexOf(';') === inner.length - 1 && !/^(float|int|vec|uvec|bool|mat)/.test(inner) ? inner : b; };
function statement() {
    const t = peek();
    if (has(';')) return '';
    if (t === '{') return block();
    if (has('if')) { const c = expr(); const s = c.s[0] === '(' && whole(c.s) ? c.s : `(${c.s})`; let out = `if${s}${slim(block())}`; if (has('else')) { const e = peek() === 'if' ? statement() : slim(block()); out += 'else' + (e[0] === '{' ? '' : ' ') + e; } return out; }
    if (has('for')) { scopes.unshift({}); want('('); const a = simple(); want(';'); const b = expr(); want(';'); const c = simple(); want(')'); const d = block(); scopes.shift(); return `for(${a};${b.s};${c})${d}`; }
    if (has('return')) { if (has(';')) return 'return;'; const e = expr(); want(';'); return `return ${e.s};`; }
    if (has('continue') || has('break')) { want(';'); return t + ';'; }
    const s = simple(); want(';'); return s + ';';
}
const whole = s => { let d = 0; for (let i = 0; i < s.length; i++) { if (s[i] === '(') d++; if (s[i] === ')' && !--d) return i === s.length - 1; } };

const made = {}, homes = {}, scenes = [];
const SKIP = new Set(['scene_vertex', 'life_fragment', 'scene_fragment', 'reveal_fragment', 'gradient']);
function signature() {
    const n = next(); want('('); const params = []; scopes = [{}];
    while (!has(')')) { while (has('@')) { next(); if (peek() === '(') args(); } const p = next(); want(':'); if (TYPES[peek()] || peek() === 'ptr') params.push([p, type()]); else params.push([p, next()]); has(','); }
    let t = 'void'; if (has('->')) { while (has('@')) { next(); if (peek() === '(') args(); } t = type(); }
    return { n, params, t };
}
const head = (n, params, t) => `${t} ${name(n)}(${params.map(([p, y]) => y.inout ? `inout ${y.inout} ${name(p)}` : `${y} ${name(p)}`)})`;
function skipBlock() { want('{'); for (let d = 1; d;) { const t = next(); if (t === '{') d++; if (t === '}') d--; } }
const FILES = ['tools', 'grain', 'high', 'fields', 'water', 'night', 'life'], text = Object.fromEntries(FILES.map(f => [f, read(f)]));
const all = f => { toks = tokenise(text[f]); at = 0; };
// First who there is, as in WGSL a function can be called before it is written.
for (const f of FILES) { all(f); while (at < toks.length) if (next() === 'fn') { const m = toks[at]; if (SKIP.has(m)) continue; const { n, params, t } = signature(); fns[n] = { params: params.map(p => p[1].inout || p[1]), t }; } }
for (const f of FILES) {
    all(f);
    while (at < toks.length) {
        const t = next();
        if (t === 'const') { const n = next(); want(':'); const ty = type(); want('='); scopes = [{}]; const e = expr(); want(';'); globals[n] = ty; made[n] = `const ${ty} ${n}=${e.s};`; homes[n] = f; continue; }
        if (t !== 'fn') continue;
        if (SKIP.has(peek())) { next(); while (peek() !== '{') next(); skipBlock(); continue; }
        const { n, params, t: ty } = signature();
        for (const [p, y] of params) declare(p, y);
        if (n !== 'alive') { made[n] = head(n, params, ty) + block(); homes[n] = f; continue; }
        // What is alive is one function per place, so that each one is prepared with nothing of the others.
        want('{'); let before = ''; while (peek() !== 'switch') before += statement();
        next(); expr(); want('{');
        while (!has('}')) {
            if (has('default')) { has(':'); skipBlock(); continue; }
            want('case'); const kinds = [next()]; while (has(',')) kinds.push(next()); want(':');
            const body = block().slice(1, -1);
            for (const k of kinds) { const id = 'alive' + parseInt(k); made[id] = head(id, params, ty) + `{${before}${body}return c;}`; homes[id] = f; }
        }
        statement(); want('}');
    }
}
// Which function draws each place, as the two `switch` of the shader say it.
for (const [, k, call] of (text.life.match(/fn scene_fragment[\s\S]*/)[0]).matchAll(/case (\d+)u: \{ c = (\w+)\(/g)) scenes[k] = call;
for (const [, k, call] of (text.grain.match(/fn gradient\([\s\S]*?\n}/)[0]).matchAll(/case (\d+)u: \{ return (\w+)\(/g)) scenes[k] = call;
scenes[39] = text.grain.match(/default: \{ return (\w+)\(/)[1];

const js = (title, pick, more = '') => `// ${title} Made by port.mjs from apps/desktop/src/scenery/scenes_*.wgsl: change those and run it again.\n${more}export default {\n${Object.keys(made).filter(pick).map(n => `${n}: ${JSON.stringify(made[n])}`).join(',\n')}\n};\n`;
const save = (n, s) => { writeFileSync(new URL(n, HERE), s); console.log(n, s.length); };
save('glsl-grain.js', js('The tools of the shaders and the gradients.', n => homes[n] === 'tools' || homes[n] === 'grain' || n === 'printed', `export const SCENES = ${JSON.stringify(scenes)};\n`));
save('glsl-scenes.js', js('The scenes at rest.', n => !['tools', 'grain', 'life'].includes(homes[n])));
save('glsl-life.js', js('What moves in the scenes.', n => homes[n] === 'life' && n !== 'printed'));

// MARK: The places and the themes

const rust = readFileSync(new URL('place.rs', FROM), 'utf8'), WORDS = new URL('../../../../crates/lang/words/', HERE);
const words = Object.assign({}, ...readdirSync(WORDS).map(f => JSON.parse(readFileSync(new URL(f, WORDS), 'utf8'))));
const english = n => words[n]?.[0] ?? n;
const part = v => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
const light = c => 0.2126 * part((c >> 16 & 255) / 255) + 0.7152 * part((c >> 8 & 255) / 255) + 0.0722 * part((c & 255) / 255);
const contrast = (a, b) => { const [x, y] = [light(a), light(b)]; return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const mix = (a, b, t) => [16, 8, 0].reduce((all, s) => { const [x, y] = [a >> s & 255, b >> s & 255]; return all | Math.round(x + (y - x) * t) << s; }, 0);
/// place::fit: the same colour, only as much lighter or darker as white words over it need.
function fit2(c, dark) {
    const [low0, high0] = dark ? [0.16, 0.29] : [0.05, 0.16], now = light(c);
    if (now >= low0 && now <= high0) return c;
    const over = now > high0, end = over ? 0 : 0xFFFFFF; let [low, high] = [0, 1];
    for (let i = 0; i < 12; i++) { const mid = (low + high) / 2, tried = light(mix(c, end, mid)); if (over ? tried > high0 : tried < low0) low = mid; else high = mid; }
    return mix(c, end, high);
}
/// place::readable
function readable(c, ground, least) {
    const end = light(ground) < 0.18 ? 0xFFFFFF : 0;
    for (let i = 0; i <= 25; i++) { const m = mix(c, end, i * 0.04); if (contrast(m, ground) >= least) return m; }
    return end;
}
const css = c => '#' + c.toString(16).padStart(6, '0'), INK = [0x1B1B1B, 0xECECEC], pair = f => ({ light: f(false), dark: f(true) });
const hexes = s => s.match(/0x[0-9A-F]{6}/g).map(Number);
const gradients = rust.match(/LANDS[\s\S]*?\n\];/)[0].split('land("meadow"')[0].split('land("').length - 1;
const places = [...rust.matchAll(/land\("([^"]+)", mark!\("([^"]+)"\), \((.*?)\), \((.*?)\)\)/g)].map(([, id, title, a, g], n) => {
    const accent = hexes(a), ground = hexes(g);
    return { id, name: english(title), gradient: n >= gradients, ...pair(d => { const i = d ? 0 : 1; return [ground[i], INK[+d], accent[i], mix(ground[i], accent[i], d ? 0.24 : 0.22)].map(css); }) };
});
const tone = (bg, ink, accent, wash) => ({ bg: css(bg), ink: css(ink), accent: css(accent), wash: wash.map(css) });
const editors = [...rust.matchAll(/ theme\("([^"]+)", "([^"]+)", \((.*?)\), \((.*?)\)\)/g)].map(([, id, title, n, d]) => ({ id, name: title, ...pair(dark => {
    const [bg, ink, accent] = hexes(dark ? n : d);
    return tone(bg, readable(ink, bg, 7), fit2(accent, dark), [0.05, 0.13].map(p => mix(bg, accent, p)));
}) }));
/// Backdrop::light of a palette: the hue of its tint, strong enough to be seen over its own ground.
function shine(tint, dark) {
    const [r, g, b] = [16, 8, 0].map(s => (tint >> s & 255) / 255), max = Math.max(r, g, b), min = Math.min(r, g, b), l = (max + min) / 2, d = max - min;
    let s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1)), h = d === 0 ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    if (s < 0.12) [h, s] = [0.62, 0.42]; else [h, s] = [h / 6, Math.max(s, 0.62)];
    const L = dark ? 0.62 : 0.52, a = s * Math.min(L, 1 - L);
    return [0, 8, 4].map(n => { const k = (n + h * 12) % 12; return Math.round((L - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))) * 255); }).reduce((all, v) => all << 8 | v, 0);
}
const palettes = [...rust.matchAll(/palette\("([^"]+)", mark!\("([^"]+)"\), (0x\w+), \[(.*?)\], \[(.*?)\]\)/g)].map(([, id, title, tint, n, d]) => ({ id, name: english(title), ...pair(dark => { const w = hexes(dark ? n : d); return tone(w[0], INK[+dark], shine(Number(tint), dark), w); }) }));
const plain = { id: 'natural', name: english('Natural'), ...pair(dark => tone(dark ? 0x1E1E1E : 0xF5F5F5, INK[+dark], 0x7B78FB, dark ? [0x2E2E31, 0x212123] : [0xF0F0F2, 0xE3E4E7])) };
// In the order of the gallery: the plain one, the palettes, the themes of Bruh and those of the editors.
const own = editors.findIndex(t => t.id === 'sillar'), themes = [plain, ...palettes, ...editors.slice(own), ...editors.slice(0, own)];
const lines = l => l.map(x => '    ' + JSON.stringify(x).replace(/"(\w+)":/g, '$1:')).join(',\n');
save('places.js', `// What can stand behind the window. Made by port.mjs from apps/desktop/src/scenery/place.rs: change that and run it again.
/// The order is the one the shader knows them by. Of each light: paper, ink, accent and the colour of its air.
export const PLACES = [\n${lines(places)},\n];
/// \`wash\` is what is painted behind the window, from one corner to the other; \`bg\` is the colour of its panels.
export const THEMES = [\n${lines(themes)},\n];\n`);
