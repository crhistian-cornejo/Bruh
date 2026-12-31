import { writeFile } from 'node:fs/promises';
import { defineConfig } from 'astro/config';

// Where the web is published, as in `BRUH_SITE=https://example.com npm run build`. Without it nothing claims an address: the pages
// carry no canonical one and there is no map.
const site = process.env.BRUH_SITE;

/** What the search engines read first: which pages there are, and that they may read them. */
const map = {
  name: 'bruh-map',
  hooks: {
    'astro:build:done': async ({ dir, pages }) => {
      // The code of a component is a piece of its page, and nobody looks for the one that says that there is no page
      const shown = pages.map((it) => it.pathname).filter((path) => !/(^404|\/code)\/?$/.test(path)).sort();
      await writeFile(new URL('robots.txt', dir), `User-agent: *\nAllow: /\n${site ? `\nSitemap: ${new URL('/sitemap.xml', site)}\n` : ''}`);
      if (site) await writeFile(new URL('sitemap.xml', dir), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${shown.map((path) => `  <url><loc>${new URL(path, site)}</loc></url>`).join('\n')}\n</urlset>\n`);
    },
  },
};

export default defineConfig({
  output: 'static',
  site,
  // A page is on its way as soon as somebody aims at its link
  prefetch: { prefetchAll: true },
  integrations: [map],
  devToolbar: { enabled: false },
});
