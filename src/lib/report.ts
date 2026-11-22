// Rapport sur un joueur : document HTML autonome (styles intégrés, thème clair ou sombre
// selon le système, imprimable), écrit dans la langue de l'interface et ouvert dans le
// navigateur par défaut. Les chiffres viennent du Rust (commande get_player_report).
//
// Ses liens chessdb:// ouvrent une fenêtre de Chess DB (src-tauri/src/links.rs) :
// - chessdb://game?base=…&id=…  : une partie ;
// - chessdb://games?base=…&white=…&black=…&eco=…  : la liste filtrée (noms exacts).

import { getPlayerReport, saveReport } from "$lib/api";
import type { ColorReport, PlayerProfile, ReportGame, Score } from "$lib/chess/types";
import { figurine } from "$lib/chess/notation";
import { fmt, locale, locales, t } from "$lib/i18n/index.svelte";
import { loadedOpeningName } from "$lib/i18n/openings.svelte";

const esc = (s: string) =>
  s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] ?? c);

type ListLink = { white?: string; black?: string; eco?: string };

const query = (params: Record<string, string | undefined>) =>
  Object.entries(params)
    .filter(([, v]) => v !== undefined && v !== "")
    .map(([k, v]) => `${k}=${encodeURIComponent(v as string)}`)
    .join("&");

export const gameLink = (base: string, id: number) => `chessdb://game?${query({ base, id: String(id) })}`;
export const listLink = (base: string, l: ListLink) => `chessdb://games?${query({ base, white: l.white, black: l.black, eco: l.eco })}`;

/** Score en pourcentage (nulles pour moitié, parties sans résultat exclues), `null` sans partie jouée. */
function percent(s: Score): number | null {
  const n = s.wins + s.draws + s.losses;
  return n ? Math.round(((s.wins + s.draws / 2) * 100) / n) : null;
}

const pct = (s: Score) => {
  const p = percent(s);
  return p === null ? "—" : t("report.percent", { percent: p });
};

/** « +12 =8 −3 », avec une petite barre gains / nulles / pertes. */
function results(s: Score): string {
  const n = s.wins + s.draws + s.losses;
  const w = (v: number) => (n ? ((v * 100) / n).toFixed(1) : "0");
  return `<span class="res"><span class="bar" aria-hidden="true"><i class="w" style="width:${w(s.wins)}%"></i><i class="d" style="width:${w(s.draws)}%"></i><i class="l" style="width:${w(s.losses)}%"></i></span><span class="num">+${fmt(s.wins)} =${fmt(s.draws)} −${fmt(s.losses)}</span></span>`;
}

/** Coups « e4 e5 Nf3 » en notation numérotée avec figurines : « 1.e4 e5 2.♘f3 ». */
function line(moves: string): string {
  return moves
    .split(" ")
    .filter(Boolean)
    .map((san, i) => (i % 2 === 0 ? `${i / 2 + 1}.${figurine(san)}` : figurine(san)))
    .join(" ");
}

/** Date `AAAA.MM.JJ` sans ses parties inconnues : « 2020.02.29 », « 2020 », « ? ». */
const date = (d: string) => d.replace(/(\.\?\?)+$/, "").replace(/^\?\?\?\?.*$/, "?");
const result = (r: string) => (r === "1/2-1/2" ? "½-½" : r);
const elo = (e: number) => (e > 0 ? fmt(e, { useGrouping: false }) : "");

function cadences(c: ColorReport): string {
  const parts = [
    c.classical ? t("report.cadence.classical", { count: c.classical }) : "",
    c.rapid ? t("report.cadence.rapid", { count: c.rapid }) : "",
    c.blitz ? t("report.cadence.blitz", { count: c.blitz }) : "",
  ].filter(Boolean);
  return parts.length ? parts.join(" · ") : "—";
}

/** « dont 3 rapides et 2 blitz » ; vide sans partie rapide ni blitz. */
function fastGames(rapid: number, blitz: number): string {
  const parts = [rapid ? t("report.cadence.rapid", { count: rapid }) : "", blitz ? t("report.cadence.blitz", { count: blitz }) : ""].filter(Boolean);
  if (parts.length === 2) return t("report.fast.two", { a: parts[0], b: parts[1] });
  if (parts.length === 1) return t("report.fast.one", { a: parts[0] });
  return "";
}

const empty = (cols: number, text: string) => `<tr><td colspan="${cols}" class="empty">${esc(text)}</td></tr>`;

