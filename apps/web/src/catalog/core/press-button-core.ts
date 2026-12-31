// The web twin of `Button` in crates/ui, in its main tone: the place never moves, and its face sinks under the finger and springs back.
// It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  label: string;
  /** 0 to 28px before scaling; the button is 44px tall. */
  radius: number;
  /** 0 to 500ms for the way back up; down it goes in a sixth of it. 0 does not move. */
  duration: number;
  /** 0 to 18: how much smaller the face gets while it is held, in percent. */
  depth: number;
  /** 0.8 to 1.4. */
  scale: number;
};

export const defaults: Options = { label: 'Save changes', radius: 20, duration: 340, depth: 3, scale: 1 };

const TALL = 44, PAD = 19;
/** `lift` of motion.rs is `spring(0.34, 0.45)`, and the way down is `smooth(0.06)`. */
const UP = 1 - 0.45, DOWN = 1, QUICK = 0.06 / 0.34;

const within = (value: number | undefined, low: number, high: number, kept: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : kept;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    label: next.label ?? kept.label,
    radius: within(next.radius, 0, 28, kept.radius),
    duration: within(next.duration, 0, 500, kept.duration),
    depth: within(next.depth, 0, 18, kept.depth),
    scale: within(next.scale, 0.8, 1.4, kept.scale),
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;

  // `all: unset` keeps the page's own rules for buttons and spans out, and still inherits ink, type and colour scheme.
  const button = doc.createElement('button'), face = doc.createElement('span'), words = doc.createElement('span');
  button.type = 'button';
  button.style.cssText = 'all:unset;box-sizing:border-box;display:inline-flex;align-items:center;justify-content:center;max-width:100%;min-width:44px;min-height:44px;cursor:pointer;touch-action:manipulation;user-select:none;-webkit-user-select:none;-webkit-touch-callout:none;-webkit-tap-highlight-color:transparent';
  // The clear border is only seen in forced colours, where the ground is taken away.
  face.style.cssText = 'all:unset;box-sizing:border-box;display:flex;align-items:center;justify-content:center;max-width:100%;border:1px solid transparent;transition:background-color .13s ease-out';
  // The ground is the ink of the page, so the words take whichever of its two papers reads on that ink. Here `currentColor` is
  // the inherited ink. Engines without relative colours keep the one of the colour scheme.
  words.style.cssText = 'all:unset;min-width:0;overflow-wrap:anywhere;text-align:center;line-height:1.3;font-weight:500;color:light-dark(#fdfdfd,#1c1c1c);color:lab(from currentColor clamp(10,(52 - l)*1000,99) 0 0)';
  face.append(words);
  button.append(face);

  // How sunk the face is, from 0 to 1. The spring is solved from its last state, so a new goal half way keeps its speed.
  let from = { at: 0, speed: 0, time: 0 };
  let goal = 0;
  let shown = 0;
  let held = false;
  let over = false;
  let frame = 0;
  let seen = true;
  let gone = false;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');
  const still = () => less.matches || options.duration === 0 || !seen || doc.hidden;

  function sample(now: number) {
    const damping = goal ? DOWN : UP, long = (options.duration / 1000) * (goal ? QUICK : 1);
    const turn = (2 * Math.PI) / long, t = Math.max(0, now - from.time) / 1000, a = from.at - goal;
    const fade = Math.exp(-damping * turn * t);
    if (damping === 1) {
      const b = from.speed + turn * a;
      return { at: goal + fade * (a + b * t), speed: fade * (from.speed - turn * b * t) };
    }
    const swing = turn * Math.sqrt(1 - damping * damping), b = (from.speed + damping * turn * a) / swing;
    const cos = Math.cos(swing * t), sin = Math.sin(swing * t);
    return {
      at: goal + fade * (a * cos + b * sin),
      speed: fade * ((b * swing - damping * turn * a) * cos - (a * swing + damping * turn * b) * sin),
    };
  }

  function place(at: number) {
    shown = at;
    face.style.transform = at ? `scale(${1 - (options.depth / 100) * at})` : 'none';
  }

  function paint() {
    face.style.backgroundColor = `color-mix(in srgb, currentColor ${over ? 90 : 100}%, transparent)`;
    // Being held also shows without motion.
    face.style.opacity = held ? '0.82' : '1';
  }

  function draw() {
    const s = options.scale;
    button.style.fontSize = `${s}em`;
    words.textContent = options.label;
    // Without words the button still needs a name for who reads the screen.
    if (options.label) button.removeAttribute('aria-label'); else button.setAttribute('aria-label', 'Button');
    Object.assign(face.style, { minWidth: `${TALL * s}px`, minHeight: `${TALL * s}px`, padding: `${6 * s}px ${PAD * s}px`, borderRadius: `${options.radius * s}px` });
    paint();
    place(shown);
  }

  function stop() {
    view.cancelAnimationFrame(frame);
    frame = 0;
  }

  /** Without motion the face stays up. */
  function jump() {
    stop();
    goal = 0;
    from = { at: 0, speed: 0, time: 0 };
    place(0);
  }

  function aim(next: number) {
    if (goal === next) return;
    const now = view.performance.now();
    from = { ...(frame ? sample(now) : { at: shown, speed: 0 }), time: now };
    goal = next;
    if (!frame) frame = view.requestAnimationFrame(step);
  }

  function step() {
    const state = sample(view.performance.now());
    place(state.at);
    frame = 0;
    // A tap can be shorter than the way down: it gets there before it comes back.
    if (goal && !held && state.at > 0.9) {
      from = { ...state, time: view.performance.now() };
      goal = 0;
    } else if (Math.abs(state.at - goal) < 0.001 && Math.abs(state.speed) < 0.01) {
      from = { at: goal, speed: 0, time: 0 };
      return place(goal);
    }
    frame = view.requestAnimationFrame(step);
  }

  function hold(on: boolean) {
    if (held === on) return;
    held = on;
    paint();
    if (still()) jump();
    else if (on) aim(1);
    // On its way down, `step` lets it finish.
    else if (!frame || shown > 0.9) aim(0);
  }

  function down(event: PointerEvent) {
    if (event.button !== 0 || !event.isPrimary) return;
    // A finger is captured by what it touches; let go, leaving the button is heard as with a mouse.
    if (button.hasPointerCapture(event.pointerId)) button.releasePointerCapture(event.pointerId);
    hold(true);
  }
  const up = () => hold(false);
  function enter(event: PointerEvent) {
    if (event.pointerType === 'touch') return;
    over = true;
    paint();
  }
  function leave() {
    over = false;
    paint();
    up();
  }
  function key(event: KeyboardEvent) {
    ring();
    if ((event.key === 'Enter' || event.key === ' ') && !event.metaKey && !event.ctrlKey && !event.altKey) hold(true);
  }
  function ring() {
    face.style.outline = button.matches(':focus-visible') ? '2px solid currentColor' : 'none';
    face.style.outlineOffset = '3px';
  }
  function blur() {
    face.style.outline = 'none';
    up();
  }
  const rest = () => { if (still() && (frame || shown)) jump(); };

  // The click is the button's own: whoever uses it listens for it here or on any element around.
  const heard: [string, (event: any) => void][] = [
    ['pointerdown', down], ['pointerup', up], ['pointercancel', up], ['contextmenu', up], ['pointerenter', enter], ['pointerleave', leave],
    ['keydown', key], ['keyup', up], ['focus', ring], ['blur', blur],
  ];
  for (const [name, does] of heard) button.addEventListener(name, does);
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
      if (gone) return;
      // Read with the old duration, before it changes.
      if (frame) { const now = view.performance.now(); from = { ...sample(now), time: now }; }
      options = merge(options, next);
      draw();
      rest();
    },
    destroy() {
      if (gone) return;
      gone = true;
      stop();
      watch?.disconnect();
      less.removeEventListener('change', rest);
      doc.removeEventListener('visibilitychange', rest);
      for (const [name, does] of heard) button.removeEventListener(name, does);
      button.remove();
    },
  };
}
