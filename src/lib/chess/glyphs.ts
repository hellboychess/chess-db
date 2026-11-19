// Signe d'appréciation du coup affiché, en petit badge coloré sur l'échiquier.
//
// Seules les appréciations sont montrées : ! ? !! ?? !? ?! (NAG 1 à 6). Quand le coup
// n'a pas d'appréciation mais que l'analyse de la partie l'a jugé, son jugement
// (?!, ?, ??) tient lieu d'appréciation. Aucun autre signe (évaluations de position,
// □, N, ∆, initiative…) n'est affiché sur l'échiquier.
//
// Les couleurs de fond sont celles de lichess : valeurs relevées à l'œil et réécrites
// ici (aucun code lichess n'est repris, sa licence est AGPL). Le texte vient de
// notation.ts, en Unicode.

import { nagSign } from "./notation";
import type { Judgment } from "./types";

/** Le signe d'un coup sur l'échiquier : case d'arrivée, texte et couleur du badge. */
export type BoardGlyph = { square: string; text: string; color: string };

/** Couleurs de fond des appréciations (NAG 1 à 6), comme lichess. */
const GLYPH_COLORS: Record<number, string> = {
  1: "#22ac38", // !
  2: "#e69f00", // ?
  3: "#168226", // !!
  4: "#df5353", // ??
  5: "#ea45d8", // !?
  6: "#56b4e9", // ?!
};

/** NAG de l'appréciation d'un coup jugé par l'analyse de la partie. */
const JUDGMENT_NAG: Record<Judgment, number> = { inaccuracy: 6, mistake: 2, blunder: 4 };

/**
 * Appréciation à afficher sur la case d'arrivée d'un coup : son NAG 1 à 6, ou à défaut
 * le jugement de l'analyse (`judgment`). `null` s'il n'y a rien à montrer.
 */
export function moveGlyph(square: string, nags: number[] | undefined, judgment?: Judgment): BoardGlyph | null {
  const move = (nags ?? []).find((n) => n >= 1 && n <= 6) ?? (judgment ? JUDGMENT_NAG[judgment] : undefined);
  if (move === undefined) return null;
  return { square, text: nagSign(move).text, color: GLYPH_COLORS[move] };
}
