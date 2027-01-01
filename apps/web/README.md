# Bruh Web

The landing page, in Astro and plain JavaScript. Use Node 22.23.4+ and npm.

From this directory:

    npm ci
    npm run dev

Open http://localhost:4321/ on the machine running Astro. Saving a file updates the page. The server binds to loopback only.

| Where | What |
| --- | --- |
| `src/pages/index.astro` | The order of the front page |
| `src/pages/components/`, `src/catalog/` | The catalog, the live controls, the files to copy and the native examples |
| `src/pages/r/[name].json.ts` | The static shadcn registry and individual items |
| `src/pages/changelog.astro`, `src/data/changelog.ts` | The changelog and its entries: a selection of `CHANGELOG.md` in fewer words, each with a piece of the app at work (`src/components/Entry.astro`) |
| `src/pages/privacy.astro` | What the app keeps and what leaves the computer. It has to match the code |
| `src/data/repo.ts` | The address of the repository |
| `src/components/` | One file for each part of it |
| `src/parts/` | What moves in a part. It loads when the part is about to be seen |
| `src/app/` | The app of the hero: its made up world (`data.js`, `agents.js`), what is said in it (`talks.js`), its turns (`turn.js`), its figures (`figures.js`, `usage.js`) and the demo that plays by itself (`tour.js`) |
| `src/figure/` | Bruh and the faces of the agents, drawn by the same code as the app (`figure-wasm/`) |
| `src/backdrop/` | The backdrops and their grain, from the shaders of the app |
| `src/styles/` | `global.css` for every page, `pages.css` for the ones around the front one, `app.css` for the app |
| `public/assets/shots/`, `film/` | Pictures and a recording of the real apps, with made up data |

Run `npm run build` for static output in `dist/` and `npm run preview` to serve it on port 4174. The preview is not the live development server.

Every push to `main` that touches the web publishes it at https://crhistian-cornejo.github.io/Bruh/ (`.github/workflows/web.yml`).

To publish it somewhere else, give it its address, which may be a folder: `BRUH_SITE=https://example.com npm run build`. With it every page says which one is its own, the picture for previews has a whole address and there is a `sitemap.xml` (`astro.config.mjs`). Without it the build works and claims none.

A page takes only what it shows. `app.css` and all the icons are for the ones with the app in them (`<SiteLayout app>`); in the rest, the layout keeps the icons it finds written.

## Components

Open `/components` and press `/` to search. The controls on each page update the preview, the usage code and the URL. Language and package manager stay in this browser.

Each `src/catalog/core/<slug>-core.ts` exports its defaults and a dependency-free `mount(host, options)` that returns `update` and `destroy`. `motion-core.ts` is not a component: it has the curves, the springs, the clock that rests and the code colours that the others share. A core may import another one, as Agent steps does with Live code and Matrix. List them in `needs`, in the order they depend on each other, and every install and the HTML file bring them along.

The browser never loads `components.ts`, which brings every core: a page carries what it needs of it, each core comes by itself (`mount.ts`) and the code in every language is a page apart, `/components/<slug>/code/`, that comes when somebody goes for it.

Describe a component and its fields in `src/catalog/components.ts`. There, `card` changes its options for the catalog, `shows` lists what the drawn pointer of `src/catalog/show.ts` presses, and `again` is the time after which it plays by itself once more. Only the cards in sight move. Run `npm run registry` after editing a core or adapter template. Development and production builds run it on startup. Keep the generated `adapters/` and `src/catalog/registry.json` with the source so the GitHub CLI can read them without Astro. The HTML file contains the transpiled core and opens on its own.

The repository's `registry.json` includes that catalog. React uses the bare slug, with `-vue`, `-svelte` and `-html` for the other variants. On the default branch, use e.g. `npx shadcn@latest add crhistian-cornejo/Bruh/switch`. For local testing in a fresh project with a shadcn configuration use `npx shadcn@latest add http://localhost:4321/r/switch.json`. The CLI puts wrappers and cores together in `src/components/bruh/`, and HTML in the project root. The build emits `dist/r/registry.json` and one JSON file per item. The root manifest holds the registry identity and homepage.

For GPUI, copy `src/catalog/gpui/Cargo.toml` to an empty project and one Rust file to `src/main.rs`. Run `cargo run` with GitHub SSH access. Cargo needs the git dependency because `bruh_ui` is unpublished. Keep the four patches in the consuming workspace root. Silk and Notch rely on the desktop renderer or window and have no standalone native example. The page of each component without one says where the desktop app draws it.
