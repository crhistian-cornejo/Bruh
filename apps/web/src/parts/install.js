// Getting Bruh: the terminal types the commands of the device that is picked and, when it is built, Bruh lands in the Dock. For an iPhone
// it is Xcode what lands; then the Dock makes room and the phone comes up to its half by the corner of the terminal, with Bruh starting in it.
import { bruh } from '../figure/figure.js';
import { calm } from '../app/motion.js';
import { WAYS, needs, typed, device } from '../scripts/ways.js';
const PHONES = ['iphone', 'android'];
const nap = (ms) => new Promise((go) => setTimeout(go, ms));
export default function (el) {
  const $ = (q) => el.querySelector(q), face = $('.bruh-face'), code = $('.shell code'), dock = $('.launch'), copy = $('#copy'), phone = $('.rises'), small = bruh($('.opens-face'), { palette: 0, shape: 'ears' }), it = bruh(face, { palette: 0, shape: 'ears', follow: true });
  let way = device() ?? 'mac', run = 0; face.onclick = () => it.poke();
  const ready = () => { dock.classList.add('has'); el.classList.toggle('runs', PHONES.includes(way)); phone.classList.add('open'); };
  /** What was built is opened: in the computer, or in the phone that Xcode starts. */
  async function opens(on) {
    if (!PHONES.includes(way)) { ready(); return it.poke(); }
    if (way === 'iphone') { dock.classList.add('has'); await nap(1500); if (!on()) return; }
    el.classList.add('runs'); await nap(2300); if (on()) { ready(); it.poke(); }
  }
  async function tell() {
    const mine = ++run, on = () => mine === run, now = WAYS[way]; code.innerHTML = typed(now); phone.classList.remove('open'); el.classList.remove('runs'); if (calm.matches) return ready();
    dock.classList.remove('has'); const rows = [...code.children]; rows.forEach((r) => r.classList.add('to-come')); await nap(500);
    for (const row of rows) {
      if (!on()) return; row.classList.remove('to-come');
      if (row.className === 'out') { await nap(row.textContent.includes('Compiling') ? 620 : 420); continue; }
      // The whole line keeps its place while its letters come
      const text = row.textContent, rest = document.createElement('span'), done = document.createElement('span'); rest.className = 'to-come'; row.replaceChildren(done, rest); row.classList.add('now');
      const step = Math.max(1, Math.round(text.length / 26)); for (let n = 0; n <= text.length + step; n += step) { if (!on()) return; done.textContent = text.slice(0, n); rest.textContent = text.slice(n); await nap(22); }
      await nap(260); row.classList.remove('now');
    }
    if (on()) await opens(on);
  }
  function pick(to) { way = to; el.dataset.on = to; const now = WAYS[to]; el.querySelectorAll('[data-os]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.os === to)); $('.needs').innerHTML = needs(now); $('.shell b').textContent = now.shell; $('.note').textContent = now.note; tell(); }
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
      ready();
      says.textContent = navigator.platform.startsWith('Mac') ? 'Press ⌘C to copy' : 'Press Ctrl+C to copy';
    }
    clearTimeout(reset);
    reset = setTimeout(() => { use.setAttribute('href', '#i-copy'); says.textContent = was; }, 1800);
  };
  // It starts once the terminal itself is there to be read
  new IntersectionObserver(([e], seen) => { if (e.isIntersecting) { seen.disconnect(); if (!run) pick(way); } }, { threshold: 0.4 }).observe($('.shell'));
}