type Ctx = { base: string; name: string; opening: (lichess: string) => string };

function openingsTable(ctx: Ctx, c: ColorReport, white: boolean): string {
  const rows = c.openings
    .map((o) => {
      const href = listLink(ctx.base, { [white ? "white" : "black"]: ctx.name, eco: o.code });
      const name = o.name ? `<span class="op-name">${esc(ctx.opening(o.name))}</span>` : "";
      const moves = o.moves ? `<span class="op-line">${esc(line(o.moves))}</span>` : "";
      return `<tr>
<td class="eco"><a href="${esc(href)}" title="${esc(t("report.listTitle"))}">${esc(o.code)}</a></td>
<td class="opening"><a href="${esc(href)}" title="${esc(t("report.listTitle"))}">${name || esc(o.code)}</a>${moves}</td>
<td class="n">${fmt(o.games)}</td><td>${results(o.score)}</td><td class="n score">${pct(o.score)}</td></tr>`;
    })
    .join("");
  return `<table class="openings"><thead><tr><th>${esc(t("report.col.eco"))}</th><th>${esc(t("report.col.opening"))}</th><th class="n">${esc(t("report.col.games"))}</th><th>${esc(t("report.results"))}</th><th class="n">${esc(t("report.score"))}</th></tr></thead><tbody>${rows || empty(5, t("report.empty.openings"))}</tbody></table>`;
}

function opponentsTable(ctx: Ctx, c: ColorReport, white: boolean): string {
  const rows = c.opponents
    .map((o) => {
      const href = listLink(ctx.base, white ? { white: ctx.name, black: o.name } : { white: o.name, black: ctx.name });
      const fast = fastGames(o.rapid, o.blitz);
      return `<tr>
<td><a href="${esc(href)}" title="${esc(t("report.listTitle"))}">${esc(o.name)}</a></td>
<td class="n">${elo(o.maxElo)}</td>
<td class="n">${fmt(o.games)}${fast ? `<span class="sub">${esc(fast)}</span>` : ""}</td>
<td>${results(o.score)}</td><td class="n score">${pct(o.score)}</td></tr>`;
    })
    .join("");
  return `<table class="opponents"><thead><tr><th>${esc(t("report.col.opponent"))}</th><th class="n">${esc(t("report.col.maxElo"))}</th><th class="n">${esc(t("report.col.games"))}</th><th>${esc(t("report.results"))}</th><th class="n">${esc(t("report.score"))}</th></tr></thead><tbody>${rows || empty(5, t("report.empty.opponents"))}</tbody></table>`;
}

function gamesTable(ctx: Ctx, games: ReportGame[], white: boolean): string {
  const player = (n: string) => (n === ctx.name ? `<strong>${esc(n)}</strong>` : esc(n));
  const rows = games
    .map((g) => {
      const ecoHref = listLink(ctx.base, { [white ? "white" : "black"]: ctx.name, eco: g.code });
      const opening = g.code
        ? `<a href="${esc(ecoHref)}" title="${esc(t("report.listTitle"))}">${esc(g.code)}</a>${g.opening ? ` <span class="muted">${esc(ctx.opening(g.opening))}</span>` : ""}`
        : g.opening
          ? esc(ctx.opening(g.opening))
          : "";
      return `<tr>
<td class="date">${esc(date(g.date))}</td>
<td class="player">${player(g.white)}</td><td class="n">${elo(g.whiteElo)}</td>
<td class="player">${player(g.black)}</td><td class="n">${elo(g.blackElo)}</td>
<td class="result">${esc(result(g.result))}</td>
<td class="event">${esc(g.event === "?" ? "" : g.event)}</td>
<td class="game-op">${opening}</td>
<td class="open"><a class="button" href="${esc(gameLink(ctx.base, g.id))}" title="${esc(t("report.openTitle"))}">${esc(t("report.open"))}</a></td></tr>`;
    })
    .join("");
  const head = [
    `<th>${esc(t("report.col.date"))}</th>`,
    `<th>${esc(t("common.white"))}</th>`,
    `<th class="n">${esc(t("report.col.elo"))}</th>`,
    `<th>${esc(t("common.black"))}</th>`,
    `<th class="n">${esc(t("report.col.elo"))}</th>`,
    `<th>${esc(t("report.col.result"))}</th>`,
    `<th>${esc(t("report.col.event"))}</th>`,
    `<th>${esc(t("report.col.opening"))}</th>`,
    `<th></th>`,
  ].join("");
  return `<table class="games"><thead><tr>${head}</tr></thead><tbody>${rows || empty(9, t("report.empty.strongest"))}</tbody></table>`;
}

