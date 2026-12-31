// The canvas: agents draw the first screen of this very page, wide and for the phone, each with a pointer that carries its craft, and
// then a part is chosen and changed by hand. Whoever comes near can do the same: press a part, move it, or give it another colour.
import { enliven, icon, nap, until } from '../app/parts.js';
import { calm } from '../app/motion.js';
import { silk } from '../backdrop/silk.js';
const INK = { Design: '#6d4aff', Images: '#c2410c', Animation: '#087f5b', Copy: '#1769b8' }, TINTS = ['#7949c4', '#d63f7f', '#e0662b', '#2f7bff'];
// How many points of the design are in an `em` of the world: 58 of them are its 1440
const POINTS = 1440 / 58;
const bar = (more, all) => `<div class="floats ${more}">${all}</div>`, ib = (name, more = '') => `<span class="ib ${more}">${icon(name)}</span>`;
const ground = (phase) => `<div class="cloth" data-part data-still data-link="silk"><canvas class="silk" data-cut="hero" data-phase="${phase}" aria-hidden="true"></canvas></div>`;
const app = (sizes) => ['light', 'dark'].map((m) => `<img class="only-${m}" src="/assets/shots/hero-app-${m}.webp" ${sizes} alt="" loading="lazy" draggable="false">`).join('');
const name = '<strong><img src="/assets/icon.webp" alt="">Bruh</strong>';
const BOARD = `<div class="board"><div class="world">
  <section class="bit b-web"><h5><img src="/assets/claude.svg" alt="">Bruh, the first screen · Opus 5.6<span>1440 × 943</span></h5><div class="paper">${ground(0)}
    <nav data-part>${name}<span>Features</span><span>Documents</span><span>Agents</span><span>Phone</span><span>Changelog</span><b>${icon('github-logo')}GitHub</b></nav>
    <h4 data-part>A calm place<br>for busy agents</h4><p data-part>Claude Code, Codex and your other agents in one tidy window,<br>for code, automations and everyday work.</p>
    <div class="acts"><b class="get" data-part data-link="get">${icon('terminal-window')}Build from source</b><b class="soft" data-part>${icon('github-logo')}Download ZIP</b></div>
    <div class="stands" data-part>${app('width="1216" height="600"')}</div></div></section>
  <section class="bit b-phone"><h5><canvas data-matrix="edit"></canvas>Phone<span>390 × 844</span></h5><div class="paper">${ground(9)}
    <nav data-part>${name}<b>${icon('list')}</b></nav><h4 data-part>A calm place<br>for busy agents</h4><p data-part>Your agents in one tidy window, for code and everyday work.</p>
    <b class="get" data-part data-link="get">${icon('terminal-window')}Build from source</b><b class="soft" data-part>${icon('github-logo')}Download ZIP</b><div class="stands" data-part>${app('width="1216" height="600"')}</div></div></section>
  <section class="bit b-note"><h5>Direction</h5><div>One window for every agent. Big type, silk behind it and the app itself in sight.</div></section>
  <section class="bit b-type"><h5>Type</h5><div><strong>Aa</strong><span>Geist<br>600, −4.5 %</span></div></section>
  <section class="bit b-hues"><h5>Silk</h5><div>${['#050209', '#421653', '#7949c4', '#d14a72', '#ffad72', '#ffd691'].map((c) => `<i style="background:${c}"></i>`).join('')}</div></section>
  ${Object.entries(INK).map(([name, ink]) => `<div class="crafts" data-craft="${name}" style="--ink:${ink}"><svg viewBox="0 0 24 24"><path d="M3 2.5l18 7.6-7.6 2.7-3 7.7z"/></svg><span>${name}</span></div>`).join('')}
  <div class="crafts me" data-craft="me"><svg viewBox="0 0 24 24"><path d="M5 2.6v16.2l4.3-4 2.7 6.3 3-1.3-2.7-6.2h5.9z"/></svg></div>
  <div class="tints" hidden>${TINTS.map((c) => `<button type="button" style="--c:${c}" data-tint="${c}" aria-label="Use this colour"></button>`).join('')}</div>
</div>${bar('start', ib('stack'))}${bar('finish', `<span class="tool">${icon('clock')}Versions${icon('caret-down')}</span>${ib('play')}${ib('arrows-out-simple')}`)}${bar('kinds', ['image', 'film-strip', 'user-rectangle', 'stack', 'file-plus'].map((i) => ib(i)).join(''))}${bar('hands', `${ib('cursor', 'on')}${ib('hand')}${ib('frame-corners')}<i></i>${ib('app-window')}${ib('device-mobile')}${ib('stack')}<i></i>${ib('text-align-left')}<i></i>${ib('arrow-u-up-left')}${ib('arrow-u-up-right')}`)}${bar('zoom', `<button type="button" class="ib" data-zoom="-1" aria-label="Zoom out">${icon('minus')}</button><output>32 %</output><button type="button" class="ib" data-zoom="1" aria-label="Zoom in">${icon('plus')}</button>`)}</div>`;

