// A turn as the app shows it: who works, what it says, its steps going up (speech/belt), the code it has in its hands, the
// subagents it calls, and the answer with its files. Everything is told by a list of moments (data.js).
import { corner } from './grain.js';
import { matrix, loom, calm } from './motion.js';
import { codebox } from './code.js';
import { gallery, pile } from './sights.js';
import { icon, file, base, brand, face, count, words, stream, enliven, lifeOf, clock, until, esc } from './parts.js';
const SAYS = { read: 'Reading files', edit: 'Editing files', run: 'Running commands', think: 'Thinking', search: 'Searching the project', help: 'Working with subagents', look: 'Looking at the screen', web: 'Reading the web', sheet: 'Filling the sheet' };
const GLYPH = { run: 'terminal-window', look: 'eye', read: 'file-text', search: 'magnifying-glass', web: 'globe', team: 'users', sheet: 'rows' };
const ROW = 30;

export function fold(item) {
  if (!item.did) return '';
  const [add, del] = (item.files ?? []).reduce((a, f) => [a[0] + f[1], a[1] + f[2]], [0, 0]);
  return folded(`<b>${esc(item.did)}</b>${add ? ` <small>+${add} −${del}</small>` : ''}`, item.steps);
}
const names = (all) => (all.length > 2 ? `${all.length} files` : all.join(' and '));
/** What was done, in one sentence. */
export function summary(all) {
  const of = (k) => all.filter((s) => s[0] === k), edits = [...new Set(of('edit').map((s) => base(s[1])))], runs = of('run').length, reads = of('read').length, looks = of('look').length, webs = of('web').length;
  const bits = [edits.length && `edited ${names(edits)}`, !edits.length && reads && `read ${reads === 1 ? base(of('read')[0][1]) : `${reads} files`}`, of('search').length && 'searched the project', webs && `read ${webs} page${webs > 1 ? 's' : ''}`, looks && `looked at ${looks > 1 ? `${looks} screens` : of('look')[0][1]}`, of('sheet').length && `filled ${of('sheet')[0][1]}`, of('team').length && `worked with ${of('team')[0][1]}`, runs && `ran ${runs > 1 ? `${runs} commands` : 'a command'}`].filter(Boolean).slice(0, 3);
  const text = bits.length > 1 ? `${bits.slice(0, -1).join(', ')} and ${bits.at(-1)}` : bits[0] ?? 'thought about it';
  return text[0].toUpperCase() + text.slice(1);
}
/** All the work in one line. What it saw waits in a pile at its end, and in its own row once the list is open. */
const folded = (said, steps) => `<details class="did"><summary><span class="what">${said}</span>${pile(steps.map((s) => s[2]).filter(Boolean))}${icon('caret-right')}</summary><ul>${steps.map(([kind, what, pic]) => `<li>${pic ? `<img class="thumb" src="${pic}" alt="">` : kind === 'edit' ? file(what) : icon(GLYPH[kind] ?? 'file-text')}<span>${esc(what)}</span></li>`).join('')}</ul></details>`;
export function changes(files) {
  const add = files.reduce((n, f) => n + f[1], 0), del = files.reduce((n, f) => n + f[2], 0);
  return `<details class="changed" open><summary>${icon('caret-down')}<strong>${files.length} file${files.length > 1 ? 's' : ''} changed</strong>${count(add, del)}<span class="grow"></span><button type="button" class="ib" data-do="undo" aria-label="Undo these changes" title="Undo these changes">${icon('arrow-counter-clockwise')}</button><button type="button" class="pill" data-do="side" data-to="changes">Review</button></summary>${files.map((f) => `<button type="button" class="file" data-do="side" data-to="changes">${file(f[0])}<strong>${base(f[0])}</strong><span>${f[0].split('/').slice(0, -1).join('/')}</span><span class="grow"></span>${count(f[1], f[2])}</button>`).join('')}</details>`;
}
export const deeds = () => `<div class="deeds">${[['copy', 'copy', 'Copy'], ['reply', 'arrow-bend-up-left', 'Reply'], ['react', 'smiley', 'React'], ['listen', 'speaker-high', 'Listen'], ['export', 'export', 'Copy as Markdown'], ['fork', 'git-branch', 'Fork from here']].map(([a, i, l]) => `<button type="button" class="ib" data-do="${a}" aria-label="${l}" title="${l}">${icon(i)}</button>`).join('')}</div>`;
export const who = (model) => `<div class="who">${brand(model)}<strong>${brandName(model)}</strong></div>`;
const brandName = (model) => (/^(Opus|Sonnet|Haiku|Fable)/.test(model) ? `Claude ${model}` : model);

