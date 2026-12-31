// The automations of the app (app/pages.js), alive: something arrives, its agent works on it and rests again. Any can be run, stopped,
// turned off or added from the ideas.
import * as D from '../app/data.js';
import { automations } from '../app/pages.js';
import { enliven, icon, lifeOf, nap, until } from '../app/parts.js';
import { calm } from '../app/motion.js';
const EASE = 'cubic-bezier(.22,1,.36,1)';

export default function (el, seen) {
  const all = D.routines.map((r) => ({ ...r })), busy = new Map(), looked = () => seen() && el.parentElement.classList.contains('on');
  let own = false;
  const rows = () => [...el.querySelectorAll('.box:not(.ideas) .line')];
  function dress(row, n) {
    const on = busy.has(all[n]), note = row.querySelector('small') ?? row.querySelector('.grow').insertAdjacentElement('afterend', document.createElement('small')), go = row.querySelector('[data-run]') ?? row.querySelector('.switch').insertAdjacentElement('beforebegin', Object.assign(document.createElement('button'), { type: 'button', className: 'ib' }));
    go.dataset.run = n; go.innerHTML = icon(on ? 'stop' : 'play'); go.ariaLabel = go.title = on ? 'Stop' : 'Run now';
    note.innerHTML = on ? '<i class="spins"></i>Working' : all[n].next && all[n].on ? all[n].next : ''; note.classList.toggle('busy', on);
    row.classList.toggle('rests', !all[n].on && !on); lifeOf(row.querySelector('[data-face]'))?.set({ state: on ? 'work' : 'rest' });
  }
  function draw() {
    const ideas = D.moreRoutines.filter(([name]) => !all.some((r) => r.name === name));
    el.innerHTML = automations(all); el.querySelector('[data-do=back]')?.remove(); el.querySelector('.lead h4').textContent = `${all.filter((r) => r.on).length} active`;
    if (ideas.length) el.querySelector('.foot').insertAdjacentHTML('beforebegin', `<h4>Ideas to start with</h4><div class="box ideas">${ideas.map(([name, when]) => `<button type="button" class="line" data-idea="${name}"><span class="slot">${icon('clock-countdown')}</span><span><strong>${name}</strong><br>${when}</span><span class="grow"></span>${icon('plus')}</button>`).join('')}</div>`);
    enliven(el); rows().forEach(dress);
  }
  const redo = (one) => { const n = all.indexOf(one), row = rows()[n]; if (row) dress(row, n); };
  function stop(one) { clearTimeout(busy.get(one)); busy.delete(one); redo(one); }
  function run(one, ms = 4600) { if (busy.has(one)) return stop(one); busy.set(one, setTimeout(() => stop(one), ms)); redo(one); }
  function add(name) {
    if (all.some((r) => r.name === name)) return; all.push({ name, when: D.moreRoutines.find((r) => r[0] === name)[1], on: true }); draw();
    const row = rows().at(-1); if (!calm.matches) row.animate([{ height: 0, minHeight: 0, opacity: 0, paddingBlock: 0 }, { height: `${row.offsetHeight}px`, minHeight: 0, opacity: 1 }], { duration: 420, easing: EASE });
  }
  el.addEventListener('click', (e) => {
    const t = e.target.closest('button'); if (!t) return; own = true;
    if (t.dataset.run) run(all[t.dataset.run]);
    else if (t.dataset.idea) add(t.dataset.idea);
    else if (t.dataset.do === 'toggle') { const one = all[t.dataset.to]; one.on = !one.on; t.setAttribute('aria-checked', one.on); el.querySelector('.lead h4').textContent = `${all.filter((r) => r.on).length} active`; if (!one.on && busy.has(one)) stop(one); else redo(one); }
    else if (t.dataset.do === 'routine') { const idea = el.querySelector('[data-idea]'); if (idea) add(idea.dataset.idea); }
  });
  draw();
  (async () => {
    if (calm.matches) return;
    for (let n = 1; ; n = n % 3 + 1) { await until(looked); await nap(1700); await until(looked); if (own) return; run(all[n]); await nap(3200); }
  })();
}
