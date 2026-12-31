import { dictate } from '../app/dictation.js';
import { calm } from '../app/motion.js';
const SAID = [
  'Show me this week’s sales and compare them with last week.',
  'In [revenue dot ts|file|revenue.ts], check [use revenue|symbol|useRevenue] and then run [npm test|command|npm test].',
  'Set [rate equals twenty milliseconds|parameter|rate = 20 ms] and run [cargo test dash dash workspace|command|cargo test --workspace].',
];

export default function (el) {
  const entry = el.querySelector('.entry');
  let take, timer, n = calm.matches ? 1 : 0;
  function next() {
    clearTimeout(timer);
    take?.stop();
    take = dictate(entry, SAID[n++ % SAID.length]);
    if (el.seen && !document.hidden && !calm.matches) timer = setTimeout(next, take.long + 3900);
  }
  entry.onclick = next;
  return { seen(on) { if (on) next(); else clearTimeout(timer); } };
}
