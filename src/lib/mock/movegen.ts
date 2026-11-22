// Générateur de coups minimal pour l'aperçu navigateur (hors Tauri) : reproduit
// les commandes legal_moves et check_position du backend Rust (shakmaty), qui
// font foi dans l'application. Échecs standard uniquement (pas de Chess960).

import type { CheckedPosition, HeumasMove, HeumasRanking, LegalMove, PositionMoves } from "$lib/chess/types";

type Side = "w" | "b";
type Pos = { b: string[]; turn: Side; castling: string; ep: number; half: number; full: number };
type Move = { from: number; to: number; promo?: string; castle?: boolean; ep?: boolean };

const FILES = "abcdefgh";
const sqName = (s: number) => FILES[s % 8] + (Math.floor(s / 8) + 1);
const file = (s: number) => s % 8;
const rank = (s: number) => Math.floor(s / 8);
const sideOf = (p: string): Side | null => (p === "." ? null : p === p.toUpperCase() ? "w" : "b");
const other = (s: Side): Side => (s === "w" ? "b" : "w");

function parse(fen: string): Pos {
  const [placement, turn = "w", castling = "-", ep = "-", half = "0", full = "1"] = fen.trim().split(/\s+/);
  const rows = placement.split("/");
  if (rows.length !== 8) throw new Error("FEN illisible : il faut 8 rangées");
  const b = Array<string>(64).fill(".");
  rows.forEach((row, i) => {
    let f = 0;
    for (const ch of row) {
      if (/[1-8]/.test(ch)) f += Number(ch);
      else if (/[pnbrqkPNBRQK]/.test(ch) && f < 8) b[(7 - i) * 8 + f++] = ch;
      else throw new Error(`FEN illisible : caractère « ${ch} »`);
    }
    if (f !== 8) throw new Error("FEN illisible : rangée incomplète");
  });
  if (turn !== "w" && turn !== "b") throw new Error("FEN illisible : trait");
  const epSq = ep === "-" ? -1 : FILES.indexOf(ep[0]) + (Number(ep[1]) - 1) * 8;
  return { b, turn, castling: castling === "-" ? "" : castling, ep: epSq, half: Number(half) || 0, full: Number(full) || 1 };
}

function toFen(p: Pos): string {
  const rows: string[] = [];
  for (let r = 7; r >= 0; r--) {
    let row = "";
    let n = 0;
    for (let f = 0; f < 8; f++) {
      const c = p.b[r * 8 + f];
      if (c === ".") n++;
      else {
        if (n) row += n;
        n = 0;
        row += c;
      }
    }
    rows.push(row + (n || ""));
  }
  // Comme EnPassantMode::Legal : la case n'est écrite que si une prise est possible.
  const ep = p.ep >= 0 && legal(p).some((m) => m.ep) ? sqName(p.ep) : "-";
  return `${rows.join("/")} ${p.turn} ${p.castling || "-"} ${ep} ${p.half} ${p.full}`;
}

const KNIGHT = [[1, 2], [2, 1], [2, -1], [1, -2], [-1, -2], [-2, -1], [-2, 1], [-1, 2]];
const KING = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];
const ROOK = [[1, 0], [-1, 0], [0, 1], [0, -1]];
const BISHOP = [[1, 1], [1, -1], [-1, 1], [-1, -1]];
const at = (s: number, df: number, dr: number) => {
  const f = file(s) + df;
  const r = rank(s) + dr;
  return f < 0 || f > 7 || r < 0 || r > 7 ? -1 : r * 8 + f;
};

/** La case `s` est attaquée par le camp `by`. */
function attacked(p: Pos, s: number, by: Side): boolean {
  const is = (t: number, piece: string) => t >= 0 && p.b[t] === (by === "w" ? piece.toUpperCase() : piece);
  const dir = by === "w" ? -1 : 1; // un pion blanc attaque vers le haut : il est une rangée plus bas
  if (is(at(s, -1, dir), "p") || is(at(s, 1, dir), "p")) return true;
  if (KNIGHT.some(([f, r]) => is(at(s, f, r), "n"))) return true;
  if (KING.some(([f, r]) => is(at(s, f, r), "k"))) return true;
  const ray = (dirs: number[][], pieces: string) =>
    dirs.some(([f, r]) => {
      for (let t = at(s, f, r); t >= 0; t = at(t, f, r)) {
        if (p.b[t] === ".") continue;
        return [...pieces].some((x) => is(t, x));
      }
      return false;
    });
  return ray(ROOK, "rq") || ray(BISHOP, "bq");
}

const kingOf = (p: Pos, s: Side) => p.b.indexOf(s === "w" ? "K" : "k");
const inCheck = (p: Pos, s: Side) => {
  const k = kingOf(p, s);
  return k >= 0 && attacked(p, k, other(s));
};

