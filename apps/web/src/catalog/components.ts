import { defaults as notch } from './core/notch-core.ts';
import { defaults as press } from './core/press-button-core.ts';
import { defaults as tabs } from './core/tabs-core.ts';
import { defaults as menu } from './core/menu-core.ts';
import { defaults as silk } from './core/silk-background-core.ts';
import { defaults as shimmer } from './core/shimmer-text-core.ts';
import { defaults as live } from './core/live-code-core.ts';
import { defaults as steps } from './core/agent-steps-core.ts';
import { defaults as toggle } from './core/switch-core.ts';
import { defaults as matrix, states } from './core/matrix-core.ts';
import { defaults as words } from './core/streaming-text-core.ts';
import { defaults as wave } from './core/voice-wave-core.ts';
import { defaults as prompt } from './core/prompt-input-core.ts';
import { defaults as reader } from './core/pdf-reader-core.ts';
import { defaults as tasks } from './core/task-list-core.ts';
import { defaults as compare } from './core/compare-core.ts';
import { defaults as chart } from './core/dither-chart-core.ts';
import { defaults as dock } from './core/agent-dock-core.ts';
import { defaults as languages } from './core/language-bar-core.ts';
import type { Values } from './choices.ts';

export const categories = ['Backgrounds', 'Text', 'Controls', 'Motion', 'Surfaces'];
export type Field = { label: string; help: string; min?: number; max?: number; step?: number; unit?: string; color?: boolean;
  /** Several lines of text, or data that is only given in code, with the name of its type. */
  long?: boolean; data?: string;
  /** The only values it takes. */
  choices?: string[] };
/** `needs`: the cores it is made of, each one after the ones it needs itself. `card`: what changes in the small preview. `shows`: what
 * the pointer of the catalog presses, one after the other. `again`: in how many milliseconds one that plays by itself begins again. */
type More = { needs?: string[]; card?: Values; shows?: string[]; again?: number; desktop?: string };
function component<T extends Values>(slug: string, name: string, type: string, description: string,
  accessibility: string, performance: string, defaults: T, fields: Record<keyof T, Field>, more: More = {}) {
  const symbol = slug.split('-').map(s => s[0].toUpperCase() + s.slice(1)).join('');
  return { slug, symbol, name, type, description, accessibility, performance, defaults, fields, needs: [], ...more };
}

const motion = { label: 'Motion', help: 'Play unless reduced motion is on.' };
const radius = (max: number) => ({ label: 'Corners', help: 'Corner radius in pixels.', min: 0, max, unit: 'px' });
const duration = (max = 700) => ({ label: 'Duration', help: 'Transition time in milliseconds.', min: 0, max, step: 10, unit: 'ms' });

const speed = { label: 'Speed', help: 'Playback rate of the motion.', min: 0.25, max: 3, step: 0.05, unit: '×' };

const choices = {
  first: { label: 'First', help: 'First option label.' },
  second: { label: 'Second', help: 'Second option label.' },
  third: { label: 'Third', help: 'Third option label.' },
  selected: { label: 'Selection', help: 'Selected index, starting at zero.', min: 0, max: 2 },
  radius: radius(22), duration: duration(600),
};

