// The sheet of the changelog: it fills in, waits to be read and starts again.
import { budget } from '../app/budget.js';
import { PAPERS } from '../app/papers.js';
import { calm } from '../app/motion.js';
import { nap, until } from '../app/parts.js';

export default async function (el, seen) {
  el.innerHTML = PAPERS['budget.xlsx']();
  if (calm.matches) return void budget(el, true);
  (async () => { for (;;) { await until(seen); await budget(el, false); await nap(700); await budget(el, true, 4600); await nap(5200); } })();
}
