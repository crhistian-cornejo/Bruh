// What every page has: the bar, the theme and the parts that wake up when they are about to be seen and sleep when they leave.
const $ = (q) => document.querySelector(q), $$ = (q) => [...document.querySelectorAll(q)], root = document.documentElement;

// The bar is the notch as soon as the page moves
const top = $('.top'), bar = () => top.classList.toggle('notch', scrollY > 40); addEventListener('scroll', bar, { passive: true }); bar();
const dress = () => { $('#theme use').setAttribute('href', root.dataset.theme === 'dark' ? '#i-sun' : '#i-moon'); };
$('#theme').onclick = () => { root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark'; try { localStorage.setItem('bruh-theme', root.dataset.theme); } catch {} };
new MutationObserver(dress).observe(root, { attributes: true, attributeFilter: ['data-theme'] }); dress();
const menu = $('#menu'), ways = $('#ways'), open = (yes) => { menu.setAttribute('aria-expanded', yes); ways.classList.toggle('open', yes); };
menu.onclick = () => open(!ways.classList.contains('open')); ways.onclick = () => open(false); addEventListener('keydown', (e) => { if (e.key === 'Escape' && ways.classList.contains('open')) { open(false); menu.focus(); } });

// The parts that live
const parts = import.meta.glob('../parts/*.js');
const wake = new IntersectionObserver((all) => all.forEach(async (e) => {
  const el = e.target; el.seen = e.isIntersecting;
  if (el.seen && !el.life) { el.life = {}; el.life = (await parts[`../parts/${el.dataset.live}.js`]()).default(el, () => el.seen && !document.hidden) ?? {}; }
  el.life?.seen?.(el.seen);
}), { rootMargin: '120px' });
$$('[data-live]').forEach((el) => wake.observe(el));
// Their code comes once the page is quiet, so that nobody waits for it on the way down
const idle = window.requestIdleCallback ?? ((then) => setTimeout(then, 1200)), code = [...new Set($$('[data-live]').map((el) => el.dataset.live))];
const fetchNext = () => { const name = code.shift(); if (name) parts[`../parts/${name}.js`]().finally(() => idle(fetchNext)); };
addEventListener('load', () => idle(fetchNext));
