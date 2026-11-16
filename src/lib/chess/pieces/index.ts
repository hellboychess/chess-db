// Jeux de figurines vectorielles, dessinés en SVG inline (aucun fichier à charger).
// Les couleurs font partie du dessin des figurines : elles ne suivent pas le thème.

import { alpha } from "./alpha";

/** Code de figurine : couleur (w/b) + pièce (K, Q, R, B, N, P), comme `wK` ou `bP`. */
export type PieceCode = `${"w" | "b"}${"K" | "Q" | "R" | "B" | "N" | "P"}`;

export type PieceSet = {
  name: string;
  /** Côté du carré de dessin, en unités SVG. */
  viewBox: number;
  pieces: Record<PieceCode, { fill: string; d: string }[]>;
};

export const pieceSets = { alpha } satisfies Record<string, PieceSet>;
export type PieceSetId = keyof typeof pieceSets;
