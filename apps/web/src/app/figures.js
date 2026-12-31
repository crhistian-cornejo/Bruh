// The figures the app draws in an answer (cards/chart.rs, pie.rs, table.rs, grain.rs): everything is filled with the same grain of
// points, dense by the line and thin far from it. They are drawn once, from left to right, and then only when they are touched.
import { bayer, calm, isDark } from './motion.js';
import { esc, icon, file, drawWith } from './parts.js';
import { PLOTS } from './plots.js';
const CELL = 3, DOT = 2, NS = 1100;
const INKS = { light: ['#37348c', '#f47230', '#00a383', '#f2a600', '#ee7fac'], dark: ['#b9b5fb', '#ff7d3d', '#00b896', '#e09a10', '#ee5f9c'] };
export const inks = () => INKS[isDark() ? 'dark' : 'light'];
const ease = (t) => 1 - (1 - t) ** 3;
const short = (v) => (Math.abs(v) >= 1e6 ? `${+(v / 1e6).toFixed(1)}M` : Math.abs(v) >= 1e4 ? `${+(v / 1e3).toFixed(1)}K` : v.toLocaleString('en-US'));
export const money = (v, unit) => (unit === '$' ? `$${short(v)}` : unit === '%' ? `${v}%` : short(v));

/** A canvas that is as sharp as the screen, is drawn while it grows, and again when it changes size or light. */
export function board(host, tall, draw, { grow = true } = {}) {
  const canvas = document.createElement('canvas'), pen = canvas.getContext('2d'); canvas.style.cssText = `display:block;width:100%;height:${tall}px`; host.append(canvas);
  let shown = grow && !calm.matches && !document.hidden ? 0 : 1, frame = 0, wide = 0, from = 0;
  const paint = () => { if (!wide) return; const k = Math.min(3, Math.max(2, devicePixelRatio || 1)); if (canvas.width !== Math.round(wide * k) || canvas.height !== Math.round(tall * k)) { canvas.width = wide * k; canvas.height = tall * k; } pen.setTransform(k, 0, 0, k, 0, 0); pen.clearRect(0, 0, wide, tall); draw(pen, wide, tall, ease(shown)); };
  const step = (now) => { frame = 0; from ||= now; shown = Math.min(1, (now - from) / NS); paint(); if (shown < 1) frame = requestAnimationFrame(step); };
  const size = new ResizeObserver(([e]) => { const w = Math.floor(e.contentRect.width); if (w === wide) return; wide = w; paint(); }); size.observe(host);
  const eye = new IntersectionObserver(([e]) => { if (e.isIntersecting && shown < 1 && !frame) { from = 0; frame = requestAnimationFrame(step); } }); eye.observe(canvas);
  const light = new MutationObserver(paint); light.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  return { canvas, paint, get wide() { return wide; }, again() { shown = calm.matches ? 1 : 0; from = 0; if (!frame) frame = requestAnimationFrame(step); }, drop() { size.disconnect(); eye.disconnect(); light.disconnect(); cancelAnimationFrame(frame); } };
}
/** Fills with points the cells of a box where `dense` says a number above the one of the grid. */
export function grain(pen, x, y, w, h, colour, dense, cell = CELL, dot = DOT) {
  pen.fillStyle = colour; pen.beginPath();
  const c0 = Math.ceil(x / cell), c1 = Math.floor((x + w - dot) / cell), r0 = Math.ceil(y / cell), r1 = Math.floor((y + h - dot) / cell);
  for (let c = c0; c <= c1; c++) for (let r = r0; r <= r1; r++) if (dense(c * cell + dot / 2, r * cell + dot / 2) > bayer(c, r)) pen.rect(c * cell, r * cell, dot, dot);
  pen.fill();
}
const ink = (host) => getComputedStyle(host).getPropertyValue('--ink').trim() || '#1b1c1c';
const nice = (top) => { const p = 10 ** Math.floor(Math.log10(top)), n = [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].find((k) => k * p >= top) * p; return [n, n % 3 === 0 || n / p === 1.5 ? 3 : 2]; };
const tag = (pen, text, x, y, how = {}) => { pen.font = `${how.bold ? 600 : 400} ${how.size ?? 11}px Inter, sans-serif`; pen.textAlign = how.align ?? 'center'; pen.globalAlpha = how.fade ?? 1; pen.fillText(text, x, y); pen.globalAlpha = 1; };

const legend = (series) => (series.length > 1 ? `<div class="keys">${series.map((s, n) => `<span style="--n:${n}"><i></i>${s.name}</span>`).join('')}</div>` : '');
const title = (s) => `<h5>${esc(s.title)}${s.note ? `<small>${esc(s.note)}</small>` : ''}</h5>`;

