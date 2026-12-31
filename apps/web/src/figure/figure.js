// Bruh and the faces of his agents, drawn and moved as the app does: how they move is crates/figure in WebAssembly and how they
// are drawn is its shader in WebGL2 (apps/web/figure-wasm). Both are fetched when the first canvas is about to be seen.
//
//   const him = bruh(canvas, { palette: 7 });          him.set({ mood: 'delighted', dance: true });
//   const it = agent(canvas, { tone: 2, state: 'work' }); it.set({ state: 'done' }); it.poke(); it.destroy();
//
// The size the canvas has in CSS decides how fine it is drawn. An agent takes a square whose sides are 1.2 times its head, so that
// no ear is cut, and when it hops the canvas itself goes up: leave room over it, or `overflow` visible.

const DPR = 2;
const POINTS = [160, 168]; // The canvas he is drawn on.
const CUT = 120; // The square of it a head is cut from.
const FINE = 240; // A head is drawn at least this big and then shrunk, or its small eyes would break.
const POSTERS = 10;

const MOODS = ['calm', 'warm', 'listening', 'curious', 'thinking', 'unsure', 'delighted', 'startled', 'angry', 'deflated'];
const ACTIVITIES = ['thinking', 'terminal', 'files', 'search', 'editing', 'changing', 'creating', 'approval', 'web', 'tool', 'writing'];
const SHAPES = ['ears', 'lock', 'stone', 'bear', 'rabbit', 'antenna', 'human', 'man', 'woman', 'round', 'block', 'drop'];
const STATES = { rest: 'calm', work: 'thinking', done: 'warm' };

const look = (name, colors, light = false) => ({ name, light, colors: colors.split(' ').map((c) => '#' + c) });
/** The colours of Bruh (`LOOKS`), in the order `palette` counts them: five from top to bottom, and the cool and warm lights. */
export const palettes = [
  look('Bruh', 'e6d2f4 ff6aa8 ff5a86 ff9238 ffc84a 6fbdf2 ffb04a'),
  look('Ocean', 'e9faff 889af9 6853ef 308dff 50f5eb 7467ec c8faff'),
  look('Aurora', 'ffefbd ffb873 ff5478 b34ae7 813dff fa85d8 ffdfad'),
  look('Forest', 'e4ffd8 5ce2b5 16b1aa 2ee385 e0ff77 368a87 95fcdc'),
  look('Tangerine', 'ffe0c2 ff9c52 ff6a28 f24a14 dd3205 ffc08a ff8a4a'),
  look('Lime', 'f0ffb4 b8ec4c 8fdc34 5cc848 3fb548 dcff9a a6ea35', true),
  look('Sky', 'dff3ff 8accff 55b0ff 3a86fa 2a5cf0 bfe9ff 7ab8ff', true),
  look('Grape', 'f0e2ff b98cff 9160f7 6f3fe6 5428c4 d8baff a070ff'),
  look('Bubblegum', 'ffe3ee ff9cc8 ff5fa6 f03a88 dd1c70 ffc4dc ff7ab4'),
  look('Lemon', 'fff6b8 ffe25c ffc928 ffae1c ff9318 fff3a0 ffd978', true),
  look('Mint', 'd6fff0 9af5d8 5fe0bd 35c8a6 1fa98e c0fff0 7df0cb', true),
  look('Ink', '8a8698 34313f 1d1b25 131119 0b0a10 4a4658 2a2734'),
];

const place = (list, name, or = 0) => { const at = list.indexOf(name); return at < 0 ? or : at; };
const seconds = () => performance.now() / 1000;

// MARK: What draws. One WebGL2 context for every canvas: browsers only give a page a few.

const VERTEX = `#version 300 es
uniform vec4 part;out vec2 uv;out vec2 cut;
void main(){cut=vec2((gl_VertexID<<1)&2,gl_VertexID&2);uv=part.xy+cut*part.zw;gl_Position=vec4(cut*vec2(2,-2)+vec2(-1,1),0,1);}`;

