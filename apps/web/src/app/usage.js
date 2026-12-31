// The page of what is spent (usage/dashboard.rs and dither_viz.rs): four figures, the bars of each day by agent, what the tokens
// were, and twelve weeks at a glance. All of it is made up, always in the same way.
import { board, grain } from './figures.js';
import { isDark } from './motion.js';
export const AGENTS = [['claude', 'Claude', 'claude.svg', '#d46a47', '#e58665', 1], ['codex', 'ChatGPT', 'codex.svg', '#676df2', '#8a90ff', 0.62], ['gemini', 'Gemini', 'app/antigravity.svg', '#2f81eb', '#5ca4ff', 0.31], ['grok', 'Grok', 'app/grok.svg', '#d97706', '#f5a623', 0.16], ['opencode', 'OpenCode', 'app/opencode.svg', '#0e9f6e', '#28c78d', 0.1]];
const KINDS = [['Cache read', 0.874, '#0e9f6e', '#28c78d', 0.3], ['Cache write', 0.071, '#2f81eb', '#5ca4ff', 3.75], ['New input', 0.034, '#d46a47', '#e58665', 3], ['Output', 0.021, '#676df2', '#9a9eff', 15]];
const PRICE = KINDS.reduce((a, k) => a + k[1] * k[4], 0), DAYS = 90;
const dice = (n) => { const x = Math.sin(n * 127.1 + 11.7) * 43758.5453; return x - Math.floor(x); };
const start = new Date(); start.setHours(12, 0, 0, 0);
/** Millions of tokens of each agent, by day. Weekends are quiet, and it grows with the weeks. */
const DATA = Array.from({ length: DAYS }, (_, i) => { const day = new Date(start.getTime() - (DAYS - 1 - i) * 864e5), quiet = [0, 6].includes(day.getDay()) ? (dice(i + 400) > 0.6 ? 0 : 0.28) : 1; return { day, by: AGENTS.map((a, k) => (dice(i * 7 + k * 31) > 0.12 ? quiet * a[5] * (22 + 34 * dice(i * 3 + k * 17)) * (0.55 + 0.45 * i / DAYS) : 0)) }; });
const HOURS = Array.from({ length: 24 }, (_, h) => ({ hour: h, by: AGENTS.map((a, k) => (h > 7 && h < 23 ? a[5] * (0.4 + 5 * dice(h * 5 + k * 13)) * (h > 12 && h < 15 ? 0.4 : 1) : 0)) }));
const FOUR = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const sum = (l) => l.reduce((a, b) => a + b, 0), hue = (a) => a[isDark() ? 4 : 3], big = (m) => (m >= 1000 ? `${(m / 1000).toFixed(2)}B` : `${m.toFixed(m < 10 ? 1 : 0)}M`), cash = (m) => { const v = m * PRICE; return `$${v >= 1000 ? Math.round(v).toLocaleString('en-US') : v.toFixed(2)}`; };
const date = (d) => d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });

