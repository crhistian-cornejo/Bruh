// The silk of the opening of Bruh behind anything: the cloth of apps/desktop/src/scenery/splash_silk.wgsl once it is open and
// coloured, coming in as cloth.rs brings it, with the clock and the pixel budget of apps/web/src/backdrop/silk.js.
// It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  /** 0 to 2; at 0 the cloth rests. */
  speed: number;
  /** 0 to 100; at 50 the grain is the one of the app. */
  grain: number;
  /** -180 to 180 degrees around the colour wheel. */
  hue: number;
  /** 0 to 80px. */
  radius: number;
  /** Off, it is a still piece of cloth. */
  motion: boolean;
};

export const defaults: Options = { speed: 1, grain: 50, hue: 0, radius: 0, motion: true };

/** A moment at which the folds leave the middle quiet and some light at the foot (`FOLDS` in cloth.rs). */
const REST = 22;
/** Seconds the cloth takes to settle, and from how many seconds before its folds it comes. */
const SETTLE = 2.2, FROM = 7;
/** Seconds the cloth remembers a pointer that stopped. */
const HELD = 3;
const FPS = 30, MOST_PIXELS = 1_350_000;

const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2((gl_VertexID << 1) & 2, gl_VertexID & 2) * 2. - 1., 0., 1.); }`;

const FRAGMENT = `#version 300 es
precision highp float;
precision highp int;
uniform vec2 size;
uniform float time, reveal, night, grain;
uniform vec3 hand; // Pointer x, y (-1..1, down) and how much the cloth feels it
out vec4 ink;

// Integer hash, so the grain has no columns on any graphics card.
float hash(vec2 p) {
  uint h = uint(int(floor(p.x))) * 1597334677u ^ uint(int(floor(p.y))) * 3812015801u;
  h = (h ^ (h >> 15u)) * 2246822519u;
  h = h ^ (h >> 13u);
  return float(h >> 8u) / 16777216.;
}

// One fold, from the thread into the hollow and back to the edge. Both sides meet at .82, so the repeat has no seam.
float pleat(float x, float soft) {
  float s = fract(x), crease = (s - .8) * 34., back = 1. - s;
  float cloth = (mix(.1, .3, s) + .5 * smoothstep(.46 - soft, .46 + soft, s)) * (1. - .62 / (1. + crease * crease));
  cloth = mix(cloth, .42, 1. - smoothstep(0., .16, back));
  return cloth + .4 * exp(-back * 26.) + .72 * exp(-s * 48.);
}

// How much light each point gives back, and a slow swell without creases for the edges that travel over it.
vec2 drape(vec2 p, float t, vec2 at, float unfurl) {
  vec2 dp = p - at; // Satin gives way around the pointer.
  float touch = exp(-dot(dp, dp) * 3.5) * hand.z;
  vec2 q = vec2(p.x + .86, .5 - p.y) * 1.06 + dp * touch * .16;
  q += .28 * vec2(sin(q.y * 2.5 + t), cos(q.x * 1.9 - t * .8));
  q += .11 * vec2(sin(q.y * 3.9 - t * 1.3 + 1.7), cos(q.x * 3.1 + t + .6));
  float soft = mix(.05, .3, .5 + .5 * sin(q.y * 3.2 + t * .7));
  float across = q.x * 1.36 + q.y * .5 - t * .1 + unfurl * .16;
  return vec2(pleat(across, soft), sin(across * 3.1 + 1.2) * .62 + sin(q.y * 2.3 - t) * .3);
}

// Night: black, wine, rose, ember and candle.
vec3 ember(float v) {
  vec3 c = mix(vec3(.012, .008, .020), vec3(.169, .059, .271), smoothstep(0., .16, v));
  c = mix(c, vec3(.678, .192, .400), smoothstep(.12, .46, v));
  c = mix(c, vec3(1.000, .541, .290), smoothstep(.42, .86, v));
  return mix(c, vec3(1.000, .839, .569), smoothstep(.84, 1.2, v));
}

// Day: the same cloth in the morning, from milk to lilac, rose and apricot.
vec3 dawn(float v) {
  vec3 c = mix(vec3(1.000, .984, .973), vec3(.868, .784, .988), smoothstep(.02, .24, v));
  c = mix(c, vec3(.940, .520, .700), smoothstep(.20, .52, v));
  c = mix(c, vec3(1.000, .690, .478), smoothstep(.48, .88, v));
  return mix(c, vec3(1.000, .894, .722), smoothstep(.86, 1.2, v));
}

