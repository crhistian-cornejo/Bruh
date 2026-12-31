// What only the front page has.
import './site.js';
import { device, WAYS } from './ways.js';
import { mount } from '../app/app.js';
const $ = (q, from = document) => from.querySelector(q), $$ = (q, from = document) => [...from.querySelectorAll(q)];

const platform = device();
if (platform) $('[data-device]').textContent = ` for ${WAYS[platform].name}`;

// The app. Its demo starts by itself when it comes into sight (app/tour.js)
globalThis.bruh = mount($('.stage .bruh'));

// Views that share a place
$$('[data-tabs]').forEach((part) => {
  const tabs = $$('.switcher button, .names button', part), frames = $$('.frames > .window', part), says = $$('.says > span', part);
  tabs.forEach((b, n) => { b.onclick = () => { tabs.forEach((x, i) => x.setAttribute('aria-pressed', i === n)); frames.forEach((x, i) => x.classList.toggle('on', i === n)); says.forEach((x, i) => { x.hidden = i !== n; }); }; });
});

// The Mac on the page brings its own notch: the bar of the page leaves it the place
const above = $('.above'), top = $('.top'); new IntersectionObserver(([e]) => top.classList.toggle('away', e.isIntersecting), { rootMargin: '-8% 0px -91% 0px' }).observe(above);

