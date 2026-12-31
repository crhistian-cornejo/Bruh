// The made up world of the demo: the same one the pictures of the app were taken with. Nothing here is of anyone.
import { THREADS } from './talks.js';
import { OPENING } from './opening.js';
export const FILES = {
  tsx: 'react', jsx: 'react', ts: 'typescript', css: 'css', json: 'json', md: 'markdown',
};

export const CLIENTS = [
  { id: 'claude', name: 'Claude', icon: 'claude.svg', models: [
    ['Fable 5.2', 'The hardest problems'], ['Opus 5.6', 'Complex work'], ['Sonnet 5.6', 'Everyday work'], ['Haiku 5.5', 'The fastest']] },
  { id: 'codex', name: 'ChatGPT', icon: 'codex.svg', models: [
    ['GPT-6.3 Astra', 'The hardest problems'], ['GPT-6.2 Sol', 'Complex work']] },
  { id: 'gemini', name: 'Gemini', icon: 'app/antigravity.svg', models: [['Gemini 4 Pro', 'Complex work'], ['Gemini 4 Neon', 'The fastest']] },
  { id: 'grok', name: 'Grok', icon: 'app/grok.svg', mono: true, models: [['Grok 4.7', 'Complex work'], ['Grok 4.7 Build Fast', 'The fastest']] },
  { id: 'opencode', name: 'OpenCode', icon: 'app/opencode.svg', mono: true, models: [['GLM 5.3', 'Everyday work']] },
];
export const clientOf = (model) => CLIENTS.find((c) => c.models.some((m) => m[0] === model)) ?? CLIENTS[0];
export const EFFORTS = ['Low', 'Medium', 'High', 'Max', 'Ultra'];
export const ACCESS = [
  ['Read only', 'eye', 'Reads and answers, changing nothing'],
  ['Ask', 'hand-palm', 'Asks before every app, change, and command'],
  ['Automatic', 'check-circle', 'Asks before deleting, sending, paying, pushing code, or leaving the sandbox'],
  ['Full access', 'lightning', 'Never asks, except before paying. No sandbox'],
];

/** The colour behind each face, by its tone. */
export const TONES = ['#3b8cff', '#ff8a3c', '#33e07a', '#ff4d9d', '#8b4dff', '#16c3b5', '#f4b72f', '#ff5a5f', '#5a6bff', '#b04dff'];

export const agents = [
  { id: 'coder', name: 'Coder', tone: 0, model: 'Opus 5.6', effort: 'High', role: 'Builds features and fixes bugs.', last: 'The change is on the branch audio-ramp' },
  { id: 'designer', name: 'Designer', tone: 1, model: 'Sonnet 5.6', role: 'Shapes screens and keeps them consistent.', last: 'I have the three drawn in the canvas' },
  { id: 'reviewer', name: 'Reviewer', tone: 2, model: 'GPT-6.3 Astra', effort: 'Medium', role: 'Reads every change before it is merged.', news: 1, last: 'One fix, then I would merge it' },
  { id: 'scout', name: 'Scout', tone: 3, model: 'Gemini 4 Pro', role: 'Looks things up in the code and the web.', last: 'Three places use the old endpoint' },
  { id: 'tester', name: 'Tester', tone: 4, model: 'Haiku 5.5', role: 'Runs the tests and says what fails.', last: '214 tests pass, in 48 seconds' },
];

export const templates = [
  ['Code reviewer', 'Code', 8, 'Fixes the findings on a branch, runs the tests and pushes the change.'],
  ['Meeting assistant', 'Team', 3, 'Turn notes into decisions, owners and deadlines.'],
  ['Copy editor', 'Content', 5, 'Improve clarity and flow while preserving my voice.'],
  ['Test designer', 'Code', 4, 'Cover edge cases with tests that reproduce the bug.'],
  ['Data analyst', 'Team', 5, 'Compare metrics and explain changes with a table or chart.'],
  ['Scriptwriter', 'Content', 1, 'Turn an idea into scenes with dialogue and timing.'],
  ['Performance', 'Code', 7, 'Measure where time is lost and check whether the fix works.'],
  ['Email assistant', 'Team', 6, 'Sort messages by urgency and draft short replies.'],
  ['Technical writer', 'Content', 9, 'Turn a process into a guide with verifiable examples.'],
];

export const groups = [
  { id: 'launch', name: 'Launch team', who: ['coder', 'designer', 'tester'], ago: '14 min', last: 'Designer: Checkout is ready. I am finishing the empty states.' },
  { id: 'night', name: 'Night shift', who: ['scout', 'reviewer', 'coder'], ago: '8 h', last: 'Reviewer: Merged. The three issues are closed.' },
];

