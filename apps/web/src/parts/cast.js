// The faces, big: they look at the pointer. A press asks them something, and they answer as they do in the app.
import { agent } from '../figure/figure.js';
import { agents } from '../app/data.js';
import { esc, enliven, nap, until } from '../app/parts.js';
import { MEETINGS, TALKS } from '../app/talks.js';
import { play } from '../app/turn.js';
import { head } from '../app/rooms.js';
import { tail } from '../app/motion.js';
export default function (el, seen) {
  const lives = new Map(), room = el.querySelector('.room'), column = room.querySelector('.column'), follow = tail(room), turns = new Map(), done = {}; let mine = false, round = 0;
  el.querySelectorAll('canvas[data-tone]').forEach((c) => lives.set(c.closest('button').dataset.who, agent(c, { tone: +c.dataset.tone, state: 'rest' })));
  const bubble = (text) => { column.insertAdjacentHTML('beforeend', `<div class="mine blue in"><p>${esc(text)}</p></div>`); while (column.children.length > 9) column.firstElementChild.remove(); follow(true); };
  async function answer(id, script) {
    const a = agents.find((x) => x.id === id), it = lives.get(id), b = el.querySelector(`[data-who=${id}]`), me = round; if (turns.get(id)?.live) return; it.set({ state: 'work' }); b.classList.add('on');
    const run = play(column, script, { model: a.model, head: head(a), plain: true, seen, scroll: follow }); turns.set(id, run); enliven(column); await run.ended; it.set({ state: 'done' }); b.classList.remove('on'); setTimeout(() => { if (!run.live) it.set({ state: 'rest' }); }, 2600); return me === round;
  }
  el.querySelectorAll('[data-who]').forEach((b) => { b.onclick = () => { mine = true; const id = b.dataset.who, all = TALKS[id], n = done[id] = ((done[id] ?? -1) + 1) % all.length; lives.get(id).poke(); if (turns.get(id)?.live) return; round++; bubble(all[n].ask); answer(id, all[n].script); }; });
  (async () => { await until(seen); const { ask, all } = MEETINGS.launch[0]; bubble(ask); await Promise.all(all.map(async (x, n) => { await nap(500 + n * 1600); if (!mine) await answer(x.agent, x.script); })); })();
}
