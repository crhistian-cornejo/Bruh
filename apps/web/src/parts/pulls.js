// The page of pull requests of the app (app/pages.js), alive: it filters, opens, shows the changes and merges. Beside it, how many
// there are of each kind. While somebody watches, one passes its checks and goes by itself to the ones that can be merged.
import * as D from '../app/data.js';
import { pulls } from '../app/pages.js';
import { icon, nap, until } from '../app/parts.js';
import { calm } from '../app/motion.js';
const EASE = 'cubic-bezier(.22, 1, .36, 1)', PASSES = 'api#4128';

export default function (el, seen) {
  const page = el.querySelector('.queue'), main = page.querySelector('.main'), piles = el.querySelector('.piles'), S = { pull: null, view: 'open', tab: 'summary', find: null };
  let mine = false;
  const groupOf = (n) => [...main.querySelectorAll('.group')].find((g) => g.querySelector('summary').firstChild.textContent === D.PR_GROUPS[n]);
  const rows = () => new Map([...main.querySelectorAll('.pr')].map((r) => [r.dataset.to, r.getBoundingClientRect().top]));
  function count() {
    for (const b of piles.children) {
      const left = D.pulls.filter((p) => p.state === 'open' && p.group === +b.dataset.pile).length, n = b.lastElementChild; if (n.textContent === String(left)) continue;
      const first = !n.textContent, up = left > +n.textContent; n.textContent = left; b.disabled = !left;
      if (!first && !calm.matches) n.animate([{ transform: `translateY(${up ? 9 : -9}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 420, easing: EASE });
    }
  }
  function draw(turn = 0) { S.one = page.clientWidth < 560; main.innerHTML = pulls(S); page.classList.toggle('inside', !!S.pull); count(); if (turn && !calm.matches) main.lastElementChild.animate([{ opacity: 0, transform: `translateX(${turn * 14}px)` }, { opacity: 1, transform: 'none' }], { duration: 340, easing: EASE }); }
  const shut = () => page.querySelector('.pop')?.remove();

  /** Changes the list and lets each row walk from where it was to where it is. */
  function sort(change) {
    const from = rows(), list = main.querySelector('.list'), at = list?.scrollTop; change(); draw(); const now = main.querySelector('.list'); if (now) now.scrollTop = at;
    if (calm.matches) return;
    for (const row of main.querySelectorAll('.pr')) {
      const was = from.get(row.dataset.to), gap = was == null ? 0 : was - row.getBoundingClientRect().top; if (Math.abs(gap) < 1) continue; const moved = row.dataset.to === PASSES;
      const walk = row.animate([{ transform: `translateY(${gap}px)` }, { transform: 'none' }], { duration: moved ? 900 : 620, easing: moved ? 'cubic-bezier(.5, 0, .1, 1)' : EASE });
      // Solid while it goes over the others
      if (moved) { row.classList.add('flies'); walk.finished.then(() => row.classList.replace('flies', 'came'), () => {}); }
    }
  }
  function show(n) {
    const wait = S.pull || S.view !== 'open' || S.find; if (wait) { Object.assign(S, { pull: null, view: 'open', find: null }); draw(-1); }
    const group = groupOf(n); if (!group) return; group.open = true; const list = main.querySelector('.list');
    list.scrollTo({ top: group.offsetTop - list.offsetTop, behavior: calm.matches ? 'auto' : 'smooth' });
    group.querySelectorAll('.pr').forEach((r, i) => { r.classList.remove('came'); void r.offsetWidth; r.style.setProperty('--late', `${i * 45}ms`); r.classList.add('came'); });
  }

  const acts = {
    pull(_, id) { Object.assign(S, { pull: id, tab: 'summary' }); draw(1); }, back() { S.pull = null; draw(-1); }, view(_, v) { S.view = v; draw(); }, tab(_, t) { S.tab = t; draw(); }, review() { S.tab = 'changes'; draw(); },
    refresh(b) { if (!calm.matches) b.firstElementChild.animate([{ rotate: '0deg' }, { rotate: '360deg' }], { duration: 700, easing: EASE }); },
    merge(b) {
      if (page.querySelector('.pop')) return shut(); const r = b.getBoundingClientRect(), all = page.getBoundingClientRect(), one = (act, i, name, note) => `<button type="button" data-do="${act}">${icon(i)}<span><strong>${name}</strong><small>${note}</small></span></button>`;
      page.insertAdjacentHTML('beforeend', `<div class="pop" style="top:${r.bottom - all.top + 6}px;right:${all.right - r.right}px"><div class="menu">${one('merge-ok', 'git-merge', 'Squash and merge', 'One commit in main')}${one('merge-ok', 'git-branch', 'Merge commit', 'Keeps every commit')}</div></div>`); page.querySelector('.pop button').focus({ preventScroll: true });
    },
    'merge-ok'() { shut(); Object.assign(D.pulls.find((p) => p.id === S.pull), { state: 'merged', ago: 'now', why: '' }); draw(); main.querySelector('.pill.still')?.animate(calm.matches ? [] : [{ scale: .86 }, { scale: 1.05, offset: .5 }, { scale: 1 }], { duration: 460, easing: 'ease-out' }); },
  };
  page.addEventListener('click', (e) => { mine = true; const b = e.target.closest('[data-do]'); if (!e.target.closest('.pop') && b?.dataset.do !== 'merge') shut(); if (b) acts[b.dataset.do]?.(b, b.dataset.to); });
  page.addEventListener('keydown', (e) => { if (e.key === 'Escape' && page.querySelector('.pop')) { shut(); main.querySelector('[data-do=merge]')?.focus(); } });
  page.addEventListener('input', (e) => { mine = true; S.find = e.target.value; const made = document.createElement('div'); made.innerHTML = pulls(S); main.querySelector('.list').replaceWith(made.querySelector('.list')); });

  piles.innerHTML = D.PR_GROUPS.slice(0, 6).map((name, n) => `<button type="button" data-pile="${n}">${name}<span></span></button>`).join('');
  piles.onclick = (e) => { const b = e.target.closest('[data-pile]'); if (b) { mine = true; shut(); show(+b.dataset.pile); } };
  draw();
  (async () => {
    await until(() => { const r = page.getBoundingClientRect(); return seen() && r.top < innerHeight * .5 && r.bottom > innerHeight * .4; }); await nap(1800); if (mine || S.pull) return;
    const p = D.pulls.find((x) => x.id === PASSES); if (p.group !== 3) return; sort(() => Object.assign(p, { group: 1, ago: 'now', checks: [['tests', 'ok'], ['build', 'ok']] }));
  })();
}
