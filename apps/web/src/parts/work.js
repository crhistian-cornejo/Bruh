// Work with documents: what is asked at one side, and the papers at the other. While a file is read the light goes down it, a
// citation opens its page, and a sheet is filled cell by cell.
import { play } from '../app/turn.js';
import { esc, enliven, icon, nap, until, file } from '../app/parts.js';
import { tail, calm } from '../app/motion.js';
import { BUDGET, JOBS, PAPERS, nameTag } from '../app/papers.js';
import '../app/figures.js';
const usd = (n) => `${n < 0 ? '−' : ''}$${Math.abs(n).toLocaleString('en-US')}`;

export default function (el, seen) {
  const tabs = el.querySelector('.switcher'), bench = el.querySelector('.bench'), talk = bench.querySelector('.talk'), nav = bench.querySelector('nav'), view = bench.querySelector('.open'), given = bench.querySelector('.given'), follow = tail(talk);
  let turn = null, round = 0, own = false, shown = null;
  tabs.innerHTML = JOBS.map((j, n) => `<button type="button" data-job="${n}">${file(j.docs.at(-1), 17)}${j.name}</button>`).join('');
  const sheets = new Map();
  function open(name) {
    if (shown === name) return; shown = name; nav.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', b.dataset.doc === name));
    if (!sheets.has(name)) { const d = document.createElement('div'); d.className = name.endsWith('xlsx') ? 'as-sheet' : 'as-pages'; d.innerHTML = PAPERS[name](); sheets.set(name, d); }
    view.replaceChildren(sheets.get(name)); view.scrollTop = 0; if (!calm.matches) view.firstChild.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.22,1,.36,1)' });
  }
  /** The light that reads: it takes as long as the step. */
  async function scan(name, ms) {
    open(name); if (calm.matches) return; const d = sheets.get(name), beam = document.createElement('i'), deep = view.scrollHeight - view.clientHeight; beam.className = 'scan'; view.parentElement.append(beam); const from = performance.now(), me = round;
    await new Promise((done) => { const step = (now) => { const t = Math.min(1, (now - from) / ms), e = t * t * (3 - 2 * t); beam.style.top = `${46 + e * (view.clientHeight - 20)}px`; beam.style.opacity = Math.min(1, t * 8, (1 - t) * 8); view.scrollTop = deep * e; t < 1 && me === round && d.isConnected ? requestAnimationFrame(step) : done(); }; requestAnimationFrame(step); }); beam.remove();
    if (me === round && deep > 0) view.scrollTo({ top: 0, behavior: 'smooth' });
  }
  const cell = (id) => sheets.get('budget.xlsx')?.querySelector(`[data-cell="${id}"]`);
  const totals = (n) => { const spent = BUDGET.slice(0, n).reduce((a, b) => a + b[2], 0), left = BUDGET.slice(0, n).reduce((a, b) => a + b[1] - b[2], 0); cell('st').textContent = n ? usd(spent) : ''; cell('lt').textContent = n ? usd(left) : ''; };
  async function fill(on, ms = 0) {
    open('budget.xlsx'); const me = round; if (!on) { BUDGET.forEach((_, i) => { for (const k of ['s', 'l']) { cell(k + i).textContent = ''; cell(k + i).classList.remove('wrote', 'over-it'); } cell(`s${i}`).classList.add('gap'); }); return totals(0); }
    for (const [i, [, plan, spent]] of BUDGET.entries()) {
      if (me !== round) return; const a = cell(`s${i}`), b = cell(`l${i}`); a.classList.remove('gap', 'wrote'); void a.offsetWidth; a.classList.add('wrote');
      const text = usd(spent), each = ms / BUDGET.length * 0.6 / text.length; for (let n = 1; n <= text.length; n++) { a.textContent = text.slice(0, n); if (each > 4) await nap(each); }
      b.textContent = usd(plan - spent); b.classList.toggle('over-it', spent > plan); totals(i + 1); if (ms) await nap(ms / BUDGET.length * 0.28);
    }
  }
  /** Opens the paper where a citation says, and lights the words. */
  function point(id) {
    const name = [...new Set([...JOBS.flatMap((j) => j.docs)])].find((d) => PAPERS[d]().includes(`data-mark="${id}"`)); if (!name) return; open(name);
    const m = sheets.get(name).querySelector(`[data-mark="${id}"]`); view.querySelectorAll('mark.lit').forEach((x) => x.classList.remove('lit')); const o = view.getBoundingClientRect(), r = m.getBoundingClientRect(); view.scrollTo({ top: view.scrollTop + r.top - o.top - view.clientHeight * 0.36, behavior: calm.matches ? 'instant' : 'smooth' }); requestAnimationFrame(() => m.classList.add('lit'));
    el.querySelectorAll('.cite').forEach((c) => c.setAttribute('aria-pressed', c.dataset.cite === id));
  }
  async function job(n) {
    const me = ++round, on = () => me === round, j = JOBS[n]; turn?.stop(true); tabs.querySelectorAll('button').forEach((b, k) => b.setAttribute('aria-pressed', k === n));
    const column = talk.querySelector('.column'); column.textContent = ''; shown = null; sheets.clear(); nav.innerHTML = j.docs.map((d) => `<button type="button" data-doc="${d}">${nameTag(d)}</button>`).join(''); open(j.docs[0]);
    given.innerHTML = `<div class="entry"><div class="chips-in">${j.docs.map((d) => `<span>${nameTag(d)}</span>`).join('')}</div><p></p><button type="button" class="send" aria-hidden="true" tabindex="-1">${icon('arrow-up')}</button></div>`; const p = given.querySelector('p'), go = given.querySelector('.send'), all = j.ask;
    for (let i = 1; i <= all.length && on(); i++) { p.textContent = all.slice(0, i); go.classList.add('ready'); if (!calm.matches) await nap(all[i - 1] === ' ' ? 40 : 22); } if (!on()) return; await nap(360); if (!on()) return;
    p.textContent = 'Ask about these files'; p.className = 'soft'; go.classList.remove('ready'); given.querySelector('.chips-in').remove();
    column.innerHTML = `<div class="mine in"><div class="chips-in">${j.docs.map((d) => `<span>${nameTag(d)}</span>`).join('')}</div><p>${esc(all)}</p></div>`; follow(true);
    turn = play(column, j.script, { model: 'Opus 5.6', plain: true, seen, scroll: follow, onStep: (kind, name, ms) => { if (!on()) return; if (kind === 'read') scan(name, ms); else if (kind === 'sheet') fill(true, ms); } });
    const ok = await turn.ended; if (!ok || !on()) return; await nap(700); if (on()) point(j.cite);
  }
  tabs.onclick = (e) => { const b = e.target.closest('button'); if (b) { own = true; job(+b.dataset.job); } };
  bench.addEventListener('pointerdown', () => { own = true; });
  bench.addEventListener('click', (e) => { const c = e.target.closest('[data-cite]'), d = e.target.closest('[data-doc]'); if (c) point(c.dataset.cite); else if (d) open(d.dataset.doc); });
  bench.addEventListener('sheet', (e) => { round += 0; fill(e.detail, e.detail ? 900 : 0); }); enliven(bench);
  (async () => { for (let n = 0; ; n = (n + 1) % JOBS.length) { await until(seen); if (own) return; await job(n); await nap(9000); await until(seen); if (own || calm.matches) return; } })();
}
