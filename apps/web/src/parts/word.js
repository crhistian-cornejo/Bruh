// The name of the app, cut out of the light. The letters come up from the edge of the page as it goes down, each at its own pace. Behind
// each one there is an agent: it looks out when the pointer comes near, the light around takes its colour, and a press makes it speak.
import { agent } from '../figure/figure.js';
import { calm } from '../app/motion.js';
import { agents, TONES } from '../app/agents.js';
const WHO = ['coder', 'designer', 'reviewer', 'tester'], SAYS = { coder: 'It builds. Ship it?', designer: 'Two more pixels.', reviewer: 'I read all of it.', tester: 'Do that again. Slower.' };
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);

export default async function (el, seen) {
  await document.fonts.load('600 200px Geist', 'Bruh').catch(() => {});
  const light = el.querySelector('.silk'), team = WHO.map((id) => agents.find((a) => a.id === id));
  light.insertAdjacentHTML('beforebegin', team.map((a) => `<div class="peek"><canvas width="372" height="372"></canvas><span>${SAYS[a.id]}</span></div>`).join(''));
  const peeks = [...el.querySelectorAll('.peek')], lives = peeks.map((p, n) => agent(p.firstChild, { tone: team[n].tone, state: 'rest' })), hues = team.map((a) => rgb(TONES[a.tone]));
  let letters = [], masks = [], cuts = 0, w = 0, h = 0, out = -1, warm = false, greeted = false;

  /** Each letter is a mask over the same light: to go up only its place changes, and nothing is cut again. */
  function lay() {
    w = el.clientWidth; h = el.clientHeight; const k = Math.min(2, devicePixelRatio || 1), sheet = document.createElement('canvas'), p = sheet.getContext('2d'); sheet.width = w * k; sheet.height = h * k; p.scale(k, k);
    p.font = '600 100px Geist'; const size = Math.min(w / p.measureText('Bruh').width * 100, h * 1.36); p.font = `600 ${size}px Geist`; p.letterSpacing = `${-size * 0.03}px`;
    const long = p.measureText('Bruh').width, x0 = (w - long) / 2, base = h * 1.02, tall = [.73, .54, .54, .73];
    letters = [...'Bruh'].map((_, n) => ({ from: x0 + p.measureText('Bruh'.slice(0, n)).width, to: x0 + p.measureText('Bruh'.slice(0, n + 1)).width, top: base - size * tall[n] }));
    // The browser makes the pictures apart: here they would hold the page while it is being scrolled
    const mine = ++cuts;
    Promise.all(letters.map((l, n) => { p.clearRect(0, 0, w, h); p.fillText('Bruh'[n], l.from, base); return new Promise((done) => sheet.toBlob(done)); })).then((made) => {
      if (mine !== cuts) return; const old = masks; masks = made.map((m) => URL.createObjectURL(m)); const cut = masks.map((m) => `url(${m})`).join(','); light.style.webkitMaskImage = cut; light.style.maskImage = cut; old.forEach((m) => URL.revokeObjectURL(m)); el.classList.add('in'); raise();
    });
    peeks.forEach((d, n) => { const l = letters[n], side = Math.min(230, (l.to - l.from) * (n === 1 ? 1.05 : 0.86)); Object.assign(d.style, { width: `${side}px`, height: `${side}px`, left: `${(l.from + l.to) / 2 - side / 2}px`, top: `${l.top - side * 0.66}px` }); d.style.setProperty('--down', `${side * 0.72}px`); });
  }

  // MARK: The letters that come up
  const dusk = el.parentElement.querySelector('.dusk .silk'), PACE = [.62, 1.02, .82, 1.24]; let high = -1, rising = 0, then = 0;
  if (dusk) dusk.halo = { at: new Float32Array([1, 0, 0, 0]), tint: new Float32Array(3) };
  /** How much of the word is above the edge of the window: all of it only at the end of the page. */
  const due = () => (calm.matches ? 1 : Math.max(0, Math.min(1, (innerHeight - el.getBoundingClientRect().top) / h)));
  function raise() {
    const left = 1 - Math.max(0, high), place = PACE.map((k) => `0 ${(h * 1.04 * Math.min(1, k * left ** 1.35)).toFixed(1)}px`).join(',');
    light.style.webkitMaskPosition = place; light.style.maskPosition = place; if (dusk) dusk.halo.at[0] = 1 - left * left;
    if (high > .97) greet(); else if (high < .8 && out >= 0) look(-1);
  }
  /** It follows the page a little behind, as something that weighs. */
  function rise(now) {
    const to = due(), gap = to - high; high = high < 0 || calm.matches || Math.abs(gap) < .001 ? to : high + gap * (1 - Math.exp(-Math.min(.05, (now - then) / 1000) * 9)); then = now; raise();
    rising = high !== to && seen() ? requestAnimationFrame(rise) : 0;
  }
  const lift = () => { if (!rising && el.seen) { then = performance.now(); rising = requestAnimationFrame(rise); } };
  addEventListener('scroll', lift, { passive: true }); calm.addEventListener('change', () => { lift(); dusk?.dispatchEvent(new Event('repaint')); });
  /** The first time that the word is whole, each agent looks out for a moment. */
  function greet() {
    if (greeted) return; greeted = true; if (calm.matches) return;
    peeks.forEach((_, n) => setTimeout(() => { if (!warm) look(n); }, 380 + n * 520)); setTimeout(() => { if (!warm) look(-1); }, 380 + 4 * 520);
  }

  // MARK: The light that follows the pointer
  const halo = light.halo = { at: new Float32Array([.5, .5, .2, 0]), tint: new Float32Array(hues[0]) }, to = { x: .5, y: .5, on: 0, n: 0 }; let frame = 0, was = 0;
  function go(now) {
    const k = calm.matches ? 1 : 1 - Math.exp(-Math.min(.05, (now - was) / 1000) * 7); was = now; let far = 0; const ease = (list, i, v) => { const gap = v - list[i]; list[i] += gap * k; far = Math.max(far, Math.abs(gap * (1 - k))); };
    ease(halo.at, 0, to.x); ease(halo.at, 1, to.y); ease(halo.at, 3, to.on); hues[to.n].forEach((v, i) => ease(halo.tint, i, v)); halo.at[2] = Math.min(.2, w * .00017);
    frame = far > .002 && seen() ? requestAnimationFrame(go) : 0; if (!frame) light.dispatchEvent(new Event('repaint'));
  }
  const glow = () => { if (!frame) { was = performance.now(); frame = requestAnimationFrame(go); } };

  const look = (n) => { if (n === out) return; out = n; peeks.forEach((p, i) => p.classList.toggle('up', i === n)); };
  const near = (x) => letters.findIndex((l) => x >= l.from - 12 && x < l.to + 4);
  const at = (e) => { const r = el.getBoundingClientRect(), x = e.clientX - r.left, n = near(x); warm = true; if (!to.on && halo.at[3] < .05) { halo.at[0] = x / w; halo.at[1] = (e.clientY - r.top) / h; } Object.assign(to, { x: x / w, y: (e.clientY - r.top) / h, on: 1, n: n < 0 ? to.n : n }); look(n); glow(); return n; };
  el.addEventListener('pointermove', at); el.addEventListener('pointerleave', () => { to.on = 0; look(-1); glow(); });
  el.addEventListener('click', (e) => { const n = at(e); if (n < 0) return; lives[n].poke(); peeks[n].classList.add('says'); clearTimeout(peeks[n].t); peeks[n].t = setTimeout(() => peeks[n].classList.remove('says'), 1900); });
  new ResizeObserver(() => { if (el.clientWidth !== w || el.clientHeight !== h) { lay(); lift(); } }).observe(el); lay(); lift();
  return { seen(yes) { if (yes) { glow(); lift(); } } };
}
