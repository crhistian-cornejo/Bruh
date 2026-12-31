// What every page has: the bar, the theme, the stars and the parts that wake up when they are about to be seen and sleep when they leave.
const $ = (q) => document.querySelector(q), $$ = (q) => [...document.querySelectorAll(q)], root = document.documentElement;

// The bar is the notch as soon as the page moves
const top = $('.top'), bar = () => top.classList.toggle('notch', scrollY > 40); addEventListener('scroll', bar, { passive: true }); bar();
const dress = () => { $('#theme use').setAttribute('href', root.dataset.theme === 'dark' ? '#i-sun' : '#i-moon'); };
$('#theme').onclick = () => { root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark'; try { localStorage.setItem('bruh-theme', root.dataset.theme); } catch {} };
new MutationObserver(dress).observe(root, { attributes: true, attributeFilter: ['data-theme'] }); dress();
const menu = $('#menu'), ways = $('#ways'), open = (yes) => { menu.setAttribute('aria-expanded', yes); ways.classList.toggle('open', yes); };
menu.onclick = () => open(!ways.classList.contains('open')); ways.onclick = () => open(false); addEventListener('keydown', (e) => { if (e.key === 'Escape' && ways.classList.contains('open')) { open(false); menu.focus(); } });

// The stars of the repository, asked at most once an hour. Without an answer, the ones of the build stay
(async () => {
  try {
    let kept = JSON.parse(localStorage.getItem('bruh-stars') ?? 'null');
    if (!kept || Date.now() - kept.at > 36e5) {
      const r = await fetch('https://api.github.com/repos/crhistian-cornejo/Bruh'); if (!r.ok) return;
      kept = { at: Date.now(), n: (await r.json()).stargazers_count }; localStorage.setItem('bruh-stars', JSON.stringify(kept));
    }
    const said = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(kept.n);
    $$('[data-stars]').forEach((el) => { el.hidden = false; el.querySelector('span').textContent = said; el.parentElement.setAttribute('aria-label', `Bruh on GitHub, ${kept.n} star${kept.n === 1 ? '' : 's'}`); });
  } catch {}
})();

// The parts that live
const parts = import.meta.glob('../parts/*.js');
const wake = new IntersectionObserver((all) => all.forEach(async (e) => {
  const el = e.target; el.seen = e.isIntersecting;
  if (el.seen && !el.life) { el.life = {}; el.life = (await parts[`../parts/${el.dataset.live}.js`]()).default(el, () => el.seen && !document.hidden) ?? {}; }
  el.life?.seen?.(el.seen);
}), { rootMargin: '120px' });
$$('[data-live]').forEach((el) => wake.observe(el));