// MARK: Areas, lines and bars
export function chart(host, spec, { bare = false } = {}) {
  if (!bare) host.innerHTML = `${title(spec)}${legend(spec.series)}`; host.classList.add('figure'); const room = document.createElement('div'); room.className = 'graph'; host.append(room);
  const tall = spec.tall ?? 188, bars = spec.kind === 'bar', all = spec.series.flatMap((s) => s.values), [top, ticks] = nice(Math.max(...all) * 1.04);
  let over = -1; const count = spec.labels.length;
  const it = board(room, tall, (pen, w, h, t) => {
    const colour = inks(), text = ink(host), right = 46, floor = h - 22, head = bars ? 20 : 12, high = floor - head, long = w - right, y = (v) => floor - v / top * high; pen.fillStyle = text;
    for (let i = 0; i <= ticks; i++) { const v = top / ticks * i, at = Math.round(y(v)) + 0.5; pen.globalAlpha = i ? 0.09 : 0.32; pen.fillRect(0, at, long, 1); tag(pen, money(v, spec.unit), w, at + 4, { align: 'right', fade: 0.72 }); }
    const slot = long / count, middle = (i) => (bars ? slot * (i + 0.5) : 12 + (long - 24) * i / (count - 1)), every = Math.max(1, Math.ceil(count / (long / 46)));
    for (let i = 0; i < count; i++) if (i === over || (i % every === 0 && over < 0) || (over >= 0 && i % every === 0 && Math.abs(i - over) > every / 1.5)) tag(pen, spec.labels[i], middle(i), h - 5, { bold: i === over, fade: i === over ? 1 : 0.8 });
    if (bars) {
      const n = spec.series.length, thick = Math.min(30, (slot - 14) / n), room_ = 2; pen.font = '600 11px Inter, sans-serif'; const roomy = all.every((v) => pen.measureText(money(v, spec.unit)).width < thick + room_ + (n < 2 ? 20 : 3));
      for (let i = 0; i < count; i++) for (const [k, s] of spec.series.entries()) {
        const late = Math.max(0, Math.min(1, t * 1.5 - i / count * 0.5)), tallBar = (floor - y(s.values[i])) * late, x = middle(i) - (n * thick + (n - 1) * room_) / 2 + k * (thick + room_), at = floor - tallBar; pen.save(); if (over >= 0 && over !== i) pen.globalAlpha = 0.4;
        const a = pen.globalAlpha; pen.fillStyle = colour[k]; pen.globalAlpha = a * 0.2; pen.fillRect(x, at, thick, tallBar); pen.globalAlpha = a; grain(pen, x, at, thick, tallBar, colour[k], (_, py) => 1 - 0.72 * (py - at) / Math.max(1, tallBar)); pen.beginPath(); pen.roundRect(x, at, thick, Math.min(3, tallBar), [2, 2, 0, 0]); pen.fill();
        pen.fillStyle = text; if (late > 0.96 && (roomy || over === i)) tag(pen, money(s.values[i], spec.unit), x + thick / 2, at - 6, { bold: true, fade: a }); pen.restore();
      }
      return;
    }
    for (const [k, s] of [...spec.series.entries()].reverse()) {
      const at = (x) => { const u = Math.max(0, Math.min(count - 1, (x - 12) / (long - 24) * (count - 1))), i = Math.floor(u), f = u - i, e = f * f * (3 - 2 * f); return y(s.values[i] + ((s.values[Math.min(count - 1, i + 1)] ?? 0) - s.values[i]) * e); };
      const end = 12 + (long - 24) * t; grain(pen, 12, head - 4, end - 12, floor - head + 3, colour[k], (px, py) => { const far = py - at(px); return far < 0 ? 0 : 0.04 + 0.78 * Math.max(0, 1 - far / Math.max(30, floor - at(px))) ** 1.4; });
      pen.strokeStyle = colour[k]; pen.lineWidth = 2; pen.lineJoin = 'round'; pen.beginPath(); for (let x = 12; x <= end; x += 2) pen.lineTo(x, at(x)); pen.stroke();
      const last = over >= 0 ? over : count - 1, lx = over >= 0 ? middle(over) : end, ly = at(lx);
      if (over >= 0 && !k) { pen.fillStyle = text; pen.globalAlpha = 0.3; pen.fillRect(lx - 0.5, head - 8, 1, floor - head + 8); pen.globalAlpha = 1; }
      pen.fillStyle = colour[k]; pen.beginPath(); pen.arc(lx, ly, 4, 0, 7); pen.fill(); pen.fillStyle = isDark() ? '#1d1d1e' : '#fff'; pen.beginPath(); pen.arc(lx, ly, 1.8, 0, 7); pen.fill();
      if (t > 0.98) { const say = money(s.values[last], spec.unit), wide = say.length * 6.6 + 12, tx = Math.max(wide / 2, Math.min(long - wide / 2, lx)), ty = Math.max(1, ly - 25); pen.fillStyle = colour[k]; pen.beginPath(); pen.roundRect(tx - wide / 2, ty, wide, 18, 6); pen.fill(); pen.fillStyle = isDark() && k === 0 ? '#1b1c1c' : '#fff'; tag(pen, say, tx, ty + 13, { bold: true }); }
    }
  });
  room.onpointermove = (e) => { const r = room.getBoundingClientRect(), x = (e.clientX - r.left) / r.width * it.wide, long = it.wide - 46, n = Math.max(0, Math.min(count - 1, bars ? Math.floor(x / (long / count)) : Math.round((x - 12) / (long - 24) * (count - 1)))); if (n !== over) { over = n; it.paint(); } };
  room.onpointerleave = () => { over = -1; it.paint(); };
  return it;
}