void main() {
  vec2 pos = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y);
  float aspect = size.x / size.y, open = smoothstep(0., 1., reveal), zoom = mix(1.26, 1., open);
  vec2 p = vec2((pos.x / size.x - .5) * aspect, pos.y / size.y - .5);
  vec2 cloth = drape(p * zoom, time * .2, hand.xy * vec2(.5 * aspect, .5) * zoom, 1. - reveal);
  float swell = clamp(cloth.y, -1., 1.);

  // The light comes from under the right side and grazes the far corner; the middle stays quiet for what goes over it.
  float slant = p.y + p.x * .34 / max(aspect * .62, 1.) + .05 * swell;
  float below = smoothstep(-.30, .52, slant), far = (1. - smoothstep(-.62, -.12, slant)) * .74;
  float middle = length((p - vec2(0., -.01)) * vec2(1.12, 2.35));
  float v = cloth.x * max(below, far) * (1. - exp(-middle * middle * 2.1) * .62) * mix(1.34, 1.12, night);

  // Violet where the light is far, fire where it is near.
  float d = clamp(.5 + p.x / max(aspect, .5) * .72 + p.y * .62 + swell * .08, 0., 1.);
  float cool = (1. - smoothstep(.18, .66, d)) * (1. - smoothstep(.62, 1.05, v));
  vec3 dark = mix(ember(v), vec3(.46, .29, .92) * (.03 + v * 1.25), cool * .84) * mix(.76, 1., open);
  vec3 day = mix(dawn(v), mix(vec3(.985, .972, 1.), vec3(.530, .470, .960), smoothstep(.06, .54, v)), cool * .82);
  vec3 c = mix(day, dark, night);

  // It opens from the middle.
  float edge = mix(-.10, length(vec2(aspect * .5, .5)) * 1.06 + .52, reveal);
  float veil = 1. - smoothstep(edge - .40, edge, length(p * vec2(.92, 1.04)) - swell * .055);
  veil = max(veil * smoothstep(0., .06, reveal), smoothstep(.94, .99, reveal));

  // The grain shows where there is light, or colour by day.
  float speck = hash(pos) + hash(pos.yx + vec2(71., 113.)) - 1.;
  float energy = mix(1. - min(c.r, c.b), max(c.r, c.b), night);
  c += speck * grain * veil * (.008 + .078 * smoothstep(.1, .8, energy));
  ink = vec4(clamp(c, 0., 1.) * veil, veil);
}`;

type Frame = { time: number; reveal: number; night: boolean; grain: number; hand: [number, number, number] };

/** The program on a context, or nothing if this computer cannot run it. */
function brush(gl: WebGL2RenderingContext): ((frame: Frame) => void) | null {
  const program = gl.createProgram();
  for (const [type, code] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const shader = gl.createShader(type);
    if (!program || !shader) return null;
    gl.shaderSource(shader, code);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  const place = (name: string) => gl.getUniformLocation(program, name);
  const size = place('size'), time = place('time'), reveal = place('reveal'), night = place('night'), grain = place('grain'), hand = place('hand');
  return (frame) => {
    const { width, height } = gl.canvas;
    gl.viewport(0, 0, width, height);
    gl.uniform2f(size, width, height);
    gl.uniform1f(time, frame.time);
    gl.uniform1f(reveal, frame.reveal);
    gl.uniform1f(night, frame.night ? 1 : 0);
    gl.uniform1f(grain, frame.grain);
    gl.uniform3fv(hand, frame.hand);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}

/** The same light in plain CSS, still, for when there is no WebGL. `grain` is 1 as in the app. */
function plain(night: boolean, grain: number): Partial<CSSStyleDeclaration> {
  // Grey sand around the middle: laid as overlay, it shows in the colour and leaves the darkest and the lightest alone.
  const row = `${grain} 0 0 0 ${0.5 - grain / 2} `;
  const sand = `<svg xmlns='http://www.w3.org/2000/svg' width='240' height='240'><filter id='g' x='0' y='0' width='100%' height='100%' color-interpolation-filters='sRGB'><feTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='${row}${row}${row}0 0 0 0 1'/></filter><rect width='240' height='240' filter='url(#g)'/></svg>`;
  const shade = (alpha: number) => (night ? `rgb(3 2 5/${alpha})` : `rgb(255 251 248/${alpha})`);
  // One fold: the hollow, its light, a crease and the thread at the edge, as in `pleat`.
  const folds = `repeating-linear-gradient(62deg,${shade(0.86)} 0%,${shade(0.8)} 9%,${shade(0.1)} 17%,${shade(0.05)} 22%,${shade(0.62)} 25%,${shade(0.2)} 28%,${shade(0.12)} 32%,${shade(0)} 33.4%,${shade(0.86)} 34.4%)`;
  const light = night
    ? 'radial-gradient(120% 95% at 88% 112%,#ffd691 0%,#ff8a4a 22%,#ad3166 48%,rgb(43 15 69/.7) 70%,transparent 88%),radial-gradient(80% 90% at 0% 0%,#6b43d6 0%,#2b0f45 48%,transparent 82%),#030205'
    : 'radial-gradient(120% 95% at 88% 112%,#ffe4b8 0%,#ffb07a 22%,#f085b3 46%,rgb(221 200 252/.8) 68%,transparent 88%),radial-gradient(80% 90% at 0% 0%,#8778f5 0%,#ddc8fc 46%,transparent 82%),#fffbf8';
  return { background: `url("data:image/svg+xml,${encodeURIComponent(sand)}"),${folds},${light}`, backgroundBlendMode: 'overlay,normal,normal,normal' };
}

const within = (value: number | undefined, low: number, high: number, kept: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : kept;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    speed: within(next.speed, 0, 2, kept.speed),
    grain: within(next.grain, 0, 100, kept.grain),
    hue: within(next.hue, -180, 180, kept.hue),
    radius: within(next.radius, 0, 80, kept.radius),
    motion: next.motion ?? kept.motion,
  };
}

/** Lays the silk under whatever `host` has, over all of it. A host without a height of its own gets one of 16:9. */
export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');

  // The width and height are said because a grid that centres its children would shrink a layer that only has `inset`.
  const layer = doc.createElement('div'), canvas = doc.createElement('canvas');
  layer.setAttribute('aria-hidden', 'true');
  layer.style.cssText = 'all:unset;position:absolute;inset:0;z-index:-1;display:block;width:100%;height:100%;pointer-events:none;forced-color-adjust:none';
  // A canvas only keeps to its corners if it clips, and `all:unset` takes away the clip browsers give it.
  canvas.style.cssText = 'all:unset;position:absolute;inset:0;display:block;width:100%;height:100%;border-radius:inherit;overflow:hidden;overflow:clip';
  // Its ink says which light the host is in, and the end of its transition, that the light changed, whoever changed it.
  layer.style.color = 'CanvasText';
  layer.style.color = 'light-dark(#000,#fff)';
  layer.style.setProperty('transition', 'color 10ms', 'important');
  layer.append(canvas);

  // What the host has to have for a layer to lie under its content. It gets its own back in the end.
  const dressed = host.hasAttribute('style');
  const lent: { name: string; own: string; ours: string }[] = [];
  function lend(name: string, value: string) {
    const own = host.style.getPropertyValue(name);
    host.style.setProperty(name, value);
    lent.push({ name, own, ours: host.style.getPropertyValue(name) });
  }
  function fit() {
    if (!host.isConnected) return;
    const look = view.getComputedStyle(host);
    if (look.display === 'none') return;
    if (look.display === 'inline') lend('display', 'block');
    if (look.position === 'static') lend('position', 'relative');
    if (look.isolation === 'auto') lend('isolation', 'isolate');
    const room = host.clientHeight - parseFloat(look.paddingTop) - parseFloat(look.paddingBottom);
    if (room < 1 && look.aspectRatio === 'auto') lend('aspect-ratio', '16 / 9');
  }

  let gl: WebGL2RenderingContext | null = null;
  let paint: ReturnType<typeof brush> = null;
  let asked = false, seen = false, gone = false;
  let frame = 0, last = 0;
  let clock = REST, pace = 0;
  /** From 0 to 1, how much of its entrance the cloth has done. */
  let come = 0;
  // Where the pointer is on the page, and where the cloth feels it: it follows late, as heavy satin.
  let pointer: { x: number; y: number; at: number } | null = null;
  const hand: Frame['hand'] = [0, 0, 0];

  const alive = () => options.motion && options.speed > 0 && !less.matches;
  const ready = () => !gone && seen && !doc.hidden && layer.clientWidth > 0 && layer.clientHeight > 0;
  const restless = () => paint !== null && (alive() || pace > 0 || hand[2] > 0 || come < 1);

  function draw() {
    if (!asked) {
      // The context is asked for when it is first seen: a browser only keeps a few alive.
      asked = true;
      gl = canvas.getContext('webgl2', { antialias: false, depth: false, powerPreference: 'low-power' });
      paint = gl && brush(gl);
    }
    const night = view.getComputedStyle(layer).color.includes('255');
    const bare = !paint || !gl || gl.isContextLost();
    canvas.style.display = bare ? 'none' : 'block';
    Object.assign(layer.style, bare ? plain(night, options.grain / 50) : { background: 'none' });
    if (bare || !paint) return;
    const w = layer.clientWidth, h = layer.clientHeight;
    const scale = Math.min(view.devicePixelRatio || 1, 2, Math.sqrt(MOST_PIXELS / (w * h)));
    const width = Math.max(1, Math.round(w * scale)), height = Math.max(1, Math.round(h * scale));
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    const reveal = 1 - (1 - come) ** 2;
    paint({ time: clock - FROM * (1 - reveal), reveal, night, grain: options.grain / 50, hand });
  }

  function follow(now: number, dt: number) {
    let on = 0;
    if (pointer && alive() && now - pointer.at < HELD * 1000) {
      const box = layer.getBoundingClientRect();
      const x = ((pointer.x - box.left) / box.width) * 2 - 1, y = ((pointer.y - box.top) / box.height) * 2 - 1;
      if (Math.abs(x) <= 1 && Math.abs(y) <= 1) {
        on = 1;
        // Coming in, it is felt where it is, and not on its way from where it left.
        const damp = hand[2] === 0 ? 1 : Math.min(1, dt * 4.5);
        hand[0] += (x - hand[0]) * damp;
        hand[1] += (y - hand[1]) * damp;
      }
    }
    hand[2] += (on - hand[2]) * Math.min(1, dt * 2.8);
    if (on === 0 && hand[2] < 0.004) hand[2] = 0;
  }

  function stop() {
    view.cancelAnimationFrame(frame);
    frame = 0;
  }

  function step(now: number) {
    frame = 0;
    if (!ready()) return;
    // While it comes in or gives way it takes every frame; after that it is slow, and half of them are enough.
    if (come === 1 && hand[2] === 0 && now - last < 1000 / FPS - 2) {
      frame = view.requestAnimationFrame(step);
      return;
    }
    const dt = Math.min(Math.max(0, now - last), 100) / 1000;
    last = now;
    const goal = alive() ? options.speed : 0;
    pace += (goal - pace) * (1 - Math.exp(-dt / 0.16));
    if (Math.abs(goal - pace) < 0.004) pace = goal;
    clock += pace * dt;
    come = Math.min(1, come + dt / SETTLE);
    follow(now, dt);
    draw();
    if (restless()) frame = view.requestAnimationFrame(step);
  }

  /** Draws what there is now, and goes on only if something has to move. */
  function wake() {
    if (!ready()) return stop();
    // A cloth that does not move is found already open.
    if (less.matches || (come === 0 && !alive())) { come = 1; pace = 0; hand[2] = 0; }
    draw();
    if (!restless()) return stop();
    if (frame) return;
    last = view.performance.now();
    frame = view.requestAnimationFrame(step);
  }

  function dress() {
    layer.style.borderRadius = `${options.radius}px`;
    layer.style.filter = options.hue ? `hue-rotate(${options.hue}deg)` : 'none';
  }

  // The silk lies under other things, so the pointer is followed on the window.
  const felt = (e: PointerEvent) => { pointer = { x: e.clientX, y: e.clientY, at: view.performance.now() }; };
  const left = () => { pointer = null; };
  const lost = (e: Event) => { e.preventDefault(); paint = null; wake(); };
  const found = () => { paint = gl && brush(gl); wake(); };
  const lit = (e: Event) => { if (e.target === layer) wake(); };

  view.addEventListener('pointermove', felt, { passive: true });
  view.addEventListener('pointerdown', felt, { passive: true });
  view.addEventListener('pointercancel', left);
  doc.documentElement.addEventListener('pointerleave', left);
  canvas.addEventListener('webglcontextlost', lost);
  canvas.addEventListener('webglcontextrestored', found);
  layer.addEventListener('transitionend', lit);
  less.addEventListener('change', wake);
  doc.addEventListener('visibilitychange', wake);
  const sizes = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => { fit(); wake(); });
  const watch = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver((entries) => {
    seen = entries[entries.length - 1]?.isIntersecting ?? seen;
    wake();
  });

  dress();
  host.append(layer);
  fit();
  sizes?.observe(host);
  sizes?.observe(layer);
  if (watch) watch.observe(layer);
  else { seen = true; wake(); }

  return {
    update(next: Partial<Options>) {
      if (gone) return;
      options = merge(options, next);
      dress();
      wake();
    },
    destroy() {
      if (gone) return;
      gone = true;
      stop();
      watch?.disconnect();
      sizes?.disconnect();
      view.removeEventListener('pointermove', felt);
      view.removeEventListener('pointerdown', felt);
      view.removeEventListener('pointercancel', left);
      doc.documentElement.removeEventListener('pointerleave', left);
      canvas.removeEventListener('webglcontextlost', lost);
      canvas.removeEventListener('webglcontextrestored', found);
      layer.removeEventListener('transitionend', lit);
      less.removeEventListener('change', wake);
      doc.removeEventListener('visibilitychange', wake);
      layer.remove();
      gl?.getExtension('WEBGL_lose_context')?.loseContext();
      gl = paint = null;
      for (const { name, own, ours } of lent.reverse()) if (host.style.getPropertyValue(name) === ours) host.style.setProperty(name, own);
      if (!dressed && !host.getAttribute('style')) host.removeAttribute('style');
    },
  };
}
