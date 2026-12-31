// The Mac and the phone with the same conversation. The answer goes from one to the other by the way that is picked.
import { calm } from '../app/motion.js';
const WAYS = { near: 'Connected · On this network', tail: 'Connected · Tailscale', far: 'Connected · From anywhere' }, ORDER = ['near', 'tail', 'far'];
const nap = (ms) => new Promise((go) => setTimeout(go, ms));
export default function (el, seen) {
  const tabs = [...el.closest('section').querySelectorAll('[data-way]')], mac = el.querySelector('.mac'), phone = el.querySelector('.phone-frame'), path = el.querySelector('path'), packet = el.querySelector('.packet'), relay = el.querySelector('.relay'), text = el.querySelector('.link b'), allow = el.querySelector('.allow');
  let way = 'near', turn = 0, own = false;
  function draw() {
    const o = el.getBoundingClientRect(), m = mac.getBoundingClientRect(), p = phone.getBoundingClientRect(), under = p.top > m.bottom;
    const a = under ? [m.left + m.width / 2 - o.left, m.bottom - o.top] : [m.right - o.left, m.top + m.height / 2 - o.top], b = under ? [p.left + p.width / 2 - o.left, p.top - o.top] : [p.left - o.left, m.top + m.height / 2 - o.top], far = way === 'far';
    // By the relay it goes out over the computer and comes down to the phone: its label has that room and covers neither
    const half = relay.offsetWidth / 2, at = under ? [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2] : [Math.min(m.right - o.left - half + 24, b[0] - half - 26), m.top - o.top - 42];
    path.setAttribute('d', far && !under ? `M${at[0] - half * 0.5},${m.top - o.top}V${at[1]}H${b[0] - 74}Q${b[0] - 38},${at[1]} ${b[0] - 38},${at[1] + 36}V${b[1] - 36}Q${b[0] - 38},${b[1]} ${b[0]},${b[1]}` : `M${a}L${b}`);
    relay.style.left = `${at[0]}px`; relay.style.top = `${at[1]}px`; relay.style.opacity = far ? 1 : 0;
  }
  new ResizeObserver(draw).observe(el);
  const show = (over) => {
    el.querySelectorAll('.a, .b').forEach((x) => x.classList.toggle('off', x.classList.contains('a') === over));
    allow.hidden = over;
  };
  function cancel() {
    turn++;
    packet.setAttribute('opacity', 0);
    allow.classList.remove('tap');
    text.textContent = WAYS[way];
  }
  function fly(back, current) {
    const ms = way === 'far' ? 1100 : 620, from = performance.now();
    return new Promise((done) => {
      function step(now) {
        if (!current()) return done();
        const t = Math.min(1, (now - from) / ms), e = t < .5 ? 2 * t * t : 1 - (2 - 2 * t) ** 2 / 2;
        const at = path.getPointAtLength(path.getTotalLength() * (back ? 1 - e : e));
        packet.setAttribute('cx', at.x); packet.setAttribute('cy', at.y);
        packet.setAttribute('opacity', t < 1 ? 1 : 0);
        if (t < 1) requestAnimationFrame(step); else done();
      }
      requestAnimationFrame(step);
    });
  }
  // Each route owns its whole trip, including the connection delay. Selecting
  // another one cancels both the old timer and the packet already in flight.
  async function pass(to, manual = false) {
    cancel();
    const id = turn, current = () => id === turn && seen() && !calm.matches;
    const changed = to !== way;
    way = to;
    tabs.forEach((b) => b.setAttribute('aria-pressed', b.dataset.way === to));
    text.textContent = WAYS[to]; draw(); show(false);
    if (!current()) { if (manual) show(true); return; }
    if (changed) {
      text.textContent = 'Searching…'; await nap(500); if (!current()) return;
      text.textContent = WAYS[to];
    }
    if (!manual) { await nap(1900); if (!current()) return; }
    allow.classList.add('tap'); await nap(260); if (!current()) return;
    await fly(true, current); if (!current()) return;
    mac.querySelectorAll('.a, .b').forEach((x) => x.classList.toggle('off', x.classList.contains('a')));
    await nap(480); if (!current()) return;
    await fly(false, current); if (!current()) return;
    show(true);
    if (own) return;
    await nap(3400);
    if (current() && !own) pass(ORDER[(ORDER.indexOf(way) + 1) % ORDER.length]);
  }
  tabs.forEach((b) => { b.onclick = () => { own = true; pass(b.dataset.way); }; });
  allow.onclick = () => { own = true; pass(way, true); };
  function resume() {
    if (seen() && !calm.matches && !own) return pass(way);
    cancel();
    if (!allow.hidden) show(false);
  }
  document.addEventListener('visibilitychange', resume);
  calm.addEventListener('change', resume);
  return { seen: resume };
}
