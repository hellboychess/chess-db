// Base fictive pour l'aperçu navigateur (hors Tauri) : 300 000 parties générées
// de façon déterministe, avec des joueurs et tournois inventés. Reproduit le
// contrat des commandes get_database_info / get_games / get_game, y compris
// filtres et tris, et un léger délai réseau pour voir les états de chargement.

import type {
  DatabaseInfo,
  Game,
  GameHeader,
  GameQuery,
  GamesPage,
  ImportProgress,
  ImportReport,
  SortKey,
} from "$lib/chess/types";
import demoGame from "$lib/chess/demo-game.json";

const COUNT = 300_000;
const LATENCY_MS = 40;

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

let games: GameHeader[] | null = null;
function all(): GameHeader[] {
  if (games) return games;
  const r = rng(42);
  const pick = <T>(a: T[]) => a[Math.floor(r() * a.length)];
  games = Array.from({ length: COUNT }, (_, id) => {
    const year = 1990 + Math.floor(r() * 36);
    const unknownDay = r() < 0.05;
    const month = 1 + Math.floor(r() * 12);
    const day = 1 + Math.floor(r() * 28);
    const pad = (n: number) => String(n).padStart(2, "0");
    let white = pick(players);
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

let cache: { key: string; rows: GameHeader[] } | null = null;
function run(q: GameQuery): GameHeader[] {
  const key = JSON.stringify(q);
  if (cache?.key === key) return cache.rows;
  const f = (s?: string) => fold(s?.trim() ?? "");
  const [player, white, black, event] = [f(q.player), f(q.white), f(q.black), f(q.event)];
  let rows = all().filter(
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
  cache = { key, rows };
  return rows;
}

const delay = () => new Promise((r) => setTimeout(r, LATENCY_MS));

export async function getDatabaseInfo(): Promise<DatabaseInfo> {
  await delay();
  return { path: "(base fictive de l'aperçu)", games: COUNT, players: players.length, events: EVENTS.length * 36, notice: null };
}

export async function getGames(q: GameQuery, offset: number, limit: number): Promise<GamesPage> {
  await delay();
  const rows = run(q);
  return { total: rows.length, offset, games: rows.slice(offset, offset + Math.min(limit, 1000)) };
}

export async function getGame(id: number): Promise<Game> {
  await delay();
  const header = all()[id];
  if (!header) throw new Error(`Partie ${id} introuvable`);
  // Les coups sont toujours ceux de la partie de démonstration.
  return { ...(demoGame as Game), tags: [], header: { ...header, plycount: demoGame.moves.length } };
}

export async function pickPgnFile(): Promise<string | null> {
  await delay();
  return String.raw`C:\Parties\exemple.pgn`;
}

/** Simule un import de 120 000 parties en 3 s ; la base fictive ne change pas. */
export async function importPgn(_path: string, onProgress: (p: ImportProgress) => void): Promise<ImportReport> {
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