let wasm; // What moves them.
let paper, gl; // The canvas nobody sees, and its context.
let plain, dancing; // The two programs. The one with music is only made when somebody dances.
let source;

async function program(dance) {
  const make = (kind, text) => { const s = gl.createShader(kind); gl.shaderSource(s, text); gl.compileShader(s); return s; };
  const p = gl.createProgram();
  const parts = [make(gl.VERTEX_SHADER, VERTEX), make(gl.FRAGMENT_SHADER, `#version 300 es\n${dance ? '#define DANCE\n' : ''}${source}`)];
  for (const s of parts) gl.attachShader(p, s);
  gl.linkProgram(p);
  // Compiling takes a while on some cards: asked for before it ends, it would stop the page.
  const later = gl.getExtension('KHR_parallel_shader_compile');
  while (later && !gl.isContextLost() && !gl.getProgramParameter(p, later.COMPLETION_STATUS_KHR)) await new Promise((go) => setTimeout(go, 16));
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(`figure: ${gl.getProgramInfoLog(p) || gl.getShaderInfoLog(parts[1]) || 'no program'}`);
  for (const s of parts) gl.deleteShader(s);
  return { p, u: gl.getUniformLocation(p, 'u'), part: gl.getUniformLocation(p, 'part'), shine: gl.getUniformLocation(p, 'shine') };
}

let loading;
/** Fetches both halves, once. It says whether there is somebody who can draw. */
function load() {
  return (loading ??= (async () => {
    paper = document.createElement('canvas');
    gl = paper.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, powerPreference: 'low-power' });
    if (!gl) return false;
    const file = fetch(new URL('./figure.wasm', import.meta.url)).then(async (got) => {
      if (!got.ok) throw new Error(`figure.wasm: ${got.status}`);
      // Not `instantiateStreaming`: it refuses the file when the server does not say what it is.
      return (await WebAssembly.instantiate(await got.arrayBuffer())).instance.exports;
    });
    const [made, shader] = await Promise.all([file, import('./shader.js')]);
    source = shader.default;
    plain = await program(false);
    wasm = made;
    // The card went away: a new driver, or too long in the background.
    paper.addEventListener('webglcontextlost', (e) => { e.preventDefault(); plain = dancing = choreography = null; });
    paper.addEventListener('webglcontextrestored', async () => {
      try { plain = await program(false); } catch { return; }
      for (const it of all) it.due = 0;
      plan();
    });
    return true;
  })().catch((why) => { console.warn(why); return false; }));
}
let choreography;
function dances() { choreography ??= program(true).then((p) => { dancing = p; }, (why) => console.warn(why)); }

/** Draws what the last call to `wasm` left: `part` of his canvas, w by h, and into `it` where it goes. */
function draw(it, part, w, h, music) {
  const fine = Math.max(paper.width, w), tall = Math.max(paper.height, h);
  if (fine > paper.width || tall > paper.height) { paper.width = fine; paper.height = tall; }
  const at = wasm.out();
  const brush = (music && dancing) || plain;
  gl.useProgram(brush.p);
  gl.viewport(0, 0, w, h);
  gl.uniform4fv(brush.u, new Float32Array(wasm.memory.buffer, at, 184));
  gl.uniform4fv(brush.part, part);
  gl.uniform2fv(brush.shine, new Float32Array(wasm.memory.buffer, at + 736, 2));
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  const { canvas, pen } = it;
  // As big as it fits, in the middle.
  const k = Math.min(canvas.width / w, canvas.height / h);
  pen.clearRect(0, 0, canvas.width, canvas.height);
  pen.imageSmoothingQuality = 'high';
  pen.drawImage(paper, 0, paper.height - h, w, h, (canvas.width - w * k) / 2, (canvas.height - h * k) / 2, w * k, h * k);
}

// MARK: When. A single loop, which sleeps until the first of them has something to show.

const all = new Set();
let timer = 0, frame = 0;
const less = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');

