// Bases fictives pour l'aperçu navigateur (hors Tauri) : quelques bases de
// parties générées de façon déterministe, avec des joueurs et tournois inventés.
// Reproduit le contrat des commandes du backend (bibliothèque, liste filtrée et
// triée, partie), avec un léger délai pour voir les états de chargement.

import type {
  BaseSummary,
  DatabaseInfo,
  Game,
  GameHeader,
  GameQuery,
  GamesPage,
  ImportProgress,
  ImportReport,
  LibraryView,
  SortKey,
} from "$lib/chess/types";
import demoGame from "$lib/chess/demo-game.json";

const LATENCY_MS = 40;
const MY_BASES = "C:\\Users\\Vous\\Documents\\Chess DB\\Mes bases";

type MockBase = BaseSummary & { seed: number };
const bases: MockBase[] = [
  { path: `${MY_BASES}\\Base principale`, name: "Base principale", games: 300_000, location: "mine", missing: false, seed: 42 },
  { path: `${MY_BASES}\\Parties du club`, name: "Parties du club", games: 1_250, location: "mine", missing: false, seed: 7 },
  { path: `${MY_BASES}\\Répertoire`, name: "Répertoire", games: 0, location: "mine", missing: false, seed: 3 },
  { path: "D:\\Échecs\\TWIC", name: "TWIC", games: 60_000, location: "added", missing: false, seed: 11 },
];
let recent: string[] = [bases[0].path, bases[3].path];

const summary = ({ seed: _, ...b }: MockBase): BaseSummary => b;
function find(path: string): MockBase {
  const b = bases.find((x) => x.path === path);
  if (!b) throw new Error(`La base « ${path} » est introuvable.`);
  return b;
}

