// The questions: one opens as the one before closes, and both can change their mind on the way.
import { calm } from '../app/motion.js';
const EASE = 'cubic-bezier(.22,1,.36,1)';

export default function (el) {
  const all = [...el.querySelectorAll('details')], state = new Map();
  // The name lets the browser keep a single one open by itself, but it closes the other at once
  all.forEach((d) => { d.removeAttribute('name'); state.set(d, { on: d.open }); });

  function turn(d, on) {
    const s = state.get(d), words = d.lastElementChild; if (s.on === on) return;
    const from = d.offsetHeight, shown = s.on === undefined ? 0 : +getComputedStyle(words).opacity;
    s.on = on; s.runs?.forEach((r) => r.cancel()); d.classList.toggle('shuts', !on);
    if (on) d.open = true;
    const edge = d.offsetHeight - d.clientHeight, to = d.firstElementChild.offsetHeight + edge + (on ? words.offsetHeight : 0);
    const end = () => { s.runs = null; d.style.overflow = ''; d.classList.remove('shuts'); if (!on) d.open = false; };
    if (calm.matches) return end();
    d.style.overflow = 'hidden';
    const time = { duration: on ? 520 : 420, easing: EASE, fill: 'forwards' }, start = from <= to && on && !s.half ? 0 : shown;
    s.half = true;
    const box = d.animate([{ height: `${from}px` }, { height: `${to}px` }], time);
    const text = words.animate([{ opacity: start, transform: `translateY(${on ? -10 * (1 - start) : 0}px)` }, { opacity: on ? 1 : 0, transform: `translateY(${on ? 0 : -8}px)` }], { ...time, duration: on ? 520 : 240 });
    s.runs = [box, text];
    box.onfinish = () => { s.half = false; end(); box.cancel(); text.cancel(); };
  }
  el.addEventListener('click', (e) => {
    const title = e.target.closest('summary'); if (!title) return;
    e.preventDefault(); const one = title.parentElement, on = !state.get(one).on;
    all.forEach((d) => turn(d, d === one && on));
  });
  // The browser opens one by itself when what is searched in the page is inside
  el.addEventListener('toggle', (e) => { const s = state.get(e.target); if (s && !s.runs) s.on = e.target.open; }, true);
}
