// The four scenes of apps/desktop/src/typing/scene.rs. Everything is drawn relative to the top of the field.
import { beat, clamp, easeInOut, easeOut, isDark, make, mix, SCHEME } from './motion-core';

const lasts = { water: 3.1, fire: 3.6, glass: 1.9, corn: 3.6 };
type Kind = keyof typeof lasts;
const phrases: Record<Kind, string[]> = {
  water: ['investiga a fondo', 'investigar a fondo', 'investigalo a fondo', 'investigacion a fondo', 'investigacion profunda', 'deep research', '深度研究'],
  fire: ['feliz año', 'feliz 20', 'prospero año', 'happy new year', '新年快乐'],
  glass: ['sin errores', 'sin ningun error', 'ni un error', 'no te equivoques', 'no cometas errores', 'make no mistakes', 'no mistakes', '不要出错'],
  corn: ['palomitas', 'noche de pelis', 'noche de peliculas', 'noche de cine', 'make it pop', 'movie night', 'popcorn', '爆米花'],
};

/** Whole words, last match wins. Years and Chinese can continue without a space. */
export function sceneFor(text: string) {
  if (!text || text.length > 280 || [...text].length > 140) return;
  const words = text.toLowerCase().normalize('NFD').replace(/n\u0303/g, 'ñ').replace(/\p{M}/gu, '');
  let last = -1, kind: Kind | undefined;
  for (const key of Object.keys(phrases) as Kind[]) for (const phrase of phrases[key]) {
    for (let at = words.indexOf(phrase, last + 1); at >= 0; at = words.indexOf(phrase, at + phrase.length)) {
      const after = words.slice(at + phrase.length);
      if (!/[a-z0-9']/.test(words[at - 1] ?? '') && (/[0-9\p{Script=Han}]$/u.test(phrase) || !/^[\p{L}\p{N}']/u.test(after))) {
        last = at;
        kind = key;
      }
    }
  }
  return kind;
}

type Pen = CanvasRenderingContext2D;
type Point = { x: number; y: number; age: number };
const tau = 2 * Math.PI;
function seed(n: number) {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
}
function dot(c: Pen, x: number, y: number, r: number) {
  c.beginPath();
  c.arc(x, y, r, 0, tau);
  c.fill();
}

// A small vector portrait keeps the standalone component independent of the app's GPU renderer.
function leap(c: Pen, w: number, time: number) {
  const u = (time - .35) / 1.1;
  if (u < -.1 || u > 1.1) return;
  c.save();
  c.translate(w * (.24 + .48 * u), 6 - 4 * 121 * u * (1 - u));
  c.rotate((clamp(u) - .5) * 1.5);
  const coat = c.createLinearGradient(-18, -38, 12, 40);
  coat.addColorStop(0, '#ffa2d5');
  coat.addColorStop(.36, '#9b66ff');
  coat.addColorStop(.68, '#fa639c');
  coat.addColorStop(1, '#ffb044');
  c.fillStyle = coat;
  c.fill(new Path2D('M-37 -12 Q-40 -45 -33 -39 L-14 -27 Q0 -30 14 -27 L33 -39 Q40 -45 37 -12 C56 52 -56 52 -37 -12'));
  c.strokeStyle = 'white';
  c.lineWidth = 6;
  c.lineCap = 'round';
  c.shadowBlur = 6;
  c.shadowColor = '#fff9';
  for (const x of [-10, 16]) {
    c.beginPath();
    c.arc(x, 4, 5, Math.PI + .3, tau - .3);
    c.stroke();
  }
  c.restore();
}

