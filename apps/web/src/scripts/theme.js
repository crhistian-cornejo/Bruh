// Both the header and the app in the front page change the theme of the whole site.
const root = document.documentElement, calm = matchMedia('(prefers-reduced-motion: reduce)');
let active;

// Some embedded browsers skip snapshots even though the page is on screen.
function sheen(origin) {
  const wave = document.createElement('div');
  wave.className = 'theme-wave';
  wave.setAttribute('aria-hidden', 'true');
  wave.style.setProperty('--theme-origin', origin);
  wave.onanimationend = wave.onanimationcancel = () => wave.remove();
  document.body.append(wave);
}

export function changeTheme(button, to) {
  const current = active?.to ?? root.dataset.theme;
  to ??= current === 'dark' ? 'light' : 'dark';
  if (current === to) return;
  active?.transition.skipTransition();
  active = null;
  document.querySelector('.theme-wave')?.remove();
  root.style.removeProperty('--theme-origin');

  const apply = () => {
    root.dataset.theme = to;
    try { localStorage.setItem('bruh-theme', to); } catch {}
  };
  if (calm.matches || !CSS.registerProperty || root.dataset.theme === to) {
    apply();
    return;
  }

  // The button centre works for keyboard activation too, even after the header has folded.
  const { left, top, width, height } = button.getBoundingClientRect();
  const origin = `${left + width / 2}px ${top + height / 2}px`;
  button.querySelector('svg')?.animate([
    { transform: 'rotate(-50deg) scale(.65)' },
    { transform: 'rotate(8deg) scale(1.1)', offset: .65 },
    { transform: 'none' },
  ], { duration: 340, easing: 'ease-out' });
  if (document.hidden || !document.startViewTransition) {
    apply();
    sheen(origin);
    return;
  }
  root.style.setProperty('--theme-origin', origin);
  const transition = document.startViewTransition(() => {
    // A skipped transition can still run its update after another press.
    if (active?.transition === transition) apply();
  });
  active = { to, transition };
  transition.ready.catch(() => {
    if (active?.transition === transition && !calm.matches) sheen(origin);
  });
  transition.finished.then(() => {
    if (active?.transition !== transition) return;
    active = null;
    root.style.removeProperty('--theme-origin');
  });
}
