// Collects random characters' Path of Building codes from poe.ninja's current Path of Exile 2 season.
// It is the first half of `npm run test-builds` (see scripts/test-builds.mjs): Claude Code runs it in
// its Playwright browser (browser_run_code_unsafe, filename scripts/test-builds-collect.js), which
// poe.ninja's Cloudflare check lets through, where a script-launched Chrome is stopped on every page.
// It returns JSON; the tool saves it to a file, and test-builds.mjs writes the builds from that file.
async (page) => {
  const site = "https://poe.ninja";
  const count = 20;
  await page.goto(`${site}/poe2/builds`, { waitUntil: "domcontentloaded" });
  const index = await page.evaluate(async () => (await fetch("/poe2/api/data/index-state")).json());
  // The current season: the first softcore trade league poe.ninja lists builds for.
  const league = index.buildLeagues.find((l) => !l.hardcore && !/ssf|standard/i.test(l.name));
  await page.goto(`${site}/poe2/builds/${league.url}`, { waitUntil: "domcontentloaded" });
  await page.waitForFunction(() => document.querySelectorAll('a[href*="/character/"]').length > 0, null, { timeout: 60000 });
  const chars = [...new Set(await page.$$eval('a[href*="/character/"]', (as) => as.map((a) => a.getAttribute("href").split("#")[0])))];
  for (let i = chars.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [chars[i], chars[j]] = [chars[j], chars[i]];
  }
  const builds = [];
  const log = [];
  for (const href of chars) {
    if (builds.length >= count) break;
    await page.waitForTimeout(2000);
    await page.goto(site + href, { waitUntil: "domcontentloaded" });
    if (/just a moment/i.test(await page.title())) {
      log.push(`Cloudflare check at ${href}; stopped`);
      break;
    }
    try {
      const code = await (await page.waitForFunction(
        () => [...document.querySelectorAll("textarea, input")].map((e) => e.value).find((v) => v && v.startsWith("eN")),
        null,
        { timeout: 30000 },
      )).jsonValue();
      builds.push({ url: site + href, code });
    } catch {
      log.push(`no code at ${href}`);
    }
  }
  return JSON.stringify({ league: league.name, date: new Date().toISOString().slice(0, 10), log, builds });
};