export const components = [
  component('silk-background', 'Silk background', 'Backgrounds',
    'Light moves through folds of silk behind a title or a welcome screen.',
    'Decorative only. Keep text on a solid surface above it.', 'The canvas stops outside the viewport and when the tab is hidden.', silk, {
      speed: { label: 'Speed', help: 'Playback rate.', min: 0, max: 2, step: 0.05, unit: '×' },
      grain: { label: 'Grain', help: 'Strength of the paper texture.', min: 0, max: 100, unit: '%' },
      hue: { label: 'Hue', help: 'Rotate the palette.', min: -180, max: 180, unit: '°' },
      radius: radius(80), motion,
    }, { desktop: 'The desktop app uses scenery/splash_silk.rs, splash_silk.wgsl and cloth.rs with its GPU worker in scenery/press.rs.' }),
  component('shimmer-text', 'Shimmer text', 'Text',
    'A sweep of light marks work in progress without changing the words.',
    'The text stays readable when motion is off.', 'Only the highlight moves while visible.', shimmer, {
      text: { label: 'Text', help: 'Words to display.' },
      size: { label: 'Size', help: 'Font size in pixels.', min: 12, max: 60, unit: 'px' },
      duration: { ...duration(5000), min: 600, help: 'Time for one sweep.' },
      width: { label: 'Width', help: 'Width of the highlight.', min: 10, max: 80, unit: '%' },
      dim: { label: 'Dim', help: 'How visible the words are away from the light.', min: 25, max: 80, unit: '%' }, motion,
    }),
  component('streaming-text', 'Streaming text', 'Text',
    'Words of an answer come out one by one, out of focus, and settle in their place.',
    'The region is marked as busy until the last word.', 'A settled word is plain text again.', words, {
      text: { label: 'Text', help: 'All of it so far. A longer one goes on from there.', long: true },
      size: { label: 'Size', help: 'Font size in pixels.', min: 12, max: 36, unit: 'px' }, speed,
      duration: { ...duration(1200), help: 'Time a word takes to settle.' },
      blur: { label: 'Blur', help: 'How far out of focus a word comes.', min: 0, max: 12, step: 0.5, unit: 'px' },
      rise: { label: 'Rise', help: 'How far below a word comes from.', min: 0, max: 16, unit: 'px' }, motion,
    }, { needs: ['motion'], card: { size: 15 }, again: 5200, desktop: 'The desktop app draws them letter by letter in apps/desktop/src/speech: reveal.rs and words.rs.' }),
  component('switch', 'Switch', 'Controls',
    'Turn a setting on or off with a sliding thumb.',
    'Tab to focus. Press Space or Enter to toggle.', 'The thumb rests between changes.', toggle, {
      label: { label: 'Label', help: 'Name of the setting.' },
      checked: { label: 'On', help: 'Current switch state.' },
      color: { label: 'Track', help: 'Track color when on.', color: true },
      scale: { label: 'Scale', help: 'Size of the switch.', min: 0.8, max: 1.6, step: 0.05, unit: '×' },
      radius: radius(24), duration: duration(),
      bounce: { label: 'Bounce', help: 'How far the thumb overshoots.', min: 0, max: 60, unit: '%' },
    }, { shows: ['button > span'] }),
  component('tabs', 'Tabs', 'Controls',
    'Move between related views with a sliding selection.',
    'Use the arrow keys to change tabs.', 'Only the selection moves between views.', tabs, choices, { shows: ['[role=tab]:nth-of-type(2)', '[role=tab]:nth-of-type(3)', '[role=tab]:nth-of-type(1)'] }),
  component('menu', 'Menu', 'Controls',
    'Pick one option from a compact popover.',
    'Use the arrow keys to navigate and Escape to close.', 'The menu rests between interactions.', menu, choices, { shows: ['button', '[role=menuitemradio]:nth-of-type(2)', 'button', '[role=menuitemradio]:nth-of-type(1)'] }),
  component('prompt-input', 'Prompt input', 'Controls',
    'Type “make deep research” to fill the field with water. Try “happy new year”, “no mistakes” or “movie night”, then send.',
    'Tab takes the suggestion, Escape puts it away, Enter sends and Shift Enter adds a line.', 'The water settles when idle. With reduced motion, scenes stay still.', prompt, {
      placeholder: { label: 'Placeholder', help: 'Shown while there is nothing written.' },
      suggestion: { label: 'Suggestion', help: 'A prompt offered while the field is empty.' },
      value: { label: 'Text', help: 'Changing it writes it in the field.' },
      model: { label: 'Model', help: 'Name beside the send button.' },
      working: { label: 'Working', help: 'With nothing written, the button stops the task.' },
      color: { label: 'Send', help: 'Color of the button once there is something to send.', color: true },
      radius: { ...radius(28), min: 8 }, duration: duration(600), motion,
    }, { needs: ['motion', 'voice-wave', 'prompt-scene'], shows: ['[data-part=accept]', '[data-part=send]'],
      desktop: 'The desktop field is part of the app’s window: room/field.rs and typing/scene.rs in apps/desktop/src.' }),
  component('agent-dock', 'Agent dock', 'Controls',
    'Move along the left edge to see who is working, read their status and switch between agents or groups.',
    'Use Up and Down to move, Enter to select and Escape to close the label.', 'The dock pauses off screen and respects reduced motion.', dock, {
      agents: { label: 'Agents', help: 'Names, portraits, activity and unread replies.', data: 'Agent[]' },
      groups: { label: 'Groups', help: 'Name and member IDs for each group.', data: 'Group[]' },
      selected: { label: 'Selected', help: 'ID of the open agent or group. Selections emit a change event.' },
      size: { label: 'Tile size', help: 'Size of each tile at rest.', min: 20, max: 36, unit: 'px' },
      magnify: { label: 'Magnification', help: 'Size under the pointer relative to the resting size.', min: 1, max: 2.5, step: .1, unit: '×' },
      height: { label: 'Height', help: 'Space available to the dock.', min: 200, max: 720, step: 10, unit: 'px' },
      narrow: { label: 'Narrow', help: 'Collapse the dock to marks until focused or approached.' },
      color: { label: 'Unread', help: 'Color of the unread indicator.', color: true }, motion,
    }, { needs: ['motion'], card: { height: 228, agents: dock.agents.filter(a => a.id !== 'otto' && a.id !== 'wren'), groups: dock.groups.slice(0, 1) },
      shows: ['[data-id=mira]', '[data-id=juno]', '[data-id=pico]'],
      desktop: 'The desktop sidebar folds into this dock in apps/desktop/src/crew/dock.rs.' }),
  component('agent-steps', 'Agent steps', 'Motion',
    'Follow an agent as it thinks, searches, edits and runs, then fold it all into one line.',
    'A status message tells each step. Press Enter on the line to open the list.', 'Everything rests once the work is over.', steps, {
      steps: { label: 'Steps', help: 'The work so far. Add new steps at the end.', data: 'Step[]' },
      working: { label: 'Working', help: 'More steps are to come, so it stays open.' },
      pace: { label: 'Pace', help: 'Time each step stays in front.', min: 300, max: 3000, step: 50, unit: 'ms' },
      speed: { label: 'Speed', help: 'Playback rate of the motion.', min: 0.25, max: 2, step: 0.05, unit: '×' },
      rows: { label: 'Rows', help: 'Steps in sight while it works.', min: 1, max: 4 },
      lines: { label: 'Lines', help: 'Lines of code in sight.', min: 5, max: 11 },
      color: { label: 'Light', help: 'Color of the reading light and the pen.', color: true },
      radius: radius(20), motion,
    }, { needs: ['motion', 'matrix', 'live-code', 'shimmer-text'], again: 3200, card: { rows: 2, lines: 6, pace: 1100 }, shows: ['[aria-controls]'],
      desktop: 'The desktop app draws them in apps/desktop/src/speech: steps.rs, belt.rs, belt/, rows.rs, swap.rs and matrix.rs. Its code window is LiveCode, which has its own native example.' }),
  component('matrix', 'Matrix', 'Motion',
    'Twenty-five dots say what an agent is at, and change from one form into the next.',
    'The name of the state is always beside the dots.', 'Drawing stops outside the viewport.', matrix, {
      state: { label: 'State', help: 'One of the eight states, or all of them.', choices: ['all', ...states] },
      label: { label: 'Label', help: 'Words beside a single state. Empty says its name.' },
      size: { label: 'Size', help: 'Side of the matrix.', min: 10, max: 96, step: 0.5, unit: 'px' },
      duration: { ...duration(5000), min: 600, help: 'Time the gradient takes to cross it.' },
      dot: { label: 'Dots', help: 'Size of each dot in its place.', min: 30, max: 100, unit: '%' },
      round: { label: 'Roundness', help: 'From squares to circles.', min: 0, max: 100, unit: '%' }, motion,
    }, { needs: ['motion'], card: { size: 32 }, desktop: 'The desktop app draws it in apps/desktop/src/speech/matrix.rs, from the state of its own turns.' }),
  component('voice-wave', 'Voice wave', 'Motion',
    'Bars travel as somebody speaks, and rest as dots in silence.',
    'Decorative only. Say beside it that it is listening.', 'It stops once the last bar has gone by.', wave, {
      level: { label: 'Level', help: 'How loud it is now, when the sample voice is off.', min: 0, max: 100, unit: '%' },
      sample: { label: 'Sample voice', help: 'Play a made up voice instead of the level.' },
      height: { label: 'Height', help: 'Height of the loudest bar.', min: 16, max: 120, unit: 'px' },
      bar: { label: 'Bar', help: 'Width of each bar.', min: 1, max: 8, unit: 'px' },
      gap: { label: 'Gap', help: 'Space between bars.', min: 1, max: 8, unit: 'px' },
      speed: { label: 'Speed', help: 'How fast the bars travel.', min: 40, max: 300, step: 5, unit: 'px/s' },
      radius: radius(8), motion,
    }, { needs: ['motion'], card: { height: 48 }, desktop: 'The desktop app draws it in apps/desktop/src/typing/voice.rs, from the microphone.' }),
  component('live-code', 'Live code', 'Motion',
    'A file scrolls under a reading light, stops where it changes and is rewritten letter by letter.',
    'The change has a text label. The letters are not announced.', 'Drawing stops after the last letter.', live, {
      filename: { label: 'File', help: 'Name above the code.' },
      source: { label: 'Source', help: 'The file before the change.', long: true },
      before: { label: 'Replace', help: 'Text to replace, as it is in the source.', long: true },
      after: { label: 'With', help: 'Text that takes its place.', long: true },
      reading: { label: 'Reading', help: 'Time spent reading before the change.', min: 0, max: 4000, step: 100, unit: 'ms' },
      speed: { label: 'Speed', help: 'Playback rate.', min: 0.25, max: 2, step: 0.05, unit: '×' },
      lines: { label: 'Lines', help: 'Lines in sight.', min: 5, max: 14 },
      color: { label: 'Light', help: 'Color of the reading light and the pen.', color: true },
      radius: radius(32), motion,
    }, {
      needs: ['motion'], again: 5600,
      // A change that fits whole in the card.
      card: {
        lines: 9,
        before: '    try {\n      await run(job);\n    } catch {\n      failed.push(job);\n    }',
        after: '    // One failure does not stop the rest.\n    await run(job).catch(() => failed.push(job));',
      },
      shows: ['figure'],
    }),
  component('notch', 'Notch', 'Surfaces',
    'Expand a compact status bar to check a task’s progress.',
    'Press Enter or Space to toggle details.', 'The surface moves only when the state changes.', notch, {
      label: { label: 'Task', help: 'Task name.' },
      expanded: { label: 'Expanded', help: 'Show task details.' },
      progress: { label: 'Progress', help: 'Share of the task completed.', min: 0, max: 100, unit: '%' },
      radius: radius(32), duration: duration(600),
    }, { shows: ['button'], desktop: 'The desktop notch needs apps/desktop/src/notch.rs, notch/ and the app’s window and task state.' }),
  component('pdf-reader', 'PDF reader', 'Surfaces',
    'A light reads each page, finds the words it was asked for and marks the passage it cites.',
    'Pages scroll with the keyboard. Moving them by hand stops the page from following the light.', 'Only the page being read is drawn.', reader, {
      name: { label: 'File', help: 'Name above the pages.' },
      pages: { label: 'Pages', help: 'Text or a picture of each page.', data: 'Page[]' },
      find: { label: 'Find', help: 'Words to look for. Empty reads every page.' },
      cite: { label: 'Cite', help: 'Passage marked at the end, as it is in the text.' },
      reading: { label: 'Keep reading', help: 'Stay on the last page until this is off.' }, speed,
      color: { label: 'Light', help: 'Color of the light and of the quote.', color: true },
      height: { label: 'Height', help: 'Height of the reader.', min: 160, max: 720, step: 10, unit: 'px' },
      radius: radius(28), motion,
    }, { needs: ['motion'], card: { height: 204, radius: 12 }, again: 15000, desktop: 'The desktop app draws it over real PDF files in apps/desktop/src/outputs: reading.rs and paper.rs.' }),
  component('task-list', 'Task list', 'Surfaces',
    'Fold a plan into the step at work, or open it to follow each one.',
    'Press Enter or Space to open and close the list.', 'Only the mark of the step at work turns.', tasks, {
      tasks: { label: 'Tasks', help: 'Steps of the plan, with their time.', data: 'Task[]' },
      done: { label: 'Done', help: 'How many steps are finished.', min: 0, max: 5 },
      open: { label: 'Open', help: 'Show every step.' },
      color: { label: 'Progress', help: 'Color of the step at work.', color: true },
      radius: radius(28), duration: duration(800), motion,
    }, { shows: ['button'], needs: ['motion'], desktop: 'The desktop list is docked to the app’s field in apps/desktop/src/typing/tasks.rs.' }),
  component('compare', 'Compare', 'Surfaces',
    'Drag a line to uncover one version of a picture or the other.',
    'A slider with a name. Use the arrow keys, Home and End.', 'Nothing runs once the line has settled.', compare, {
      before: { label: 'Before', help: 'Address of the older picture.', long: true },
      after: { label: 'After', help: 'Address of the newer picture.', long: true },
      first: { label: 'First name', help: 'Name of the older picture.' }, second: { label: 'Second name', help: 'Name of the newer picture.' },
      position: { label: 'Position', help: 'Where the line is.', min: 0, max: 100, unit: '%' },
      ratio: { label: 'Ratio', help: 'Width for each unit of height.', min: 0.4, max: 3, step: 0.05 },
      radius: radius(40), duration: duration(900), motion,
    }, { needs: ['motion'], shows: ['[data-part=first]', '[data-part=second]'], desktop: 'The desktop app compares versions in apps/desktop/src/outputs/weigh.rs.' }),
  component('language-bar', 'Language bar', 'Surfaces',
    'See how much of a project is written in each language. Point at a segment or tap an icon for its name.',
    'Use the arrow keys to move between languages and Escape to dismiss the name.', 'The bar rests once the shares settle.', languages, {
      languages: { label: 'Languages', help: 'Name and size of each language, with an optional icon and color.', data: 'Language[]' },
      label: { label: 'Label', help: 'Accessible name of the bar.' },
      others: { label: 'Others', help: 'Label for smaller languages grouped together.' },
      named: { label: 'Languages shown', help: 'How many to show before grouping the rest.', min: 1, max: 12 },
      least: { label: 'Minimum share', help: 'Group languages below this share.', min: 0, max: 10, step: .5, unit: '%' },
      height: { label: 'Height', help: 'Height of the bar.', min: 2, max: 24, unit: 'px' },
      gap: { label: 'Gap', help: 'Space between segments.', min: 0, max: 8, unit: 'px' },
      size: { label: 'Type size', help: 'Size of the percentages.', min: 11, max: 20, unit: 'px' },
      radius: radius(12), duration: duration(1200), motion,
    }, { needs: ['motion'], shows: ['[data-language="1"]', '[data-language="2"]', '[data-language="3"]'],
      desktop: 'The file explorer draws the bar in apps/desktop/src/explorer/languages.rs.' }),
  component('dither-chart', 'Dither chart', 'Surfaces',
    'Bars of ordered dots, dense where the figure is and loose towards the base.',
    'The figures are read out as one description.', 'It rests once the bars have grown.', chart, {
      title: { label: 'Title', help: 'Name above the bars.' },
      data: { label: 'Data', help: 'Name and figure of each bar.', data: 'Bar[]' },
      unit: { label: 'Unit', help: 'Goes after each figure.' },
      color: { label: 'Bars', help: 'Color of the bars.', color: true },
      height: { label: 'Height', help: 'Height of the tallest bar.', min: 100, max: 320, step: 10, unit: 'px' },
      cell: { label: 'Grain', help: 'Room of each dot.', min: 2, max: 8, unit: 'px' },
      dot: { label: 'Dots', help: 'Size of each dot in its room.', min: 20, max: 100, unit: '%' },
      radius: radius(12), duration: duration(2000), motion,
    }, { needs: ['motion'], card: { height: 116 }, shows: ['[data-bar="4"]', '[data-bar="2"]', '[data-bar="5"]'], desktop: 'The desktop app draws its charts by hand in apps/desktop/src/cards: chart.rs and grain.rs.' }),
  component('press-button', 'Press button', 'Motion',
    'Give an action a tactile response as it is pressed.',
    'Activate with Enter or Space.', 'The button settles after release.', press, {
      label: { label: 'Label', help: 'Action to perform.' },
      radius: radius(28), duration: duration(500),
      depth: { label: 'Depth', help: 'How much the button shrinks.', min: 0, max: 18, unit: '%' },
      scale: { label: 'Scale', help: 'Size relative to the base button.', min: 0.8, max: 1.4, step: 0.05, unit: '×' },
    }, { shows: ['button'] }),
];
export type Component = typeof components[number];
