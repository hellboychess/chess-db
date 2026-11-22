// Pilote Chess DB (WebView2, port de débogage 9222) pour les captures de la vidéo.
// node tool.mjs list
// node tool.mjs eval <cible> "<expression JS>"        (cible = sous-chaîne de l'URL ou du titre, ou index)
// node tool.mjs shot <cible> <sortie.png> [échelle=2] [sélecteur CSS à découper]
// node tool.mjs layout <cible> <sortie.json> <sélecteur>...   (boîtes {x,y,w,h} en px CSS 1920×1080)
// Avant chaque capture : fenêtre émulée en 1920×1080 et nom de la base remplacé (§ 1 de SPEC.md).
import { chromium } from "playwright-core";
import { writeFileSync } from "node:fs";

const RENAME = [["Mega Database 2026", "Base de maîtres"]];
const [cmd, target, ...rest] = process.argv.slice(2);
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const pages = browser.contexts().flatMap((c) => c.pages());

async function pick() {
  if (/^\d+$/.test(target ?? "")) return pages[Number(target)];
  for (const p of pages) if (p.url().includes(target) || (await p.title()).includes(target)) return p;
  throw new Error(`cible introuvable : ${target}`);
}
async function prepare(page, scale) {
  const s = await page.context().newCDPSession(page);
  await s.send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: scale, mobile: false });
  await page.evaluate((pairs) => {
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = w.nextNode()); ) for (const [a, b] of pairs) if (n.nodeValue.includes(a)) n.nodeValue = n.nodeValue.replaceAll(a, b);
    for (const el of document.querySelectorAll("input")) for (const [a, b] of pairs) if (el.value.includes(a)) el.value = el.value.replaceAll(a, b);
  }, RENAME);
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(600);
  return s;
}

if (cmd === "list") {
  for (const [i, p] of pages.entries()) console.log(i, p.url(), "|", await p.title());
} else if (cmd === "eval") {
  const page = await pick();
  const r = await page.evaluate(rest[0]);
  console.log(typeof r === "string" ? r : JSON.stringify(r, null, 1));
} else if (cmd === "shot") {
  const page = await pick();
  const [out, scale = "2", sel] = rest;
  const s = await prepare(page, Number(scale));
  let clip;
  if (sel) {
    const b = await page.locator(sel).first().boundingBox();
    clip = { x: b.x, y: b.y, width: b.width, height: b.height, scale: 1 };
  }
  const { data } = await s.send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false, ...(clip ? { clip } : {}) });
  writeFileSync(out, Buffer.from(data, "base64"));
  console.log("ok", out, clip ? JSON.stringify(clip) : "");
} else if (cmd === "do") {
  // node tool.mjs do <cible> "<corps de fonction async (page, pages, browser)>"
  // Dans le script : snap(fichier, sélecteur?, échelle?) capture sans changer l'émulation 1920×1080.
  const page = await pick();
  const s = await prepare(page, 2);
  const snap = async (out, sel, scale = 2) => {
    await s.send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: scale, mobile: false });
    let clip;
    if (sel) { const b = await page.locator(sel).first().boundingBox(); clip = { x: b.x, y: b.y, width: b.width, height: b.height, scale: 1 }; }
    const { data } = await s.send("Page.captureScreenshot", { format: "png", ...(clip ? { clip } : {}) });
    writeFileSync(out, Buffer.from(data, "base64"));
    return clip;
  };
  const fn = new (Object.getPrototypeOf(async () => {}).constructor)("page", "pages", "browser", "snap", rest[0]);
  const r = await fn(page, pages, browser, snap);
  if (r !== undefined) console.log(typeof r === "string" ? r : JSON.stringify(r, null, 1));
} else if (cmd === "layout") {
  const page = await pick();
  await prepare(page, 2);
  const [out, ...sels] = rest;
  const boxes = {};
  for (const sel of sels) boxes[sel] = await page.locator(sel).evaluateAll((els) => els.map((e) => {
    const r = e.getBoundingClientRect();
    return { x: r.x, y: r.y, w: r.width, h: r.height, text: (e.innerText || "").slice(0, 80) };
  }));
  writeFileSync(out, JSON.stringify(boxes, null, 1));
  console.log("ok", out, Object.fromEntries(Object.entries(boxes).map(([k, v]) => [k, v.length])));
}
await browser.close().catch(() => {});
process.exit(0);
