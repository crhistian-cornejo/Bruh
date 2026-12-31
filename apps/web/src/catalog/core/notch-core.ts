// The web twin of the notch of the desktop app, in the form it takes on a screen without a camera: a black island that says how far
// a task is, and opens under the finger. It keeps the room of its open shape, so nothing around it moves while it springs.
// It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  label: string;
  expanded: boolean;
  /** 0 to 100; at 100 the task is done. */
  progress: number;
  /** 0 to 32px; closed, no more than half its height. */
  radius: number;
  /** 0 to 600ms; 0 does not move. */
  duration: number;
};

export const defaults: Options = { label: 'Building project', expanded: true, progress: 68, radius: 22, duration: 340 };

/** Closed and open, and the least it leaves at each side of its place. */
const CLOSED = 224, OPEN = 296, TALL = 44, AIR = 12;
/** From its edges to what it holds: closed, and open. */
const INSET = 15, PAD = 20;
/** The line at the top of the open island. */
const TOP = 17, LINE = 20;
/** Out with a little life, back without any and a little sooner: `spring` in notch/rules.rs. */
const LIFE = 1 - 0.12, SOONER = 0.25 / 0.34;
/** What a step of progress takes, as `Progress::glides`. */
const GLIDE = 0.35 / 0.34;

const ink = (alpha: number) => `rgb(255 255 255 / ${alpha})`;
const GREEN = '#4cd97b';

const within = (value: number | undefined, low: number, high: number, kept: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : kept;
const fade = (t: number) => { const x = Math.min(1, Math.max(0, t)); return x * x * (3 - 2 * x); };
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    label: next.label ?? kept.label,
    expanded: next.expanded ?? kept.expanded,
    progress: within(next.progress, 0, 100, kept.progress),
    radius: within(next.radius, 0, 32, kept.radius),
    duration: within(next.duration, 0, 600, kept.duration),
  };
}