function pseudo(p: Pos): Move[] {
  const out: Move[] = [];
  const me = p.turn;
  const push = (from: number, to: number, extra: Partial<Move> = {}) => {
    const pawn = p.b[from].toLowerCase() === "p";
    if (pawn && (rank(to) === 7 || rank(to) === 0)) for (const promo of "qrbn") out.push({ from, to, promo });
    else out.push({ from, to, ...extra });
  };
  for (let s = 0; s < 64; s++) {
    const piece = p.b[s];
    if (sideOf(piece) !== me) continue;
    const kind = piece.toLowerCase();
    const free = (t: number) => t >= 0 && p.b[t] === ".";
    const enemy = (t: number) => t >= 0 && sideOf(p.b[t]) === other(me);
    if (kind === "p") {
      const d = me === "w" ? 1 : -1;
      const one = at(s, 0, d);
      if (free(one)) {
        push(s, one);
        const two = at(s, 0, 2 * d);
        if (rank(s) === (me === "w" ? 1 : 6) && free(two)) push(s, two);
      }
      for (const df of [-1, 1]) {
        const t = at(s, df, d);
        if (enemy(t)) push(s, t);
        else if (t >= 0 && t === p.ep) push(s, t, { ep: true });
      }
    } else if (kind === "n" || kind === "k") {
      for (const [f, r] of kind === "n" ? KNIGHT : KING) {
        const t = at(s, f, r);
        if (free(t) || enemy(t)) push(s, t);
      }
    } else {
      const dirs = kind === "r" ? ROOK : kind === "b" ? BISHOP : [...ROOK, ...BISHOP];
      for (const [f, r] of dirs)
        for (let t = at(s, f, r); t >= 0; t = at(t, f, r)) {
          if (free(t)) push(s, t);
          else {
            if (enemy(t)) push(s, t);
            break;
          }
        }
    }
  }
  // Roques : roi et tour en place, cases libres, roi jamais en prise.
  const home = me === "w" ? 4 : 60;
  if (p.b[home] === (me === "w" ? "K" : "k") && !attacked(p, home, other(me))) {
    const rook = me === "w" ? "R" : "r";
    const can = (right: string, rookSq: number, empty: number[], safe: number[], to: number) => {
      if (!p.castling.includes(me === "w" ? right.toUpperCase() : right)) return;
      if (p.b[rookSq] !== rook || empty.some((t) => p.b[t] !== ".")) return;
      if (safe.some((t) => attacked(p, t, other(me)))) return;
      out.push({ from: home, to, castle: true });
    };
    can("k", home + 3, [home + 1, home + 2], [home + 1, home + 2], home + 2);
    can("q", home - 4, [home - 1, home - 2, home - 3], [home - 1, home - 2], home - 2);
  }
  return out;
}

function apply(p: Pos, m: Move): Pos {
  const b = [...p.b];
  const piece = b[m.from];
  const capture = b[m.to] !== "." || !!m.ep;
  b[m.to] = m.promo ? (p.turn === "w" ? m.promo.toUpperCase() : m.promo) : piece;
  b[m.from] = ".";
  if (m.ep) b[m.to + (p.turn === "w" ? -8 : 8)] = ".";
  if (m.castle) {
    const kingSide = m.to > m.from;
    const rookFrom = kingSide ? m.from + 3 : m.from - 4;
    b[kingSide ? m.from + 1 : m.from - 1] = b[rookFrom];
    b[rookFrom] = ".";
  }
  let castling = p.castling;
  const drop = (chars: string) => (castling = [...castling].filter((c) => !chars.includes(c)).join(""));
  if (piece === "K") drop("KQ");
  if (piece === "k") drop("kq");
  for (const [sq, c] of [[0, "Q"], [7, "K"], [56, "q"], [63, "k"]] as const) if (m.from === sq || m.to === sq) drop(c);
  const pawn = piece.toLowerCase() === "p";
  return {
    b,
    turn: other(p.turn),
    castling,
    ep: pawn && Math.abs(m.to - m.from) === 16 ? (m.from + m.to) / 2 : -1,
    half: pawn || capture ? 0 : p.half + 1,
    full: p.turn === "b" ? p.full + 1 : p.full,
  };
}

const legal = (p: Pos) => pseudo(p).filter((m) => !inCheck(apply(p, m), p.turn));