// Surface and school follow water_top and water in gpui_platform_apple/src/shaders.metal.
function water(c: Pen, w: number, h: number, r: number, dark: boolean, level: number, phase: number, rough: number, at: number, push: number, time: number) {
  if (time >= 0) {
    leap(c, w, time);
    const out = time - .35, back = time - 1.45;
    at = w * (back < 0 ? .24 : .72);
    push = out < 0 ? 1.5 * easeOut(time / .35) : back < 0 ? 1.5 * Math.exp(-5 * out) * Math.cos(11 * out) : -1.7 * Math.exp(-3.6 * back) * Math.cos(10 * back);
    rough = .25 + (out < 0 ? 0 : Math.exp(-3.2 * out)) + (back < 0 ? 0 : 1.1 * Math.exp(-3.2 * back));
    level = 1 - easeInOut((time - 2.5) / .6);
  }
  c.save();
  c.beginPath();
  c.roundRect(0, -28, w, h + 28, [0, 0, r, r]);
  c.clip();
  const lit = dark ? '#4db8d9' : '#f6feff';
  for (const back of [true, false]) {
    const p = back ? 2 - .8 * phase : phase;
    c.beginPath();
    c.moveTo(0, h);
    for (let i = 0; i <= w; i++) {
      const x = back ? i * .8 + 190 : i, u = (x - at) / 46;
      const calm = 1.6 * Math.sin(.021*x + 1.3*p) + 1.1 * Math.sin(.043*x - 1.9*p + 1.7) + .6 * Math.sin(.087*x + 2.7*p + .4);
      const bend = Math.max(0, r - Math.min(i, w - i));
      const rest = mix(h + 12, -3, level) + .8 * (r - Math.sqrt(r*r - bend*bend));
      c.lineTo(i, rest - (back ? 4.5 : 0) - calm * (.55 + rough * (back ? 1.2 : 1.5)) - push * (back ? 4.5 : 9) * (1 - 1.6*u*u) * Math.exp(-u*u));
    }
    c.lineTo(w, h);
    if (back) {
      c.fillStyle = dark ? '#3282a179' : '#79c9e674';
      c.fill();
      continue;
    }
    const depth = c.createLinearGradient(0, 0, 0, h);
    depth.addColorStop(0, dark ? '#0a455d' : '#bce7f4');
    depth.addColorStop(1, dark ? '#041b29' : '#8fcce3');
    c.fillStyle = depth;
    c.fill();
    c.clip();
    c.strokeStyle = lit;
    c.lineWidth = 2.4;
    c.stroke();
  }
  c.save();
  c.transform(1, 0, -.55, 1, 0, 0);
  for (let i = 0; i < 16; i++) {
    const x = seed(i) * (w + h) + 9 * Math.sin(phase + i), width = 12 + 42 * seed(i + 45);
    const light = c.createLinearGradient(x - width, 0, x + width, 0);
    light.addColorStop(0, lit + '00');
    light.addColorStop(.5, lit + (dark ? '1a' : '4d'));
    light.addColorStop(1, lit + '00');
    c.fillStyle = light;
    c.fillRect(x - width, -12, width * 2, h + 12);
  }
  c.restore();
  c.fillStyle = dark ? '#031723a0' : '#5396b36b';
  for (let i = 0; i < 14; i++) {
    const x = ((.42 + phase * .016) % 1) * (w + 240) - 120 + (seed(i) - .5) * 150 + 5 * Math.sin(phase * .9 + i);
    const y = h * (.2 + .52 * seed(i + 41)) + 2.5 * Math.sin(phase * 1.3 + 2 * i);
    const apart = x - at, big = .75 + .5 * seed(i), wag = 1.2 * Math.sin(phase * 7 + i * 1.7);
    c.save();
    c.translate(x + 30 * Math.abs(push) * Math.sign(apart) * Math.exp(-apart * apart / 2400), y);
    c.scale(big, big);
    c.beginPath();
    c.ellipse(0, 0, 5.2, 1.9, 0, 0, tau);
    c.moveTo(-4, 0);
    c.lineTo(-8, wag - 2.8);
    c.lineTo(-8, wag + 2.8);
    c.fill();
    c.restore();
  }
  c.restore();
  for (const [start, x, count] of [[.3, .24, 70], [1.41, .72, 110]]) {
    if (time < start) continue;
    for (let i = 0; i < count; i++) {
      const t = time - start - .1 * seed(i), up = (150 + 300 * seed(i + 9) ** 1.6) * t - 460 * t*t;
      if (t < 0 || up < 0) continue;
      c.fillStyle = i % 3 ? '#48adce' : lit;
      dot(c, x * w + (seed(i + 77) - .5) * (46 + t * 300), -up, .7 + seed(i + 1));
    }
  }
}

