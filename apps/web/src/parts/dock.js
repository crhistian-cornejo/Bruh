// The Dock grows under the pointer, as the one of the Mac, and Bruh wears the number of what waits for the user.
import { calm } from '../app/motion.js';
const REACH = 150, MORE = .5;
export function dock(el) {
  const apps = [...el.querySelectorAll('.app')];
  const size = (x) => { const step = apps[0].offsetHeight && parseFloat(getComputedStyle(el).getPropertyValue('--side')) + parseFloat(getComputedStyle(el).gap); apps.forEach((a, n) => { const far = x == null ? REACH : Math.abs(x - (n - (apps.length - 1) / 2) * step); a.style.setProperty('--s', far < REACH ? (1 + MORE * Math.cos(far / REACH * Math.PI / 2) ** 2).toFixed(3) : 1); }); };
  el.addEventListener('pointermove', (e) => { if (e.pointerType !== 'mouse' || calm.matches) return; const r = el.getBoundingClientRect(); size(e.clientX - r.left - r.width / 2); });
  el.addEventListener('pointerleave', () => size());
  return { asks: (yes) => el.classList.toggle('asks', yes) };
}
