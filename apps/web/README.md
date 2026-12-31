# Bruh Web

The landing page, in Astro and plain JavaScript. Use Node 22.23.4+ and npm.

From this directory:

    npm ci
    npm run dev

Open http://127.0.0.1:4173/ on the machine running Astro. Saving a file updates the page. The server binds to loopback only.

| Where | What |
| --- | --- |
| `src/pages/index.astro` | The order of the front page |
| `src/pages/changelog.astro`, `src/data/changelog.ts` | The changelog and its entries: a selection of `CHANGELOG.md` in fewer words, each with a piece of the app at work (`src/components/Entry.astro`) |
| `src/pages/privacy.astro` | What the app keeps and what leaves the computer. It has to match the code |
| `src/data/repo.ts` | The address of the repository and its stars when the page is built |
| `src/components/` | One file for each part of it |
| `src/parts/` | What moves in a part. It loads when the part is about to be seen |
| `src/app/` | The app of the hero: its made up world (`data.js`), what is said in it (`talks.js`), its turns (`turn.js`), its figures (`figures.js`, `usage.js`) and the demo that plays by itself (`tour.js`) |
| `src/figure/` | Bruh and the faces of the agents, drawn by the same code as the app (`figure-wasm/`) |
| `src/backdrop/` | The backdrops and their grain, from the shaders of the app |
| `src/styles/` | `global.css` for every page, `pages.css` for the ones around the front one, `app.css` for the app |
| `public/assets/shots/`, `film/` | Pictures and a recording of the real apps, with made up data |

Run `npm run build` for static output in `dist/` and `npm run preview` to serve it on port 4174. The preview is not the live development server.
