// The web twin of the work of an answer in Bruh (speech/{steps,belt,swap,matrix}.rs): a line that says what is being done, its steps
// going up as they come, the code each one has in its hands and, once it is over, one line that opens into the whole list.
// It is made of other components: the words shine with Shimmer text, the dots are the Matrix and the changes are written by Live code.
import { defaults as code, LINE, reel, sequence, type Bar } from './live-code-core';
import { matrix, type State } from './matrix-core';
import { beat, clamp, easeIn, easeOut, glyph, ink, make, mix, move, rise, SCHEME, within, type Clock, type Move } from './motion-core';
import { mount as shimmer } from './shimmer-text-core';

export type Step = {
  /** think, find, read, search, edit, run or tool. Anything else is a tool. */
  kind: string;
  /** What its row says: a thought, a file, a search or a command. */
  title: string;
  /** What the line says meanwhile. Without it, one is chosen for its kind. */
  doing?: string;
  /** What it gave, seen under its row in the list. */
  output?: string;
  /** search: the sites it found. */
  sites?: string[];
  /** read and edit: the file as it was. An edit of the file in sight goes on from there. */
  source?: string;
  /** edit: what is replaced, and by what. */
  before?: string;
  after?: string;
};
export type Options = {
  /** All of them so far. Add the new ones at the end and call `update`: what is already there does not happen again. */
  steps: Step[];
  /** More are to come: it does not fold after the last one. */
  working: boolean;
  /** 300 to 3000ms that a step with no code is in front. */
  pace: number;
  /** 0.25 to 2; 1 is the movement of the app. */
  speed: number;
  /** 1 to 4 steps in sight while it works. */
  rows: number;
  /** 5 to 11 lines of code in sight. */
  lines: number;
  /** The light that reads and writes. */
  color: string;
  /** 0 to 20px, of the code and the list. */
  radius: number;
  motion: boolean;
};

export const defaults: Options = {
  steps: [
    { kind: 'think', title: 'The queue runs one job at a time' },
    { kind: 'find', title: 'drain(', output: '3 matches' },
    { kind: 'read', title: 'queue.ts', source: code.source },
    { kind: 'search', title: 'Promise.allSettled in batches', sites: ['developer.mozilla.org', 'nodejs.org', 'web.dev', 'github.com'] },
    { kind: 'edit', title: 'queue.ts', source: code.source, before: code.before, after: code.after },
    { kind: 'edit', title: 'queue.ts', source: code.source, before: 'const limit = 4;', after: 'const limit = 8;' },
    { kind: 'run', title: 'npm test', output: '42 passed' },
  ],
  working: false, pace: 1300, speed: 1, rows: 3, lines: 8, color: '#9a7bf0', radius: 12, motion: true,
};

/** How tall a row is, how much of each is seen from the newest up, and what goes over and before them. */
const ROW = 30, TONE = [1, 0.62, 0.36, 0.2], TOP = 4, HEAD = 28, FROM = 30;
/** How many bars fit in a row, how wide their place is, how far each is from the next, and what one takes to get there. */
const BARS = 5, WIDE = 24, APART = 3.2, FLIGHT = 0.52;
/** Goes a little past its place and comes back. */
const pop = (t: number) => { const u = clamp(t) - 1; return 1 + 2.2 * u ** 3 + 1.2 * u * u; };
const GOOD = 'light-dark(#1f7a3c, #7ac58c)', BAD = 'light-dark(#b53a29, #ef8a80)';

