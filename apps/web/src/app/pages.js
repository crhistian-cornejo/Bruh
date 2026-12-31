// The pages of the demo besides the chat: what the dock of the app opens.
import * as D from './data.js';
import { PLACES } from '../backdrop/places.js';
import { esc, icon, btn, face, brand, words, count, base, file, mark } from './parts.js';
import { paint } from './code.js';
const agentOf = (id) => D.agents.find((a) => a.id === id);
export const head = (title, right = '', mid = false) => `<div class="bar${mid ? ' mid' : ''}">${btn('back', 'caret-left', 'Back', 'round')}<h3>${title}</h3><span class="grow"></span>${right}</div>`;
const tabs = (act, all, on) => `<div class="tabs">${all.map(([id, name]) => `<button type="button" data-do="${act}" data-to="${id}" aria-pressed="${id === on}">${name}</button>`).join('')}</div>`;
const person = (name, size = 18) => `<span class="person" style="--c:${D.people[name]};--s:${size}px">${name[0].toUpperCase()}</span>`;

// MARK: Pull requests
const VIEWS = { open: (p) => p.state === 'open', ready: (p) => p.state === 'open' && p.group === 1, merged: (p) => p.state === 'merged', all: () => true };
export function pulls(S) {
  if (S.pull) return pull(D.pulls.find((p) => p.id === S.pull), S);
  const low = (S.find ?? '').toLowerCase(), all = D.pulls.filter(VIEWS[S.view]).filter((p) => !low || `${p.id} ${p.title} ${p.who}`.toLowerCase().includes(low));
  const groups = D.PR_GROUPS.map((name, n) => [name, all.filter((p) => (p.state === 'merged' ? 6 : p.group) === n)]).filter((g) => g[1].length);
  return `${head('Pull requests', `<label class="find${S.find == null ? '' : ' on'}">${icon('magnifying-glass')}<input data-in="find" placeholder="Search" value="${esc(S.find ?? '')}" aria-label="Search pull requests"></label>${btn('refresh', 'arrow-clockwise', 'Refresh')}`)}
  <div class="under">${tabs('view', [['open', 'Open'], ['ready', 'Ready'], ['merged', 'Merged'], ['all', 'All']], S.view)}</div>
  <div class="scroll list">${groups.map(([name, of]) => `<details open class="group"><summary>${name}<span>${of.length}</span>${icon('caret-down')}</summary>${of.map((p) => `<button type="button" class="pr" data-do="pull" data-to="${p.id}">${icon(p.state === 'merged' ? 'git-merge' : 'git-pull-request')}<span class="id">${p.id}</span>${person(p.who)}<strong>${p.title}</strong><span class="grow"></span>${p.why ? `<small class="${p.bad ? 'bad' : 'warn'}">${p.why}</small>` : ''}${count(p.add, p.del)}<time>${p.ago}</time></button>`).join('')}</details>`).join('') || `<p class="none">Nothing here with those words.</p>`}</div>`;
}
const STATE = { ok: ['check', 'passes'], bad: ['x', 'fails'], wait: ['clock', 'running'] };
function pull(p, S) {
  const checks = p.checks ?? [['tests', 'ok'], ['build', 'ok']], tally = ['bad', 'wait', 'ok'].map((k) => [checks.filter((c) => c[1] === k).length, STATE[k][1]]).filter((t) => t[0]).map((t) => t.join(' ')).join(' · ');
  const worst = checks.some((c) => c[1] === 'bad') ? 'bad' : checks.some((c) => c[1] === 'wait') ? 'wait' : 'ok';
  const fact = (i, name, value) => `<dt>${icon(i)}${name}</dt><dd>${value}</dd>`;
  const merged = p.state === 'merged';
  const act = merged ? `<span class="pill still">${icon('git-merge')}Merged</span>` : `<button type="button" class="pill lift" data-do="review">${icon('eye')}Review</button><button type="button" class="pill main" data-do="merge">${icon('git-merge')}Merge</button>`;
  return `${head(`${icon('git-pull-request')}${p.title}`, btn('refresh', 'arrow-clockwise', 'Refresh'))}
  <div class="under">${tabs('tab', [['summary', 'Summary'], ['changes', 'Changes']], S.tab)}<span class="grow"></span>${act}</div>
  <div class="scroll">${S.tab === 'changes' ? `<div class="diffs">${(p.n === 128 ? ['charge', 'hold'] : ['dash']).map((d) => diff(D.DIFFS[d], S.one)).join('')}</div>` : `<div class="page pull"><h2>${p.title}</h2><p class="meta">${person(p.who)}${p.who}<i></i>${p.id}<i></i>${p.ago}</p>
  <dl>${fact('git-pull-request', 'Status', merged ? 'Merged' : p.draft ? 'Draft' : 'Ready for review')}${fact('check-circle', 'Checks', `<b class="${worst}">${icon(STATE[worst][0])}</b>${tally}`)}${fact('git-branch', 'Branch', `${p.branch}${icon('caret-right', 'tiny')}main ${count(p.add, p.del)}`)}${fact('users', 'Reviewers', `${person(p.who === 'jonas' ? 'mira' : 'jonas')}${p.who === 'jonas' ? 'mira' : 'jonas'}`)}${p.labels ? fact('tag', 'Labels', p.labels.map((l) => `<span class="label" style="--c:${l[1]}">${l[0]}</span>`).join('')) : ''}</dl>
  <h4>What changes</h4><div class="said">${words(p.body ?? `${p.title}. The change is small and has its own tests.`)}</div>
  <h4 class="small">Checks <span class="grow"></span><small>${tally}</small></h4>${checks.map((c) => `<p class="check"><b class="${c[1]}">${icon(STATE[c[1]][0])}</b>${c[0]}</p>`).join('')}</div>`}</div>`;
}
export function diff(d, one = false) {
  const css = d.path.endsWith('css'), cell = (n, text, kind) => (text == null ? '<td class="gap" colspan="2"></td>' : `<td class="n ${kind}">${n}</td><td class="${kind}">${paint(text, css) || ' '}</td>`);
  const rows = d.rows.flatMap((r) => {
    const [k, a, x, b, y] = r;
    if (k === '!') return [`<tr class="note"><td colspan="${one ? 2 : 4}"><div>${person(a)}<strong>${a}</strong> <small>${x}</small><p>${b}</p></div></td></tr>`];
    if (one) return k === ' ' ? [`<tr>${cell(b, x, '')}</tr>`] : [a != null && `<tr>${cell(a, x, 'cut')}</tr>`, b != null && `<tr>${cell(b, y, 'new')}</tr>`].filter(Boolean);
    return [`<tr>${cell(a, x, k === ' ' ? '' : 'cut')}${k === ' ' ? cell(b, x, '') : cell(b, y, 'new')}</tr>`];
  });
  return `<details open class="diff${one ? ' one' : ''}"><summary>${icon('caret-down')}${file(d.path)}<strong>${base(d.path)}</strong><span>${d.path.split('/')[0]}</span><span class="grow"></span>${count(d.add, d.del)}</summary>${d.head ? `<p class="skip">${esc(d.head)}</p>` : ''}<table>${one ? '<colgroup><col class="cn"><col></colgroup>' : '<colgroup><col class="cn"><col><col class="cn"><col></colgroup>'}${rows.join('')}</table></details>`;
}

