// The web twin of the menu in crates/ui, to pick one of three: the card grows out of its button and goes back to it, its rows
// arrive one behind the other and one light follows the pointer and the arrows. It opens in the top layer, so no card cuts it.
// It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  /** The chosen row: 0, 1 or 2. */
  selected: number;
  /** 0 to 22px for the corners of the card and its button. */
  radius: number;
  /** 0 to 600ms for the card to come out; 260 is the pace of the app. */
  duration: number;
  first: string;
  second: string;
  third: string;
};

export const defaults: Options = { selected: 0, radius: 14, duration: 260, first: 'Newest first', second: 'Oldest first', third: 'By name' };

/** Around the rows, between the card and its button, and from the edges of the window: the numbers of the app. */
const PAD = 5, GAP = 6, EDGE = 6;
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

const tone = (share: number) => `color-mix(in srgb, currentColor ${share}%, transparent)`;
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

/** cubic-bezier(0, 0, .58, 1), the ease out of the app. */
function easeOut(t: number) {
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  let low = 0, high = 1;
  for (let i = 0; i < 24; i++) {
    const s = (low + high) / 2;
    if (1.74 * (1 - s) * s * s + s * s * s < t) low = s; else high = s;
  }
  return 3 * (1 - low) * low * low + low * low * low;
}

/** A spring with a bounce of 0.2 that leaves from rest: where it is after `time` seconds. */
function spring(from: number, goal: number, time: number, response: number) {
  const zeta = 0.8, turn = (2 * Math.PI) / response, beat = turn * Math.sqrt(1 - zeta * zeta);
  const a = from - goal, b = (zeta * turn * a) / beat;
  return goal + Math.exp(-zeta * turn * time) * (a * Math.cos(beat * time) + b * Math.sin(beat * time));
}

