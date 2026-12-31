// What is said in the demo: each thread and each agent is a list of moments that turn.js plays. In the conversations of the agents
// there are steps and words, never code: whoever wants the change opens it in its own thread, as in the app.
const lines = (text) => text.split('\n').map((l) => (/^[-+] ?/.test(l) ? [l[0], l.slice(2)] : [' ', l.slice(2)]));

// MARK: Threads
const CHECKOUT = `  export function Checkout({ cart }: Props) {
-   const rates = await loadRates(cart.address)
+   const rates = useRates(cart.address)
    const total = sum(cart.lines)
  
    return (
      <Page title="Checkout">
        <Summary cart={cart} total={total} />
-       <Shipping rates={rates} />
+       <Suspense fallback={<ShippingLines count={3} />}>
+         <Shipping rates={rates} />
+       </Suspense>
        <Pay total={total} />
      </Page>
    )
  }`;
const RATES = `+ const KEPT = 10 * 60 * 1000
+ 
+ export function useRates(address: Address) {
+   return useQuery(["rates", address.zip], () => loadRates(address), {
+     staleTime: KEPT,
+   })
+ }`;
const THEME = `  :root[data-theme="dark"] {
    --paper: #161617;
-   --hint: #6b6b70;
-   --small: #707076;
+   --hint: #a2a2a8;
+   --small: #b4b4ba;
    --line: #2c2c2f;
  }`;
const LOGIN = `  test("the session ends after an hour", async () => {
-   const session = await login("mira")
-   await wait(1000)
-   expect(session.expires).toBe(Date.now() + HOUR)
+   const clock = fakeClock("2026-01-05T09:00:00Z")
+   const session = await login("mira", { clock })
+   clock.forward(HOUR - 1)
+   expect(session.live).toBe(true)
+   clock.forward(1)
+   expect(session.live).toBe(false)
  })`;
const WELCOME = `  export const steps = [
-   { id: "welcome", asks: null },
-   { id: "features", asks: null },
-   { id: "account", asks: "email" },
-   { id: "permissions", asks: "notifications" },
-   { id: "ready", asks: null },
+   { id: "welcome", asks: null },
+   { id: "permissions", asks: "notifications" },
+   { id: "start", asks: "goal" },
  ]`;
const old = (text) => lines(text).filter((l) => l[0] !== '+').map((l) => l[1]).join('\n');