function summary(ctx: Ctx, r: PlayerProfile): string {
  const cell = (c: ColorReport, white: boolean, f: (c: ColorReport) => string) => (c.games ? f(c) : "—");
  const row = (label: string, f: (c: ColorReport, white: boolean) => string) =>
    `<tr><th scope="row">${esc(label)}</th><td>${cell(r.white, true, (c) => f(c, true))}</td><td>${cell(r.black, false, (c) => f(c, false))}</td></tr>`;
  const gamesLink = (c: ColorReport, white: boolean) =>
    `<a href="${esc(listLink(ctx.base, { [white ? "white" : "black"]: ctx.name }))}" title="${esc(t("report.listTitle"))}">${fmt(c.games)}</a>`;
  return `<table class="summary"><thead><tr><th></th><th><span class="dot white"></span>${esc(t("common.white"))}</th><th><span class="dot black"></span>${esc(t("common.black"))}</th></tr></thead><tbody>
${row(t("report.col.games"), gamesLink)}
${row(t("report.results"), (c) => results(c.score))}
${row(t("report.score"), (c) => `<span class="big">${pct(c.score)}</span>`)}
${row(t("report.opponentElo"), (c) => (c.averageOpponentElo ? elo(c.averageOpponentElo) : "—"))}
${row(t("report.cadences"), (c) => esc(cadences(c)))}
</tbody></table>`;
}

const CSS = `
:root{color-scheme:light dark;--bg:#f7f7f5;--surface:#fff;--text:#1c1c1e;--muted:#6b6b72;--line:#e3e3e6;--head:#f1f1ef;--accent:#2b63c6;--win:#3c9a5f;--draw:#b4b4bb;--loss:#cf564e;--chip:#eef3fc}
@media (prefers-color-scheme:dark){:root{--bg:#141518;--surface:#1c1d21;--text:#e7e7ea;--muted:#9b9ba4;--line:#2d2f35;--head:#222429;--accent:#86adff;--win:#5bbf7f;--draw:#6c6e76;--loss:#ec7a72;--chip:#232a38}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:14px/1.45 "Segoe UI Variable Text","Segoe UI",system-ui,-apple-system,sans-serif;-webkit-font-smoothing:antialiased}
main{max-width:1120px;margin:0 auto;padding:40px 24px 56px}
header{margin-bottom:28px}
.kicker{margin:0 0 6px;color:var(--muted);font-size:12px;letter-spacing:.06em;text-transform:uppercase}
h1{margin:0;font-size:30px;line-height:1.15;font-weight:650;letter-spacing:-.01em}
.meta{margin:8px 0 0;color:var(--muted);display:flex;flex-wrap:wrap;gap:4px 18px}
h2{margin:36px 0 10px;font-size:17px;font-weight:620}
h2 .dot{margin-right:8px}
table{width:100%;border-collapse:separate;border-spacing:0;background:var(--surface);border:1px solid var(--line);border-radius:10px;overflow:hidden;font-variant-numeric:tabular-nums}
th,td{padding:7px 12px;text-align:left;vertical-align:top;border-bottom:1px solid var(--line)}
tbody tr:last-child>*{border-bottom:0}
thead th{background:var(--head);color:var(--muted);font-weight:600;font-size:12px;white-space:nowrap}
tbody tr:hover>td{background:color-mix(in srgb,var(--accent) 5%,transparent)}
.n{text-align:right;white-space:nowrap}
a{color:var(--accent);text-decoration:none}
a:hover{text-decoration:underline}
.muted,.sub{color:var(--muted)}
.sub{display:block;font-size:12px}
.summary{max-width:760px}
.summary th[scope=row]{color:var(--muted);font-weight:500;width:34%}
.summary td{width:33%}
.big{font-size:18px;font-weight:620}
.dot{display:inline-block;width:10px;height:10px;border-radius:50%;margin-right:6px;vertical-align:-1px;border:1px solid var(--muted)}
.dot.white{background:#fff}.dot.black{background:#222}
.res{display:inline-flex;align-items:center;gap:10px;white-space:nowrap}
.bar{display:inline-flex;width:64px;height:6px;border-radius:3px;overflow:hidden;background:var(--line)}
.bar i{display:block;height:100%}
.bar .w{background:var(--win)}.bar .d{background:var(--draw)}.bar .l{background:var(--loss)}
.score{font-weight:600}
.eco{white-space:nowrap;font-weight:600;width:1%}
.op-name{font-weight:500}
.op-line{display:block;color:var(--muted);font-size:12.5px;margin-top:1px}
.date,.result,.player{white-space:nowrap}
.event{color:var(--muted)}
.game-op{min-width:180px}
.open{width:1%}
.button{display:inline-block;padding:2px 10px;border-radius:6px;background:var(--chip);font-size:12.5px;white-space:nowrap}
.empty{color:var(--muted);font-style:italic;text-align:center;padding:14px}
.note{margin:16px 0 0;padding:10px 14px;border-radius:8px;background:var(--chip);color:var(--text)}
footer{margin-top:36px;color:var(--muted);font-size:12.5px}
@media (max-width:720px){main{padding:24px 12px}.game-op,.event{display:none}}
@media print{
:root{--bg:#fff;--surface:#fff;--text:#000;--muted:#555;--line:#ccc;--head:#f2f2f2;--accent:#000;--chip:#fff}
body{font-size:11px}main{max-width:none;padding:0}
a{color:inherit}.button{padding:0;background:none;text-decoration:underline}
table{border-radius:0}h2{break-after:avoid}tr{break-inside:avoid}
.bar,.dot{-webkit-print-color-adjust:exact;print-color-adjust:exact}
tbody tr:hover>td{background:none}
}`;

