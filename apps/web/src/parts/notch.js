// The film of the notch, by moments. Each one plays, waits to be read and gives way to the next. The one that asks waits longer:
// its button can be pressed, as the real one.
import { calm } from '../app/motion.js';
const BEATS = [{ from: 3.5, hold: 5.45, rest: 2400 }, { from: 6.3, hold: 8.7, rest: 5200, over: 11.4 }, { from: 12.05, hold: 14.4, rest: 3200, over: 15.3 }, { from: 15.8, hold: 18.6, rest: 1800 }];
export default function (el, seen) {
  const film = el.querySelector('video'), tabs = [...el.querySelectorAll('.beats button')], hot = [...el.querySelectorAll('.hot')];
  let at = 0, state = 'in', since = 0, frame = 0, ready = false;
  film.src = `/assets/film/notch.${/Apple/.test(navigator.vendor) ? 'mp4' : 'webm'}`; film.load();
  const zones = () => hot.forEach((h) => { h.hidden = !(state === 'hold' && +h.dataset.hot === at); });
  function show(n) { at = n; state = 'in'; tabs.forEach((b, i) => { b.setAttribute('aria-pressed', i === n); b.style.setProperty('--p', i < n ? 1 : 0); }); film.currentTime = calm.matches ? BEATS[n].hold : BEATS[n].from; zones(); if (calm.matches) { state = 'hold'; zones(); } else { film.play().catch(() => {}); wake(); } }
  /** What was waiting goes on: the rest of its moment, or straight to the next. */
  function pass() { const b = BEATS[at]; if (b.over) { state = 'out'; zones(); film.play().catch(() => {}); wake(); } else show((at + 1) % BEATS.length); }
  function step(now) {
    frame = 0; if (!seen()) { film.pause(); return; } const b = BEATS[at], t = film.currentTime, long = (b.hold - b.from) * 1000 + b.rest;
    if (state === 'in' && t >= b.hold) { film.pause(); state = 'hold'; since = now; zones(); } else if (state === 'hold' && now - since > b.rest) pass(); else if (state === 'out' && t >= b.over) show((at + 1) % BEATS.length);
    tabs[at].style.setProperty('--p', state === 'in' ? Math.max(0, (t - b.from) * 1000 / long) : state === 'hold' ? Math.min(1, ((b.hold - b.from) * 1000 + now - since) / long) : 1); wake();
  }
  const wake = () => { if (!frame && !calm.matches) frame = requestAnimationFrame(step); };
  tabs.forEach((b, n) => { b.onclick = () => show(n); }); hot.forEach((h) => { h.onclick = pass; });
  film.addEventListener('loadeddata', () => { ready = true; show(0); }, { once: true });
  return { seen(yes) { if (!ready) return; if (yes) { if (state === 'hold') since = performance.now(); else if (!calm.matches) film.play().catch(() => {}); wake(); } else film.pause(); } };
}