// MARK: Agents
export function agents(S) {
  const row = (a) => `<button type="button" class="line" data-do="agent" data-to="${a.id}">${face(a.tone, 30, { model: a.model, portrait: a.portrait })}<span><strong>${a.name}</strong> <small>${a.model}${a.effort ? ` · ${a.effort}` : ''}</small><br>${a.role}</span><span class="grow"></span>${a.last ? `<small>${icon('check')}Done</small>` : ''}</button>`;
  const card = ([name, , tone, text], n) => `<article class="card" style="--tone:${D.TONES[tone]}">${face(tone, n < 3 ? 54 : 26, { portrait: (n * 3 + 2) % 10 })}<strong>${name}</strong><p>${text}</p><button type="button" class="pill line-pill" data-do="create" data-to="${name}">Create agent</button></article>`;
  const few = D.templates.filter((t) => S.kind === 'All' || t[1] === S.kind);
  return `${head('Agents', '', true)}<div class="under mid">${tabs('atab', [['yours', 'Your agents'], ['templates', 'Templates']], S.atab)}</div><div class="scroll"><div class="page">${S.atab === 'yours'
    ? `<h4>Your agents</h4><div class="box">${D.agents.map(row).join('')}</div><button type="button" class="pill" data-do="atab" data-to="templates">${icon('plus')}New agent</button>`
    : `<div class="chips">${['All', 'Code', 'Team', 'Content'].map((k) => `<button type="button" data-do="kind" data-to="${k}" aria-pressed="${k === S.kind}">${k}</button>`).join('')}</div><div class="cards">${few.map(card).join('')}</div>`}</div></div>`;
}

