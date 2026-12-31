// The page of what is spent, alive: it changes its range by itself until somebody comes near.
import { usage } from '../app/usage.js';
import { nap, until } from '../app/parts.js';
import { calm } from '../app/motion.js';
export default function (el, seen) {
  const it = usage(el); let own = false; for (const what of ['pointerenter', 'focusin']) el.addEventListener(what, () => { own = true; });
  (async () => { if (calm.matches) return; for (const more of [{ range: '90d' }, { metric: 'cost' }, { range: '7d' }, { metric: 'tokens', range: '30d' }, { only: 0 }, { only: null }].values()) { await until(seen); await nap(4200); await until(seen); if (own) return; it.set(more); } })();
}
