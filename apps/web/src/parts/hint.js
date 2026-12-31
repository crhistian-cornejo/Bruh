// The note by hand over the app: it goes where the button of the backgrounds is, and leaves for good once somebody has used it.
const TIP = [227, 114];
export default function (el) {
  const root = document.querySelector('.stage .bruh'), stage = el.parentElement, main = root.querySelector('.main'), chip = () => main.querySelector('.dress');
  let gone = false;
  function place() {
    const to = chip(), wide = stage.clientWidth; el.classList.toggle('on', !gone && !!to && !root.classList.contains('has-side')); if (!to || gone) return;
    const o = stage.getBoundingClientRect(), r = to.getBoundingClientRect(), scale = wide < 760 ? 0.8 : 1;
    el.style.scale = scale; el.style.translate = `${r.left + r.width / 2 - o.left - TIP[0] * scale}px ${r.top - o.top - TIP[1] * scale}px`;
  }
  new MutationObserver(place).observe(main, { childList: true }); new MutationObserver(place).observe(root, { attributes: true, attributeFilter: ['class'] });
  new ResizeObserver(place).observe(main); place();
  root.addEventListener('click', (e) => { if (e.isTrusted && e.target.closest('.dress')) { gone = true; place(); } });
  el.onclick = () => { globalThis.bruh?.tour.pause(); gone = true; place(); const to = chip(); if (to?.getAttribute('aria-expanded') !== 'true') to?.click(); };
}