function plan() {
  clearTimeout(timer);
  if (frame || !wasm || !plain || document.hidden) return;
  let first = Infinity;
  for (const it of all) if (it.seen || !it.drawn) first = Math.min(first, it.due);
  if (first === Infinity) return;
  const wait = first - performance.now();
  // The screen gives the pace; it is only asked for a frame close to when one is due.
  if (wait > 20) timer = setTimeout(() => { frame = requestAnimationFrame(turn); }, wait - 8);
  else frame = requestAnimationFrame(turn);
}
function turn() {
  frame = 0;
  if (!plain) return;
  const now = performance.now();
  for (const it of all) {
    // Half a frame of the screen of grace, or 30 a second would come out as 20.
    if (!(it.seen || !it.drawn) || it.due > now + 8) continue;
    if (!it.canvas.width || !it.canvas.height || !it.near) { it.due = Infinity; continue; }
    const wait = it.paint(now, less?.matches);
    it.drawn = true;
    it.picture = null;
    it.due = less?.matches ? Infinity : Math.max(now, it.due + wait > now ? it.due + wait : now + wait);
  }
  plan();
}
function wake(it) { it.due = performance.now(); if (it.near) plan(); }

let near, seen, sizes, watching = false;
function watch() {
  if (watching) return;
  watching = true;
  const by = new WeakMap();
  watch.by = by;
  // A little before it comes into view it is fetched and drawn once; it only moves while it is seen.
  near = new IntersectionObserver((news) => { for (const { target, isIntersecting } of news) { const it = by.get(target); if (isIntersecting && it && !it.near) approach(it); } }, { rootMargin: '300px' });
  seen = new IntersectionObserver((news) => { for (const { target, isIntersecting } of news) { const it = by.get(target); if (it) { it.seen = isIntersecting; if (isIntersecting) wake(it); } } });
  sizes = new ResizeObserver((news) => { for (const { target } of news) { const it = by.get(target); if (it) fit(it); } });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) for (const it of all) wake(it); });
  less?.addEventListener('change', () => { for (const it of all) wake(it); });
}
async function approach(it) {
  it.near = true;
  // Its picture first: what draws takes a moment, and in a window nobody sees it does not even start.
  if (!plain || document.hidden) poster(it);
  if (await load()) { if (all.has(it)) { it.begin(); it.ready = true; wake(it); } }
}
function fit(it) {
  const { canvas } = it, scale = Math.min(devicePixelRatio || 1, DPR);
  const wide = canvas.clientWidth, tall = canvas.clientHeight;
  const w = Math.round(wide * scale), h = Math.round(tall * scale);
  if (!w || !h || (w === canvas.width && h === canvas.height)) return;
  canvas.width = w;
  canvas.height = h;
  // With no size in CSS, its own pixels would have changed the one it has in the page.
  if (canvas.clientWidth !== wide || canvas.clientHeight !== tall) { canvas.style.width = wide + 'px'; canvas.style.height = tall + 'px'; }
  if (it.picture && !it.drawn) stamp(it);
  // At once: a canvas that changes its size is left empty.
  else if (it.ready && plain) { it.paint(performance.now(), less?.matches); it.drawn = true; wake(it); }
}

/** Where nothing can be drawn, a picture of it. */
function poster(it) {
  const picture = new Image();
  picture.onload = () => { if (it.drawn) return; it.picture = picture; stamp(it); };
  picture.src = `${import.meta.env?.BASE_URL ?? '/'}assets/faces/${it.poster}.webp`;
}
function stamp({ canvas, pen, picture }) {
  const k = Math.min(canvas.width / picture.width, canvas.height / picture.height), w = picture.width * k, h = picture.height * k;
  pen.clearRect(0, 0, canvas.width, canvas.height);
  pen.imageSmoothingQuality = 'high';
  pen.drawImage(picture, (canvas.width - w) / 2, (canvas.height - h) / 2, w, h);
}

function enter(it) {
  watch();
  Object.assign(it, { pen: it.canvas.getContext('2d'), near: false, seen: false, ready: false, drawn: false, due: 0, hands: new AbortController() });
  all.add(it);
  watch.by.set(it.canvas, it);
  fit(it);
  for (const w of [sizes, near, seen]) w.observe(it.canvas);
  return it;
}
function leave(it, free) {
  if (!all.delete(it)) return;
  for (const w of [sizes, near, seen]) w.unobserve(it.canvas);
  watch.by.delete(it.canvas);
  it.hands.abort();
  if (it.ready) free(it.him);
}