function wash(c: Pen, w: number, h: number, r: number, color: string, opacity: number) {
  c.save();
  c.globalAlpha = opacity;
  const light = c.createLinearGradient(0, 0, 0, h);
  light.addColorStop(0, color);
  light.addColorStop(1, color + '00');
  c.fillStyle = light;
  c.beginPath();
  c.roundRect(0, 0, w, h, r);
  c.fill();
  c.restore();
}

function fire(c: Pen, w: number, h: number, r: number, level: number, time: number) {
  if (time < 0) return wash(c, w, h, r, '#f2b04a', level * .3);
  const lights = ['#f8d27a', '#f0825f', '#ee93b4', '#7fd6c6', '#b3a2f2'];
  const shells = [[0, .475, 108], [.22, .14, 87], [.42, .85, 98], [.72, .3, 124], [.94, .67, 75]];
  shells.forEach(([start, x, up], n) => {
    const t = time - start - .52;
    if (t < -.52 || t >= 2.1) return;
    c.fillStyle = lights[n];
    if (t < 0) {
      const k = easeOut(1 + t / .52);
      for (let i = 0; i < 10; i++) dot(c, mix(.5, x, k) * w, -up * k + i * 1.5, 1.6 - i * .15);
      return;
    }
    wash(c, w, h, r, lights[n], .42 * Math.exp(-3.4 * t));
    c.save();
    for (let i = 0; i < 64; i++) {
      const a = i * 2.4, reach = (20 + seed(i + n) * 32) * (1 - Math.exp(-3 * t));
      c.globalAlpha = clamp(1.6 - t / (.65 + seed(i) * .65));
      for (let j = 0; j < 4; j++) {
        const d = reach * (1 - .036 * j);
        dot(c, x * w + Math.cos(a) * d, -up + Math.sin(a) * d + t*t * 24, 1.2 - j * .3);
      }
    }
    c.restore();
  });
}

function glass(c: Pen, w: number, h: number, r: number, dark: boolean, level: number, hits: Point[], time: number) {
  c.save();
  c.strokeStyle = dark ? '#cdeffa' : '#4e7f92';
  if (time < 0) {
    c.beginPath();
    c.roundRect(0, 0, w, h, r);
    c.clip();
    const cracks = [{ x: .8*w, y: .24*h, age: level }, { x: .56*w, y: .62*h, age: clamp((level - .35) / .65) }, ...hits];
    cracks.forEach(({ x, y, age }, n) => {
      const size = n < 2 ? age : easeOut(age / .22);
      c.beginPath();
      for (let i = 0; i < 12; i++) {
        const a = tau * i / 12 + .3 * seed(i + n), length = (34 + 92 * seed(i + 13*n) ** 2) * size;
        c.moveTo(x, y);
        for (let j = 1; j <= 5; j++) {
          const angle = a + .15 * seed(i * 7 + j);
          const px = x + Math.cos(angle)*length*j/5, py = y + Math.sin(angle)*length*j/5;
          c.lineTo(px, py);
          if (j === 2) {
            c.lineTo(px + Math.cos(a + 1)*length*.18, py + Math.sin(a + 1)*length*.18);
            c.moveTo(px, py);
          }
        }
      }
      c.lineWidth = .85;
      c.globalAlpha = .62 * level;
      c.stroke();
    });
  } else {
    c.fillStyle = dark ? '#cdeffa55' : '#4e7f9244';
    for (let i = 0; i < 60; i++) {
      const x = seed(i)*w, t = Math.max(0, time - x / 1500 - .18 * seed(i + 71));
      c.save();
      c.translate(x + (seed(i + 24) - .5)*160*t, h * seed(i + 94) - 180*t + 440*t*t);
      c.rotate(seed(i + 3) * (2 + t * 9));
      c.globalAlpha = .7 * clamp(1 - t);
      c.beginPath();
      c.moveTo(-14, -8);
      c.lineTo(15, -6);
      c.lineTo(6, 8 + 13 * seed(i + 3));
      c.closePath();
      c.fill();
      c.stroke();
      c.restore();
    }
  }
  c.restore();
}