/** Of each kind: its form in the matrix, what it is doing and its icon. */
const KINDS: Record<string, [form: State, doing: string, icon: string]> = {
  think: ['thinking', 'Thinking', 'M8 1.8a4.4 4.4 0 0 0-2.6 8c.5.4.8 1 .8 1.6h3.6c0-.6.3-1.2.8-1.6A4.4 4.4 0 0 0 8 1.8ZM6.4 13.8h3.2'],
  find: ['searching', 'Searching the project', 'M7 11.8a4.8 4.8 0 1 0 0-9.6 4.8 4.8 0 0 0 0 9.6ZM10.5 10.5l3.4 3.4'],
  read: ['reading', 'Reading files', 'M9 1.9H4.2c-.4 0-.7.3-.7.7v10.8c0 .4.3.7.7.7h7.6c.4 0 .7-.3.7-.7V5.4L9 1.9ZM9 1.9v3.5h3.5M6 8.6h4M6 11h4'],
  search: ['searching', 'Searching the web', 'M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12ZM2.2 8h11.6M8 2c3.2 3.4 3.2 8.6 0 12M8 2c-3.2 3.4-3.2 8.6 0 12'],
  edit: ['making', 'Editing files', 'M10.7 2.7l2.6 2.6-7.6 7.6-3.2.6.6-3.2 7.6-7.6ZM9 4.4 11.6 7'],
  run: ['running', 'Running commands', 'M2.7 3h10.6c.4 0 .7.3.7.7v8.6c0 .4-.3.7-.7.7H2.7a.7.7 0 0 1-.7-.7V3.7c0-.4.3-.7.7-.7ZM4.7 6.2 6.7 8l-2 1.8M8.4 10h2.8'],
  tool: ['helping', 'Using a tool', 'M2.5 2.5h4.2v4.2H2.5ZM9.3 2.5h4.2v4.2H9.3ZM2.5 9.3h4.2v4.2H2.5ZM9.3 9.3h4.2v4.2H9.3Z'],
};
const kind = (k: string) => (Object.hasOwn(KINDS, k) ? k : 'tool');

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    steps: next.steps ?? kept.steps, working: next.working ?? kept.working, motion: next.motion ?? kept.motion,
    pace: within(next.pace, 300, 3000, kept.pace), speed: within(next.speed, 0.25, 2, kept.speed),
    rows: Math.round(within(next.rows, 1, 4, kept.rows)), lines: Math.round(within(next.lines, 5, 11, kept.lines)),
    color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color, radius: within(next.radius, 0, 20, kept.radius),
  };
}

