// The panel that picks the model and its effort (typing/picker.rs, typing/effort.rs): the companies at the left, what each one has
// at the right, and under them a bar that goes from blue to violet as the model is asked to think more.
import { CLIENTS, EFFORTS, clientOf } from './data.js';
import { brand, icon } from './parts.js';
import { calm } from './motion.js';
const glide = (el, from, to) => el?.animate([{ opacity: 0, transform: `translateY(${from}px)`, filter: 'blur(3px)' }, { opacity: 1, transform: `translateY(${to}px)`, filter: 'none' }], { duration: calm.matches ? 0 : 220, easing: 'cubic-bezier(.22,1,.36,1)' });

export const picker = () => `<div class="models"><nav>${CLIENTS.map((c) => `<button type="button" data-do="client" data-to="${c.id}" aria-label="${c.name}" title="${c.name}">${brand(c, 19)}</button>`).join('')}<i></i></nav><div><label>${icon('magnifying-glass')}<input data-in="models" placeholder="Search models" aria-label="Search models" autocomplete="off" spellcheck="false"></label><div class="of" role="listbox" aria-label="Models"></div></div></div>
  <div class="effort"><p><strong>Effort</strong> <span></span><b></b></p><label><input type="range" min="0" max="4" step="1" data-in="effort" aria-label="Effort"><i></i>${EFFORTS.map((_, n) => `<u style="--n:${n}"></u>`).join('')}<em></em></label></div>`;

/** Gives `el` its life: `S` keeps what is picked and `changed` hears of it. */
export function pick(el, S, changed) {
  const list = el.querySelector('.of'), box = el.querySelector('[data-in=models]'), word = el.querySelector('.effort b'), range = el.querySelector('[data-in=effort]'); let at = -1, was = null, said = S.effort;
  S.client = clientOf(S.model).id;
  const rows = () => [...list.querySelectorAll('button')], point = (n) => { const all = rows(); at = all.length ? (n + all.length) % all.length : -1; all.forEach((b, i) => b.classList.toggle('at', i === at)); };
  el.fill = (q = box.value) => {
    const low = q.trim().toLowerCase(), mine = CLIENTS.find((c) => c.id === S.client), all = low ? CLIENTS.flatMap((c) => c.models.map((m) => [c, m])).filter(([c, m]) => `${c.name} ${m[0]} ${m[1]}`.toLowerCase().includes(low)) : mine.models.map((m) => [mine, m]), key = low || S.client;
    list.innerHTML = all.map(([c, [name, note]]) => `<button type="button" role="option" data-do="pick" data-to="${name}" aria-selected="${name === S.model}">${brand(c, 16)}<strong>${name}</strong>${name === S.model ? icon('check') : ''}<small>${note}</small></button>`).join('') || '<p class="none">No model by that name</p>';
    if (was && was !== key) rows().forEach((b, n) => b.animate([{ opacity: 0, transform: 'translateX(-6px)' }, { opacity: 1, transform: 'none' }], { duration: calm.matches ? 0 : 200, delay: n * 22, easing: 'cubic-bezier(.22,1,.36,1)', fill: 'backwards' })); was = key; at = -1;
    const n = CLIENTS.findIndex((c) => c.id === S.client); el.style.setProperty('--at', n); el.querySelectorAll('nav button').forEach((b, k) => b.setAttribute('aria-pressed', k === n && !low));
    el.querySelector('.effort p span').textContent = S.model; range.value = S.effort; range.setAttribute('aria-valuetext', EFFORTS[S.effort]); el.style.setProperty('--e', S.effort / 4); el.dataset.effort = S.effort; el.querySelectorAll('.effort u').forEach((u, k) => u.classList.toggle('in', k <= S.effort));
    if (word.textContent !== EFFORTS[S.effort]) { word.textContent = EFFORTS[S.effort]; glide(word, S.effort > said ? 6 : -6, 0); said = S.effort; }
  };
  el.addEventListener('keydown', (e) => { if (e.target === range) return; if (e.key === 'ArrowDown') { e.preventDefault(); point(at + 1); } else if (e.key === 'ArrowUp') { e.preventDefault(); point(at < 0 ? -1 : at - 1); } else if (e.key === 'Enter' && e.target === box) { e.preventDefault(); rows()[Math.max(0, at)]?.click(); } });
  range.addEventListener('input', () => { S.effort = +range.value; el.fill(); changed(); }); box.addEventListener('input', () => el.fill()); el.fill();
}
