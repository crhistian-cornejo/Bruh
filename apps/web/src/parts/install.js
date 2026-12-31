// Getting Bruh: the terminal types the commands of the device that is picked and, when it is built, Bruh lands in the Dock.
import { bruh } from '../figure/figure.js';
import { calm } from '../app/motion.js';
import { WAYS, needs, typed, device } from '../scripts/ways.js';
const nap = (ms) => new Promise((go) => setTimeout(go, ms));
export default function (el) {
  const $ = (q) => el.querySelector(q), face = $('.bruh-face'), code = $('.shell code'), dock = $('.launch'), copy = $('#copy'), it = bruh(face, { palette: 0, shape: 'ears', follow: true });
  let way = device() ?? 'mac', run = 0; face.onclick = () => it.poke();
  async function tell() {
    const mine = ++run, on = () => mine === run, now = WAYS[way]; code.innerHTML = typed(now); if (calm.matches) return dock.classList.add('has');
    dock.classList.remove('has'); const rows = [...code.children]; rows.forEach((r) => r.classList.add('to-come')); await nap(500);
    for (const row of rows) {
      if (!on()) return; row.classList.remove('to-come');
      if (row.className === 'out') { await nap(row.textContent.includes('Compiling') ? 620 : 420); continue; }
      // The whole line keeps its place while its letters come
      const text = row.textContent, rest = document.createElement('span'), done = document.createElement('span'); rest.className = 'to-come'; row.replaceChildren(done, rest); row.classList.add('now');
      const step = Math.max(1, Math.round(text.length / 26)); for (let n = 0; n <= text.length + step; n += step) { if (!on()) return; done.textContent = text.slice(0, n); rest.textContent = text.slice(n); await nap(22); }
      await nap(260); row.classList.remove('now');
    }
    if (on()) { dock.classList.add('has'); it.poke(); }
  }
  function pick(to) { way = to; const now = WAYS[to]; el.querySelectorAll('[data-os]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.os === to)); $('.needs').innerHTML = needs(now); $('.shell b').textContent = now.shell; $('.note').textContent = now.note; tell(); }
  el.querySelectorAll('[data-os]').forEach((b) => { b.onclick = () => pick(b.dataset.os); });
  const platform = device();
  document.querySelector('.hero a[href="#get"]').addEventListener('click', () => {
    if (platform && platform !== way) pick(platform);
  });
  let reset;
  copy.onclick = async () => {
    const use = copy.querySelector('use'), says = copy.querySelector('span'), was = 'Copy the commands';
    const chosen = way, commands = WAYS[chosen].lines.map(([line]) => line).join('\n');
    try {
      await navigator.clipboard.writeText(commands);
      if (chosen !== way) return;
      use.setAttribute('href', '#i-check'); says.textContent = 'Copied';
    } catch {
      if (chosen !== way) return;
      run++; code.textContent = commands; getSelection().selectAllChildren(code);
      dock.classList.add('has');
      says.textContent = navigator.platform.startsWith('Mac') ? 'Press ⌘C to copy' : 'Press Ctrl+C to copy';
    }
    clearTimeout(reset);
    reset = setTimeout(() => { use.setAttribute('href', '#i-copy'); says.textContent = was; }, 1800);
  };
  // It starts once the terminal itself is there to be read
  new IntersectionObserver(([e], seen) => { if (e.isIntersecting) { seen.disconnect(); if (!run) pick(way); } }, { threshold: 0.4 }).observe($('.shell'));
}
