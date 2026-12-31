// GitHub reads actual files without running Astro. Generate the thin adapters
// beside the cores, and let both the site and the registry read those files.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { registerHooks } from 'node:module';
import ts from 'typescript';

// The cores import each other as a project does, with no extension. Node wants to be told.
registerHooks({ resolve: (name, from, next) => next(name.endsWith('-core') ? name + '.ts' : name, from) });
const { components } = await import('./components.ts');

const dir = new URL('./', import.meta.url);
mkdirSync(new URL('adapters/', dir), { recursive: true });
const read = path => readFileSync(new URL(path, dir), 'utf8');
const write = (path, value) => writeFileSync(new URL(path, dir), value);
const file = (path, target) => ({ path, type: 'registry:file', target: '~/' + target });

const core = slug => 'core/' + slug + '-core.ts';
const camel = slug => slug.replace(/-(.)/g, (_, c) => c.toUpperCase()) + 'Core';
/** A core as plain JavaScript. The ones it needs go before it, each in a room of its own. */
function script({ slug, needs }) {
  const plain = source => ts.transpileModule(source, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext, verbatimModuleSyntax: true },
  }).outputText;
  // What it takes from another one is in the room of that one.
  const near = js => js.replace(/^import \{(.+)\} from '\.\/(.+)-core';$/gm,
    (_, names, need) => `const {${names.replace(/ as /g, ': ')}} = ${camel(need)};`);
  const rooms = needs.map(need => {
    let js = near(plain(read(core(need))));
    // Told by the parser: the code that a core shows has words like `export` in it too.
    const shared = ts.createSourceFile(need, js, ts.ScriptTarget.ES2022, true).statements
      .filter(s => s.modifiers?.some(m => m.kind === ts.SyntaxKind.ExportKeyword));
    const names = shared.flatMap(s => s.name ? [s.name.text] : s.declarationList.declarations.map(d => d.name.text));
    for (const s of shared.reverse()) js = js.slice(0, s.getStart()) + js.slice(s.getStart()).replace(/^export /, '');
    return `const ${camel(need)} = (() => {\n${js}return { ${names.join(', ')} };\n})();\n`;
  });
  const own = near(plain(read(core(slug))));
  return (rooms.join('') + own).replace(/<\/script/gi, '<\\/script');
}

function adapters(component) {
  const { slug, symbol, name } = component;
  const imports = `import { mount, type Options } from './${slug}-core';`;
  const js = script(component);
  return {
    react: [symbol + '.tsx', `'use client';

import { useEffect, useRef } from 'react';
${imports}

export default function ${symbol}({ options }: { options?: Partial<Options> }) {
  const host = useRef<HTMLDivElement>(null);
  const instance = useRef<ReturnType<typeof mount> | null>(null);
  useEffect(() => {
    const view = mount(host.current!);
    instance.current = view;
    return () => { view.destroy(); instance.current = null; };
  }, []);
  useEffect(() => { instance.current?.update(options ?? {}); }, [options]);
  return <div ref={host} />;
}
`],
    vue: [symbol + '.vue', `<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue';
${imports}

const props = defineProps<{ options?: Partial<Options> }>();
const host = ref<HTMLDivElement>();
let view: ReturnType<typeof mount> | undefined;
onMounted(() => { view = mount(host.value!, props.options); });
watch(() => props.options, options => view?.update(options ?? {}), { deep: true });
onBeforeUnmount(() => view?.destroy());
</script>

<template><div ref="host"></div></template>
`],
    svelte: [symbol + '.svelte', `<script lang="ts">
  import { onMount } from 'svelte';
  ${imports}

  let { options = {} }: { options?: Partial<Options> } = $props();
  let host: HTMLDivElement = $state()!;
  let view: ReturnType<typeof mount> | undefined;
  onMount(() => {
    view = mount(host, options);
    return () => view?.destroy();
  });
  $effect(() => { view?.update(options); });
</script>

<div bind:this={host}></div>
`],
    html: [slug + '.html', `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>${name}</title>
<style>
  body { margin: 0; display: grid; place-items: center; min-height: 100svh; font: 17px system-ui; }
  #demo { display: grid; place-items: center; width: 100%; min-width: 0; height: 100svh; }
</style>
<div id="demo"></div>
<script type="module">
${js}
mount(document.getElementById("demo"), {});
</script>
</html>
`],
  };
}

const items = [];
for (const component of components) {
  const { slug, name, description, type } = component;
  for (const [variant, [filename, content]] of Object.entries(adapters(component))) {
    const path = 'adapters/' + filename;
    write(path, content);
    const folder = 'src/components/bruh/';
    const files = variant === 'html' ? [file(path, filename)] :
      [file(path, folder + filename), ...[slug, ...component.needs].map(one => file(core(one), folder + one + '-core.ts'))];
    items.push({ name: variant === 'react' ? slug : slug + '-' + variant,
      type: 'registry:file', title: name, description, categories: [type], files });
  }
}
write('registry.json', JSON.stringify({ $schema: 'https://ui.shadcn.com/schema/registry.json', items }, null, 2) + '\n');
