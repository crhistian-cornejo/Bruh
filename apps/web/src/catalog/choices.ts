// What the browser takes of the catalog. `components.ts` brings every core with it, so a page only asks for it while it is built.
export const languages = ['React', 'Vue', 'Svelte', 'HTML', 'TypeScript', 'GPUI'];
export const managers = { npm: 'npx', pnpm: 'pnpm dlx', yarn: 'yarn dlx', bun: 'bunx' };

export type Values = Record<string, string | number | boolean | object[]>;