// MARK: Who

/**
 * The head of an agent, as `crew/avatar.rs` draws it. At rest it is still but for a gesture now and then, `work` is its turn at
 * work, and `done` smiles after a hop. It also hops when the pointer comes over it.
 * `tone` is any number from 0; `portrait` from 1 to 9 is one of the looks the app offers, and 0 the one of its tone.
 */
export function agent(canvas, { tone = 0, portrait = 0, state = 'rest' } = {}) {
  const guise = (tone % 1000) + (portrait >= 0 && portrait <= 9 ? portrait * 10000 : 0);
  let mood = STATES[state] ?? 'calm', poked = -Infinity;
  const it = enter({
    canvas,
    poster: `agent-${tone % POSTERS}`,
    begin() { it.him = wasm.agent_new(guise); wasm.agent_mood(it.him, place(MOODS, mood)); },
    paint(now, still) {
      const wait = wasm.agent_frame(it.him, now / 1000, now / 1000 - poked, !!still);
      const [up, squash] = new Float32Array(wasm.memory.buffer, wasm.out() + 744, 2);
      const side = Math.max(FINE, Math.min(canvas.width, canvas.height));
      draw(it, [(1 - CUT / POINTS[0]) / 2, (1 - CUT / POINTS[1]) / 2, CUT / POINTS[0], CUT / POINTS[1]], side, side, false);
      // It is squashed against its foot, which is where the head ends and not where the picture does.
      const moved = up || squash;
      if (moved || it.moved) {
        const foot = 0.1 / 1.2, tall = Math.min(canvas.clientWidth, canvas.clientHeight);
        canvas.style.scale = moved ? `${1 + squash} ${1 - squash}` : '';
        canvas.style.translate = moved ? `0 ${((squash * 0.5 - foot * squash - up) * tall).toFixed(2)}px` : '';
        it.moved = !!moved;
      }
      return wait ? wait * 1000 : mood === 'thinking' ? 33 : 16;
    },
  });
  const poke = () => {
    // Asked again while it hops, it goes on with the one it is in.
    if (seconds() - poked < 1.5) return;
    poked = seconds();
    wake(it);
  };
  canvas.addEventListener('pointerenter', poke, { signal: it.hands.signal });
  return {
    set({ state: next, mood: asked } = {}) {
      const before = mood;
      mood = MOODS.includes(asked) ? asked : STATES[next] ?? (asked === null ? 'calm' : mood);
      if (it.ready && mood !== before) wasm.agent_mood(it.him, place(MOODS, mood));
      if (next === 'done' && before === 'thinking') poke();
      wake(it);
    },
    poke,
    destroy() { leave(it, (him) => wasm.agent_free(him)); canvas.style.scale = canvas.style.translate = ''; },
  };
}

// Where the pointer is, for all of them.
let pointer = null, followed = false;
function follow() {
  if (followed) return;
  followed = true;
  addEventListener('pointermove', (e) => {
    if (less?.matches) return;
    pointer = { x: e.clientX, y: e.clientY, at: performance.now() };
    for (const it of all) if (it.follows && it.seen && it.due > pointer.at + 33) wake(it);
  }, { passive: true });
}

/**
 * Bruh as he stands on the desktop (`float/hub.rs`): he greets, looks at the pointer, gets curious under it, takes caresses and
 * answers to a click. `mood` is his own until one is given, and `null` gives it back to him. `palette` is a place in `palettes`, or
 * `null` for the colours of each mood. `dance` is `true` or one of his 24 ways of dancing, from 0.
 */
