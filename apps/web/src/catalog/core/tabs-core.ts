// The web twin of the tabs in crates/ui: a strip of views with a drop that travels to the chosen one. It is clicked, dragged
// across or walked with the arrows. It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  /** The chosen view: 0, 1 or 2. */
  selected: number;
  /** 0 to 22px for the corners of the strip. */
  radius: number;
  /** 0 to 600ms for the drop to get there. */
  duration: number;
  first: string;
  second: string;
  third: string;
};

export const defaults: Options = { selected: 0, radius: 17, duration: 260, first: 'Overview', second: 'Activity', third: 'Files' };

/** Between the edge of the strip and the drop. */
const AIR = 2.5;
const ORDER = ['First', 'Second', 'Third'];

const within = (value: number | undefined, low: number, high: number, kept: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : kept;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    selected: Math.round(within(next.selected, 0, 2, kept.selected)),
    radius: within(next.radius, 0, 22, kept.radius),
    duration: within(next.duration, 0, 600, kept.duration),
    first: String(next.first ?? kept.first),
    second: String(next.second ?? kept.second),
    third: String(next.third ?? kept.third),
  };
}

/** Ink let through, more of it on dark paper. Engines without light-dark() keep the first one. */
const ink = (light: number, dark: number) => {
  const mix = (share: number) => `color-mix(in srgb, currentColor ${share}%, transparent)`;
  return `background:${mix(light)};background:light-dark(${mix(light)}, ${mix(dark)})`;
};

