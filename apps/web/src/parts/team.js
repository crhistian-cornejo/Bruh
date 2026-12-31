// The orchestration: the same card of the app, and under it the conversations of its subagents, going on at the same time.
import { crew, play, fold, summary } from '../app/turn.js';
import { TURN, TEST } from '../app/data.js';
import { face, brand, enliven, words } from '../app/parts.js';
import { calm } from '../app/motion.js';
const chart = TURN.find((t) => t.fresh).lines;
const shot = (line, name, out) => ({ do: 'look', line, out, pic: `/assets/steps/${name}.webp`, ms: 2300 });
const THREADS = [
  { name: 'Designer', tone: 1, model: 'Sonnet 5.6', job: 'Draw the chart', script: [
    { do: 'read', file: 'app/theme.css', text: ':root {\n  --chart: #2f5bea;\n  --radius: 8px;\n}' }, { do: 'edit', file: 'app/Chart.tsx', lines: chart },
    shot('Chart, up close', 'chart', 'even'), shot('Page in dark', 'dash-dark', 'readable'), { do: 'answer', text: 'The chart follows the theme, in light and in dark.' }] },
  { name: 'Tester', tone: 4, model: 'GPT-6.3 Astra', effort: 'Medium', job: 'Cover the totals', script: [
    { do: 'edit', file: 'tests/totals.test.ts', lines: TEST }, { do: 'run', line: 'npm test', out: '14 passed', ms: 1900 },
    shot('Page in light', 'dash-light', 'adds up'), shot('Page on a phone', 'dash-phone', 'fits'), { do: 'answer', text: 'All **14 tests** pass, and the page shows the same total.' }] },
  { name: 'Scout', tone: 3, model: 'Gemini 4 Pro', job: 'Find other uses', script: [
    { do: 'read', file: 'data/orders.ts', text: 'export type Order = {\n  id: string\n  total: number\n  paid: Date\n}' }, { do: 'search', line: 'useRevenue', out: '2 files', ms: 1500 },
    { do: 'read', file: 'app/Report.tsx', text: 'const week = useRevenue("week")\n\nreturn <Total value={week.total} />' }, shot('Report page', 'report', 'works'), { do: 'answer', text: 'Only `Report.tsx` reads the same totals. It keeps working.' }] },
];
// Slower than the demo: here each step is there to be seen
const PACE = .72;
// The colour each one has in its face goes along its line
const INK = { 1: '#f2773a', 3: '#ec4a96', 4: '#8459f0' };
const DOES = { read: 'Reading', edit: 'Editing', run: 'Running', look: 'Looking at', search: 'Searching' };
export default function (el, seen) {
  const lead = el.querySelector('.lead'), panes = [...el.querySelectorAll('.thread')], svg = el.querySelector('svg');
  panes.forEach((p, i) => { const t = THREADS[i]; p.insertAdjacentHTML('beforeend', `<header>${face(t.tone, 24, { state: 'work' })}<strong>${t.name}</strong><small>${t.job}</small>${brand(t.model, 14)}</header><div class="flows"></div>`); });
  enliven(el);
  /** The lines go from the card to each conversation, wherever the page put them. */
  let selected = 0, version = 0, timer, runs = [];
  function wires() {
    const o = el.getBoundingClientRect(), a = lead.getBoundingClientRect(), x = a.left + a.width / 2 - o.left, y = a.bottom - o.top;
    svg.innerHTML = panes.filter((p) => p.offsetParent).map((p) => { const b = p.getBoundingClientRect(), u = b.left + b.width / 2 - o.left, v = b.top - o.top, m = (y + v) / 2; const way = `M${x} ${y}C${x} ${m + 8} ${u} ${m - 8} ${u} ${v}`; return `<g style="--ink:${INK[THREADS[panes.indexOf(p)].tone]}"><path class="bed" d="${way}"/><path d="${way}"/><circle cx="${u}" cy="${v}" r="4.5"/>${calm.matches || !seen() || svg.classList.contains('over') ? '' : `<circle class="runs" opacity="0" r="6"><set attributeName="opacity" to="1" begin="${(u % 7) / 7}s"/><animateMotion dur="1.9s" repeatCount="indefinite" begin="${(u % 7) / 7}s" path="${way}"/></circle>`}</g>`; }).join('');
  }
  function select(index) {
    selected = index;
    panes.forEach((pane, i) => {
      pane.classList.toggle('selected', i === index);
      lead.querySelectorAll('.mate')[i]?.setAttribute('aria-pressed', i === index);
    });
    wires();
  }
  const all = THREADS.map((t) => ({
    name: t.name, tone: t.tone, model: t.model, effort: t.effort,
    work: t.script.filter((s) => DOES[s.do]).map((s) => [
      `${DOES[s.do]} ${s.pic ? 'the page' : (s.file ?? s.line).split('/').pop()}`, s.pic ? 'search' : s.do, { read: 1.7, edit: 3.6, run: 3.2, search: 2.5, look: 4.1 }[s.do],
    ]),
  }));
  function open(a) {
    const i = all.indexOf(a);
    select(i);
    if (!calm.matches) panes[i].animate([{ transform: 'translateY(6px)' }, { transform: 'none' }], { duration: 360, easing: 'cubic-bezier(.22,1,.36,1)' });
  }
  function view() {
    clearTimeout(timer);
    const id = ++version, current = () => id === version;
    runs.forEach((run) => run.stop(true)); runs = [];
    if (!el.seen) { svg.replaceChildren(); return; }
    const still = !seen() || calm.matches;
    svg.classList.toggle('over', still);
    panes.forEach((pane, i) => {
      const box = pane.querySelector('.flows'), { script, model } = THREADS[i];
      box.replaceChildren();
      if (still) {
        const steps = script.slice(0, -1).map((s) => [s.do, s.file ?? s.line, s.pic]);
        box.innerHTML = `${fold({ did: summary(steps), steps })}<div class="said">${words(script.at(-1).text)}</div>`;
      } else {
        runs.push(play(box, script, { model, pace: PACE }));
      }
    });
    const team = crew(lead, all, current, null, open, still);
    select(selected);
    if (still) return;
    Promise.all([team, ...runs.map((r) => r.ended)]).then(() => {
      if (!current()) return;
      svg.classList.add('over');
      if (!lead.contains(document.activeElement)) timer = setTimeout(view, 5200);
    });
  }
  new ResizeObserver(wires).observe(el);
  document.addEventListener('visibilitychange', view);
  calm.addEventListener('change', view);
  return { seen: view };
}