export function bruh(canvas, { palette = 0, shape = 'ears', head = false, follow: follows = true } = {}) {
  let mood = null, activity = null, dance = false;
  let over = false, petted = -Infinity, last = null, strokes = 0, told = '', shown = -1;
  const born = seconds(), look = [0, 0];
  const feeling = () => {
    if (mood) return place(MOODS, mood);
    const t = seconds();
    return place(MOODS, t - petted < 5 ? 'delighted' : over ? 'curious' : t - born < 1.4 && !less?.matches ? 'warm' : 'calm');
  };
  const it = enter({
    canvas,
    follows,
    poster: 'bruh',
    begin() { it.him = wasm.bruh_new(place(SHAPES, shape), head); },
    paint(now, still) {
      const feels = feeling(), does = activity ? place(ACTIVITIES, activity, -1) : -1, style = dance === false ? -1 : dance === true ? 0 : dance;
      const asks = [feels, does, palette ?? -1, style].join();
      if (asks !== told) {
        told = asks;
        wasm.bruh_set(it.him, feels, does, palette ?? -1, style);
        if (style >= 0) it.music = true;
        // He takes a change of mood with a little jump.
        if (shown >= 0 && shown !== feels && does < 0) wasm.bruh_touch(it.him, false);
        shown = feels;
      }
      if (it.music && !dancing) dances();
      let pace = 50;
      if (follows && pointer) {
        const box = canvas.getBoundingClientRect(), size = Math.min(box.width / POINTS[0], box.height / POINTS[1]);
        const x = pointer.x - box.left - box.width / 2, y = pointer.y - box.top - box.height / 2;
        look[0] = Math.tanh(x / 440);
        look[1] = Math.tanh(y / 400);
        // Sixty with the hand close, thirty while it moves, twenty at rest and ten when he is left alone.
        const since = now - pointer.at;
        pace = since < 1000 && Math.hypot(x, y) < 146 * size ? 16 : since < 600 ? 33 : since > 120000 ? 100 : 50;
      }
      if (feels === 4) pace = Math.min(pace, 33);
      const moving = wasm.bruh_step(it.him, it.last ? Math.min((now - it.last) / 1000, 0.1) : 0, look[0], look[1], !!still);
      it.last = now;
      // As fine as the screen, in his proportions.
      const k = Math.min(canvas.width / POINTS[0], canvas.height / POINTS[1]);
      draw(it, [0, 0, 1, 1], Math.max(1, Math.round(POINTS[0] * k)), Math.max(1, Math.round(POINTS[1] * k)), it.music);
      return moving ? 16 : pace;
    },
  });
  if (follows) follow();
  const { signal } = it.hands;
  const touch = (pet) => { if (it.ready) { wasm.bruh_touch(it.him, pet); wake(it); } };
  // Only his head hears the hand, and going to and fro over it is a caress.
  canvas.addEventListener('pointermove', (e) => {
    const box = canvas.getBoundingClientRect(), size = Math.min(box.width / POINTS[0], box.height / POINTS[1]);
    const x = (e.clientX - box.left - box.width / 2) / size, y = (e.clientY - box.top - box.height / 2) / size;
    const was = over;
    over = Math.hypot(x, y) < 54 || (!head && Math.abs(x) < 68 && y > 15 && y < 73);
    if (was !== over) wake(it);
    if (Math.hypot(x, y) >= 43) { last = null; strokes = 0; return; }
    const before = last;
    last = [x, y];
    if (!before || seconds() - petted < 1.16) return;
    strokes += Math.min(Math.hypot(x - before[0], y - before[1]) * size, 8);
    if (strokes >= 118) { strokes = 0; petted = seconds(); touch(true); }
  }, { signal, passive: true });
  canvas.addEventListener('pointerleave', () => { over = false; last = null; strokes = 0; wake(it); }, { signal });
  canvas.addEventListener('click', () => touch(false), { signal });
  return {
    set(next = {}) {
      if ('mood' in next) mood = MOODS.includes(next.mood) ? next.mood : null;
      if ('activity' in next) activity = ACTIVITIES.includes(next.activity) ? next.activity : null;
      if ('palette' in next) palette = next.palette;
      if ('dance' in next) dance = next.dance ?? false;
      wake(it);
    },
    poke: () => touch(false),
    destroy() { leave(it, (him) => wasm.bruh_free(him)); },
  };
}
