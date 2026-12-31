// The budget that Bruh fills in from the receipts: cell by cell, with its totals.
import { nap } from './parts.js';
import { BUDGET } from './papers.js';
const usd = (n) => `${n < 0 ? '−' : ''}$${Math.abs(n).toLocaleString('en-US')}`;

/** `on` empties or fills the sheet, in `ms`. It stops as soon as it is not `alive`. */
export async function budget(sheet, on, ms = 0, alive = () => true) {
  const cell = (id) => sheet.querySelector(`[data-cell="${id}"]`);
  const totals = (n) => { const spent = BUDGET.slice(0, n).reduce((a, b) => a + b[2], 0), left = BUDGET.slice(0, n).reduce((a, b) => a + b[1] - b[2], 0); cell('st').textContent = n ? usd(spent) : ''; cell('lt').textContent = n ? usd(left) : ''; };
  if (!on) { BUDGET.forEach((_, i) => { for (const k of ['s', 'l']) { cell(k + i).textContent = ''; cell(k + i).classList.remove('wrote', 'over-it'); } cell(`s${i}`).classList.add('gap'); }); return totals(0); }
  for (const [i, [, plan, spent]] of BUDGET.entries()) {
    if (!alive()) return; const a = cell(`s${i}`), b = cell(`l${i}`); a.classList.remove('gap', 'wrote'); void a.offsetWidth; a.classList.add('wrote');
    const text = usd(spent), each = ms / BUDGET.length * 0.6 / text.length; for (let n = 1; n <= text.length; n++) { a.textContent = text.slice(0, n); if (each > 4) await nap(each); }
    b.textContent = usd(plan - spent); b.classList.toggle('over-it', spent > plan); totals(i + 1); if (ms) await nap(ms / BUDGET.length * 0.28);
  }
}
