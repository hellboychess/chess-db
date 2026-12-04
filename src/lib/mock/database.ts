// Bases fictives pour l'aperçu navigateur (hors Tauri) : quelques bases de
// parties générées de façon déterministe, avec des joueurs et tournois inventés.
// Reproduit le contrat des commandes du backend (bibliothèque, liste filtrée et
// triée, partie), avec un léger délai pour voir les états de chargement.

import type {
  BackupInfo,
  BaseSummary,
  DuplicateScan,
  CompactEstimate,
  CompactReport,
  Cadence,
  MaintenanceProgress,
  ClipboardGame,
  CopyReport,
  ExportReport,
  GameSelection,
  PasteReport,
  DatabaseInfo,
  Game,
  GameHeader,
  ColorReport,
  PlayerProfile,
  ReportOpening,
  ReportOpponent,
  SavedGame,
  GameQuery,
  GamesPage,
  ImportProgress,
  ImportReport,
  IndexProgress,
  LibraryView,
  NameKind,
  NameSuggestion,
  PlayerDetail,
  PlayerQuery,
  PlayerRow,
  PlayersPage,
  PlayerSortKey,
  PositionSearch,
  PositionTree,
  IndexStatus,
  ResultScore,
  VerifyReport,
  Score,
  SortKey,
  ClipboardBaseReport,
  ClipboardSource,
  TournamentQuery,
  TournamentRow,
  TournamentSortKey,
  TournamentsPage,
  ModelInfo,
  AiReply,
  AiLevel,
  AiStatus,
  AiEstimate,
  BaseAiEstimate,
  BaseAiEvent,
  AiCommented,
  Review,
  ClaudeStatus,
  ProviderConfig,
  ProviderView,
} from "$lib/chess/types";
import demoGame from "$lib/chess/demo-game.json";
import type { Locale } from "$lib/i18n/index.svelte";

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
/** Ouvertures fictives : noms lichess d'origine (anglais), traduits à l'affichage. */
const OPENINGS = [
  { eco: "B90", name: "Sicilian Defense: Najdorf Variation" },
  { eco: "C65", name: "Ruy Lopez: Berlin Defense" },
  { eco: "D37", name: "Queen's Gambit Declined: Three Knights Variation" },
  { eco: "E97", name: "King's Indian Defense: Orthodox Variation, Aronin-Taimanov Defense" },
  { eco: "A45", name: "Trompowsky Attack" },
  { eco: "D02", name: "Queen's Pawn Game: London System" },
  { eco: "C42", name: "Russian Game" },
  { eco: "B12", name: "Caro-Kann Defense: Advance Variation" },
  { eco: "A30", name: "English Opening: Symmetrical Variation" },
  { eco: "C18", name: "French Defense: Winawer Variation" },
];

/** Traductions fictives des noms d'ouvertures (aperçu) : rien pour l'anglais. */
const OPENING_NAMES_FR: Record<string, string> = {
  "Sicilian Defense: Najdorf Variation": "Défense sicilienne: Variante Najdorf",
  "Ruy Lopez: Berlin Defense": "Partie espagnole: Défense berlinoise",
  "Trompowsky Attack": "Attaque Trompowsky",
};

export async function getOpeningNames(lang: Locale): Promise<Record<string, string>> {
  await delay();
  return lang === "fr" ? OPENING_NAMES_FR : {};
}
const SITES = ["Valmont FRA", "Belcourt FRA", "Lausanne SUI", "Liège BEL", "Québec CAN", "Annecy FRA", "Namur BEL"];
const RESULTS = ["1-0", "1/2-1/2", "0-1", "1-0", "1/2-1/2", "*"];

const players = SURNAMES.flatMap((s) => GIVEN.map((g) => `${s}, ${g}`));
/** Identifiant d'un joueur : sa place dans `players`, à partir de 1 (0 : inconnu). */
const playerIds = new Map(players.map((p, i) => [p, i + 1]));

/** Identifiants des tournois d'une base (dans l'ordre d'apparition, à partir de 1). */
const eventIdCache = new Map<string, Map<string, number>>();
function eventIds(path: string): Map<string, number> {
  let ids = eventIdCache.get(path);
  if (!ids) {
    ids = new Map();
    for (const g of all(path)) if (g.event !== "?" && !ids.has(g.event)) ids.set(g.event, ids.size + 1);
    eventIdCache.set(path, ids);
  }
  return ids;
}