const drift = (el) => el.animate?.([{ opacity: 0, transform: 'translateY(5px)', filter: 'blur(3px)' }, { opacity: 1, transform: 'none', filter: 'none' }], { duration: calm.matches ? 0 : 240, easing: 'ease-out' });

/** Plays `script` in `host`. `head` says who works when it is not a model, `plain` leaves the code out (the conversations of the
 *  agents tell their steps and nothing else), `pace` hurries it, and nothing goes on while `seen` says that nobody looks. */
export function play(host, script, { model, head, plain = false, pace = 1, seen = () => true, onTeam, onEnd, onStep, scroll, onAsk }) {
  let on = true, steps = 0, began = performance.now(); const done = [], items = { model, steps: [], files: null };
  const live = () => on, ready = () => !on || seen();
  const nap = async (ms) => {
    if (on && !document.hidden) await new Promise((go) => setTimeout(go, calm.matches ? Math.min(ms, 200) : ms / pace));
    await until(ready);
  };
  host.insertAdjacentHTML('beforeend', `<div class="turn live">${head ?? who(model)}<div class="flow"></div></div>`);
  const turn = host.lastElementChild, flow = turn.querySelector('.flow'); enliven(turn); scroll?.();
  let work = null; for (const { pic } of script) if (pic) new Image().src = pic; // It has to be there when its step comes

  /** The line of the work, its rows and the code under them. */
  function open(kind) {
    if (work) return work;
    flow.insertAdjacentHTML('beforeend', `<div class="work"><div class="line"><canvas></canvas><span class="shine">${SAYS[kind]}</span><small></small><span class="pile"></span></div><div class="belt"></div><div class="hold"><div></div></div></div>`);
    const root = flow.lastElementChild, shape = (k) => ({ look: 'search', web: 'search', sheet: 'edit' })[k] ?? k, dots = matrix(root.querySelector('canvas'), shape(kind)), label = root.querySelector('.shine'), small = root.querySelector('small'), belt = root.querySelector('.belt'), hold = root.querySelector('.hold'), rows = [], from = steps, sights = gallery(root, ROW);
    let box = null; drift(root.querySelector('.line'));
    const tell = () => { const n = steps - from; small.textContent = `${n ? `${n} step${n > 1 ? 's' : ''}  ` : ''}${clock((performance.now() - began) / 1000)}`; };
    const timer = setInterval(tell, 500); tell(); scroll?.();
    work = {
      root, rows, get box() { return box ??= codebox(hold.firstChild); },
      is(next, text = SAYS[next]) { dots.set(shape(next)); if (label.textContent !== text) { label.textContent = text; drift(label); } tell(); },
      add(html) {
        steps++;
        const r = document.createElement('div'); r.className = 'step'; r.innerHTML = html; r.style.transform = `translateY(${Math.min(rows.length, 3) * ROW + 14}px)`; r.style.opacity = 0; belt.append(r); r.getBoundingClientRect(); rows.push(r); sights.next(rows);
        rows.forEach((x, i) => { const age = rows.length - 1 - i, y = Math.min(rows.length, 3) - 1 - age; x.style.transform = `translateY(${y * ROW}px)`; x.style.opacity = age > 2 ? 0 : [1, 0.62, 0.36][age]; x.classList.toggle('last', age === 0); });
        belt.style.height = `${Math.min(rows.length, 3) * ROW}px`; tell(); scroll?.(560); return r;
      },
      see: (r, pic) => { sights.show(r, pic, rows); scroll?.(560); },
      code(yes) { if (yes && plain) return; hold.classList.toggle('open', yes); scroll?.(560); },
      /** Folds into its line, and says how long that takes: what it saw flies to the pile before. */
      shut(text) {
        clearInterval(timer); dots.drop(); box?.drop(); work = null;
        const all = done.splice(0), add = all.reduce((n, s) => n + (s[2] ?? 0), 0), del = all.reduce((n, s) => n + (s[3] ?? 0), 0);
        if (!all.length && !text) { if (document.hidden) { root.remove(); return 0; } root.animate([{ opacity: 1, height: `${root.offsetHeight}px` }, { opacity: 0, height: 0 }], { duration: calm.matches ? 0 : 260, easing: 'cubic-bezier(.22,1,.36,1)' }).finished.then(() => root.remove()); return 420; }
        const next = document.createElement('div'), time = Math.max(1, Math.round((performance.now() - began) / 1000)), late = sights.leave();
        next.innerHTML = folded(`<b>${text ?? summary(all)}</b>${add ? ` <small>+${add} −${del}</small>` : ''} <small>${time} s</small>`, all.map(([k, w, , , pic]) => [k, k === 'run' || pic ? w : base(w), pic]));
        setTimeout(() => {
          root.style.height = `${root.offsetHeight}px`; void root.offsetHeight; root.classList.add('shutting'); root.style.height = '26px';
          setTimeout(() => { sights.arrive(next.firstChild); scroll?.(); }, calm.matches ? 0 : 380);
        }, late);
        return late + 420;
      },
    };
    return work;
  }
  const say = async (text) => { const p = document.createElement('div'); p.className = 'said'; p.innerHTML = words(text); flow.append(p); await stream(p, { each: 30 / pace, live, follow: scroll }); };
  /** A step that is only told: it runs for a while and says how it went. */
  const told = (kind, glyph) => async ({ line, file: path, out, pic, ms = 1100 }) => {
    const w = open(kind), name = line ?? base(path); w.is(kind); w.code(false);
    const r = w.add(`${/\.(xlsx|pdf|docx)$/.test(name) ? file(name) : icon(glyph)}<span>${kind === 'run' ? `<kbd>${esc(name)}</kbd>` : esc(name)}</span><small>${{ run: 'running', sheet: 'writing', search: 'searching', look: 'looking' }[kind] ?? 'reading'}</small>`); onStep?.(kind, name, ms / pace);
    if (pic) { await nap(420); if (!on) return; w.see(r, pic); } await nap(ms); if (!on) return;
    r.querySelector('small').innerHTML = kind === 'run' ? `<b class="ok">${esc(out)}</b>` : esc(out ?? ''); done.push([kind, name, , , pic]); items.steps.push([kind, name, pic]); await nap(kind === 'run' ? 520 : 260);
  };
  const deed = {
    async say({ text, past }) { if (past) { items.note ??= text; flow.insertAdjacentHTML('beforeend', `<div class="said">${words(text)}</div>`); return; } if (work) { await nap(work.shut()); if (!on) return; } items.note ??= text; await say(text); await nap(240); },
    async read(one) {
      const { file: path, text } = one; if (plain || !text) return told('read', 'file-text')(one);
      const w = open('read'); w.is('read'); const r = w.add(`${icon('file-text')}<span>${base(path)}</span><small>reading</small>`); w.code(true); onStep?.('read', path); await nap(160); if (!on) return;
      await w.box.read(text, path, live, pace); if (!on) return; done.push(['read', path]); items.steps.push(['read', base(path)]); r.querySelector('small').textContent = `${text.split('\n').length} lines`;
    },
    async edit({ file: path, lines = [] }) {
      const w = open('edit'), add = lines.filter((l) => l[0] === '+').length, del = lines.filter((l) => l[0] === '-').length; w.is('edit'); onStep?.('edit', path);
      const r = w.add(`${file(path)}<span>${base(path)}</span>${plain ? '' : '<span class="bars"></span>'}<small>${plain ? 'editing' : ''}</small>`), small = r.querySelector('small');
      if (plain) { await nap(1500); small.textContent = 'edited'; done.push(['edit', path]); items.steps.push(['edit', base(path)]); return nap(200); }
      w.code(true); await nap(220); if (!on) return;
      await w.box.edit(lines, path, live, { target: r, pace, told: (a, d) => { small.innerHTML = count(a, d); } }); if (!on) return;
      small.innerHTML = count(add, del); done.push(['edit', path, add, del]); items.steps.push(['edit', base(path)]); await nap(160);
    },
    run: told('run', 'terminal-window'), search: told('search', 'magnifying-glass'), look: told('look', 'eye'), web: told('web', 'globe'), sheet: told('sheet', 'rows'),
    async team({ all, since = 0 }) {
      began -= since * 1000;
      const w = open('help'); w.is('help'); w.code(false); w.add(`${icon('users')}<span>${all.map((a) => a.name).join(', ')}</span><small>working</small>`);
      items.team = all; onTeam?.(all, live, { since, asks }); done.push(['team', `${all.length} subagents`]); await nap(900);
    },
    async answer({ text, refused, files, opens }) {
      await team.over; if (!on) return; if (team.refused && refused) text = refused;
      if (work) { await nap(work.shut()); if (!on) return; }
      items.text = text; await say(text); if (!on) return;
      if (files && !plain) { items.files = files; await nap(160); if (!on) return; flow.insertAdjacentHTML('beforeend', `<div class="rise">${changes(files)}</div>`); scroll?.(); await nap(300); }
      if (!plain) flow.insertAdjacentHTML('beforeend', `<div class="rise">${deeds()}</div>`); scroll?.(); items.opens = opens;
    },
  };
  /** The card of a permission (speech/ask.rs): the work of whoever asks waits here until somebody answers. */
  function asks({ title, reason, detail }) {
    flow.insertAdjacentHTML('beforeend', `<div class="permit" role="group" aria-label="${esc(title)}"><header>${icon('hand-palm')}<strong>${esc(title)}</strong></header><p>${esc(reason)}</p><code>${esc(detail)}</code><div><button type="button">Don’t allow</button><button type="button" class="yes">Allow</button></div></div>`);
    const card = flow.lastElementChild; onAsk?.(true); scroll?.();
    return new Promise((answered) => card.querySelectorAll('button').forEach((b) => { b.onclick = () => {
      const yes = b.classList.contains('yes'); team.refused = !yes; onAsk?.(false); answered(yes); card.inert = true;
      card.animate([{ opacity: 1, height: `${card.offsetHeight}px` }, { opacity: 0, height: 0, paddingBlock: 0, marginTop: '-9px' }], { duration: calm.matches ? 0 : 300, easing: 'cubic-bezier(.22,1,.36,1)' }).finished.then(() => card.remove());
    }; }));
  }
  const team = { over: Promise.resolve(), refused: false }, mood = (state) => lifeOf(turn.querySelector('.who [data-face]'))?.set({ state });
  // Stop must release the composer even while an offscreen frame is suspended.
  let cancel;
  const stopped = new Promise((resolve) => { cancel = resolve; });
  async function run() {
    await until(ready); if (!on) return;
    began = performance.now(); mood('work'); if (!script[0].past) { open('think'); await nap(script[0].do === 'say' ? 900 : 700); }
    for (const one of script) {
      await until(ready); if (!on) return;
      await deed[one.do](one);
    }
  }
  const ended = Promise.race([run(), stopped]).then(() => {
    turn.classList.remove('live'); const how = on; on = false; mood('done');
    onEnd?.(how, items); return how;
  });
  return {
    turn, ended, get live() { return on; }, set waits(p) { team.over = p; },
    stop(quiet) { if (!on) return; on = false; cancel(); if (work) work.shut(quiet ? undefined : 'Stopped'); if (!quiet) flow.insertAdjacentHTML('beforeend', '<p class="hushed">You stopped it here.</p>'); },
  };
}