const grains = (w: number) => Math.max(1, Math.floor((w - 40) / 11));
const grainX = (i: number, w: number) => (w - (grains(w) - 1) * 11) / 2 + i * 11;
function popcorn(c: Pen, w: number, h: number, r: number, level: number, popped: Point[], time: number) {
  if (time >= 0) wash(c, w, h, r, '#ff8833', .5 * easeOut(time / .3) * (1 - easeInOut((time - 1.3) / 1.3)));
  const count = grains(w);
  for (let i = 0; i < count; i++) {
    const x = grainX(i, w), touched = popped.find(p => p.x === i);
    const air = time >= 0 ? time - seed(i) * 1.5 : touched ? touched.age : -1;
    c.save();
    if (air < 0) {
      const size = clamp(2 * level - i / count);
      c.translate(x, -4 - (1 - size) * 18);
      c.rotate(seed(i) * 3);
      c.scale(size, size);
      c.fillStyle = '#d97d12';
      dot(c, 0, 0, 4.5);
      c.fillStyle = '#ffc34e';
      dot(c, 0, -1, 3.7);
      c.fillStyle = '#fff0ad';
      dot(c, 1, -2, 1.3);
    } else {
      const flight = .44 + .49 * seed(i + 7), t = Math.min(air, flight), rest = air - t;
      const hop = 7 * Math.abs(Math.sin(rest * 13)) * Math.exp(-rest * 7);
      c.translate(x + Math.sin(i) * 16 * t, -9 - 675 * t * (flight - t) - hop);
      c.rotate(t * (seed(i) - .5) * 18);
      const size = easeOut(air / .12) * (time < 0 ? clamp((1.15 - air) / .2) : clamp((3.55 - seed(i) * .6 - time) / .28));
      c.scale(size, size);
      c.fillStyle = '#d18b3b';
      dot(c, 0, 0, 8);
      for (let j = 0; j < 5; j++) {
        c.fillStyle = ['#fff3bb', '#ffdf8e', '#fff7da', '#fffbea', '#ffe8a5'][j];
        dot(c, 5 * Math.cos(j * tau/5), 5 * Math.sin(j * tau/5), 4 + seed(i+j)*2);
      }
    }
    c.restore();
  }
}

