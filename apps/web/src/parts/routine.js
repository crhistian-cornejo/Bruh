// Three automations in a card of the front page. Now and then one of them starts, its agent works on it and it rests again.
import { routines } from '../app/data.js';
import { automations } from '../app/pages.js';
import { enliven, lifeOf, nap, until } from '../app/parts.js';
import { calm } from '../app/motion.js';

export default function (el, seen) {
  const all = routines.slice(0, 3).map((r) => ({ ...r })), made = document.createElement('div'), host = el.querySelector('.bruh');
  made.innerHTML = automations(all); host.append(made.querySelector('.box')); enliven(host);
  const rows = [...host.querySelectorAll('.line')];
  rows.forEach((row, n) => {
    const turn = row.querySelector('.switch'); turn.removeAttribute('data-do');
    turn.onclick = () => { all[n].on = !all[n].on; turn.setAttribute('aria-checked', all[n].on); row.classList.toggle('rests', !all[n].on); };
  });
  async function works(n) {
    const row = rows[n], note = document.createElement('small'), face = lifeOf(row.querySelector('[data-face]'));
    note.className = 'busy'; note.innerHTML = '<i class="spins"></i><span>Working</span>'; row.querySelector('.grow').after(note); face?.set({ state: 'work' });
    await nap(4200); note.remove(); face?.set({ state: 'done' }); await nap(1600); face?.set({ state: 'rest' });
  }
  (async () => {
    if (calm.matches) return;
    for (let n = 1; ; n = n % 2 + 1) { await until(seen); await nap(1400); await until(seen); if (all[n].on) await works(n); else await nap(2000); }
  })();
}
