import { existsSync } from 'node:fs';
import { codeToHtml } from 'shiki';
import { items, read } from './registry';
import type { Component } from './components';

export function sources({ slug, symbol, defaults, fields, needs }: Component) {
  // Kept apart from the call, one of a few words needs `as const` to stay that word.
  const options = (indent = '', apart = false) => '{\n' + Object.keys(defaults).map(key =>
    indent + '  ' + key + ': __value_' + key + '__' + (apart && fields[key].choices ? ' as const' : '')).join(',\n') + '\n' + indent + '}';
  const host = 'document.getElementById("demo")';
  const native = 'gpui/' + slug + '.rs';
  const hasRust = existsSync('src/catalog/' + native);
  const adapter = (variant = '') => items.find(item => item.name === slug + variant)!.files[0].content;
  const tag = (ext: string) => `import ${symbol} from './${symbol}${ext}';`;
  const example = (code: string, lang: string, name: string) => ({ code, lang, name, usage: true });
  const file = (code: string, lang: string, name: string) => ({ code, lang, name, usage: false });
  return {
    React: [example(`${tag('')}

export default function ${symbol}Demo() {
  const options = ${options('  ', true)};
  return <${symbol} options={options} />;
}
`, 'tsx', symbol + 'Demo.tsx'), file(adapter(), 'tsx', symbol + '.tsx')],
    Vue: [example(`<script setup lang="ts">
${tag('.vue')}
const options = ${options('', true)};
</script>

<template><${symbol} :options="options" /></template>
`, 'vue', symbol + 'Demo.vue'), file(adapter('-vue'), 'vue', symbol + '.vue')],
    Svelte: [example(`<script lang="ts">
${tag('.svelte')}
const options = ${options('', true)};
</script>

<${symbol} {options} />
`, 'svelte', symbol + 'Demo.svelte'), file(adapter('-svelte'), 'svelte', symbol + '.svelte')],
    HTML: [
      file(adapter('-html'), 'html', slug + '.html'),
      example(`mount(${host}, ${options()});\n`, 'js', slug + '.html'),
    ],
    TypeScript: [example(`import { mount } from './${slug}-core';

const view = mount(${host}!, ${options()});
// Call view.destroy() when removing the host.
`, 'ts', slug + '-demo.ts'), ...[slug, ...needs].map(one => file(read('core/' + one + '-core.ts'), 'ts', one + '-core.ts'))],
    GPUI: hasRust ? [file(read(native), 'rust', 'src/main.rs'), example(read('gpui/Cargo.toml'), 'toml', 'Cargo.toml')] : [],
  };
}

export async function highlight(code: string, lang: string, usage: boolean) {
  const html = await codeToHtml(code, { lang, themes: { light: 'github-light', dark: 'github-dark' },
    colorReplacements: { 'github-light': { '#e36209': '#ad4600' }, 'github-dark': { '#6a737d': '#9aa5b1' } } });
  // The same few colours are in every word: as a class, a page weighs a third.
  const short = html.replace(/ style="color:#(\w+);--shiki-dark:#(\w+)"/g, ' class="k$1$2"');
  return usage ? short.replace(/__value_(\w+?)__/g, '<span data-value="$1"></span>') : short;
}

/** The rules of the classes that `highlight` left in some code. */
export const colours = (html: string) => [...new Set(html.match(/(?<=class=")k\w+(?=")/g))]
  .map(k => `.${k}{color:#${k.slice(1, 7)}}[data-theme=dark] .${k}{color:#${k.slice(7)}}`).join('');
