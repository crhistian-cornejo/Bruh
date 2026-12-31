// «@» in the composer: whoever is called is offered as it is typed, goes into the words with its face, and answers (crew/mention.rs).
import { agents, chats, TONES } from '../app/data.js';
import { calm } from '../app/motion.js';
import { enliven, face, icon, stream, until } from '../app/parts.js';
const ROW = 34, MOST = 3;
const logo = (name, from, kind) => ({ name, type: 'app', kind, sign: `<img src="/assets/app/${from}" alt="">` });
const ALL = [
  ...agents.map((a) => ({ name: a.name, type: 'agent', tone: a.tone, kind: `Agent · ${a.model}`, sign: face(a.tone, 21, { model: a.model }) })),
  ...chats.slice(0, 5).map((c) => ({ name: c.title, type: 'thread', kind: 'Thread · Finished', sign: icon('chat-circle') })),
  ...[['Slack', 'slack'], ['Gmail', 'gmail'], ['Google Calendar', 'google-calendar'], ['Google Drive', 'google-drive'], ['Notion', 'notion'], ['GitHub', 'github']].map(([n, f]) => logo(n, `${f}.webp`, 'Connector')),
  logo('Excel', 'excel.svg', 'App'), logo('Word', 'word.svg', 'App'),
];
// What is typed after each «@», and how many times the arrow goes down before it is chosen
const SAYS = [{ typed: '', down: 1 }, ' make ', { typed: 'we' }, ' easier to read and post it in ', { typed: 'sl' }];

/** The best first: the whole name, how it begins, one of its words, and the rest. */
function search(typed) {
  const wanted = typed.toLowerCase(); if (!wanted) return ALL;
  return ALL.map((one) => { const name = one.name.toLowerCase(), at = name.indexOf(wanted); return [at < 0 ? 9 : name === wanted ? 0 : !at ? 1 : name[at - 1] === ' ' ? 2 : 3, one]; }).filter((f) => f[0] < 9).sort((a, b) => a[0] - b[0]).map((f) => f[1]);
}
const called = (one) => { const s = document.createElement('span'); s.className = `call ${one.type}`; if (one.tone !== undefined) s.style.setProperty('--tone', TONES[one.tone]); s.innerHTML = `${one.type === 'agent' ? face(one.tone, 15) : one.type === 'thread' ? icon('chat-circle') : '@'}${one.name}`; return s; };

