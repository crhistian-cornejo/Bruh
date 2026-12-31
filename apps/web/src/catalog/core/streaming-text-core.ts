// The web twin of the words of an answer in Bruh (speech/{reveal,words}.rs): they come out one by one, whatever the size of the pieces
// that arrive, and each one comes out of focus and a little low, and settles.
import { beat, make, within } from './motion-core';

export type Options = {
  /** All of it so far. Call `update` with a longer one as it arrives: what was read stays. */
  text: string;
  /** 12 to 36px. */
  size: number;
  /** 0.25 to 3; 1 is the pace of the app. */
  speed: number;
  /** 0 to 1200ms that a word takes to settle. */
  duration: number;
  /** 0 to 12px out of focus as it comes. */
  blur: number;
  /** 0 to 16px it comes from below. */
  rise: number;
  motion: boolean;
};
export const defaults: Options = {
  text: 'The queue now runs four jobs at a time. If one of them fails, the others go on, and it is told at the end.\n\nI ran the tests: all 42 pass.',
  size: 18, speed: 1, duration: 420, blur: 3, rise: 3, motion: true,
};

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    text: next.text ?? kept.text, size: within(next.size, 12, 36, kept.size), speed: within(next.speed, 0.25, 3, kept.speed),
    duration: within(next.duration, 0, 1200, kept.duration), blur: within(next.blur, 0, 12, kept.blur), rise: within(next.rise, 0, 16, kept.rise),
    motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), shown = '', wait = 0;
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const root = make('div', '');
  host.append(root);
  const still = () => !options.motion || less.matches;

  /** The next word with the space before it. With much still to come, several at a time. */
  function next() {
    const rest = options.text.slice(shown.length), many = Math.max(1, Math.ceil(rest.length / 320));
    return rest.match(new RegExp(`^(?:\\s*\\S+){1,${many}}`))?.[0] ?? rest;
  }
  function put(word: string, moves: boolean) {
    shown += word;
    if (!moves) { root.append(word); return; }
    const lead = word.match(/^\s*/)![0], span = make('span', 'display:inline-block;white-space:pre-wrap', word.slice(lead.length));
    root.append(lead, span);
    const come = span.animate(
      { opacity: [0, 1], filter: [`blur(${options.blur}px)`, 'blur(0)'], transform: [`translateY(${options.rise}px)`, 'none'] },
      { duration: options.duration, easing: 'cubic-bezier(0, 0, .58, 1)' });
    // Settled, it is plain text again and nothing is left of it.
    come.onfinish = () => { if (span.isConnected) { span.replaceWith(...span.childNodes); root.normalize(); } };
  }
  /** What a word takes to be said is by its letters, and a little more where the sentence rests. */
  function delay(word: string) {
    const last = word.at(-1)!;
    return Math.min(90, Math.max(18, word.length * 9)) + ('.!?\n'.includes(last) ? 34 : ',;:'.includes(last) ? 12 : 0);
  }
  function tick(dt: number) {
    if (still()) { if (shown !== options.text) put(options.text.slice(shown.length), false); }
    else {
      wait -= dt * 1000 * options.speed;
      // Hidden for a while, it goes on from where it was instead of running.
      if (wait < -400) wait = 0;
      while (wait <= 0 && shown.length < options.text.length) { const word = next(); put(word, true); wait += delay(word); }
    }
    const busy = shown.length < options.text.length;
    root.setAttribute('aria-busy', String(busy));
    return busy;
  }
  const loop = beat(root, tick);
  function look() {
    root.style.cssText = `all:unset;box-sizing:border-box;display:block;width:min(100%, 34em);padding:0 20px;text-align:start;white-space:pre-wrap;overflow-wrap:break-word;font-size:${options.size}px;line-height:1.55;letter-spacing:normal`;
    // A model can revise what it said: the part already read that is still true stays.
    if (!options.text.startsWith(shown)) {
      let same = 0;
      while (same < shown.length && shown[same] === options.text[same]) same++;
      shown = options.text.slice(0, same);
      root.replaceChildren(shown);
    }
    loop.wake();
  }
  look();
  return {
    update(change: Partial<Options>) { options = merge(options, change); look(); },
    destroy() { loop.drop(); root.remove(); },
  };
}
