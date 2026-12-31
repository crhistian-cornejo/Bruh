// The workspace owns the choice. A preview only borrows it while the reader
// is nearby, so ten full-size scene buffers never have to live on the page.
import { backdrop } from './backdrop.js';
import { isDark } from '../app/motion.js';

const surface = (place) => place === 'natural' ? { theme: place, place: null } : { place, theme: null };

export function appearance(host, state) {
  const html = document.documentElement, samples = new Map();
  const options = () => ({ ...surface(state.place), dark: isDark(), grain: state.grain, blur: state.blur, letters: state.letters });
  const main = host && backdrop(host, options()); // A page without the app only has samples
  html.dataset.place = state.place;
  const watch = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      if (isIntersecting && !samples.has(target)) {
        const scene = backdrop(target, { ...options(), reading: true, motion: target.hasAttribute('data-live-paper') });
        samples.set(target, scene);
      } else if (!isIntersecting) {
        samples.get(target)?.destroy();
        samples.delete(target);
      }
    }
  }, { rootMargin: '200px' });
  document.querySelectorAll('[data-paper]').forEach((el) => watch.observe(el));

  function set(change) {
    html.dataset.place = state.place;
    const { from, ...shared } = change;
    for (const sample of samples.values()) sample.set(shared);
    return main?.set({ ...shared, from });
  }
  return { set, thumb: main?.thumb, choose: (place, from) => set({ ...surface(place), from }) };
}
