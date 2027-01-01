// The film of the notch, by moments, and the pointer that lives them: it allows the command, reviews the work and goes on to the menu bar
// to see what is left of each plan. Whoever comes near can press the same buttons, and then the pointer leaves them alone.
import { calm } from '../app/motion.js';
import { nap } from '../app/parts.js';
import { dock } from './dock.js';
import { meter } from './meter.js';
// The moments follow one another in the film, so it goes on from one to the next without a jump. Each opens, waits at `hold` for `rest`
// and closes until `over`. Where the pointer `acts`, `rest` is what it takes, and `spare` what the moment lasts when it stays away.
const BEATS = [{ from: 0, hold: 2.06, rest: 1200, over: 2.44 }, { from: 2.46, hold: 3.28, rest: 1750, over: 3.68, acts: true, spare: 1500 }, { from: 3.7, hold: 4.6, rest: 1650, over: 5.08, acts: true, spare: 1500 }, { from: 5.1, hold: 5.1, rest: 6700, acts: true, usage: true, spare: 1000 }, { from: 5.14, hold: 7.4, rest: 900, over: 7.84 }];
export default function (el, seen) {
  const film = el.querySelector('video'), tabs = [...el.querySelectorAll('.beats button')], hot = [...el.querySelectorAll('.hot')], arrow = el.querySelector('.arrow'), below = dock(el.querySelector('.dock')), spends = meter(el.querySelector('.gauge-at'));
  let at = 0, state = 'in', since = 0, frame = 0, ready = false, run = 0, near = '';
  film.src = `/assets/film/notch.${/Apple/.test(navigator.vendor) ? 'mp4' : 'webm'}`; film.load();
  const zones = () => { hot.forEach((h) => { h.hidden = !(state === 'hold' && +h.dataset.hot === at); }); below.asks(at === 1 && state !== 'out'); };
  /** The mouse is on what this moment is about, so the pointer leaves it alone. The moments go on all the same. */
  const mine = () => near === (BEATS[at].usage ? 'usage' : 'film');
  /** `still` when nothing played before: then it waits for as long as that would have taken. */
  const hold = (still) => { film.pause(); if (film.currentTime > BEATS[at].hold + .05) film.currentTime = BEATS[at].hold; state = 'hold'; since = performance.now() + (still ? (BEATS[at].hold - BEATS[at].from) * 1000 : 0); zones(); if (BEATS[at].acts && !calm.matches) acts(); };
  function show(n) {
    at = n; state = 'in'; run++; const b = BEATS[n]; if (!b.usage) { spends.open(false); if (!b.acts) arrow.classList.remove('on'); }
    tabs.forEach((t, i) => { t.setAttribute('aria-pressed', i === n); t.style.setProperty('--p', i < n ? 1 : 0); });
    const to = calm.matches ? b.hold : b.from; if (Math.abs(film.currentTime - to) > .08) film.currentTime = to;
    if (calm.matches || b.usage) { hold(); if (calm.matches) spends.open(!!b.usage); else wake(); } else { zones(); play(hold); wake(); }
  }
  const next = () => show((at + 1) % BEATS.length);
  /** Where the browser lets no film play, as when it saves power, the moments go by in still pictures. */
  const play = (instead) => { const own = run; film.play().catch((e) => { if (e.name === 'NotAllowedError' && own === run) { film.currentTime = BEATS[at].hold; instead(true); } }); };
  /** What was waiting goes on: the rest of its moment, or straight to the next. */
  function pass() { run++; const b = BEATS[at]; if (b.over && !calm.matches) { state = 'out'; zones(); play(next); wake(); } else next(); }
  function step(now) {
    frame = 0; if (!seen()) { film.pause(); return; } const b = BEATS[at], t = film.currentTime, long = (b.hold - b.from) * 1000 + b.rest;
    if (state === 'in' && t >= b.hold) hold(); else if (state === 'hold' && b.usage && mine() && spends.isOpen()) since = Math.max(since, now - b.rest * .7);
    else if (state === 'hold' && now - since > b.rest + (b.spare ?? 0)) pass(); else if (state === 'out' && (t >= b.over || film.ended)) next();
    if (BEATS[at] !== b) return; // The next one has begun, with times of its own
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
    const own = ++run, gone = () => own !== run || mine() || !seen(); if (mine()) return;
    if (!arrow.classList.contains('on')) { await go(tabs[at], .2, -.4, 0); if (gone()) return; arrow.classList.add('on'); }
    await nap(at === 3 ? 200 : 450); if (gone()) return;
    if (at !== 3) { const b = hot.find((h) => +h.dataset.hot === at); await go(b, at === 1 ? .55 : .62, .6, at === 1 ? 800 : 700); await nap(150); if (!gone()) press(b, () => { if (!gone()) pass(); }); return; }
    await go(spends.face, .5, .62, 750); await nap(120); if (gone()) return; await press(spends.face, () => { if (!gone()) spends.open(true); });
    await nap(2000); if (gone()) return; const week = spends.day(7); await go(week, .5, .6, 550); await nap(120); if (gone()) return; await press(week, () => spends.pick(7));
    await nap(1500); if (gone()) return; spends.pick(1); await go(spends.face, .5, .62, 550); if (gone()) return; await press(spends.face, () => { if (!gone()) { spends.open(false); } });
    await nap(250); if (!gone()) { arrow.classList.remove('on'); pass(); }
  }
  for (const [name, zone] of [['film', el.querySelector('.film')], ['usage', el.querySelector('.gauge-at')]]) {
    zone.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') { near = name; if (mine()) arrow.classList.remove('on'); } });
    zone.addEventListener('pointerleave', () => { near = ''; });
  }
  spends.face.onclick = () => { if (at !== 3) { show(3); spends.open(true); run++; since = performance.now(); } else { run++; arrow.classList.remove('on'); spends.open(!spends.isOpen()); since = performance.now(); } };
  addEventListener('keydown', (e) => { if (e.key === 'Escape' && spends.isOpen()) spends.open(false); });
  tabs.forEach((b, n) => { b.onclick = () => show(n); }); hot.forEach((h) => { h.onclick = pass; });
  film.addEventListener('loadeddata', () => { ready = true; show(0); }, { once: true });
  return { seen(yes) { if (!ready) return; if (yes) { if (state === 'hold') { if (at === 3) { show(3); return; } since = performance.now(); if (BEATS[at].acts && !calm.matches) acts(); } else if (!calm.matches) play(state === 'in' ? hold : next); wake(); } else { film.pause(); run++; arrow.classList.remove('on'); spends.open(false); } } };
}
