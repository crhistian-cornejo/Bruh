// What moves in the page. Each part wakes up when it is about to be seen and sleeps when it leaves.
import { mount } from '../app/app.js';
const $ = (q, from = document) => from.querySelector(q), $$ = (q, from = document) => [...from.querySelectorAll(q)], root = document.documentElement;

// The bar is the notch as soon as the page moves
const top = $('.top'), bar = () => top.classList.toggle('notch', scrollY > 40); addEventListener('scroll', bar, { passive: true }); bar();
const dress = () => { $('#theme use').setAttribute('href', root.dataset.theme === 'dark' ? '#i-sun' : '#i-moon'); };
$('#theme').onclick = () => { root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark'; try { localStorage.setItem('bruh-theme', root.dataset.theme); } catch {} };
new MutationObserver(dress).observe(root, { attributes: true, attributeFilter: ['data-theme'] }); dress();
const menu = $('#menu'), ways = $('#ways'), open = (yes) => { menu.setAttribute('aria-expanded', yes); ways.classList.toggle('open', yes); };
menu.onclick = () => open(!ways.classList.contains('open')); ways.onclick = () => open(false); addEventListener('keydown', (e) => { if (e.key === 'Escape' && ways.classList.contains('open')) { open(false); menu.focus(); } });

// The app. Its demo starts by itself when it comes into sight (app/tour.js)
globalThis.bruh = mount($('.stage .bruh'));

// Views that share a place
$$('[data-tabs]').forEach((part) => {
  const tabs = $$('.switcher button, .names button', part), frames = [...$('.frames', part).children], says = $$('.says > span', part);
  tabs.forEach((b, n) => { b.onclick = () => { tabs.forEach((x, i) => x.setAttribute('aria-pressed', i === n)); frames.forEach((x, i) => x.classList.toggle('on', i === n)); says.forEach((x, i) => { x.hidden = i !== n; }); }; });
});

// The Mac on the page brings its own notch: the bar of the page leaves it the place
const above = $('.above'); new IntersectionObserver(([e]) => top.classList.toggle('away', e.isIntersecting), { rootMargin: '-8% 0px -91% 0px' }).observe(above);

// The parts that live
const parts = import.meta.glob('../parts/*.js');
const wake = new IntersectionObserver((all) => all.forEach(async (e) => {
  const el = e.target; el.seen = e.isIntersecting;
  if (el.seen && !el.life) { el.life = {}; el.life = (await parts[`../parts/${el.dataset.live}.js`]()).default(el, () => el.seen && !document.hidden) ?? {}; }
  el.life?.seen?.(el.seen);
}), { rootMargin: '120px' });
$$('[data-live]').forEach((el) => wake.observe(el));
