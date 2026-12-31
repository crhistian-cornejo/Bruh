// The conversations with an agent or a group. Whoever comes in sees one happen: it is asked, the steps go by, the answer is written,
// and then the next question types itself. The moment the visitor writes, the rest is theirs.
import * as D from './data.js';
import { MEETINGS, TALKS, answerOf, meetingOf } from './talks.js';
import { esc, face, enliven, nap, until, lifeOf } from './parts.js';
import { play } from './turn.js';
import { calm, tail } from './motion.js';
const agentOf = (id) => D.agents.find((a) => a.id === id), groupOf = (id) => D.groups.find((g) => g.id === id);
export const trio = (who, size, more = '') => `<span class="trio ${more}${who.length === 2 ? ' two' : ''}" style="--h:${size}px">${who.slice(0, 3).map((id, n) => `<span style="--n:${n}">${face(agentOf(id).tone, size, { portrait: agentOf(id).portrait })}</span>`).join('')}</span>`;
export const head = (a, state = 'work') => `<div class="who">${face(a.tone, 20, { state, portrait: a.portrait })}<strong>${a.name}</strong><small>${a.model}</small></div>`;

/** `looking` says whether this room is the one in front, `field` is where one writes, `rail` hears
 * which room is at work and `speaks` who is answering in it. */
export function rooms({ looking, field, rail, sent, speaks = () => {} }) {
  const all = new Map();
  function open(id, isGroup) {
    const it = isGroup ? groupOf(id) : agentOf(id), node = document.createElement('div'); node.className = 'talk scroll personal';
    node.innerHTML = `<div class="column"><div class="badge">${isGroup ? trio(it.who, 22, 'big') : `<span class="disc">${face(it.tone, 30, { model: it.model, portrait: it.portrait })}</span>`}<div><strong>${it.name}</strong><small>${isGroup ? it.who.map((x) => agentOf(x).name).join(', ') : `${it.model}${it.effort ? ` · ${it.effort}` : ''}`}</small></div></div></div>`;
    const room = { id, it, isGroup, node, own: false, dead: false, did: 0, busy: 0, runs: new Set(), follow: tail(node) }; all.set(id, room); perform(room); return room;
  }
  const auto = (r) => !r.own && !r.dead, column = (r) => r.node.firstElementChild;
  const works = (r, n) => { r.busy += n; r.node.querySelector('.trio')?.classList.toggle('on', r.busy > 0); lifeOf(r.node.querySelector('.disc [data-face]'))?.set({ state: r.busy ? 'work' : 'rest' }); rail(r.id, r.busy > 0, r.last); };
  const bubble = (r, text) => { column(r).querySelector('.none')?.remove(); column(r).insertAdjacentHTML('beforeend', `<div class="mine blue in"><p>${esc(text)}</p></div>`); r.follow(true); };
  /** Everyone who answers starts a little after the one before, as people do. */
  const answer = (r, all) => Promise.all(all.map(async ({ agent, script }, n) => {
    await nap(calm.matches ? 0 : 420 + n * 1500); if (r.dead) return;
    const a = agentOf(agent), said = script.at(-1).text.split('\n')[0].replace(/[*`]/g, ''); works(r, 1); speaks(agent, true);
    const run = play(column(r), script, { model: a.model, head: head(a), plain: true, seen: () => r.dead || (r.own ? true : looking(r)), scroll: r.follow }); r.runs.add(run); await run.ended; r.runs.delete(run); speaks(agent, false);
    if (r.isGroup) Object.assign(r.it, { ago: 'now', last: `${a.name}: ${said}` }); else r.it.last = said; r.last = r.isGroup ? r.it.last : said; works(r, -1);
  }));
  async function type(r, text) {
    const f = field(); if (!f) return; for (let n = 1; n <= text.length && auto(r) && looking(r); n++) { f.value = text.slice(0, n); f.dispatchEvent(new Event('input', { bubbles: true })); await nap(text[n - 1] === ' ' ? 54 : 30); }
    await nap(380); if (auto(r)) { f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true })); sent(); }
  }
  async function perform(r) {
    const script = r.isGroup ? MEETINGS[r.id] : TALKS[r.id]; if (!script) { column(r).insertAdjacentHTML('beforeend', `<p class="none">${esc(r.it.role ?? 'Say hello to the group')}</p>`); return; }
    for (const [n, t] of script.entries()) {
      await until(() => r.dead || looking(r)); if (n) { await nap(2400); await until(() => r.dead || r.own || looking(r)); if (!auto(r)) return; await type(r, t.ask); }
      if (!auto(r)) return; bubble(r, t.ask); await answer(r, t.all ?? [{ agent: r.id, script: t.script }]); r.did = n + 1;
    }
  }
  return {
    /** The room as it was if the visitor wrote in it; if not, it happens again. */
    enter(id, isGroup) { const r = all.get(id); return r && r.own && !r.dead ? r : open(id, isGroup); },
    leave(id) { const r = all.get(id); if (r && !r.own) { r.dead = true; r.runs.forEach((x) => x.stop(true)); all.delete(id); rail(id, false); } },
    take(id) { const r = all.get(id); if (r) r.own = true; },
    ask(id, text) { const r = all.get(id); if (!r) return; r.own = true; bubble(r, text); return answer(r, r.isGroup ? meetingOf(r.it, text, agentOf) : [{ agent: id, script: answerOf(r.it, text) }]); },
    of: (id) => all.get(id),
  };
}