/** A number on a spring, solved from its last state, so a new goal half way keeps its speed. `near` is when it has arrived. */
function moving(near: number) {
  let from = { at: 0, speed: 0 }, start = 0, long = 0, damping = 1, goal = 0;
  const sample = (now: number) => {
    if (!long) return { at: goal, speed: 0 };
    const turn = (2 * Math.PI) / long, t = Math.max(0, now - start) / 1000, a = from.at - goal;
    const fall = Math.exp(-damping * turn * t);
    if (damping === 1) {
      const b = from.speed + turn * a;
      return { at: goal + fall * (a + b * t), speed: fall * (from.speed - turn * b * t) };
    }
    const swing = turn * Math.sqrt(1 - damping * damping), b = (from.speed + damping * turn * a) / swing;
    const cos = Math.cos(swing * t), sin = Math.sin(swing * t);
    return {
      at: goal + fall * (a * cos + b * sin),
      speed: fall * ((b * swing - damping * turn * a) * cos - (a * swing + damping * turn * b) * sin),
    };
  };
  return {
    /** Where it is, ending the movement once it is as good as there. */
    at(now: number) {
      const state = sample(now);
      if (Math.abs(state.at - goal) < near && Math.abs(state.speed) < near * 20) long = 0;
      return long ? state.at : goal;
    },
    /** In seconds; 0 is at once. */
    to(next: number, seconds: number, damp: number, now: number) {
      if (seconds > 0 && next === goal) return;
      from = sample(now);
      [goal, long, damping, start] = [next, seconds, damp, now];
    },
    goal: () => goal,
    moves: () => long > 0,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;

  // `all: unset` keeps the page's own rules out. The ink of the page is only used for the focus ring: on the black it is always white.
  function make<K extends keyof HTMLElementTagNameMap>(tag: K, css: string, ...inside: Element[]) {
    const element = doc.createElement(tag);
    element.style.cssText = `all:unset;box-sizing:border-box;${css}`;
    element.append(...inside);
    return element;
  }
  function draws(tag: string, attributes: Record<string, string>, css: string, ...inside: Element[]) {
    const element = doc.createElementNS('http://www.w3.org/2000/svg', tag) as SVGElement;
    for (const name in attributes) element.setAttribute(name, attributes[name]);
    element.style.cssText = css;
    element.append(...inside);
    return element;
  }
  const text = 'letter-spacing:normal;text-transform:none;font-style:normal;';

  // Closed: a ring, what it is and how far.
  const round = { cx: '9', cy: '9', r: '7.5' }, line = 'fill:none;stroke-width:2.5;stroke-linecap:round;';
  const arc = draws('circle', { ...round, pathLength: '1', transform: 'rotate(-90 9 9)' }, line);
  const tick = draws('path', { d: 'M5.7 9.3 8 11.5l4.3-4.8', pathLength: '1' }, `${line}stroke:${GREEN};stroke-width:2;stroke-linejoin:round`);
  const mark = draws('svg', { viewBox: '0 0 18 18' }, 'all:unset;display:block;flex:none;width:18px;height:18px;overflow:visible',
    draws('circle', round, `${line}stroke:${ink(0.25)}`), arc, tick);
  const brief = make('span', `${text}display:block;min-width:0;font-weight:600;font-size:13px;line-height:${LINE}px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis`);
  const closed = make('span', `display:flex;align-items:center;gap:9px;position:absolute;top:0;inset-inline:0;height:${TALL}px;padding-inline:${INSET}px 58px;color:${ink(0.96)};pointer-events:none`, mark, brief);
  closed.setAttribute('aria-hidden', 'true');

  // Open: its state, all of its name and a bar.
  const state = make('span', `${text}display:block;font-weight:500;font-size:13px;line-height:${LINE}px;color:${ink(0.66)}`);
  const title = make('span', `${text}display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:hidden;overflow-wrap:anywhere;text-align:start;white-space:normal;font-weight:600;font-size:17px;line-height:22px;margin-top:3px;color:${ink(0.97)}`);
  const fill = make('span', 'display:block;height:100%;border-radius:3px;forced-color-adjust:none');
  const track = make('span', `display:block;height:6px;margin-top:15px;border-radius:3px;overflow:hidden;background:${ink(0.2)}`, fill);
  const panel = make('span', `display:block;position:absolute;top:0;inset-inline-start:0;padding:${TOP}px ${PAD}px ${PAD}px;pointer-events:none`, state, title, track);
  panel.id = `notch-${Math.random().toString(36).slice(2)}`;

  // In both, at the end of the first line: it goes with the edge. It is also what tells the progress to who reads the screen.
  const share = make('span', `${text}display:block;position:absolute;font-weight:600;font-size:13px;line-height:${LINE}px;font-variant-numeric:tabular-nums;white-space:nowrap;color:${ink(0.96)};pointer-events:none`);
  share.setAttribute('role', 'progressbar');
  share.setAttribute('aria-valuemin', '0');
  share.setAttribute('aria-valuemax', '100');

  const button = make('button', 'display:block;position:absolute;inset:0;border-radius:inherit;cursor:pointer;touch-action:manipulation;-webkit-tap-highlight-color:transparent;transition:background-color .13s ease-out');
  button.type = 'button';
  button.setAttribute('aria-controls', panel.id);
  const island = make('div', 'display:block;position:absolute;top:0;inset-inline:0;margin-inline:auto;overflow:hidden;background:#000;box-shadow:inset 0 0 0 1px rgb(255 255 255 / .12);user-select:none;-webkit-user-select:none;forced-color-adjust:none', button, closed, panel, share);
  // Only its width is looked at: the height of the place is set from here.
  const gauge = make('div', 'display:block;height:0;width:100%');
  const root = make('div', `display:block;position:relative;width:${OPEN + 2 * AIR}px;max-width:100%;margin-inline:auto;pointer-events:none`, gauge, island);
  island.style.pointerEvents = 'auto';

  const wide = moving(0.1), tall = moving(0.1), part = moving(0.0005);
  /** The open island, once measured. */
  let size = { wide: 0, tall: TALL };
  let over = false, held = false;
  let frame = 0;
  let seen = true;
  let gone = false;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');
  const still = () => less.matches || options.duration === 0 || !seen || doc.hidden;

  /** Everything follows the island's own spring: what it says closed leaves in the first third, and then the rest comes. */
  function place(now: number) {
    const w = wide.at(now), h = tall.at(now), p = Math.min(1, Math.max(0, part.at(now)));
    const open = size.tall > TALL ? Math.min(1, Math.max(0, (h - TALL) / (size.tall - TALL))) : +options.expanded;
    Object.assign(island.style, { width: `${Math.max(0, w)}px`, height: `${h}px`, borderRadius: `${Math.min(options.radius, h / 2)}px` });
    const before = 1 - fade(open / 0.32), after = fade((open - 0.34) / 0.6);
    closed.style.opacity = String(before);
    closed.style.visibility = before ? 'visible' : 'hidden';
    panel.style.opacity = String(after);
    panel.style.visibility = after ? 'visible' : 'hidden';
    panel.style.transform = `translateY(${(1 - after) * 5}px)`;
    share.style.insetInlineEnd = `${mix(INSET, PAD, open)}px`;
    share.style.top = `${mix((TALL - LINE) / 2, TOP, open)}px`;

    // The last step turns the ring and the bar green, and draws the tick.
    const done = fade((p - 0.99) / 0.01), paint = done ? `color-mix(in srgb, ${GREEN} ${done * 100}%, #fff)` : '#fff';
    share.textContent = `${Math.round(p * 100)}%`;
    arc.style.stroke = paint;
    arc.style.strokeDasharray = `${p} 2`;
    // A round end would show as a dot with nothing done.
    arc.style.visibility = tick.style.visibility = 'inherit';
    if (p < 0.002) arc.style.visibility = 'hidden';
    if (!done) tick.style.visibility = 'hidden';
    tick.style.strokeDasharray = `${done} 2`;
    fill.style.background = paint;
    fill.style.width = p < 0.002 ? '0' : `max(6px, ${p * 100}%)`;
  }

  function step() {
    place(view.performance.now());
    frame = wide.moves() || tall.moves() || part.moves() ? view.requestAnimationFrame(step) : 0;
  }

  /** Sends the island and the progress to where the options say, from wherever they are. */
  function aim(now = view.performance.now()) {
    const { expanded, progress, duration } = options;
    const room = gauge.clientWidth - 2 * AIR;
    const w = Math.max(0, Math.min(expanded ? OPEN : CLOSED, room)), h = expanded ? size.tall : TALL;
    const bigger = w * h >= wide.goal() * tall.goal();
    const long = still() ? 0 : (duration / 1000) * (bigger ? 1 : SOONER), damping = bigger ? LIFE : 1;
    wide.to(w, long, damping, now);
    tall.to(h, long, damping, now);
    // Only what is done says 100.
    part.to(progress === 100 ? 1 : Math.min(0.99, progress / 100), still() ? 0 : (duration / 1000) * GLIDE, 1, now);
    view.cancelAnimationFrame(frame);
    step();
  }

  /** The open shape is laid out at its full width all the time, so its words never break while it opens. */
  function measure() {
    const was = size;
    const room = Math.max(0, Math.min(OPEN, gauge.clientWidth - 2 * AIR));
    panel.style.width = `${room}px`;
    size = { wide: room, tall: Math.max(TALL, panel.offsetHeight) };
    root.style.height = `${size.tall}px`;
    return was.wide !== size.wide || was.tall !== size.tall;
  }
  /** Its place changed: it takes the new size at once, as there is no way to walk from the old one. */
  function resized() {
    if (!measure()) return;
    const now = view.performance.now();
    wide.to(Math.max(0, Math.min(options.expanded ? OPEN : CLOSED, gauge.clientWidth - 2 * AIR)), 0, 1, now);
    tall.to(options.expanded ? size.tall : TALL, 0, 1, now);
    aim(now);
  }

  function draw() {
    const { label, expanded, progress } = options;
    const done = progress === 100, told = Math.round(done ? 100 : Math.min(99, progress));
    brief.textContent = title.textContent = label;
    title.style.display = label ? '-webkit-box' : 'none';
    state.textContent = done ? 'Done' : progress > 0 ? 'Working' : 'Starting';
    // Without words it still needs a name for who reads the screen.
    button.setAttribute('aria-label', label || 'Task');
    button.setAttribute('aria-expanded', String(expanded));
    share.setAttribute('aria-label', label || 'Task');
    share.setAttribute('aria-valuenow', String(told));
    share.setAttribute('aria-valuetext', `${told}%, ${state.textContent}`);
  }

  function apply(next: Partial<Options>) {
    options = merge(options, next);
    draw();
    measure();
    aim();
  }

  function turn(expanded: boolean) {
    apply({ expanded });
    root.dispatchEvent(new CustomEvent<boolean>('change', { bubbles: true, composed: true, detail: expanded }));
  }
  const click = () => turn(!options.expanded);
  const light = () => { button.style.backgroundColor = ink(held ? 0.16 : over ? 0.1 : 0); };
  const ring = () => {
    island.style.outline = button.matches(':focus-visible') ? '2px solid currentColor' : 'none';
    island.style.outlineOffset = '3px';
  };
  function key(event: KeyboardEvent) {
    ring();
    if (event.key !== 'Escape' || !options.expanded) return;
    // It closes this and not also the dialog it may be in.
    event.preventDefault();
    event.stopPropagation();
    turn(false);
  }
  const blur = () => { island.style.outline = 'none'; held = false; light(); };
  const enter = (event: PointerEvent) => { over = event.pointerType !== 'touch'; light(); };
  const leave = () => { over = held = false; light(); };
  const down = (event: PointerEvent) => { held = event.button === 0; light(); };
  const up = () => { held = false; light(); };
  const rest = () => { if (frame && still()) aim(); };

  const heard: [string, (event: any) => void][] = [
    ['click', click], ['keydown', key], ['focus', ring], ['blur', blur],
    ['pointerenter', enter], ['pointerleave', leave], ['pointerdown', down], ['pointerup', up], ['pointercancel', up], ['contextmenu', up],
  ];
  for (const [name, does] of heard) button.addEventListener(name, does);
  less.addEventListener('change', rest);
  doc.addEventListener('visibilitychange', rest);

  draw();
  host.append(root);
  measure();
  // It is there from the first frame, without arriving.
  const now = view.performance.now(), set = (what: ReturnType<typeof moving>, value: number) => what.to(value, 0, 1, now);
  set(wide, Math.max(0, Math.min(options.expanded ? OPEN : CLOSED, gauge.clientWidth - 2 * AIR)));
  set(tall, options.expanded ? size.tall : TALL);
  set(part, options.progress === 100 ? 1 : Math.min(0.99, options.progress / 100));
  step();

  const watch = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver((entries) => {
    seen = entries[entries.length - 1]?.isIntersecting ?? seen;
    rest();
  });
  watch?.observe(root);
  // The panel too: its type can arrive late.
  const sizes = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(resized);
  sizes?.observe(gauge);
  sizes?.observe(panel);

  return {
    update(next: Partial<Options>) {
      if (!gone) apply(next);
    },
    destroy() {
      if (gone) return;
      gone = true;
      view.cancelAnimationFrame(frame);
      watch?.disconnect();
      sizes?.disconnect();
      less.removeEventListener('change', rest);
      doc.removeEventListener('visibilitychange', rest);
      for (const [name, does] of heard) button.removeEventListener(name, does);
      root.remove();
    },
  };
}
