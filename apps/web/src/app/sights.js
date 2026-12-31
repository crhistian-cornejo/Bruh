// What the steps of a turn see. A picture comes from below and stays large under its row; with the next step it takes the place of the
// icon in that row, and when the row leaves, or the work ends, it flies to a pile at the end of the line (speech/sights.rs).
import { calm } from './motion.js';
const LINE = 28, BIG = 156, WIDE = 300, GAP = 6, FLY = 520, EASE = 'cubic-bezier(.22,1,.36,1)';

export const pile = (pics) => (pics.length ? `<span class="pile">${pics.map((p) => `<img src="${p}" alt="">`).join('')}</span>` : '');

/** The pictures of the work in `root`, whose rows are `row` high and never more than three. */
export function gallery(root, row) {
  const heap = root.querySelector('.pile'), shown = []; let room, coming = 0;
  const lines = (rows) => Math.min(rows.length, 3), age = (rows, one) => rows.length - 1 - rows.indexOf(one.row);
  const put = (one, x, y, w, h) => Object.assign(one.el.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` });
  const inRow = (one, rows) => { put(one, 8, LINE + (lines(rows) - 1 - age(rows, one)) * row + 5, 28, 18); one.el.style.opacity = one.row.style.opacity; };
  const space = (h) => { room ??= root.appendChild(Object.assign(document.createElement('div'), { className: 'sight-room' })); room.style.height = `${h}px`; };
  /** In an arc: it goes across first, then up, and gets small at the end. */
  function fly(one, late = 0) {
    const { el } = one, slot = coming++; shown.splice(shown.indexOf(one), 1);
    const land = () => { el.remove(); heap.append(Object.assign(new Image(), { src: el.src, alt: '' })); };
    if (calm.matches || document.hidden) return land();
    const o = root.getBoundingClientRect(), a = el.getBoundingClientRect(), small = root.querySelector('.line small'), to = [small.offsetLeft + small.offsetWidth + 8 + Math.min(slot, 2) * 9, 4, 30, 20], from = [a.left - o.left, a.top - o.top, a.width, a.height];
    const frames = Array.from({ length: 25 }, (_, i) => {
      const t = i / 24, left = 1 - (t < .5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2), way = [left ** 1.5, (1 - left) ** 1.8, left ** 2.8], mix = (n, k) => `${to[n] + (from[n] - to[n]) * k}px`;
      return { left: mix(0, way[0]), top: mix(1, 1 - way[1]), width: mix(2, way[2]), height: mix(3, way[2]), rotate: `${slot ? 5 * (1 - left) : 0}deg`, borderRadius: `${5 + (from[3] > 40 ? 7 : 0) * left}px`, opacity: 1 };
    });
    el.style.transition = 'none'; el.style.zIndex = 3 + slot;
    el.animate(frames, { duration: FLY, delay: late, fill: 'both' }).finished.then(land, land);
  }
  return {
    show(r, src, rows) {
      const el = Object.assign(new Image(), { className: 'sight', src, alt: '' }), one = { el, row: r }, place = () => {
        const wide = Math.min(WIDE, root.clientWidth - 16), k = Math.min(wide / el.naturalWidth, BIG / el.naturalHeight) || 0; one.h = el.naturalHeight * k;
        put(one, 8, LINE + lines(rows) * row + GAP, el.naturalWidth * k, one.h); space(one.h + GAP * 2);
      };
      root.classList.add('sees'); shown.push(one); root.append(el);
      if (el.complete) place(); else { el.style.opacity = 0; el.onload = () => { if (one.small) return; el.style.opacity = 1; place(); }; }
      if (!calm.matches) el.animate([{ transform: 'translateY(72px)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: FLY, easing: EASE });
    },
    /** Another step comes: the large one goes to its row, and the ones that leave by the top go to the pile. */
    next(rows) {
      if (!shown.length) return; space(0); let late = 0;
      requestAnimationFrame(() => { for (const one of [...shown]) {
        if (!one.small) { one.small = true; one.el.classList.add('small'); const sign = one.row.querySelector('.i'), slot = document.createElement('i'); slot.className = 'slot'; sign?.replaceWith(slot); slot.getBoundingClientRect(); slot.style.width = '28px'; }
        if (age(rows, one) > 2) { fly(one, late); late += 60; } else inRow(one, rows);
      } });
    },
    /** The end: all of them go. Returns when the last one is there. */
    leave() { if (!shown.length) return 0; const n = shown.length; if (room) space(0); [...shown].forEach((one, i) => fly(one, i * 60)); return calm.matches || document.hidden ? 0 : FLY + n * 60 + 90; },
    /** The line that stays takes the place of the work, and the pile goes along to its new end. */
    arrive(line) {
      const was = heap.offsetLeft, now = line.querySelector('summary .pile'); root.replaceWith(line);
      if (now && !calm.matches) now.animate([{ transform: `translateX(${was - now.offsetLeft}px)` }, { transform: 'none' }], { duration: 420, easing: EASE });
    },
  };
}
