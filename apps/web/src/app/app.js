// The app on the page: what is in it and what each thing does. What it does by itself is in tour.js and rooms.js.
import * as D from './data.js';
import * as P from './pages.js';
import { esc, icon, btn, face, tile, mark, brand, words, enliven, lifeOf, file, clock } from './parts.js';
import { play, crew, fold, changes, deeds, who } from './turn.js';
import { edits } from './talks.js';
import { usage } from './usage.js';
import { picker, pick } from './picker.js';
import { rooms, trio } from './rooms.js';
import { tour } from './tour.js';
import './figures.js';
import { backdrop } from '../backdrop/backdrop.js';
import { calm, tail } from './motion.js';

const hello = () => { const h = new Date().getHours(); return h < 5 || h >= 19 ? 'Good evening,' : h < 12 ? 'Good morning,' : 'Good afternoon,'; };

export function mount(root) {
  const S = { page: 'new', chat: null, project: null, rail: true, side: null, model: 'Opus 5.6', effort: 2, access: 2, client: 'claude', view: 'open', tab: 'summary', pull: null, find: null, atab: 'yours', kind: 'All', box: 'inbox', letter: null, place: 'falls', grain: 50, blur: 20, letters: true, folded: {} };
  const nodes = new Map(), drafts = new Map(), turns = new Map(); // The place of each conversation is kept: one goes on working while another is read.
  let shut = null, ear = null, quote = null, meter = null;
  root.innerHTML = `<div class="paper"></div><aside class="rail" aria-label="Sidebar"></aside><section class="main"></section><aside class="side" aria-label="Tools"></aside><div class="tip-toast" role="status"></div>`;
  const $ = (q) => root.querySelector(q), rail = $('.rail'), main = $('.main'), side = $('.side'), toast = $('.tip-toast');
  const behind = backdrop($('.paper'), { place: 'falls', dark: document.documentElement.dataset.theme === 'dark', grain: S.grain, blur: S.blur, letters: true });
  new MutationObserver(() => behind.set({ dark: document.documentElement.dataset.theme === 'dark' })).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  const chatOf = (id) => D.chats.find((c) => c.id === id), agentOf = (id) => D.agents.find((a) => a.id === id), groupOf = (id) => D.groups.find((g) => g.id === id);
  const say = (text) => { toast.textContent = text; toast.classList.add('on'); clearTimeout(say.t); say.t = setTimeout(() => toast.classList.remove('on'), 1900); };

  // MARK: The sidebar
  function drawRail() {
    const at = rail.querySelector('.scroll')?.scrollTop ?? 0;
    const row = (c) => `<button type="button" class="chat" data-do="chat" data-to="${c.id}" aria-current="${S.page === 'chat' && S.chat === c.id}"><span>${esc(c.title)}</span>${c.live ? '<canvas data-matrix="think"></canvas>' : c.news ? `<b class="fresh">${icon('check')}</b>` : ''}</button>`;
    const label = (name, right, id) => `<div class="label">${id ? `<button type="button" data-do="fold" data-to="${id}">${name}${icon('caret-down', S.folded[id] ? 'turned' : '')}</button>` : `<span>${name}</span>`}<span class="grow"></span>${right}</div>`;
    const news = D.inbox.filter((m) => !m.at && m.hot).length, asked = D.pulls.filter((p) => p.state === 'open' && p.group === 0).length;
    const dock = [['inbox', 'tray', 'Inbox', news], ['pulls', 'git-pull-request', 'Pull requests', asked], ['automations', 'clock-countdown', 'Automations'], ['agents', 'users', 'Agents'], ['usage', 'chart-bar', 'Usage']];
    rail.innerHTML = `<div class="bar"><span class="lights"><i></i><i></i><i></i></span><span class="grow"></span>${btn('search', 'magnifying-glass', 'Search')}${btn('new', 'note-pencil', 'New chat')}${btn('rail', 'sidebar-simple', 'Hide sidebar')}</div>
    <div class="scroll">${label('Agents', btn('templates', 'plus', 'New agent') + btn('agents', 'dots-three', 'All agents'))}
    <div class="pins">${D.agents.slice(0, 3).map((a) => `<button type="button" data-do="agent" data-to="${a.id}" aria-current="${S.page === 'agent' && S.chat === a.id}">${tile(a.tone, 56, 41, { state: talks.of(a.id)?.busy ? 'work' : 'rest', portrait: a.portrait })}${a.news ? `<b class="count blue">${a.news}</b>` : ''}<span class="${a.news ? 'strong' : ''}">${a.name}</span></button>`).join('')}</div>
    ${D.agents.slice(3).map((a) => `<button type="button" class="mate-row" data-do="agent" data-to="${a.id}" aria-current="${S.page === 'agent' && S.chat === a.id}">${tile(a.tone, 32, 23, { portrait: a.portrait })}<span><strong>${a.name}</strong><em>${esc(a.last ?? 'No messages yet')}</em></span></button>`).join('')}
    ${label('Groups', btn('group-new', 'plus', 'New group'))}${D.groups.map((g) => `<button type="button" class="mate-row" data-do="group" data-to="${g.id}" aria-current="${S.page === 'group' && S.chat === g.id}">${trio(g.who, 16, talks.of(g.id)?.busy ? 'on' : '')}<span><strong>${g.name}</strong><time>${g.ago}</time><em>${esc(g.last)}</em></span></button>`).join('')}
    ${label('Projects', btn('project-new', 'folder-plus', 'Add project'), 'projects')}<div class="folds${S.folded.projects ? ' shut' : ''}"><div>${D.projects.map((p) => `<div class="project"><div class="name"><button type="button" data-do="fold" data-to="${p.id}">${mark(p)}<strong>${p.name}</strong></button>${btn('new', 'note-pencil', `New chat in ${p.name}`).replace('data-do', `data-to="${p.id}" data-do`)}</div><div class="folds${S.folded[p.id] ? ' shut' : ''}"><div class="branch">${D.chats.filter((c) => c.project === p.id).map(row).join('')}</div></div></div>`).join('')}</div></div>
    ${label('Chats', btn('new', 'note-pencil', 'New chat'), 'chats')}<div class="folds${S.folded.chats ? ' shut' : ''}"><div class="loose">${D.chats.filter((c) => !c.project).map(row).join('')}</div></div></div>
    <button type="button" class="away" data-do="archive" aria-current="${S.page === 'archive'}">${icon('archive')}Archived</button>
    <div class="dock"><button type="button" class="me" data-do="look" aria-label="Appearance" title="Appearance"><img src="/assets/icon.webp" width="26" height="26" alt=""></button><span class="grow"></span>${dock.map(([id, i, n, c]) => `<button type="button" class="ib" data-do="${id}" aria-label="${n}" title="${n}" aria-current="${S.page === id}">${icon(i)}${c ? `<b class="count">${c}</b>` : ''}</button>`).join('')}</div>`;
    rail.querySelector('.scroll').scrollTop = at; enliven(rail); root.classList.toggle('no-rail', !S.rail);
  }

  // MARK: The place where one writes
  const context = () => { const p = D.projects.find((p) => p.id === S.project); return p ? `${mark(p, 15)}<strong>${p.name}</strong>` : `${icon('folder-dashed')}<strong>Choose project</strong>`; };
  const engine = () => `${brand(S.model)}<strong>${S.model}</strong><span>${D.EFFORTS[S.effort]}</span>${icon('caret-down')}`;
  function composer(fresh) {
    const [name, i] = D.ACCESS[S.access], works = S.page === 'chat' && turns.get(S.chat)?.live;
    return `<form class="composer${fresh ? ' fresh' : ''}"><div class="lip"><button type="button" data-do="where"${fresh ? '' : ' disabled'}>${context()}${fresh ? icon('caret-down') : ''}</button></div><div class="entry">${quote ? `<div class="quote">${icon('arrow-bend-up-left')}<span>${esc(quote)}</span>${btn('unquote', 'x', 'Remove quote')}</div>` : ''}<div class="hearing"><span>${icon('microphone')}<strong>Dictating</strong><time>0:00</time></span><p></p></div><textarea rows="1" placeholder="Message Bruh" aria-label="Message Bruh" maxlength="600">${esc(drafts.get(S.chat ?? 'new') ?? '')}</textarea>
    <div class="tools">${btn('add', 'plus', 'Add')}<button type="button" class="tool" data-do="access">${icon(i)}<strong>${name}</strong></button>${btn('canvas', 'shapes', 'Canvas')}<span class="grow"></span><button type="button" class="tool engine" data-do="model" aria-haspopup="dialog">${engine()}</button>${btn('voice', 'microphone', 'Dictate')}<button type="${works ? 'button' : 'submit'}" class="send${works ? ' stop' : ''}" ${works ? 'data-do="stop"' : ''} aria-label="${works ? 'Stop' : 'Send'}">${icon(works ? 'stop' : 'arrow-up')}</button></div>
    <div class="tools voice">${btn('voice-off', 'x', 'Cancel dictation', 'round')}<canvas class="wave"></canvas>${btn('voice-ok', 'check', 'Use these words', 'round')}<button type="button" class="send ready" data-do="voice-send" aria-label="Send">${icon('arrow-up')}</button></div></div>${fresh ? `<button type="button" class="lip foot" data-do="apps">${icon('plugs')}<span>Connect your apps to Bruh</span><span class="grow"></span><span class="apps">${['gmail', 'slack', 'google-drive', 'notion', 'google-calendar', 'github'].map((a) => `<img src="/assets/app/${a}.webp" width="13" height="13" alt="">`).join('')}</span></button>` : ''}</form>`;
  }
  const field = () => main.querySelector('textarea');
  function grow() { const t = field(); if (!t) return; t.style.height = '0'; t.style.height = `${Math.min(140, t.scrollHeight)}px`; main.querySelector('.composer .send:not(.stop)')?.classList.toggle('ready', !!t.value.trim()); drafts.set(S.chat ?? 'new', t.value); }

  // MARK: What is in the middle
  const bar = (title, right = '') => `<div class="bar">${btn('rail', 'sidebar-simple', 'Show sidebar', 'only-shut')}<h3>${esc(title)}</h3>${right}<span class="grow"></span>${dress()}${S.page === 'chat' ? btn('side', 'sidebar-simple', 'Tools', 'flip') : ''}</div>`;
  /** The background is changed from the window itself: a chip with its name, that opens all of them. */
  const dress = () => `<button type="button" class="tool dress" data-do="dress" aria-haspopup="dialog" title="Change the background">${icon('palette')}<strong>${P.nameOf(S.place)}</strong>${icon('caret-down')}</button>`;
  function shell(chat) {
    const p = D.projects.find((x) => x.id === chat.project), el = document.createElement('div'); el.className = 'talk scroll';
    el.innerHTML = `<div class="column">${p ? `<p class="only">${icon('folder')}This chat works only in <strong>${p.name}</strong></p>` : ''}${chat.items.map((i) => (i.mine ? `<div class="mine"><p>${esc(i.text)}</p></div>` : `<div class="turn">${who(i.model)}<div class="flow">${i.note ? `<div class="said"><p>${i.note}</p></div>` : ''}${fold(i)}<div class="said">${words(i.text)}</div>${i.files ? changes(i.files) : ''}${deeds()}</div></div>`)).join('')}</div>`;
    nodes.set(chat.id, el); el.follow = tail(el); return el;
  }
  /** A thread of the demo happens again each time somebody opens it. One where the visitor wrote stays as it is. */
  function enter(chat) {
    if (!chat.script || chat.own) return nodes.get(chat.id) ?? shell(chat);
    const node = shell(chat); requestAnimationFrame(() => { if (nodes.get(chat.id) === node && node.isConnected) work(chat, chat.ask, chat.script, { again: true }); }); return node;
  }
  /** Leaving something that was only being shown ends it. */
  function leave() { const { id, kind } = leave.at ?? {}; if (!id) return; if (kind === 'chat') { const c = chatOf(id); if (c?.script && !c.own) { turns.get(id)?.stop(true); turns.delete(id); nodes.delete(id); c.live = false; } } else talks.leave(id); leave.at = null; }
  const floor = () => { const t = main.querySelector('.talk'); if (t) t.scrollTop = t.scrollHeight; };
  function draw(back = false) {
    shut?.(); hush(); meter?.drop(); meter = null; if (leave.at && (leave.at.id !== S.chat || !back)) leave();
    const pages = { pulls: P.pulls, agents: P.agents, automations: P.automations, inbox: P.inbox, usage: () => P.head('Usage', dress()) + '<div class="scroll spent"></div>', archive: P.archive, look: P.look };
    main.className = `main at-${S.page}`; root.dataset.page = S.page;
    if (pages[S.page]) main.innerHTML = btn('rail', 'sidebar-simple', 'Show sidebar', 'only-shut loose-rail') + pages[S.page](S);
    else if (S.page === 'agent' || S.page === 'group') personal();
    else if (S.page === 'chat') {
      const chat = chatOf(S.chat), node = enter(chat); S.project = chat.project; chat.news = false;
      main.innerHTML = `${bar(chat.title)}<div class="crew-at"></div>${composer(false)}`; main.querySelector('.crew-at').before(node);
      leave.at = { id: chat.id, kind: 'chat' }; if (turns.get(chat.id)?.crew) main.querySelector('.crew-at').replaceWith(turns.get(chat.id).crew);
      floor();
    } else {
      main.innerHTML = `${bar('New chat')}<div class="welcome"><h1>${hello().split(' ').map((w) => `<span>${w}</span>`).join(' ')} <span class="me-too"><img src="/assets/app/alex.webp" width="44" height="44" alt=""><span>Alex.</span></span></h1>${composer(true)}</div>`;
      if (!calm.matches) main.querySelectorAll('h1 > span').forEach((s, n) => s.animate([{ opacity: 0, transform: 'translateY(8px)', filter: 'blur(6px)' }, { opacity: 1, transform: 'none', filter: 'none' }], { duration: 520, delay: 60 + n * 70, easing: 'cubic-bezier(.22,1,.36,1)', fill: 'backwards' }));
    }
    if (!back && !['chat', 'new'].includes(S.page) && S.side) openSide(null);
    grow(); drawRail(); enliven(main); if (S.page === 'look') paintPlaces(main); if (S.page === 'usage') meter = usage(main.querySelector('.spent'));
  }
  const talks = rooms({
    looking: (r) => root.seen !== false && !document.hidden && ['agent', 'group'].includes(S.page) && S.chat === r.id, field: () => main.querySelector('textarea'),
    sent() { main.querySelector('.composer .send')?.animate([{ transform: 'scale(.82)' }, { transform: 'none' }], { duration: 260, easing: 'ease-out' }); },
    rail(id, busy, last) { const row = rail.querySelector(`[data-to="${id}"]`); if (!row) return; lifeOf(row.querySelector('[data-face]'))?.set({ state: busy ? 'work' : 'rest' }); row.querySelector('.trio')?.classList.toggle('on', busy); const em = row.querySelector('em'); if (em && last) em.textContent = last; },
  });
  function personal() {
    const group = S.page === 'group', it = group ? groupOf(S.chat) : agentOf(S.chat); if (!group) it.news = 0;
    main.innerHTML = `<div class="bar">${btn('back', 'caret-left', 'Back', 'round')}<span class="grow"></span>${dress()}</div><form class="composer short"><div class="entry"><textarea rows="1" placeholder="Message ${it.name}" aria-label="Message ${it.name}" maxlength="400"></textarea><button type="submit" class="send" aria-label="Send">${icon('arrow-up')}</button></div></form>`;
    leave.at = { id: S.chat, kind: S.page }; main.querySelector('.composer').before(talks.enter(S.chat, group).node); floor();
  }

  // MARK: A turn
  function send(text, script) {
    text = text.trim(); if (!text) return;
    if (S.page === 'agent' || S.page === 'group') { field().value = ''; grow(); return talks.ask(S.chat, text); }
    let chat = S.page === 'chat' ? chatOf(S.chat) : null; const now = chat && turns.get(chat.id);
    if (now?.live) { if (!chat.script || chat.own) { say('Bruh is still at work. Stop it first.'); return; } now.stop(true); }
    if (quote) { text = `“${quote.slice(0, 60)}${quote.length > 60 ? '…' : ''}” ${text}`; quote = null; }
    drafts.delete(S.chat ?? 'new'); const known = text === D.PROMPT;
    if (!chat) { chat = { id: `c${Date.now()}`, title: known ? 'Build the revenue dashboard' : text.length > 34 ? `${text.slice(0, 34)}…` : text, project: S.project ?? 'orbit', items: [] }; D.chats.unshift(chat); }
    chat.own = true; Object.assign(S, { page: 'chat', chat: chat.id }); if (leave.at?.id !== chat.id) leave(); const at = nodes.get(chat.id); if (!at?.isConnected) draw(true); else { field().value = ''; grow(); main.querySelector('.quote')?.remove(); }
    return work(chat, text, script ?? (known ? D.TURN : D.reply(text)));
  }
  const sending = (on) => { const b = main.querySelector('.composer .send'); if (!b) return; b.classList.toggle('stop', on); b.classList.toggle('ready', !on && !!field().value.trim()); b.type = on ? 'button' : 'submit'; if (on) b.dataset.do = 'stop'; else b.removeAttribute('data-do'); b.innerHTML = icon(on ? 'stop' : 'arrow-up'); b.setAttribute('aria-label', on ? 'Stop' : 'Send'); };
  /** Asks `text` in `chat` and plays the answer there. `again` is a thread that is only being shown. */
  function work(chat, text, script, { again = false } = {}) {
    const node = nodes.get(chat.id), column = node.querySelector('.column'), shows = () => S.page === 'chat' && S.chat === chat.id, mark_ = (on) => { chat.live = on; drawRail(); };
    column.insertAdjacentHTML('beforeend', `<div class="mine in"><p>${esc(text)}</p></div>`); node.follow(true); chat.told = script; let turn = null;
    turn = play(column, script, { model: chat.model ?? S.model, pace: again ? 1.25 : 1, seen: () => (again ? !shows() || root.seen !== false : true) && !document.hidden, scroll: node.follow,
      onTeam(all, live) {
        const at = document.createElement('div'); at.className = 'crew-at'; turn.crew = at; if (shows()) main.querySelector('.crew-at')?.replaceWith(at);
        const over = crew(at, all, live, () => { at.classList.add('gone'); node.follow(500); setTimeout(() => { at.innerHTML = ''; at.classList.remove('gone', 'open'); }, 520); }, (a) => helper(a));
        requestAnimationFrame(() => at.classList.add('open')); turn.waits = over; node.follow(700);
      },
      onEnd(ok, item) {
        if (turns.get(chat.id) !== turn) return; if (!again) chat.items.push({ mine: true, text }, item); if (!shows()) chat.news = true; if (turn.crew && !ok) turn.crew.innerHTML = '';
        mark_(false); if (shows()) sending(false); if (ok && item.opens && shows() && root.clientWidth > 900) openSide(item.opens);
      } });
    turns.set(chat.id, turn); mark_(true); if (shows()) sending(true); return turn;
  }

  // MARK: The panel at the right
  const TOOLS = [['pulls', 'git-pull-request', 'Pull requests'], ['changes', 'plus-minus', 'Changes', '⇧⌘D'], ['files', 'folder', 'Files'], ['browser', 'globe', 'Browser'], ['terminal', 'terminal-window', 'Terminal', '⌘J'], ['canvas', 'shapes', 'Canvas', '⌘L'], ['simulator', 'device-mobile', 'Simulator']];
  const QUICK = ['browser', 'changes', 'terminal', 'canvas'];
  function openSide(what, extra) {
    S.side = what; root.classList.toggle('has-side', !!what); if (!what) { side.innerHTML = ''; return; }
    const of = TOOLS.find((t) => t[0] === what);
    const inside = {
      home: () => `<div class="scroll"><h2>Tools</h2>${TOOLS.map(([id, i, n, k]) => `<button type="button" class="toolrow" data-do="${id === 'pulls' ? 'pulls' : 'side'}" data-to="${id}"><span>${icon(i)}</span><strong>${n}</strong><span class="grow"></span>${k ? [...k].map((c) => `<kbd>${c}</kbd>`).join('') : icon('caret-right')}</button>`).join('')}</div>`,
      changes: () => { const told = chatOf(S.chat)?.told ?? chatOf(S.chat)?.script ?? D.TURN, all = told === D.TURN ? [D.DIFFS.dash, D.DIFFS.chart, D.DIFFS.test] : edits(told).map(([f, l]) => D.sides(f, l)); return `<div class="scroll sheet">${all.map((d) => P.diff(d, true)).join('') || '<p class="none">Nothing changed in this chat.</p>'}</div>`; },
      files: () => `<div class="scroll tree">${['app', 'data', 'payments', 'tests'].map((d) => `<details ${d === 'app' ? 'open' : ''}><summary>${icon('caret-right')}${icon('folder')}${d}</summary>${({ app: ['Chart.tsx', 'Checkout.tsx', 'Dashboard.tsx', 'Page.tsx', 'theme.css'], data: ['orders.json', 'rates.ts', 'revenue.ts'], payments: ['charge.ts', 'hold.ts'], tests: ['checkout.test.ts', 'totals.test.ts'] })[d].map((f) => `<button type="button" data-do="side" data-to="changes">${file(f)}${f}</button>`).join('')}</details>`).join('')}<p>${file('a.md')}README.md</p><p>${file('a.json')}package.json</p></div>`,
      browser: () => `<div class="address">${btn('side-again', 'arrow-clockwise', 'Reload')}<span>localhost:3000</span></div><div class="scroll web">${P.site()}</div>`,
      terminal: () => `<div class="term" tabindex="-1"><div class="out"><p>orbit on main</p></div><label><b>❯</b><input data-in="term" aria-label="Terminal" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="npm test"></label></div>`,
      canvas: () => `<div class="shotted"><img class="only-light" loading="lazy" src="/assets/shots/canvas-light.webp" alt="Two screens drawn by agents on the canvas of Bruh"><img class="only-dark" loading="lazy" src="/assets/shots/canvas-dark.webp" alt=""></div>`,
      simulator: () => `<div class="shotted phone"><img loading="lazy" src="/assets/shots/ios-home-list-light.webp" alt="Bruh for iPhone" width="260"></div>`,
      helper: () => `<div class="scroll"><div class="column"><div class="mine"><p>${esc(extra.task ?? `Do your part: ${extra.work.map((w) => w[0].toLowerCase()).join(', then ')}`)}</p></div><div class="turn"><div class="who">${face(extra.tone, 20, { state: 'work' })}<strong>${extra.name}</strong><small>${extra.model}</small></div><ul class="deeds-list">${extra.work.map((w) => `<li>${icon(w[1] === 'run' ? 'terminal-window' : w[1] === 'search' ? 'magnifying-glass' : 'file-text')}${w[0]}</li>`).join('')}</ul></div></div></div>`,
    }[what];
    side.innerHTML = `<div class="bar">${what === 'home' ? '' : QUICK.map((id) => { const t = TOOLS.find((x) => x[0] === id); return btn('side', t[1], t[2], id === what ? 'on' : '').replace('data-do', `data-to="${id}" data-do`); }).join('')}${btn('side', 'plus', 'All tools', what === 'home' ? 'on' : '').replace('data-do', 'data-to="home" data-do')}<h3>${of?.[2] ?? extra?.name ?? ''}</h3><span class="grow"></span>${btn('side-off', 'sidebar-simple', 'Hide tools', 'flip on')}</div>${inside()}`;
    enliven(side);
  }
  const helper = (a) => openSide('helper', a);
  function terminal(line) {
    const out = side.querySelector('.out'), answers = { 'npm test': 'Test Files  3 passed (3)\nTests  14 passed (14)\nDuration  812 ms', ls: 'app  data  payments  tests  package.json  README.md', 'git status': 'On branch main\nmodified:   app/Dashboard.tsx\nnew file:   app/Chart.tsx\nnew file:   tests/totals.test.ts', 'git branch': '* main\n  two-step-charge', pwd: '/Users/alex/orbit', clear: null };
    if (line === 'clear') { out.innerHTML = ''; return; }
    out.insertAdjacentHTML('beforeend', `<p><b>❯</b> ${esc(line)}</p><pre>${esc(answers[line] ?? `${line.split(' ')[0]}: this is a sample terminal. Try npm test, ls or git status`)}</pre>`); out.scrollTop = out.scrollHeight;
  }

  // MARK: What floats
  function pop(from, html, more = '') {
    shut?.(); const el = document.createElement('div'); el.className = `pop ${more}`; el.innerHTML = html; el.setAttribute('role', 'dialog'); root.append(el); from.setAttribute('aria-expanded', 'true'); enliven(el);
    const a = from.getBoundingClientRect(), b = root.getBoundingClientRect(), k = b.width / root.offsetWidth, w = el.offsetWidth, h = el.offsetHeight, x = (a.left - b.left) / k, y = (a.top - b.top) / k, up = y > h + 10;
    el.style.left = `${Math.max(8, Math.min(root.offsetWidth - w - 8, more.includes('end') ? x + a.width / k - w : x))}px`; el.style.top = `${up ? y - h - 7 : Math.min(root.offsetHeight - h - 8, y + a.height / k + 7)}px`; el.style.transformOrigin = `${more.includes('end') ? '85%' : '15%'} ${up ? '100%' : '0'}`;
    el.animate([{ opacity: 0, transform: 'scale(.96)' }, { opacity: 1, transform: 'none' }], { duration: calm.matches ? 0 : 170, easing: 'cubic-bezier(.22,1,.36,1)' });
    const key = (e) => { if (e.key === 'Escape') { shut?.(); from.focus?.(); } }; document.addEventListener('keydown', key);
    shut = () => { document.removeEventListener('keydown', key); el.remove(); from.setAttribute('aria-expanded', 'false'); shut = null; }; return el;
  }
  const menu = (from, all, more) => pop(from, `<div class="menu">${all.map(([act, to, i, name, note, on]) => `<button type="button" data-do="${act}" data-to="${esc(to)}">${i}<span><strong>${name}</strong>${note ? `<small>${note}</small>` : ''}</span>${on ? icon('check', 'tick-i') : ''}</button>`).join('')}</div>`, more);
  function models(from) { const el = pop(from, picker(), 'end picker'); pick(el, S, relabel); return el; }
  const relabel = () => { const e = main.querySelector('.engine'); if (e) e.innerHTML = engine(); };
  function search() {
    const el = pop(rail.querySelector('[data-do=search]') ?? main, `<label>${icon('magnifying-glass')}<input data-in="search" placeholder="Search chats, agents and pages" aria-label="Search" autocomplete="off"></label><div class="menu"></div>`, 'searching');
    el.fill = (q = '') => { const low = q.toLowerCase(); el.querySelector('.menu').innerHTML = [...D.chats.map((c) => ['chat', c.id, icon('chat-circle'), c.title]), ...D.agents.map((a) => ['agent', a.id, face(a.tone, 18), a.name]), ...D.pulls.slice(0, 6).map((p) => ['pull-go', p.id, icon('git-pull-request'), p.title])].filter((r) => r[3].toLowerCase().includes(low)).slice(0, 7).map(([a, t, i, n]) => `<button type="button" data-do="${a}" data-to="${t}">${i}<span><strong>${esc(n)}</strong></span></button>`).join('') || '<p class="none">Nothing with those words</p>'; enliven(el); };
    el.fill(); el.querySelector('input').focus({ preventScroll: true });
  }

  // MARK: Dictating
  /** Words come as they are heard. In the page nothing listens: it plays a sentence. */
  function listen(text = 'Make the totals bigger and show last week next to them') {
    if (ear) return; const box = main.querySelector('.entry'); if (!box || !box.querySelector('.hearing')) return;
    box.classList.add('listening'); const p = box.querySelector('.hearing p'), time = box.querySelector('time'), from = performance.now(), wave = box.querySelector('.wave'), pen = wave.getContext('2d'); p.textContent = '';
    const w = wave.clientWidth, h = 26; wave.width = w * 2; wave.height = h * 2; const dots = Math.floor(w / 5), level = Array(dots).fill(0); let frame, n = 0; const all = text.split(' ');
    const step = (now) => { frame = requestAnimationFrame(step); if (now - (step.last ?? 0) < 45) return; step.last = now; level.shift(); level.push(n < all.length ? Math.abs(Math.sin(now / 130) * Math.sin(now / 47 + 1)) * 0.9 + 0.08 : 0.03); pen.setTransform(2, 0, 0, 2, 0, 0); pen.clearRect(0, 0, w, h); pen.fillStyle = getComputedStyle(root).getPropertyValue('--ink'); level.forEach((v, i) => { const t = Math.max(2, v * h); pen.globalAlpha = 0.25 + Math.min(0.6, v) ; pen.beginPath(); pen.roundRect(i * 5 + 1.5, (h - t) / 2, 2, t, 1); pen.fill(); }); time.textContent = clock((now - from) / 1000); };
    frame = requestAnimationFrame(step);
    const timer = setInterval(() => { if (n >= all.length) return; const s = document.createElement('span'); s.className = 'w'; s.textContent = `${all[n++]} `; p.append(s); }, calm.matches ? 60 : 210);
    ear = { get text() { return all.slice(0, Math.max(1, n)).join(' '); }, get over() { return n >= all.length; }, stop() { cancelAnimationFrame(frame); clearInterval(timer); box.classList.remove('listening'); ear = null; } };
  }
  const hush = () => ear?.stop();
  const heard = () => { const t = ear.text; ear.stop(); const f = field(); f.value = `${f.value ? `${f.value} ` : ''}${t}`; grow(); f.focus({ preventScroll: true }); };

  // MARK: What each thing does
  const go = (page, more = {}) => { Object.assign(S, { page }, more); if (root.clientWidth < 760) S.rail = false; draw(); };
  const dressed = (id, from) => { S.place = id; behind.set({ ...(id === 'natural' ? { theme: 'natural', place: null } : { place: id, theme: null }), from }); root.querySelectorAll('[data-do=place]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.to === id)); root.querySelectorAll('.dress strong').forEach((s) => { s.textContent = P.nameOf(id); }); };
  const paintPlaces = (where) => { const dark = document.documentElement.dataset.theme === 'dark'; where.querySelectorAll('canvas[data-place]').forEach(async (c) => { const pen = c.getContext('2d'); if (c.dataset.place === 'natural') { const g = pen.createLinearGradient(0, 0, 240, 150); (dark ? ['#2a2a2b', '#19191a'] : ['#fcfcfc', '#e4e5e8']).forEach((k, i) => g.addColorStop(i, k)); pen.fillStyle = g; pen.fillRect(0, 0, 240, 150); return; } const made = await behind.thumb(c.dataset.place, dark, 240, 150).catch?.(() => null); if (made && c.isConnected) pen.drawImage(made, 0, 0, 240, 150); }); };
  const act = {
    rail() { S.rail = !S.rail; drawRail(); }, new(_, to) { S.project = to || S.project; go('new', { chat: null }); }, chat: (_, id) => go('chat', { chat: id }), agent: (_, id) => go('agent', { chat: id }), group: (_, id) => go('group', { chat: id }),
    back() { if (S.page === 'pulls' && S.pull) { S.pull = null; draw(); } else if (S.last && S.last !== S.page) go(S.last === 'chat' && !chatOf(S.lastChat) ? 'new' : S.last, { chat: S.lastChat }); else go('new', { chat: null }); },
    search, fold(_, id) { S.folded[id] = !S.folded[id]; drawRail(); },
    pulls: () => go('pulls', { pull: null }), inbox: () => go('inbox'), automations: () => go('automations'), usage: () => go('usage'), archive: () => go('archive'), look: () => go('look'), agents: () => go('agents', { atab: 'yours' }), templates: () => go('agents', { atab: 'templates' }),
    'group-new'(b) { menu(b, D.agents.map((a) => ['group-with', a.id, face(a.tone, 20), a.name, a.role])); },
    'group-with'(_, id) { const a = agentOf(id), g = { id: `g${Date.now()}`, name: `${a.name} and Coder`, who: [...new Set([id, 'coder', 'reviewer'])], ago: 'now', last: 'No messages yet' }; D.groups.push(g); go('group', { chat: g.id }); },
    'project-new'() { const names = ['Tidepool', 'Paperkite', 'Northwind'].filter((n) => !D.projects.some((p) => p.name === n)); if (!names.length) return say('That is enough projects for a demo.'); D.projects.push({ id: names[0].toLowerCase(), name: names[0], tint: [['#36b8a6', '#157a6e'], ['#8e78ff', '#5637c9'], ['#f08a4b', '#b9501a']][3 - names.length] }); drawRail(); say(`${names[0]} added`); },
    view(_, v) { S.view = v; draw(true); }, pull(_, id) { Object.assign(S, { pull: id, tab: 'summary' }); draw(); }, 'pull-go': (_, id) => go('pulls', { pull: id, tab: 'summary' }), tab(_, t) { S.tab = t; draw(true); }, refresh(b) { b.firstElementChild.animate([{ rotate: '0deg' }, { rotate: '360deg' }], { duration: 700, easing: 'cubic-bezier(.22,1,.36,1)' }); },
    merge(b) { menu(b, [['merge-ok', 'squash', icon('git-merge'), 'Squash and merge', 'One commit in main'], ['merge-ok', 'merge', icon('git-branch'), 'Merge commit', 'Keeps every commit']], 'end'); },
    'merge-ok'() { const p = D.pulls.find((x) => x.id === S.pull); Object.assign(p, { state: 'merged', ago: 'now', why: '' }); draw(true); say(`${p.id} merged`); },
    dress(b) { if (b.getAttribute('aria-expanded') === 'true') return shut?.(); paintPlaces(pop(b, P.dress(S), 'end dresser')); }, letters(b) { S.letters = !S.letters; b.setAttribute('aria-checked', S.letters); behind.set({ letters: S.letters }); },
    review() { const p = D.pulls.find((x) => x.id === S.pull); S.project = 'orbit'; go('new', { chat: null }); send(`Review ${p.id}: ${p.title}`, [{ do: 'say', text: 'I’ll read the whole change before saying anything.' }, { do: 'read', file: D.DIFFS.charge.path, text: D.DIFFS.charge.rows.filter((r) => r[0] !== '!').map((r) => r[4] ?? r[2] ?? '').join('\n') }, { do: 'run', line: 'npm test -- payments', out: 'Tests  38 passed (38)' }, { do: 'answer', text: 'The change is good to merge after one fix.\n\n- `payments/charge.ts` retries without an id, so a slow bank could charge twice\n- Everything else is covered by tests' }]); },
    atab(_, t) { S.atab = t; draw(true); }, kind(_, k) { S.kind = k; draw(true); }, create(_, name) { const t = D.templates.find((x) => x[0] === name), id = `a${Date.now()}`; D.agents.push({ id, name: name.split(' ')[0], tone: t[2], portrait: (D.templates.indexOf(t) * 3 + 2) % 10, model: 'Sonnet 5.6', role: t[3] }); go('agent', { chat: id }); say(`${name.split(' ')[0]} joined your agents`); },
    toggle(b, n) { D.routines[n].on = !D.routines[n].on; b.setAttribute('aria-checked', D.routines[n].on); }, routine(b) { const all = D.moreRoutines.filter((r) => !D.routines.some((x) => x.name === r[0])); menu(b, all.map((r) => ['routine-ok', r[0], icon('clock-countdown'), r[0], r[1]]), 'end'); }, 'routine-ok'(_, name) { D.routines.push({ name, when: D.moreRoutines.find((r) => r[0] === name)[1], on: true }); draw(true); },
    box(_, id) { Object.assign(S, { box: id, letter: null }); draw(true); }, letter(_, id) { S.letter = id; draw(true); }, later: () => moved('later'), put: () => moved('archived'), 'answer-letter': () => go('chat', { chat: D.chats[0].id }), draft() { const m = letter(); go('new', { chat: null }); field().value = `Draft a short, warm reply to ${m.from}: “${m.subject}”`; grow(); },
    restore(_, n) { const [[title, project]] = D.archived.splice(n, 1); const c = { id: `r${Date.now()}`, title, project, items: [{ mine: true, text: title }, { model: 'Sonnet 5.6', text: 'Done.' }], own: true }; D.chats.push(c); draw(true); say('Back in its project'); },
    place(b, id) { const r = b.getBoundingClientRect(), o = root.getBoundingClientRect(); dressed(id, { x: r.left + r.width / 2 - o.left, y: r.top + r.height / 2 - o.top }); }, scheme(_, to) { document.documentElement.dataset.theme = to; try { localStorage.setItem('bruh-theme', to); } catch {} root.querySelectorAll('[data-do=scheme]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.to === to)); paintPlaces(root); },
    where(b) { menu(b, D.projects.map((p) => ['where-ok', p.id, mark(p, 20), p.name, `~/${p.id}`, p.id === S.project])); }, 'where-ok'(_, id) { S.project = id; main.querySelector('.lip button').innerHTML = context() + icon('caret-down'); },
    access(b) { menu(b, D.ACCESS.map(([n, i, note], k) => ['access-ok', k, icon(i), n, note, k === S.access])); }, 'access-ok'(_, k) { S.access = +k; const b = main.querySelector('[data-do=access]'); b.innerHTML = `${icon(D.ACCESS[k][1])}<strong>${D.ACCESS[k][0]}</strong>`; },
    add(b) { menu(b, [['add-ok', '@Coder ', icon('users'), 'Mention an agent', '@Coder, @Designer…'], ['add-ok', 'Plan first: ', icon('list'), 'Plan first', 'Proposes a plan and waits for your approval'], ['add-ok', 'Goal: ', icon('seal-check'), 'Goal', 'Works until it is reached']]); }, 'add-ok'(_, t) { const f = field(); f.value = t + f.value; grow(); f.focus({ preventScroll: true }); },
    apps: () => say('In the app you connect Gmail, Slack, Drive and more here'), canvas() { if (S.page !== 'chat') go('chat', { chat: S.chat ?? D.chats[0].id }); openSide('canvas'); },
    model: (b) => { if (b.getAttribute('aria-expanded') === 'true') shut?.(); else models(b); }, client(b, id) { S.client = id; const el = b.closest('.pop'); el.querySelector('input').value = ''; el.fill(); }, pick(b, name) { S.model = name; S.client = D.clientOf(name).id; b.closest('.pop').fill(); relabel(); },
    voice: () => listen(), 'voice-off': hush, 'voice-ok': heard, 'voice-send'() { heard(); send(field().value); }, stop: () => turns.get(S.chat)?.stop(), unquote() { quote = null; const q = main.querySelector('.quote'); q?.remove(); },
    side(b, to) { if (S.page !== 'chat') { go('chat', { chat: S.chat && chatOf(S.chat) ? S.chat : D.chats[0].id }); } openSide(to || (S.side ? null : 'home')); }, 'side-off': () => openSide(null), 'side-again': () => openSide(S.side),
    copy(b) { const t = b.closest('.flow').querySelector('.said:last-of-type')?.innerText ?? ''; navigator.clipboard?.writeText(t).catch(() => {}); say('Copied'); }, export(b) { const t = [...b.closest('.flow').querySelectorAll('.said')].map((x) => x.innerText).join('\n\n'); navigator.clipboard?.writeText(t).catch(() => {}); say('Copied as Markdown'); },
    reply(b) { quote = [...b.closest('.flow').querySelectorAll('.said')].at(-1)?.innerText.split('\n')[0] ?? ''; const was = field().value, c = main.querySelector('.composer'); c.outerHTML = composer(false); field().value = was; grow(); field().focus({ preventScroll: true }); },
    react(b) { b.closest('.deeds').querySelector('.felt')?.remove() ?? b.closest('.deeds').insertAdjacentHTML('beforeend', '<span class="felt">👍</span>'); }, listen(b) { const s = globalThis.speechSynthesis; if (!s) return say('This browser cannot speak'); if (s.speaking) return s.cancel(); const u = new SpeechSynthesisUtterance([...b.closest('.flow').querySelectorAll('.said')].at(-1).innerText); u.lang = 'en-US'; s.speak(u); },
    fork() { const c = chatOf(S.chat), n = { ...c, id: `f${Date.now()}`, title: `${c.title} (fork)`, live: false, own: c.own && c.items.length > 0, items: [...c.items] }; D.chats.splice(D.chats.indexOf(c) + 1, 0, n); go('chat', { chat: n.id }); say('Forked: this one goes its own way'); },
    undo(b) { const box = b.closest('.changed'), off = box.classList.toggle('undone'); box.querySelector('summary strong').textContent = off ? 'Changes undone' : `${box.querySelectorAll('.file').length} files changed`; say(off ? 'Your files are as they were' : 'Changes are back'); },
  };
  const letter = () => { const here = D.inbox.filter((m) => (m.at ?? 'inbox') === S.box); return here.find((m) => m.from === S.letter) ?? here[0]; };
  const moved = (to) => { const m = letter(); m.at = m.at === to ? undefined : to; S.letter = null; draw(true); say(to === 'later' ? 'It comes back tomorrow' : 'Archived'); };
  root.addEventListener('click', (e) => {
    const b = e.target.closest('[data-do]'); if (!b) { if (!e.target.closest('.pop')) shut?.(); return; }
    if (b.closest('summary')) e.preventDefault();
    const name = b.dataset.do; if (b.closest('.pop') && !['client', 'pick', 'place', 'scheme', 'letters'].includes(name)) shut?.();
    if (!['pulls', 'inbox', 'automations', 'usage', 'archive', 'look', 'agents', 'agent', 'group'].includes(S.page)) Object.assign(S, { last: S.page, lastChat: S.chat });
    act[name]?.(b, b.dataset.to);
  });
  root.addEventListener('input', (e) => {
    const t = e.target, el = t.closest('.pop'); if (t.matches('textarea')) { if (e.isTrusted) talks.take(S.chat); return grow(); }
    switch (t.dataset.in) {
      case 'search': return el.fill(t.value);
      case 'grain': case 'blur': S[t.dataset.in] = +t.value; t.style.setProperty('--v', `${t.value}%`); t.nextElementSibling.textContent = t.value; return behind.set({ [t.dataset.in]: +t.value });
      case 'find': { S.find = t.value; const list = main.querySelector('.list'), made = document.createElement('div'); made.innerHTML = P.pulls(S); list.replaceWith(made.querySelector('.list')); }
    }
  });
  root.addEventListener('submit', (e) => { e.preventDefault(); send(field().value); });
  root.addEventListener('keydown', (e) => {
    if (e.target.matches('textarea') && e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(e.target.value); }
    else if (e.target.dataset?.in === 'term' && e.key === 'Enter') { const v = e.target.value.trim(); e.target.value = ''; if (v) terminal(v); }
    else if (e.target.dataset?.in === 'search' && e.key === 'Enter') root.querySelector('.searching [data-do]')?.click();
  });
  if (root.clientWidth < 760) S.rail = false;
  draw();

  const shown = tour({ root, S, go, send, field, grow, openSide, turnOf: (id) => turns.get(id), room: talks.of,
    begin() { const old = D.chats.findIndex((c) => c.title === 'Build the revenue dashboard' && !c.live); if (old >= 0) { nodes.delete(D.chats[old].id); turns.delete(D.chats[old].id); D.chats.splice(old, 1); } drafts.clear(); S.project = 'orbit'; } });
  return { tour: shown, dressed, go, listen, state: S, openSide, send, room: talks.of };
}