const generated = new Map<string, GameHeader[]>();
function all(path: string): GameHeader[] {
  const cached = generated.get(path);
  if (cached) return cached;
  const base = find(path);
  const r = rng(base.seed);
  const pick = <T>(a: T[]) => a[Math.floor(r() * a.length)];
  const games = Array.from({ length: base.games }, (_, id): GameHeader => {
    const year = 1990 + Math.floor(r() * 36);
    // (la cadence ne tire pas au sort : elle se déduit du tournoi ou de l'id)
    const unknownDay = r() < 0.05;
    const month = 1 + Math.floor(r() * 12);
    const day = 1 + Math.floor(r() * 28);
    const pad = (n: number) => String(n).padStart(2, "0");
    const white = pick(players);
    let black = pick(players);
    if (black === white) black = players[(players.indexOf(white) + 1) % players.length];
    const elo = () => (r() < 0.04 ? 0 : 1800 + Math.floor(r() * 1000));
    const opening = pick(OPENINGS);
    const ecoDeduced = r() < 0.1;
    const header = {
      id,
      white,
      black,
      whiteElo: elo(),
      blackElo: elo(),
      event: r() < 0.03 ? "?" : `${pick(EVENTS)} ${year}`,
      site: SITES[(Math.imul(id + 7, 2246822519) >>> 0) % SITES.length],
      date: unknownDay ? `${year}.??.??` : `${year}.${pad(month)}.${pad(day)}`,
      round: String(1 + Math.floor(r() * 9)),
      result: pick(RESULTS),
      eco: opening.eco,
      ecoDeduced,
      opening: opening.name,
      plycount: 20 + Math.floor(r() * 140),
      hasError: r() < 0.002,
      // Une partie sur douze environ est annotée (sans toucher au tirage des autres champs).
      annotations: (Math.imul(id + 1, 2654435761) >>> 0) % 12 === 0 ? 1 + (id % 7) : 0,
    };
    return { ...header, cadence: cadenceOf(id, header.event) };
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
  averageElo: (g) => (g.whiteElo && g.blackElo ? (g.whiteElo + g.blackElo) / 2 : g.whiteElo || g.blackElo),
  result: (g) => RESULT_RANK[g.result] ?? 3,
  event: (g) => (g.event === "?" ? "￿" : fold(g.event)),
  date: (g) => (g.date.startsWith("?") ? 0 : Number(g.date.replaceAll("?", "0").replaceAll(".", ""))),
  eco: (g) => g.eco,
  plycount: (g) => g.plycount,
  annotations: (g) => g.annotations,
};

/** Résultat vu du joueur cherché (sous-chaîne ou joueur précis) ; ignoré sans joueur. */
function outcomeOk(g: GameHeader, q: GameQuery, player: string, pname: string | null): boolean {
  if (!q.outcome || (!player && pname === null)) return true;
  const isPlayer = (name: string) => (player && fold(name).includes(player)) || name === pname;
  const [w, b] = [isPlayer(g.white), isPlayer(g.black)];
  if (q.outcome === "draw") return g.result === "1/2-1/2" && (w || b);
  const winner = g.result === "1-0" ? "w" : g.result === "0-1" ? "b" : null;
  if (!winner) return false;
  const won = winner === "w" ? w : b;
  const lost = winner === "w" ? b : w;
  return q.outcome === "win" ? won : lost;
}

/**
 * Filtre de position fictif : les parties de démonstration ont toutes les mêmes coups,
 * on garde donc une part des parties qui décroît avec le numéro du coup de la FEN.
 */
function positionOk(g: GameHeader, fen: string): boolean {
  const fields = fen.trim().split(/\s+/);
  const move = Number(fields[5]) || 1;
  if (fields[0] === "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR") return true;
  let h = 2166136261;
  for (const c of fen) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  const x = ((Math.imul(g.id + 1, 2654435761) ^ h) >>> 0) / 4294967296;
  return x < 0.6 / 2 ** (move - 1);
}

/** Code ECO en nombre (A00 = 1 … E99 = 500), 0 si absent. */
const ecoNumber = (eco: string) => (/^[A-E]\d\d$/.test(eco) ? (eco.charCodeAt(0) - 65) * 100 + Number(eco.slice(1)) + 1 : 0);
const dateNumber = (date: string) => (date.startsWith("?") ? 0 : Number(date.replaceAll("?", "0").replaceAll(".", "")));
const between = (v: number, min?: number | null, max?: number | null) => (min == null || v >= min) && (max == null || v <= max);

/** Critères de la recherche multi-critères : résultat, dates, Elo, ECO, longueur. */
function advancedOk(g: GameHeader, q: GameQuery): boolean {
  const r = q.result;
  if (r === "whiteWins" && g.result !== "1-0") return false;
  if (r === "blackWins" && g.result !== "0-1") return false;
  if (r === "draw" && g.result !== "1/2-1/2") return false;
  if (r === "decisive" && g.result !== "1-0" && g.result !== "0-1") return false;
  if (q.dateMin != null || q.dateMax != null) {
    const d = dateNumber(g.date);
    if (!d || !between(d, q.dateMin, q.dateMax)) return false;
  }
  if (q.eloMin != null || q.eloMax != null) {
    const ok = (e: number) => e > 0 && between(e, q.eloMin, q.eloMax);
    const avg = g.whiteElo && g.blackElo ? (g.whiteElo + g.blackElo) / 2 : 0; // moyenne : les deux Elo connus
    const mode = q.eloMode ?? "both";
    if (mode === "both" && !(ok(g.whiteElo) && ok(g.blackElo))) return false;
    if (mode === "either" && !(ok(g.whiteElo) || ok(g.blackElo))) return false;
    if (mode === "average" && !ok(avg)) return false;
  }
  if (q.ecoMin != null || q.ecoMax != null) {
    const e = ecoNumber(g.eco);
    if (!e || !between(e, q.ecoMin, q.ecoMax)) return false;
  }
  return between(g.plycount, q.pliesMin, q.pliesMax);
}

/** La requête filtre la liste (sinon toutes les parties). */
function isFiltered(q: GameQuery): boolean {
  const text = [q.player, q.white, q.black, q.event, q.site].some((s) => s?.trim());
  const range = [q.dateMin, q.dateMax, q.eloMin, q.eloMax, q.ecoMin, q.ecoMax, q.pliesMin, q.pliesMax].some((v) => v != null);
  return text || range || q.playerId != null || q.eventId != null || !!q.annotated || !!q.position || !!q.result || cadenceSet(q) !== null;
}

/** Cadences retenues, ou `null` sans filtre (aucune cadence ou les trois). */
function cadenceSet(q: GameQuery): Set<Cadence> | null {
  return q.cadences && q.cadences.length > 0 && q.cadences.length < 3 ? new Set(q.cadences) : null;
}

/** Cadence fictive : d'après le nom du tournoi s'il le dit, sinon selon l'id (environ 60 % longues, 20 % rapides, 20 % blitz). */
function cadenceOf(id: number, event: string): Cadence {
  if (/blitz/i.test(event)) return "blitz";
  if (/rapid/i.test(event)) return "rapid";
  const x = (Math.imul(id + 5, 2246822519) >>> 0) % 10;
  return x < 6 ? "classical" : x < 8 ? "rapid" : "blitz";
}

export async function suggestNames(path: string, kind: NameKind, text: string, limit: number): Promise<NameSuggestion[]> {
  await delay();
  const needle = fold(text.trim());
  if (!needle) return [];
  const counts = new Map<string, number>();
  const add = (n: string) => n !== "?" && counts.set(n, (counts.get(n) ?? 0) + 1);
  for (const g of all(path)) {
    if (kind === "player") (add(g.white), add(g.black));
    else add(kind === "event" ? g.event : g.site);
  }
  const wordStart = (n: string) => fold(n).split(/[^\p{L}\p{N}]+/u).some((w) => w.startsWith(needle));
  return [...counts]
    .filter(([n]) => fold(n).includes(needle))
    .map(([name, games]) => ({ name, games, prefix: wordStart(name) }))
    .sort((a, b) => Number(b.prefix) - Number(a.prefix) || b.games - a.games || a.name.localeCompare(b.name, "fr"))
    .slice(0, limit)
    .map(({ name, games }) => ({ name, games }));
}

const cache = new Map<string, { key: string; rows: GameHeader[] }>();
function run(path: string, q: GameQuery): GameHeader[] {
  const key = JSON.stringify(q);
  const hit = cache.get(path);
  if (hit?.key === key) return hit.rows;
  const f = (s?: string) => fold(s?.trim() ?? "");
  const [player, white, black, event, site] = [f(q.player), f(q.white), f(q.black), f(q.event), f(q.site)];
  // Entre guillemets : nom exact (comme le Rust, voir storage/query.rs `name_filter`).
  const has = (pattern: string, name: string) =>
    !pattern ||
    (pattern.length >= 2 && pattern.startsWith('"') && pattern.endsWith('"')
      ? fold(name) === pattern.slice(1, -1).trim()
      : fold(name).includes(pattern));
  const colorsOk = (g: GameHeader) =>
    (has(white, g.white) && has(black, g.black)) || (!!q.ignoreColors && has(white, g.black) && has(black, g.white));
  const pid = q.playerId ?? null;
  const pname = pid === null ? null : (players[pid - 1] ?? "");
  const events = eventIds(path);
  const eid = q.eventId ?? null;
  const tk = q.tournament ?? null;
  const cadences = cadenceSet(q);
  const matches = (g: GameHeader) =>
    (pname === null || g.white === pname || g.black === pname) &&
    (eid === null || (events.get(g.event) ?? 0) === eid) &&
    (tk === null || ((events.get(g.event) ?? 0) === tk.event && (Number(g.date.slice(0, 4)) || 0) === tk.edition)) &&
    (!q.annotated || g.annotations > 0) &&
    (!q.position || positionOk(g, q.position)) &&
    outcomeOk(g, q, player, pname) &&
    (!player || has(player, g.white) || has(player, g.black)) &&
    (!event || fold(g.event).includes(event)) &&
    (!site || fold(g.site).includes(site)) &&
    colorsOk(g) &&
    (!cadences || cadences.has(g.cadence)) &&
    advancedOk(g, q);
  // Masquer les parties trouvées : la liste garde les autres (sans effet sans critère).
  // Les parties supprimées masquées le restent dans les deux cas.
  const inverted = !!q.invert && isFiltered(q);
  let rows = all(path).filter((g) => (!q.hideDeleted || !g.deleted) && matches(g) !== inverted);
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
  return {
    path,
    name: b.name,
    games: b.games,
    players: players.length,
    events: EVENTS.length * 36,
    notice: null,
    positionIndex: indexed.has(path) || b.games === 0,
  };
}

function scoreOf(rows: GameHeader[]): ResultScore {
  const s: ResultScore = { whiteWins: 0, draws: 0, blackWins: 0, unknown: 0 };
  for (const g of rows) {
    if (g.result === "1-0") s.whiteWins++;
    else if (g.result === "0-1") s.blackWins++;
    else if (g.result === "1/2-1/2") s.draws++;
    else s.unknown++;
  }
  return s;
}

export async function getGames(path: string, q: GameQuery, offset: number, limit: number): Promise<GamesPage> {
  await delay();
  if (q.position && !indexed.has(path)) throw new Error("L'index des positions de cette base n'est pas encore construit.");
  const rows = run(path, q);
  return {
    total: rows.length,
    offset,
    games: rows.slice(offset, offset + Math.min(limit, 1000)),
    score: isFiltered(q) ? scoreOf(rows) : null,
  };
}

// --- Index des positions ---

/** Bases dont l'index fictif est « construit » ; la base principale ne l'est pas au départ (rattrapage). */
const indexed = new Set(bases.filter((b) => b.seed !== 42).map((b) => b.path));
const building = new Map<string, Promise<void>>();
const indexListeners = new Set<(p: IndexProgress) => void>();

export async function onIndexProgress(handler: (p: IndexProgress) => void): Promise<() => void> {
  indexListeners.add(handler);
  return () => indexListeners.delete(handler);
}

/** Simule la construction de l'index en 2 s (`force` : même s'il existe). */
export function buildPositionIndex(path: string, force = false): Promise<void> {
  if (indexed.has(path) && !force) return Promise.resolve();
  const pending = building.get(path);
  if (pending) return pending;
  const total = find(path).games;
  const emit = (done: number, finished: boolean) => indexListeners.forEach((f) => f({ base: path, done, total, finished }));
  const promise = (async () => {
    for (let i = 0; i <= 20; i++) {
      emit(Math.round((total * i) / 20), false);
      await new Promise((r) => setTimeout(r, 100));
    }
    indexed.add(path);
    builtAt.set(path, Date.now());
    building.delete(path);
    emit(total, true);
  })();
  building.set(path, promise);
  return promise;
}

const builtAt = new Map<string, number>();

export async function getIndexStatus(path: string): Promise<IndexStatus> {
  await delay();
  const games = find(path).games;
  if (!indexed.has(path)) {
    return {
      present: false,
      upToDate: false,
      reason: "L'index n'a pas encore été construit.",
      games: 0,
      depth: 0,
      entries: 0,
      groups: 0,
      size: 0,
      builtAt: null,
    };
  }
  const entries = games * 56;
  return {
    present: true,
    upToDate: true,
    reason: null,
    games,
    depth: 60,
    entries,
    groups: Math.round(entries * 0.7),
    size: Math.round(entries * 6.7 + games * 2),
    builtAt: builtAt.get(path) ?? Date.now() - 86_400_000,
  };
}

export async function deletePositionIndex(path: string): Promise<void> {
  await delay();
  indexed.delete(path);
}

/** Simule une vérification en 2 s, sans anomalie. */
export async function verifyBase(path: string, onProgress: (p: IndexProgress) => void): Promise<VerifyReport> {
  const total = find(path).games;
  for (let i = 0; i <= 20; i++) {
    onProgress({ base: path, done: Math.round((total * i) / 20), total, finished: false });
    await new Promise((r) => setTimeout(r, 100));
  }
  onProgress({ base: path, done: total, total, finished: true });
  const ok = indexed.has(path);
  return {
    games: total,
    gamesWithProblems: 0,
    samples: [],
    indexChecked: ok ? Math.min(total, 1000) : 0,
    indexProblems: 0,
    indexNote: ok
      ? `Index des positions contrôlé sur ${Math.min(total, 1000).toLocaleString("fr-FR")} parties réparties dans la base : aucune anomalie.`
      : "Index des positions absent ou périmé : non contrôlé (il sera reconstruit).",
    elapsedMs: 2000,
  };
}

const duplicateListeners = new Set<(p: IndexProgress) => void>();
export async function onDuplicatesProgress(handler: (p: IndexProgress) => void): Promise<() => void> {
  duplicateListeners.add(handler);
  return () => duplicateListeners.delete(handler);
}

/**
 * Simule la recherche de doublons en 1,5 s : une partie sur 40 environ (non supprimée)
 * est marquée, de façon déterministe ; quelques groupes gardent plusieurs versions annotées.
 */
export async function findDuplicates(path: string): Promise<DuplicateScan> {
  const examined = all(path).filter((g) => !g.deleted && g.plycount > 0);
  const total = examined.length;
  for (let i = 0; i <= 10; i++) {
    const done = Math.round((total * i) / 10);
    duplicateListeners.forEach((h) => h({ base: path, done, total, finished: false }));
    await new Promise((r) => setTimeout(r, 150));
  }
  duplicateListeners.forEach((h) => h({ base: path, done: total, total, finished: true }));
  const marked = examined.filter((g) => (Math.imul(g.id + 3, 2654435761) >>> 0) % 40 === 0).map((g) => g.id);
  const groups = Math.round(marked.length * 0.9);
  return { games: total, groups, marked, keptSeveral: Math.floor(groups / 12), elapsedMs: 1500 };
}

export async function searchPosition(path: string, fen: string): Promise<PositionSearch> {
  await buildPositionIndex(path);
  await delay();
  const rows = all(path).filter((g) => positionOk(g, fen));
  return { games: rows.length, score: scoreOf(rows), depth: 60, elapsedMs: 1 };
}

/**
 * Arbre fictif : les parties qui « atteignent » la position (filtre fictif ci-dessus)
 * sont réparties entre quelques coups légaux, de plus en plus rares.
 */
export async function getPositionTree(path: string, fen: string): Promise<PositionTree | null> {
  await delay();
  if (!indexed.has(path) && find(path).games > 0) return null;
  const { legalMoves } = await import("./movegen");
  const legal = (await legalMoves(fen)).moves;
  const rows = all(path).filter((g) => positionOk(g, fen));
  const white = fen.trim().split(/\s+/)[1] !== "b";
  let h = 2166136261;
  for (const c of fen) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  // Ordre des coups propre à la position, puis répartition géométrique (environ la moitié au premier).
  const order = legal
    .map((m, i) => ({ m, k: (Math.imul(i + 1, 2654435761) ^ h) >>> 0 }))
    .sort((a, b) => a.k - b.k)
    .map((x) => x.m)
    .slice(0, 9);
  type Acc = { games: GameHeader[] };
  const accs: Acc[] = order.map(() => ({ games: [] }));
  let ended = 0;
  for (const g of rows) {
    const x = ((Math.imul(g.id + 7, 2246822519) ^ h) >>> 0) / 4294967296;
    if (x < 0.02 || order.length === 0) {
      ended++;
      continue;
    }
    const i = Math.min(order.length - 1, Math.floor(-Math.log2(1 - x) * 0.9));
    accs[i].games.push(g);
  }
  const moves = order
    .map((m, i) => {
      const gs = accs[i].games;
      const elos = gs.map((g) => (white ? g.whiteElo : g.blackElo)).filter((e) => e > 0);
      const year = Math.max(0, ...gs.map((g) => Number(g.date.slice(0, 4)) || 0));
      return {
        move: m,
        games: gs.length,
        score: scoreOf(gs),
        averageElo: elos.length ? Math.round(elos.reduce((a, b) => a + b, 0) / elos.length) : 0,
        ratedGames: elos.length,
        lastYear: year,
      };
    })
    .filter((m) => m.games > 0)
    .sort((a, b) => b.games - a.games || a.move.san.localeCompare(b.move.san));
  const stats = new Map<string, { elo: number; games: number; points: number; scored: number }>();
  for (const g of rows) {
    for (const [name, elo, pts] of [
      [g.white, g.whiteElo, g.result === "1-0" ? 1 : g.result === "0-1" ? 0 : 0.5],
      [g.black, g.blackElo, g.result === "0-1" ? 1 : g.result === "1-0" ? 0 : 0.5],
    ] as const) {
      const s = stats.get(name) ?? { elo: 0, games: 0, points: 0, scored: 0 };
      s.elo = Math.max(s.elo, elo);
      s.games++;
      if (g.result !== "*") {
        s.points += pts;
        s.scored++;
      }
      stats.set(name, s);
    }
  }
  const notable = [...stats.entries()]
    .sort(([, a], [, b]) => b.elo - a.elo || b.games - a.games)
    .slice(0, 12)
    .map(([name, s]) => ({ id: playerIds.get(name) ?? 0, name, ...s }));
  return { games: rows.length, score: scoreOf(rows), moves, ended, players: notable, depth: 60, elapsedMs: 1 };
}

export async function getGame(path: string, id: number): Promise<Game> {
  await delay();
  const saved = savedGames.get(`${path}#${id}`);
  if (saved) return { ...saved, header: { ...all(path)[id] } };
  const header = all(path)[id];
  if (!header) throw new Error(`Partie ${id + 1} introuvable`);
  // Les coups sont toujours ceux de la partie de démonstration.
  return { ...(demoGame as Game), header: { ...header, plycount: demoGame.header.plycount } };
}

// --- Enregistrement (en mémoire, le temps de l'aperçu) ---

const savedGames = new Map<string, Game>();

/** Colonne VCS d'un arbre de coups : symboles (1), variantes (2), commentaires (4). */
function annotationFlags(nodes: Game["nodes"]): number {
  let f = 0;
  for (const n of nodes) {
    if (n.nags?.length) f |= 1;
    if (n.children.length > 1) f |= 2;
    if (n.commentsAfter?.length || n.commentsBefore?.length) f |= 4;
  }
  return f;
}

export async function saveGame(path: string, id: number | null, game: Game): Promise<SavedGame> {
  await delay();
  const rows = all(path);
  if (id !== null && !rows[id]) throw new Error(`Partie ${id + 1} introuvable`);
  const n = id ?? rows.length;
  let plycount = 0;
  for (let k = game.nodes[0]?.children[0]; k !== undefined; k = game.nodes[k].children[0]) plycount++;
  const nodes = game.nodes.map(({ provisional: _, ...node }) => node);
  const header: GameHeader = {
    ...game.header,
    id: n,
    plycount,
    annotations: annotationFlags(nodes),
    deleted: id === null ? false : !!rows[id].deleted,
  };
  rows[n] = header;
  find(path).games = rows.length;
  savedGames.set(`${path}#${n}`, { ...game, header, nodes });
  cache.delete(path);
  statsCache.delete(path);
  return { id: n, header };
}

export async function setGamesDeleted(path: string, ids: number[], deleted: boolean): Promise<number> {
  await delay();
  const rows = all(path);
  let changed = 0;
  for (const id of ids) {
    if (!rows[id]) throw new Error(`Partie ${id + 1} introuvable`);
    if (!!rows[id].deleted !== deleted) {
      rows[id] = { ...rows[id], deleted };
      changed++;
    }
  }
  cache.delete(path);
  return changed;
}

/** Lignes d'une liste choisies par une sélection (dans l'ordre de la liste). */
function selectedRows(path: string, sel: GameSelection | null): GameHeader[] {
  if (!sel) return all(path).filter((g) => !g.deleted);
  const rows = run(path, sel.query);
  return sel.ranges ? sel.ranges.flatMap(([a, b]) => rows.slice(a, b)) : rows;
}

export async function setSelectionDeleted(path: string, sel: GameSelection, deleted: boolean): Promise<number> {
  return setGamesDeleted(path, selectedRows(path, sel).map((g) => g.id), deleted);
}

// --- Presse-papiers et export (en mémoire, le temps de l'aperçu) ---

let clipboard: GameHeader[] = [];
const NOTHING = "Le presse-papiers ne contient pas de partie (copiez une partie ou un texte PGN).";

export async function copyGames(path: string, sel: GameSelection): Promise<CopyReport> {
  await delay();
  clipboard = selectedRows(path, sel).map((g) => ({ ...g }));
  if (clipboard.length === 0) throw new Error("Aucune partie à copier.");
  return { games: clipboard.length, pgn: clipboard.length <= 20000 };
}

export async function pasteGames(path: string, onProgress: (p: IndexProgress) => void): Promise<PasteReport> {
  await delay();
  if (clipboard.length === 0) throw new Error(NOTHING);
  const rows = all(path);
  const firstId = rows.length;
  clipboard.forEach((g, k) => (rows[firstId + k] = { ...g, id: firstId + k, deleted: false }));
  find(path).games = rows.length;
  cache.delete(path);
  statsCache.delete(path);
  onProgress({ base: path, done: clipboard.length, total: clipboard.length, finished: true });
  return { games: clipboard.length, firstId, gamesWithErrors: 0, fromCopy: true };
}

export async function copyGamesTo(path: string, sel: GameSelection, target: string, onProgress: (p: IndexProgress) => void): Promise<PasteReport> {
  await delay();
  const games = selectedRows(path, sel).map((g) => ({ ...g }));
  if (games.length === 0) throw new Error("Aucune partie à copier.");
  const rows = all(target);
  const firstId = rows.length;
  games.forEach((g, k) => (rows[firstId + k] = { ...g, id: firstId + k, deleted: false }));
  find(target).games = rows.length;
  cache.delete(target);
  statsCache.delete(target);
  onProgress({ base: target, done: games.length, total: games.length, finished: true });
  return { games: games.length, firstId, gamesWithErrors: 0, fromCopy: true };
}

export async function clipboardGame(): Promise<ClipboardGame> {
  await delay();
  const h = clipboard[0];
  if (!h) throw new Error(NOTHING);
  return { game: { ...(demoGame as Game), header: { ...h, plycount: demoGame.header.plycount } }, games: clipboard.length };
}

export async function exportGames(path: string, sel: GameSelection | null, onProgress: (p: IndexProgress) => void): Promise<ExportReport> {
  const games = selectedRows(path, sel).length;
  for (let done = 0; done < games; done += Math.max(1, Math.ceil(games / 5))) {
    onProgress({ base: path, done, total: games, finished: false });
    await delay();
  }
  onProgress({ base: path, done: games, total: games, finished: true });
  return { games, bytes: games * 900, elapsedMs: 5 * LATENCY_MS };
}

/** Simulation de l'impression PDF (hors Tauri) : avancement factice, rien n'est écrit. */
export async function printGames(
  path: string,
  sel: GameSelection | null,
  pgn: string | null,
  _file: string,
  onProgress: (p: IndexProgress) => void,
): Promise<ExportReport> {
  const games = pgn !== null ? 1 : selectedRows(path, sel).length;
  console.info("print_games (mock)", { base: path, games });
  for (let done = 0; done < games; done += Math.max(1, Math.ceil(games / 5))) {
    onProgress({ base: path, done, total: games, finished: false });
    await delay();
  }
  onProgress({ base: path, done: games, total: games, finished: true });
  return { games, bytes: games * 4000, elapsedMs: 5 * LATENCY_MS };
}

export async function pickSaveFile(defaultName: string): Promise<string | null> {
  await delay();
  return `C:\\Users\\Vous\\Documents\\${defaultName}`;
}

// --- Joueurs ---

type MockStats = { games: number; maxElo: number; firstYear: number; lastYear: number };
const statsCache = new Map<string, MockStats[]>();
function playerStats(path: string): MockStats[] {
  const cached = statsCache.get(path);
  if (cached) return cached;
  const stats = Array.from({ length: players.length + 1 }, () => ({ games: 0, maxElo: 0, firstYear: 0, lastYear: 0 }));
  for (const g of all(path)) {
    const year = Number(g.date.slice(0, 4)) || 0;
    for (const [name, elo] of [[g.white, g.whiteElo], [g.black, g.blackElo]] as const) {
      const s = stats[playerIds.get(name) ?? 0];
      s.games++;
      s.maxElo = Math.max(s.maxElo, elo);
      if (year) {
        s.firstYear = s.firstYear ? Math.min(s.firstYear, year) : year;
        s.lastYear = Math.max(s.lastYear, year);
      }
    }
  }
  stats[0].games = 0;
  statsCache.set(path, stats);
  return stats;
}

const row = (path: string, id: number): PlayerRow => ({ id, name: players[id - 1], ...playerStats(path)[id] });

const playerKey: Record<PlayerSortKey, (r: PlayerRow) => number> = {
  name: () => 0,
  games: (r) => r.games,
  maxElo: (r) => r.maxElo,
  firstYear: (r) => r.firstYear,
  lastYear: (r) => r.lastYear,
};

export async function getPlayers(path: string, q: PlayerQuery, offset: number, limit: number): Promise<PlayersPage> {
  await delay();
  const needle = fold(q.name?.trim() ?? "");
  const dir = q.descending ? -1 : 1;
  const k = playerKey[q.sort ?? "name"];
  const rows = players
    .map((_, i) => row(path, i + 1))
    .filter((r) => r.games > 0 && (!needle || fold(r.name).includes(needle)))
    .sort((a, b) => {
      const byName = fold(a.name).localeCompare(fold(b.name));
      return (k(a) - k(b)) * dir || (q.sort === "name" || !q.sort ? byName * dir : byName);
    });
  return { total: rows.length, offset, players: rows.slice(offset, offset + Math.min(limit, 1000)) };
}

export async function getPlayer(path: string, id: number): Promise<PlayerDetail> {
  await delay();
  const name = players[id - 1];
  if (!name) throw new Error(`Joueur introuvable (n° ${id}).`);
  const score = (): Score => ({ wins: 0, draws: 0, losses: 0, unknown: 0 });
  const white = score();
  const black = score();
  const events = new Map<string, { games: number; score: Score; first: string; last: string }>();
  for (const g of all(path)) {
    const asWhite = g.white === name;
    if (!asWhite && g.black !== name) continue;
    const s = asWhite ? white : black;
    const e = events.get(g.event) ?? { games: 0, score: score(), first: "", last: "" };
    events.set(g.event, e);
    e.games++;
    for (const t of [s, e.score]) {
      if (g.result === "1/2-1/2") t.draws++;
      else if (g.result === "*") t.unknown++;
      else if ((g.result === "1-0") === asWhite) t.wins++;
      else t.losses++;
    }
    if (!e.first || g.date < e.first) e.first = g.date;
    if (g.date > e.last) e.last = g.date;
  }
  const ids = eventIds(path);
  return {
    player: row(path, id),
    white,
    black,
    events: [...events]
      .map(([ev, e]) => ({ id: ids.get(ev) ?? 0, name: ev, games: e.games, score: e.score, firstDate: e.first, lastDate: e.last }))
      .sort((a, b) => b.lastDate.localeCompare(a.lastDate) || a.name.localeCompare(b.name)),
  };
}

/** Rapport sur un joueur (aperçu : même calcul que le Rust, sur les parties fictives). */
export async function getPlayerReport(path: string, player: { id: number } | { name: string }): Promise<PlayerProfile> {
  await delay();
  const name = "id" in player ? players[player.id - 1] : player.name;
  const mine = all(path).filter((g) => !g.deleted && (g.white === name || g.black === name));
  if (!name || mine.length === 0) throw new Error(`Joueur introuvable.`);
  const ecoNum = (code: string) => (code ? (code.charCodeAt(0) - 65) * 100 + Number(code.slice(1)) + 1 : 0);
  const scoreOf = (g: GameHeader, white: boolean): Score => ({
    wins: g.result === (white ? "1-0" : "0-1") ? 1 : 0,
    draws: g.result === "1/2-1/2" ? 1 : 0,
    losses: g.result === (white ? "0-1" : "1-0") ? 1 : 0,
    unknown: g.result === "*" ? 1 : 0,
  });
  const add = (a: Score, b: Score) => ((a.wins += b.wins), (a.draws += b.draws), (a.losses += b.losses), (a.unknown += b.unknown));
  const zero = (): Score => ({ wins: 0, draws: 0, losses: 0, unknown: 0 });
  const color = (white: boolean): ColorReport => {
    const games = mine.filter((g) => (g.white === name) === white);
    const c: ColorReport = { games: games.length, score: zero(), averageOpponentElo: 0, classical: 0, rapid: 0, blitz: 0, openings: [], opponents: [], strongest: [] };
    const ecos = new Map<string, ReportOpening>();
    const opps = new Map<string, ReportOpponent>();
    let eloSum = 0, eloN = 0;
    for (const g of games) {
      const s = scoreOf(g, white);
      add(c.score, s);
      c[g.cadence]++;
      const oppElo = white ? g.blackElo : g.whiteElo;
      if (oppElo) (eloSum += oppElo), eloN++;
      if (g.eco) {
        const o = ecos.get(g.eco) ?? { eco: ecoNum(g.eco), code: g.eco, name: g.opening, moves: "e4 e5 Nf3 Nc6 Bb5", games: 0, score: zero() };
        ecos.set(g.eco, o);
        o.games++;
        add(o.score, s);
      }
      const opp = white ? g.black : g.white;
      const o = opps.get(opp) ?? { name: opp, maxElo: oppElo, games: 0, rapid: 0, blitz: 0, score: zero() };
      opps.set(opp, o);
      o.games++;
      o.maxElo = Math.max(o.maxElo, oppElo);
      if (g.cadence === "rapid") o.rapid++;
      if (g.cadence === "blitz") o.blitz++;
      add(o.score, s);
    }
    c.averageOpponentElo = eloN ? Math.floor(eloSum / eloN) : 0;
    c.openings = [...ecos.values()].sort((a, b) => b.games - a.games || a.eco - b.eco).slice(0, 15);
    c.opponents = [...opps.values()].sort((a, b) => b.games - a.games || a.name.localeCompare(b.name)).slice(0, 15);
    c.strongest = games
      .filter((g) => (white ? g.blackElo : g.whiteElo) > 0)
      .sort((a, b) => (white ? b.blackElo - a.blackElo : b.whiteElo - a.whiteElo) || b.date.localeCompare(a.date))
      .slice(0, 10)
      .map((g) => ({ id: g.id, white: g.white, black: g.black, whiteElo: g.whiteElo, blackElo: g.blackElo, result: g.result, date: g.date, event: g.event, eco: ecoNum(g.eco), code: g.eco, opening: g.opening }));
    return c;
  };
  const years = mine.map((g) => Number(g.date.slice(0, 4))).filter((y) => y > 0);
  return {
    name,
    maxElo: Math.max(0, ...mine.map((g) => (g.white === name ? g.whiteElo : g.blackElo))),
    firstYear: years.length ? Math.min(...years) : 0,
    lastYear: years.length ? Math.max(...years) : 0,
    white: color(true),
    black: color(false),
  };
}

// --- Tournois (aperçu : une édition par année, sans éditions à cheval) ---

export async function getTournaments(path: string, q: TournamentQuery, offset: number, limit: number): Promise<TournamentsPage> {
  await delay();
  const ids = eventIds(path);
  const rows = new Map<string, TournamentRow & { eloSum: number; eloN: number }>();
  for (const g of all(path)) {
    const event = ids.get(g.event);
    if (!event) continue;
    const edition = Number(g.date.slice(0, 4)) || 0;
    const k = `${event}#${edition}`;
    let r = rows.get(k);
    if (!r) {
      r = { key: { event, edition }, name: g.event, year: edition ? String(edition) : "", site: g.site, games: 0, averageElo: 0, firstDate: g.date, lastDate: g.date, eloSum: 0, eloN: 0 };
      rows.set(k, r);
    }
    r.games++;
    for (const e of [g.whiteElo, g.blackElo]) if (e) (r.eloSum += e), r.eloN++;
    if (g.date < r.firstDate) r.firstDate = g.date;
    if (g.date > r.lastDate) r.lastDate = g.date;
  }
  const needle = fold(q.name?.trim() ?? "");
  const key: Record<TournamentSortKey, (r: TournamentRow) => number | string> = {
    name: () => 0,
    year: (r) => r.key.edition,
    site: (r) => fold(r.site),
    games: (r) => r.games,
    averageElo: (r) => r.averageElo,
  };
  const k = key[q.sort ?? "name"];
  const dir = q.descending ? -1 : 1;
  const list = [...rows.values()]
    .map(({ eloSum, eloN, ...r }) => ({ ...r, averageElo: eloN ? Math.round(eloSum / eloN) : 0 }))
    .filter((r) => !needle || fold(r.name).includes(needle) || fold(r.site).includes(needle))
    .sort((a, b) => {
      const [x, y] = [k(a), k(b)];
      const c = x < y ? -1 : x > y ? 1 : 0;
      const byName = fold(a.name).localeCompare(fold(b.name));
      return c * dir || (q.sort === "name" || !q.sort ? byName * dir : byName) || b.key.edition - a.key.edition;
    });
  return { total: list.length, offset, tournaments: list.slice(offset, offset + Math.min(limit, 1000)) };
}

export async function clipboardBasePath(): Promise<string> {
  return String.raw`C:\Chess DB\Presse-papiers`;
}

export async function fillClipboardBase(_base: string, _source: ClipboardSource): Promise<ClipboardBaseReport> {
  await delay();
  throw new Error("La base Presse-papiers n'existe que dans le programme (aperçu hors de l'app).");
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

// --- Entretien des bases (aperçu : rien n'est écrit, les étapes sont simulées) ---

const maintenanceListeners = new Set<(p: MaintenanceProgress) => void>();
export async function onMaintenanceProgress(handler: (p: MaintenanceProgress) => void): Promise<() => void> {
  maintenanceListeners.add(handler);
  return () => maintenanceListeners.delete(handler);
}
async function simulate(key: string, step: MaintenanceProgress["step"], total: number) {
  for (let k = 0; k <= 4; k++) {
    maintenanceListeners.forEach((h) => h({ key, step, done: Math.round((total * k) / 4), total, finished: false }));
    await delay();
  }
}
const finishMaintenance = (key: string) =>
  maintenanceListeners.forEach((h) => h({ key, step: "", done: 0, total: 0, finished: true }));

export async function compactEstimate(path: string): Promise<CompactEstimate> {
  await delay();
  const rows = all(path);
  const deleted = rows.filter((g) => g.deleted).length;
  return { games: rows.length, deleted, reclaimable: deleted * 160, size: rows.length * 140 };
}

export async function compactBase(path: string, backup: string | null): Promise<CompactReport> {
  const rows = all(path);
  const n = rows.length;
  if (backup) await simulate(path, "backup", n * 140);
  await simulate(path, "copy", n);
  const kept = rows.filter((g) => !g.deleted).map((g, id) => ({ ...g, id }));
  await simulate(path, "index", kept.length);
  rows.length = 0;
  kept.forEach((g) => rows.push(g));
  find(path).games = kept.length;
  cache.delete(path);
  statsCache.delete(path);
  finishMaintenance(path);
  return { gamesBefore: n, gamesAfter: kept.length, bytesBefore: n * 140, bytesAfter: kept.length * 130, elapsedMs: 12 * LATENCY_MS, indexMs: 5 * LATENCY_MS };
}

const backups = new Map<string, BackupInfo>();
export async function backupBase(path: string, file: string): Promise<BackupInfo> {
  const b = find(path);
  await simulate(path, "backup", b.games * 140);
  finishMaintenance(path);
  const info: BackupInfo = { name: b.name, games: b.games, createdMs: Date.now(), format: "2", files: [], size: b.games * 140 };
  backups.set(file, info);
  return info;
}

export async function backupInfo(file: string): Promise<BackupInfo> {
  await delay();
  return (
    backups.get(file) ?? { name: "Parties du club", games: 1_250, createdMs: Date.now() - 86_400_000, format: "2", files: [], size: 175_000 }
  );
}

export async function pickBackupFile(): Promise<string | null> {
  await delay();
  return "C:\\Users\\Vous\\Documents\\Chess DB\\Sauvegardes\\Parties du club 2026-11-16 18h05.cdbak";
}

export async function restoreBackup(file: string, target: string | null): Promise<BaseSummary> {
  const info = await backupInfo(file);
  await simulate(file, "restore", info.size);
  finishMaintenance(file);
  if (target) return summary(find(target));
  let name = info.name;
  for (let k = 1; bases.some((b) => b.name === name); k++) name = k === 1 ? `${info.name} (restaurée)` : `${info.name} (restaurée ${k})`;
  const b: MockBase = { path: `${MY_BASES}\\${name}`, name, games: info.games, location: "mine", missing: false, seed: bases.length + 1 };
  bases.push(b);
  return summary(b);
}

export async function renameBase(path: string, name: string): Promise<BaseSummary> {
  await delay();
  const n = name.trim();
  if (!n) throw new Error("Donnez un nom à la base.");
  if (/[\\/:*?"<>|]/.test(n)) throw new Error("Ce nom contient un caractère interdit.");
  const b = find(path);
  const to = path.replace(/[^\\]+$/, n);
  if (to !== path && bases.some((x) => x.path.toLowerCase() === to.toLowerCase() && x !== b))
    throw new Error(`Une base ou un dossier « ${n} » existe déjà à cet endroit.`);
  b.path = to;
  b.name = n;
  recent = recent.map((p) => (p === path ? to : p));
  return summary(b);
}

export async function deleteBase(path: string): Promise<void> {
  await delay();
  const i = bases.findIndex((b) => b.path === path);
  if (i >= 0) bases.splice(i, 1);
  recent = recent.filter((p) => p !== path);
}

// --- Fournisseurs d'IA ---

// Fournisseurs en mémoire (ni localStorage ni fichier) : un seul actif, clés seulement « présentes ou non ».
let aiProviders: ProviderConfig[] = [];
const aiKeys = new Set<string>();
let aiNextId = 1;

const aiViews = (): ProviderView[] => aiProviders.map((config) => ({ config: { ...config }, hasKey: aiKeys.has(config.id) }));

export async function aiListProviders(): Promise<ProviderView[]> {
  await delay();
  return aiViews();
}

export async function aiSaveProviders(providers: ProviderConfig[]): Promise<ProviderView[]> {
  await delay();
  const list = providers.map((p) => ({ ...p, id: p.id || `p${aiNextId++}` }));
  // Un seul actif : le premier marqué, sinon le premier de la liste.
  const active = list.findIndex((p) => p.active);
  list.forEach((p, i) => (p.active = i === (active < 0 ? 0 : active)));
  for (const id of [...aiKeys]) if (!list.some((p) => p.id === id)) aiKeys.delete(id);
  aiProviders = list;
  return aiViews();
}

export async function aiSetKey(id: string, key: string): Promise<void> {
  await delay();
  if (!key.trim()) throw new Error("La clé d'API est vide.");
  aiKeys.add(id);
}

export async function aiDeleteKey(id: string): Promise<void> {
  await delay();
  aiKeys.delete(id);
}

export async function aiListModels(_id: string): Promise<ModelInfo[]> {
  await delay();
  const none = { contextTokens: null, maxOutputTokens: null, priceInPerMtok: null, priceOutPerMtok: null };
  return [
    { id: "modele-a", displayName: "Modèle A", ...none, contextTokens: 200000, priceSource: { kind: "unknown" } },
    { id: "modele-b", displayName: null, ...none, contextTokens: 1000000, priceInPerMtok: 3, priceOutPerMtok: 15, priceSource: { kind: "provider" } },
    { id: "sonnet", displayName: null, ...none, priceSource: { kind: "subscription" } },
  ];
}

export async function aiClaudeStatus(): Promise<ClaudeStatus> {
  await delay();
  return { found: "C:\Users\demo\.local\bin\claude.exe", version: "2.1.332", loggedIn: true, detail: null };
}

export async function aiTest(_id: string, lang: string): Promise<AiReply> {
  await delay();
  const reponse = lang === "fr" ? "Bobby Fischer." : lang === "tr" ? "Bobby Fischer kazandı." : "Bobby Fischer won.";
  const text = JSON.stringify({ reponse });
  return { json: JSON.parse(text), text, model: "modele-a", inputTokens: 20, outputTokens: 8, ms: 420 };
}

// --- Commentaires de partie par l'IA ---

// Fournisseur d'IA fictif actif, avec réglage de la réflexion. Pour tester les autres états depuis la console
// du navigateur : `__mockAi.provider = null` (aucun fournisseur), `__mockAi.supportsReasoning = false`,
// `__mockAi.subscription = true` (abonnement, sans coût au jeton), `__mockAi.fail = "auth"` (le lot de commentaires de la base s'arrête).
export const mockAi: { provider: string | null; supportsReasoning: boolean; subscription: boolean; fail: "auth" | "rateLimit" | null } = {
  provider: "IA fictive",
  supportsReasoning: true,
  subscription: false,
  fail: null,
};
if (typeof window !== "undefined") (window as unknown as { __mockAi: typeof mockAi }).__mockAi = mockAi;

export async function aiStatus(): Promise<AiStatus> {
  await delay();
  return { provider: mockAi.provider, supportsReasoning: mockAi.provider ? mockAi.supportsReasoning : false };
}

export async function aiEstimateGame(game: Game, _review: Review, level: AiLevel): Promise<AiEstimate> {
  await delay();
  if (!mockAi.provider) throw new Error("Aucun fournisseur d'IA n'est actif.");
  const input = 1500 + game.nodes.length * 60;
  const [expected, max] = level === "low" ? [11682, 16384] : level === "medium" ? [9663, 24576] : [23724, 32768];
  const money = (out: number) => (mockAi.subscription ? null : (input * 3 + out * 15) / 1_000_000);
  return {
    inputTokens: input,
    outputTokensExpected: expected,
    outputTokensMax: max,
    cost: money(expected),
    costMax: money(max),
    priceDate: mockAi.subscription ? null : "2026-11-01",
    subscription: mockAi.subscription,
    model: "modele-b",
  };
}

/** Aperçu : coût de commentaires sur la sélection (5000 parties sans sélection), parties de 82 demi-coups. */
export async function aiEstimateBase(_base: string, selection: GameSelection | null, level: AiLevel, _redo: boolean): Promise<BaseAiEstimate> {
  await delay();
  if (!mockAi.provider) throw new Error("Aucun fournisseur d'IA n'est actif.");
  const games = selection?.ranges ? selection.ranges.reduce((a, [s, e]) => a + e - s, 0) : 5000;
  const input = games * (1500 + 82 * 60);
  const [expected, max] = (level === "low" ? [11682, 16384] : level === "medium" ? [9663, 24576] : [23724, 32768]).map((n) => n * games);
  const money = (out: number) => (mockAi.subscription ? null : (input * 3 + out * 15) / 1_000_000);
  return {
    games,
    requests: games,
    inputTokens: input,
    outputTokensExpected: expected,
    outputTokensMax: max,
    cost: money(expected),
    costMax: money(max),
    priceDate: mockAi.subscription ? null : "2026-11-01",
    subscription: mockAi.subscription,
    model: "modele-b",
  };
}

const baseAiListeners = new Set<(ev: BaseAiEvent) => void>();
let baseAiTimer: ReturnType<typeof setInterval> | undefined;
let baseAiLast: BaseAiEvent | null = null;

/** Aperçu : un lot fictif, une partie toutes les 400 ms ; `__mockAi.fail = "auth"` l'arrête à la 3e partie. */
export async function startBaseAi(_base: string, selection: GameSelection | null, _level: AiLevel, redo: boolean): Promise<void> {
  const total = Math.min(selection?.ranges ? selection.ranges.reduce((a, [s, e]) => a + e - s, 0) : 5000, 40);
  clearInterval(baseAiTimer);
  const t0 = Date.now();
  let ev: BaseAiEvent = { done: 0, total, skipped: 0, failed: 0, written: 0, dropped: 0, elapsedMs: 0, finished: false, cancelled: false };
  baseAiLast = ev;
  baseAiTimer = setInterval(() => {
    const n = ev.done + 1;
    const stop = mockAi.fail && n === 3;
    ev = stop
      ? { ...ev, finished: true, stoppedBy: mockAi.fail!, error: "Clé refusée par le fournisseur (code 401)." }
      : { ...ev, done: n, written: ev.written + 8, dropped: ev.dropped + 1, skipped: ev.skipped + (!redo && n % 5 === 0 ? 1 : 0), failed: ev.failed + (n % 7 === 0 ? 1 : 0), finished: n >= total };
    ev.elapsedMs = Date.now() - t0;
    if (ev.finished) clearInterval(baseAiTimer);
    baseAiLast = ev;
    baseAiListeners.forEach((h) => h(ev));
  }, 400);
}

/** Aperçu : arrête le lot fictif (appelé par `stopReview`). */
export function stopBaseAi() {
  if (!baseAiLast || baseAiLast.finished) return;
  clearInterval(baseAiTimer);
  baseAiLast = { ...baseAiLast, finished: true, cancelled: true };
  const ev = baseAiLast;
  baseAiListeners.forEach((h) => h(ev));
}

export async function onBaseAi(handler: (ev: BaseAiEvent) => void): Promise<() => void> {
  baseAiListeners.add(handler);
  return () => baseAiListeners.delete(handler);
}

export async function aiCommentGame(game: Game, _review: Review, level: AiLevel): Promise<AiCommented> {
  await delay();
  if (!mockAi.provider) throw new Error("Aucun fournisseur d'IA n'est actif.");
  const nodes = game.nodes.map((n) => ({ ...n }));
  // Un commentaire sur le premier coup joué.
  const first = nodes[0]?.children[0];
  if (first !== undefined) nodes[first].commentsAfter = [...(nodes[first].commentsAfter ?? []), "Commentaire fictif de l'IA sur ce coup."];
  return {
    game: { ...game, nodes },
    applied: { written: 1, droppedComments: 2, droppedTheory: 1, droppedNags: 0, droppedVariations: 1, diagrams: 1 },
    usage: {
      model: "modele-b",
      inputTokens: 3200,
      outputTokens: level === "low" ? 5200 : 9800,
      thinkingTokens: mockAi.supportsReasoning ? 4100 : null,
      ms: 7300,
      reasoningIgnored: !mockAi.supportsReasoning,
    },
  };
}