/** Document HTML complet du rapport. */
export function reportHtml(r: PlayerProfile, base: string, baseName: string, opening: (lichess: string) => string): string {
  const ctx: Ctx = { base, name: r.name, opening };
  const years = r.firstYear ? (r.firstYear === r.lastYear ? `${r.firstYear}` : `${r.firstYear}–${r.lastYear}`) : "";
  const total = r.white.games + r.black.games;
  const meta = [
    t("report.base", { name: baseName }),
    years,
    r.maxElo ? t("report.maxElo", { elo: elo(r.maxElo) }) : "",
    t("report.generated", { date: fmt(new Date(), { dateStyle: "long" }) }),
  ]
    .filter(Boolean)
    .map((m) => `<span>${esc(m)}</span>`)
    .join("");
  const noNames = [...r.white.openings, ...r.black.openings].length > 0 && [...r.white.openings, ...r.black.openings].every((o) => !o.name);
  const section = (title: string, white: boolean, body: string) =>
    `<section><h2><span class="dot ${white ? "white" : "black"}"></span>${esc(title)}</h2>${body}</section>`;
  return `<!DOCTYPE html>
<html lang="${locales[locale()].tag}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="Chess DB">
<title>${esc(t("report.title", { name: r.name }))}</title>
<style>${CSS}</style>
</head>
<body><main>
<header>
<p class="kicker">Chess DB</p>
<h1>${esc(r.name)}</h1>
<p class="meta">${meta}</p>
<p class="meta"><span>${esc(t("common.games", { count: total }))} — ${esc(t("report.gamesByColor", { white: fmt(r.white.games), black: fmt(r.black.games) }))}</span></p>
</header>
${summary(ctx, r)}
${noNames ? `<p class="note">${esc(t("report.noIndex"))}</p>` : ""}
${section(t("report.section.openingsWhite"), true, openingsTable(ctx, r.white, true))}
${section(t("report.section.openingsBlack"), false, openingsTable(ctx, r.black, false))}
${section(t("report.section.opponentsWhite"), true, opponentsTable(ctx, r.white, true))}
${section(t("report.section.opponentsBlack"), false, opponentsTable(ctx, r.black, false))}
${section(t("report.section.strongestWhite"), true, gamesTable(ctx, r.white.strongest, true))}
${section(t("report.section.strongestBlack"), false, gamesTable(ctx, r.black.strongest, false))}
<footer>${esc(t("report.footer"))}</footer>
</main></body>
</html>
`;
}

/**
 * Calcule le rapport sur un joueur, l'enregistre dans Documents/Chess DB/Rapports et
 * l'ouvre dans le navigateur ; renvoie le chemin du fichier.
 */
export async function writePlayerReport(base: string, baseName: string, player: { id: number } | { name: string }): Promise<string> {
  const [report, opening] = await Promise.all([getPlayerReport(base, player), loadedOpeningName()]);
  const html = reportHtml(report, base, baseName, opening);
  return saveReport(t("report.folder"), t("report.file", { name: report.name }), html);
}
