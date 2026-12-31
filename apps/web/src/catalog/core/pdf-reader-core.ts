// The web twin of what Bruh does with the PDF that is open (outputs/{reading,paper}.rs): a light goes down and up each page that is read
// and on to the next one, the words that are looked for show as it finds them, and what is cited lights up at the end.
// The pages come as text or as pictures: turning a PDF into them is up to whoever has it.
import { band, beat, clamp, make, mix, move, numbers, rise, smooth, within, type Clock, type Rgb } from './motion-core';

export type Page = {
  title?: string;
  /** Its paragraphs, with an empty line between them. */
  text?: string;
  /** The address of a picture of the page, in the place of its text. What is found and cited needs the text. */
  image?: string;
};
export type Options = {
  name: string;
  pages: Page[];
  /** Words to look for. Only the pages that have them are read; empty reads them all. */
  find: string;
  /** The passage it quotes when it has finished, as it is in the text. */
  cite: string;
  /** Stay on the last page until this is off. */
  reading: boolean;
  /** 0.25 to 3; 1 is the pace of the app. */
  speed: number;
  color: string;
  /** 160 to 720px. */
  height: number;
  /** 0 to 28px. */
  radius: number;
  motion: boolean;
};
export const defaults: Options = {
  name: 'battery-storage.pdf',
  pages: [
    { title: 'Small batteries on a shared grid', text: 'This example follows forty homes that share one battery for a year. Each home keeps its own panels, and what is left at noon goes to the battery instead of the street.\n\nThe question is a plain one: how much of the evening peak can a battery of that size cover, and what does it take to keep it healthy.\n\nHomes were not asked to change what they do. The only thing that moved was the hour at which the battery filled and emptied.' },
    { title: 'What was measured', text: 'A meter in each home wrote down a figure every five minutes. The battery wrote its charge, its heat and the power that went in and out.\n\nDays with a missing hour were left out. That took away eleven days, most of them in the first month.\n\nThe evening peak is the four hours with the most demand, from six to ten.' },
    { title: 'Results', text: 'On an average day the battery covered 61% of the evening peak. In summer it went up to 74%, and in the darkest month it stayed at 38%.\n\nIt lost 2.1% of its capacity over the year, less than what its maker expects, since it was seldom full for long.\n\nTwo homes with electric cars used a third of the evening peak on their own.' },
  ],
  find: 'evening peak', cite: 'the battery covered 61% of the evening peak', reading: false, speed: 1, color: '#7c5cf0', height: 380, radius: 14, motion: true,
};
/** Down the page, up again, and what it takes to come to it and to leave it. */
const DOWN = 1.9, UP = 1.6, PAGE = DOWN + UP, EDGE = 0.35;
/** For how long what was just cited shines, and what the page takes to get there. */
const GLOW = 1.4, GLIDE = 0.6, AIR = 12;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    name: next.name ?? kept.name, pages: next.pages ?? kept.pages, find: next.find ?? kept.find, cite: next.cite ?? kept.cite, reading: next.reading ?? kept.reading,
    speed: within(next.speed, 0.25, 3, kept.speed), color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color,
    height: within(next.height, 160, 720, kept.height), radius: within(next.radius, 0, 28, kept.radius), motion: next.motion ?? kept.motion,
  };
}
const places = (text: string, what: string) => {
  const out: [number, number][] = [], all = text.toLowerCase(), low = what.trim().toLowerCase();
  for (let at = low ? all.indexOf(low) : -1; at >= 0; at = all.indexOf(low, at + low.length)) out.push([at, at + low.length]);
  return out;
};

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const name = make('span', 'min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:500'), where = make('span', 'flex:none;opacity:.68;font-variant-numeric:tabular-nums');
  const head = make('div', 'display:flex;justify-content:space-between;gap:12px;flex:none;padding:9px 14px;font:13px/18px system-ui, sans-serif;letter-spacing:normal', name, where);
  const roll = make('div', `display:block;position:relative;flex:1;min-height:0;overflow-y:auto;overscroll-behavior:contain;scrollbar-width:thin;padding:0 ${AIR}px`);
  roll.tabIndex = 0;
  roll.setAttribute('role', 'document');
  const root = make('div', '', head, roll);
  host.append(root);

  type Sheet = { el: HTMLElement; canvas: HTMLCanvasElement; found: HTMLElement[]; cited: HTMLElement[] };
  let sheets: Sheet[] = [], walk: number[] = [], clock: Clock = { now: 0, still: false, until: 0 }, light: Rgb = [124, 92, 240];
  let at = -1, rest = -1, cited = -1, hands = false, way = move(0), goes = false;

  /** A paragraph with what is found and what is cited in it apart, to be lit later. */
  function dress(text: string, sheet: Sheet) {
    const finds = places(text, options.find), cites = places(text, options.cite).slice(0, 1), p = make('p', 'display:block;margin:0 0 1.05em');
    const cuts = [...new Set([0, text.length, ...finds.flat(), ...cites.flat()])].sort((a, b) => a - b);
    cuts.slice(1).forEach((to, n) => {
      const from = cuts[n], has = (all: [number, number][]) => all.some(([a, z]) => from >= a && to <= z);
      if (!has(finds) && !has(cites)) { p.append(text.slice(from, to)); return; }
      const mark = make('span', 'border-radius:2px;box-decoration-break:clone;-webkit-box-decoration-break:clone', text.slice(from, to));
      if (has(finds)) sheet.found.push(mark);
      if (has(cites)) sheet.cited.push(mark);
      p.append(mark);
    });
    return p;
  }
  function build() {
    sheets = options.pages.map((page, n) => {
      const canvas = document.createElement('canvas');
      canvas.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;pointer-events:none';
      canvas.setAttribute('aria-hidden', 'true');
      // Paper is always white, also at night.
      const el = make('section', `display:block;position:relative;overflow:hidden;margin-bottom:${AIR}px;min-height:300px;border-radius:4px;background:#fff;color:#26262a;box-shadow:0 0 0 1px #0000001a, 0 4px 14px -8px #0005;font:13px/1.62 Georgia, 'Times New Roman', serif;letter-spacing:normal;text-align:start`);
      const sheet: Sheet = { el, canvas, found: [], cited: [] };
      el.setAttribute('aria-label', `Page ${n + 1}`);
      if (page.image) {
        const face = document.createElement('img');
        face.src = page.image;
        face.alt = page.title ?? '';
        face.style.cssText = 'display:block;width:100%';
        el.append(face);
      } else {
        const inside = make('div', 'display:block;padding:clamp(20px, 7%, 44px)');
        if (page.title) inside.append(make('h3', 'display:block;margin:0 0 .8em;font-size:19px;line-height:1.25;font-weight:600;letter-spacing:-.01em', page.title));
        for (const p of (page.text ?? '').split(/\n{2,}/)) inside.append(dress(p, sheet));
        el.append(inside);
      }
      el.append(canvas);
      return sheet;
    });
    roll.replaceChildren(...sheets.map((s) => s.el));
  }
  const top = (n: number, down = 0) => {
    const s = sheets[n].el, room = roll.scrollHeight - roll.clientHeight;
    return clamp(s.offsetTop + down * s.offsetHeight - (down ? roll.clientHeight * 0.4 : 0), 0, Math.max(0, room));
  };
  /** The page goes there, unless somebody moved it with their hands. */
  function glide(to: number) {
    if (hands) return;
    way = move(roll.scrollTop).to(to, GLIDE, rise, clock);
    goes = true;
  }
  function start() {
    clock = { now: 0, still: !options.motion || less.matches, until: 0 };
    [at, rest, cited, hands, goes] = [-1, -1, -1, false, false];
    build();
    const has = sheets.flatMap((s, n) => (s.found.length ? [n] : []));
    walk = has.length ? has : sheets.map((_, n) => n);
    look();
  }
  /** How far down its page something is, from 0 to 1. */
  const down = (m: HTMLElement, s: Sheet) => { const a = m.getBoundingClientRect(), b = s.el.getBoundingClientRect(); return (a.top + a.height / 2 - b.top) / b.height; };

  function cite() {
    cited = clock.now;
    const n = sheets.findIndex((s) => s.cited.length);
    if (n >= 0) glide(top(n, down(sheets[n].cited[0], sheets[n])));
  }
  function tick(dt: number) {
    clock.now += dt * options.speed;
    if (!sheets.length) return false;
    const now = clock.now, step = Math.floor(now / PAGE), last = walk.length - 1, n = Math.min(step, last);
    if (rest < 0 && !options.reading && (clock.still || step > last)) { rest = now; if (options.cite) cite(); }
    if (rest < 0 && n !== at) { at = n; glide(top(walk[n])); }
    if (goes) { roll.scrollTop = way.at(clock); if (way.over(clock)) goes = false; }

    // On the last page it stays, down and up.
    const t = now - (step > last ? step : n) * PAGE, going = t < DOWN, part = going ? t / DOWN : (t - DOWN) / UP;
    const place = going ? smooth(part) : 1 - smooth(part), speed = 4 * part * (1 - part) * (going ? 1 : -1);
    const strong = smooth(t / EDGE) * smooth((PAGE - t) / EDGE);
    sheets.forEach((s, i) => {
      const here = rest < 0 && walk[n] === i, order = walk.indexOf(i), before = rest >= 0 || (order >= 0 && order < n) || step > last;
      // Each one shows as the light goes over it for the first time, and stays.
      for (const m of s.found) {
        const lit = before || clock.still ? 1 : here ? (going ? clamp((place - down(m, s)) * 9 + 0.5) : 1) : 0;
        m.style.background = `rgb(255 214 26 / ${0.36 * lit})`;
      }
      if (cited >= 0) {
        const glow = clock.still ? 0 : 1 - clamp((now - cited - 0.25) / GLOW), come = clock.still ? 1 : clamp((now - cited - 0.25) / 0.2);
        const c = light.join(' ');
        for (const m of s.cited) { m.style.background = `rgb(${c} / ${(0.16 + 0.32 * glow) * come})`; m.style.boxShadow = `0 1px 0 rgb(${c} / ${0.7 * come})`; }
      }
      draw(s, here ? { place, speed, strong } : null);
    });
    const seen = sheets.reduce((best, s, i) => (s.el.offsetTop - roll.scrollTop < roll.clientHeight / 2 ? i : best), 0);
    where.textContent = `${seen + 1} of ${sheets.length}`;
    return rest < 0 ? !clock.still : goes || (!clock.still && cited >= 0 && now - cited < GLOW + 0.3);
  }
  function draw(s: Sheet, l: { place: number; speed: number; strong: number } | null) {
    if (!l && !s.canvas.width) return;
    const pen = s.canvas.getContext('2d'), w = s.el.clientWidth, h = s.el.clientHeight, dpr = Math.min(2, window.devicePixelRatio || 1);
    // Away from its page the light keeps no memory.
    if (!l || !pen) { s.canvas.width = 0; return; }
    const [wide, high] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (s.canvas.width !== wide || s.canvas.height !== high) { s.canvas.width = wide; s.canvas.height = high; }
    pen.setTransform(dpr, 0, 0, dpr, 0, 0);
    pen.clearRect(0, 0, w, h);
    if (clock.still) { pen.fillStyle = `rgb(${light.join(' ')} / .07)`; pen.fillRect(0, 0, w, h); return; }
    band(pen, [w, h], { down: l.place * h, speed: l.speed, strong: l.strong, time: clock.now, long: clamp(h * 0.26, 70, 240), tall: clamp(h * 0.022, 6, 16), color: light });
  }
  const loop = beat(root, tick);
  function look() {
    root.style.cssText = `all:unset;box-sizing:border-box;display:flex;flex-direction:column;width:min(480px, 100% - 24px);height:${options.height}px;overflow:hidden;border-radius:${options.radius}px;`
      + 'color:light-dark(#1b1b1b, #ececec);background:light-dark(#ececea, #1c1d1e);box-shadow:0 0 0 1px light-dark(#0000001a, #ffffff1c), 0 12px 40px -20px #0006';
    name.textContent = options.name;
    light = numbers(options.color, root);
    // Over white, a light too pale would not be seen.
    const most = Math.max(...light);
    if (Math.min(...light) > 150) light = light.map((v) => Math.round(mix(0, v, 200 / most) * 0.8)) as Rgb;
    loop.wake();
  }
  const taken = () => { hands = true; goes = false; };
  roll.addEventListener('wheel', taken, { passive: true });
  roll.addEventListener('touchmove', taken, { passive: true });
  roll.addEventListener('keydown', taken);
  roll.addEventListener('scroll', () => loop.wake(), { passive: true });
  roll.onfocus = () => { roll.style.outline = roll.matches(':focus-visible') ? '2px solid currentColor' : 'none'; roll.style.outlineOffset = '-2px'; };
  roll.onblur = () => { roll.style.outline = 'none'; };
  const sizes = new ResizeObserver(() => loop.wake());
  sizes.observe(root);
  less.addEventListener('change', start);
  start();
  return {
    update(next: Partial<Options>) {
      const was = options;
      options = merge(options, next);
      if (was.motion !== options.motion || was.find !== options.find || was.cite !== options.cite || (options.reading && !was.reading) || JSON.stringify(was.pages) !== JSON.stringify(options.pages)) start(); else look();
    },
    destroy() { loop.drop(); sizes.disconnect(); less.removeEventListener('change', start); root.remove(); },
  };
}
