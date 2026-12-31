// The meter of the menu bar: its figures climb while it is open, because the agents above it go on working.
import { bayer, calm } from '../app/motion.js';
const tone = (used) => (used >= 90 ? '#ff453a' : used >= 75 ? '#ff9f0a' : '#32d74b'), money = (n) => `$${n.toFixed(2)}`, DAYS = { 1: { cost: 66.56, tokens: [91.2, 51.2, 30.4] }, 7: { cost: 402.18, tokens: [548.6, 317.9, 204.1] } };
export function meter(el) {
  const face = el.querySelector('button'), panel = el.querySelector('.spends'), limits = [...el.querySelectorAll('[data-limit]')], days = [...el.querySelectorAll('[data-days]')], strips = [...el.querySelectorAll('canvas')], now = structuredClone(DAYS);
  let day = 1, timer = 0, beat = 0; const used = limits.map((p) => +p.dataset.used), shown = strips.map(() => 0); let frame = 0;
  const say = () => { limits.forEach((p, n) => { p.style.setProperty('--used', used[n]); p.style.setProperty('--tone', tone(used[n])); p.querySelector('b').textContent = `${Math.floor(used[n])} %`; }); face.querySelector('b').textContent = `${Math.floor(used[1])} %`; face.style.setProperty('--used', used[1]);
    const d = now[day]; el.querySelector('[data-cost]').textContent = money(d.cost); strips.forEach((c, n) => { c.nextElementSibling.textContent = `${d.tokens[n].toFixed(1)} M`; }); move(); };
  /** A strip of dots that thins out towards its end, as in the app. */
  function strip(c, part) {
    const dpr = Math.min(devicePixelRatio, 2), w = c.clientWidth, h = c.clientHeight; if (!w) return; c.width = w * dpr; c.height = h * dpr; const x = c.getContext('2d'), cell = h / 3, many = Math.floor(w / cell), full = Math.max(2, part * many); x.scale(dpr, dpr);
    const ink = getComputedStyle(c).getPropertyValue('--ink-of'); for (let row = 0; row < 3; row++) for (let n = 0; n < many; n++) { x.fillStyle = n < full && 1.1 - .55 * (n / full) ** 2 > bayer(n, row) ? ink : '#ffffff22'; x.fillRect(n * cell, row * cell, cell * .72, cell * .72); }
  }
  function move() { if (!frame) frame = requestAnimationFrame(draw); }
  function draw() { frame = 0; const most = now[day].tokens[0]; let going = false; strips.forEach((c, n) => { const to = now[day].tokens[n] / most * .98; shown[n] = calm.matches || Math.abs(to - shown[n]) < .004 ? to : shown[n] + (to - shown[n]) * .14; going ||= shown[n] !== to; strip(c, shown[n]); }); if (going && isOpen()) move(); }
  const isOpen = () => el.classList.contains('open');
  function tick() { beat++; now[1].tokens[1] += .1; now[7].tokens[1] += .1; if (beat % 2) { now[1].tokens[0] += .2; now[7].tokens[0] += .2; } for (const d of [1, 7]) now[d].cost += .04 + .03 * (beat % 3); if (beat % 3 === 1) used[0] = Math.min(60, used[0] + 1); if (beat % 7 === 4) used[1] = Math.min(74, used[1] + 1); if (beat % 5 === 3) used[2] = Math.min(89, used[2] + 1); say(); }
  function open(yes) { el.classList.toggle('open', yes); face.setAttribute('aria-expanded', yes); panel.inert = !yes; clearInterval(timer); if (yes) { shown.fill(0); say(); if (!calm.matches) timer = setInterval(tick, 900); } }
  const pick = (n) => { day = n; days.forEach((b) => b.setAttribute('aria-pressed', +b.dataset.days === n)); say(); };
  days.forEach((b) => { b.onclick = () => pick(+b.dataset.days); });
  say(); return { open, pick, isOpen, face, day: (n) => days.find((b) => +b.dataset.days === n) };
}
