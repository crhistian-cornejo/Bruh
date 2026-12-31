// Where the code lives, and how many stars it had when the page was built. The bar asks again when it opens (scripts/site.js).
export const repo = 'https://github.com/crhistian-cornejo/Bruh', doc = `${repo}/blob/main/`;
let asked: Promise<number | null>;
export const stars = () => (asked ??= fetch('https://api.github.com/repos/crhistian-cornejo/Bruh', { signal: AbortSignal.timeout(4000) }).then((r) => (r.ok ? r.json() : null)).then((it) => it?.stargazers_count ?? null, () => null));
