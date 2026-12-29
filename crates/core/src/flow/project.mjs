// Leaves the tab the connector drives inside a project, and says which. Flow's home page has kept its projects behind a tab
// of their own since December 2026, and the connector still looks for «New project» on the first page.
// Without a session Flow shows its poster instead, where the connector waits in vain: it is said as `signed: false`. With no title it
// only looks whether there is one.
// Run as: node --input-type=module - <folder of the connector> <port> <title>, with this on its input.
import { createRequire } from "node:module";
const [folder, port, title] = process.argv.slice(2);
const { chromium } = createRequire(`${folder}/`)("playwright-core");
const say = (all) => process.stdout.write(`${JSON.stringify(all)}\n`);
const FLOW = /^https:\/\/(flow\.google\.com|labs\.google\/fx)/;
const PROJECT = /\/project\/[0-9a-f-]{36}/;
const OUT = /^https:\/\/(accounts\.google\.com|[^/]*\/(about|signin))/;
const english = (path) => `https://flow.google.com${path}?hl=en`;
try {
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const context = browser.contexts()[0];
  const tabs = context.pages().filter((p) => FLOW.test(p.url()));
  // The first one, which is the one the connector takes.
  const page = tabs[0] ?? (await context.newPage());
  if (!PROJECT.test(page.url())) {
    let path = tabs.map((p) => p.url().match(PROJECT)?.[0]).find(Boolean);
    if (!path) {
      await page.goto(english("/"), { waitUntil: "domcontentloaded" });
      const tab = page.getByRole("tab", { name: /projects/i }).first();
      const fresh = page.getByRole("button", { name: /new project/i }).first();
      const enter = page.getByRole("link", { name: /^sign in/i }).or(page.getByRole("button", { name: /^sign in/i })).first();
      await tab.or(fresh).or(enter).first().waitFor({ state: "attached", timeout: 30000 }).catch((e) => { if (!OUT.test(page.url())) throw e; });
      if (OUT.test(page.url()) || (await enter.count())) { say({ signed: false }); process.exit(0); }
      if (!title) { say({ signed: true }); process.exit(0); }
      // Pressed from inside: the page may be showing its news on top.
      if (await tab.count()) await tab.dispatchEvent("click");
      await fresh.waitFor({ state: "attached", timeout: 20000 });
      // The one made before is used again, so that they do not pile up.
      const kept = page.getByRole("link", { name: `Open project: ${title}`, exact: true }).first();
      await kept.waitFor({ state: "attached", timeout: 3000 }).catch(() => {});
      if (await kept.count()) path = (await kept.getAttribute("href"))?.match(PROJECT)?.[0];
      if (!path) {
        await fresh.dispatchEvent("click");
        await page.waitForURL(PROJECT, { timeout: 30000 });
        const name = page.getByRole("textbox", { name: "Editable text" }).first();
        await name.waitFor({ state: "visible", timeout: 10000 }).then(() => name.fill(title)).then(() => name.press("Enter")).catch(() => {});
      }
    }
    if (path && title) await page.goto(english(path), { waitUntil: "domcontentloaded" });
  }
  say({ signed: true, project: page.url().match(PROJECT)?.[0] ?? null });
} catch (e) { say({ error: String(e?.message ?? e).split("\n")[0].slice(0, 200) }); }
process.exit(0);
