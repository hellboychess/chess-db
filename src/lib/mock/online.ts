// Aperçu dans un navigateur : import depuis Internet simulé (rien n'est téléchargé
// ni écrit). Ce qui a été « importé » est retenu par base le temps de la page.

import type {
  OnlinePlayerProfile,
  OnlineProgress,
  OnlineReport,
  OnlineSite,
  PlayerImportOptions,
  TwicInfo,
  TwicIssue,
  TwicRange,
} from "$lib/chess/types";
import { BackendError } from "$lib/i18n/index.svelte";

const LATEST = 1671;
const LATEST_DATE = Date.UTC(2026, 10, 16);
const WEEK = 7 * 86_400_000;

const twicLast = new Map<string, number>();
const playerLast = new Map<string, number>();
const cancelled = new Set<string>();

const iso = (ms: number) => new Date(ms).toISOString().slice(0, 10);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const mockError = (key: string, params: Record<string, unknown>) =>
  new BackendError(JSON.stringify({ $msg: key, ...params }));

export async function twicInfo(base: string | null): Promise<TwicInfo> {
  await sleep(300);
  const issues: TwicIssue[] = Array.from({ length: 72 }, (_, i) => ({
    number: LATEST - i,
    date: iso(LATEST_DATE - i * WEEK),
    games: 6000 + ((LATEST - i) * 37) % 3000,
  }));
  return { first: 920, latest: LATEST, issues, lastImported: base ? (twicLast.get(base) ?? null) : null };
}

export async function playerProfile(base: string | null, site: OnlineSite, username: string): Promise<OnlinePlayerProfile> {
  await sleep(400);
  const name = username.trim();
  if (!/^[A-Za-z0-9_-]{2,30}$/.test(name)) throw mockError("backend.cmd.onlinePlayerInvalidName", { name });
  if (name.toLowerCase().startsWith("inconnu")) throw mockError("backend.cmd.onlinePlayerNotFound", { name });
  const lichess = site === "lichess";
  return {
    site,
    username: name,
    title: name.toLowerCase().includes("gm") ? "GM" : null,
    url: lichess ? `https://lichess.org/@/${name}` : `https://www.chess.com/member/${name}`,
    created: Date.UTC(2018, 11, 6),
    closed: name.toLowerCase().includes("ferme"),
    speeds: [
      { speed: "bullet", games: 9677, rating: 3263 },
      { speed: "blitz", games: 609, rating: 3194 },
      { speed: "rapid", games: 42, rating: 2710 },
      ...(lichess ? [{ speed: "classical" as const, games: 0, rating: null }] : []),
      { speed: "correspondence", games: 3, rating: 2100 },
    ],
    lastImported: base ? (playerLast.get(`${base}|${site}:${name.toLowerCase()}`) ?? null) : null,
  };
}

export async function cancelOnlineImport(base: string): Promise<void> {
  cancelled.add(base);
}

/** Lots simulés : `lots` étapes de téléchargement puis import, avec une attente au 3e. */
async function simulate(
  base: string,
  lots: { label: string; games: number }[],
  onProgress: (p: OnlineProgress) => void,
  onLot: (index: number) => void,
): Promise<OnlineReport> {
  cancelled.delete(base);
  const report: OnlineReport = { lots: 0, games: 0, gamesWithErrors: 0, skipped: 0, cancelled: false, error: null, elapsedMs: 0 };
  const start = Date.now();
  const send = (p: Partial<OnlineProgress>) =>
    onProgress({ base, stage: "listing", current: 0, total: lots.length, label: "", games: report.games, bytes: 0, bytesTotal: null, waitSeconds: 0, ...p });
  send({ stage: "listing" });
  await sleep(400);
  for (const [i, lot] of lots.entries()) {
    if (cancelled.has(base)) {
      report.cancelled = true;
      break;
    }
    if (i === 2 && lots.length > 3) {
      send({ stage: "waiting", current: i + 1, label: lot.label, waitSeconds: 3 });
      await sleep(1500);
    }
    const size = 2_400_000;
    for (let k = 1; k <= 5; k++) {
      send({ stage: "downloading", current: i + 1, label: lot.label, bytes: (size * k) / 5, bytesTotal: size });
      await sleep(80);
    }
    send({ stage: "importing", current: i + 1, label: lot.label });
    await sleep(120);
    report.lots += 1;
    report.games += lot.games;
    report.skipped += i === 0 ? 2 : 0;
    onLot(i);
  }
  if (report.games > 0 && !report.cancelled) {
    send({ stage: "indexing", current: lots.length, label: "" });
    await sleep(600);
  }
  report.elapsedMs = Date.now() - start;
  return report;
}

export async function importTwic(base: string, range: TwicRange, onProgress: (p: OnlineProgress) => void): Promise<OnlineReport> {
  const last = twicLast.get(base) ?? null;
  const from =
    range.mode === "all" ? 920 : range.mode === "from" ? range.issue : range.mode === "latest" ? LATEST : last === null ? null : last + 1;
  if (from === null) throw mockError("backend.cmd.twicNothingImported", {});
  // Au-delà de 12 numéros, l'aperçu n'en simule que 12 (les derniers).
  const numbers = Array.from({ length: Math.max(0, LATEST - from + 1) }, (_, i) => from + i).slice(-12);
  return simulate(
    base,
    numbers.map((n) => ({ label: `TWIC ${n}`, games: 6000 + (n * 37) % 3000 })),
    onProgress,
    (i) => twicLast.set(base, Math.max(twicLast.get(base) ?? 0, numbers[i])),
  );
}

export async function importPlayer(base: string, options: PlayerImportOptions, onProgress: (p: OnlineProgress) => void): Promise<OnlineReport> {
  const key = `${base}|${options.site}:${options.username.trim().toLowerCase()}`;
  if (options.period.mode === "next" && !playerLast.has(key)) {
    throw mockError("backend.cmd.onlinePlayerNothingImported", { name: options.username });
  }
  const lots =
    options.site === "lichess"
      ? Array.from({ length: options.period.mode === "next" ? 1 : 6 }, () => ({ label: options.username, games: 300 }))
      : ["2026-08", "2026-09", "2026-10", "2026-11"].map((m) => ({ label: m, games: 140 }));
  return simulate(base, lots, onProgress, () => playerLast.set(key, Date.now()));
}