function san(p: Pos, m: Move, all: Move[]): string {
  const piece = p.b[m.from].toUpperCase();
  const after = apply(p, m);
  let s: string;
  if (m.castle) s = m.to > m.from ? "O-O" : "O-O-O";
  else {
    const capture = p.b[m.to] !== "." || m.ep;
    if (piece === "P") s = (capture ? FILES[file(m.from)] + "x" : "") + sqName(m.to) + (m.promo ? "=" + m.promo.toUpperCase() : "");
    else {
      const rivals = all.filter((o) => o.to === m.to && o.from !== m.from && p.b[o.from] === p.b[m.from]);
      let dis = "";
      if (rivals.length) {
        if (!rivals.some((o) => file(o.from) === file(m.from))) dis = FILES[file(m.from)];
        else if (!rivals.some((o) => rank(o.from) === rank(m.from))) dis = String(rank(m.from) + 1);
        else dis = sqName(m.from);
      }
      s = piece + dis + (capture ? "x" : "") + sqName(m.to);
    }
  }
  if (inCheck(after, after.turn)) s += legal(after).length ? "+" : "#";
  return s;
}

export function legalMoves(fen: string): PositionMoves {
  const p = parse(fen);
  const all = legal(p);
  const moves: LegalMove[] = all.map((m) => ({
    uci: sqName(m.from) + sqName(m.to) + (m.promo ?? ""),
    san: san(p, m, all),
    from: sqName(m.from),
    to: sqName(m.to),
    ...(m.promo ? { promotion: m.promo as LegalMove["promotion"] } : {}),
    fen: toFen(apply(p, m)),
  }));
  const pieces = p.b.filter((c) => c !== "." && c.toLowerCase() !== "k");
  const end = !all.length
    ? inCheck(p, p.turn)
      ? "mat"
      : "pat"
    : pieces.length === 0 || (pieces.length === 1 && "nNbB".includes(pieces[0]))
      ? "matériel insuffisant"
      : undefined;
  return { fen: toFen(p), moves, ...(end ? { end } : {}) };
}

export function checkPosition(fen: string): CheckedPosition {
  const p = parse(fen);
  const problems: string[] = [];
  const count = (c: string) => p.b.filter((x) => x === c).length;
  if (p.b.every((c) => c === ".")) problems.push("l'échiquier est vide");
  else if (!count("K") || !count("k")) problems.push("il manque un roi");
  if (count("K") > 1 || count("k") > 1) problems.push("un camp a plusieurs rois");
  if ([...p.b.slice(0, 8), ...p.b.slice(56)].some((c) => c.toLowerCase() === "p"))
    problems.push("un pion est sur la première ou la dernière rangée");
  if (!problems.length && inCheck(p, other(p.turn))) problems.push("le camp qui n'a pas le trait est en échec");
  if (problems.length) {
    const s = problems.join(", ");
    throw new Error(s[0].toUpperCase() + s.slice(1));
  }
  const warnings: string[] = [];
  const valid = [...p.castling].filter((c) => {
    const white = c === c.toUpperCase();
    const king = white ? 4 : 60;
    const rookSq = (c.toLowerCase() === "k" ? 7 : 0) + (white ? 0 : 56);
    return p.b[king] === (white ? "K" : "k") && p.b[rookSq] === (white ? "R" : "r");
  });
  if (valid.length !== p.castling.length) warnings.push("Droits de roque impossibles retirés.");
  p.castling = valid.join("");
  return { fen: toFen(p), warnings };
}

// Valeurs des pièces (centipions) pour l'aperçu Heumas ; le roi ne compte pas.
const HEUMAS_VALUE: Record<string, number> = { p: 100, n: 320, b: 330, r: 500, q: 900, k: 0 };

/**
 * Classement Heumas pour l'aperçu navigateur. Ce n'est qu'une approximation sans
 * recherche (pas de vrai moteur hors de l'application) : prise de la pièce d'arrivée,
 * bonus de promotion en dame, léger malus pour la pièce qui joue. Seuls les coups
 * légaux sont gardés ; le paramètre `_ply` est ignoré.
 */
export function heumasRank(fen: string, moves: string[], _ply: number): HeumasRanking {
  const board = parse(fen).b;
  const legalUci = new Set(legalMoves(fen).moves.map((m) => m.uci));
  const seen = new Set<string>();
  const scored: HeumasMove[] = [];
  const square = (name: string) => FILES.indexOf(name[0]) + (Number(name[1]) - 1) * 8;
  for (const uci of moves) {
    if (!legalUci.has(uci) || seen.has(uci)) continue;
    seen.add(uci);
    const mover = board[square(uci.slice(0, 2))].toLowerCase();
    const captured = board[square(uci.slice(2, 4))];
    const gain = captured === "." ? 0 : HEUMAS_VALUE[captured.toLowerCase()] * 10;
    const promo = uci.length === 5 && uci[4] === "q" ? 800 : 0;
    scored.push({ uci, score: gain + promo - HEUMAS_VALUE[mover] / 10 });
  }
  // Tri décroissant ; Array.prototype.sort est stable, l'ordre d'entrée est conservé à égalité.
  scored.sort((a, b) => b.score - a.score);
  return { moves: scored, depth: 1 };
}
