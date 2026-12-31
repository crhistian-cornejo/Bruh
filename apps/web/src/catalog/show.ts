// The catalog shows its components by itself: a pointer goes to each one in sight and presses it, round and round. Whoever puts
// their own pointer over one takes it, and it goes on when they leave.
import { POINTER } from '../scripts/pointer.js';
import type { Values } from './choices';
import { load } from './mount';

const calm = matchMedia('(prefers-reduced-motion: reduce)');
let paused = false;
const all = new Set<() => void>();
/** Stops or resumes every pointer. */
export function pause(on: boolean) { paused = on; all.forEach(wake => wake()); }
calm.addEventListener('change', () => all.forEach(wake => wake()));
document.addEventListener('visibilitychange', () => all.forEach(wake => wake()));

export async function show(sample: HTMLElement) {
  const slug = sample.dataset.slug!, mount = await load(slug);
  const { card, shows = [], again = 0 }: { card?: Values; shows?: string[]; again?: number } = JSON.parse(sample.dataset.plays!);
  const stage = document.createElement('div');
  stage.className = 'stage';
  stage.dataset.slug = slug;
  // Nobody has it in their hands: it takes no focus and says nothing to who reads the screen.
  stage.inert = true;
  sample.append(stage);
  let view = mount(stage, card);
  if (!shows.length && !again) return;
  const anew = () => { view.destroy(); view = mount(stage, card); };

  const hand = document.createElement('div');
  hand.className = 'hand';
  hand.setAttribute('aria-hidden', 'true');
  hand.innerHTML = POINTER;
  sample.append(hand);
  let seen = false, taken = false, turn = 0, timer = 0, moved: Animation | undefined;
  let at = { x: 0, y: 0 };

  const goes = () => seen && !taken && !paused && !calm.matches && !document.hidden;
  const wait = (ms: number, mine: number) => new Promise<boolean>(done => {
    clearTimeout(timer);
    timer = window.setTimeout(() => done(mine === turn), ms);
  });
  async function press(target: HTMLElement, mine: number) {
    const room = sample.getBoundingClientRect(), box = target.getBoundingClientRect();
    const to = { x: box.left + Math.min(box.width * .6, box.width - 8) - room.left, y: box.top + box.height * .6 - room.top };
    const far = Math.hypot(to.x - at.x, to.y - at.y), place = (p: typeof at) => `translate(${p.x}px, ${p.y}px)`;
    moved = hand.animate({ transform: [place(at), place(to)] }, { duration: Math.min(860, 260 + far * 1.6), easing: 'cubic-bezier(.45, 0, .2, 1)', fill: 'forwards' });
    hand.classList.add('on');
    at = to;
    if (!await moved.finished.then(() => true, () => false) || !await wait(120, mine)) return false;
    hand.classList.add('down');
    const ping = document.createElement('i');
    ping.style.cssText = `left:${to.x}px;top:${to.y}px`;
    ping.onanimationend = () => ping.remove();
    sample.append(ping);
    const hold = (name: string) => target.dispatchEvent(new PointerEvent(name, { bubbles: true, isPrimary: true, pointerType: 'mouse', button: 0, clientX: room.left + to.x, clientY: room.top + to.y }));
    hold('pointerover');
    hold('pointerdown');
    const on = await wait(170, mine);
    hold('pointerup');
    hand.classList.remove('down');
    if (on) target.click();
    return on;
  }
  async function round(mine: number) {
    // One that only plays needs no pointer.
    while (!shows.length) { if (!await wait(again, mine)) return; anew(); }
    if (!await wait(700, mine)) return;
    for (let n = 0; mine === turn; n = (n + 1) % shows.length) {
      if (again) {
        // It plays by itself: the pointer comes when it is over, to open its list or to see it again.
        if (!await wait(slug === 'agent-steps' ? 1000 : again, mine)) return;
        if (slug === 'agent-steps' && !stage.textContent!.includes('Worked for')) { n = -1; continue; }
      }
      const target = stage.querySelector<HTMLElement>(shows[n]);
      if (!target || !await press(target, mine)) return;
      if (again) {
        if (slug === 'agent-steps' && !await wait(again, mine)) return;
        anew();
        hand.classList.remove('on');
      } else if (!await wait(1300, mine)) return;
    }
  }
  function wake() {
    turn++;
    clearTimeout(timer);
    moved?.cancel();
    if (!goes()) return hand.classList.remove('on', 'down');
    at = { x: sample.clientWidth * .72, y: sample.clientHeight * .8 };
    round(turn);
  }
  all.add(wake);
  new IntersectionObserver(entries => {
    const now = entries[entries.length - 1].isIntersecting;
    if (now !== seen) { seen = now; wake(); }
  }, { threshold: .6 }).observe(sample);
  const take = (on: boolean) => { taken = on; stage.inert = !on; wake(); };
  sample.addEventListener('pointerenter', () => take(true));
  sample.addEventListener('pointerleave', () => take(false));
}