/** The spring of SwiftUI with a bounce of 0.18, as in the app: where it is `time` seconds after leaving. */
function spring(from: number, speed: number, goal: number, time: number, response: number) {
  const zeta = 0.82, turn = (2 * Math.PI) / response, beat = turn * Math.sqrt(1 - zeta * zeta);
  const a = from - goal, b = (speed + zeta * turn * a) / beat;
  const fade = Math.exp(-zeta * turn * time), cos = Math.cos(beat * time), sin = Math.sin(beat * time);
  return {
    at: goal + fade * (a * cos + b * sin),
    speed: fade * ((b * beat - zeta * turn * a) * cos - (a * beat + zeta * turn * b) * sin),
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');
  const coarse = view.matchMedia('(pointer: coarse)');
  const id = 'bruh-tabs-' + Math.random().toString(36).slice(2, 8);

  // `all: unset` keeps the page's own rules out and still inherits ink, type and colour scheme.
  const make = <K extends keyof HTMLElementTagNameMap>(tag: K, style: string) => {
    const element = doc.createElement(tag);
    element.style.cssText = 'all:unset;box-sizing:border-box;' + style;
    return element;
  };

  const root = make('div', 'display:block;width:100%;max-width:360px;min-width:0;margin-inline:auto;padding-inline:16px;text-align:start');
  const strip = make('div', `display:flex;position:relative;padding:${AIR}px;touch-action:pan-y;user-select:none;-webkit-user-select:none;`
    + 'border:1px solid color-mix(in srgb, currentColor 7.5%, transparent);' + ink(7.5, 9.7));
  strip.setAttribute('role', 'tablist');
  // The border only shows where the system takes backgrounds away.
  const drop = make('span', `position:absolute;left:0;top:${AIR}px;width:0;border:1px solid transparent;pointer-events:none;` + ink(10.5, 16.1));
  drop.setAttribute('aria-hidden', 'true');
  strip.append(drop);

  const views = [0, 1, 2].map((i) => {
    const tab = make('button', 'display:flex;flex:1 1 0;min-width:0;position:relative;align-items:center;justify-content:center;'
      + 'padding:0 8px;cursor:pointer;font-size:12px;line-height:16px;-webkit-tap-highlight-color:transparent');
    tab.type = 'button';
    tab.id = `${id}-tab-${i}`;
    tab.setAttribute('role', 'tab');
    tab.setAttribute('aria-controls', `${id}-panel-${i}`);
    const words = make('span', 'display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;min-width:0');
    tab.append(words);
    strip.append(tab);

    const panel = make('div', 'padding:12px 8px 4px;text-align:center;overflow-wrap:anywhere');
    panel.id = `${id}-panel-${i}`;
    panel.tabIndex = 0;
    panel.setAttribute('role', 'tabpanel');
    panel.setAttribute('aria-labelledby', tab.id);
    const title = make('strong', 'display:block;font-size:14px;font-weight:600;line-height:20px');
    const text = make('span', 'display:block;font-size:12px;line-height:18px;opacity:.7');
    text.textContent = `${ORDER[i]} of three views.`;
    panel.append(title, text);
    return { tab, words, panel, title };
  });
  root.append(strip, ...views.map((v) => v.panel));

  // The drop: its left edge and its width, each on its own spring.
  let shown = { x: 0, w: 0 };
  let from = { x: 0, w: 0, vx: 0, vw: 0, time: 0 };
  let frame = 0;
  let wide = -1;
  let over = -1;
  let seen = typeof IntersectionObserver === 'undefined';
  let gone = false;
  let down: { id: number; x: number } | null = null;
  let dragged = false;

  const goal = () => {
    const tab = views[options.selected].tab;
    return { x: tab.offsetLeft, w: tab.offsetWidth };
  };

  function place(x: number, w: number) {
    shown = { x, w };
    drop.style.transform = `translateX(${x}px)`;
    drop.style.width = `${w}px`;
    drop.style.visibility = w > 0 ? 'visible' : 'hidden';
  }

  function sample(now: number) {
    const to = goal(), time = Math.max(0, now - from.time) / 1000;
    // 260ms is the spring of the app, which answers in 0.2s.
    const response = Math.max(1, options.duration) / 1300;
    const x = spring(from.x, from.vx, to.x, time, response), w = spring(from.w, from.vw, to.w, time, response);
    const there = Math.abs(x.at - to.x) < 0.1 && Math.abs(w.at - to.w) < 0.1 && Math.abs(x.speed) < 2 && Math.abs(w.speed) < 2;
    return { x, w, there };
  }

  function stop() {
    view.cancelAnimationFrame(frame);
    frame = 0;
  }

  function jump() {
    stop();
    const to = goal();
    place(to.x, to.w);
  }

  const still = () => less.matches || options.duration === 0 || !seen || doc.hidden;

  function step() {
    const state = sample(view.performance.now());
    if (state.there) return jump();
    place(state.x.at, state.w.at);
    frame = view.requestAnimationFrame(step);
  }

  function labels() {
    views.forEach(({ tab, words }, i) => {
      const on = i === options.selected;
      tab.style.fontWeight = on ? '600' : '500';
      words.style.opacity = on ? '1' : over === i ? '.95' : '.65';
    });
  }

  function draw() {
    const names = [options.first, options.second, options.third];
    strip.style.borderRadius = `${options.radius}px`;
    drop.style.borderRadius = `${Math.max(0, options.radius - AIR)}px`;
    const height = coarse.matches ? '40px' : '26px';
    drop.style.height = height;
    views.forEach(({ tab, words, panel, title }, i) => {
      const on = i === options.selected;
      words.textContent = title.textContent = names[i];
      tab.title = names[i];
      // A tab with no words still needs a name for who reads the screen.
      if (names[i].trim()) tab.removeAttribute('aria-label'); else tab.setAttribute('aria-label', `${ORDER[i]} view`);
      tab.style.height = height;
      tab.style.borderRadius = drop.style.borderRadius;
      tab.tabIndex = on ? 0 : -1;
      tab.setAttribute('aria-selected', String(on));
      words.style.transition = less.matches ? 'none' : 'opacity .15s ease-out';
      panel.hidden = !on;
      panel.style.display = on ? 'block' : 'none';
      panel.style.borderRadius = `${options.radius}px`;
    });
    labels();
  }

  /** Applies new options, carrying on from wherever the drop is. */
  function apply(next: Partial<Options>) {
    const now = view.performance.now();
    // Read with the old goal and duration, before they change.
    const state = frame ? sample(now) : null;
    const was = options.selected;
    options = merge(options, next);
    draw();
    if (still()) return jump();
    if (was === options.selected && !state) return jump();
    from = { x: state?.x.at ?? shown.x, w: state?.w.at ?? shown.w, vx: state?.x.speed ?? 0, vw: state?.w.speed ?? 0, time: now };
    stop();
    frame = view.requestAnimationFrame(step);
  }

  /** Told only when it is another one. */
  function choose(i: number) {
    if (gone || i === options.selected) return;
    apply({ selected: i });
    root.dispatchEvent(new CustomEvent<number>('change', { bubbles: true, composed: true, detail: i }));
  }

  const index = (target: EventTarget | null) => views.findIndex((v) => v.tab === target || v.tab.contains(target as Node));

  function click(event: MouseEvent) {
    // The click that ends a drag belongs to the tab it began on.
    if (event.detail && dragged) return;
    const i = index(event.target);
    if (i >= 0) choose(i);
  }
  function press(event: PointerEvent) {
    if (event.button !== 0) return;
    down = { id: event.pointerId, x: event.clientX };
    dragged = false;
  }
  function move(event: PointerEvent) {
    // Six points across and the one under the pointer is taken.
    if (!down || down.id !== event.pointerId || !(event.buttons & 1) || Math.abs(event.clientX - down.x) < 6) return;
    dragged = true;
    const i = views.findIndex(({ tab }) => {
      const box = tab.getBoundingClientRect();
      return event.clientX >= box.left && event.clientX < box.right;
    });
    if (i >= 0) choose(i);
  }
  const lift = () => { down = null; };
  function hover(event: PointerEvent) {
    over = event.type === 'pointerleave' || event.pointerType !== 'mouse' ? -1 : index(event.target);
    labels();
  }

  function key(event: KeyboardEvent) {
    const at = index(event.target);
    if (at < 0 || event.altKey || event.ctrlKey || event.metaKey) return;
    const forward = view.getComputedStyle(strip).direction === 'rtl' ? 'ArrowLeft' : 'ArrowRight';
    const back = forward === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
    const to = event.key === forward ? (at + 1) % 3 : event.key === back ? (at + 2) % 3
      : event.key === 'Home' ? 0 : event.key === 'End' ? 2 : -1;
    if (to < 0) return;
    event.preventDefault();
    views[to].tab.focus();
    choose(to);
  }

  function ring(event: FocusEvent) {
    const target = event.target as HTMLElement;
    target.style.outline = target.matches(':focus-visible') ? '2px solid currentColor' : 'none';
    target.style.outlineOffset = '-2px';
  }
  const unring = (event: FocusEvent) => { (event.target as HTMLElement).style.outline = 'none'; };

  const rest = () => { if (frame && still()) jump(); };
  const restyle = () => { draw(); jump(); };

  strip.addEventListener('click', click);
  strip.addEventListener('pointerdown', press);
  strip.addEventListener('pointermove', move);
  strip.addEventListener('pointerup', lift);
  strip.addEventListener('pointercancel', lift);
  strip.addEventListener('pointerover', hover);
  strip.addEventListener('pointerleave', hover);
  strip.addEventListener('keydown', key);
  root.addEventListener('focusin', ring);
  root.addEventListener('focusout', unring);
  less.addEventListener('change', restyle);
  coarse.addEventListener('change', restyle);
  doc.addEventListener('visibilitychange', rest);

  host.append(root);
  draw();
  jump();

  const watch = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver((entries) => {
    seen = entries[entries.length - 1]?.isIntersecting ?? seen;
    rest();
  });
  watch?.observe(root);
  // Only a new width moves the drop at once: a panel of another height must not cut its way short.
  const sizes = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => {
    if (strip.offsetWidth === wide) return;
    wide = strip.offsetWidth;
    jump();
  });
  sizes?.observe(strip);

  return {
    update(next: Partial<Options>) {
      if (!gone) apply(next);
    },
    destroy() {
      if (gone) return;
      gone = true;
      stop();
      watch?.disconnect();
      sizes?.disconnect();
      less.removeEventListener('change', restyle);
      coarse.removeEventListener('change', restyle);
      doc.removeEventListener('visibilitychange', rest);
      strip.removeEventListener('click', click);
      strip.removeEventListener('pointerdown', press);
      strip.removeEventListener('pointermove', move);
      strip.removeEventListener('pointerup', lift);
      strip.removeEventListener('pointercancel', lift);
      strip.removeEventListener('pointerover', hover);
      strip.removeEventListener('pointerleave', hover);
      strip.removeEventListener('keydown', key);
      root.removeEventListener('focusin', ring);
      root.removeEventListener('focusout', unring);
      root.remove();
    },
  };
}