export const THREADS = {
  checkout: { ask: 'Checkout takes 4 seconds on mobile. Find out why', script: [
    { do: 'say', text: 'I will measure it first, then follow what blocks the page.' },
    { do: 'run', line: 'npm run trace -- checkout', out: '4.1 s, 3.4 s of them in rates', ms: 1500 },
    { do: 'read', file: 'app/Checkout.tsx', text: old(CHECKOUT) },
    { do: 'edit', file: 'app/Checkout.tsx', lines: lines(CHECKOUT) },
    { do: 'edit', file: 'data/rates.ts', lines: lines(RATES) },
    { do: 'run', line: 'npm run trace -- checkout', out: '0.9 s' },
    { do: 'answer', text: 'It waited for the shipping rates before drawing anything. Now the page draws first and the rates arrive later: **4.1 s down to 0.9 s** on a mid-range phone.\n\n[[speed]]\n\n- `app/Checkout.tsx` no longer blocks on the network\n- `data/rates.ts` keeps each rate for 10 minutes, by zip code\n- If the rates fail, the buyer still sees the total and can try again\n\nOne thing to decide: the rates of Alaska are the slowest. Do you want me to load them ahead for returning customers?' }] },
  report: { ask: 'Prepare the weekly report', script: [
    { do: 'say', text: 'I’ll add up the orders of the week and compare them with the last one.' },
    { do: 'read', file: 'data/orders.json', out: '1,204 orders', ms: 900 }, { do: 'read', file: 'data/refunds.json', out: '19 refunds', ms: 700 },
    { do: 'run', line: 'node scripts/week.js 52', out: 'Totals match the ledger', ms: 1200 },
    { do: 'answer', text: 'Revenue grew **12.4%** against last week, and most of it came from customers who had already bought.\n\n[[week]]\n\n[[week-days]]\n\nThursday was the best day of the month: the newsletter went out at 9:00 and 41% of the orders came before noon.\n\n- Average order: **$40.11**, three dollars more\n- Refunds went down for the third week\n- Sunday is still the weakest day. A reminder on Saturday evening is worth a try\n\nThe full report is in `reports/week-52.md`, ready to send.' }] },
  onboarding: { ask: 'Make the onboarding shorter', script: [
    { do: 'say', text: 'Let me see what each screen asks for before cutting anything.' },
    { do: 'look', line: '5 screens', out: 'two of them ask for nothing' },
    { do: 'edit', file: 'app/steps.ts', lines: lines(WELCOME) },
    { do: 'answer', text: 'Three screens instead of five. Each one asks for a single thing, and the last one opens the app with the first goal already set.\n\n[[screens]]\n\n- The tour of features is gone: people skipped it in under a second\n- The account can wait until there is something to save\n- Permissions say what they are for: “We only write when your run is ready”' }] },
  dark: { ask: 'Check every screen in dark mode', script: [
    { do: 'look', line: '14 screens in dark mode', out: '2 with low contrast', ms: 1700 },
    { do: 'edit', file: 'app/theme.css', lines: lines(THEME) },
    { do: 'look', line: 'Settings and Paywall again', out: 'both pass', ms: 1100 },
    { do: 'answer', text: 'I looked at 14 screens. Two had text that was hard to read and both are fixed from the theme, so nothing else had to change.\n\n[[contrast]]\n\nThe rest was already above 4.5. I left the empty states alone: they are being redrawn in another thread.' }] },
  flaky: { ask: 'The login test fails one time in ten', script: [
    { do: 'run', line: 'npm test -- login --repeat 50', out: '46 passed, 4 failed', ms: 1500 },
    { do: 'edit', file: 'tests/login.test.ts', lines: lines(LOGIN) },
    { do: 'run', line: 'npm test -- login --repeat 200', out: '200 passed', ms: 1600 },
    { do: 'answer', text: 'It raced the clock. The test compared two calls to `Date.now()`, and one time in ten a millisecond went by between them.\n\nNow it brings its own clock and moves it by hand, so it also checks the exact moment the session ends. It passed **200 times in a row** and takes 40 ms instead of a second.\n\nTwo other tests wait on the real clock: `refresh.test.ts` and `logout.test.ts`. They have not failed yet. Shall I change them too?' }] },
  'launch-week': { ask: 'Plan the launch week with me', script: [
    { do: 'read', file: 'notes/launch.md', out: '23 open points' }, { do: 'search', line: 'issues labeled “launch”', out: '6 left' },
    { do: 'answer', text: 'Six issues are left and two of them can wait. This is a week that ends on time:\n\n1. **Monday**: freeze the code. Only fixes from here on\n2. **Tuesday**: test on real devices, old phones first\n3. **Wednesday**: write the notes and record the short video\n4. **Thursday**: open it to 50 people and read everything they say\n5. **Friday**: publish at 10:00, with somebody watching until 18:00\n\n### What could go wrong\n\n- The store review takes up to two days: send it on **Tuesday night**\n- Nobody is on call on Friday evening. It should be you or Mira\n\nShall I put these days in your calendar?' }] },
  names: { ask: 'Ten names for the beta', script: [
    { do: 'answer', text: 'My favorite first: **Tide**. It is short, easy to say in any language, and it goes with an app that comes back every day.\n\n1. Tide\n2. Lantern\n3. Harbor Two\n4. Fieldnote\n5. Early Bird\n6. Dawn\n7. Paper Boat\n8. North\n9. Sprout\n10. Little Storm\n\nLantern and Fieldnote are taken in the App Store, so I would only use them for the beta. Do you want me to check the domains of the first three?' }] },
};
/** What a script changed, file by file, for the panel of changes. */
export const edits = (script) => script.filter((s) => s.do === 'edit').map((s) => [s.file, s.lines]);
for (const t of Object.values(THREADS)) { const all = edits(t.script); if (all.length) t.script.at(-1).files = all.map(([f, l]) => [f, l.filter((x) => x[0] === '+').length, l.filter((x) => x[0] === '-').length]); }