export const DASH = [['app/Dashboard.tsx', 7, 2], ['app/Chart.tsx', 13, 0], ['tests/totals.test.ts', 7, 0]];
export const projects = [
  { id: 'orbit', name: 'Orbit', icon: 'app/orbit.svg' },
  { id: 'lumen', name: 'Lumen', icon: 'app/lumen.svg' },
  { id: 'harbor', name: 'Harbor', tint: ['#e2588f', '#a92f5f'] },
];
const thread = (id, title, project, more = {}) => ({ id, title, project, items: [], ...THREADS[id], ...more });
export const chats = [
  thread('friday', 'Friday’s launch', 'orbit', OPENING), thread('checkout', 'Fix slow checkout', 'orbit'), thread('report', 'Weekly revenue report', 'orbit'),
  thread('onboarding', 'Onboarding copy', 'lumen', { news: true }), thread('dark', 'Dark mode pass', 'lumen'),
  thread('flaky', 'Flaky login test', 'harbor'),
  thread('launch-week', 'Plan the launch week', null), thread('names', 'Names for the beta', null),
];
export const archived = [['Rename the database tables', 'orbit', 'Dec 12'], ['Icon for the settings page', 'lumen', 'Dec 9'], ['Move the images to webp', 'harbor', 'Nov 30']];

// MARK: Pull requests
const pr = (repo, n, who, title, add, del, ago, group, more = {}) => ({ id: `${repo}#${n}`, repo, n, who, title, add, del, ago, group, state: 'open', ...more });
export const PR_GROUPS = ['Your review requested', 'Ready to merge', 'Needs fixes', 'Waiting on checks', 'Waiting on review', 'Drafts', 'Merged'];
export const pulls = [
  pr('web', 128, 'mira', 'Charge cards in two steps', 214, 38, '2 h', 0, { why: 'Failing', bad: true, branch: 'two-step-charge', labels: [['payments', '#1d76db'], ['urgent', '#d93f0b']], checks: [['tests', 'bad'], ['preview', 'wait'], ['build', 'ok']],
    body: 'Cards are now charged in **two steps**: the amount is held first and taken when the order is confirmed.\n\n- A hold expires after 15 minutes\n- If the bank does not answer, we say so and never charge twice' }),
  pr('api', 4149, 'theo', 'Export the catalog in batches of 500', 78, 31, '9 min', 1, { branch: 'export-batches', labels: [['performance', '#2da44e']] }),
  pr('mobile', 2094, 'alex', 'Leave service accounts out of the daily report', 26, 5, '11 min', 1, { branch: 'daily-report', labels: [['reports', '#1d76db']] }),
  pr('api', 4131, 'mira', 'Measure the queue per store', 53, 4, '14 min', 1, { branch: 'queue-metrics' }),
  pr('api', 4144, 'jonas', 'Rotate signing keys without downtime', 62, 18, '1 h', 1, { branch: 'rotate-keys', labels: [['security', '#bf8700']] }),
  pr('web', 127, 'alex', 'Lighter home page on phones', 56, 91, '20 h', 1, { branch: 'lighter-home' }),
  pr('web', 131, 'theo', 'Remember the cart between visits', 1204, 310, '5 h', 2, { why: 'Conflicts', branch: 'cart/remember', labels: [['cart', '#1d76db']] }),
  pr('web', 119, 'jonas', 'Update the web dependencies', 12, 12, 'Dec 23', 2, { why: 'Changes requested', branch: 'deps', labels: [['chore', '#1d76db']] }),
  pr('mobile', 2091, 'mira', 'Use the final price in the weekly offer', 58, 14, '4 min', 3, { branch: 'final-price', checks: [['tests', 'wait'], ['build', 'ok']] }),
  pr('api', 4128, 'theo', 'Retry shipping emails once', 22, 14, '5 min', 3, { branch: 'retry-emails', checks: [['tests', 'wait'], ['build', 'ok']] }),
  pr('api', 4120, 'jonas', 'Rate limit per customer', 141, 12, '5 h', 4, { branch: 'rate-limit' }),
  pr('web', 125, 'alex', 'Weekly revenue report', 402, 0, 'Dec 28', 5, { draft: true, branch: 'weekly-report' }),
  pr('api', 4080, 'theo', 'Keep the cart when the tab closes', 31, 9, 'Dec 28', 6, { state: 'merged', branch: 'keep-cart' }),
  pr('mobile', 2080, 'mira', 'Smaller images in the feed', 44, 60, 'Dec 27', 6, { state: 'merged', branch: 'small-images' }),
];
export const people = { mira: '#c9a8f5', theo: '#a9ecc4', alex: '#b9b5fb', jonas: '#a7e8dc' };

