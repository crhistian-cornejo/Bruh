// The note by hand over the app: it goes where the button of the backgrounds is, and leaves for good once somebody has used it.
const TIP = [227, 114];
export default function (el) {
  const root = document.querySelector('.stage .bruh'), stage = el.parentElement, main = root.querySelector('.main'), chip = () => main.querySelector('.dress');
  const download = stage.closest('.hero').querySelector('.acts a:last-child');
  let gone = false;
  function place() {
    const to = chip(), wide = stage.clientWidth; el.classList.toggle('on', !gone && !!to && !root.classList.contains('has-side')); if (!to || gone) return;
    const o = stage.getBoundingClientRect(), r = to.getBoundingClientRect();
    const button = download.getBoundingClientRect(), tip = r.left + r.width / 2;
    // Whichever side has room must clear the entire hit area, even as fonts load.
    const across = (tip - button.right - 20) / TIP[0], below = (r.top - button.bottom - 14) / TIP[1];
    const scale = Math.min(wide < 760 ? .8 : 1, Math.max(across, below));
    el.style.scale = scale; el.style.translate = `${r.left + r.width / 2 - o.left - TIP[0] * scale}px ${r.top - o.top - TIP[1] * scale}px`;
  }
  new MutationObserver(place).observe(main, { childList: true }); new MutationObserver(place).observe(root, { attributes: true, attributeFilter: ['class'] });
  const size = new ResizeObserver(place);
  // The heading above moves the button without resizing it, when the font arrives
  for (const it of [main, download, stage.closest('.hero')]) size.observe(it);
  place();
  root.addEventListener('click', (e) => { if (e.isTrusted && e.target.closest('.dress')) { gone = true; place(); } });
  el.onclick = () => { globalThis.bruh?.tour.pause(); gone = true; place(); const to = chip(); if (to?.getAttribute('aria-expanded') !== 'true') to?.click(); };
}
