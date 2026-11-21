// Utilitaires d'affichage : lecture de FEN, cases, suivi des pièces d'une position à l'autre.
// Aucune règle du jeu ici : la légalité est calculée côté Rust (shakmaty).

import type { PieceCode } from "./pieces";

export type Color = "white" | "black";
/** Case de 0 (a1) à 63 (h8) : index = rang * 8 + colonne. */
export type Square = number;

export const FILES = "abcdefgh";

export const STARTING_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

export const squareName = (sq: Square) => `${FILES[sq % 8]}${Math.floor(sq / 8) + 1}`;

export function parseSquare(name: string): Square | null {
  const file = FILES.indexOf(name[0]);
  const rank = Number(name[1]) - 1;
  if (name.length !== 2 || file < 0 || !(rank >= 0 && rank < 8)) return null;
  return rank * 8 + file;
}

/** Cases de départ et d'arrivée d'un coup UCI (`e2e4`, `e7e8q`). */
export function parseUci(uci: string): [Square, Square] | null {
  const from = parseSquare(uci.slice(0, 2));
  const to = parseSquare(uci.slice(2, 4));
  return from === null || to === null ? null : [from, to];
}

export type Placement = Map<Square, PieceCode>;

/** Placement des pièces (premier champ de la FEN). Lève une erreur si la FEN est illisible. */
export function parsePlacement(fen: string): Placement {
  const board = fen.trim().split(/\s+/)[0];
  const ranks = board.split("/");
  if (ranks.length !== 8) throw new Error(`FEN invalide : ${fen}`);
  const out: Placement = new Map();
  ranks.forEach((row, i) => {
    const rank = 7 - i;
    let file = 0;
    for (const ch of row) {
      if (ch >= "1" && ch <= "8") {
        file += Number(ch);
      } else {
        const piece = ch.toUpperCase();
        if (!"KQRBNP".includes(piece) || file > 7) throw new Error(`FEN invalide : ${fen}`);
        out.set(rank * 8 + file, `${ch === piece ? "w" : "b"}${piece}` as PieceCode);
        file++;
      }
    }
    if (file !== 8) throw new Error(`FEN invalide : ${fen}`);
  });
  return out;
}

/** Premier champ de la FEN pour un placement. */
export function placementToFen(placement: Placement): string {
  const rows: string[] = [];
  for (let rank = 7; rank >= 0; rank--) {
    let row = "";
    let empty = 0;
    for (let file = 0; file < 8; file++) {
      const p = placement.get(rank * 8 + file);
      if (!p) {
        empty++;
        continue;
      }
      if (empty) row += empty;
      empty = 0;
      row += p[0] === "w" ? p[1] : p[1].toLowerCase();
    }
    rows.push(row + (empty ? empty : ""));
  }
  return rows.join("/");
}

/** Camp au trait (deuxième champ de la FEN). */
export const turnOf = (fen: string): Color => (fen.trim().split(/\s+/)[1] === "b" ? "black" : "white");

/** Case du roi du camp donné, s'il est sur l'échiquier. */
export function kingSquare(placement: Placement, color: Color): Square | null {
  const code = color === "white" ? "wK" : "bK";
  for (const [sq, p] of placement) if (p === code) return sq;
  return null;
}

/** Pièce affichée, avec un identifiant stable tant qu'elle reste sur l'échiquier. */
export type TrackedPiece = { id: number; code: PieceCode; square: Square };

const distance = (a: Square, b: Square) =>
  Math.max(Math.abs((a % 8) - (b % 8)), Math.abs(Math.floor(a / 8) - Math.floor(b / 8)));

let nextId = 1;

/**
 * Associe les pièces d'une nouvelle position à celles de la précédente, pour que
 * l'affichage puisse les faire glisser : une pièce restée sur sa case garde son
 * identifiant, puis chaque pièce déplacée reprend celui de la pièce de même type
 * la plus proche. Les pièces sans correspondance (prises, promotions) apparaissent
 * ou disparaissent simplement.
 */
export function trackPieces(prev: TrackedPiece[], next: Placement): TrackedPiece[] {
  const out: TrackedPiece[] = [];
  const left = new Map<number, TrackedPiece>(prev.map((p) => [p.id, p]));
  const pending: [Square, PieceCode][] = [];

  for (const [square, code] of next) {
    const same = prev.find((p) => p.square === square && p.code === code);
    if (same && left.has(same.id)) {
      left.delete(same.id);
      out.push({ id: same.id, code, square });
    } else {
      pending.push([square, code]);
    }
  }
  for (const [square, code] of pending) {
    let best: TrackedPiece | null = null;
    for (const p of left.values()) {
      if (p.code === code && (!best || distance(p.square, square) < distance(best.square, square))) best = p;
    }
    if (best) left.delete(best.id);
    out.push({ id: best ? best.id : nextId++, code, square });
  }
  // Ordre d'avant conservé (nouvelles pièces à la fin) : une pièce déplacée garde sa
  // place dans le DOM. Si son élément était déplacé, le navigateur annulerait la
  // transition CSS et la pièce sauterait au lieu de glisser.
  const rank = new Map(prev.map((p, i) => [p.id, i]));
  return out.sort((a, b) => (rank.get(a.id) ?? Infinity) - (rank.get(b.id) ?? Infinity) || a.id - b.id);
}
