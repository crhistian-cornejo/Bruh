// The Dock grows under the pointer, as the one of the Mac, and Bruh wears the number of what waits for the user.
import { calm } from '../app/motion.js';
const REACH = 150, MORE = .5, SOON = 28;
export function dock(el) {
  const apps = [...el.querySelectorAll('.app')], middle = (apps.length - 1) / 2;
  let step = 0, side = 0, left = 0, x = 0, grown = 0, to = 0, frame = 0, was = 0;
  /** Where the icons are at rest: it is read when the pointer comes in, and never while it moves. */
  const measure = () => { const r = el.getBoundingClientRect(); side = apps[0].offsetWidth; step = apps[1].offsetLeft - apps[0].offsetLeft; left = r.left + r.width / 2; };
  /** The size follows the pointer with nothing in between; only coming in and going out are eased. Nothing here moves the page. */
  function draw(now) {
    grown += (to - grown) * (1 - Math.exp(-Math.min(100, now - was) / SOON)); was = now; if (Math.abs(to - grown) < .004) grown = to;
    const sizes = apps.map((_, n) => { const far = Math.abs(x - (n - middle) * step); return far < REACH ? 1 + MORE * grown * Math.cos(far / REACH * Math.PI / 2) ** 2 : 1; });
    const more = sizes.map((s) => (s - 1) * side), all = more.reduce((a, b) => a + b, 0);
    let before = -all / 2; apps.forEach((a, n) => { a.style.setProperty('--s', sizes[n].toFixed(4)); a.style.setProperty('--x', `${(before + more[n] / 2).toFixed(2)}px`); before += more[n]; });
    el.style.setProperty('--wider', `${(all / 2).toFixed(2)}px`);
    frame = grown === to ? 0 : requestAnimationFrame(draw);
  }
  const wake = () => { if (!frame) { was = performance.now(); frame = requestAnimationFrame(draw); } };
  el.addEventListener('pointermove', (e) => { if (e.pointerType !== 'mouse' || calm.matches) return; if (!to) measure(); to = 1; x = e.clientX - left; wake(); });
  el.addEventListener('pointerleave', () => { to = 0; if (grown) wake(); });
  return { asks: (yes) => el.classList.toggle('asks', yes) };
}
