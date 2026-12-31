// The web twin of `LiveCode` in crates/ui: a file goes by under the light that reads it, stops where it changes, and the change
// is written there letter by letter. The springs, times and rules are the ones of live_code/{diff,reel,paint}.rs.
// `reel` is the window without its card, for whoever shows it among other things.
import { band, beat, clamp, easeInOut, easeOut, isDark, make, mix, move, pull, rgb, rise, smooth, within, type Clock, type Move, type Rgb, type Spring } from './motion-core';

export type Options = {
  filename: string;
  /** The file as it was before the change. */
  source: string;
  /** What is replaced, as it is in `source`. Empty writes a new file. */
  before: string;
  after: string;
  /** 0 to 4000ms reading before it goes to the change. */
  reading: number;
  /** 0.25 to 2; 1 is the pace of the app. */
  speed: number;
  /** 5 to 14 lines in sight. */
  lines: number;
  /** The light that reads and writes. */
  color: string;
  /** 0 to 32px. */
  radius: number;
  motion: boolean;
};

export const defaults: Options = {
  filename: 'queue.ts',
  source: `import { run, type Job } from './jobs';

const limit = 4;

export async function drain(jobs: Job[]) {
  const failed: Job[] = [];
  for (const job of jobs) {
    try {
      await run(job);
    } catch {
      failed.push(job);
    }
  }
  return failed;
}

export function sort(jobs: Job[]) {
  return jobs.sort((a, b) => a.at - b.at);
}
`,
  before: `  for (const job of jobs) {
    try {
      await run(job);
    } catch {
      failed.push(job);
    }
  }`,
  after: `  while (jobs.length > 0) {
    const batch = jobs.splice(0, limit);
    const ended = await Promise.allSettled(batch.map(run));
    failed.push(...batch.filter((_, i) => ended[i].status === 'rejected'));
  }`,
  reading: 1600, speed: 1, lines: 12, color: '#9a7bf0', radius: 12, motion: true,
};

// MARK: Which lines a change takes away, leaves and brings, told again with each letter that is written

type Kind = 'same' | /** Not known yet whether it goes. */ 'marked' | 'goes' | 'comes' | /** Told already: it closes. */ 'gone';
type Told = { key: string; kind: Kind; text: string; /** What is different from the line it changes. */ span?: [number, number] };