type Row = {
  steps: Step[]; el: HTMLElement; chip: HTMLButtonElement; gap: HTMLElement; meta: HTMLElement; took: HTMLElement; body: HTMLElement;
  y: Move; light: Move; haze: Move; lit: Move; /** The room of its sites or its bars. */ slot: Move; /** What hangs from it: there, or in its row. */ up: Move; here: Move; inside: Move;
  opened: boolean; tiles: { el: HTMLElement; born: number }[]; began: number; ended: number; count: [number, number];
};
type Strip = { row: Row; bar: Bar; el: HTMLElement; from: number; at: number; light: Move; slot: Move | null };

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), gone = false;
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const id = 'steps-' + Math.random().toString(36).slice(2, 8);

  const dots = document.createElement('canvas');
  // The outline is never seen: it is there to be asked whether it is over dark or over light.
  dots.style.cssText = `display:block;width:12.5px;height:12.5px;${SCHEME}`;
  const lamp = make('span', 'display:block;flex:none;overflow:hidden', dots), title = make('span', 'display:block;position:relative;flex:0 1 auto;min-width:0;height:18px');
  const small = 'display:block;flex:none;white-space:nowrap;font-weight:400;font-variant-numeric:tabular-nums;opacity:.84', many = make('span', small), time = make('span', small);
  const arrow = glyph('M6 3.5 10.5 8 6 12.5', 11);
  const head = make('button', `display:flex;align-items:center;gap:7px;max-width:100%;height:${HEAD}px;padding:0 8px;border-radius:9px;cursor:pointer;font-size:13px;font-weight:500;line-height:18px;letter-spacing:normal;color:${ink(76)};-webkit-tap-highlight-color:transparent`, lamp, title, many, time, arrow) as HTMLButtonElement;
  head.type = 'button';
  head.setAttribute('aria-controls', id);
  const says = make('span', 'position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap');
  says.setAttribute('role', 'status');

  const card = make('div', `display:block;position:absolute;inset:4px 0;border:1px solid ${ink(11)};background:${ink(2)};pointer-events:none`);
  const list = make('div', 'display:block;position:absolute;inset:0');
  const elbow = make('span', `display:block;position:absolute;left:16px;top:-1px;width:9px;height:14px;border:solid ${ink(20)};border-width:0 0 1px 1px;border-bottom-left-radius:6px`);
  const hung = make('div', 'display:block;position:absolute;left:0;right:0;height:24px;pointer-events:none;font-size:12px;line-height:18px', elbow, make('span', `position:absolute;left:${FROM}px;top:3px;color:${ink(66)}`, 'Webs'));
  const tiles = make('div', 'display:block;position:absolute;inset:0;pointer-events:none');
  const canvas = document.createElement('canvas');
  const sheet = make('div', 'display:block;position:absolute;left:0;right:0;overflow:hidden;background:light-dark(#fff, #1e1e1e);box-shadow:inset 0 0 0 1px light-dark(#00000018, #ffffff1c);pointer-events:none', canvas);
  const strips = make('div', 'display:block;position:absolute;inset:0;pointer-events:none');
  for (const e of [hung, tiles, sheet, strips]) e.setAttribute('aria-hidden', 'true');
  const stack = make('div', 'display:block;position:relative;width:100%', card, hung, sheet, list, tiles, strips);
  stack.id = id;
  const root = make('div', 'display:block;position:relative;width:min(560px, 100% - 24px);min-width:0;text-align:start;letter-spacing:normal;font-size:13px', says, head, stack);
  host.append(root);

  let clock: Clock, view: ReturnType<typeof reel>, form: ReturnType<typeof matrix>;
  let rows: Row[], bars: Strip[], next: number, due: number, rested: number, opened: boolean, ready: boolean;
  let high: Move, frame: Move, fold: Move, top: Move, tall: Move, there: Move;
  let words: { text: string; el: HTMLElement; view: ReturnType<typeof shimmer> } | null = null;

  /** Words that take the place of others: what leaves goes up out of focus, and what comes rises into its place. */
  function say(text: string, shines: boolean) {
    if (words?.text === text) return;
    const el = make('span', 'display:flex;position:absolute;inset:0 auto 0 0;max-width:100%'), old = words, was = title.offsetWidth;
    title.append(el);
    words = { text, el, view: shimmer(el, { text, size: 13, duration: 1900 / options.speed, motion: shines && !clock.still }) };
    says.textContent = text;
    // Its room goes from one to the other.
    el.style.cssText += 'width:max-content;max-width:none';
    title.style.width = `${Math.ceil(el.offsetWidth)}px`;
    el.style.cssText += 'width:auto;max-width:100%';
    if (clock.still || !old) { old?.view.destroy(); old?.el.remove(); if (clock.still) return; }
    const long = 1 / options.speed, up = 'cubic-bezier(.22, 1, .36, 1)';
    if (old) {
      title.animate({ width: [`${was}px`, title.style.width] }, { duration: 340 * long, easing: up });
      old.el.animate([{ opacity: 1, transform: 'none', filter: 'none' }, { opacity: 0, transform: 'translateY(-9px)', filter: 'blur(3px)' }], { duration: 200 * long, easing: 'cubic-bezier(.42, 0, 1, 1)', fill: 'forwards' })
        .finished.catch(() => {}).then(() => { old.view.destroy(); old.el.remove(); });
    }
    el.animate({ transform: ['translateY(9px)', 'none'] }, { duration: 420 * long, easing: up });
    el.animate({ opacity: [0, 1], filter: ['blur(3px)', 'blur(0)'] }, { duration: 320 * long, easing: 'ease-out' });
  }

  function bodyOf(row: Row) {
    const mono = 'display:block;white-space:pre-wrap;overflow-wrap:anywhere;font:11px/15px ui-monospace, Menlo, Consolas, monospace;';
    const box = make('div', `${mono}padding:7px 8px;border:1px solid ${ink(10)};border-radius:6px;background:${ink(3)}`);
    for (const s of row.steps) {
      const put = (sign: string, text: string | undefined, color: string) => { if (text) for (const l of text.replace(/\n$/, '').split('\n')) box.append(make('span', `display:block;color:${color}`, sign + l)); };
      // The same lines its row counts.
      if (s.kind === 'edit') for (const l of sequence(s.before ? s.before.split('\n') : [], s.after ?? '', true).rows) put(l.kind === 'goes' ? '− ' : l.kind === 'comes' ? '+ ' : '  ', l.text || ' ', l.kind === 'goes' ? BAD : l.kind === 'comes' ? GOOD : ink(70));
      if (s.kind === 'run') put('$ ', s.title, 'inherit');
      put('', s.sites?.join('\n'), 'inherit');
      put('', s.output, ink(76));
    }
    return box;
  }
  const opens = (row: Row) => row.steps.some((s) => s.output || s.sites?.length || s.before || s.after);

  function add(step: Step): Row {
    const code = ['run', 'find'].includes(step.kind), name = make('span', `display:block;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:${ink(82)}${code ? ';font:12px/18px ui-monospace, Menlo, Consolas, monospace' : ''}`, step.title);
    const gap = make('span', 'display:block;flex:none;height:14px'), meta = make('span', `display:flex;flex:none;gap:6px;font-size:12px;font-variant-numeric:tabular-nums;color:${ink(66)}`);
    const chip = make('button', 'display:flex;align-items:center;gap:7px;min-width:0;height:28px;padding:0 11px 0 8px;border-radius:9px;font-size:13px;line-height:18px;-webkit-tap-highlight-color:transparent', glyph(KINDS[kind(step.kind)][2], 16), name, gap, meta) as HTMLButtonElement;
    chip.type = 'button';
    const took = make('span', `display:block;flex:none;margin-inline-start:auto;padding:0 11px;font-size:12px;font-variant-numeric:tabular-nums;color:${ink(66)}`);
    const body = make('div', 'display:block;position:absolute;top:35px;left:6px;right:6px;overflow:hidden');
    const el = make('div', `display:flex;position:absolute;left:0;right:0;top:0;height:${ROW}px;align-items:center`, chip, took, body);
    const first = rows.length === 0 && !clock.still, y = slotOf(rows.length, rows.length + 1);
    const row: Row = {
      steps: [step], el, chip, gap, meta, took, body, y: move(y + ROW), light: move(0), haze: move(first ? 0 : 3.5), lit: move(0), slot: move(0), up: move(0), here: move(0), inside: move(0),
      opened: false, tiles: [], began: clock.now, ended: -1, count: [0, 0],
    };
    chip.onclick = () => { if (!opened || !opens(row)) return; row.opened = !row.opened; if (row.opened && !body.firstChild) body.append(bodyOf(row)); loop.wake(); };
    ring(chip);
    list.append(el);
    rows.push(row);
    return row;
  }
  /** The place of a row among the ones in sight. */
  const slotOf = (i: number, n: number) => (Math.max(-1, Math.min(n, options.rows) - 1 - (n - 1 - i))) * ROW;

  function begin(step: Step) {
    const last = rows[rows.length - 1];
    if (last && last.ended < 0) last.ended = clock.now;
    // Changes of the same file, one after the other, are one row that counts all of them.
    const same = step.kind === 'edit' && last?.steps[0].kind === 'edit' && last.steps[0].title === step.title;
    const row = same ? last : add(step);
    if (same) { row.steps.push(step); row.ended = -1; if (row.opened) row.body.replaceChildren(bodyOf(row)); }
    const reads = step.kind === 'read' && !!step.source, edits = step.kind === 'edit' && (!!step.before || !!step.after);
    // The light stops at what will change in it, when that is known already.
    const change = reads && options.steps.slice(next).find((s) => s.kind === 'edit' && s.title === step.title)?.before;
    if (reads) view.read(step.title, step.source!, change || '');
    else if (edits) view.edit(step.title, step.source ?? '', step.before ?? '', step.after ?? '');
    else view.shut();
    form.set(KINDS[kind(step.kind)][0], clock);
    say(step.kind === 'think' ? step.title : (step.doing ?? KINDS[kind(step.kind)][1]), true);
    due = edits ? Infinity : clock.now + (options.pace / 1000) + (step.sites?.length ?? 0) * 0.12;
    (step.sites ?? []).forEach((site, n) => {
      const tone = [...site].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7);
      const face = make('span', `display:grid;place-items:center;width:100%;height:100%;border-radius:28%;background:hsl(${tone} 46% 36%);color:#fff;font:600 10px/1 system-ui, sans-serif`, site.replace(/^www\./, '')[0]?.toUpperCase() ?? '');
      const el = make('span', 'display:block;position:absolute;left:0;top:0;overflow:hidden;visibility:hidden', face);
      tiles.append(el);
      row.tiles.push({ el, born: clock.now + 0.1 + n * 0.12 });
    });
  }

  /** The lines of a change leave for its row. */
  function leave(row: Row) {
    const [came, went] = view.count();
    row.count = [row.count[0] + came, row.count[1] + went];
    for (const bar of view.bars()) {
      const el = make('span', 'display:block;position:absolute;left:0;top:0;border-radius:2px;visibility:hidden');
      strips.append(el);
      bars.push({ row, bar, el, from: top.at(clock) + bar.top, at: clock.still ? -9 : clock.now + bar.late, light: move(1), slot: null });
      const here = bars.filter((s) => s.row === row && s.light.goal() > 0);
      // Not all fit: the oldest of the colour there is most of goes, so that what went is still told from what came.
      while (here.length > BARS) {
        const bad = here.filter((s) => s.bar.bad).length * 2 > here.length;
        here.splice(Math.max(0, here.findIndex((s) => s.bar.bad === bad)), 1)[0].light.to(0, 0.2, easeOut, clock);
      }
      here.forEach((s, k) => { const y = (k - (here.length - 1) / 2) * APART; if (s.slot) s.slot.to(y, 0.3, rise, clock); else s.slot = move(y); });
    }
  }

  /** What is due: the end of a change, the next step or the end of it all. */
  function turn() {
    const last = rows[rows.length - 1];
    if (due === Infinity && !view.writing() && view.rested() >= (next < options.steps.length ? 0.4 : 0.7)) { leave(last); due = clock.now; }
    if (clock.now < due) return;
    if (next < options.steps.length) { ready = false; begin(options.steps[next++]); return; }
    if (last && last.ended < 0) last.ended = clock.now;
    view.shut();
    if (options.working) { form.set('thinking', clock); say('Thinking', true); due = Infinity; ready = true; return; }
    if (rested < 0) {
      rested = clock.now;
      say(`Worked for ${span(clock.now)}`, false);
    }
  }
  const span = (s: number) => { const n = Math.max(1, Math.round(s)); return n < 60 ? `${n}s` : `${Math.floor(n / 60)}m ${n % 60}s`; };
  const live = () => rested < 0;

  /** Where everything goes. Each thing leaves from where it is seen, so a click half way never jumps. */
  function place() {
    const n = rows.length, full = Math.min(n, options.rows), shut = !opened && !live(), shown = !opened && live();
    let at = TOP;
    rows.forEach((r, i) => {
      const age = n - 1 - i, slot = slotOf(i, n), front = shown && age === 0;
      const y = opened ? at : shut ? Math.max(0, slot / ROW) * 9 - 8 : slot + TOP;
      if (opened) at += ROW + (r.opened ? r.body.scrollHeight + 14 : 0);
      r.y.to(y, shut ? 0.26 : 0.52, shut ? easeIn : rise, clock);
      r.light.to(opened ? 1 : shut || age >= options.rows ? 0 : TONE[age], shut ? 0.17 : 0.36, shut ? easeIn : easeOut, clock);
      r.haze.to(opened ? 0 : shut ? 3 : age < options.rows ? 0 : 1.5, shut ? 0.22 : 0.42, shut ? easeIn : easeOut, clock);
      r.lit.to(+front, 0.32, easeOut, clock);
      r.up.to(+!front, 0.52, rise, clock);
      r.here.to(+front, front ? 0.36 : 0.15, front ? easeOut : easeIn, clock);
      r.inside.to(+(opened && r.opened), 0.52, rise, clock);
      const sites = r.tiles.length ? (Math.min(5, r.tiles.length) - 1) * 11 + 14 : 0;
      r.slot.to(sites ? (front ? 0 : sites) : !opened && bars.some((s) => s.row === r && s.light.goal() > 0) ? WIDE : 0, sites ? 0.52 : 0.3, rise, clock);
    });
    const code = shown && view.open(), under = TOP + full * ROW, last = rows[n - 1];
    if (code && there.at(clock) <= 0) top.jump(under + 4);
    top.to(under + 4, 0.52, rise, clock);
    tall.to(code ? options.lines * LINE : 0, 0.52, rise, clock);
    there.to(+code, code ? 0.3 : 0.2, easeOut, clock);
    high.to(opened ? at + 12 : shown && n ? full * ROW + 6 + (code ? options.lines * LINE + 12 : last.tiles.length ? 28 : 0) : 0, 0.52, rise, clock);
    frame.to(+opened, 0.2, easeOut, clock);
    fold.to(+!live(), 0.42, rise, clock);
  }

  function paint() {
    const wide = stack.clientWidth, now = clock.now, n = rows.length, full = Math.min(n, options.rows);
    const seen = (e: HTMLElement | SVGElement, light: number) => { e.style.opacity = String(light); e.style.visibility = light > 0.01 ? 'visible' : 'hidden'; };
    stack.style.height = `${high.at(clock)}px`;
    // A new row comes from under it, and the ones that leave fade under its top.
    stack.style.clipPath = `inset(0 -8px ${live() && !opened ? -26 : 0}px)`;
    const leaves = !opened && live() && n > options.rows;
    list.style.maskImage = leaves ? 'linear-gradient(transparent, #000 9px)' : 'none';
    seen(card, frame.at(clock));
    const kept = 1 - fold.at(clock);
    lamp.style.width = `${12.5 * kept}px`;
    lamp.style.marginRight = `${-7 * (1 - kept)}px`;
    seen(lamp, kept);
    arrow.style.transform = `rotate(${90 * frame.at(clock)}deg)`;
    head.setAttribute('aria-expanded', String(opened));
    many.textContent = next ? `${next} step${next > 1 ? 's' : ''}` : '';
    if (live()) time.textContent = span(now); else time.textContent = '';

    rows.forEach((r, i) => {
      const light = r.light.at(clock), haze = r.haze.at(clock), inside = r.inside.at(clock), y = r.y.at(clock), step = r.steps[r.steps.length - 1];
      seen(r.el, light);
      r.el.style.transform = `translateY(${y}px)`;
      r.el.style.filter = haze > 0.1 ? `blur(${haze}px)` : 'none';
      r.chip.style.background = ink(6.5 * r.lit.at(clock));
      const can = opened && opens(r);
      r.chip.style.cursor = can ? 'pointer' : 'default';
      r.chip.tabIndex = can ? 0 : -1;
      if (can) r.chip.setAttribute('aria-expanded', String(r.opened)); else r.chip.removeAttribute('aria-expanded');
      const slot = r.slot.at(clock);
      r.gap.style.width = `${slot}px`;
      r.gap.style.marginLeft = `${-7 * (1 - clamp(slot / 14))}px`;
      r.body.style.height = `${r.body.scrollHeight * inside}px`;
      seen(r.body, inside);
      r.took.textContent = r.ended >= 0 ? span(r.ended - r.began) : '';
      seen(r.took, frame.at(clock));
      // What it brought. Changes are counted as they are written.
      const front = i === n - 1 && live(), writing = front && step.kind === 'edit' && due === Infinity ? view.count() : [0, 0];
      const found = r.tiles.filter((t) => t.born <= now).length, more = r.count[0] + writing[0], fewer = r.count[1] + writing[1];
      const text = step.kind === 'edit' ? `${more ? `+${more}` : ''} ${fewer ? `−${fewer}` : ''}` : r.tiles.length ? (found ? `${found} page${found > 1 ? 's' : ''}` : '') : front && due > now ? '' : (step.output?.split('\n')[0] ?? (step.source ? `${step.source.trimEnd().split('\n').length} lines` : ''));
      if (r.meta.dataset.is !== text) {
        r.meta.dataset.is = text;
        r.meta.replaceChildren(...text.split(step.kind === 'edit' ? ' ' : '\0').filter(Boolean).map((w) => make('span', step.kind === 'edit' ? `color:${w[0] === '+' ? GOOD : BAD}` : 'overflow:hidden;white-space:nowrap', w)));
      }

      const base = TOP + full * ROW + 1, up = r.up.at(clock), left = r.gap.offsetLeft + r.chip.offsetLeft;
      const spots = r.tiles.map((_, k) => [mix(FROM + 36 + k * 14, left + k * 11, up), mix(base + 3, y + 8, up), mix(18, 14, up)]);
      r.tiles.forEach((t, k) => {
        const age = clock.still ? 1 : (now - t.born) / 0.38, [x, yy, side] = spots[k], grown = pop(age), over = r.tiles[k + 1];
        seen(t.el, age > 0 ? clamp(age * 1.8) * (k > 4 ? 1 - up : 1) * Math.min(1, light + 0.2 * up * Math.min(1, light * 5)) : 0);
        // Each one is cut where the next one begins.
        const cut = over && over.born < now ? mix(side, spots[k + 1][0] - x - 1.5, clamp((now - over.born) / 0.38)) : side;
        t.el.style.width = `${cut}px`;
        t.el.style.height = `${side}px`;
        t.el.style.transform = `translate(${x - 8 * (1 - grown)}px, ${yy}px)`;
        const face = t.el.firstElementChild as HTMLElement;
        face.style.width = `${side}px`;
        face.style.transform = `scale(${mix(0.4, 1, grown)})`;
      });
    });
    const last = rows[n - 1];
    hung.style.top = `${TOP + full * ROW + 1}px`;
    seen(hung, last?.tiles.length ? last.here.at(clock) : 0);

    sheet.style.top = `${top.at(clock)}px`;
    sheet.style.height = `${tall.at(clock)}px`;
    seen(sheet, there.at(clock));
    for (const s of bars) {
      const t = (now - s.at) / FLIGHT, light = opened ? 0 : s.light.at(clock) * s.row.light.at(clock), up = rise(t);
      // It gets to its side before it gets up: it goes in a curve, and not straight.
      const side = rise(t * 1.25), x = s.row.gap.offsetLeft + s.row.chip.offsetLeft + 1 + s.bar.x * (WIDE - 2), y = s.row.y.at(clock) + 14 + (s.slot?.at(clock) ?? 0);
      seen(s.el, light);
      s.el.style.transform = `translate(${mix(0, x, side)}px, ${mix(s.from, y, up)}px)`;
      s.el.style.width = `${mix(wide, Math.max(3, s.bar.wide * (WIDE - 2) * (1 - s.bar.x)), side)}px`;
      s.el.style.height = `${mix(LINE, 2, side)}px`;
      s.el.style.background = `color-mix(in srgb, ${s.bar.bad ? BAD : GOOD} ${mix(16, 92, Math.min(1, up * 1.1))}%, transparent)`;
    }
  }

  function tick(dt: number) {
    for (let left = dt * options.speed; left > 0; left -= 1 / 30) {
      const part = Math.min(left, 1 / 30);
      clock.now += part;
      if (live()) turn();
      place();
      view.step(part);
    }
    paint();
    if (there.at(clock) > 0) view.draw();
    if (fold.at(clock) < 1) form.draw(clock);
    return live() ? !(clock.still && ready) : clock.now < clock.until || view.stirs();
  }
  const loop = beat(root, tick);

  function look() {
    view.look(options.lines, options.color);
    sheet.style.borderRadius = card.style.borderRadius = `${options.radius}px`;
  }
  function start() {
    view?.drop();
    words?.view.destroy();
    words = null;
    for (const e of [title, list, tiles, strips]) e.replaceChildren();
    clock = { now: 0, still: !options.motion || less.matches, until: 0 };
    view = reel(canvas, clock);
    form = matrix(dots);
    [rows, bars, next, due, rested, opened, ready] = [[], [], 0, clock.still ? 0 : 0.5, -1, false, false];
    [high, frame, fold, top, tall, there] = [move(0), move(0), move(0), move(TOP + 4), move(0), move(0)];
    look();
    say('Thinking', true);
    loop.wake();
  }
  function ring(e: HTMLElement) {
    e.addEventListener('focus', () => { e.style.outline = e.matches(':focus-visible') ? '2px solid currentColor' : 'none'; e.style.outlineOffset = '-2px'; });
    e.addEventListener('blur', () => { e.style.outline = 'none'; });
  }
  ring(head);
  head.onclick = () => { opened = !opened; loop.wake(); };
  const sizes = new ResizeObserver(() => { view.draw(); loop.wake(); });
  sizes.observe(root);
  less.addEventListener('change', start);
  start();

  return {
    update(change: Partial<Options>) {
      if (gone) return;
      const was = options;
      options = merge(options, change);
      const same = (a: Step, b?: Step) => a === b || JSON.stringify(a) === JSON.stringify(b);
      if (was.motion !== options.motion || !was.steps.slice(0, next).every((s, i) => same(s, options.steps[i]))) return start();
      look();
      // More work after it was over, or while it waited.
      if (next < options.steps.length || options.working) { if (!live()) { rested = -1; due = clock.now; } else if (ready) due = clock.now; }
      else if (ready) due = clock.now;
      loop.wake();
    },
    destroy() {
      if (gone) return;
      gone = true;
      loop.drop();
      sizes.disconnect();
      less.removeEventListener('change', start);
      view.drop();
      words?.view.destroy();
      root.remove();
    },
  };
}
