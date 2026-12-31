// Who is who: a row of faces and, under it, the room of whoever is chosen, which is the one of the app (app/rooms.js). The light of
// the scene goes to who is speaking, in the colour of that face.
import { agent } from '../figure/figure.js';
import { agents, groups, TONES } from '../app/data.js';
import { enliven, icon } from '../app/parts.js';
import { rooms, trio } from '../app/rooms.js';
import { calm } from '../app/motion.js';
const TEAM = groups[0], rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);

export default function (el, seen) {
  const scene = el.querySelector('.silk'), room = el.querySelector('.room'), form = room.querySelector('form'), field = form.querySelector('textarea'), send = form.querySelector('.send');
  const buttons = new Map([...el.querySelectorAll('[data-who]')].map((b) => [b.dataset.who, b])), speaking = []; let now = null;
  el.querySelector('.trio-at').innerHTML = trio(TEAM.who, 58, 'big'); send.innerHTML = icon('arrow-up'); enliven(el);
  const lives = new Map(agents.map((a) => [a.id, agent(buttons.get(a.id).querySelector('canvas'), { tone: a.tone, state: 'rest' })]));

  // MARK: The light
  const halo = scene.halo = { at: new Float32Array(4), tint: new Float32Array(3) }; let frame = 0, was = 0, lit = false;
  function aim() {
    const id = speaking.at(-1) ?? now, face = buttons.get(id).querySelector('.big').getBoundingClientRect(), all = scene.getBoundingClientRect(), a = agents.find((x) => x.id === id);
    return [(face.left + face.width / 2 - all.left) / all.width, (face.top + face.height / 2 - all.top) / all.height, Math.max(0.082, buttons.get(id).offsetWidth * 0.00074), 1, ...(a ? rgb(TONES[a.tone]) : [0.93, 0.33, 0.55])];
  }
  function go(t) {
    const dt = Math.min(0.05, (t - was) / 1000), to = aim(), k = calm.matches || !lit ? 1 : 1 - Math.exp(-dt * 6.5); was = t; let far = 0;
    to.forEach((v, n) => { const list = n < 4 ? halo.at : halo.tint, i = n < 4 ? n : n - 4, gap = v - list[i]; list[i] += gap * k; far = Math.max(far, Math.abs(gap * (1 - k))); }); lit = true;
    frame = far > 0.0008 && seen() ? requestAnimationFrame(go) : 0; if (!frame) scene.dispatchEvent(new Event('repaint'));
  }
  const light = () => { if (frame) return; was = performance.now(); frame = requestAnimationFrame(go); };

  // MARK: The room
  const grow = () => { field.style.height = '0'; field.style.height = `${Math.min(96, field.scrollHeight)}px`; send.classList.toggle('ready', !!field.value.trim()); };
  const talks = rooms({
    looking: (r) => seen() && now === r.id, field: () => field, rail() {},
    sent() { send.animate([{ transform: 'scale(.82)' }, { transform: 'none' }], { duration: 260, easing: 'ease-out' }); },
    speaks(id, on) {
      if (on) speaking.push(id); else speaking.splice(speaking.indexOf(id), 1);
      const busy = speaking.includes(id); lives.get(id).set({ state: busy ? 'work' : 'done' }); buttons.get(id).classList.toggle('on', busy); light();
      if (!busy) setTimeout(() => { if (!speaking.includes(id)) lives.get(id).set({ state: 'rest' }); }, 2600);
    },
  });
  function choose(id) {
    if (now === id) return; const before = now; now = id; if (before) talks.leave(before);
    buttons.forEach((b, who) => b.setAttribute('aria-pressed', who === id)); const name = id === TEAM.id ? TEAM.name : agents.find((a) => a.id === id).name;
    field.value = ''; field.placeholder = `Message ${name}`; field.setAttribute('aria-label', `Message ${name}`); grow();
    room.querySelector('.talk')?.remove(); const { node } = talks.enter(id, id === TEAM.id); form.before(node); node.scrollTop = node.scrollHeight; enliven(el);
    if (!calm.matches && before) node.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 380, easing: 'cubic-bezier(.22, 1, .36, 1)' }); light();
  }
  buttons.forEach((b, id) => { b.onclick = () => { lives.get(id)?.poke(); choose(id); }; });
  field.oninput = (e) => { if (e.isTrusted) talks.take(now); grow(); };
  // What was typing itself makes way for whoever wants to write
  field.onpointerdown = () => { if (talks.of(now)?.own) return; talks.take(now); field.value = ''; grow(); };
  field.onkeydown = (e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); form.requestSubmit(); } };
  form.onsubmit = (e) => { e.preventDefault(); const text = field.value.trim(); if (!text) return; field.value = ''; grow(); talks.ask(now, text); };
  choose(TEAM.id); new ResizeObserver(light).observe(scene);
  return { seen(yes) { if (yes) light(); } };
}
