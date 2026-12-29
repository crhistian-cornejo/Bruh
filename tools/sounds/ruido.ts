// Records the sound styles of `crates/system/sounds/ruido/` from the packs of ruido (github.com/AnaArsonist/ruido, MIT).
// With a clone of it, `npm i node-web-audio-api` beside this file, and a tsconfig whose paths lead `@anaarsonist/ruido`, its `/layers` and `/effects`,
// `@core/*` (packages/ruido/src/core) and `@packs` (site/src/content/soundpacks/index.ts) to that clone:
//   bun build ruido.ts --target node --external node-web-audio-api --outfile ruido.mjs && node ruido.mjs <folder>
import { OfflineAudioContext } from "node-web-audio-api";
import { mkdirSync, writeFileSync } from "node:fs";
import { renderToBuffer } from "@anaarsonist/ruido";
import { seeded } from "@core/random";
import { SOUNDPACKS } from "@packs";
(globalThis as any).OfflineAudioContext = OfflineAudioContext;
const names: any = { paper: "papel", felt: "fieltro", brass: "laton", drop: "gota", retro: "retro" };
// What each moment of Bruh takes from a pack: cue, emphasis, semitones and how much it is stretched. No two take the same.
const map: Record<string, [string, "subtle"|"normal"|"strong", number, number]> = {
  envia: ["open","strong",5,0.7], encola: ["tap","strong",-4,1], recibe: ["success","normal",0,1], pide: ["warning","normal",0,1],
  falla: ["error","normal",0,1], para: ["toggle","strong",-5,1], abre: ["open","normal",0,1], cierra: ["close","normal",0,1],
  pagina: ["select","subtle",-3,1], elige: ["select","normal",0,1], enciende: ["toggle","normal",3,1], apaga: ["toggle","subtle",-4,1],
  escucha: ["open","subtle",7,0.6], oido: ["close","subtle",5,0.6], reloj: ["notify","strong",0,1], toca: ["tap","normal",0,1],
  aviso: ["notify","subtle",0,1], equipo: ["success","strong",-5,0.6], parte: ["notify","normal",-5,0.6], oculta: ["close","strong",4,1],
  asoma: ["open","subtle",3,0.8], comando: ["select","strong",4,1], borra: ["close","normal",-6,0.7], llama: ["open","strong",-4,1.4],
  cuelga: ["close","strong",-7,1.4], copia: ["toggle","subtle",9,1], reacciona: ["tap","subtle",7,1], enlace: ["success","subtle",4,0.8],
  permite: ["success","subtle",2,0.5], niega: ["error","subtle",3,0.7], adjunta: ["tap","strong",3,1], bifurca: ["open","normal",7,0.5],
  deshace: ["close","normal",7,0.6], archiva: ["close","strong",-2,1.2], restaura: ["open","strong",3,1.25], fija: ["toggle","normal",6,1],
  suelta: ["toggle","normal",-2,1], termina: ["success","normal",5,1.1], busca: ["tap","subtle",12,1], despliega: ["open","subtle",-4,0.8], pliega: ["close","subtle",-3,0.8],
};
const RATE = 44100, out = process.argv[2]!;
let total = 0;
for (const { theme } of SOUNDPACKS) {
  const dir = `${out}/${names[theme.name]}`; mkdirSync(dir, { recursive: true });
  for (const [name, [cue, emphasis, pitch, stretch]] of Object.entries(map)) {
    Math.random = seeded(7);
    const b = await renderToBuffer(cue, { theme, emphasis, pitch, stretch, sampleRate: RATE });
    const l = b.getChannelData(0), r = b.getChannelData(1), x = Float64Array.from(l, (v, i) => (v + r[i]!) / 2);
    const top = x.reduce((a, v) => Math.max(a, Math.abs(v)), 0);
    let from = x.findIndex(v => Math.abs(v) > top * 0.003); from = Math.max(0, from - 66);
    let to = x.length - 1; while (Math.abs(x[to]!) < top * 0.004) to--;
    to = Math.min(x.length, to + 1323, from + 2.2 * RATE | 0);
    const y = x.subarray(from, to), n = y.length, d = Buffer.alloc(44 + n * 2);
    d.write("RIFF"); d.writeUInt32LE(36 + n * 2, 4); d.write("WAVEfmt ", 8); d.writeUInt32LE(16, 16); d.writeUInt16LE(1, 20); d.writeUInt16LE(1, 22);
    d.writeUInt32LE(RATE, 24); d.writeUInt32LE(RATE * 2, 28); d.writeUInt16LE(2, 32); d.writeUInt16LE(16, 34); d.write("data", 36); d.writeUInt32LE(n * 2, 40);
    y.forEach((v, i) => d.writeInt16LE(Math.round(v / top * 0.7 * Math.min(1, (n - 1 - i) / 1323) * 32767), 44 + i * 2));
    writeFileSync(`${dir}/${name}.wav`, d); total += d.length;
  }
}
console.log("bytes", total); process.exit();