/** The lines both have, in order. */
function common(a: string[], b: string[], over: boolean) {
  let head = 0, tail = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  // While it is written, its end says nothing yet: a brace is of the first block that has one.
  if (over) while (tail < Math.min(a.length, b.length) - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  const n = a.length - head - tail, m = b.length - head - tail, out: [number, number][] = [];
  for (let i = 0; i < head; i++) out.push([i, i]);
  if (n > 0 && m > 0 && n * m <= 160_000) {
    const wide = m + 1, w = new Uint16Array((n + 1) * wide);
    for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--)
      w[i * wide + j] = a[head + i] === b[head + j] ? w[(i + 1) * wide + j + 1] + 1 : Math.max(w[(i + 1) * wide + j], w[i * wide + j + 1]);
    for (let i = 0, j = 0; i < n && j < m;) {
      if (a[head + i] === b[head + j]) out.push([head + i++, head + j++]);
      else if (w[(i + 1) * wide + j] >= w[i * wide + j + 1]) i++; else j++;
    }
  }
  for (let k = 0; k < tail; k++) out.push([head + n + k, head + m + k]);
  return out;
}
const parts = (text: string) => text.match(/[\p{L}\p{N}_]+|[^\s]/gu) ?? [];
/** Whether the new line is the old one, changed: they share half of what it was made of. */
function kin(old: string, next: string) {
  const a = parts(old), b = new Set(parts(next));
  return a.length > 0 && a.filter((p) => b.has(p)).length * 2 >= a.length;
}
function differs(text: string, other: string): [number, number] | undefined {
  let head = 0, tail = 0;
  while (head < text.length && head < other.length && text[head] === other[head]) head++;
  while (tail < Math.min(text.length, other.length) - head && text[text.length - 1 - tail] === other[other.length - 1 - tail]) tail++;
  const long = text.length - head - tail;
  // When almost all of it changed, to point at all of it says nothing.
  return long > 0 && long <= text.trim().length * 0.7 ? [head, head + long] : undefined;
}
/** The lines of a place that changes, with what is written so far, and where the pen is. */
export function sequence(old: string[], shown: string, over: boolean) {
  const whole = over && !shown ? [] : shown.split('\n'), partial = over ? undefined : whole.pop();
  const rows: Told[] = [];
  let pen: [string, number] | null = null, i = 0, j = 0;
  for (const [a, b] of [...common(old, whole, over), [old.length, whole.length]]) {
    const last = a === old.length, come: Told[] = [];
    for (let n = j; n < b; n++) come.push({ key: `n${n}`, kind: 'comes', text: whole[n] });
    const ready = come.length;
    if (partial !== undefined && last) {
      // It goes over what was already there: only the pen moves.
      if (i < a && old[i].startsWith(partial)) pen = [`o${i}`, partial.length];
      else if (partial.trim() || !old.length) { come.push({ key: `n${b}`, kind: 'comes', text: partial }); pen = [`n${b}`, partial.length]; }
    }
    const paired = new Set<number>(), goes: Told[] = [];
    let waits: Told[] = [];
    for (let g = i; g < a; g++) {
      const c = come.findIndex((r, n) => n < ready && !paired.has(n) && kin(old[g], r.text));
      const row: Told = { key: `o${g}`, kind: 'goes', text: old[g] };
      if (c >= 0) {
        paired.add(c);
        row.span = differs(old[g], come[c].text);
        if (over) come[c].span = differs(come[c].text, old[g]);
        // The ones above it were left behind: they go before it, in the order of the file.
        for (const w of waits) goes.push({ ...w, kind: 'goes' });
        waits = [];
      }
      if (over || !last || c >= 0) goes.push(row); else waits.push({ ...row, kind: 'marked' });
    }
    rows.push(...goes, ...come, ...waits);
    if (!last) { rows.push({ key: `o${a}`, kind: 'same', text: old[a] }); i = a + 1; j = b + 1; }
  }
  return { rows, pen };
}

// MARK: Colours

/** The hues of the app, deep enough to be read on each paper: over light and over dark. */
const TONES: Record<string, [Rgb, Rgb]> = {
  ink: [[27, 27, 27], [236, 236, 236]], comment: [[86, 86, 86], [173, 173, 173]], faint: [[107, 107, 107], [143, 143, 143]],
  string: [[23, 116, 48], [92, 214, 125]], keyword: [[199, 24, 76], [255, 112, 142]], number: [[156, 86, 0], [255, 176, 64]],
  type: [[17, 110, 135], [92, 205, 226]], call: [[88, 86, 214], [167, 165, 255]], good: [[31, 122, 60], [122, 197, 140]], bad: [[181, 58, 41], [239, 138, 128]],
};
const SHEET: [Rgb, Rgb] = [[255, 255, 255], [30, 30, 30]];
const WORDS = new Set(('as async await break case catch class const continue crate def default do elif else enum export extends false final finally fn for from func function '
  + 'if impl import in interface let loop match mod mut new nil None null of pass pub return self static struct super switch this throw trait true True False try type undefined '
  + 'unsafe use var where while with yield').split(' '));