// MARK: Parts of a whole
export function donut(host, spec) {
  const total = spec.slices.reduce((a, s) => a + s[1], 0), most = Math.max(...spec.slices.map((s) => s[1])); let over = -1;
  host.classList.add('figure'); host.innerHTML = `${title(spec)}<div class="whole"><div class="ring"><p><small></small><strong></strong></p></div><ul>${spec.slices.map(([name, v], n) => `<li style="--n:${n};--v:${v / most}"><i></i>${name}<b><u></u></b><span>${money(v, spec.unit)}</span><strong>${Math.round(v / total * 100)}%</strong></li>`).join('')}</ul></div>`;
  const ring = host.querySelector('.ring'), [small, strong] = ring.querySelector('p').children, tell = () => { small.textContent = over < 0 ? 'Total' : spec.slices[over][0]; strong.textContent = money(over < 0 ? total : spec.slices[over][1], spec.unit); }; tell();
  const ends = []; let a = 0; for (const s of spec.slices) { ends.push([a, a + s[1] / total]); a += s[1] / total; }
  const it = board(ring, 150, (pen, w, h, t) => {
    const colour = inks(), R = 70, r = R * 0.64;
    const which = (x, y) => { const dx = x - w / 2, dy = y - h / 2, d = Math.hypot(dx, dy), at = (Math.atan2(dx, -dy) / 6.28318 + 1) % 1; return [d, at, ends.findIndex((e) => at >= e[0] && at < e[1])]; };
    ends.forEach(([from, to], n) => {
      if (from >= t) return; const end = Math.min(to, t), gap = 0.022, out = over === n ? R + 3 : R; pen.save(); if (over >= 0 && over !== n) pen.globalAlpha = 0.35;
      const arc = (rad) => [from * 6.28318 - 1.5708 + gap * (R / rad) / 1.6, end * 6.28318 - 1.5708 - gap * (R / rad) / 1.6], [a0, a1] = arc(out); if (a1 <= a0) { pen.restore(); return; }
      const g = pen.globalAlpha; pen.fillStyle = colour[n]; pen.globalAlpha = g * 0.2; pen.beginPath(); pen.arc(w / 2, h / 2, out, a0, a1); const [b0, b1] = arc(r); pen.arc(w / 2, h / 2, r, b1, b0, true); pen.closePath(); pen.fill(); pen.globalAlpha = g; pen.save(); pen.clip();
      grain(pen, w / 2 - out, h / 2 - out, out * 2, out * 2, colour[n], (x, y) => { const [d, , k] = which(x, y); return k === n && d < out && d > r ? 1 - 0.7 * (out - d) / (out - r) : 0; }); pen.restore();
      pen.strokeStyle = colour[n]; pen.lineWidth = 3; pen.beginPath(); pen.arc(w / 2, h / 2, out - 1.5, a0, a1); pen.stroke(); pen.restore();
    });
  });
  const set = (n) => { if (n === over) return; over = n; tell(); it.paint(); host.querySelectorAll('li').forEach((l, k) => l.classList.toggle('dim', n >= 0 && k !== n)); };
  ring.onpointermove = (e) => { const r = ring.getBoundingClientRect(), x = e.clientX - r.left - r.width / 2, y = e.clientY - r.top - r.height / 2, d = Math.hypot(x, y), at = (Math.atan2(x, -y) / 6.28318 + 1) % 1; set(d > 40 && d < 76 ? ends.findIndex((k) => at >= k[0] && at < k[1]) : -1); };
  ring.onpointerleave = () => set(-1); host.querySelectorAll('li').forEach((l, n) => { l.onpointerenter = () => set(n); l.onpointerleave = () => set(-1); });
  return it;
}