/** Two sides of a file: number and text of each, and what happens there: ' ' the same, '~' changed, '-' only gone, '+' only new. */
export const DIFFS = {
  charge: { path: 'payments/charge.ts', add: 6, del: 2, head: '9 unchanged lines  ·  export async function charge(order: Order) {', rows: [
    [' ', 10, '  const total = sum(order.lines)', 10], [' ', 11, '  if (total <= 0) return', 11], [' ', 12, '', 12],
    ['~', 13, '  const payment = await bank.charge(order.card, total)', 13, '  const held = await hold(order.card, total)'],
    ['~', 14, '  await save(order, payment)', 14, '  if (!held.ok) throw new Error("The bank did not answer")'],
    ['!', 'jonas', '3 h', 'If this retries, could it charge twice?'],
    ['+', null, null, 15, ''], ['+', null, null, 16, '  const payment = await bank.confirm(held.id, { retries: 3 })'], ['+', null, null, 17, '  await save(order, payment)'], ['+', null, null, 18, '  await notify(order.customer, payment)'],
    [' ', 15, '}', 19], [' ', 16, '', 20], [' ', 17, 'export function sum(lines: Line[]) {', 21]] },
  hold: { path: 'payments/hold.ts', add: 5, del: 0, rows: [
    ['+', null, null, 1, 'const EXPIRES = 15 * 60 * 1000'], ['+', null, null, 2, ''], ['+', null, null, 3, 'export async function hold(card: string, total: number) {'], ['+', null, null, 4, '  return bank.hold(card, total, { expires: EXPIRES })'], ['+', null, null, 5, '}']] },
};

// MARK: The rest of the pages
export const routines = [
  { name: 'Morning brief', when: 'Monday to Friday at 9:00', next: 'In 10 h', on: true },
  { name: 'Triage new issues', when: 'When an issue arrives', agent: 'coder', on: true },
  { name: 'Fix failing checks', when: 'When a check fails', agent: 'tester', on: true },
  { name: 'Review pull requests', when: 'When a pull request arrives', agent: 'reviewer', on: true },
];
export const moreRoutines = [['Update dependencies', 'Monday at 8:00'], ['Changelog of the week', 'Friday at 17:00'], ['Watch the error rate', 'Every 30 minutes']];
export const inbox = [
  { from: 'Trails', app: 'agent', ago: '1 min', subject: 'Which color for the cover?', text: 'I left two options in the folder', hot: true },
  { from: 'Riverside Bank', app: 'gmail', ago: '3 min', subject: 'Your verification code', text: 'Your verification code is 482910. It expires in 10 minutes.', tint: 1 },
  { from: 'Toby Vance', app: 'slack', where: '#beta', ago: '3 min', subject: 'my run is gone after the update', text: 'I ran for 40 minutes and it is not in the list. Can I get it back?', tint: 3 },
  { from: 'Lucy Ferris', app: 'gmail', ago: '11 min', subject: 'Where did my first 5K go?', text: 'I finished my first 5K yesterday and today it is not in my history. I would love to keep it.', tint: 4 },
  { from: 'Rosa Arden', app: 'slack', where: '#team', ago: '34 min', subject: 'Store screenshots are up', text: 'Have a look and tell me if we change the order.', tint: 6 },
  { from: 'GitHub', app: 'gmail', ago: '18 min', subject: 'A check failed on trails/main', text: 'build-ios: 1 error', tint: 8 },
  { from: 'Alpine Post', app: 'gmail', ago: '22 min', subject: 'Your package is out for delivery today', text: 'Arriving between 2 and 6 pm.', tint: 5 },
];