/** The card over the composer: Bruh at his keyboard, the bar of all of them and a line for each (crew/team.rs). `since` is how long they
 *  had been at it, and `asks` shows what one of them needs an answer for. */
export function crew(host, all, live, onDone, inside, still = calm.matches, { since = 0, asks } = {}) {
  host.innerHTML = `<div class="crew"><canvas class="grain" aria-hidden="true"></canvas><header><span class="typist"><img alt="Bruh at his keyboard" width="66" height="70"></span><div><strong>Bruh</strong><span class="shine">Leading ${all.length} subagents</span></div><button type="button" class="tally" aria-expanded="true"><span>0 of ${all.length} done</span>${icon('caret-down')}</button></header><canvas class="loom"></canvas><div class="mates">${all.map((a, n) => `<button type="button" class="mate" data-mate="${n}">${face(a.tone, 21, { model: a.model, state: 'work' })}<strong>${a.name}</strong><span>${a.model}${a.effort ? ` · ${a.effort}` : ''}</span><span class="shine"></span><span class="grow"></span><time>0:00</time><span class="state"><canvas data-matrix="think"></canvas></span></button>`).join('')}</div></div>`;
  const root = host.firstElementChild, bar = loom(root.querySelector('.loom')), tally = root.querySelector('.tally'), img = root.querySelector('.typist img');
  const dress = (glad) => { corner(root.querySelector('.grain')); img.src = `/assets/typist-${glad || calm.matches ? 'glad-' : ''}${document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light'}.webp`; };
  dress(); const watch = new MutationObserver(() => dress(over === all.length)); watch.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  enliven(root); let over = 0; const from = performance.now() - since / 6 * 1000; bar.set(0, 1);
  tally.onclick = () => { const open = tally.getAttribute('aria-expanded') !== 'true'; tally.setAttribute('aria-expanded', open); root.classList.toggle('folded', !open); };
  root.querySelectorAll('.mate').forEach((m) => { m.onclick = () => inside?.(all[m.dataset.mate]); });
  const rows = [...root.querySelectorAll('.mate')], ends = all.map((a) => a.work.reduce((n, w) => n + (Number(w[2]) || 0), since / 6));
  const timer = setInterval(() => rows.forEach((r, i) => { if (!r.classList.contains('over')) r.querySelector('time').textContent = clock((performance.now() - from) / 1000 * 6); }), 170);
  return Promise.all(all.map(async (a, i) => {
    const row = rows[i], shine = row.querySelector('.shine'), dots = row.querySelector('[data-matrix]');
    const does = async ([text, kind, s]) => {
      if (!live() || (still && typeof s === 'number')) return; shine.textContent = text; lifeOf(dots)?.set(kind);
      if (typeof s === 'number') { await new Promise((go) => setTimeout(go, s * 1000)); return; }
      const next = (await asks(s)) ? s.yes : s.no; ends[i] = (performance.now() - from) / 1000 + next[2]; await does(next);
    };
    for (const one of a.work) await does(one);
    if (!live() || root.parentElement !== host) return;
    row.classList.add('over'); row.querySelector('time').textContent = clock(ends[i] * 6); shine.textContent = ''; row.querySelector('.state').innerHTML = `<b class="tick">${icon('check')}</b>`; lifeOf(row.querySelector('[data-face]'))?.set({ state: 'done' });
    over++; bar.set(over / all.length, 1 - over / all.length); tally.firstElementChild.textContent = `${over} of ${all.length} done`; enliven(root);
  })).then(async () => {
    clearInterval(timer);
    if (!live() || root.parentElement !== host) { watch.disconnect(); bar.drop(); return ends; }
    dress(true); root.querySelector('header .shine').className = 'soft'; root.querySelector('header .soft').textContent = 'Everyone is done';
    if (!still) await new Promise((go) => setTimeout(go, 1700)); if (live()) onDone?.(); watch.disconnect(); bar.drop(); return ends;
  });
}