// MARK: Figures one by one
export function stats(host, spec) {
  host.classList.add('figure'); host.innerHTML = `${title(spec)}<div class="facts">${spec.items.map(([name, value, delta, up, foot]) => `<div><small>${name}</small><p><strong>${value}</strong><em class="${up ? 'up' : 'down'}">${icon(delta.startsWith('-') ? 'arrow-down-right' : 'arrow-up-right')}${delta}</em></p>${foot ? `<small>${foot}</small>` : ''}</div>`).join('')}</div>`;
}

// MARK: A table that can be ordered, or seen as a chart
const ticks = (v) => `<span class="ticks ${v < 0.4 ? 'low' : v < 0.7 ? 'half' : ''}">${Math.round(v * 100)}%<i>${Array.from({ length: 10 }, (_, k) => `<b${k < Math.round(v * 10) ? ' class="on"' : ''}></b>`).join('')}</i></span>`;
export function table(host, spec) {
  let by = -1, down = true, view = 'table', graph = null; const first = spec.cols.findIndex((c) => c[1]);
  const show = (v, kind) => (kind === 'progress' ? ticks(v) : kind === '$' ? `$${v.toLocaleString('en-US')}` : kind ? money(v, kind === 'n' ? '' : kind) : esc(v));
  const draw = () => {
    graph?.drop(); graph = null; const rows = by < 0 ? spec.rows : [...spec.rows].sort((a, b) => (typeof a[by] === 'number' ? a[by] - b[by] : a[by].localeCompare(b[by])) * (down ? -1 : 1));
    host.innerHTML = `<div class="tabled"><header>${icon('chart-bar')}<strong>${esc(spec.title)}</strong><span class="grow"></span>${first < 0 ? '' : `<div class="views">${[['table', 'rows', 'Table'], ['bar', 'chart-bar', 'Bars'], ['area', 'chart-line', 'Line']].map(([id, i, n]) => `<button type="button" data-view="${id}" aria-label="${n}" title="${n}" aria-pressed="${view === id}">${icon(i)}</button>`).join('')}</div>`}<button type="button" class="ib" data-view="copy" aria-label="Copy the table" title="Copy the table">${icon('copy')}</button></header>${view === 'table' ? `<div class="over"><table><thead><tr>${spec.cols.map(([name, kind], n) => `<th${kind && kind !== 'progress' ? ' class="num"' : ''} aria-sort="${by === n ? (down ? 'descending' : 'ascending') : 'none'}"><button type="button" data-by="${n}">${name}${icon(by === n ? (down ? 'caret-down' : 'caret-up') : 'caret-up-down')}</button></th>`).join('')}</tr></thead><tbody>${rows.map((r) => `<tr>${r.map((v, n) => `<td${spec.cols[n][1] && spec.cols[n][1] !== 'progress' ? ' class="num"' : ''}>${show(v, spec.cols[n][1])}</td>`).join('')}</tr>`).join('')}</tbody></table></div>` : '<div class="as"></div>'}</div>`;
    if (view !== 'table') graph = chart(host.querySelector('.as'), { kind: view, tall: 168, unit: spec.cols[first][1], labels: rows.map((r) => String(r[0])), series: [{ name: spec.cols[first][0], values: rows.map((r) => r[first]) }] }, { bare: true });
  };
  host.addEventListener('click', (e) => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.by) { const n = +b.dataset.by; down = by === n ? !down : true; by = n; draw(); }
    else if (b.dataset.view === 'copy') { navigator.clipboard?.writeText([spec.cols.map((c) => c[0]), ...spec.rows].map((r) => r.join('\t')).join('\n')).catch(() => {}); b.innerHTML = icon('check'); setTimeout(() => { if (b.isConnected) b.innerHTML = icon('copy'); }, 1400); }
    else if (b.dataset.view) { view = b.dataset.view; draw(); }
  });
  draw(); return { drop: () => graph?.drop() };
}
/** What was written in a spreadsheet, that can be taken back. Who shows the sheet listens to `sheet`. */
function keep(host, spec) {
  let on = true; const draw = () => { host.innerHTML = `<div class="kept">${file(spec.title, 22)}<div><strong>${spec.title}</strong><small>${on ? '7 cells written, each with its receipt' : 'As it was before'}</small></div><span class="grow"></span><button type="button" class="pill${on ? '' : ' main'}">${icon(on ? 'arrow-counter-clockwise' : 'check')}${on ? 'Undo' : 'Write them again'}</button></div>`; };
  draw(); host.addEventListener('click', (e) => { if (!e.target.closest('button')) return; on = !on; draw(); host.dispatchEvent(new CustomEvent('sheet', { detail: on, bubbles: true })); });
}
const KINDS = { keep, area: chart, bar: chart, donut, stats, table };
drawWith((host, name) => { const spec = PLOTS[name]; return spec ? KINDS[spec.kind](host, spec) : null; });