// MARK: Automations, inbox and what was put away
export const automations = (all = D.routines) => `${head('Automations', '', true)}<div class="scroll"><div class="page"><div class="lead"><h4>Scheduled</h4><span class="grow"></span><button type="button" class="pill main" data-do="routine">New</button></div><div class="box">${all.map((r, n) => { const a = agentOf(r.agent); return `<div class="line">${a ? face(a.tone, 26, { model: a.model }) : `<span class="slot">${icon('users')}</span>`}<span><strong>${r.name}</strong><br>${r.when}</span><span class="grow"></span>${r.next && r.on ? `<small>${r.next}</small>` : ''}<button type="button" class="switch" role="switch" aria-checked="${r.on}" aria-label="${r.name}" data-do="toggle" data-to="${n}"><i></i></button></div>`; }).join('')}</div><p class="foot">With full access: they don’t stop to ask permission.</p></div></div>`;
const APP = { agent: 'claude.svg', gmail: 'app/gmail.webp', slack: 'app/slack.webp' };
const from = (m, size) => (m.app === 'agent' ? `<span class="from plain" style="--s:${size}px"><img src="/assets/claude.svg" alt="" width="${size * 0.6}" height="${size * 0.6}"></span>` : `<span class="from" style="--s:${size}px;--a:${D.TONES[m.tint]};--b:${D.TONES[(m.tint + 3) % 10]}"><img src="/assets/${APP[m.app]}" alt="${m.app}" width="13" height="13"></span>`);
export function inbox(S) {
  const here = (S.mail ?? D.inbox).filter((m) => (m.at ?? 'inbox') === S.box), one = here.find((m) => m.from === S.letter) ?? here[0];
  return `${head('Inbox', btn('refresh', 'arrow-clockwise', 'Refresh'))}<div class="mail"><div class="scroll"><div class="seg">${[['inbox', 'Inbox'], ['later', 'Later'], ['archived', 'Archived']].map(([id, n]) => `<button type="button" data-do="box" data-to="${id}" aria-pressed="${id === S.box}">${n}</button>`).join('')}</div>${here.length ? '<h5>For you</h5>' : '<p class="none">All clear.</p>'}${here.map((m) => `<button type="button" class="letter" data-do="letter" data-to="${m.from}" aria-pressed="${m === one}">${from(m, 32)}<span><strong>${m.from}</strong>${m.where ? ` <small>${m.where}</small>` : ''}<time>${m.ago}</time><br><em>${m.subject}</em></span></button>`).join('')}</div>${one ? `<article class="open"><header>${from(one, 32)}<div><strong>${one.from}</strong><br><small>${one.app === 'agent' ? 'Agent' : one.app === 'gmail' ? 'Gmail' : `Slack ${one.where}`}</small></div><span class="grow"></span>${btn('later', 'clock-countdown', 'Later')}${btn('put', 'archive', 'Archive')}</header><div><h4>${one.subject}</h4><p class="bubble">${one.text}</p><small>${one.ago}</small></div>${one.app === 'agent' ? '<button type="button" class="pill main" data-do="answer-letter">Open conversation</button>' : `<button type="button" class="pill main" data-do="draft">Draft a reply with Bruh</button>`}</article>` : ''}</div>`;
}
export const archive = () => `${head('Archived', '', true)}<div class="scroll"><div class="page"><div class="box">${D.archived.map(([name, project, day], n) => `<div class="line">${mark(D.projects.find((p) => p.id === project), 26)}<span><strong>${name}</strong><br>${day}</span><span class="grow"></span><button type="button" class="pill" data-do="restore" data-to="${n}">Restore</button></div>`).join('') || '<p class="none">Nothing archived.</p>'}</div></div></div>`;

