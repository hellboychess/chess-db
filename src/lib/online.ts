// Import depuis Internet : calculs de l'interface (numéro de TWIC d'une date, dates).

import type { TwicInfo } from "$lib/chess/types";

const DAY = 86_400_000;
const WEEK = 7 * DAY;

/** Jour AAAA-MM-JJ → millisecondes (minuit UTC), ou null s'il est invalide. */
export function parseDay(day: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day.trim());
  if (!m) return null;
  const ms = Date.UTC(+m[1], +m[2] - 1, +m[3]);
  return new Date(ms).toISOString().slice(0, 10) === day.trim() ? ms : null;
}

/** Millisecondes → AAAA-MM-JJ (UTC). */
export const isoDay = (ms: number) => new Date(ms).toISOString().slice(0, 10);

/** Aujourd'hui, AAAA-MM-JJ. */
export const today = () => isoDay(Date.now());

/** Numéros datés connus par la page TWIC, du plus ancien au plus récent. */
function datedIssues(info: TwicInfo) {
  return info.issues
    .map((i) => ({ number: i.number, ms: parseDay(i.date) }))
    .filter((i): i is { number: number; ms: number } => i.ms !== null)
    .sort((a, b) => a.number - b.number);
}

/**
 * Premier numéro de TWIC paru le jour `day` ou après. Exact pour les numéros listés par
 * le site (un peu plus d'un an) ; au-delà, estimé à un numéro par semaine (TWIC paraît
 * chaque lundi). Borné entre le premier numéro en PGN et le dernier paru.
 */
export function issueForDate(info: TwicInfo, day: string): number | null {
  const ms = parseDay(day);
  if (ms === null) return null;
  const dated = datedIssues(info);
  const exact = dated.find((i) => i.ms >= ms);
  if (dated.length && ms >= dated[0].ms) return exact ? exact.number : info.latest;
  const anchor = dated[0];
  if (!anchor) return info.first;
  const weeks = Math.floor((anchor.ms - ms) / WEEK);
  return Math.min(info.latest, Math.max(info.first, anchor.number - weeks));
}

/** Date (AAAA-MM-JJ) d'un numéro : exacte s'il est listé, sinon estimée. */
export function issueDate(info: TwicInfo, issue: number): string | null {
  const dated = datedIssues(info);
  const known = dated.find((i) => i.number === issue);
  if (known) return isoDay(known.ms);
  const anchor = dated[0];
  return anchor ? isoDay(anchor.ms - (anchor.number - issue) * WEEK) : null;
}
