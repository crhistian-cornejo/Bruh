import { languages, managers, type Values } from './choices';
import type { Field } from './components';
import { load } from './mount';
import registry from '../../../../registry.json';

const one = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!;
const all = (selector: string) => Array.from(document.querySelectorAll<HTMLElement>(selector));
const host = one('.model');
type About = { slug: string; name: string; description: string; defaults: Values; fields: Record<string, Field>; desktop?: string; rust: boolean };
const component: About = JSON.parse(one('#about').textContent!);
const { fields, slug, defaults, rust: available } = component;
const mount = await load(slug);
const values: Values = { ...defaults };
const inputs = Array.from(document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>('.controls :is(input, textarea, select)'));
const url = new URL(location.href);
const stage = one('.theatre');
const code = one('.source-panel');
const toolbar = one('.toolbar');
const chooser = one<HTMLSelectElement>('.setup select');
const command = one('#cli code');
const repository = new URL(registry.homepage).pathname.slice(1);
const remember = (key: string, value?: string) => {
  try {
    if (value) localStorage.setItem('components-' + key, value);
    return localStorage.getItem('components-' + key);
  } catch { return null; }
};
let lang = remember('language') || 'React';
if (!languages.includes(lang)) lang = 'React';
let pm = remember('manager') as keyof typeof managers || 'npm';
if (!Object.hasOwn(managers, pm)) pm = 'npm';
let manual = false;

function select(group: string, value: string) {
  for (const button of all('[data-' + group + ']'))
    button.setAttribute('aria-pressed', String(button.dataset[group] === value));
}

function install() {
  const rust = lang === 'GPUI';
  const core = lang === 'TypeScript';
  const variant = lang === 'React' || core ? '' : '-' + lang.toLowerCase();
  const onlyManual = rust || core;
  const showManual = onlyManual || manual;
  one('[data-method=cli]').hidden = onlyManual;
  select('method', showManual ? 'manual' : 'cli');
  one('#manual').hidden = !showManual;
  one('#cli').hidden = showManual;
  select('pm', pm);
  command.textContent = managers[pm] + ' shadcn@latest add ' + repository + '/' + slug + variant;
  one('#manual p').textContent = rust ? available
    ? 'bruh_ui is private to the workspace and unavailable on crates.io. Copy Cargo.toml with its Git dependencies and patches, save src/main.rs and run cargo run with SSH access to GitHub.'
    : 'There is no standalone GPUI component. ' + component.desktop
    : core ? 'Save the core next to the demo. Add a div with id="demo" before mounting.'
    : lang === 'HTML' ? 'Save the full HTML file and open it in your browser. The compiled core is included.'
    : 'Copy the wrapper and the TypeScript code into the same folder. Place the demo beside them.';
  one('[data-jump]').hidden = rust && !available;
}
function language(value: string) {
  lang = value;
  remember('language', lang);
  chooser.value = lang;
  select('language', lang);
  for (const block of all('[data-source]')) block.hidden = block.dataset.source !== lang;
  one('[data-copy=ai]').hidden = lang === 'GPUI' && !available;
  install();
}
function openCode(show: boolean) {
  select('view', show ? 'code' : 'preview');
  stage.hidden = show;
  code.hidden = !show;
}
for (const button of all('[data-view]')) button.onclick = async () => {
  const show = button.dataset.view === 'code';
  if (!show || await source()) openCode(show);
};
for (const button of all('[data-method]')) button.onclick = () => { manual = button.dataset.method === 'manual'; install(); };
for (const button of all('[data-pm]')) button.onclick = () => { pm = button.dataset.pm as typeof pm; remember('manager', pm); install(); };
chooser.onchange = () => language(chooser.value);
one('[data-jump]').onclick = async () => { if (!await source()) return; openCode(true); toolbar.scrollIntoView(); one('[data-view=code]').focus({ preventScroll: true }); };
language(lang);