// MARK: Agents
const talk = (ask, keys, script) => ({ ask, keys, script });
export const TALKS = {
  coder: [
    talk('Why does audio click when it pauses?', /audio|sound|click|pause|music/i, [{ do: 'search', line: 'where playback stops', out: '3 places' }, { do: 'read', file: 'audio/player.ts', out: '212 lines' }, { do: 'edit', file: 'audio/player.ts' }, { do: 'run', line: 'npm test -- audio', out: '31 passed' }, { do: 'answer', text: 'The signal was cut in the middle of a wave, and that jump is the click you hear.\n\nI added a ramp of **8 ms** when it pauses and another when it comes back. It is too short to notice as a fade and long enough for the speaker.\n\n- It also covers skipping and closing the lid\n- With Bluetooth the ramp is 20 ms, since those buffers are longer\n- I listened to 40 pauses in a row and measured no jump above −60 dB\n\nThe change is on the branch `audio-ramp`.' }]),
    talk('Can search work without connection?', /search|offline|connection|find/i, [{ do: 'read', file: 'data/index.ts', out: '148 lines' }, { do: 'run', line: 'npm run bench -- search', out: '11 ms with 40,000 notes' }, { do: 'answer', text: 'Yes, and it is a small change. The notes are already on the device: only the index is built on the server.\n\n1. Build the index when a note is saved, in the background\n2. Search on the device first, and add what the server finds later\n3. Keep the last 40,000 notes, about **6 MB**\n\nSearching took **11 ms** in a test. The risk is the first run: old phones need 4 seconds to index everything, so I would do it while the phone charges.\n\nShall I start with the first step?' }]),
    talk('Start with the first step, on a branch', /start|branch|step|build|do it|make|add/i, [{ do: 'edit', file: 'data/index.ts' }, { do: 'edit', file: 'data/save.ts' }, { do: 'run', line: 'npm test -- index', out: '18 passed' }, { do: 'answer', text: 'It is on `offline-search`, in two small commits so that Reviewer can read them one at a time.\n\nSaving a note takes **0.4 ms** more than before. If the app closes halfway, the index picks up where it left off the next time it opens. I tested that by closing it 25 times.\n\nI asked Tester to run it on the oldest phone we support.' }])],
  designer: [
    talk('The empty states feel cold. Any ideas?', /empty|cold|idea|copy|state/i, [{ do: 'look', line: '6 empty states', out: 'all of them say “No items”' }, { do: 'read', file: 'app/theme.css', out: '86 lines' }, { do: 'answer', text: 'They all say what is missing and none says what to do. I would change the words first and the drawing later:\n\n- **Orders**: “Your first order will show up here” with a button to share the store\n- **Search**: repeat what they typed and offer the closest match\n- **Inbox**: “You’re all caught up”, with nothing to press\n\nFor the drawing, one line in the color of the section, no taller than 120 points. Bigger ones push the button off the screen on small phones.\n\nI have the three drawn in the canvas, in light and in dark.' }]),
    talk('Is the new checkout consistent with the rest?', /consisten|checkout|button|screen|page|look/i, [{ do: 'look', line: 'Checkout beside Cart and Orders', out: '4 differences' }, { do: 'edit', file: 'app/Checkout.tsx' }, { do: 'look', line: 'Checkout, light and dark', out: 'matches' }, { do: 'answer', text: 'Almost. Four things were its own and now they are the ones of the theme:\n\n1. The corners were 10 and everything else uses **14**\n2. “Pay now” was bold, and no other button is\n3. The total jumped when the shipping arrived. It keeps its place now\n4. In dark mode the card was lighter than the page behind it\n\nI did not touch the order of the fields: it was tested with people last month and it works.' }]),
    talk('Try a warmer dark mode', /dark|color|warm|theme|light/i, [{ do: 'look', line: 'the 14 screens in dark mode', out: 'neutral gray, no tint' }, { do: 'edit', file: 'app/theme.css' }, { do: 'answer', text: 'I moved the grays three degrees towards red and left the text alone. It is subtle: side by side you see it, on its own it simply feels softer at night.\n\n- Page: `#161617` to `#181615`\n- Cards: `#262627` to `#2a2624`\n- Text stays at 15.8 of contrast\n\nThe photos look better on it, and the green of “Paid” needed no change. It is one line in the theme, so going back is just as easy.' }])],
  reviewer: [
    talk('Review the checkout branch', /review|checkout|branch|pull|merge/i, [{ do: 'read', file: 'payments/charge.ts', out: '64 lines' }, { do: 'read', file: 'payments/hold.ts', out: '22 lines' }, { do: 'run', line: 'npm test -- payments', out: '38 passed' }, { do: 'answer', text: 'It does what it says and it is easy to follow. I would merge it after **one fix** and one test.\n\n### Has to change\n\n- In `payments/charge.ts` the retry has no id. If the bank answers late, the card is charged twice. Send the id of the order with each try\n\n### Would be good\n\n- There is no test for a hold that expires while the buyer is typing\n- `EXPIRES` is written in two files. One is enough\n\nThe rest is fine: errors reach the buyer in plain words, and nothing private goes to the logs.' }]),
    talk('What worries you most before Friday?', /worr|risk|friday|before|launch/i, [{ do: 'search', line: 'pull requests open this week', out: '11' }, { do: 'read', file: 'web#131', out: '1,204 lines added' }, { do: 'answer', text: '**web#131**, the one that remembers the cart. It touches 40 files, has conflicts, and nobody has read it whole.\n\nI would split it in three:\n\n1. Move the cart to its own file, with no change in how it works\n2. Save it on the device\n3. Mix it with the one in the account\n\nThe first two are safe for Friday. The third decides what happens when both carts are different, and that deserves a day of its own.\n\nEverything else in the queue is small and has tests.' }]),
    talk('Did anyone answer your notes?', /note|answer|anyone|comment|reply/i, [{ do: 'read', file: 'web#128', out: '3 comments' }, { do: 'answer', text: 'Mira fixed the retry an hour ago, with the id of the order as I asked, and added a test where the bank takes 30 seconds.\n\nThe note about `EXPIRES` is still open. It is not a reason to wait: I marked it as optional.\n\nI approved the change. It can be merged as soon as the preview finishes.' }])],
  scout: [
    talk('Who still uses the old orders endpoint?', /endpoint|orders|uses|where|old|find|search/i, [{ do: 'search', line: '“/v1/orders” in every project', out: '3 places' }, { do: 'read', file: 'mobile/api/client.ts', out: 'line 88' }, { do: 'read', file: 'web/admin/Export.tsx', out: 'line 31' }, { do: 'answer', text: 'Three places, and only one of them matters:\n\n- `mobile/api/client.ts`, line 88: the list of orders. **Used every day** by versions older than 3.2\n- `web/admin/Export.tsx`, line 31: a button nobody has pressed since May\n- `scripts/backfill.js`: ran once, can be deleted\n\nVersions older than 3.2 are 4% of the phones, and they go down by half each month. If you turn the old endpoint off in **February**, fewer than one in a hundred will notice.' }]),
    talk('How do others keep the cart between devices?', /other|how|web|compare|cart|read/i, [{ do: 'web', line: 'docs of 4 store platforms', out: 'read' }, { do: 'web', line: '2 papers on merging carts', out: 'read' }, { do: 'answer', text: 'There are two ways, and the big ones agree on one of them:\n\n1. **Add both carts together.** Nothing is ever lost, but things you removed come back\n2. **Keep the latest one.** Simple, and it loses what you added on the other device\n\nThree of the four add them together and remember what was removed for a week. That memory is what makes it work: without it, people see things return and stop trusting the cart.\n\nIt fits in our table with one more column, the date of removal.' }]),
    talk('Is there a library for that?', /library|package|tool|depend/i, [{ do: 'web', line: '5 packages on npm', out: 'read' }, { do: 'answer', text: 'There are five and I would use none of them. Two have had no release in three years, one brings 180 KB with it, and the other two solve text editing, a harder problem than ours.\n\nWhat we need is about **40 lines**: join two lists by product, keep the larger amount, and leave out what was removed after it was added.\n\nI left Coder the cases that have to be tested, with two examples of each.' }])],
  tester: [
    talk('Is main green?', /main|green|test|pass|fail|run/i, [{ do: 'run', line: 'npm test', out: '214 passed' }, { do: 'run', line: 'npm run e2e', out: '26 passed, 1 slow' }, { do: 'answer', text: 'Yes. **214 tests** and 26 full journeys pass, in 48 seconds.\n\nOne journey is slow: buying with a saved card takes 9 seconds and it used to take 5. It is not a failure yet, but the limit is 12.\n\n- It started with the commit of yesterday at 17:20\n- The time goes to loading the bank icons, one by one\n\nI wrote it down for Coder with the recording of the run.' }]),
    talk('Test the slow bank case', /bank|slow|case|edge|timeout/i, [{ do: 'edit', file: 'tests/bank.test.ts' }, { do: 'run', line: 'npm test -- bank', out: '6 passed' }, { do: 'answer', text: 'It is covered now, with six cases:\n\n1. The bank answers in 1 second\n2. It answers in 29, just under the limit\n3. It never answers\n4. It answers **after** we gave up\n5. The buyer closes the tab halfway\n6. The buyer presses “Pay” twice\n\nThe fourth is the one that worried Reviewer. The late answer is ignored, the hold is released, and the buyer is charged **zero times** and not twice.' }]),
    talk('And on old phones?', /phone|old|device|mobile|ios|android/i, [{ do: 'run', line: 'npm run devices -- old', out: '3 phones, 26 journeys' }, { do: 'look', line: '78 screenshots', out: '1 cut' }, { do: 'answer', text: 'All the journeys pass on the three oldest phones we support. One screenshot is wrong: on the smallest screen the button of the last step is under the keyboard.\n\nYou can still scroll to it, but 1 in 5 people will not. The fix is to move the page up when the keyboard opens, as we do on the address screen.\n\nI attached the three pictures to the issue.' }])],
};
/** When nothing of the above is asked, each one answers as who it is. */
const ELSE = {
  coder: (q) => [{ do: 'search', line: 'where this lives', out: '4 files' }, { do: 'answer', text: `I would do “${q}” in three steps: a test that shows what is missing, the smallest change that makes it pass, and a clean-up in its own commit.\n\nIt touches four files and I see nothing risky in them. I can have it on a branch in a few minutes, and Reviewer reads it before it reaches \`main\`.\n\nThis is a sample, so nothing runs here. In the app I would already be at it, in your folder.` }],
  designer: (q) => [{ do: 'look', line: 'the screens it touches', out: '3 screens' }, { do: 'answer', text: `For “${q}” I would start from what people do on that screen and not from how it looks.\n\n- One main action, always in the same place\n- Sizes and colors from the theme, nothing new unless it earns it\n- Light, dark and the smallest phone, before showing it to you\n\nThis is a sample. In the app I would draw two options in the canvas and you could move things by hand.` }],
  reviewer: (q) => [{ do: 'read', file: 'the change', out: 'read twice' }, { do: 'answer', text: `About “${q}”: I read the change whole, then again from the side of who has to use it.\n\nI tell you first what **has to change**, then what would be good, and I stop there. Matters of taste stay out of the review.\n\nThis is a sample. In the app you would find my notes on the lines that need them.` }],
  scout: (q) => [{ do: 'search', line: 'the project', out: '7 places' }, { do: 'web', line: 'the official docs', out: 'read' }, { do: 'answer', text: `I looked for “${q}” in the project first and on the web later. What is already yours usually answers better.\n\nI come back with the places, the date of each source and what I would do with it, in that order. If two sources disagree, I say so.\n\nThis is a sample. In the app each fact comes with its link.` }],
  tester: (q) => [{ do: 'run', line: 'npm test', out: '214 passed' }, { do: 'answer', text: `Before “${q}” everything passes, so whatever breaks later comes from the change.\n\nI would try the normal case, the empty one, the huge one, and somebody pressing twice. The last one finds more bugs than the other three.\n\nThis is a sample. In the app I run your own tests and send you the ones that fail.` }],
};
export function answerOf(agent, text) {
  const all = TALKS[agent.id] ?? [], hit = all.find((t) => t.keys.test(text)); if (hit) return hit.script;
  const q = text.length > 60 ? `${text.slice(0, 60)}…` : text;
  return ELSE[agent.id]?.(q) ?? [{ do: 'answer', text: `Got it: “${q}”. ${agent.role}\n\nThis is a sample, so I only tell you how I would work. In the app I would start now, with the model you gave me.` }];
}