// MARK: The turn that is played
export const OLD = `import { Empty } from "./Empty"
import { Page } from "./Page"

export function Dashboard() {
  return (
    <Page title="Revenue">
      <Empty />
    </Page>
  )
}`;
export const REVENUE = `type Day = { date: string; total: number }

const days: Day[] = load("revenue.json")

export function useRevenue(range: "week" | "month") {
  const size = range === "week" ? 7 : 30
  const now = days.slice(-size)
  const before = days.slice(-size * 2, -size)

  return {
    days: now,
    total: sum(now),
    before: sum(before),
  }
}`;
/** What the edit does to the file, line by line: '-' goes, '+' is written, and the rest stays. */
export const EDIT = [
  ['-', 'import { Empty } from "./Empty"'], [' ', 'import { Page } from "./Page"'], ['+', 'import { Chart } from "./Chart"'], ['+', 'import { useRevenue } from "../data/revenue"'], [' ', ''],
  [' ', 'export function Dashboard() {'], ['+', '  const week = useRevenue("week")'], ['+', '  const change = week.total / week.before - 1'], ['+', ''], [' ', '  return ('], [' ', '    <Page title="Revenue">'],
  ['-', '      <Empty />'], ['+', '      <Total value={week.total} change={change} />'], ['+', '      <Chart data={week.days} />'], [' ', '    </Page>'], [' ', '  )'], [' ', '}'],
];
const CHART = ['type Props = { data: Day[] }', '', 'export function Chart({ data }: Props) {', '  const top = Math.max(...data.map((d) => d.total))', '', '  return (', '    <figure className="chart">', '      {data.map((d) => (', '        <Bar key={d.date} tall={d.total / top} />', '      ))}', '    </figure>', '  )', '}'].map((l) => ['+', l]);
export const TEST = ['import { useRevenue } from "../data/revenue"', '', 'test("the week adds up", () => {', '  const week = useRevenue("week")', '  expect(week.days).toHaveLength(7)', '  expect(week.total).toBe(48290)', '})'].map((l) => ['+', l]);
/** The two sides of a file, out of the same lines the turn wrote. */
export const sides = (path, lines) => { let old = 0, now = 0; return { path, add: lines.filter((l) => l[0] === '+').length, del: lines.filter((l) => l[0] === '-').length, rows: lines.map(([k, t]) => (k === '-' ? ['~', ++old, t, null, null] : k === '+' ? ['+', null, null, ++now, t] : [' ', ++old, t, ++now])) }; };
Object.assign(DIFFS, { dash: sides('app/Dashboard.tsx', EDIT), chart: sides('app/Chart.tsx', CHART), test: sides('tests/totals.test.ts', TEST) });
export const PROMPT = 'Build a revenue dashboard with this week’s totals and a chart';
export const TURN = [
  { do: 'say', text: 'I’ll look at how revenue is stored, then build the page.' },
  { do: 'read', file: 'data/revenue.ts', text: REVENUE },
  { do: 'read', file: 'app/Dashboard.tsx', text: OLD },
  { do: 'edit', file: 'app/Dashboard.tsx', lines: EDIT },
  { do: 'say', text: 'The page is in place. I’ll split the rest between three subagents.' },
  { do: 'team', all: [
    { name: 'Designer', tone: 1, model: 'Sonnet 5.6', work: [['Reading theme.css', 'read', 1.6], ['Editing Chart.tsx', 'edit', 4.2]] },
    { name: 'Tester', tone: 4, model: 'GPT-6.3 Astra', effort: 'Medium', work: [['Reading totals.test.ts', 'read', 2.2], ['Running npm test', 'run', 5.4]] },
    { name: 'Scout', tone: 3, model: 'Gemini 4 Pro', work: [['Searching the project', 'search', 3.1]] }] },
  { do: 'edit', file: 'app/Chart.tsx', lines: CHART, fresh: true },
  { do: 'run', line: 'npm test', out: 'Tests  14 passed (14)' },
  { do: 'answer', text: 'Done. The dashboard shows **this week’s revenue** with a chart per day and the change against last week.\n\n- Totals come from `data/revenue.ts`\n- The chart follows the theme, in light and dark\n- 14 tests pass', files: DASH, opens: 'browser' },
];
/** A shorter one for what the visitor asks. It says what it is: nothing runs here. */
export function reply(ask) {
  const low = ask.toLowerCase();
  const about = low.match(/test|fail|bug|fix|error/) ? ['tests/checkout.test.ts', 'I’ll reproduce it first, then fix the cause.', 'run'] : low.match(/design|color|page|screen|button|dark/) ? ['app/theme.css', 'I’ll look at the theme before changing the screen.', 'edit'] : ['app/Dashboard.tsx', 'I’ll read what is there and see where this fits.', 'read'];
  const lines = about[0].endsWith('css') ? [[' ', '.card {'], ['-', '  padding: 24px;'], ['+', '  padding: 18px 20px;'], ['+', '  border-radius: 16px;'], [' ', '}']] : [[' ', 'export function total(days: Day[]) {'], ['-', '  return days.reduce((a, d) => a + d.total)'], ['+', '  if (days.length === 0) return 0'], ['+', '  return days.reduce((a, d) => a + d.total, 0)'], [' ', '}']];
  const file = about[0].endsWith('css') ? about[0] : 'data/totals.ts';
  return [
    { do: 'say', text: about[1] },
    { do: 'read', file, text: lines.filter((l) => l[0] !== '+').map((l) => l[1]).join('\n') },
    { do: 'edit', file, lines },
    { do: 'run', line: 'npm test', out: 'Tests  14 passed (14)' },
    { do: 'answer', text: `This is how Bruh would work on **“${ask.length > 70 ? ask.slice(0, 70) + '…' : ask}”**. Here everything is a sample: nothing ran and no file was changed.\n\nIn the app the same steps happen in your own folder, with the model you picked.`, files: [[file, lines.filter((l) => l[0] === '+').length, lines.filter((l) => l[0] === '-').length]] },
  ];
}