function read(input: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement) {
  return !(input instanceof HTMLInputElement) ? input.value : input.type === 'range' ? input.valueAsNumber : input.type === 'checkbox' ? input.checked : input.value;
}
/** As it goes in the code. Data takes a line for each of its pieces. */
function written(value: Values[string]) {
  const plain = (one: unknown) => JSON.stringify(one).replaceAll('<', '\\u003c');
  return Array.isArray(value) ? '[\n' + value.map(one => '    ' + plain(one)).join(',\n') + '\n  ]' : plain(value);
}
// Only replace text nodes, even when an option contains markup or quotes.
function fill() { for (const slot of all('[data-value]')) slot.textContent = written(values[slot.dataset.value!]); }
function sync() {
  for (const input of inputs) {
    const key = input.name;
    const value = values[key];
    if (typeof value === 'boolean') (input as HTMLInputElement).checked = value;
    else if (input.value !== String(value)) input.value = String(value);
    const output = input.parentElement!.querySelector('output');
    if (output) output.value = String(value) + (output.dataset.unit ?? '');
    if (value === defaults[key]) url.searchParams.delete(key);
    else url.searchParams.set(key, String(value));
  }
  fill();
  if (location.href !== url.href) history.replaceState(null, '', url);
}
for (const input of inputs) {
  const raw = url.searchParams.get(input.name);
  if (raw !== null) {
    if (input.type === 'checkbox') (input as HTMLInputElement).checked = raw === 'true';
    else if (input.type === 'color' && !/^#[0-9a-f]{6}$/i.test(raw)) input.value = String(defaults[input.name]);
    else if (input.type === 'range' && !Number.isFinite(Number(raw))) input.value = String(defaults[input.name]);
    else if (input instanceof HTMLSelectElement) { if ([...input.options].some(one => one.value === raw)) input.value = raw; }
    else input.value = raw.slice(0, input.maxLength > 0 ? input.maxLength : 80);
    values[input.name] = read(input);
  }
  input.oninput = () => { values[input.name] = read(input); view.update(values); sync(); };
}
let view = mount(host, values);
host.addEventListener('change', e => {
  const next = (e as CustomEvent).detail;
  if (typeof next === 'boolean' && 'checked' in values) values.checked = next;
  if ('selected' in values && (typeof next === 'number' || typeof next === 'string') && typeof next === typeof values.selected) values.selected = next;
  if (typeof next === 'number' && 'position' in values) values.position = next;
  if (typeof next === 'boolean' && 'expanded' in values) values.expanded = next;
  if (typeof next === 'boolean' && 'open' in values) values.open = next;
  sync();
});
sync();
one('#reset').onclick = () => { Object.assign(values, defaults); view.update(values); sync(); };
one('[data-tool="0"]').onclick = () => { view.destroy(); view = mount(host, values); };
const grounds = ['plain', 'dots', 'warm'];
one('[data-tool="1"]').onclick = () => {
  stage.dataset.ground = grounds[(grounds.indexOf(stage.dataset.ground || 'plain') + 1) % grounds.length];
};
one('[data-tool="2"]').onclick = () => {
  stage.dataset.theme = (stage.dataset.theme ?? document.documentElement.dataset.theme) === 'dark' ? 'light' : 'dark';
};
const full = one('[data-tool="3"]');
full.onclick = async () => {
  if (document.fullscreenElement) await document.exitFullscreen();
  else if (stage.requestFullscreen) {
    try { await stage.requestFullscreen(); } catch { stage.classList.toggle('expanded'); }
  } else stage.classList.toggle('expanded');
};
document.addEventListener('keydown', e => { if (e.key === 'Escape') stage.classList.remove('expanded'); });

const drawer = one<HTMLDialogElement>('aside dialog');
const browse = one('.browse');
const links = one('#directory');
browse.onclick = () => { drawer.append(links); drawer.showModal(); browse.setAttribute('aria-expanded', 'true'); };
drawer.onclose = () => { drawer.before(links); browse.setAttribute('aria-expanded', 'false'); browse.focus(); };
one('.dismiss').onclick = () => drawer.close();
drawer.onclick = e => { if (e.clientX > drawer.getBoundingClientRect().right) drawer.close(); };
matchMedia('(min-width: 901px)').onchange = e => { if (e.matches) drawer.close(); };

let coming: Promise<boolean> | undefined;
/** Brings the code of every language, once, and says whether it is there. */
function source() {
  return coming ??= fetch('/components/' + slug + '/code/').then(async answer => {
    if (!answer.ok) throw new Error(answer.statusText);
    code.innerHTML = await answer.text();
    for (const button of all('[data-language]')) button.onclick = () => language(button.dataset.language!);
    for (const link of all('[data-core]')) link.onclick = () => { language('TypeScript'); one('[data-language=TypeScript]').focus(); };
    for (const button of code.querySelectorAll<HTMLElement>('[data-copy]')) button.onclick = () => copy(button);
    folds();
    language(lang);
    fill();
    return true;
  }).catch(() => { coming = undefined; tell('The code did not load. Try again.'); return false; });
}
// Whoever comes near is about to ask for it.
for (const near of [toolbar, one('.setup')]) for (const sign of ['pointerenter', 'focusin']) near.addEventListener(sign, source, { once: true });

function folds() {
  for (const button of all('[data-expand]')) {
    const snippet = button.previousElementSibling!;
    const pre = snippet.querySelector('pre')!;
    const refresh = () => {
      if (!pre.clientHeight) return;
      snippet.classList.toggle('at-end', pre.scrollHeight - pre.scrollTop <= pre.clientHeight + 2);
      button.hidden = pre.scrollHeight <= 520;
    };
    pre.onscroll = refresh;
    new ResizeObserver(refresh).observe(pre);
    button.onclick = () => {
      const opening = button.getAttribute('aria-expanded') !== 'true';
      button.setAttribute('aria-expanded', String(opening));
      button.firstChild!.textContent = opening ? 'Show less' : 'Show more';
      if (!opening) button.closest('.listing')!.scrollIntoView({ block: 'nearest' });
    };
  }
}

function markdown() {
  const lines = ['# ' + component.name, component.description, '## Usage', one('#manual p').textContent!, '## Options'];
  for (const [key, field] of Object.entries(fields)) lines.push('- ' + key + ' = ' + (field.data ?? JSON.stringify(values[key])) + ' — ' + field.help);
  const listings = all('[data-source="' + lang + '"] .listing');
  if (['React', 'Vue', 'Svelte'].includes(lang)) listings.push(...all('[data-source=TypeScript] [data-usage=false]'));
  for (const block of listings) {
    lines.push('## ' + block.querySelector('.filename')!.firstChild!.textContent, '````', block.querySelector('code')!.textContent!, '````');
  }
  return lines.join('\n\n');
}
let timer: number;
function tell(what: string) {
  const notice = one('.notice');
  notice.textContent = what;
  notice.hidden = false;
  clearTimeout(timer);
  timer = window.setTimeout(() => { notice.hidden = true; }, 1800);
}
async function copy(button: HTMLElement) {
  const what = button.dataset.copy;
  if (what === 'ai' && !await source()) return;
  const text = what === 'ai' ? markdown() : what === 'command' ? command.textContent! : button.closest('.listing')!.querySelector('code')!.textContent!;
  try { await navigator.clipboard.writeText(text); tell('Copied'); }
  catch { tell('Clipboard access denied'); }
}
for (const button of all('[data-copy]')) button.onclick = () => copy(button);
