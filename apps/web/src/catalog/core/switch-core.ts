// The web twin of `Switch` in crates/ui: the wide white knob of the Mac, moved by the `lift` spring of motion.rs.
// It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  label: string;
  checked: boolean;
  color: string;
  /** 0.8 to 1.6; at 1 the track is 62px wide. */
  scale: number;
  /** 0 to 24px before scaling; the knob follows it inside. */
  radius: number;
  /** 0 to 700ms; 0 does not move. */
  duration: number;
  /** 0 to 60: how far past its place the knob goes, in percent. */
  bounce: number;
};

export const defaults: Options = { label: 'Notifications', checked: true, color: '#23845b', scale: 1, radius: 14, duration: 340, bounce: 45 };

/** `Shape::MAC`, 44 by 20 with a knob of 24, made larger for a finger. */
const WIDE = 61.6, TALL = 28, KNOB = 33.6, AIR = 2.8, WAY = WIDE - KNOB - 2 * AIR;
const within = (value: number | undefined, low: number, high: number, kept: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : kept;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    label: next.label ?? kept.label,
    checked: next.checked ?? kept.checked,
    color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color,
    scale: within(next.scale, 0.8, 1.6, kept.scale),
    radius: within(next.radius, 0, 24, kept.radius),
    duration: within(next.duration, 0, 700, kept.duration),
    bounce: within(next.bounce, 0, 60, kept.bounce),
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;

  // `all: unset` keeps the page's own rules for buttons and spans out, and still inherits ink, type and colour scheme.
  const button = doc.createElement('button'), track = doc.createElement('span'), knob = doc.createElement('span'), words = doc.createElement('span');
  button.type = 'button';
  button.setAttribute('role', 'switch');
  button.style.cssText = 'all:unset;box-sizing:border-box;display:inline-flex;align-items:center;max-width:100%;min-width:44px;min-height:44px;border-radius:8px;cursor:pointer;touch-action:manipulation;user-select:none;-webkit-user-select:none;-webkit-tap-highlight-color:transparent';
  track.setAttribute('aria-hidden', 'true');
  track.style.cssText = 'all:unset;display:block;position:relative;flex:none;forced-color-adjust:none';
  knob.style.cssText = 'all:unset;display:block;position:absolute;left:0;background:#fff;box-shadow:0 1px 3px rgb(0 0 0 / .28),0 0 0 .5px rgb(0 0 0 / .08)';
  words.style.cssText = 'all:unset;min-width:0;overflow-wrap:anywhere';
  track.append(knob);
  button.append(track, words);

  // The knob goes from 0 (off) to 1 (on). The spring is solved from its last state, so a new goal half way keeps its speed.
  const goalOf = () => (options.checked ? 1 : 0);
  let goal = goalOf();
  let from = { at: goal, speed: 0, time: 0 };
  let shown = goal;
  let frame = 0;
  let seen = true;
  let gone = false;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');

  function sample(now: number) {
    // With no bounce at all it would never cross its place, which this formula needs.
    const damping = Math.min(0.999, 1 - options.bounce / 100);
    const turn = (2 * Math.PI) / (options.duration / 1000), swing = turn * Math.sqrt(1 - damping * damping);
    const t = Math.max(0, now - from.time) / 1000, a = from.at - goal, b = (from.speed + damping * turn * a) / swing;
    const fade = Math.exp(-damping * turn * t), cos = Math.cos(swing * t), sin = Math.sin(swing * t);
    return {
      at: goal + fade * (a * cos + b * sin),
      speed: fade * ((b * swing - damping * turn * a) * cos - (a * swing + damping * turn * b) * sin),
    };
  }

  function place(at: number) {
    shown = at;
    const s = options.scale;
    knob.style.transform = `translateX(${(AIR + WAY * at) * s}px)`;
    const share = Math.min(1, Math.max(0, at)) * 100;
    track.style.background = `color-mix(in srgb, ${options.color} ${share}%, color-mix(in srgb, currentColor 22%, transparent))`;
  }

  function draw() {
    const s = options.scale;
    button.style.gap = `${9 * s}px`;
    button.style.fontSize = `${s}em`;
    button.setAttribute('aria-checked', String(options.checked));
    words.textContent = options.label;
    // Without words the switch still needs a name for who reads the screen.
    if (options.label) button.removeAttribute('aria-label'); else button.setAttribute('aria-label', 'Switch');
    Object.assign(track.style, { width: `${WIDE * s}px`, height: `${TALL * s}px`, borderRadius: `${options.radius * s}px` });
    // A hairline so the off track reads on both grounds; engines without light-dark() simply skip it.
    track.style.boxShadow = 'inset 0 0 0 1px light-dark(rgb(0 0 0 / .08), rgb(255 255 255 / .14))';
    Object.assign(knob.style, { top: `${AIR * s}px`, width: `${KNOB * s}px`, height: `${(TALL - 2 * AIR) * s}px`, borderRadius: `${Math.max(0, options.radius - AIR) * s}px` });
    place(shown);
  }

  function stop() {
    view.cancelAnimationFrame(frame);
    frame = 0;
  }

  function jump() {
    stop();
    from = { at: goal, speed: 0, time: 0 };
    place(goal);
  }

  function step() {
    const now = view.performance.now(), state = sample(now);
    if (Math.abs(state.at - goal) < 0.001 && Math.abs(state.speed) < 0.01) return jump();
    place(state.at);
    frame = view.requestAnimationFrame(step);
  }

  /** Applies new options, carrying on from wherever the knob is. */
  function apply(next: Partial<Options>) {
    const now = view.performance.now();
    // Read with the old duration and goal, before they change.
    const state = frame ? sample(now) : { at: shown, speed: 0 };
    options = merge(options, next);
    const moved = goal !== goalOf() || frame !== 0;
    goal = goalOf();
    from = { ...state, time: now };
    stop();
    draw();
    if (!moved) return;
    if (less.matches || options.duration === 0 || !seen || doc.hidden) jump();
    else frame = view.requestAnimationFrame(step);
  }

  function click() {
    apply({ checked: !options.checked });
    button.dispatchEvent(new CustomEvent<boolean>('change', { bubbles: true, composed: true, detail: options.checked }));
  }
  function ring() {
    button.style.outline = button.matches(':focus-visible') ? '2px solid currentColor' : 'none';
    button.style.outlineOffset = '3px';
  }
  const unring = () => { button.style.outline = 'none'; };
  const rest = () => { if (frame && (less.matches || doc.hidden || !seen)) jump(); };

  button.addEventListener('click', click);
  button.addEventListener('focus', ring);
  button.addEventListener('keydown', ring);
  button.addEventListener('blur', unring);
  less.addEventListener('change', rest);
  doc.addEventListener('visibilitychange', rest);
  const watch = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver((entries) => {
    seen = entries[entries.length - 1]?.isIntersecting ?? seen;
    rest();
  });

  draw();
  host.append(button);
  watch?.observe(button);

  return {
    update(next: Partial<Options>) {
      if (!gone) apply(next);
    },
    destroy() {
      if (gone) return;
      gone = true;
      stop();
      watch?.disconnect();
      less.removeEventListener('change', rest);
      doc.removeEventListener('visibilitychange', rest);
      button.removeEventListener('click', click);
      button.removeEventListener('focus', ring);
      button.removeEventListener('keydown', ring);
      button.removeEventListener('blur', unring);
      button.remove();
    },
  };
}
