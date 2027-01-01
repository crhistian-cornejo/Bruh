// The web twin of the field of the chat in Bruh (room/field.rs, typing/{send,prompts,voice}.rs): it grows with what is written, offers
// a prompt that Tab takes, its arrow flies off as it is sent and turns into the stop while there is work, and it listens.
// It tells what happens with events of its host: `send` (with the text), `stop`, `attach` and `dictate` (with whether it listens).
import { glyph, ink, make, within } from './motion-core';
import { scenes } from './prompt-scene-core';
import { mount as voice } from './voice-wave-core';

export type Options = {
  placeholder: string;
  /** Offered while it is empty. Tab or a click writes it, and Escape puts it away. */
  suggestion: string;
  /** Changing it writes it in the field. */
  value: string;
  /** Beside the send button. Empty shows nothing. */
  model: string;
  /** There is a task at work: with nothing written, the button stops it. */
  working: boolean;
  /** The send button once there is something to send. */
  color: string;
  /** 8 to 28px. */
  radius: number;
  /** 0 to 600ms that the field takes to grow. */
  duration: number;
  motion: boolean;
};
export const defaults: Options = {
  placeholder: 'Ask for anything', suggestion: 'Make deep research', value: '', model: 'Opus 5.6', working: false,
  color: '#7c5cf0', radius: 22, duration: 200, motion: true,
};
const LINE = 21, MOST = 6, UP = 'cubic-bezier(.22, 1, .36, 1)', SPRING = 'cubic-bezier(.3, 1.5, .5, 1)';
const ARROW = 'M8 13V3.2M3.8 7.2 8 3l4.2 4.2', MIC = 'M8 9.8A2.3 2.3 0 0 0 10.3 7.5V4.3a2.3 2.3 0 0 0-4.6 0V7.5A2.3 2.3 0 0 0 8 9.8ZM3.6 7.6a4.4 4.4 0 0 0 8.8 0M8 12v2';
const PLUS = 'M8 3v10M3 8h10', CROSS = 'M4 4l8 8M12 4l-8 8', CHECK = 'M3 8.5 6.5 12 13 4.5';

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    placeholder: next.placeholder ?? kept.placeholder, suggestion: next.suggestion ?? kept.suggestion, value: next.value ?? kept.value, model: next.model ?? kept.model,
    working: next.working ?? kept.working, color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color,
    radius: within(next.radius, 8, 28, kept.radius), duration: within(next.duration, 0, 600, kept.duration), motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), dismissed = false, high = 0, listening: ReturnType<typeof voice> | null = null;
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const still = () => !options.motion || less.matches;
  const tell = (name: string, detail?: unknown) => root.dispatchEvent(new CustomEvent(name, { bubbles: true, composed: true, detail }));

  function round(part: string, label: string, path: string) {
    const b = make('button', '', glyph(path, 18)) as HTMLButtonElement;
    b.type = 'button';
    b.dataset.part = part;
    b.setAttribute('aria-label', label);
    b.style.cssText = `all:unset;box-sizing:border-box;position:relative;display:grid;place-items:center;flex:none;width:32px;height:32px;border-radius:50%;cursor:pointer;-webkit-tap-highlight-color:transparent;transition:background .15s,color .2s,scale .3s ${SPRING}`;
    const light = (n: number) => { if (b !== send) b.style.background = n ? ink(n) : 'transparent'; };
    b.onpointerenter = () => light(12);
    b.onpointerleave = b.onpointerup = b.onpointercancel = () => { light(0); b.style.scale = lit(b); };
    b.onpointerdown = () => { light(20); if (!still()) b.style.scale = '.9'; };
    ring(b);
    return b;
  }
  const lit = (b: HTMLElement) => (b === send && !b.dataset.ready && !still() ? '.9' : '1');
  function ring(b: HTMLElement) {
    b.addEventListener('focus', () => { b.style.outline = b.matches(':focus-visible') ? '2px solid currentColor' : 'none'; b.style.outlineOffset = '1px'; });
    b.addEventListener('blur', () => { b.style.outline = 'none'; });
  }

  let send: HTMLButtonElement;
  const area = document.createElement('textarea');
  area.rows = 1;
  area.style.cssText = `all:unset;box-sizing:border-box;display:block;width:100%;padding:4px;font-size:15px;line-height:${LINE}px;letter-spacing:normal;white-space:pre-wrap;overflow-wrap:break-word;overflow-y:auto;scrollbar-width:none;text-align:start;cursor:text`;
  const tab = make('button', `flex:none;height:20px;padding:0 6px;border:1px solid ${ink(12)};border-radius:6px;background:${ink(6)};font-size:10.5px;line-height:18px;font-weight:500;cursor:pointer;pointer-events:auto`, '⇥ Tab') as HTMLButtonElement;
  tab.type = 'button';
  tab.dataset.part = 'accept';
  ring(tab);
  const offer = make('span', 'min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap');
  const ghost = make('div', `position:absolute;inset:0;display:flex;align-items:center;gap:8px;padding:0 4px;font-size:15px;line-height:${LINE}px;letter-spacing:normal;color:${ink(66)};pointer-events:none`, offer, tab);
  const field = make('div', 'display:block;position:relative;overflow:hidden', area, ghost);
  const plus = round('attach', 'Attach', PLUS), mic = round('dictate', 'Dictate', MIC);
  send = round('send', 'Send', ARROW);
  const arrow = send.firstElementChild as SVGElement, stop = make('span', 'position:absolute;width:11px;height:11px;border-radius:3px;background:currentColor');
  send.append(stop);
  const model = make('span', `min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px;font-weight:500;color:${ink(66)};padding:0 4px`);
  const tools = make('div', 'display:flex;align-items:center;gap:5px', plus, make('span', 'flex:1'), model, mic, send);
  const wave = make('div', 'flex:1;min-width:0;display:grid;place-items:center'), drop = round('discard', 'Discard', CROSS), keep = round('keep', 'Done', CHECK);
  const hears = make('div', 'display:none;align-items:center;gap:7px;height:66px', drop, wave, keep);
  const root = make('div', '', field, tools, hears);
  host.append(root);
  const scene = scenes(root, still);
  tools.style.position = hears.style.position = 'relative';
  let near = false, focused = false;

  const offers = () => !area.value && !dismissed && !!options.suggestion && !options.working;
  /** As tall as what is written, with a last line whole. */
  function grow() {
    const was = field.getBoundingClientRect().height;
    area.style.height = 'auto';
    const next = Math.min(area.scrollHeight, LINE * MOST + 8);
    area.style.height = `${next}px`;
    if (next === high) return;
    high = next;
    field.style.height = `${next}px`;
    if (was && !still() && options.duration) field.animate({ height: [`${was}px`, `${next}px`] }, { duration: options.duration, easing: UP });
  }
  function look() {
    const full = !!area.value.trim(), stops = options.working && !full, on = full || stops, fast = still() ? '0s' : '.22s';
    root.style.cssText = `all:unset;box-sizing:border-box;position:relative;display:flex;flex-direction:column;gap:5px;width:min(560px, 100% - 32px);padding:7px;border-radius:${options.radius}px;text-align:start;`
      + `color:light-dark(#1b1b1b, #ececec);background:light-dark(#fff, #202122);border:1px solid ${full ? `color-mix(in srgb, ${options.color} 60%, transparent)` : ink(near || focused ? 20 : 10)};box-shadow:0 10px 30px -18px #0006;transition:border-color .3s`;
    area.setAttribute('aria-label', options.placeholder || 'Message');
    const seen = !area.value;
    offer.textContent = offers() ? options.suggestion : options.placeholder;
    tab.style.display = offers() ? 'block' : 'none';
    ghost.style.opacity = seen ? '1' : '0';
    ghost.style.visibility = seen ? 'visible' : 'hidden';
    ghost.style.transition = seen && !still() ? 'opacity .22s' : 'none';
    tab.setAttribute('aria-label', `Use the suggestion: ${options.suggestion}`);
    model.textContent = options.model;
    send.setAttribute('aria-label', stops ? 'Stop' : 'Send');
    send.setAttribute('aria-disabled', String(!on));
    if (on) send.dataset.ready = 'true'; else delete send.dataset.ready;
    send.style.background = stops ? 'currentColor' : full ? options.color : ink(12);
    send.style.color = stops ? 'inherit' : full ? `light-dark(#fff, #fff)` : ink(60);
    send.style.scale = lit(send);
    // One picture goes as the other comes.
    for (const [e, there] of [[arrow, !stops], [stop, stops]] as const) { e.style.transition = `opacity ${fast}, scale ${fast}`; e.style.opacity = there ? '1' : '0'; e.style.scale = there ? '1' : '.6'; }
    stop.style.background = 'light-dark(#fff, #202122)';
    grow();
  }
  function write(text: string) {
    area.value = text;
    look();
    if (!listening) scene.observe(text);
  }
  function accept() {
    if (!offers()) return;
    write(options.suggestion);
    area.focus({ preventScroll: true });
    area.setSelectionRange(area.value.length, area.value.length);
  }
  function go() {
    const text = area.value.trim();
    if (!text) { if (options.working) tell('stop'); return; }
    // The arrow leaves by the top and another one takes its place from below.
    if (!still()) arrow.animate([
      { transform: 'none', opacity: 1, easing: 'cubic-bezier(.42, 0, 1, 1)' }, { transform: 'translateY(-20px)', opacity: 0, offset: 0.26 },
      { transform: 'translateY(18px)', opacity: 0, offset: 0.265, easing: SPRING }, { transform: 'none', opacity: 1 }], 490);
    send.style.overflow = 'hidden';
    dismissed = false;
    scene.send();
    write('');
    tell('send', text);
  }
  function listen(on: boolean) {
    if (on === !!listening) return;
    if (on) scene.clear(); else scene.observe(area.value);
    if (on) listening = voice(wave, { motion: options.motion }); else { listening!.destroy(); listening = null; }
    for (const e of [field, tools]) e.style.display = on ? 'none' : e === field ? 'block' : 'flex';
    hears.style.display = on ? 'flex' : 'none';
    if (!still()) (on ? hears : tools).animate({ opacity: [0, 1], transform: ['translateY(4px)', 'none'] }, { duration: 240, easing: UP });
    (on ? keep : area).focus({ preventScroll: true });
    if (!on) grow();
    tell('dictate', on);
  }

  area.oninput = e => {
    if (!(e instanceof InputEvent && e.isComposing)) scene.observe(area.value, e instanceof InputEvent && e.inputType === 'insertFromPaste');
    look();
  };
  area.addEventListener('compositionend', () => scene.observe(area.value));
  area.onfocus = () => { focused = true; look(); };
  area.onblur = () => { focused = false; look(); };
  area.onkeydown = (e) => {
    if (e.key === 'Tab' && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey && offers()) { e.preventDefault(); accept(); }
    else if (e.key === 'Escape' && offers()) { dismissed = true; look(); }
    // Enter while a word is being composed belongs to the keyboard of that language.
    else if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); go(); }
  };
  hears.onkeydown = (e) => { if (e.key === 'Escape') { e.stopPropagation(); listen(false); } };
  tab.onclick = accept;
  send.onclick = go;
  plus.onclick = () => tell('attach');
  mic.onclick = () => listen(true);
  drop.onclick = keep.onclick = () => listen(false);
  root.onpointerenter = () => { near = true; look(); };
  root.onpointerleave = () => { near = false; look(); };
  const sizes = new ResizeObserver(() => { if (field.clientWidth) { grow(); scene.resize(options.radius); } });
  sizes.observe(root);
  scene.resize(options.radius);
  write(options.value);

  return {
    update(next: Partial<Options>) {
      const was = options;
      options = merge(options, next);
      if (was.suggestion !== options.suggestion) dismissed = false;
      listening?.update({ motion: options.motion });
      if (was.radius !== options.radius || was.motion !== options.motion) scene.resize(options.radius);
      // What is being written stays, unless another text is given.
      if (was.value !== options.value) write(options.value); else look();
    },
    destroy() { scene.destroy(); listening?.destroy(); sizes.disconnect(); root.remove(); },
  };
}