// MARK: How it looks
const LIKED = ['meadow', 'aurora', 'dunes', 'lighthouse', 'jacaranda', 'terraces', 'falls', 'lagoon', 'sunset', 'prism', 'blown-glass', 'lavender-field', 'fireflies', 'nebula'];
export const places = [{ id: 'natural', name: 'Natural' }, ...LIKED.map((id) => PLACES.find((p) => p.id === id)).filter(Boolean)];
export const nameOf = (id) => places.find((p) => p.id === id)?.name ?? 'Natural';
const thumbs = (S) => `<div class="places">${places.map((p) => `<button type="button" data-do="place" data-to="${p.id}" aria-pressed="${p.id === S.place}"><canvas data-place="${p.id}" width="240" height="150"></canvas><span>${p.name}</span></button>`).join('')}</div>`;
const slide = (S, id, name) => `<label class="slide"><span>${name}</span><input type="range" min="0" max="100" value="${S[id]}" data-in="${id}" style="--v:${S[id]}%"><output>${S[id]}</output></label>`;
const letters = (S) => `<div class="slide"><span>Letters</span><small>Tiny code in the corners</small><span class="grow"></span><button type="button" class="switch" role="switch" aria-checked="${S.letters}" aria-label="Letters" data-do="letters"><i></i></button></div>`;
const light = () => `<div class="seg wide">${[['light', 'sun', 'Light'], ['dark', 'moon', 'Dark']].map(([id, i, n]) => `<button type="button" data-do="scheme" data-to="${id}" aria-pressed="${(document.documentElement.dataset.theme === 'dark') === (id === 'dark')}">${icon(i)}${n}</button>`).join('')}</div>`;
export const look = (S) => `${head('Appearance', '', true)}<div class="scroll"><div class="page"><h4>Background</h4>${thumbs(S)}<div class="box pad">${slide(S, 'grain', 'Grain')}${slide(S, 'blur', 'Blur')}${letters(S)}</div><h4>Appearance</h4>${light()}</div></div>`;
/** The same, in the panel that opens from the name of the background. */
export const dress = (S) => `<div class="scroll">${thumbs(S)}</div><div class="knobs">${slide(S, 'grain', 'Grain')}${slide(S, 'blur', 'Blur')}${letters(S)}${light()}</div>`;
/** What a page in the browser of the app shows once the turn is over: the dashboard it built. */
export const site = () => `<div class="site"><h2>Revenue</h2><div class="total"><strong>$48,290</strong><span>+12.4% against last week</span></div><figure>${[['Mon', 58], ['Tue', 71], ['Wed', 64], ['Thu', 100], ['Fri', 88], ['Sat', 42], ['Sun', 37]].map(([d, v], n) => `<div><i style="--v:${v / 100};--n:${n}"></i>${d}</div>`).join('')}</figure></div>`;