export function scenes(root: HTMLElement, still: () => boolean) {
  const sky = 180;
  const canvas = make('canvas', `position:absolute;pointer-events:none;left:0;bottom:0;width:100%;height:calc(100% + ${sky}px);${SCHEME}`) as HTMLCanvasElement;
  canvas.setAttribute('aria-hidden', 'true');
  root.prepend(canvas);
  const c = canvas.getContext('2d')!;
  let kind: Kind | undefined, level = 0, leaving = false, time = -1, radius = 0;
  let idle = 0, phase = 0, pointer: number | undefined, push = 0;
  const points: Point[] = [];
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const theme = matchMedia('(prefers-color-scheme: dark)');
  const loop = beat(root, draw);
  function clear() {
    kind = undefined;
    pointer = undefined;
    time = -1;
    level = push = 0;
    leaving = false;
    points.length = 0;
    canvas.width = canvas.height = 0;
  }
  function draw(dt: number) {
    if (!kind) return false;
    const calm = still() || document.hidden;
    if (time >= 0) {
      time += dt;
      if (calm || time >= lasts[kind]) { clear(); return false; }
    }
    level = calm ? (leaving ? 0 : 1) : clamp(level + (leaving ? -dt / .45 : dt / .7));
    if (leaving && !level) { clear(); return false; }
    const w = root.clientWidth, h = root.clientHeight, scale = Math.min(3, window.devicePixelRatio || 1);
    const width = Math.round(w * scale), height = Math.round((h + sky) * scale);
    if (canvas.width !== width || canvas.height !== height) { canvas.width = width; canvas.height = height; }
    c.setTransform(scale, 0, 0, scale, 0, sky * scale);
    c.clearRect(0, -sky, w, h + sky);
    const set = leaving ? easeInOut(level) : easeOut(level);
    const dark = isDark(canvas);
    if (calm) points.length = 0;
    for (const point of points) point.age += dt;
    let moving = false;
    switch (kind) {
      case 'water': {
        idle += dt;
        const lively = calm ? 0 : time >= 0 ? 1 : 1 - easeInOut((idle - 1.1) / 1.6);
        phase += dt * lively;
        push = mix(push, pointer === undefined ? 0 : lively, Math.min(dt * 7, 1));
        water(c, w, h, radius, dark, set, phase, lively * .35, pointer ?? w/2, -.55 * push * lively, time);
        moving = lively > 0;
        break;
      }
      case 'fire': fire(c, w, h, radius, set, time); break;
      case 'glass':
        glass(c, w, h, radius, dark, set, points, time);
        moving = points.some(p => p.age < .22);
        break;
      case 'corn':
        popcorn(c, w, h, radius, set, points, time);
        moving = points.some(p => p.age < 1.15);
        break;
    }
    return !calm && (moving || leaving || level < 1 || time >= 0);
  }

  function touch(e: PointerEvent) {
    if (e.type === 'pointerleave') pointer = undefined;
    if (!kind || leaving || time >= 0 || still()) return;
    const box = root.getBoundingClientRect(), x = e.clientX - box.left, y = e.clientY - box.top;
    if (kind === 'water') {
      pointer = e.type === 'pointerleave' ? undefined : x;
      idle = 0;
    } else if (kind === 'glass' && e.type === 'pointerdown' && points.length < 5) {
      points.push({ x, y, age: 0 });
    } else if (kind === 'corn' && y <= 14 && e.type !== 'pointerleave') {
      const w = root.clientWidth, i = Math.round((x - grainX(0, w)) / 11);
      if (i < 0 || i >= grains(w) || points.some(p => p.x === i) || points.filter(p => p.age < 1.15).length >= 8) return;
      points.push({ x: i, y, age: 0 });
    } else return;
    loop.wake();
  }
  const events = ['pointermove', 'pointerdown', 'pointerleave'] as const;
  for (const event of events) root.addEventListener(event, touch);
  // An embedded preview can be visible while its document is marked hidden. Paint the resting
  // state on changes there, without starting an animation loop in a background tab.
  function refresh() {
    if (!kind) return;
    if (document.hidden || still()) draw(0); else loop.wake();
  }
  const colors = new MutationObserver(refresh);
  for (let el: HTMLElement | null = root.parentElement; el; el = el.parentElement)
    colors.observe(el, { attributes: true, attributeFilter: ['data-theme', 'class'] });
  for (const query of [motion, theme]) query.addEventListener('change', refresh);
  return {
    resize(r: number) { radius = r; refresh(); },
    observe(text: string, pasted = false) {
      const next = sceneFor(text);
      if (next && pasted && (next !== kind || leaving || time >= 0)) {
        if (kind && time < 0) { leaving = true; refresh(); }
        return;
      }
      if (next && (kind !== next || time >= 0)) { clear(); kind = next; }
      if (!kind || time >= 0) return;
      leaving = !next;
      idle = 0;
      refresh();
    },
    send() {
      if (time >= 0) return;
      if (!kind || leaving || still()) return clear();
      time = 0;
      level = 1;
      refresh();
    },
    clear,
    destroy() {
      loop.drop();
      colors.disconnect();
      for (const query of [motion, theme]) query.removeEventListener('change', refresh);
      for (const event of events) root.removeEventListener(event, touch);
    },
  };
}