export default function (el, seen) {
  const draft = el.querySelector('.draft'), sheet = el.querySelector('.calls'), list = el.querySelector('.offers'), spot = el.querySelector('.spot'), spoken = el.querySelector('.spoken'), send = el.querySelector('.send');
  const rows = new Map(), caret = document.createElement('u'); let found = [], at = 0, taken = null;
  const nap = async (ms) => { await new Promise((go) => setTimeout(go, ms)); await until(seen); };
  const go = (n) => { at = n; spot.style.transform = `translateY(${n * ROW}px)`; };
  function row(one) {
    if (rows.has(one)) return rows.get(one);
    const r = document.createElement('div'); r.className = 'offer'; r.innerHTML = `<span>${one.sign}</span><strong>${one.name}</strong><small>${one.kind}</small>`;
    r.onpointermove = () => { const n = found.indexOf(one); if (n >= 0 && n !== at) go(n); }; r.onclick = () => { taken = one; };
    rows.set(one, r); return r;
  }
  function offer(typed) {
    const before = new Set(found); found = search(typed).slice(0, MOST); go(0); sheet.classList.add('on');
    before.forEach((one) => { if (!found.includes(one)) rows.get(one).remove(); });
    found.forEach((one, n) => { const r = row(one), fresh = !r.isConnected; if (fresh) { list.append(r); if (before.size && !calm.matches) r.animate([{ opacity: 0 }, { opacity: 1 }], 220); } r.style.transform = `translateY(${n * ROW}px)`; });
    list.style.height = `${found.length * ROW - 2}px`; enliven(list);
  }
  const shut = () => { sheet.classList.remove('on'); };
  const write = async (text, into, stop = () => false) => { for (const c of text) { if (stop()) return; into.textContent += c; await nap(c === ' ' ? 62 : 38); } };
  function put(word, one) { const c = called(one); word.replaceWith(c); enliven(draft); if (!calm.matches) c.animate([{ transform: 'scale(.86)', opacity: .2 }, { transform: 'none', opacity: 1 }], { duration: 320, easing: 'cubic-bezier(.3,1.35,.45,1)' }); }

  async function call({ typed, down = 0 }) {
    const word = document.createElement('span'); word.textContent = '@'; caret.before(word); taken = null; found = []; list.querySelectorAll('.offer').forEach((r) => r.remove()); offer('');
    const rest = async (ms) => { for (let left = ms; left > 0 && !taken; left -= 60) await nap(60); };
    await rest(typed ? 620 : 1000);
    for (const c of typed) { if (taken) break; word.textContent += c; offer(word.textContent.slice(1)); await rest(330); }
    for (let n = 0; n < down && !taken; n++) { go(at + 1); await rest(420); }
    await rest(760); const one = taken ?? found[at]; put(word, one); shut(); return one;
  }
  /** Who was called answers, and the thread and the app of the message are what it works with. */
  async function answer(who, all) {
    const names = (type, or) => all.find((o) => o.type === type)?.name ?? or, thread = names('thread', 'the message'), app = names('app', '');
    const lead = who ? `${face(who.tone, 19, { state: 'work' })}<strong>${who.name}</strong>` : `<img src="/assets/claude.svg" width="15" height="15" alt=""><strong>Claude Opus 5.6</strong>`;
    spoken.insertAdjacentHTML('beforeend', `<div class="turn"><div class="who">${lead}</div><div class="line"><canvas data-matrix="read"></canvas><span class="shine">Reading ${thread}</span></div></div>`); enliven(spoken);
    const turn = spoken.lastElementChild, line = turn.querySelector('.line'), shine = line.querySelector('.shine'); if (!calm.matches) turn.animate([{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], { duration: 360, easing: 'cubic-bezier(.22,1,.36,1)' });
    await nap(1900); shine.textContent = 'Editing the summary'; await nap(1900); if (app) { shine.textContent = `Using ${app}`; await nap(1500); }
    const said = document.createElement('div'); said.className = 'said'; said.innerHTML = `<p>Done. The totals come first now${app ? `, and it’s in ${app}` : ''}.</p>`; line.replaceWith(said); await stream(said, { live: () => said.isConnected });
  }
  async function round() {
    draft.replaceChildren(caret); send.classList.remove('ready'); const all = []; await nap(900);
    for (const part of SAYS) {
      if (typeof part === 'string') { const t = document.createElement('span'); caret.before(t); await write(part, t); } else { all.push(await call(part)); send.classList.add('ready'); await nap(260); }
    }
    await nap(900); caret.remove(); if (!calm.matches) send.animate([{ transform: 'scale(.82)' }, { transform: 'none' }], { duration: 260, easing: 'ease-out' });
    const p = document.createElement('p'); p.append(...draft.childNodes); const mine = document.createElement('div'); mine.className = 'mine in'; mine.append(p); spoken.replaceChildren(mine); send.classList.remove('ready'); enliven(spoken);
    await nap(620); await answer(all.find((o) => o.type === 'agent'), all); await nap(5200);
    if (!calm.matches) await spoken.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 320, fill: 'forwards' }).finished.then((a) => { spoken.replaceChildren(); a.cancel(); });
  }
  /** Without movement: the sentence half written, with the list open. */
  function still() { const by = (n) => called(ALL.find((o) => o.name === n)); draft.replaceChildren(by('Designer'), ' make ', by('Weekly revenue report'), ' easier to read and post it in @sl'); spoken.replaceChildren(); enliven(draft); offer('sl'); }
  (async () => { for (;;) { if (calm.matches) { still(); await new Promise((go) => calm.addEventListener('change', go, { once: true })); shut(); } else await round(); } })();
}
