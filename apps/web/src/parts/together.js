// The keyboard, faces, progress and tools come from the workspace itself.
import { brand, icon, nap, stream } from '../app/parts.js';
import { crew, who } from '../app/turn.js';
import { calm } from '../app/motion.js';

const team = [
  { name: 'Coder', tone: 0, model: 'Opus 5.6', work: [['Reading mood.rs', 'read', 1.9], ['Editing mood.rs', 'edit', 3.4]] },
  { name: 'Designer', tone: 1, model: 'Sonnet 5.6', work: [['Reading Face.kt', 'read', 1.4], ['Editing Palette.swift', 'edit', 2.4]] },
  { name: 'Tester', tone: 4, model: 'GPT-6.3 Astra', work: [['Reading mood.rs', 'read', 2.6], ['Running cargo test', 'run', 4.6]] },
];

export default function (el) {
  const app = el.querySelector('.bruh'), ask = app.querySelector('.mine'), turn = app.querySelector('.turn');
  const at = app.querySelector('.crew-at'), said = app.querySelector('.said'), text = said.textContent;
  app.querySelector('.engine').innerHTML = `${brand('Opus 5.6')}<strong>Opus 5.6</strong><span>High</span>${icon('caret-down')}`;
  app.querySelector('.who').outerHTML = who('Opus 5.6');
  new ResizeObserver(() => { app.style.zoom = el.clientWidth / (el.clientWidth > 440 ? 540 : 432); }).observe(el);

  let version = 0, taken = false;
  const ready = (yes) => {
    ask.classList.toggle('in', yes); turn.classList.toggle('in', yes); at.classList.toggle('open', yes);
  };
  const inside = (agent) => {
    const row = team.indexOf(agent);
    const done = at.querySelectorAll('.mate')[row].classList.contains('over');
    const detail = el.clientWidth <= 440 ? ask.querySelector('p') : said;
    detail.setAttribute('role', 'status');
    detail.textContent = done ? `${agent.name} finished ${agent.work.at(-1)[0].toLowerCase()}.` : `${agent.name} · ${at.querySelectorAll('.mate .shine')[row].textContent}`;
  };
  at.addEventListener('click', () => { taken = true; });
  async function play() {
    if (taken) return;
    const id = ++version, current = () => version === id;
    if (!el.seen) return;
    const still = calm.matches || document.hidden;
    said.textContent = text; ready(true);
    await crew(at, team, current, null, inside, still);
    while (current() && !taken && !still) {
      await nap(3600);
      if (!current() || taken || at.contains(document.activeElement)) return;
      ready(false); await nap(700);
      if (!current()) return;
      ask.classList.add('in'); await nap(800);
      if (!current()) return;
      said.textContent = ''; turn.classList.add('in'); await nap(350);
      if (!current()) return;
      said.textContent = text; await stream(said, { each: 45, live: current }); await nap(300);
      if (!current()) return;
      at.classList.add('open');
      await crew(at, team, current, null, inside);
    }
  }
  document.addEventListener('visibilitychange', play);
  calm.addEventListener('change', play);
  return { seen: play };
}
