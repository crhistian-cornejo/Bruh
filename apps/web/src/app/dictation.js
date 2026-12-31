// A sample sentence, never the microphone. The same clock feeds the words and
// the wave, so neither runs ahead when a window goes to sleep.
import { calm } from './motion.js';
import { clock, file } from './parts.js';

const SIGN = { symbol: 'ƒ', parameter: '{}', command: '&gt;_' };
/** The words as they are heard. `[npm test|command|npm test]` is a term of the trade: what is said, what it is, and how it is written. */
const heard = (text) => [...text.matchAll(/\[(.+?)\|(\w+)\|(.+?)\]([.,]?)|(\S+)/g)].flatMap(([, said, kind, written, dot, plain]) => {
  if (plain) return [{ word: plain }];
  const term = { kind, written, dot }, all = said.split(' ').map((word) => ({ word, term }));
  all.at(-1).last = true; return all;
});
const chip = ({ kind, written, dot }) => `<span class="tech" data-kind="${kind}">${kind === 'file' ? file(written, 16) : `<i>${SIGN[kind]}</i>`}${written}</span>${dot}`;

export function dictate(box, text) {
  const p = box.querySelector('.hearing p, .transcript'), time = box.querySelector('time');
  const wave = box.querySelector('.wave'), pen = wave.getContext('2d'), words = heard(text);
  let n = 0, frame = 0, elapsed = 0, last = 0, visible = false, stopped = false, term = null;
  box.classList.add('listening');
  p.replaceChildren();
  function paint() {
    if (stopped) return;
    const w = wave.clientWidth, h = 26;
    if (wave.width !== w * 2) wave.width = w * 2;
    if (wave.height !== h * 2) wave.height = h * 2;
    pen.setTransform(2, 0, 0, 2, 0, 0);
    pen.clearRect(0, 0, w, h);
    pen.fillStyle = getComputedStyle(box).color;
    for (let x = w - 4; x > 0; x -= 5) {
      const t = elapsed - (w - x) * 8;
      const v = t < 0 ? 0 : Math.abs(Math.sin(t / 130) * Math.sin(t / 47 + 1)) * .9 + .08;
      const bar = Math.max(2, v * h);
      pen.globalAlpha = .25 + Math.min(.6, v);
      pen.beginPath(); pen.roundRect(x, (h - bar) / 2, 2, bar, 1); pen.fill();
    }
  }
  function render() {
    const count = Math.min(words.length, 1 + Math.floor(elapsed / 210));
    while (n < count) {
      const one = words[n++], span = document.createElement('span');
      if (one.term && !term) { term = document.createElement('span'); term.className = 'heard'; p.append(term, ' '); }
      span.className = 'w'; span.textContent = one.word;
      one.term ? term.append(span, ' ') : p.append(span, ' ');
      // Once it is whole it is known what it was, and it is written as in the code
      if (one.last) { const whole = term, wide = whole.offsetWidth; term = null; setTimeout(() => settle(whole, one.term, wide), calm.matches || document.hidden ? 0 : 260); }
    }
    time.textContent = clock(elapsed / 1000);
    paint();
    box.classList.toggle('finished', n === words.length);
  }
  function settle(whole, one, wide) {
    if (stopped) return;
    whole.innerHTML = chip(one); const now = whole.firstChild;
    if (calm.matches || document.hidden) return;
    now.animate([{ width: `${Math.min(wide, now.parentElement.parentElement.clientWidth)}px`, opacity: .3, filter: 'blur(4px)' }, { width: `${now.offsetWidth}px`, opacity: 1, filter: 'none' }], { duration: 420, easing: 'cubic-bezier(.22,1,.36,1)' });
  }
  function step(now) {
    if (stopped) return;
    if (now - last >= 42) {
      elapsed += Math.min(80, now - last); last = now; render();
    }
    if (n < words.length) frame = requestAnimationFrame(step);
  }
  function wake() {
    if (stopped) return;
    cancelAnimationFrame(frame);
    if (calm.matches || document.hidden) elapsed = words.length * 210;
    render();
    if (visible && n < words.length) { last = performance.now(); frame = requestAnimationFrame(step); }
  }
  const eye = new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; wake(); });
  const size = new ResizeObserver(paint);
  const theme = new MutationObserver(paint);
  theme.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  eye.observe(box); size.observe(wave);
  calm.addEventListener('change', wake);
  document.addEventListener('visibilitychange', wake);
  wake();
  return {
    get text() { return words.slice(0, n).filter((w) => !w.term || w.last).map((w) => (w.term ? w.term.written + w.term.dot : w.word)).join(' '); },
    get long() { return words.length * 210; },
    get over() { return n === words.length; },
    stop() {
      stopped = true;
      cancelAnimationFrame(frame); eye.disconnect(); size.disconnect(); theme.disconnect();
      calm.removeEventListener('change', wake);
      document.removeEventListener('visibilitychange', wake);
      box.classList.remove('listening', 'finished');
    },
  };
}