function rng(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const SURNAMES = ["Varga", "Lindqvist", "Okafor", "Moreau", "Tanaka", "Kowalczyk", "Ferreira", "Haddad", "Novák",
  "Brennan", "Søndergaard", "Petrescu", "Almeida", "Ivanova", "Zhou", "Ramírez", "Dubois", "Kaya", "Østergaard",
  "Nakamura", "Castillo", "Weiss", "Popescu", "Lefèvre", "Mendes", "Horváth", "Jansen", "Rossi", "Baptiste", "Kim"];
const GIVEN = ["Anna", "Bruno", "Chloé", "Dmitri", "Elif", "Farid", "Greta", "Hugo", "Inès", "Jonas", "Kaito", "Lena",
  "Mateo", "Nora", "Oskar", "Priya", "Rafael", "Sofia", "Tomás", "Yara"];
const EVENTS = ["Open de Valmont", "Festival de la Côte", "Mémorial Arden", "Coupe des Lacs", "Rapide de Saint-Lys",
  "Championnat du Nord", "Blitz des Remparts", "Tournoi des Tilleuls", "Open d'Hiver", "Masters de Belcourt"];
const ECO = "ABCDE";
const RESULTS = ["1-0", "1/2-1/2", "0-1", "1-0", "1/2-1/2", "*"];

const players = SURNAMES.flatMap((s) => GIVEN.map((g) => `${s}, ${g}`));

const generated = new Map<string, GameHeader[]>();
function all(path: string): GameHeader[] {
  const cached = generated.get(path);
  if (cached) return cached;
  const base = find(path);
  const r = rng(base.seed);
  const pick = <T>(a: T[]) => a[Math.floor(r() * a.length)];
  const games = Array.from({ length: base.games }, (_, id): GameHeader => {
    const year = 1990 + Math.floor(r() * 36);
    const unknownDay = r() < 0.05;
    const month = 1 + Math.floor(r() * 12);
    const day = 1 + Math.floor(r() * 28);
    const pad = (n: number) => String(n).padStart(2, "0");
    const white = pick(players);
    let black = pick(players);
    if (black === white) black = players[(players.indexOf(white) + 1) % players.length];
    const elo = () => (r() < 0.04 ? 0 : 1800 + Math.floor(r() * 1000));
    return {
      id,
      white,
      black,
      whiteElo: elo(),
      blackElo: elo(),
      event: r() < 0.03 ? "?" : `${pick(EVENTS)} ${year}`,
      site: "?",
      date: unknownDay ? `${year}.??.??` : `${year}.${pad(month)}.${pad(day)}`,
      round: String(1 + Math.floor(r() * 9)),
      result: pick(RESULTS),
      eco: `${pick([...ECO])}${pad(Math.floor(r() * 100))}`,
      plycount: 20 + Math.floor(r() * 140),
      hasError: r() < 0.002,
    };
  });
  generated.set(path, games);
  return games;
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const RESULT_RANK: Record<string, number> = { "1-0": 0, "1/2-1/2": 1, "0-1": 2, "*": 3 };
const keyOf: Record<SortKey, (g: GameHeader) => string | number> = {
  id: (g) => g.id,
  white: (g) => (g.white === "?" ? "￿" : fold(g.white)),
  black: (g) => (g.black === "?" ? "￿" : fold(g.black)),
  whiteElo: (g) => g.whiteElo,
  blackElo: (g) => g.blackElo,
  result: (g) => RESULT_RANK[g.result] ?? 3,
  event: (g) => (g.event === "?" ? "￿" : fold(g.event)),
  date: (g) => (g.date.startsWith("?") ? 0 : Number(g.date.replaceAll("?", "0").replaceAll(".", ""))),
  eco: (g) => g.eco,
  plycount: (g) => g.plycount,
};

const cache = new Map<string, { key: string; rows: GameHeader[] }>();
function run(path: string, q: GameQuery): GameHeader[] {
  const key = JSON.stringify(q);
  const hit = cache.get(path);
  if (hit?.key === key) return hit.rows;
  const f = (s?: string) => fold(s?.trim() ?? "");
  const [player, white, black, event] = [f(q.player), f(q.white), f(q.black), f(q.event)];
  let rows = all(path).filter(
    (g) =>
      (!player || fold(g.white).includes(player) || fold(g.black).includes(player)) &&
      (!white || fold(g.white).includes(white)) &&
      (!black || fold(g.black).includes(black)) &&
      (!event || fold(g.event).includes(event)),
  );
  const k = keyOf[q.sort ?? "id"];
  const dir = q.descending ? -1 : 1;
  rows = rows
    .map((g) => [k(g), g] as const)
    .sort(([a, ga], [b, gb]) => (a < b ? -dir : a > b ? dir : (ga.id - gb.id) * dir))
    .map(([, g]) => g);
  cache.set(path, { key, rows });
  return rows;
}

const delay = () => new Promise((r) => setTimeout(r, LATENCY_MS));

// --- Bibliothèque ---

export async function getLibrary(): Promise<LibraryView> {
  await delay();
  const sorted = [...bases].sort(
    (a, b) => Number(a.location === "added") - Number(b.location === "added") || a.name.localeCompare(b.name, "fr"),
  );
  return {
    myBasesDir: MY_BASES,
    bases: sorted.map(summary),
    recent: recent.map((p) => summary(find(p))),
  };
}

export async function createBase(name: string): Promise<BaseSummary> {
  await delay();
  const n = name.trim();
  if (!n) throw new Error("Donnez un nom à la base.");
  if (/[\\/:*?"<>|]/.test(n)) throw new Error("Ce nom contient un caractère interdit.");
  const path = `${MY_BASES}\\${n}`;
  if (bases.some((b) => b.path === path)) throw new Error(`Une base ou un dossier « ${n} » existe déjà dans Mes bases.`);
  const b: MockBase = { path, name: n, games: 0, location: "mine", missing: false, seed: bases.length + 1 };
  bases.push(b);
  return summary(b);
}

export async function addBase(path: string): Promise<BaseSummary> {
  await delay();
  const existing = bases.find((b) => b.path === path);
  if (existing) return summary(existing);
  const name = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  const b: MockBase = { path, name, games: 4_000, location: "added", missing: false, seed: bases.length + 1 };
  bases.push(b);
  return summary(b);
}

export async function removeBase(path: string): Promise<void> {
  await delay();
  const i = bases.findIndex((b) => b.path === path && b.location === "added");
  if (i >= 0) bases.splice(i, 1);
  recent = recent.filter((p) => p !== path);
}

export function touchRecent(path: string) {
  recent = [path, ...recent.filter((p) => p !== path)].slice(0, 12);
}

export async function pickFolder(): Promise<string | null> {
  await delay();
  return "E:\\Archives\\Bases échecs\\Correspondance";
}

// --- Contenu d'une base ---

export async function getDatabaseInfo(path: string): Promise<DatabaseInfo> {
  await delay();
  const b = find(path);
  return { path, name: b.name, games: b.games, players: players.length, events: EVENTS.length * 36, notice: null };
}

export async function getGames(path: string, q: GameQuery, offset: number, limit: number): Promise<GamesPage> {
  await delay();
  const rows = run(path, q);
  return { total: rows.length, offset, games: rows.slice(offset, offset + Math.min(limit, 1000)) };
}

export async function getGame(path: string, id: number): Promise<Game> {
  await delay();
  const header = all(path)[id];
  if (!header) throw new Error(`Partie ${id + 1} introuvable`);
  // Les coups sont toujours ceux de la partie de démonstration.
  return { ...(demoGame as Game), header: { ...header, plycount: demoGame.header.plycount } };
}

export async function pickPgnFile(): Promise<string | null> {
  await delay();
  return String.raw`C:\Parties\exemple.pgn`;
}

/** Simule un import de 120 000 parties en 3 s ; la base fictive ne change pas. */
export async function importPgn(_base: string, _path: string, onProgress: (p: ImportProgress) => void): Promise<ImportReport> {
  const games = 120_000;
  const totalBytes = 104_000_000;
  const steps = 30;
  for (let i = 1; i <= steps; i++) {
    await new Promise((r) => setTimeout(r, 100));
    onProgress({
      games: Math.round((games * i) / steps),
      gamesWithErrors: Math.floor((3 * i) / steps),
      bytesRead: Math.round((totalBytes * i) / steps),
      totalBytes,
      elapsedMs: i * 100,
    });
  }
  return {
    games,
    plies: games * 82,
    gamesWithErrors: 3,
    gamesWithVariationErrors: 1,
    errorSamples: [
      { gameId: 4211, message: "coup « Nxe5 » refusé au demi-coup 37 : illegal san" },
      { gameId: 58730, message: "coup « O-O » refusé au demi-coup 18 : illegal san" },
      { gameId: 101992, message: "FEN invalide : 8/8/8/8 w - - 0 1" },
    ],
    newPlayers: 8_412,
    newEvents: 1_207,
    newSites: 650,
    bytesRead: totalBytes,
    elapsedMs: 3000,
    fatal: null,
  };
}
