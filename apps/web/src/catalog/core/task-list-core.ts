// The web twin of the list of a task over the field of the chat (typing/tasks.rs): folded it is one line, what it does now and how far
// it is; open, every step with its mark and a rail that turns green as the work goes on.
import { glyph, ink, make, within } from './motion-core';

export type Task = { text: string; /** Its time, as it is to be read. */ took?: string; /** It stopped here. */ failed?: boolean };
export type Options = {
  tasks: Task[];
  /** How many are done. The next one is the one at work. */
  done: number;
  open: boolean;
  color: string;
  /** 0 to 28px. */
  radius: number;
  /** 0 to 800ms. */
  duration: number;
  motion: boolean;
};
export const defaults: Options = {
  tasks: [
    { text: 'Read how the queue works', took: '4 s' }, { text: 'Run several jobs at a time', took: '38 s' }, { text: 'Tell which ones failed', took: '12 s' },
    { text: 'Run the tests', took: '9 s' }, { text: 'Write what changed', took: '3 s' },
  ],
  done: 2, open: true, color: '#0a7aff', radius: 16, duration: 280, motion: true,
};
const GREEN = 'light-dark(#248a3d, #30d158)', RED = 'light-dark(#c0392b, #ff6b5e)', UP = 'cubic-bezier(.22, 1, .36, 1)';
const CHECK = 'M8 14.2A6.2 6.2 0 1 0 8 1.8a6.2 6.2 0 0 0 0 12.4ZM5.2 8.2l2 2 3.7-4';

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    tasks: next.tasks ?? kept.tasks, done: Math.round(within(next.done, 0, 999, kept.done)), open: next.open ?? kept.open,
    color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color, radius: within(next.radius, 0, 28, kept.radius),
    duration: within(next.duration, 0, 800, kept.duration), motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const still = () => !options.motion || less.matches;
  const long = () => (still() ? 0 : options.duration);

  /** Words that change roll up: the new ones come from below as the old leave upwards. */
  function rolls(css: string) {
    const box = make('span', `display:block;position:relative;overflow:hidden;${css}`);
    let now: HTMLElement | null = null;
    return { box, set(text: string) {
      if (now?.textContent === text) return;
      const was = now, line = 'display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;';
      now = make('span', line, text);
      box.append(now);
      if (!was) return;
      was.style.cssText += 'position:absolute;inset:0';
      const time = { duration: long() * 0.8, easing: 'ease-out' };
      now.animate({ transform: ['translateY(7px)', 'none'], opacity: [0, 1] }, time);
      const leaves = was.animate({ transform: ['none', 'translateY(-7px)'], opacity: [1, 0] }, time);
      leaves.onfinish = () => was.remove();
    } };
  }
  const doing = rolls('flex:1;min-width:0'), share = rolls('flex:none;font-size:11.5px;font-variant-numeric:tabular-nums;opacity:.7');
  const lead = make('span', 'display:grid;place-items:center;flex:none;width:18px;height:18px'), arrow = make('span', 'display:block;flex:none', glyph('M4 6l4 4 4-4', 13));
  const bar = make('span', 'position:absolute;left:0;bottom:0;height:1.5px;border-radius:1px');
  const head = make('button', 'display:flex;position:relative;width:100%;align-items:center;gap:8px;height:36px;padding:0 12px;font-weight:500;cursor:pointer;-webkit-tap-highlight-color:transparent', lead, doing.box, share.box, arrow, bar) as HTMLButtonElement;
  head.type = 'button';
  const list = make('ol', 'display:block;margin:0;padding:8px 12px 12px;list-style:none');
  const drawer = make('div', 'display:block;overflow:hidden', list);
  const root = make('div', '', head, drawer);
  host.append(root);
  const spins = new Set<Animation>();
  let marks: string[] = [], opened: boolean | null = null;

  function mark(state: string, number: number) {
    if (state === 'done') { const e = glyph(CHECK, 18); e.style.color = GREEN; return e; }
    if (state === 'failed') return make('span', `display:grid;place-items:center;width:16px;height:16px;border-radius:50%;background:color-mix(in srgb, ${RED} 18%, transparent);color:${RED};font-size:11px;font-weight:700`, '!');
    if (state === 'waiting') return make('span', `display:grid;place-items:center;width:16px;height:16px;border-radius:50%;border:1px solid ${ink(24)};font-size:10px;line-height:1;opacity:.72`, String(number));
    const ring = make('span', `display:block;width:14px;height:14px;border-radius:50%;border:2px solid color-mix(in srgb, ${options.color} 24%, transparent);border-top-color:${options.color}`);
    if (!still()) { const turn = ring.animate({ rotate: ['0deg', '360deg'] }, { duration: 800, iterations: Infinity }); spins.add(turn); rest(turn); }
    return ring;
  }
  let seen = true;
  const rest = (turn: Animation) => { if (seen && !document.hidden) turn.play(); else turn.pause(); };
  const rests = () => spins.forEach(rest);
  /** What is not on the page any more does not turn. */
  const sweep = () => spins.forEach((turn) => { if (!((turn.effect as KeyframeEffect).target as HTMLElement).isConnected) { turn.cancel(); spins.delete(turn); } });

  function look() {
    const { tasks, open, color, radius } = options, done = Math.min(options.done, tasks.length), all = done === tasks.length, broken = !all && !!tasks[done].failed;
    const state = (n: number) => (n < done ? 'done' : n > done ? 'waiting' : tasks[n].failed ? 'failed' : 'doing');
    root.style.cssText = `all:unset;box-sizing:border-box;display:block;width:min(420px, 100% - 32px);overflow:hidden;border-radius:${radius}px;font:12.5px/16px system-ui, sans-serif;letter-spacing:normal;text-align:start;`
      + 'color:light-dark(#1b1b1b, #ececec);background:light-dark(#fff, #202122);box-shadow:0 0 0 1px light-dark(#0000001a, #ffffff1c), 0 10px 30px -18px #0006';
    const part = tasks.length ? Math.round((done / tasks.length) * 100) : 100;
    doing.set(broken ? `Stopped at step ${done + 1}` : all ? 'All done' : open ? 'Tasks' : tasks[done].text);
    share.set(`${part}%`);
    bar.style.cssText += `;width:${part}%;background:${broken ? RED : all ? GREEN : color};transition:width ${long()}ms ${UP}, background ${long()}ms`;
    arrow.style.transition = `rotate ${long()}ms ${UP}`;
    arrow.style.rotate = open ? '-180deg' : '0deg';
    head.setAttribute('aria-expanded', String(open));
    head.setAttribute('aria-label', `Tasks, ${done} of ${tasks.length} done`);

    const next = [...tasks.map((t, n) => JSON.stringify([state(n), t, color, still()])), `${state(done)}${all}${broken}`];
    if (next.join() !== marks.join()) {
      lead.replaceChildren(mark(all ? 'done' : state(done), done + 1));
      tasks.forEach((task, n) => {
        const was = list.children[n] as HTMLElement | undefined;
        if (was && marks[n] === next[n]) return;
        const last = n === tasks.length - 1, now = n === done;
        const face = mark(state(n), n + 1), rail = make('span', `display:${last ? 'none' : 'block'};flex:1;width:1.5px;min-height:5px;margin:2px 0;border-radius:1px;background:${n < done ? `color-mix(in srgb, ${GREEN} 55%, transparent)` : ink(14)}`);
        const item = make('li', 'display:flex;gap:9px', make('span', 'display:flex;flex:none;width:18px;flex-direction:column;align-items:center', make('span', 'display:grid;place-items:center;width:18px;height:18px', face), rail),
          make('span', `flex:1;min-width:0;padding:1px 0 ${last ? 0 : 11}px;${now ? 'font-weight:500' : 'opacity:.72'}`, task.text),
          make('span', 'flex:none;padding-top:1px;font-size:11.5px;font-variant-numeric:tabular-nums;opacity:.66', n < done ? (task.took ?? '') : ''));
        if (now) item.setAttribute('aria-current', 'step');
        if (was) { was.replaceWith(item); if (long()) face.animate({ scale: [0.5, 1], opacity: [0, 1] }, { duration: long(), easing: 'cubic-bezier(.3, 1.5, .5, 1)' }); } else list.append(item);
      });
      while (list.children.length > tasks.length) list.lastElementChild!.remove();
      marks = next;
      sweep();
    }
    // It opens like a drawer: the rows do not move, what changes is how much of them is seen.
    if (opened !== open) {
      const from = opened === null ? null : drawer.getBoundingClientRect().height, tall = list.offsetHeight;
      drawer.style.height = open ? 'auto' : '0px';
      drawer.style.visibility = open ? 'visible' : 'hidden';
      drawer.getAnimations().forEach((a) => a.cancel());
      if (from !== null && long()) drawer.animate({ height: [`${from}px`, `${open ? tall : 0}px`], opacity: [open ? 0 : 1, open ? 1 : 0], visibility: ['visible', 'visible'] }, { duration: long(), easing: UP });
      opened = open;
    }
  }
  head.onclick = () => {
    options = { ...options, open: !options.open };
    look();
    root.dispatchEvent(new CustomEvent<boolean>('change', { bubbles: true, composed: true, detail: options.open }));
  };
  head.onfocus = () => { head.style.outline = head.matches(':focus-visible') ? '2px solid currentColor' : 'none'; head.style.outlineOffset = '-3px'; };
  head.onblur = () => { head.style.outline = 'none'; };
  const watch = new IntersectionObserver((all) => { seen = all[all.length - 1].isIntersecting; rests(); });
  watch.observe(root);
  document.addEventListener('visibilitychange', rests);
  less.addEventListener('change', look);
  look();
  return {
    update(next: Partial<Options>) { options = merge(options, next); look(); },
    destroy() { spins.forEach((s) => s.cancel()); watch.disconnect(); document.removeEventListener('visibilitychange', rests); less.removeEventListener('change', look); root.remove(); },
  };
}
