// The film of the notch, by moments, and the pointer that lives them: it allows the command, reviews the work and goes on to the menu bar
// to see what is left of each plan. Whoever comes near can press the same buttons, and then the pointer leaves them alone.
import { calm } from '../app/motion.js';
import { nap } from '../app/parts.js';
import { dock } from './dock.js';
import { meter } from './meter.js';
const BEATS = [{ from: 3.5, hold: 5.45, rest: 2400 }, { from: 6.3, hold: 8.7, rest: 5200, over: 11.4, acts: true }, { from: 12.05, hold: 14.4, rest: 5200, over: 15.3, acts: true }, { from: 15.6, hold: 15.6, rest: 9800, acts: true, usage: true }, { from: 15.8, hold: 18.6, rest: 2600 }];
export default function (el, seen) {
  const film = el.querySelector('video'), tabs = [...el.querySelectorAll('.beats button')], hot = [...el.querySelectorAll('.hot')], arrow = el.querySelector('.arrow'), below = dock(el.querySelector('.dock')), spends = meter(el.querySelector('.gauge-at'));
  let at = 0, state = 'in', since = 0, frame = 0, ready = false, run = 0, mine = false;
  film.src = `/assets/film/notch.${/Apple/.test(navigator.vendor) ? 'mp4' : 'webm'}`; film.load();
  const zones = () => { hot.forEach((h) => { h.hidden = !(state === 'hold' && +h.dataset.hot === at); }); below.asks(at === 1 && state !== 'out'); };
  const hold = () => { film.pause(); state = 'hold'; since = performance.now(); zones(); if (BEATS[at].acts && !calm.matches) acts(); };
  function show(n) {
    at = n; state = 'in'; run++; const b = BEATS[n]; if (!b.usage) { spends.open(false); if (!b.acts) arrow.classList.remove('on'); }
    tabs.forEach((t, i) => { t.setAttribute('aria-pressed', i === n); t.style.setProperty('--p', i < n ? 1 : 0); }); film.currentTime = calm.matches ? b.hold : b.from;
    if (calm.matches || b.usage) { hold(); if (calm.matches) spends.open(!!b.usage); else wake(); } else { zones(); film.play().catch(() => {}); wake(); }
  }
  /** What was waiting goes on: the rest of its moment, or straight to the next. */
  function pass() { run++; const b = BEATS[at]; if (b.over && !calm.matches) { state = 'out'; zones(); film.play().catch(() => {}); wake(); } else show((at + 1) % BEATS.length); }
  function step(now) {
    frame = 0; if (!seen()) { film.pause(); return; } const b = BEATS[at], t = film.currentTime, long = (b.hold - b.from) * 1000 + b.rest;
    if (state === 'in' && t >= b.hold) hold(); else if (state === 'hold' && now - since > b.rest) { if (mine) since = now - b.rest * .7; else pass(); } else if (state === 'out' && t >= b.over) show((at + 1) % BEATS.length);
    const p = state === 'in' ? Math.max(0, (t - b.from) * 1000 / long) : state === 'hold' ? Math.min(1, ((b.hold - b.from) * 1000 + now - since) / long) : 1; tabs[at].style.setProperty('--p', p); wake();
  }
  const wake = () => { if (!frame && !calm.matches) frame = requestAnimationFrame(step); };

  // MARK: The pointer
  /** Goes to a spot of something. Across and down have their own curve, so it draws the arc of a hand and not a line. */
  async function go(target, x = .5, y = .5, ms = 900) {
    const o = el.getBoundingClientRect(), r = target.getBoundingClientRect(); arrow.style.setProperty('--ms', `${ms}ms`); arrow.style.setProperty('--x', `${r.left - o.left + r.width * x}px`); arrow.style.setProperty('--y', `${r.top - o.top + r.height * y}px`); await nap(ms + 60);
  }
  async function press(target, does) { arrow.classList.add('down'); target.classList.add('pressed'); await nap(130); arrow.classList.remove('down'); target.classList.remove('pressed'); await nap(70); does(); }
  async function acts() {
    const own = ++run, gone = () => own !== run || mine || !seen(); if (mine) return;
    if (!arrow.classList.contains('on')) { await go(tabs[at], .2, -.4, 0); if (gone()) return; arrow.classList.add('on'); }
    await nap(at === 3 ? 250 : 1100); if (gone()) return;
    if (at !== 3) { const b = hot.find((h) => +h.dataset.hot === at); await go(b, at === 1 ? .55 : .62, .6, at === 1 ? 1050 : 800); await nap(260); if (!gone()) press(b, () => { if (!gone()) pass(); }); return; }
    await go(spends.face, .5, .62, 950); await nap(200); if (gone()) return; await press(spends.face, () => { if (!gone()) spends.open(true); });
    await nap(3000); if (gone()) return; const week = spends.day(7); await go(week, .5, .6, 650); await nap(140); if (gone()) return; await press(week, () => spends.pick(7));
    await nap(1900); if (gone()) return; spends.pick(1); await go(spends.face, .5, .62, 650); if (gone()) return; await press(spends.face, () => { if (!gone()) { spends.open(false); } });
    await nap(350); if (!gone()) { arrow.classList.remove('on'); pass(); }
  }
  for (const near of [el.querySelector('.film'), el.querySelector('.gauge-at')]) {
    near.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') { mine = true; arrow.classList.remove('on'); } });
    near.addEventListener('pointerleave', () => { mine = false; });
  }
  spends.face.onclick = () => { if (at !== 3) { mine = true; show(3); spends.open(true); mine = false; run++; since = performance.now(); } else { run++; arrow.classList.remove('on'); spends.open(!spends.isOpen()); since = performance.now(); } };
  addEventListener('keydown', (e) => { if (e.key === 'Escape' && spends.isOpen()) spends.open(false); });
  tabs.forEach((b, n) => { b.onclick = () => show(n); }); hot.forEach((h) => { h.onclick = pass; });
  film.addEventListener('loadeddata', () => { ready = true; show(0); }, { once: true });
  return { seen(yes) { if (!ready) return; if (yes) { if (state === 'hold') { if (at === 3) { show(3); return; } since = performance.now(); if (BEATS[at].acts && !calm.matches) acts(); } else if (!calm.matches) film.play().catch(() => {}); wake(); } else { film.pause(); run++; arrow.classList.remove('on'); spends.open(false); } } };
}
