// The small pieces every page of the demo is made of.
import { FILES, TONES, clientOf } from './data.js';
import { agent, bruh } from '../figure/figure.js';
import { matrix, calm } from './motion.js';
export const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
export const icon = (name, more = '') => `<svg class="i ${more}" aria-hidden="true"><use href="#i-${name}"/></svg>`;
export const btn = (act, name, label, more = '') => `<button type="button" class="ib ${more}" data-do="${act}" aria-label="${label}" title="${label}">${icon(name)}</button>`;
export const base = (path) => path.split('/').pop();
const DOCS = { xlsx: 'excel', pdf: 'pdf', docx: 'word' };
export const file = (path, size = 15) => { const doc = DOCS[path.split('.').pop()]; if (doc) return `<img class="doc-i" src="/assets/app/${doc}.svg" width="${size}" height="${size}" alt="">`; const kind = FILES[path.split('.').pop()]; return kind ? `<span class="ft ft-${kind}" style="--s:${size}px"></span>` : icon('file-text'); };
export const brand = (model, size = 15) => { const c = typeof model === 'object' ? model : clientOf(model); return `<img class="brand-i${c.mono ? ' mono' : ''}" src="/assets/${c.icon}" width="${size}" height="${size}" alt="${c.name}">`; };
/** A face takes 1.2 times its head: the canvas goes over the room it has. */
export const face = (tone, head, more = {}) => `<span class="face" style="--h:${head}px"><canvas data-face="${tone}" data-portrait="${more.portrait ?? 0}" data-state="${more.state ?? 'rest'}"></canvas>${more.model ? `<em>${brand(more.model, Math.round(head * 0.42))}</em>` : ''}</span>`;
export const tile = (tone, side, head, more) => `<span class="tile" style="--side:${side}px;--tone:${TONES[tone % 10]}">${face(tone, head, more)}</span>`;
export const mark = (project, size = 18) => (project.icon ? `<img class="mark" src="/assets/${project.icon}" width="${size}" height="${size}" alt="">` : `<span class="mark" style="--a:${project.tint[0]};--b:${project.tint[1]};width:${size}px;height:${size}px">${project.name.slice(0, 2).toUpperCase()}</span>`);
export const count = (add, del) => `<span class="plus">+${add}</span>${del ? ` <span class="less">−${del}</span>` : ''}`;
/** What the answers of the demo are written with: bold, code, lists, titles, citations and figures (`[[name]]`, in figures.js). */
export function words(text) {
  const line = (s) => esc(s).replace(/\[p\. (\d+)\]\((\w+)\)/g, '<button type="button" class="cite" data-cite="$2">p. $1</button>').replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>').replace(/`(.+?)`/g, (_, p) => `<code>${/\.\w+$/.test(p) ? file(p, 14) : ''}${p}</code>`);
  return text.split('\n\n').map((part) => {
    if (part.startsWith('[[')) return `<div class="plot atom" data-plot="${part.slice(2, -2)}"></div>`;
    if (part.startsWith('### ')) return `<h5>${line(part.slice(4))}</h5>`;
    if (part.startsWith('- ')) return `<ul>${part.split('\n').map((l) => `<li>${line(l.slice(2))}</li>`).join('')}</ul>`;
    if (/^1\. /.test(part)) return `<ol>${part.split('\n').map((l) => `<li>${line(l.replace(/^\d+\. /, ''))}</li>`).join('')}</ol>`;
    return `<p>${line(part)}</p>`;
  }).join('');
}
/** Writes what is inside `el` as it would arrive: nothing is there before its turn, not even a bullet, an icon or the room it
 *  takes. A piece of code, a citation and a figure come whole. Ends when the last word is there. */
export function stream(el, { each = 30, most = 7000, live = () => true, follow } = {}) {
  if (calm.matches || document.hidden) { follow?.(); return Promise.resolve(); }
  const bits = [], hide = (n) => { n.hidden = true; };
  const cut = (node) => {
    if (node.nodeType === 3) {
      const out = document.createDocumentFragment();
      for (const b of node.textContent.split(/(\s+)/)) { if (!b.trim()) { out.append(b); continue; } const s = document.createElement('span'); s.className = 'w'; s.textContent = b; hide(s); bits.push([s, 1]); out.append(s); }
      node.replaceWith(out);
    } else if (node.matches?.('code, .cite, .atom')) { node.classList.add('w'); hide(node); bits.push([node, node.matches('.atom') ? 16 : 2]); } else { if (node !== el) hide(node); [...node.childNodes].forEach(cut); }
  };
  cut(el);
  const total = bits.reduce((n, b) => n + b[1], 0), pace = Math.min(each, most / Math.max(1, total));
  return new Promise((done) => {
    let from = 0, n = 0, due = 0, tall = 0;
    const step = (now) => {
      from ||= now;
      if (!live()) return done();
      while (n < bits.length && now - from >= due) {
        const [b, long] = bits[n++]; due += long * pace; b.hidden = false;
        for (let up = b.parentElement; up && up !== el && up.hidden; up = up.parentElement) up.hidden = false;
        if (b.matches('.atom')) enliven(b.parentElement);
      }
      if (el.offsetHeight !== tall) { tall = el.offsetHeight; follow?.(); }
      if (n < bits.length) return requestAnimationFrame(step);
      // What has arrived is plain text again: it can be selected and it wraps as it should
      setTimeout(() => { for (const [b] of bits) if (b.matches('span.w')) b.replaceWith(b.textContent); else b.classList.remove('w'); el.normalize(); }, 460);
      done();
    };
    requestAnimationFrame(step);
  });
}
/** Waits until something can be seen: what nobody looks at does not go on. */
export const until = async (yes, every = 260) => { while (!yes()) await new Promise((go) => setTimeout(go, every)); };
export const nap = (ms) => new Promise((go) => setTimeout(go, ms));

// MARK: What is alive in a piece of page
const alive = new Map();
let figures; // Who draws `[data-plot]`: figures.js says it when it loads, so that this file needs nothing from it.
export const drawWith = (made) => { figures = made; };
/** Gives life to the faces and matrices that are new under `root`, and takes it from the ones that left. */
export function enliven(root) {
  for (const [el, it] of alive) if (!el.isConnected) { it.destroy?.(); it.drop?.(); alive.delete(el); }
  root.querySelectorAll('canvas[data-face]').forEach((c) => { if (!alive.has(c)) alive.set(c, agent(c, { tone: +c.dataset.face, portrait: +c.dataset.portrait, state: c.dataset.state })); });
  root.querySelectorAll('canvas[data-matrix]').forEach((c) => { if (!alive.has(c)) alive.set(c, matrix(c, c.dataset.matrix)); });
  root.querySelectorAll('[data-plot]').forEach((c) => { if (!alive.has(c) && !c.hidden) alive.set(c, figures?.(c, c.dataset.plot) ?? {}); });
  root.querySelectorAll('canvas[data-bruh]').forEach((c) => { if (!alive.has(c)) alive.set(c, bruh(c, { palette: 0, shape: 'ears', follow: c.dataset.bruh !== 'still' })); });
}
export const lifeOf = (canvas) => alive.get(canvas);
export const clock = (s) => `${s / 60 | 0}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
