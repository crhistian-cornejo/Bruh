// The demo: it starts when the app comes into sight, uses it as a person would, with a pointer of its own, and goes round and round.
// It only stops when somebody takes the app.
import { nap, until } from './parts.js';
import { calm } from './motion.js';
import { POINTER } from '../scripts/pointer.js';
import * as D from './data.js';
const STOP = Symbol('stop'), out = (t) => 1 - (1 - t) ** 3;

export function tour({ root, S, go, send, field, grow, openSide, turnOf, room, begin }) {
  const hand = document.createElement('div'); hand.className = 'hand'; hand.setAttribute('aria-hidden', 'true'); hand.innerHTML = POINTER; root.append(hand);
  let run = 0, spot = [0.62, 0.7], touched = false, hovering = null;
  const wide = () => root.clientWidth > 760, box = () => root.getBoundingClientRect(), put = () => { hand.style.translate = `${spot[0] * root.clientWidth}px ${spot[1] * root.clientHeight}px`; };
  /** Where it presses, a ring opens. On a phone there is no pointer and the ring says it alone. */
  const ping = (x, y) => { const i = document.createElement('i'); i.className = 'ping'; i.style.left = `${x}px`; i.style.top = `${y}px`; root.append(i); i.onanimationend = (e) => { if (e.target === i) i.remove(); }; };
  const looking = () => root.seen && !document.hidden;
  async function loop() {
    const mine = ++run, wait = async (ms) => { await nap(ms); await until(() => looking() || mine !== run); if (mine !== run) throw STOP; };
    const find = (q) => { const el = typeof q === 'string' ? root.querySelector(q) : q; if (!el) return null; const r = el.getBoundingClientRect(), o = box(); return r.width && r.left < o.right && r.right > o.left && r.top < o.bottom && r.bottom > o.top && getComputedStyle(el).visibility !== 'hidden' ? el : null; };
    /** Over something, by a way that is not quite straight. */
    const move = async (el, at = [0.5, 0.55]) => {
      const r = el.getBoundingClientRect(), o = box(), to = [(r.left + r.width * at[0] - o.left) / o.width, (r.top + r.height * at[1] - o.top) / o.height], from = [...spot], far = Math.hypot((to[0] - from[0]) * o.width, (to[1] - from[1]) * o.height), ms = Math.min(860, 240 + far * 0.95), bend = Math.min(46, far * 0.12) / o.height, start = performance.now();
      hand.classList.add('on'); await new Promise((done) => { const step = (now) => { if (mine !== run) return done(); const t = Math.min(1, (now - start) / ms), e = t < 0.5 ? 2 * t * t : 1 - (2 - 2 * t) ** 2 / 2; spot = [from[0] + (to[0] - from[0]) * e, from[1] + (to[1] - from[1]) * e - Math.sin(e * Math.PI) * bend]; put(); t < 1 && mine === run ? requestAnimationFrame(step) : done(); }; requestAnimationFrame(step); }); await wait(60);
    };
    /** Only what is inside the app moves: the page stays where the reader left it. */
    const reach = async (el) => {
      const s = el.closest('.scroll'); if (!s) return;
      const r = el.getBoundingClientRect(), o = s.getBoundingClientRect();
      const delta = r.top < o.top + 8 ? r.top - o.top - 40 : r.bottom > o.bottom - 24 ? r.bottom - o.bottom + 40 : 0;
      if (!delta) return;
      const from = s.scrollTop, start = performance.now();
      await new Promise((done) => {
        function slide(now) {
          if (mine !== run) return done();
          const t = Math.min(1, (now - start) / 280);
          s.scrollTop = from + delta * out(t);
          if (t < 1) requestAnimationFrame(slide); else done();
        }
        requestAnimationFrame(slide);
      });
      await wait(0);
    };
    const press = async (q, instead) => { const el = find(q); if (!el || !wide()) { if (el) { const r = el.getBoundingClientRect(), o = box(); ping(r.left + r.width / 2 - o.left, r.top + r.height / 2 - o.top); await wait(240); } if (instead) instead(); else el?.click(); return wait(200); } await reach(el); await move(el); el.classList.add('pressed'); await wait(110); hand.classList.add('down'); ping(spot[0] * root.clientWidth, spot[1] * root.clientHeight); await wait(170); hand.classList.remove('down'); el.classList.remove('pressed'); el.click(); await wait(160); };
    /** Along a figure, that shows what is under the pointer. */
    const sweep = async (q, from, to, ms = 1700) => { const el = find(q); if (!el || !wide()) return; await move(el, [from, 0.5]); hovering = el; const start = performance.now(); await new Promise((done) => { const step = (now) => { if (mine !== run) return done(); const t = Math.min(1, (now - start) / ms), r = el.getBoundingClientRect(), o = box(), x = r.left + r.width * (from + (to - from) * (0.5 - Math.cos(t * Math.PI) / 2)), y = r.top + r.height * 0.5; spot = [(x - o.left) / o.width, (y - o.top) / o.height]; put(); el.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y })); t < 1 && mine === run ? requestAnimationFrame(step) : done(); }; requestAnimationFrame(step); }); await wait(500); hovering = null; el.dispatchEvent(new PointerEvent('pointerleave')); };
    const type = async (text) => { for (let i = 1; i <= text.length; i++) { const f = field(); if (!f || mine !== run) throw STOP; f.value = text.slice(0, i); grow(); await nap(text[i - 1] === ' ' ? 44 : 24); } await wait(420); };
    const close = () => { const e = root.querySelector('.engine[aria-expanded=true]'); return e ? press(e) : null; };
    try {
      for (let round = 0; ; round++) {
        // The page opens with work going on (app/opening.js): somebody needs an answer, gets it and everything ends
        if (round) { openSide(null); begin(); go('chat', { chat: 'friday' }); }
        await wait(3600); await press('.permit .yes'); await turnOf('friday')?.ended; await wait(3400);
        // A thread that answers with figures
        await press('.rail [data-to=report]', () => go('chat', { chat: 'report' })); await turnOf('report')?.ended; await wait(900); const talk = root.querySelector('.main .talk'), graph = talk?.querySelector('.graph');
        if (graph) { talk.scrollTo({ top: graph.offsetTop - 150, behavior: 'smooth' }); await wait(700); await sweep(graph, 0.1, 0.8, 2100); } await wait(700);
        // What goes on by itself, and what came in
        await press('.rail [data-do=automations]', () => go('automations')); await wait(2600); await press('.rail [data-do=inbox]', () => go('inbox')); await wait(2800);
        // A new thread: the model, the effort, the question
        begin(); await press('.rail [data-do=new]', () => go('new', { chat: null })); field().value = ''; grow(); await wait(900);
        if (wide()) {
          await press('.engine'); await wait(420); await press('.picker [data-to=codex]'); await wait(620); await press('.picker [data-to="GPT-6.3 Astra"]'); await wait(420);
          const range = root.querySelector('[data-in=effort]');
          for (const e of [3, 4, 2]) { if (!range?.isConnected) throw STOP; await move(range, [0.035 + 0.93 * S.effort / 4, 0.5]); await Promise.all([
            move(range, [0.035 + 0.93 * e / 4, 0.5]),
            wait(170).then(() => { if (range.isConnected) { range.value = e; range.dispatchEvent(new Event('input', { bubbles: true })); } }),
          ]); await wait(300); }
          await press('.picker [data-to=claude]'); await wait(420); await press('.picker [data-to="Opus 5.6"]'); await wait(420); await close();
        }
        await type(D.PROMPT); await press('.composer .send', () => send(D.PROMPT, D.TURN)); await turnOf(S.chat)?.ended; await wait(3000);
        if (S.side) { await press('.side [data-to=changes]'); await wait(2800); await press('.side [data-do=side-off]', () => openSide(null)); await wait(500); }
        // A group that answers, and somebody of it alone
        await press('.rail [data-to=launch]', () => go('group', { chat: 'launch' })); await until(() => mine !== run || room('launch')?.did >= 2); await wait(2200);
        await press('.rail [data-to=scout]', () => go('agent', { chat: 'scout' })); await until(() => mine !== run || room('scout')?.did >= 1); await wait(2600);
        // What waits for a review, and what was spent
        await press('.rail [data-do=pulls]', () => go('pulls', { pull: null })); await wait(1500); await press('.main .pr', () => {}); await wait(1800); await press('.main [data-to=changes]'); await wait(2800);
        await press('.rail [data-do=usage]', () => go('usage')); await wait(1700); await sweep('.main .days', 0.15, 0.85, 2300); await press('.main [data-range="90d"]'); await wait(1900); await press('.main [data-only="1"]'); await wait(1900);
      }
    } catch (e) { if (e !== STOP) throw e; }
  }
  let on = false;
  function pause() {
    touched = true;
    run++; on = false;
    hand.classList.remove('on', 'down');
    root.querySelector('.pressed')?.classList.remove('pressed');
    hovering?.dispatchEvent(new PointerEvent('pointerleave'));
    hovering = null;
  }
  function start() {
    if (on || calm.matches) return;
    on = true; put(); loop();
  }
  // Once the visitor takes over, coming back from a card must keep their work.
  const take = (e) => { if (e.isTrusted) pause(); };
  root.addEventListener('pointerdown', take, { capture: true });
  root.addEventListener('keydown', take, { capture: true });
  root.addEventListener('input', (e) => { if (e.target.matches('textarea')) pause(); });
  calm.addEventListener('change', () => { if (calm.matches && on) pause(); });
  new IntersectionObserver(([e]) => {
    root.seen = e.isIntersecting && e.intersectionRatio >= .28;
    if (root.seen && !touched) start();
  }, { threshold: .28 }).observe(root);
  return { start, pause, get on() { return on; } };
}
