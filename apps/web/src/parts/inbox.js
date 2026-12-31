// The inbox of the app (app/pages.js), alive: a letter is opened, Bruh prepares the answer, it is sent and the letter leaves the list.
import * as D from '../app/data.js';
import { inbox } from '../app/pages.js';
import { esc, icon, nap, until } from '../app/parts.js';
import { calm } from '../app/motion.js';
const EASE = 'cubic-bezier(.22,1,.36,1)';
const DRAFTS = {
  'Toby Vance': 'Hi Toby, your 40 minutes are safe. The update moved unsaved runs to Drafts: open it and press Restore.',
  'Lucy Ferris': 'Congratulations on your first 5K, Lucy! It was saved on your watch. Open the app near it and it will appear.',
  'Rosa Arden': 'They look great, Rosa. I would put the map first and leave the rest as it is.',
};

export default function (el, seen) {
  const fresh = () => D.inbox.map(({ at, ...m }) => m), S = { box: 'inbox', letter: null, mail: fresh() }, looked = () => seen() && el.parentElement.classList.contains('on');
  let own = false, round = 0, writing = 0;
  const find = (q) => el.querySelector(q), letter = () => S.mail.find((m) => m.from === (find('.letter[aria-pressed=true]')?.dataset.to));
  /** The page again, with each letter coming from where it was. */
  function draw(open = true) {
    const was = new Map([...el.querySelectorAll('.letter')].map((l) => [l.dataset.to, l.offsetTop])), high = find('.mail > .scroll')?.scrollTop ?? 0; writing++;
    el.innerHTML = inbox(S); find('[data-do=back]')?.remove(); find('.mail > .scroll').scrollTop = high; const one = letter();
    find('.open > .pill')?.remove();
    if (one) find('.open').insertAdjacentHTML('beforeend', `<div class="reply"><p data-empty="Reply to ${esc(one.from)}…"></p><div><button type="button" class="pill" data-do="prepare">${icon('note-pencil')}Bruh</button><span class="grow"></span><button type="button" class="send" data-do="send" aria-label="Send" disabled>${icon('arrow-up')}</button></div></div>`);
    if (calm.matches) return;
    el.querySelectorAll('.letter').forEach((l) => { const y = was.get(l.dataset.to); if (y !== undefined && y !== l.offsetTop) l.animate([{ transform: `translateY(${y - l.offsetTop}px)` }, { transform: 'none' }], { duration: 420, easing: EASE }); });
    if (open) find('.open > div')?.animate([{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], { duration: 320, easing: EASE });
  }
  async function prepare() {
    const one = letter(), p = find('.reply p'), send = find('.reply .send'); if (!one || p.textContent) return; const me = ++writing;
    const text = DRAFTS[one.from] ?? 'Thank you, I have seen it. I will answer you today.', button = find('[data-do=prepare]'); button.classList.add('busy');
    if (calm.matches) p.textContent = text; else for (const w of text.split(' ')) { await nap(62); await until(looked); if (me !== writing) return; const s = document.createElement('span'); s.className = 'w'; s.textContent = w; p.append(s, ' '); }
    button.classList.remove('busy'); send.disabled = false; send.classList.add('ready');
  }
  async function send() {
    const p = find('.reply p'), text = p?.textContent.trim(), one = letter(), me = ++writing; if (!text) return;
    const said = document.createElement('p'); said.className = 'bubble sent'; said.textContent = text; find('.open > div').append(said); p.textContent = ''; find('.reply .send').classList.remove('ready'); find('.reply .send').disabled = true;
    if (!calm.matches) said.animate([{ opacity: 0, transform: 'translateY(26px) scale(.97)' }, { opacity: 1, transform: 'none' }], { duration: 420, easing: EASE });
    await nap(1500); if (me === writing) move(one, 'archived');
  }
  async function move(one, to) {
    const row = [...el.querySelectorAll('.letter')].find((l) => l.dataset.to === one.from), me = ++writing;
    if (row && !calm.matches) await row.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translateX(-28px)' }], { duration: 230, easing: 'ease-in', fill: 'forwards' }).finished;
    if (me !== writing) return; one.at = one.at === to ? undefined : to; S.letter = null; draw();
  }
  const open = (from) => { S.letter = from; draw(); };
  el.addEventListener('click', (e) => {
    const t = e.target.closest('[data-do]'); if (!t) return; own = true; const one = letter(), what = t.dataset.do;
    if (what === 'letter') open(t.dataset.to); else if (what === 'box') { S.box = t.dataset.to; S.letter = null; draw(); }
    else if (what === 'prepare') prepare(); else if (what === 'send') send(); else if (what === 'later') move(one, 'later'); else if (what === 'put') move(one, 'archived');
    else if (what === 'refresh') t.firstElementChild.animate([{ rotate: '0deg' }, { rotate: '360deg' }], { duration: 700, easing: EASE });
  });
  draw(false);
  (async () => {
    const wait = async (ms) => { await until(looked); await nap(ms); await until(looked); return own; };
    if (calm.matches) return;
    for (;;) {
      for (const from of Object.keys(DRAFTS)) { if (await wait(1500)) return; open(from); if (await wait(1100)) return; await prepare(); if (await wait(1300)) return; await send(); if (await wait(1100)) return; }
      S.mail = fresh(); S.letter = null; draw(); round++;
    }
  })();
}
