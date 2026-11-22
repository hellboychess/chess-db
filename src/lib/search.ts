// Recherche multi-critères de la fenêtre Base : lecture des champs saisis (dates,
// codes ECO, longueur), résumé lisible d'une recherche et recherches récentes
// (gardées dans le navigateur de l'app, communes à toutes les bases).

import type { Cadence, EloMode, GameQuery, ResultFilter } from "$lib/chess/types";
import { t, type PlainKey } from "$lib/i18n/index.svelte";

// --- Codes ECO (1 = A00 … 500 = E99) ---

export const ecoNumber = (letter: string, n: number) => (letter.charCodeAt(0) - 65) * 100 + n + 1;
export const ecoCode = (v: number) => `${String.fromCharCode(65 + Math.floor((v - 1) / 100))}${String((v - 1) % 100).padStart(2, "0")}`;

/** Bornes d'un morceau : « B » = B00–B99, « B9 » = B90–B99, « B90 » = B90. */
function ecoBounds(part: string): [number, number] | null {
  const m = /^([A-E])(\d{0,2})$/.exec(part);
  if (!m) return null;
  const [, letter, digits] = m;
  if (digits.length === 2) return [ecoNumber(letter, +digits), ecoNumber(letter, +digits)];
  if (digits.length === 1) return [ecoNumber(letter, +digits * 10), ecoNumber(letter, +digits * 10 + 9)];
  return [ecoNumber(letter, 0), ecoNumber(letter, 99)];
}

/**
 * Codes ECO saisis : « B90 », « B9 », « B », « B20-B99 », « A00 à E99 ».
 * `null` : champ vide (pas de filtre) ; `undefined` : saisie incomprise.
 */
export function parseEcoRange(text: string): { min: number; max: number } | null | undefined {
  const t = text.trim().toUpperCase().replace(/\s*(?:–|—|-|À)\s*/g, "-").replace(/\s+/g, "");
  if (!t) return null;
  const parts = t.split("-").filter(Boolean);
  if (parts.length > 2) return undefined;
  const a = ecoBounds(parts[0]);
  const b = ecoBounds(parts[parts.length - 1]);
  if (!a || !b) return undefined;
  const [min, max] = [Math.min(a[0], b[0]), Math.max(a[1], b[1])];
  return { min, max };
}

export function formatEcoRange(min?: number | null, max?: number | null): string {
  if (min == null && max == null) return "";
  const lo = min ?? 1;
  const hi = max ?? 500;
  return lo === hi ? ecoCode(lo) : `${ecoCode(lo)}–${ecoCode(hi)}`;
}

// --- Dates (AAAAMMJJ ; mois ou jour inconnu : 00) ---

/**
 * Date saisie : « 2020 », « 2020.05 », « 2020-05-17 », « 17/05/2020 », « 05/2020 ».
 * Borne basse : ce qui manque vaut 00 ; borne haute : 99 (toute l'année, tout le mois).
 * `null` : champ vide ; `undefined` : saisie incomprise.
 */
export function parseDate(text: string, upper: boolean): number | null | undefined {
  const t = text.trim();
  if (!t) return null;
  let y: number, m: number | null = null, d: number | null = null;
  let r: RegExpExecArray | null;
  if ((r = /^(\d{4})(?:[.\-/](\d{1,2})(?:[.\-/](\d{1,2}))?)?$/.exec(t))) {
    y = +r[1];
    m = r[2] ? +r[2] : null;
    d = r[3] ? +r[3] : null;
  } else if ((r = /^(?:(\d{1,2})[.\-/])?(\d{1,2})[.\-/](\d{4})$/.exec(t))) {
    y = +r[3];
    m = +r[2];
    d = r[1] ? +r[1] : null;
  } else {
    return undefined;
  }
  if (y < 1000 || (m !== null && (m < 1 || m > 12)) || (d !== null && (d < 1 || d > 31))) return undefined;
  const fill = upper ? 99 : 0;
  return y * 10000 + (m ?? fill) * 100 + (d ?? fill);
}

/** Date AAAAMMJJ à afficher : « 2020 », « 2020.05 » ou « 2020.05.17 » (bornes 00 / 99 omises). */
export function formatDate(v?: number | null): string {
  if (v == null) return "";
  const y = Math.floor(v / 10000);
  const m = Math.floor(v / 100) % 100;
  const d = v % 100;
  const pad = (n: number) => String(n).padStart(2, "0");
  if (m === 0 || m === 99) return String(y);
  if (d === 0 || d === 99) return `${y}.${pad(m)}`;
  return `${y}.${pad(m)}.${pad(d)}`;
}

