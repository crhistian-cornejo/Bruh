// The code some work has in its hands (crates/ui live_code): it goes by under the light that reads it, stops at each change, and
// the change is written there with a pen. Then its lines leave, whole, as strips that get thin on their way to the row of the step.
import { light, calm } from './motion.js';
import { esc, nap } from './parts.js';
export const LINE = 18, HIGH = 11 * LINE, ANCHOR = 0.42;
const WORDS = /^(import|from|export|default|function|const|let|return|if|else|new|await|async|throw|type|null|true|false|for|of)$/;
/** Colours by what each word is. Enough for what is shown here. */
export function paint(text, css = false) {
  if (css) return esc(text).replace(/^(\s*)([\w-]+)(:)(.*)$/, '$1<i class="c-type">$2</i>$3<i class="c-num">$4</i>');
  let out = '', last = 0;
  for (const m of text.matchAll(/("[^"]*"?)|(\/\/.*)|(<\/?[A-Z]\w*|<\/?[a-z]+|\/>)|\b(\d+(?:\.\d+)?)\b|([A-Za-z_]\w*)(?=\()|([A-Za-z_]\w*)/g)) {
    out += esc(text.slice(last, m.index)); last = m.index + m[0].length;
    const kind = m[1] ? 'str' : m[2] ? 'note' : m[3] ? 'key' : m[4] ? 'num' : WORDS.test(m[0]) ? 'key' : m[5] ? 'call' : /^[A-Z]/.test(m[0]) ? 'type' : '';
    out += kind ? `<i class="c-${kind}">${esc(m[0])}</i>` : esc(m[0]);
  }
  return out + esc(text.slice(last));
}
const out = (t) => 1 - (1 - t) ** 3.4, both = (t) => (t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2);
/** Calls `draw` with how much of `ms` has gone, from 0 to 1, at each frame. */
const during = (ms, draw) => (calm.matches || document.hidden ? (draw(1), Promise.resolve()) : new Promise((done) => { let from = 0; const step = (now) => { from ||= now; const t = Math.min(1, (now - from) / ms); draw(t); t < 1 ? requestAnimationFrame(step) : done(); }; requestAnimationFrame(step); }));
const SPREAD = (all, most) => (all.length <= most ? all : Array.from({ length: most }, (_, k) => all[Math.round(k * (all.length - 1) / (most - 1))]));

export function codebox(host) {
  host.innerHTML = '<div class="reel"></div><canvas class="beam"></canvas>'; host.classList.add('codebox');
  const reel = host.firstChild, beam = { down: HIGH * ANCHOR, speed: 0, strong: 0 }, lamp = light(host.lastChild, () => beam);
  let rows = [], css = false, gone = false, at = 0;
  const row = (text, kind = ' ') => { const e = document.createElement('div'); e.className = 'ln' + (kind === '+' ? ' add' : ''); e.innerHTML = `<b></b><span>${paint(text, css) || ' '}</span>`; e.kind = kind; e.text = text; return e; };
  const count = () => { let n = 0; for (const r of rows) r.firstChild.textContent = r.kind === '-' ? '' : ++n; };
  const put = (n) => { at = n; reel.style.transform = `translateY(${HIGH * ANCHOR - LINE / 2 - n * LINE}px)`; };
  const travel = (to, ms = 380) => { const from = at; return Math.abs(to - from) < 0.02 ? Promise.resolve() : during(ms, (t) => put(from + (to - from) * out(t))); };
  const shine = (to, ms = 220) => { const from = beam.strong; return during(ms, (t) => { beam.strong = from + (to - from) * t; lamp.wake(); if (calm.matches) lamp.draw(); }); };
  function load(lines, isCss) { css = isCss; reel.className = 'reel'; rows = lines.map((l) => row(l)); reel.replaceChildren(...rows); count(); put(0); }
  return {
    host,
    /** Down the file, first slowly and then faster: what was read stays lighter behind the light. */
    async read(text, path, live, pace = 1) {
      load(text.split('\n'), path.endsWith('css')); reel.classList.add('reading'); shine(1);
      const long = rows.length - 1, ms = Math.max(700, long / 15 * 1000) / pace; let last = -1;
      await during(ms, (t) => { if (!live()) return; const n = long * (0.55 * t + 0.45 * t * t); beam.speed = 0.7; put(n); const now = Math.round(n); if (now !== last) { last = now; rows.forEach((r, i) => { r.classList.toggle('now', i === now); r.classList.toggle('read', i < now); }); } });
      beam.speed = 0; shine(0, 300); await nap(160); reel.classList.remove('reading');
    },
    /** `lines` say what goes, what is written and what stays. `target` is the row of the step, and `told` hears the count. */
    async edit(lines, path, live, { target, told = () => {}, pace = 1 } = {}) {
      load(lines.filter((l) => l[0] !== '+').map((l) => l[1]), path.endsWith('css'));
      if (!rows.length) reel.replaceChildren();
      let n = 0, add = 0, del = 0, i = 0; const bars = [];
      while (i < lines.length && live()) {
        if (lines[i][0] === ' ') { n++; i++; continue; }
        const cut = [], fresh = [], start = n;
        for (; i < lines.length && lines[i][0] !== ' '; i++) (lines[i][0] === '-' ? cut : fresh).push(lines[i][1]);
        reel.classList.add('editing'); await travel(start, 360 / pace); if (!live()) break;
        const old = rows.slice(start, start + cut.length); old.forEach((r) => { r.kind = '-'; r.classList.add('del', 'hot'); }); del += cut.length; count(); if (cut.length) { told(add, del); await nap(230 / pace); }
        const made = []; await write(fresh, start + cut.length, made, (k) => told(add + k, del), live, pace); add += fresh.length; told(add, del);
        await nap(350 / pace); if (!live()) break;
        if (target) leave([...old, ...made], target, bars);
        settle(old, made); rows = rows.filter((r) => !old.includes(r)); count(); n = start + made.length;
        await nap(260 / pace);
      }
      reel.classList.remove('editing'); await nap(320 / pace);
    },
    drop() { if (!gone) { gone = true; lamp.drop(); } },
  };

  /** The new lines open and are written one after the other, at the pace of a pen and not of a clock. */
  async function write(texts, from, made, told, live, pace) {
    if (!texts.length) return;
    const all = texts.reduce((a, t) => a + Math.max(1, t.length), 0), ms = Math.max(320, Math.min(1500, all / 420 * 1000)) / pace, first = at; let shown = 0, k = -1, now;
    await during(ms, (t) => {
      if (!live()) return; const pen = Math.round(all * t);
      for (;;) {
        if (!now) { if (k + 1 >= texts.length) break; k++; now = row('', '+'); now.text = texts[k]; now.classList.add('in', 'hot'); const next = rows[from + k]; next ? next.before(now) : reel.append(now); rows.splice(from + k, 0, now); made.push(now); count(); now.getBoundingClientRect(); now.classList.remove('in'); told(k + 1); }
        const long = Math.max(1, texts[k].length), here = Math.min(long, pen - shown);
        if (here < long) { now.lastChild.innerHTML = paint(texts[k].slice(0, here), css) + '<u></u>'; break; }
        now.lastChild.innerHTML = paint(texts[k], css) || ' '; shown += long; now = null;
      }
      put(first + (from + Math.max(0, k) - first) * both(Math.min(1, t * 1.15)));
    });
    for (; k + 1 < texts.length && live();) { k++; const r = row(texts[k], '+'); r.classList.add('hot'); rows.splice(from + k, 0, r); made.push(r); (rows[from + k + 1] ? rows[from + k + 1].before(r) : reel.append(r)); }
    count();
  }
  /** What went closes; what was written loses its colour. */
  function settle(old, made) { setTimeout(() => { old.forEach((r) => r.classList.add('in')); made.forEach((r) => r.classList.remove('add', 'hot')); setTimeout(() => old.forEach((r) => r.remove()), calm.matches ? 0 : 320); }, calm.matches ? 0 : 120); }
  /** Each line leaves as wide as the box and arrives as a bar of two pixels, right after the name of its file. */
  function leave(all, target, bars) {
    const spot = target.querySelector('.bars'), room = target.closest('.work'); if (!spot || !room) return;
    const base = room.getBoundingClientRect(), box = host.getBoundingClientRect();
    for (const [k, r] of SPREAD(all.filter((r) => r.text?.trim()), 4).entries()) {
      const bar = document.createElement('i'), lead = r.text.match(/^\s*/)[0].length; bar.className = r.kind === '-' ? 'bad' : '';
      bar.style.left = `${Math.min(0.5, lead / 40) * 24}px`; bar.style.width = `${Math.max(0.2, Math.min(1, (r.text.length - lead) / 64)) * 24}px`; bars.push(bar);
      while (bars.length > 5) bars.shift().remove();
      spot.append(bar); bars.forEach((b, n) => { b.style.top = `${11 - (bars.length - 1) * 1.6 + n * 3.2 - 1}px`; });
      if (calm.matches) continue;
      const a = r.getBoundingClientRect(), b = bar.getBoundingClientRect(), y0 = Math.min(box.bottom - LINE, Math.max(box.top, a.top)) - base.top, x0 = box.left - base.left, w0 = box.width, x1 = b.left - base.left, y1 = b.top - base.top, strip = document.createElement('i');
      strip.className = `strip${r.kind === '-' ? ' bad' : ''}`; room.append(strip); bar.style.opacity = 0;
      const frames = Array.from({ length: 21 }, (_, i) => { const t = i / 20, up = out(t), side = out(Math.min(1, t * 1.25)); return { left: `${x0 + (x1 - x0) * side}px`, width: `${w0 + (b.width - w0) * side}px`, top: `${y0 + (y1 - y0) * up}px`, height: `${LINE + (2 - LINE) * up}px`, opacity: 0.16 + 0.76 * up }; });
      strip.animate(frames, { duration: 560, delay: k * 20, fill: 'backwards' }).finished.catch(() => {}).then(() => { strip.remove(); bar.style.opacity = ''; });
    }
  }
}
