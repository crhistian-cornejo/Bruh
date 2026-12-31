// The name of the app in points of light. Behind each letter there is an agent: it looks out when the pointer comes near, the points
// around take its colour, and a press sends a wave through all of them. Nothing is drawn while nobody touches it.
import { agent } from '../figure/figure.js';
import { bayer, calm } from '../app/motion.js';
import { agents, TONES } from '../app/data.js';
const CELL = 9, WHO = ['coder', 'designer', 'reviewer', 'tester'], SAYS = { coder: 'It builds. Ship it?', designer: 'Two more pixels.', reviewer: 'I read all of it.', tester: 'Do that again. Slower.' }, GROUND = '#0b0c0d';
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

export default async function (el, seen) {
  await document.fonts.load('600 200px Geist', 'Bruh').catch(() => {});
  const team = WHO.map((id) => agents.find((a) => a.id === id)), canvas = document.createElement('canvas'), pen = canvas.getContext('2d');
  el.innerHTML = team.map((a) => `<div class="peek"><canvas width="372" height="372"></canvas><span>${SAYS[a.id]}</span></div>`).join(''); el.append(canvas);
  const peeks = [...el.querySelectorAll('.peek')], lives = peeks.map((p, n) => agent(p.firstChild, { tone: team[n].tone, state: 'rest' })), hues = team.map((a) => rgb(TONES[a.tone]));
  let type = {}, dots = [], letters = [], w = 0, h = 0, k = 1, frame = 0, was = 0, born = 0, warm = 0, waves = []; const mouse = { x: -999, y: -999, on: false };
  function lay() {
    w = el.clientWidth; h = el.clientHeight; k = Math.min(2, devicePixelRatio || 1); canvas.width = w * k; canvas.height = h * k; const cell = w < 700 ? 6 : CELL;
    const c = document.createElement('canvas'), p = c.getContext('2d', { willReadFrequently: true }); c.width = w; c.height = h; p.font = '600 100px Geist'; const size = Math.min(w * 0.93 / p.measureText('Bruh').width * 100, h * 1.34); p.font = `600 ${size}px Geist`; p.letterSpacing = `${-size * 0.03}px`;
    const long = p.measureText('Bruh').width, x0 = (w - long) / 2, base = h * 1.02; type = { font: p.font, gap: p.letterSpacing, x: x0, y: base }; const px = (p.fillText('Bruh', x0, base), p.getImageData(0, 0, w, h).data), at = (x, y) => px[((y | 0) * w + (x | 0)) * 4 + 3] > 120;
    letters = [...'Bruh'].map((_, n) => ({ from: x0 + p.measureText('Bruh'.slice(0, n)).width, to: x0 + p.measureText('Bruh'.slice(0, n + 1)).width, top: h })); dots = [];
    for (let i = 0; i * cell < w; i++) for (let j = 0; j * cell < h; j++) { const x = (i + 0.5) * cell, y = (j + 0.5) * cell; if (x >= w || y >= h || !at(x, y)) continue; const n = Math.max(0, letters.findIndex((l) => x >= l.from && x < l.to)); letters[n].top = Math.min(letters[n].top, y); dots.push({ x, y, n, late: bayer(i, j) * 0.55 + (1 - y / h) * 0.45, heat: 0, r: cell * 0.27 }); }
    peeks.forEach((d, n) => { const l = letters[n], side = Math.min(230, (l.to - l.from) * (n === 1 ? 1.05 : 0.86)); Object.assign(d.style, { width: `${side}px`, height: `${side}px`, left: `${(l.from + l.to) / 2 - side / 2}px`, top: `${l.top - side * 0.66}px` }); d.style.setProperty('--down', `${side * 0.72}px`); });
    paint(performance.now());
  }
  function paint(now) {
    const t = calm.matches || !born ? (born ? 1 : 0) : Math.min(1, (now - born) / 1500), dt = Math.min(0.05, (now - was) / 1000 || 0.016); was = now; let still = true; pen.setTransform(k, 0, 0, k, 0, 0); pen.clearRect(0, 0, w, h);
    waves = waves.filter((v) => now - v.at < 1500);
    // The letters hide who is behind them
    pen.fillStyle = GROUND; pen.font = type.font; pen.letterSpacing = type.gap; pen.fillText('Bruh', type.x, type.y);
    for (const d of dots) {
      const born_ = Math.max(0, Math.min(1, (t - d.late * 0.72) / 0.28)); if (!born_) continue; let want = 0;
      if (mouse.on) { const far = Math.hypot(d.x - mouse.x, d.y - mouse.y); want = Math.max(0, 1 - far / 170) ** 1.5; }
      for (const v of waves) { const age = (now - v.at) / 1500, off = Math.abs(Math.hypot(d.x - v.x, d.y - v.y) - age * w * 0.75); want = Math.max(want, Math.max(0, 1 - off / 60) * (1 - age)); }
      d.heat += (want - d.heat) * (1 - Math.exp(-dt * (want > d.heat ? 16 : 4.5))); if (Math.abs(want - d.heat) > 0.004) still = false; if (!want && d.heat < 0.004) d.heat = 0;
      const c = hues[d.n], m = Math.min(1, d.heat * 1.5), base = 148, light = (i) => Math.round(base + (Math.min(255, c[i] * 1.06 + 18) - base) * m);
      pen.fillStyle = `rgb(${light(0)} ${light(1)} ${light(2)} / ${born_ * (0.66 + 0.34 * m)})`; pen.beginPath(); pen.arc(d.x, d.y - d.heat * 3, d.r * (0.5 + 0.5 * born_) * (1 + d.heat * 0.62), 0, 7); pen.fill();
    }
    if ((t < 1 && born) || waves.length || !still) wake();
  }
  const wake = () => { if (!frame) frame = requestAnimationFrame((now) => { frame = 0; if (seen()) paint(now); }); };
  let out = -1; const look = (n) => { if (n === out) return; out = n; peeks.forEach((p, i) => p.classList.toggle('up', i === n)); };
  const near = (x) => letters.findIndex((l) => x >= l.from - 12 && x < l.to + 4);
  el.addEventListener('pointermove', (e) => { const r = el.getBoundingClientRect(); warm = 1; Object.assign(mouse, { x: e.clientX - r.left, y: e.clientY - r.top, on: true }); look(near(mouse.x)); wake(); });
  el.addEventListener('pointerleave', () => { mouse.on = false; look(-1); wake(); });
  el.addEventListener('click', (e) => { const r = el.getBoundingClientRect(), x = e.clientX - r.left, n = near(x); waves.push({ x, y: e.clientY - r.top, at: performance.now() }); if (n < 0) return wake(); look(n); lives[n].poke(); peeks[n].classList.add('says'); clearTimeout(peeks[n].t); peeks[n].t = setTimeout(() => peeks[n].classList.remove('says'), 1900); wake(); });
  new ResizeObserver(() => { if (el.clientWidth !== w || el.clientHeight !== h) lay(); }).observe(el); lay();
  // The first time it is written point by point, and each one looks out for a moment
  const first = new IntersectionObserver(([e]) => { if (!e.isIntersecting) return; first.disconnect(); born = performance.now(); wake(); if (calm.matches) return paint(performance.now()); peeks.forEach((_, n) => setTimeout(() => { if (!warm) look(n); }, 1500 + n * 520)); setTimeout(() => { if (!warm) look(-1); }, 1500 + 4 * 520); }, { threshold: 0.35 }); first.observe(el);
  return { seen(yes) { if (yes) wake(); } };
}