// --- Longueur : coups saisis, demi-coups dans la requête ---

/** Au moins `n` coups : `2n - 1` demi-coups (les Blancs ont joué leur n-ième coup). */
export const pliesFromMovesMin = (n: number) => Math.max(0, 2 * n - 1);
/** Au plus `n` coups : `2n` demi-coups. */
export const pliesFromMovesMax = (n: number) => 2 * n;
export const movesFromPliesMin = (p: number) => Math.ceil((p + 1) / 2);
export const movesFromPliesMax = (p: number) => Math.floor(p / 2);

// --- Critères de la recherche ---

/** Champs de la requête réglés par la fenêtre Rechercher (le reste : tri, barre d'outils). */
export const SEARCH_FIELDS = [
  "white",
  "black",
  "ignoreColors",
  "event",
  "site",
  "result",
  "dateMin",
  "dateMax",
  "eloMin",
  "eloMax",
  "eloMode",
  "ecoMin",
  "ecoMax",
  "pliesMin",
  "pliesMax",
  "annotated",
  "position",
  "cadences",
  "invert",
] as const satisfies readonly (keyof GameQuery)[];

export type SearchCriteria = Pick<GameQuery, (typeof SEARCH_FIELDS)[number]>;

/** Cadences dans l'ordre d'affichage. */
export const CADENCES: Cadence[] = ["blitz", "rapid", "classical"];
export const CADENCE_LABELS: Record<Cadence, PlainKey> = {
  blitz: "search.cadence.blitz",
  rapid: "search.cadence.rapid",
  classical: "search.cadence.classical",
};

/** Critères vides : toutes les parties. */
export function emptyCriteria(): Required<SearchCriteria> {
  return {
    white: "",
    black: "",
    ignoreColors: false,
    event: "",
    site: "",
    result: null,
    dateMin: null,
    dateMax: null,
    eloMin: null,
    eloMax: null,
    eloMode: "both",
    ecoMin: null,
    ecoMax: null,
    pliesMin: null,
    pliesMax: null,
    annotated: false,
    position: null,
    cadences: [],
    invert: false,
  };
}

export function criteriaOf(q: GameQuery): Required<SearchCriteria> {
  const c = emptyCriteria();
  for (const k of SEARCH_FIELDS) (c as Record<string, unknown>)[k] = q[k] ?? c[k];
  return c;
}

/** Au moins un critère de la fenêtre Rechercher est donné. */
export function hasCriteria(q: GameQuery): boolean {
  const c = criteriaOf(q);
  // Une cadence filtre seulement si certaines (pas aucune, pas les trois) sont retenues.
  if (c.cadences.length > 0 && c.cadences.length < CADENCES.length) return true;
  const e = emptyCriteria();
  // `invert` ne compte pas seul : il n'a d'effet que sur les autres critères.
  return SEARCH_FIELDS.some(
    (k) => k !== "eloMode" && k !== "ignoreColors" && k !== "cadences" && k !== "invert" && (typeof c[k] === "string" ? !!(c[k] as string).trim() : c[k] !== e[k]),
  );
}

/** Résultats affichés par leur symbole (pas traduits) ; « décisives » est un texte. */
const RESULT_SYMBOLS: Record<Exclude<ResultFilter, "decisive">, string> = {
  whiteWins: "1-0",
  draw: "½-½",
  blackWins: "0-1",
};
/** Libellé d'un résultat dans la liste déroulante de la fenêtre Rechercher. */
export const resultLabel = (r: ResultFilter): string => (r === "decisive" ? t("search.result.decisive") : RESULT_SYMBOLS[r]);
/** Ordre des résultats dans la liste déroulante. */
export const RESULT_ORDER: ResultFilter[] = ["whiteWins", "draw", "blackWins", "decisive"];

export const ELO_MODE_LABELS: Record<EloMode, PlainKey> = {
  both: "search.eloMode.both",
  either: "search.eloMode.either",
  average: "search.eloMode.average",
};
/** Qui porte l'Elo, dans le résumé (forme courte). */
const ELO_MODE_SHORT: Record<EloMode, PlainKey> = {
  both: "search.describe.eloBoth",
  either: "search.describe.eloEither",
  average: "search.describe.eloAverage",
};

/** `unit` : mot placé après le nombre, avec son espace (« 20 coups »). */
function range(min: string, max: string, unit = ""): string {
  if (min && max) return min === max ? `${min}${unit}` : `${min}–${max}${unit}`;
  if (min) return `≥ ${min}${unit}`;
  return `≤ ${max}${unit}`;
}