// MARK: Groups
const says = (agent, script) => ({ agent, script });
export const MEETINGS = {
  launch: [
    { ask: 'What is left before Friday?', all: [
      says('tester', [{ do: 'run', line: 'npm test', out: '214 passed' }, { do: 'answer', text: 'All **214 tests** pass, and the slow bank case is covered. What is left for me is the oldest phone: I start as soon as the design is closed.' }]),
      says('designer', [{ do: 'look', line: 'Checkout, light and dark', out: 'done' }, { do: 'answer', text: 'Checkout is ready. I am finishing the empty states, and two of the six are missing:\n\n- **Search**, which needs the final words\n- **Orders**, which needs the drawing\n\nBoth today.' }]),
      says('coder', [{ do: 'read', file: 'web#128', out: 'approved' }, { do: 'answer', text: 'Charging in two steps is approved and can be merged. After that only the version number is left. I would freeze the code tonight at 20:00.' }])] },
    { ask: '@Coder can it be tonight at 18:00?', all: [says('coder', [{ do: 'run', line: 'npm run build', out: '1 min 52 s' }, { do: 'answer', text: 'Yes. The build takes two minutes and the checks six, so with **17:45** as the last merge we make it.\n\nIf Designer needs more time for Orders, that drawing can go in after the freeze: it changes no code.' }])] },
    { ask: 'Perfect. Tell me when it is out', all: [
      says('tester', [{ do: 'answer', text: 'I will run the full journeys at 18:10 on the frozen version and write here with the result, good or bad.' }]),
      says('designer', [{ do: 'answer', text: 'Then Orders goes in at 19:00, with its two pictures. I take care of the ones for the store too.' }])] },
  ],
  night: [
    { ask: 'Anything I should know about last night?', all: [
      says('scout', [{ do: 'search', line: 'issues opened since 20:00', out: '4' }, { do: 'answer', text: 'Four new issues. Three are the same one told by different people: the daily report counts **service accounts** as customers.' }]),
      says('reviewer', [{ do: 'read', file: 'mobile#2094', out: '26 lines' }, { do: 'answer', text: 'There is already a change for that, `mobile#2094`. I read it: it is right, it has a test, and it is waiting for you to merge it.' }])] },
    { ask: 'Merge it and close the three issues', all: [says('reviewer', [{ do: 'run', line: 'gh pr merge 2094 --squash', out: 'Merged' }, { do: 'answer', text: 'Merged. The three issues are closed with a link to the change and a line that thanks each person.\n\nThe fourth is a request for a dark icon. I left it open, with the label “design”.' }])] },
  ],
};
export function meetingOf(group, text, agentOf) {
  const low = text.toLowerCase(), named = group.who.filter((x) => low.includes(`@${agentOf(x).name.toLowerCase()}`)), who = named.length ? named : group.who;
  return who.map((x) => says(x, answerOf(agentOf(x), text)));
}