export function usage(host, { range = '30d' } = {}) {
  const S = { range, metric: 'tokens', only: null, over: -1 }; let boards = [];
  const say = (m) => (S.metric === 'cost' ? cash(m) : big(m)), spin = { '7d': 7, '30d': 30, '90d': 90 };
  const list = () => (S.range === 'Today' ? HOURS : DATA.slice(-spin[S.range])), of = (d) => (S.only == null ? sum(d.by) : d.by[S.only]);
  function draw() {
    boards.forEach((b) => b.drop()); boards = []; const days = list(), total = sum(days.map(of)), before = S.range === 'Today' || S.range === '90d' ? null : sum(DATA.slice(-2 * spin[S.range], -spin[S.range]).map(of)), grew = before ? (total / before - 1) * 100 : null, busy = days.filter((d) => of(d) > 0.5).length;
    const card = (n, name, value, foot, delta) => `<div class="kpi" data-kpi="${n}"><small>${name}</small><p><strong>${value}</strong>${delta == null ? '' : `<em class="${delta > 0 ? 'up' : 'down'}">${delta > 0 ? '+' : ''}${delta.toFixed(1)}%</em>`}</p><small>${foot}</small></div>`;
    host.innerHTML = `<div class="used"><div class="under">${seg('range', ['Today', '7d', '30d', '90d'], S.range)}<span class="grow"></span>${seg('metric', ['tokens', 'cost'], S.metric)}</div>
    <div class="kpis">${card(0, 'Total tokens', big(total), S.range === 'Today' ? 'since midnight' : `${big(total / days.length)} a day`, grew)}${card(1, 'API equivalent', cash(total), 'at API prices')}${card(2, 'Cache hit rate', '96.3%', `${big(total * KINDS[0][1])} read again`)}${card(3, S.range === 'Today' ? 'Active hours' : 'Active days', busy, `of ${days.length} in range`)}</div>
    <section><header><strong>${S.metric === 'cost' ? 'Cost' : 'Tokens'} per ${S.range === 'Today' ? 'hour' : 'day'}</strong><output></output></header><div class="days"></div><div class="who-used">${AGENTS.map((a, n) => `<button type="button" data-only="${n}" aria-pressed="${S.only === n}" style="--c:${a[3]};--d:${a[4]}"><i></i>${a[1]}<span>${say(sum(days.map((d) => d.by[n])))}</span></button>`).join('')}</div></section>
    <div class="two"><section><header><strong>What the tokens were</strong></header><div class="ribbon"></div><ul>${KINDS.map((k) => `<li style="--c:${k[2]};--d:${k[3]}"><i></i>${k[0]}<span>${say(total * k[1])}</span><b>${(k[1] * 100).toFixed(1)}%</b></li>`).join('')}</ul></section><section><header><strong>Activity</strong><output>Last 12 weeks</output></header><div class="heat"></div></section></div></div>`;
    host.querySelectorAll('[data-kpi]').forEach((k) => boards.push(board(k, 78, (pen, w, h) => { const c = k.dataset.kpi, tint = [['#ff6b4a'], ['#8b6bff'], ['#20b26b'], ['#3b8cff']][c][0]; pen.globalAlpha = isDark() ? 0.34 : 0.28; grain(pen, 0, 0, w, h, tint, (x, y) => { const nx = 1 - x / w, ny = y / h; return Math.max(0, 1 - Math.sqrt(nx * nx * 1.15 + ny * ny * 1.4)) ** 1.35 * 0.92; }); }, { grow: false })));
    const out = host.querySelector('section output'), room = host.querySelector('.days'), top = Math.max(...days.map((d) => sum(d.by))) * 1.05, tell = () => { const d = days[S.over]; out.textContent = d ? `${d.day ? date(d.day) : `${d.hour}:00`} · ${big(of(d))} · ${cash(of(d))}` : 'Local log'; }; tell();
    const chart = board(room, 168, (pen, w, h, t) => {
      const text = getComputedStyle(host).color, floor = h - 20, slot = w / days.length, thick = Math.max(3, Math.min(34, slot * 0.74)); pen.fillStyle = text; pen.globalAlpha = 0.2; pen.fillRect(0, floor, w, 1); pen.globalAlpha = 1;
      const every = Math.ceil(days.length / Math.max(3, w / 74));
      days.forEach((d, i) => {
        const x = slot * (i + 0.5) - thick / 2, late = Math.max(0, Math.min(1, t * 1.6 - i / days.length * 0.6)); let y = floor;
        AGENTS.forEach((a, n) => {
          const tall = d.by[n] / top * (floor - 8) * late; if (tall < 0.8) return; y -= tall; const off = S.only != null && S.only !== n; pen.globalAlpha = (off ? 0.14 : 1) * (S.over >= 0 && S.over !== i ? 0.36 : 1);
          const from = y, a0 = pen.globalAlpha; pen.fillStyle = hue(a); pen.globalAlpha = a0 * 0.22; pen.fillRect(x, from, thick, tall); pen.globalAlpha = a0; grain(pen, x, from, thick, tall, hue(a), (_, py) => 0.5 + 0.44 * (1 - (py - from) / tall)); pen.fillRect(x, from, thick, Math.min(1.5, tall));
        });
        pen.globalAlpha = S.over === i ? 1 : 0.66; pen.fillStyle = text; if (i % every === 0 && (i + 0.5) * slot < w - 14) { pen.font = '11px Inter, sans-serif'; pen.textAlign = i ? 'center' : 'left'; pen.fillText(d.day ? date(d.day) : `${d.hour}:00`, i ? x + thick / 2 : 0, h - 4); } pen.globalAlpha = 1;
      });
    }); boards.push(chart);
    room.onpointermove = (e) => { const r = room.getBoundingClientRect(), n = Math.max(0, Math.min(days.length - 1, Math.floor((e.clientX - r.left) / r.width * days.length))); if (n !== S.over) { S.over = n; tell(); chart.paint(); } }; room.onpointerleave = () => { S.over = -1; tell(); chart.paint(); };
    boards.push(board(host.querySelector('.ribbon'), 26, (pen, w, h, t) => { let x = 0; const wide = KINDS.map((k) => Math.max(0.055, k[1])), all = sum(wide); KINDS.forEach((k, n) => { const long = wide[n] / all * w * t; pen.save(); pen.beginPath(); pen.roundRect(x, 0, Math.max(0, long - 3), h, 5); pen.clip(); const c = k[isDark() ? 3 : 2]; pen.globalAlpha = 0.24; pen.fillStyle = c; pen.fillRect(x, 0, long, h); pen.globalAlpha = 1; grain(pen, x, 0, long, h, c, (px) => 0.94 - 0.5 * (px - x) / long); pen.restore(); x += long; }); }));
    const weeks = 12, heat = host.querySelector('.heat'), most = Math.max(...DATA.slice(-84).map((d) => sum(d.by)));
    let on = -1; const map = board(heat, 7 * 19 - 4, (pen, w) => { const side = 15, step = Math.min(19 + 14, Math.max(17, (w - side) / (weeks - 1))), text = getComputedStyle(host).color, c = isDark() ? '#5fd08a' : '#1c8f53'; DATA.slice(-84).forEach((d, i) => { const x = (i / 7 | 0) * step, y = i % 7 * 19, v = Math.min(1, of(d) / most * (S.only == null ? 1 : 2.2)); pen.globalAlpha = i === on ? 0.3 : 0.07; pen.fillStyle = text; pen.beginPath(); pen.roundRect(x, y, side, side, 4); pen.fill(); pen.globalAlpha = 1; pen.fillStyle = c; for (let a = 0; a < 4; a++) for (let b = 0; b < 4; b++) if (v * 1.02 > (FOUR[b * 4 + a] + 0.5) / 16) pen.fillRect(x + 1.6 + a * 3.1, y + 1.6 + b * 3.1, 2.5, 2.5); }); }, { grow: false }); boards.push(map);
    const told = host.querySelectorAll('section output')[1]; heat.onpointermove = (e) => { const r = heat.getBoundingClientRect(), step = Math.min(33, Math.max(17, (r.width - 15) / (weeks - 1))), n = Math.floor((e.clientX - r.left) / step) * 7 + Math.floor((e.clientY - r.top) / 19), d = DATA.slice(-84)[n]; if (n !== on) { on = d ? n : -1; told.textContent = d ? `${date(d.day)} · ${big(of(d))}` : 'Last 12 weeks'; map.paint(); } }; heat.onpointerleave = () => { on = -1; told.textContent = 'Last 12 weeks'; map.paint(); };
  }
  const seg = (what, all, on) => `<div class="tabs" role="group" aria-label="${what === 'range' ? 'Range' : 'What to count'}">${all.map((x) => `<button type="button" data-${what}="${x}" aria-pressed="${x === on}">${x === 'tokens' ? 'Tokens' : x === 'cost' ? 'Cost' : x}</button>`).join('')}</div>`;
  host.addEventListener('click', (e) => { const b = e.target.closest('button'); if (!b) return; const d = b.dataset; if (d.range) S.range = d.range; else if (d.metric) S.metric = d.metric; else if (d.only) S.only = S.only === +d.only ? null : +d.only; else return; S.over = -1; draw(); });
  draw(); return { set(more) { Object.assign(S, more); draw(); }, state: S, drop() { boards.forEach((b) => b.drop()); } };
}