/**
 * Résumé lisible des critères, un morceau par critère (barre de recherche,
 * recherches récentes). `positionLabel` : nom de la position cherchée.
 */
export function describe(q: GameQuery, positionLabel = ""): string[] {
  const c = criteriaOf(q);
  const out: string[] = [];
  const [w, b] = [c.white.trim(), c.black.trim()];
  if (c.ignoreColors && w && b) out.push(t("search.describe.playersIgnored", { white: w, black: b }));
  else if (c.ignoreColors && (w || b)) out.push(t("search.describe.player", { name: w || b }));
  else {
    if (w) out.push(t("search.describe.white", { name: w }));
    if (b) out.push(t("search.describe.black", { name: b }));
  }
  if (c.event.trim()) out.push(t("search.describe.event", { name: c.event.trim() }));
  if (c.site.trim()) out.push(t("search.describe.site", { name: c.site.trim() }));
  if (c.result)
    out.push(
      t(
        c.result === "decisive"
          ? "search.describe.decisive"
          : c.result === "draw"
            ? "search.describe.draw"
            : c.result === "whiteWins"
              ? "search.describe.whiteWins"
              : "search.describe.blackWins",
      ),
    );
  if (c.dateMin != null || c.dateMax != null) {
    const [a, z] = [formatDate(c.dateMin), formatDate(c.dateMax)];
    out.push(a && z ? (a === z ? a : `${a}–${z}`) : a ? t("search.describe.since", { date: a }) : t("search.describe.until", { date: z }));
  }
  if (c.eloMin != null || c.eloMax != null) {
    const range_ = range(c.eloMin == null ? "" : String(c.eloMin), c.eloMax == null ? "" : String(c.eloMax));
    out.push(t("search.describe.elo", { range: range_, mode: t(ELO_MODE_SHORT[c.eloMode]) }));
  }
  if (c.ecoMin != null || c.ecoMax != null) out.push(`ECO ${formatEcoRange(c.ecoMin, c.ecoMax)}`);
  if (c.pliesMin != null || c.pliesMax != null) {
    const a = c.pliesMin == null ? "" : String(movesFromPliesMin(c.pliesMin));
    const z = c.pliesMax == null ? "" : String(movesFromPliesMax(c.pliesMax));
    out.push(range(a, z, ` ${t("search.unit.moves")}`));
  }
  if (c.cadences.length > 0 && c.cadences.length < CADENCES.length) {
    out.push(CADENCES.filter((k) => c.cadences.includes(k)).map((k) => t(CADENCE_LABELS[k])).join(", "));
  }
  if (c.annotated) out.push(t("search.describe.annotated"));
  if (c.position) out.push(t("search.describe.position", { label: positionLabel || t("search.position.typed") }));
  if (c.invert && hasCriteria(q)) out.push(t("search.describe.invert"));
  return out;
}

// --- Recherches récentes ---

export type RecentSearch = { criteria: SearchCriteria; positionLabel: string };

const RECENT_KEY = "chess-db.recent-searches";
const RECENT_MAX = 12;

export function recentSearches(): RecentSearch[] {
  try {
    const list = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((r) => r && typeof r.criteria === "object") : [];
  } catch {
    return [];
  }
}

/** Ajoute la recherche en tête des récentes (une recherche identique remonte). */
export function rememberSearch(q: GameQuery, positionLabel: string) {
  if (!hasCriteria(q)) return;
  const criteria = criteriaOf(q);
  const key = JSON.stringify(criteria);
  const list = [{ criteria, positionLabel: q.position ? positionLabel : "" }, ...recentSearches().filter((r) => JSON.stringify(criteriaOf(r.criteria)) !== key)];
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(list.slice(0, RECENT_MAX)));
  } catch {
    // Stockage indisponible : les recherches récentes ne sont simplement pas gardées.
  }
}

export function forgetSearches() {
  try {
    localStorage.removeItem(RECENT_KEY);
  } catch {
    // rien à faire
  }
}

/** La requête filtre la liste : critères de la fenêtre Rechercher ou joueur cherché (barre d'outils). */
export function isFiltered(q: GameQuery): boolean {
  return hasCriteria(q) || !!q.player?.trim() || q.playerId != null || q.eventId != null;
}

/** La même requête sans aucun filtre (le tri est gardé). */
export function withoutFilters(q: GameQuery): GameQuery {
  return { ...q, ...emptyCriteria(), player: "", outcome: null };
}