export default function (el, seen) {
  el.innerHTML = BOARD; enliven(el); silk(el.querySelectorAll('.silk'));
  const world = el.querySelector('.world'), tints = el.querySelector('.tints'), page = el.querySelector('.b-web .paper'), phone = el.querySelector('.b-phone .paper'), parts = [...el.querySelectorAll('[data-part]')], looked = () => seen() && el.parentElement.classList.contains('on');
  let own = false, picked = null, zoom = 1;
  const em = () => parseFloat(getComputedStyle(world).fontSize), wait = async (ms) => { await until(looked); await nap(ms); await until(looked); return own; };
  const spot = (part, x, y) => { const o = world.getBoundingClientRect(), r = part.getBoundingClientRect(), k = em() * zoom; return [(r.left - o.left + r.width * x) / k, (r.top - o.top + r.height * y) / k]; };
  async function go(craft, part, x = .5, y = .6, ms = 620) { const c = el.querySelector(`[data-craft=${craft}]`), [a, b] = spot(part, x, y); c.style.transitionDuration = `${ms}ms, .3s`; c.style.translate = `${a}em ${b}em`; c.classList.add('on'); return wait(ms); }
  const leave = (craft) => el.querySelector(`[data-craft=${craft}]`).classList.remove('on');
  function pick(part) {
    picked?.classList.remove('picked'); picked = part; tints.hidden = !part; if (!part) return;
    part.classList.add('picked'); const r = part.getBoundingClientRect(), k = em() * zoom / POINTS; part.dataset.size = `${Math.round(r.width / k)} × ${Math.round(r.height / k)}`;
    // Over the part, and inside what fills the whole screen: there is nothing over that one but its name
    const [x, y] = spot(part, .5, 0), still = 'still' in part.dataset; tints.style.translate = `max(var(--least, -1em), ${x}em - 50%) calc(${y}em ${still ? '+ 9px' : '- 100% - 12px'})`;
  }
  /** What is the same in both screens changes in both. */
  const same = (part) => (part?.dataset.link ? parts.filter((p) => p.dataset.link === part.dataset.link) : [part].filter(Boolean));
  const dye = (c) => { same(picked).forEach((p) => p.style.setProperty('--tint', c)); tints.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', b.dataset.tint === c)); };
  const whole = () => { parts.forEach((p) => { p.classList.add('drawn'); }); [page, phone].forEach((p) => p.classList.remove('makes')); el.querySelectorAll('.crafts').forEach((c) => c.classList.remove('on')); };
  function clear() { pick(null); parts.forEach((p) => { p.classList.remove('drawn'); p.style.removeProperty('--tint'); p.style.translate = ''; }); }
  /** One craft goes over its parts and each appears as it gets there. */
  async function draws(craft, all, at = .3) { for (const p of all) { if (await go(craft, p, at, .7)) return; p.classList.add('drawn'); if (await wait(260)) return; } if (!own) { await wait(500); leave(craft); } }

  // MARK: By hand
  world.addEventListener('pointerdown', (e) => {
    const tint = e.target.closest('[data-tint]'); if (!own) { own = true; whole(); } if (tint) return dye(tint.dataset.tint);
    const part = e.target.closest('[data-part]'); pick(part); if (!part || 'still' in part.dataset || e.pointerType === 'touch') return;
    // An `em` of what is moved is that of its own letters
    const k = parseFloat(getComputedStyle(part).fontSize) * zoom, [x0, y0] = (part.style.translate || '0em 0em').split(' ').map(parseFloat); part.setPointerCapture(e.pointerId); part.classList.add('goes');
    part.onpointermove = (m) => { part.style.translate = `${x0 + (m.clientX - e.clientX) / k}em ${(y0 || 0) + (m.clientY - e.clientY) / k}em`; pick(part); };
    part.onpointerup = part.onpointercancel = () => { part.onpointermove = null; part.classList.remove('goes'); };
  });
  tints.addEventListener('click', (e) => { const t = e.target.closest('[data-tint]'); if (t) dye(t.dataset.tint); });
  el.addEventListener('click', (e) => { const z = e.target.closest('[data-zoom]'); if (!z) return; zoom = Math.max(.8, Math.min(1.4, zoom + z.dataset.zoom * .1)); world.style.scale = zoom; el.querySelector('output').textContent = `${Math.round(32 * zoom)} %`; });

  if (calm.matches) { whole(); return; }
  (async () => {
    const at = (q) => [...el.querySelectorAll(q)];
    for (;;) {
      clear(); if (await wait(700)) return; page.classList.add('makes');
      await draws('Images', at('.b-web .cloth'), .8); if (own) return;
      await Promise.all([draws('Design', at('.b-web nav, .b-web .get, .b-web .soft, .b-web .stands'), .6), wait(420).then(() => draws('Copy', at('.b-web h4, .b-web p')))]); if (own) return;
      page.classList.remove('makes'); phone.classList.add('makes'); await draws('Images', at('.b-phone .cloth'), .7); if (own) return; await draws('Design', at('.b-phone [data-part]:not(.cloth)')); if (own) return; phone.classList.remove('makes');
      const get = el.querySelector('.b-web .get'), cloth = el.querySelector('.b-web .cloth');
      if (await go('me', get, .6, .7, 900)) return; pick(get); if (await wait(700)) return;
      for (const n of [0, 1]) { if (await go('me', tints.children[n], .5, .6, 420)) return; dye(TINTS[n]); if (await wait(850)) return; }
      if (await go('me', cloth, .9, .4, 640)) return; pick(cloth); if (await wait(520)) return; if (await go('me', tints.children[3], .5, .6, 520)) return; dye(TINTS[3]);
      if (await wait(700)) return; leave('me'); if (await wait(4200)) return;
    }
  })();
}
