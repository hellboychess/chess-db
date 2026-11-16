// Jeux de figurines vectorielles, dessinés en SVG inline (aucun fichier à charger).
// Les couleurs font partie du dessin des figurines : elles ne suivent pas le thème.

import { alpha } from "./alpha";
import { merida } from "./merida";

/** Code de figurine : couleur (w/b) + pièce (K, Q, R, B, N, P), comme `wK` ou `bP`. */
export type PieceCode = `${"w" | "b"}${"K" | "Q" | "R" | "B" | "N" | "P"}`;

export type PiecePath = {
  /** Couleur de remplissage, ou `"gradient"` pour le dégradé du jeu. */
  fill: string;
  d: string;
  stroke?: string;
  strokeWidth?: number;
};

export type PieceSet = {
  name: string;
  /** Côté du carré de dessin, en unités SVG. */
  viewBox: number;
  fillRule?: "nonzero" | "evenodd";
  /** Dégradé blanc → transparent (coordonnées du dessin) utilisé par les tracés `"gradient"`. */
  gradient?: { x1: number; y1: number; x2: number; y2: number };
  pieces: Record<PieceCode, PiecePath[]>;
};

export const pieceSets = { alpha, merida } satisfies Record<string, PieceSet>;
export type PieceSetId = keyof typeof pieceSets;
export const isPieceSetId = (v: unknown): v is PieceSetId => typeof v === "string" && v in pieceSets;
