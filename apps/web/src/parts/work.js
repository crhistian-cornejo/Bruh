// Work with documents: what is asked at one side, and the papers at the other. While a file is read the light goes down it, a
// citation opens its page, and a sheet is filled cell by cell.
import { play } from '../app/turn.js';
import { esc, enliven, icon, nap, until, file } from '../app/parts.js';
import { tail, calm } from '../app/motion.js';
import { budget } from '../app/budget.js';
import { JOBS, PAPERS, nameTag } from '../app/papers.js';
import '../app/figures.js';

export default function (el, seen) {
  const tabs = el.querySelector('.switcher'), bench = el.querySelector('.bench'), talk = bench.querySelector('.talk'), nav = bench.querySelector('nav'), view = bench.querySelector('.open'), given = bench.querySelector('.given'), follow = tail(talk);
  let turn = null, round = 0, own = false, shown = null;
  tabs.innerHTML = JOBS.map((j, n) => `<button type="button" data-job="${n}">${file(j.docs.at(-1), 17)}${j.name}</button>`).join('');
  const sheets = new Map();
  function open(name) {
    if (shown === name) return; shown = name; nav.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', b.dataset.doc === name));
    if (!sheets.has(name)) { const d = document.createElement('div'); d.className = name.endsWith('xlsx') ? 'as-sheet' : 'as-pages'; d.innerHTML = PAPERS[name](); sheets.set(name, d); }
    view.replaceChildren(sheets.get(name)); view.scrollTop = 0; tell(); if (!calm.matches) view.firstChild.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.22,1,.36,1)' });
  }
  // MARK: The viewer of a PDF: which page is in sight, and how large
  const viewer = bench.querySelector('.viewer'), tells = viewer.querySelector('.tells'), leaves = () => [...view.querySelectorAll('.leaf')]; let zoom = 1;
  function tell() {
    const all = leaves(), middle = view.scrollTop + view.clientHeight * 0.4, now = all.findLast((l) => l.offsetTop <= middle) ?? all[0]; viewer.hidden = !now;
    if (now) viewer.querySelector('output').textContent = `${now.dataset.page} of ${now.dataset.of}`;
  }
  view.addEventListener('scroll', tell, { passive: true });
  viewer.addEventListener('click', (e) => { const z = e.target.closest('[data-zoom]'); if (!z) return; zoom = Math.max(0.64, Math.min(1.5625, zoom * z.dataset.zoom)); view.style.setProperty('--zoom', zoom); tell(); });
  const soft = (t) => t * t * (3 - 2 * t);
  /** The light goes down the page and up again, then to the next one, and what it was looking for lights up as it is found (outputs/reading.rs). */
  async function scan(name, ms) {
    open(name); if (calm.matches) return; const d = sheets.get(name), me = round, all = leaves(), pages = all.length ? all : [view.parentElement], each = ms / pages.length;
    for (const leaf of pages) {
      const beam = document.createElement('i'), marks = [...leaf.querySelectorAll('mark')], paper = all.length > 0; beam.className = 'scan'; leaf.append(beam);
      if (paper) { tells.classList.add('on'); tells.firstChild.textContent = `Reading page ${leaf.dataset.page}`; }
      const from = performance.now(), start = view.scrollTop, deep = view.scrollHeight - view.clientHeight;
      await new Promise((done) => {
        const step = (now) => {
          const t = Math.min(1, (now - from) / each), down = t < 0.56, at = down ? soft(t / 0.56) : 1 - soft((t - 0.56) / 0.44), glow = Math.min(1, t * 9, (1 - t) * 9), high = leaf.clientHeight;
          beam.style.transform = `translateY(${(paper ? 0 : 46) + at * (high - (paper ? 0 : 46))}px) scaleY(${down ? 1 : -1})`; beam.style.opacity = glow;
          for (const m of marks) m.style.setProperty('--near', glow * Math.max(0.12, 1 - Math.abs((m.offsetTop + m.offsetHeight / 2) / high - at) * 5));
          const goal = paper ? Math.max(0, Math.min(deep, leaf.offsetTop - 22 + Math.max(0, high + 44 - view.clientHeight) * at)) : deep * at; view.scrollTop = start + (goal - start) * Math.min(1, soft(Math.min(1, t * 4)));
          if (t < 1 && me === round && d.isConnected) requestAnimationFrame(step); else done();
        }; requestAnimationFrame(step);
      });
      beam.remove(); marks.forEach((m) => m.style.removeProperty('--near')); if (me !== round || !d.isConnected) break;
    }
    tells.classList.remove('on'); if (me === round && !all.length) view.scrollTo({ top: 0, behavior: 'smooth' });
  }
  async function fill(on, ms = 0) { open('budget.xlsx'); const me = round; return budget(sheets.get('budget.xlsx'), on, ms, () => me === round); }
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
    const ok = await turn.ended; if (!ok || !on()) return; for (const c of column.querySelectorAll('.cite')) for (const d of sheets.values()) d.querySelector(`[data-mark="${c.dataset.cite}"]`)?.classList.add('cited'); await nap(700); if (on()) point(j.cite);
  }
  tabs.onclick = (e) => { const b = e.target.closest('button'); if (b) { own = true; job(+b.dataset.job); } };
  bench.addEventListener('pointerdown', () => { own = true; });
  bench.addEventListener('click', (e) => { const c = e.target.closest('[data-cite]'), d = e.target.closest('[data-doc]'); if (c) point(c.dataset.cite); else if (d) open(d.dataset.doc); });
  bench.addEventListener('sheet', (e) => { round += 0; fill(e.detail, e.detail ? 900 : 0); }); enliven(bench);
  (async () => { for (let n = 0; ; n = (n + 1) % JOBS.length) { await until(seen); if (own) return; await job(n); await nap(9000); await until(seen); if (own || calm.matches) return; } })();
}