type Token = [from: number, to: number, tone: string];
function ink(text: string, hash: boolean): Token[] {
  const out: Token[] = [];
  const all = hash ? /(#.*$)|("(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'?)|(\b\d[\w.]*)|([A-Za-z_$][\w$]*)/g
    : /(\/\/.*$|\/\*.*?(?:\*\/|$))|("(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`?)|(\b\d[\w.]*)|([A-Za-z_$][\w$]*)/g;
  for (const m of text.matchAll(all)) {
    const end = m.index + m[0].length;
    const tone = m[1] ? 'comment' : m[2] ? 'string' : m[3] ? 'number' : WORDS.has(m[0]) ? 'keyword' : /^\s*\(/.test(text.slice(end)) ? 'call' : /^[A-Z]/.test(m[0]) ? 'type' : '';
    if (tone) out.push([m.index, end, tone]);
  }
  return out;
}

// MARK: The reel

export const LINE = 18;
/** How far down the light that reads is. */
const ANCHOR = 0.42;
/** Lines a second at the beginning of reading and once it has its pace. */
const READ = [9, 20];
/** What a change takes to be written, by how long it is: the least, the most, and letters a second between them. */
const WHOLE = [0.32, 0.85, 420];
/** The most that is waited for the place to be in sight, and how far over what is not written yet the pen shines. */
const HOLD = 0.2, TRAIL = 64;

type Row = { kind: Kind; key: string; text: string; tones?: Token[]; span?: [number, number]; top: number; number: number; high: Move; mark: Move; tint: Move; side: Move; /** How far from its place it is still seen. */ off: Move; bad: boolean };
const line = (text: string, kind: Kind = 'same', key = ''): Row => ({ kind, key, text, top: 0, number: 0, high: move(1), mark: move(0), tint: move(0), side: move(0), off: move(0), bad: false });
const lined = (text: string) => { const clean = text.replace(/\r/g, '').replace(/\t/g, '    ').replace(/\n$/, ''); return clean ? clean.split('\n').map((l) => line(l)) : []; };
const plain = (text: string) => text.replace(/\r/g, '').replace(/\t/g, '    ');

/** A line that changed, to leave for somewhere else as a bar: its row, and what it is there from 0 to 1. */
export type Bar = { bad: boolean; top: number; x: number; wide: number; late: number };

function film(path: string, source: string, clock: Clock) {
  return {
    path, rows: lined(source), hash: /\.(py|rb|sh|toml|ya?ml)$/i.test(path), numbered: source !== '',
    how: 'read' as 'read' | 'edit' | 'write',
    y: { x: 0, speed: 0 } as Spring, x: { x: 0, speed: 0 } as Spring, line: 0, pace: 0, stop: Infinity, born: clock.now, found: 0,
    light: move(0), dim: move(0), dip: move(1), come: move(0).to(1, 0.42, rise, clock), gone: move(0), tail: move(0),
    zone: null as { from: number; to: number; before: string; after: string } | null,
    pen: null as [number, number] | null, beside: 0,
  };
}
type Film = ReturnType<typeof film>;

/** The window where code is read and written, on a canvas and a clock of whoever shows it: call `step` and then `draw`. */
export function reel(canvas: HTMLCanvasElement, clock: Clock) {
  const pen = canvas.getContext('2d');
  let high = 11 * LINE, light: Rgb = [154, 123, 240];
  let now: Film | null = null, leaving: Film[] = [];
  let job: { old: string; next: string; shown: number; pace: number; closed: number } | null = null;
  let counted: [number, number] = [0, 0];

  function layout(f: Film) {
    let y = 0, old = 0, next = 0;
    for (const r of f.rows) {
      r.top = y;
      y += r.high.at(clock) * LINE;
      if (r.kind === 'gone') continue;
      if (r.kind !== 'comes') old++;
      if (r.kind !== 'goes') next++;
      r.number = r.kind === 'goes' ? old : next;
    }
  }
  /** What closed is no longer a line. */
  function sweep(f: Film, all: boolean) {
    const over = (r: Row) => r.kind === 'gone' && (all || r.high.over(clock));
    if (!f.rows.some(over)) return;
    layout(f);
    for (const r of f.rows) if (over(r) && r.top < f.y.x) f.y.x -= r.high.at(clock) * LINE;
    const kept = f.rows.filter((r) => !over(r));
    if (f.zone) { const gone = f.rows.slice(0, f.zone.from).filter(over).length; f.zone.from -= gone; f.zone.to -= gone; }
    f.rows = kept;
  }
  const zone = (f: Film) => (f.zone ? f.rows.slice(f.zone.from, f.zone.to) : []);
  /** What goes under the light: the place in the middle, and the line being written when it does not fit whole. */
  function goal(f: Film) {
    const all = zone(f);
    if (!all.length) return f.y.x;
    const first = all[0], last = all[all.length - 1], tall = last.top + LINE - first.top;
    // Once it is written it stays where the pen was, and does not go back up.
    const at = f.pen ? f.rows[f.pen[0]] : job && job.closed >= 0 ? all.filter((r) => r.kind === 'comes').pop() : null;
    if (f.how === 'write') return Math.max((at || last).top + LINE * 1.5 - high * (0.86 - ANCHOR), high * ANCHOR - LINE * 0.5);
    const middle = first.top + Math.min(tall, high - LINE * 2) / 2 - high * (0.5 - ANCHOR);
    return at && tall > high - LINE * 2 ? Math.max(middle, at.top + LINE) : middle;
  }

  /** Goes to the text that changes. Whether it is there. */
  function locate(f: Film, old: string, next: string) {
    sweep(f, true);
    const text = f.rows.map((r) => r.text).join('\n');
    let at = old.trim() ? text.indexOf(old) : -1, long = old.length;
    if (at < 0 && old.trim() && next.trim() && (at = text.indexOf(next)) >= 0) {
      // The change is in the file already: it goes back to what it was, to be seen.
      f.rows = (text.slice(0, at) + old + text.slice(at + next.length)).split('\n').map((l) => line(l));
    } else if (at < 0) {
      // It is nowhere in the file: only what it changes is seen.
      f.rows = old ? old.split('\n').map((l) => line(l)) : [];
      [f.numbered, at, long] = [false, 0, old.length];
    }
    const all = f.rows.map((r) => r.text), upTo = (n: number) => all.slice(0, n).join('\n').length + (n ? 1 : 0);
    let from = 0, to = all.length;
    while (from + 1 < all.length && upTo(from + 1) <= at) from++;
    for (let n = from; n < all.length; n++) if (upTo(n) + all[n].length >= at + long) { to = n + 1; break; }
    const joined = all.join('\n');
    f.zone = { from, to, before: joined.slice(upTo(from), at), after: joined.slice(at + long, to ? upTo(to - 1) + all[to - 1].length : 0) };
    f.how = 'edit';
    f.found = clock.now;
    f.light.to(0, 0.5, easeInOut, clock);
    f.dim.to(1, 0.3, easeOut, clock);
    layout(f);
    const place = goal(f), far = high * 1.2;
    // From very far it does not go by all of it: it comes from near, out of the dark.
    if (Math.abs(f.y.x - place) > far) { f.y.x = place + Math.sign(f.y.x - place) * far; f.dip = move(0.2).to(1, 0.4, easeOut, clock); }
    f.y.speed = 0;
    zone(f).forEach((r, n) => { r.mark.to(1, 0.2, easeOut, clock); r.key = `o${n}`; });
  }

  /** What is written so far, in its place. Each line is still the same one, and goes to its place from where it is seen. */
  function write(f: Film, old: string, shown: string, over: boolean) {
    if (!f.zone) return;
    const { from, to, before, after } = f.zone;
    const lines = from === to ? [] : (before + old + after).split('\n');
    const told = sequence(lines, before + shown + (over ? after : ''), over);
    layout(f);
    const was = new Map(f.rows.slice(from, to).map((r) => [r.key, r] as const)), seen = new Map<Row, number>();
    const rows = told.rows.map((s) => {
      const kept = was.get(s.key), r = kept ?? { ...line('', s.kind, s.key), high: f.how === 'write' ? move(1) : move(0).to(1, 0.26, rise, clock) };
      if (kept) seen.set(r, r.top + r.off.at(clock));
      r.kind = s.kind;
      if (r.text !== s.text) { r.text = s.text; r.tones = undefined; }
      r.span = s.span;
      const on = r.kind === 'goes' || r.kind === 'comes';
      if (on) r.bad = r.kind === 'goes';
      r.tint.to(+on, 0.22, easeOut, clock);
      r.side.to(+on, 0.22, easeOut, clock);
      r.mark.to(+(s.kind === 'marked' || (s.kind === 'same' && !over)), 0.35, easeOut, clock);
      return r;
    });
    f.rows.splice(from, to - from, ...rows);
    f.zone.to = from + rows.length;
    layout(f);
    for (const [r, y] of seen) if (Math.abs(y - r.top) > LINE * 0.6) r.off = move(y - r.top).to(0, 0.3, rise, clock);
    f.pen = told.pen && [from + rows.findIndex((r) => r.key === told.pen![0]), told.pen[1]];
    const count = (k: Kind) => rows.filter((r) => r.kind === k).length;
    counted = [count('comes'), count('goes')];
  }

  /** The change was told: what went closes, and what came is left with a sign at its side. */
  function settle() {
    const f = now;
    if (!f?.zone) return;
    for (const r of zone(f)) {
      r.tint.to(0, 0.4, easeOut, clock);
      r.mark.to(0, 0.2, easeOut, clock);
      if (r.kind === 'goes') { r.high.to(0, 0.3, rise, clock); r.kind = 'gone'; }
      else { if (r.kind === 'comes') r.side.to(0.45, 0.4, easeOut, clock); r.kind = 'same'; }
      r.key = '';
      r.span = undefined;
    }
    [f.zone, f.pen, f.how, f.line, f.pace, f.stop] = [null, null, 'read', f.y.x / LINE - 0.5, 0, Infinity];
    f.dim.to(0, 0.3, easeOut, clock);
  }

  function show(next: Film | null) {
    if (now) { now.gone.to(1, 0.12, easeOut, clock); leaving.push(now); }
    now = next;
    if (leaving.length && now) now.come = move(0).to(1, 0.46, (t) => rise((t - 0.15) / 0.85), clock);
  }

  /** Down the file once, slower as it comes to where it stops: the place that changes, if it is known, or the end. */
  function read(f: Film, dt: number) {
    const end = Math.min(f.stop, Math.max(0, f.rows.length - 1)), top = mix(READ[0], READ[1], smooth((clock.now - f.born - 0.4) / 3));
    f.pace += (Math.min(top, Math.max(0, end - f.line) * 5) - f.pace) * (1 - Math.exp(-dt / 0.16));
    f.line = clamp(f.line + f.pace * dt, Math.min(f.line, end), end);
    return (f.line + 0.5) * LINE;
  }

  const writing = () => !!job && job.closed < 0;

  function forward(dt: number) {
    if (!job || !now || job.closed >= 0) return;
    const f = now, near = f.how === 'write' || clock.still || Math.abs(f.y.x - goal(f)) < LINE * 2 || clock.now - f.found > HOLD;
    if (!near) return;
    if (job.pace === 0) {
      // What it begins with that was already there is not written again.
      let same = 0;
      while (same < job.old.length && job.old[same] === job.next[same]) same++;
      const rest = job.next.length - same;
      job.shown = same;
      job.pace = Math.max(1, rest / clamp(rest / WHOLE[2], WHOLE[0], f.how === 'write' ? 1.6 : WHOLE[1]));
    }
    job.shown = clock.still ? job.next.length : Math.min(job.next.length, job.shown + job.pace * dt);
    let to = Math.floor(job.shown);
    // Never half of a letter that takes two.
    if (/[\udc00-\udfff]/.test(job.next[to] ?? '')) to--;
    const over = to === job.next.length;
    write(f, job.old, job.next.slice(0, to), over);
    if (over) job.closed = clock.now;
  }

  function step(dt: number) {
    leaving = leaving.filter((f) => !f.gone.over(clock));
    const f = now;
    if (!f) return;
    sweep(f, false);
    layout(f);
    if (f.how !== 'read') pull(f.y, goal(f), f.how === 'write' ? 0.3 : 0.5, dt, clock.still);
    else if (clock.still) { if (!f.y.x) f.y.x = high * ANCHOR; }
    else if (f.light.goal() && f.rows.length) f.y.x = read(f, dt);
    pull(f.x, Math.max(0, f.beside), 0.4, dt, clock.still);
    forward(dt);
    f.tail.to(writing() && job!.shown > 0 ? 0.5 : 0, 0.3, easeOut, clock);
  }

  // MARK: How it is painted, line by line

  const FONT = 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
  function paint(f: Film, w: number, dark: number) {
    const c = pen!, small = w <= 520, letters = small ? 11 : 12, left = !f.numbered ? 14 : small ? 38 : 48;
    const come = f.come.at(clock), gone = f.gone.at(clock), dim = f.dim.at(clock), dip = f.dip.at(clock), all = come * (1 - gone);
    f.beside = 0;
    if (all < 0.005) return;
    const shift = (1 - come) * 26 - gone * 22, base = high * ANCHOR - f.y.x, here = f.how === 'read' ? high * ANCHOR : null;
    const tone = (name: string) => TONES[name][dark];
    // The ground of a line ends in the very pixel where the next begins: half a pixel between both would be seen as a hairline.
    const dpr = c.getTransform().d, snap = (v: number) => Math.round(v * dpr) / dpr;
    c.textBaseline = 'middle';
    f.rows.forEach((r, n) => {
      const tall = r.high.at(clock) * LINE, at = r.top + r.off.at(clock) + base;
      if (at < -LINE || at > high || tall < 0.4) return;
      const mid = at + tall / 2, y = snap(at + shift), deep = snap(at + shift + tall) - y;
      // What was read stays clearer than what is still to be; under the light, whole.
      const away = here === null ? 0 : (mid - here) / LINE;
      const read = here === null ? 1 : away < 0 ? mix(1, 0.6, Math.min(1, -away / 3)) : mix(1, 0.44, Math.min(1, away / 1.6));
      const on = r.kind !== 'same' || r.mark.goal() > 0;
      const rim = clamp(mid / (LINE * 1.5)) * clamp((high - mid) / (LINE * 1.5));
      const seen = mix(read, on ? 1 : 0.5, dim) * mix(rim, 1, on ? dim * 0.7 : 0) * (tall / LINE) * dip * all;
      if (seen < 0.005) return;
      const tint = r.tint.at(clock), mark = r.mark.at(clock) * (1 - tint), colour = tone(r.bad ? 'bad' : 'good');
      c.save();
      c.beginPath(); c.rect(0, y, w, deep); c.clip();
      c.globalAlpha = seen;
      // Its ground and its side.
      if (tint > 0.01 || mark > 0.01) { c.fillStyle = tint > 0.01 ? rgb(colour, 0.13 * tint) : rgb(light, (dark ? 0.2 : 0.13) * mark); c.fillRect(0, y, w, deep); }
      const side = Math.max(r.side.at(clock), mark * 0.8);
      if (side > 0.01) { c.fillStyle = rgb(mark > 0.01 ? light : colour, 0.85 * side); c.fillRect(0, y, 3, deep); }
      const middle = y + LINE / 2 + 0.5;
      if (f.numbered) { c.font = `${letters - 1.5}px ${FONT}`; c.textAlign = 'right'; c.fillStyle = rgb(tone('faint')); c.fillText(String(r.number), left - 12, middle); }
      c.font = `${letters}px ${FONT}`;
      c.textAlign = 'left';
      c.beginPath(); c.rect(left, y, w - left, deep); c.clip();
      const x = left - f.x.x, to = (i: number) => c.measureText(r.text.slice(0, i)).width;
      if (r.span && tint > 0.01 && r.span[1] <= r.text.length) {
        const a = to(r.span[0]), z = to(r.span[1]);
        c.fillStyle = rgb(colour, 0.2 * tint);
        c.beginPath(); c.roundRect(x + a, y + 1.5, z - a, LINE - 3, 2); c.fill();
      }
      let from = 0;
      const put = (end: number, name: string) => { if (end > from) { c.fillStyle = rgb(tone(name)); c.fillText(r.text.slice(from, end), x + to(from), middle); from = end; } };
      for (const [a, z, name] of (r.tones ??= ink(r.text, f.hash))) { put(a, 'ink'); put(z, name); }
      put(r.text.length, 'ink');
      if (f.pen && f.pen[0] === n) {
        const col = to(Math.min(f.pen[1], r.text.length)), right = x + col + 1, glow = f.tail.at(clock), long = clamp(col, 2, TRAIL);
        f.beside = col - (w - left - 70);
        c.globalAlpha = all;
        if (!clock.still) {
          if (glow > 0.01) {
            const g = c.createLinearGradient(right - long, 0, right, 0);
            g.addColorStop(0, rgb(light, 0)); g.addColorStop(1, rgb(light, glow));
            c.fillStyle = g; c.fillRect(right - long, y + 1, long, LINE - 2);
          }
          c.fillStyle = rgb(light); c.fillRect(right - 2, y + 2, 2, LINE - 4);
        }
      }
      c.restore();
    });
  }
  function draw() {
    const w = canvas.clientWidth, dpr = Math.min(3, window.devicePixelRatio || 1);
    if (!pen || !w) return;
    const wide = Math.round(w * dpr), tall = Math.round(high * dpr);
    if (canvas.width !== wide || canvas.height !== tall) { canvas.width = wide; canvas.height = tall; }
    // The paper it is on says whether it is day or night: `light-dark()` follows the scheme of the page or of any part of it.
    const dark = +isDark(canvas);
    pen.setTransform(dpr, 0, 0, dpr, 0, 0);
    pen.clearRect(0, 0, w, high);
    for (const f of leaving) paint(f, w, dark);
    if (!now) return;
    paint(now, w, dark);
    // A long line leaves under the edge, and the light goes over it.
    const edge = pen.createLinearGradient(w - 34, 0, w, 0);
    edge.addColorStop(0, rgb(SHEET[dark], 0)); edge.addColorStop(1, rgb(SHEET[dark]));
    pen.fillStyle = edge; pen.fillRect(w - 34, 0, 34, high);
    const strong = now.light.at(clock) * now.come.at(clock);
    if (strong < 0.01) return;
    if (clock.still) { pen.fillStyle = rgb(light, 0.07 * strong); pen.fillRect(0, 0, w, high); } else {
      const down = mix(0, high * ANCHOR, smooth((clock.now - now.born) / 0.55)) + Math.sin(clock.now * 1.3) * 3;
      band(pen, [w, high], { down, speed: clamp(now.pace / 20, -1, 1), strong: strong * (dark ? 1.35 : 1.05), time: clock.now, long: clamp(high * 0.42, 60, 240), tall: clamp(high * 0.022, 5, 16), color: light });
    }
  }

  // The outline is never seen: it is there to be asked for its colour, and to tell when the scheme changes.
  canvas.style.cssText = 'display:block;width:100%;background:light-dark(#fff, #1e1e1e);outline:0 solid light-dark(#000, #fff);transition:outline-color 1ms !important';
  canvas.addEventListener('transitionend', draw);

  return {
    look(lines: number, colour: string) {
      high = lines * LINE;
      canvas.style.height = `${high}px`;
      canvas.style.color = colour;
      const found = getComputedStyle(canvas).color.match(/[\d.]+/g)?.slice(0, 3).map(Number);
      if (found?.length === 3) light = found as Rgb;
    },
    /** Reads a file. The one in sight goes on, if it is the same. When it is known what will change in it, it stops there. */
    read(path: string, source: string, change = '') {
      job = null;
      if (now?.path === path) settle(); else show(film(path, source, clock));
      const text = now!.rows.map((r) => r.text).join('\n'), at = change ? text.indexOf(plain(change)) : -1;
      // The very place `goal` will ask for, so from reading to writing nothing moves.
      if (at >= 0) now!.stop = text.slice(0, at).split('\n').length - 1.5 + (Math.min(plain(change).split('\n').length * LINE, high - LINE * 2) / 2 - high * (0.5 - ANCHOR)) / LINE;
      now!.light.to(1, 0.25, easeOut, clock);
    },
    /** Changes `old` into `next`, in the file in sight or in another. With no source and nothing before, it writes a new one. */
    edit(path: string, source: string, old: string, next: string) {
      if (now?.path === path) settle(); else show(film(path, source, clock));
      [old, next] = [plain(old), plain(next)];
      counted = [0, 0];
      job = { old, next, shown: 0, pace: 0, closed: -1 };
      if (!source && !old && !now!.rows.length) { now!.how = 'write'; now!.numbered = true; now!.zone = { from: 0, to: 0, before: '', after: '' }; } else locate(now!, old, next);
    },
    shut() { job = null; show(null); },
    open: () => !!now,
    path: () => now?.path,
    writing,
    /** For how long the change has been there, whole. */
    rested: () => (job && job.closed >= 0 ? clock.now - job.closed : 0),
    /** How many lines came and went so far. */
    count: () => counted,
    /** The lines that changed, no more than four. */
    bars(): Bar[] {
      if (!now) return [];
      const f = now, all = zone(f).filter((r) => (r.kind === 'goes' || r.kind === 'comes') && r.text.trim());
      const some = all.length > 4 ? [0, 1, 2, 3].map((i) => all[Math.round((i * (all.length - 1)) / 3)]) : all;
      return some.map((r, n) => {
        const pad = r.text.length - r.text.trimStart().length;
        return { bad: r.bad, top: clamp(r.top + high * ANCHOR - f.y.x, 0, high - LINE), x: Math.min(0.5, pad / 40), wide: clamp((r.text.length - pad) / 64, 0.2, 1), late: n * 0.02 };
      });
    },
    step,
    draw,
    stirs: () => clock.now < clock.until || leaving.length > 0 || writing() || (!!now && ((now.how === 'read' && now.light.goal() > 0 && !clock.still) || now.y.speed !== 0 || now.x.speed !== 0)),
    drop() { canvas.removeEventListener('transitionend', draw); },
  };
}

// MARK: The component: the window in a card, with the name of its file and its count

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    filename: next.filename ?? kept.filename, source: next.source ?? kept.source, before: next.before ?? kept.before, after: next.after ?? kept.after,
    reading: within(next.reading, 0, 4000, kept.reading), speed: within(next.speed, 0.25, 2, kept.speed), lines: Math.round(within(next.lines, 5, 14, kept.lines)),
    color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color,
    radius: within(next.radius, 0, 32, kept.radius), motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const name = make('span', 'flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap');
  const more = make('span', 'color:light-dark(#1f7a3c, #7ac58c)'), fewer = make('span', 'color:light-dark(#b53a29, #ef8a80)');
  const title = make('figcaption', 'display:flex;gap:7px;padding:9px 14px;font:500 13px/18px system-ui, sans-serif;font-variant-numeric:tabular-nums;letter-spacing:normal', name, more, fewer);
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  const card = make('figure', 'display:block;width:min(560px, 100% - 24px);min-width:0;overflow:hidden;text-align:start;background:light-dark(#fff, #1e1e1e);color:light-dark(#1b1b1b, #ececec);'
    + 'box-shadow:0 0 0 1px light-dark(#0000001a, #ffffff1c), 0 12px 40px -20px #0006', title, canvas);
  card.setAttribute('role', 'img');
  host.append(card);

  let clock: Clock = { now: 0, still: false, until: 0 }, view = reel(canvas, clock), due = -1;
  function start() {
    view.drop();
    clock = { now: 0, still: !options.motion || less.matches, until: 0 };
    view = reel(canvas, clock);
    look();
    due = 0;
    const { filename, source, reading } = options;
    if (source && reading && !clock.still) { view.read(filename, source, options.before); due = reading / 1000; }
    loop.wake();
  }
  function look() {
    view.look(options.lines, options.color);
    card.style.borderRadius = `${options.radius}px`;
    name.textContent = options.filename;
    card.setAttribute('aria-label', `A change in ${options.filename}`);
  }
  function tick(dt: number) {
    for (let left = dt * options.speed; left > 0; left -= 1 / 30) {
      const part = Math.min(left, 1 / 30);
      clock.now += part;
      if (due >= 0 && clock.now >= due) { due = -1; view.edit(options.filename, options.source, options.before, options.after); }
      view.step(part);
    }
    view.draw();
    const [came, went] = view.count(), text = (sign: string, n: number) => (n ? sign + n : '');
    if (more.textContent !== text('+', came)) more.textContent = text('+', came);
    if (fewer.textContent !== text('−', went)) fewer.textContent = text('−', went);
    return due >= 0 || view.stirs();
  }
  const loop = beat(card, tick);
  const sizes = new ResizeObserver(() => { view.draw(); loop.wake(); });
  sizes.observe(canvas);
  less.addEventListener('change', start);
  start();

  return {
    update(next: Partial<Options>) {
      const was = options;
      options = merge(options, next);
      if ((['filename', 'source', 'before', 'after', 'reading', 'motion'] as const).some((k) => was[k] !== options[k])) start();
      else { look(); loop.wake(); }
    },
    destroy() {
      loop.drop();
      sizes.disconnect();
      less.removeEventListener('change', start);
      view.drop();
      card.remove();
    },
  };
}