/** Without accents or capitals, to type a name and find it. */
const plain = (text: string) => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');
  const coarse = view.matchMedia('(pointer: coarse)');
  const id = 'bruh-menu-' + Math.random().toString(36).slice(2, 8);

  // `all: unset` keeps the page's own rules out and still inherits ink, type and colour scheme.
  const make = <K extends keyof HTMLElementTagNameMap>(tag: K, style: string) => {
    const element = doc.createElement(tag);
    element.style.cssText = 'all:unset;box-sizing:border-box;' + style;
    return element;
  };
  const sign = (path: string, size: number) => {
    const svg = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 16 16');
    svg.setAttribute('aria-hidden', 'true');
    svg.style.cssText = `display:block;flex:none;width:${size}px;height:${size}px;fill:none;stroke:currentColor;stroke-width:1.6;stroke-linecap:round;stroke-linejoin:round`;
    const line = doc.createElementNS('http://www.w3.org/2000/svg', 'path');
    line.setAttribute('d', path);
    svg.append(line);
    return svg;
  };

  const root = make('div', 'display:flex;justify-content:center;width:100%;min-width:0;text-align:start');
  const button = make('button', 'display:inline-flex;align-items:center;gap:6px;max-width:100%;min-width:0;padding:0 10px 0 14px;cursor:pointer;'
    + `font-size:13px;font-weight:500;line-height:16px;border:1px solid ${tone(11)};background:${tone(6)};`
    + 'user-select:none;-webkit-user-select:none;touch-action:manipulation;-webkit-tap-highlight-color:transparent');
  button.type = 'button';
  button.id = id + '-button';
  button.setAttribute('aria-haspopup', 'menu');
  button.setAttribute('aria-expanded', 'false');
  button.setAttribute('aria-controls', id);
  const chosen = make('span', 'display:block;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis');
  button.append(chosen, sign('M4 6.25 8 10.25l4-4', 14));

  // Its ground is the only opaque thing: the card floats over whatever is behind.
  const card = make('div', 'display:none;flex-direction:column;position:fixed;z-index:2147483647;overflow:hidden;width:max-content;'
    + 'min-width:150px;max-width:min(340px, calc(100vw - 12px));background:Canvas;background:light-dark(#fff, #232526);'
    + 'box-shadow:0 4px 14px rgb(0 0 0 / .18), 0 1px 3px rgb(0 0 0 / .1)');
  card.setAttribute('popover', 'manual');
  const list = make('div', `display:block;position:relative;flex:1 1 auto;min-height:0;padding:${PAD}px 0;overflow:hidden auto;overscroll-behavior:contain`);
  list.id = id;
  list.tabIndex = -1;
  list.setAttribute('role', 'menu');
  list.setAttribute('aria-labelledby', button.id);
  // The border of the light only shows where the system takes backgrounds away.
  const light = make('span', `position:absolute;left:${PAD}px;right:${PAD}px;top:0;opacity:0;border:1px solid transparent;pointer-events:none;background:${tone(10)}`);
  light.setAttribute('aria-hidden', 'true');
  list.append(light);
  const rows = [0, 1, 2].map(() => {
    const row = make('button', 'display:flex;position:relative;align-items:center;gap:8px;width:100%;padding:0 12px;cursor:pointer;'
      + 'font-size:13px;line-height:16px;user-select:none;-webkit-user-select:none;touch-action:manipulation;-webkit-tap-highlight-color:transparent');
    row.type = 'button';
    row.tabIndex = -1;
    row.setAttribute('role', 'menuitemradio');
    const words = make('span', 'display:block;flex:1 1 auto;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;padding-inline-end:6px');
    const check = sign('M3 8.5l3.25 3.25L13 4.75', 16);
    row.append(words, check);
    list.append(row);
    return { row, words, check };
  });
  // The edge is drawn over the rows, as the app does: it takes no width from them.
  const edge = make('span', `position:absolute;inset:0;border:1px solid ${tone(11)};pointer-events:none`);
  edge.setAttribute('aria-hidden', 'true');
  card.append(list, edge);
  root.append(button, card);

  let open = false;
  /** The row that is lit, or -1. */
  let hot = -1;
  let up = true;
  let frame = 0;
  /** How big the card is (1 at rest) and how much of it is seen. */
  let size = 0.86, shade = 0;
  let gone = false;
  let typed = '';
  let typedAt = 0;

  const names = () => [options.first, options.second, options.third];
  /** How the times of the app stretch with the duration asked for. */
  const pace = () => options.duration / 260;

  function glow(i: number) {
    if (i === hot) return;
    const was = hot;
    hot = i;
    const moves = !less.matches && options.duration > 0;
    // It glides from one row to the next, but shows up where it is first needed.
    light.style.transition = !moves ? 'none'
      : `opacity .13s ease-out${was >= 0 && i >= 0 ? `, transform ${options.duration}ms cubic-bezier(.3,1.2,.4,1)` : ''}`;
    light.style.opacity = i < 0 ? '0' : '1';
    if (i < 0) return;
    const row = rows[i].row;
    light.style.height = `${row.offsetHeight}px`;
    light.style.transform = `translateY(${row.offsetTop}px)`;
  }

  function go(i: number) {
    glow(i);
    rows[i].row.focus({ preventScroll: true });
    const { offsetTop: top, offsetHeight: height } = rows[i].row;
    if (top - PAD < list.scrollTop) list.scrollTop = top - PAD;
    else if (top + height + PAD > list.scrollTop + list.clientHeight) list.scrollTop = top + height + PAD - list.clientHeight;
  }

  /** Above the button when there is room, else below; over it only when neither side holds it and the window does. */
  function seat() {
    const by = button.getBoundingClientRect();
    const width = doc.documentElement.clientWidth, height = doc.documentElement.clientHeight;
    card.style.maxHeight = 'none';
    const wide = card.offsetWidth, whole = list.scrollHeight;
    const above = by.top - GAP - EDGE, below = height - by.bottom - GAP - EDGE;
    up = above >= whole || above > below;
    const room = up ? above : below;
    const tall = room < whole && whole <= height - 2 * EDGE ? whole : Math.min(whole, Math.max(0, room));
    const top = up ? Math.max(EDGE, by.top - GAP - tall) : Math.min(height - EDGE - tall, by.bottom + GAP);
    const left = Math.max(EDGE, Math.min(by.left, width - EDGE - wide));
    card.style.maxHeight = `${tall}px`;
    card.style.left = `${left}px`;
    card.style.top = `${top}px`;
    // Out of the middle of its button, wherever the edge of the window has pushed it.
    const from = Math.min(1, Math.max(0, (by.left + by.width / 2 - left) / Math.max(1, wide)));
    card.style.transformOrigin = `${from * 100}% ${up ? 100 : 0}%`;
  }

  function pose(scale: number, opacity: number) {
    size = scale;
    shade = opacity;
    card.style.transform = scale === 1 ? 'none' : `scale(${scale})`;
    card.style.opacity = String(opacity);
  }

  function stop() {
    view.cancelAnimationFrame(frame);
    frame = 0;
  }

  /** Puts the card where its way ends. */
  function settle() {
    stop();
    for (const { row } of rows) {
      row.style.transform = 'none';
      row.style.opacity = '1';
    }
    if (open) return pose(1, 1);
    pose(0.86, 0);
    if (typeof card.hidePopover === 'function') {
      try { card.hidePopover(); } catch { /* It was not showing. */ }
    }
    card.style.display = 'none';
  }

  /** From wherever it is now: coming out and going back can cut each other short. */
  function play() {
    stop();
    const start = view.performance.now(), from = size, seen = shade, coming = open, k = pace(), reduced = less.matches;
    if (options.duration === 0 || doc.hidden) return settle();
    function step() {
      const time = Math.max(0, view.performance.now() - start) / 1000;
      // With reduced motion it only fades, and quickly, as in the app.
      if (time >= (reduced ? 0.12 : (coming ? 0.45 : 0.2) * k)) return settle();
      if (!coming) {
        const left = easeOut(time / (reduced ? 0.12 : 0.2 * k));
        pose(reduced ? from : mix(from, 0.95, left), mix(seen, 0, left));
      } else if (reduced) pose(1, mix(seen, 1, easeOut(time / 0.12)));
      else {
        pose(spring(from, 1, time, 0.3 * k), mix(seen, 1, easeOut(time / (0.14 * k))));
        rows.forEach(({ row }, i) => {
          // The row next to the button is the first to arrive.
          const order = up ? rows.length - 1 - i : i;
          const there = easeOut((time - Math.min(order * 0.014, 0.11) * k) / (0.18 * k));
          row.style.transform = `translateY(${(1 - there) * (up ? 9 : -9)}px)`;
          row.style.opacity = String(there);
        });
      }
      frame = view.requestAnimationFrame(step);
    }
    step();
  }

  const outside = (event: Event) => {
    const path = event.composedPath();
    if (!path.includes(card) && !path.includes(button)) close(false);
  };
  const follow = (event: Event) => {
    if (event.target === list) return;
    const by = button.getBoundingClientRect();
    if (by.bottom < 0 || by.top > doc.documentElement.clientHeight) close(false);
    else seat();
  };
  function listen(on: boolean) {
    const act = on ? 'addEventListener' : 'removeEventListener';
    doc[act]('pointerdown', outside, true);
    doc[act]('scroll', follow, true);
    view[act]('resize', follow);
  }

  /** `at` is the row the keyboard starts on; with none, as after a click, no row is lit yet. */
  function show(at: number) {
    if (gone || !root.isConnected) return;
    if (!open) {
      open = true;
      card.style.display = 'flex';
      card.style.pointerEvents = 'auto';
      card.inert = false;
      if (typeof card.showPopover === 'function') {
        try { card.showPopover(); } catch { /* Already in the top layer, on its way back. */ }
      }
      button.setAttribute('aria-expanded', 'true');
      glow(-1);
      list.scrollTop = 0;
      seat();
      listen(true);
      play();
    }
    if (at < 0) list.focus({ preventScroll: true });
    else go(at);
  }

  function close(back: boolean, now = false) {
    if (!open) {
      if (now) settle();
      return;
    }
    open = false;
    typed = '';
    button.setAttribute('aria-expanded', 'false');
    listen(false);
    if (back) button.focus({ preventScroll: true });
    card.style.pointerEvents = 'none';
    card.inert = true;
    glow(-1);
    if (now) settle(); else play();
  }

  function draw() {
    const all = names(), height = coarse.matches ? '40px' : '28px';
    chosen.textContent = all[options.selected] || `${ORDER[options.selected]} option`;
    button.style.height = coarse.matches ? '44px' : '32px';
    button.style.borderRadius = `${options.radius}px`;
    card.style.borderRadius = edge.style.borderRadius = `${options.radius}px`;
    light.style.borderRadius = `${Math.max(0, options.radius - PAD)}px`;
    rows.forEach(({ row, words, check }, i) => {
      const on = i === options.selected;
      words.textContent = row.title = all[i];
      // A row with no words still needs a name for who reads the screen.
      if (all[i].trim()) row.removeAttribute('aria-label'); else row.setAttribute('aria-label', `${ORDER[i]} option`);
      row.style.height = height;
      row.style.borderRadius = light.style.borderRadius;
      row.style.fontWeight = on ? '600' : '400';
      row.setAttribute('aria-checked', String(on));
      check.style.visibility = on ? 'visible' : 'hidden';
    });
  }

  function apply(next: Partial<Options>) {
    options = merge(options, next);
    draw();
    if (!open) return;
    seat();
    const i = hot;
    hot = -1;
    if (i >= 0) glow(i);
  }

  /** Every pick is told, also of the one that was already chosen: in a menu a pick is an order. */
  function pick(i: number) {
    if (!open || gone) return;
    apply({ selected: i });
    close(true);
    root.dispatchEvent(new CustomEvent<number>('change', { bubbles: true, composed: true, detail: i }));
  }

  const index = (target: EventTarget | null) => rows.findIndex((r) => r.row === target || r.row.contains(target as Node));

  function click(event: MouseEvent) {
    if (button.contains(event.target as Node)) {
      // `detail` is 0 when Enter or Space did it.
      if (open) close(true); else show(event.detail ? -1 : options.selected);
    } else if (index(event.target) >= 0) pick(index(event.target));
  }

  function point(event: PointerEvent) {
    const i = index(event.target);
    if (open && i >= 0 && i !== hot) go(i);
  }
  function leave(event: PointerEvent) {
    if (!open || event.pointerType !== 'mouse') return;
    glow(-1);
    list.focus({ preventScroll: true });
  }

  function key(event: KeyboardEvent) {
    if (['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) return;
    // Any other command closes it and goes on its way.
    if (event.altKey || event.ctrlKey || event.metaKey) return close(false);
    if (!open) {
      if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
      event.preventDefault();
      return show(event.key === 'ArrowDown' ? 0 : rows.length - 1);
    }
    // Tab goes on from the button.
    if (event.key === 'Tab') return close(true);
    const recent = typed !== '' && view.performance.now() - typedAt < 800;
    const count = rows.length;
    // What was typed a while ago is forgotten, and Space presses again.
    if (!recent) typed = '';
    if (event.key === 'Escape') close(true);
    else if (event.key === 'ArrowDown') go(hot < 0 ? 0 : (hot + 1) % count);
    else if (event.key === 'ArrowUp') go(hot < 0 ? count - 1 : (hot + count - 1) % count);
    else if (event.key === 'Home') go(0);
    else if (event.key === 'End') go(count - 1);
    // A space may be part of the name being typed; else Enter and Space press the row, as any button.
    else if ((event.key === 'Enter' || event.key === ' ') && !(event.key === ' ' && recent)) {
      if (index(event.target) >= 0) return;
      if (hot >= 0) pick(hot);
    } else if (event.key.length === 1) {
      typed += event.key;
      typedAt = view.performance.now();
      const i = names().findIndex((name) => plain(name).startsWith(plain(typed)));
      if (i >= 0) go(i);
    } else return;
    event.preventDefault();
    // A dialog around it must not close with the same Escape.
    event.stopPropagation();
  }

  // Firefox presses a button when Space comes up, also one that was part of a name.
  const raise = (event: KeyboardEvent) => { if (event.key === ' ' && typed.includes(' ')) event.preventDefault(); };

  function ring(event: FocusEvent) {
    const target = event.target as HTMLElement;
    if (target === list) return;
    target.style.outline = target.matches(':focus-visible') ? '2px solid currentColor' : 'none';
    target.style.outlineOffset = target === button ? '3px' : '-4px';
  }
  function unring(event: FocusEvent) {
    (event.target as HTMLElement).style.outline = 'none';
    if (event.relatedTarget && !root.contains(event.relatedTarget as Node)) close(false);
  }

  const hide = () => { if (doc.hidden) close(false, true); };
  const restyle = () => {
    apply({});
    if (frame) settle();
  };

  root.addEventListener('click', click);
  root.addEventListener('keydown', key);
  root.addEventListener('keyup', raise);
  root.addEventListener('focusin', ring);
  root.addEventListener('focusout', unring);
  list.addEventListener('pointermove', point);
  list.addEventListener('pointerdown', point);
  list.addEventListener('pointerleave', leave);
  less.addEventListener('change', restyle);
  coarse.addEventListener('change', restyle);
  doc.addEventListener('visibilitychange', hide);

  draw();
  host.append(root);
  // Out of sight it goes at once: nothing is drawn where nobody looks.
  const watch = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver((entries) => {
    if (entries[entries.length - 1]?.isIntersecting === false) close(false, true);
  });
  watch?.observe(button);

  return {
    update(next: Partial<Options>) {
      if (!gone) apply(next);
    },
    destroy() {
      if (gone) return;
      close(false, true);
      gone = true;
      stop();
      watch?.disconnect();
      less.removeEventListener('change', restyle);
      coarse.removeEventListener('change', restyle);
      doc.removeEventListener('visibilitychange', hide);
      root.removeEventListener('click', click);
      root.removeEventListener('keydown', key);
      root.removeEventListener('keyup', raise);
      root.removeEventListener('focusin', ring);
      root.removeEventListener('focusout', unring);
      list.removeEventListener('pointermove', point);
      list.removeEventListener('pointerdown', point);
      list.removeEventListener('pointerleave', leave);
      root.remove();
    },
  };
}
