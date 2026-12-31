import { diff } from '../app/pages.js';
import { DIFFS } from '../app/data.js';
import { calm } from '../app/motion.js';

export default function (el) {
  const change = DIFFS.charge;
  // Just the hunk with the reviewer's question, in the app's single-column view.
  const host = el.querySelector('.changes');
  host.innerHTML = diff({ ...change, head: '', rows: change.rows.slice(3, 6) }, true);
  const hunk = host.querySelector('details');
  const reveal = () => {
    if (calm.matches || document.hidden || !hunk.open) return;
    hunk.querySelectorAll('tr').forEach((row, n) => {
      row.animate([{ opacity: 0, transform: 'translateY(5px)' }, { opacity: 1, transform: 'none' }],
        { duration: 350, delay: n * 85, easing: 'cubic-bezier(.22,1,.36,1)', fill: 'backwards' });
    });
  };
  hunk.ontoggle = reveal;
  return { seen(on) { if (on) reveal(); } };
}
