// Turns src/figure.glsl into a module with the shader without comments nor spaces: node pack.mjs <from.glsl> <to.js>
import { readFileSync, writeFileSync } from 'node:fs';

const [from, to] = process.argv.slice(2);
const lines = readFileSync(from, 'utf8')
  .replace(/\/\/.*$/gm, '')
  .split('\n')
  .map((line) => line.trim())
  .filter(Boolean);
// A directive needs its own line; the rest goes in one.
let packed = '';
for (const line of lines) {
  if (line.startsWith('#version')) continue;
  if (line.startsWith('#')) packed += (packed && !packed.endsWith('\n') ? '\n' : '') + line + '\n';
  else packed += line.replace(/\s+/g, ' ').replace(/ ?([-+*/=<>?:;,(){}|&]) ?/g, '$1');
}
writeFileSync(to, `// Made by apps/web/figure-wasm/build.sh from figure.glsl. Do not edit.\nexport default ${JSON.stringify(packed)};\n`);
