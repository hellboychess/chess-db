// Analyse fictive d'une partie pour l'aperçu dans un navigateur : des évaluations
// inventées (mais stables) qui suivent la partie, jugées comme le fait le backend
// (baisse des chances de gain). Elle ne joue pas aux échecs : elle sert à vérifier
// l'interface (courbe, bilan, annotations, progression).

import { legalMoves } from "./movegen";
import { STARTING_FEN } from "$lib/chess/board";
import type {
  BaseReviewEvent,
  Game,
  GameReviewEvent,
  GameSelection,
  Judgment,
  PlayerReport,
  PositionReview,
  Review,
  ReviewEstimate,
  ReviewNote,
  ReviewSettings,
  ReviewView,
} from "$lib/chess/types";

const gameListeners = new Set<(ev: GameReviewEvent) => void>();
const baseListeners = new Set<(ev: BaseReviewEvent) => void>();
const stored = new Map<string, ReviewView>();
let pending: ReviewView | null = null;
let timer: ReturnType<typeof setInterval> | undefined;

const delay = (ms = 40) => new Promise((r) => setTimeout(r, ms));

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

const chances = (cp: number) => 2 / (1 + Math.exp(-0.00368208 * Math.max(-1000, Math.min(1000, cp)))) - 1;

function build(fen: string | null, moves: string[], count: number, settings: ReviewSettings): ReviewView {
  const fens = [fen ?? STARTING_FEN];
  for (const uci of moves) {
    const next = legalMoves(fens[fens.length - 1]).moves.find((m) => m.uci === uci);
    if (!next) break;
    fens.push(next.fen);
  }
  const positions: PositionReview[] = [];
  const report = (): PlayerReport => ({ inaccuracies: 0, mistakes: 0, blunders: 0, acpl: 0, accuracy: 0, phases: [null, null, null] });
  const white = report();
  const black = report();
  const acc: number[][] = [[], []];
  let cp = 20;
  for (let i = 0; i < Math.min(count, fens.length); i++) {
    // Petite marche au hasard, avec de temps en temps une grosse faute.
    const h = hash(fens[i]);
    if (i > 0) cp += ((h % 61) - 30) * (h % 9 === 0 ? 8 : 1);
    cp = Math.max(-1200, Math.min(1200, cp));
    const legal = legalMoves(fens[i]).moves;
    const p: PositionReview = { cp, chances: chances(cp), depth: 18 + (h % 6), best: legal[h % Math.max(1, legal.length)] };
    if (i > 0) {
      const whiteMoved = fens[i - 1].split(" ")[1] === "w";
      const pov = (c: number) => (whiteMoved ? c : -c);
      const drop = pov(positions[i - 1].chances) - pov(p.chances);
      const judgment: Judgment | undefined = drop >= 0.3 ? "blunder" : drop >= 0.2 ? "mistake" : drop >= 0.1 ? "inaccuracy" : undefined;
      p.accuracy = Math.max(0, Math.min(100, 103.1668 * Math.exp(-0.04354 * Math.max(0, drop * 50)) - 2.1669));
      p.loss = Math.max(0, pov((positions[i - 1].cp ?? 0) - cp));
      acc[whiteMoved ? 0 : 1].push(p.accuracy);
      if (judgment) {
        const r = whiteMoved ? white : black;
        r[judgment === "inaccuracy" ? "inaccuracies" : judgment === "mistake" ? "mistakes" : "blunders"]++;
        const best = positions[i - 1].best;
        p.judgment = judgment;
        const word = judgment === "inaccuracy" ? "Imprécision" : judgment === "mistake" ? "Erreur" : "Gaffe";
        p.comment = best ? `${word}. ${best.san} était meilleur.` : `${word}.`;
        p.line = best ? [best] : [];
      }
    }
    positions.push(p);
  }
  const mean = (xs: number[]) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null);
  white.accuracy = mean(acc[0]);
  black.accuracy = mean(acc[1]);
  white.phases = [white.accuracy, white.accuracy, null];
  black.phases = [black.accuracy, black.accuracy, null];
  const n = fens.length;
  const review: Review = {
    positions,
    middlegame: n > 20 ? 16 : null,
    endgame: n > 70 ? n - 20 : null,
    white,
    black,
  };
  return { review, moves: moves.slice(0, n - 1), engine: "Moteur fictif 1.0", settings, date: Date.now() / 1000, stale: false, saved: false };
}

export async function startGameReview(base: string | null, id: number | null, fen: string | null, moves: string[], settings: ReviewSettings) {
  await delay();
  clearInterval(timer);
  const total = moves.length + 1;
  const t0 = Date.now();
  let done = 0;
  timer = setInterval(() => {
    done = Math.min(total, done + 3);
    const view = build(fen, moves, done, settings);
    const finished = done >= total;
    if (finished) {
      clearInterval(timer);
      if (base !== null && id !== null) {
        view.saved = true;
        stored.set(`${base}#${id}`, view);
      } else pending = view;
    }
    gameListeners.forEach((h) => h({ done, total, elapsedMs: Date.now() - t0, view, finished }));
  }, 120);
}

export async function stopReview() {
  clearInterval(timer);
  gameListeners.forEach((h) => h({ done: 0, total: 0, elapsedMs: 0, finished: true, error: "Analyse arrêtée." }));
  baseListeners.forEach((h) => h({ done: 0, total: 0, pliesDone: 0, plies: 0, failed: 0, elapsedMs: 0, finished: true, cancelled: true }));
}

export async function getGameReview(base: string, id: number): Promise<ReviewView | null> {
  await delay();
  return stored.get(`${base}#${id}`) ?? null;
}

export async function attachReview(base: string, id: number): Promise<boolean> {
  await delay();
  if (!pending) return false;
  stored.set(`${base}#${id}`, { ...pending, saved: true });
  pending = null;
  return true;
}

/** Aperçu : efface l'analyse en attente et celle de la partie enregistrée. */
export async function deleteGameReview(base: string | null, id: number | null): Promise<boolean> {
  await delay();
  pending = null;
  if (base === null || id === null) return false;
  return stored.delete(`${base}#${id}`);
}

/** Aperçu : signe et commentaire sur les coups de la ligne principale (sans la variante). */
export async function annotateGame(game: Game, notes: ReviewNote[]): Promise<Game> {
  await delay();
  const nodes = game.nodes.map((n) => ({ ...n }));
  let at = 0;
  for (let ply = 1; nodes[at]?.children.length; ply++) {
    at = nodes[at].children[0];
    const note = notes.find((x) => x.ply === ply);
    const nags = nodes[at].nags ?? [];
    if (!note || nags.some((x) => x >= 1 && x <= 6)) continue;
    nodes[at].nags = [...nags, note.nag];
    nodes[at].commentsAfter = [note.comment, ...(nodes[at].commentsAfter ?? [])];
  }
  return { ...game, nodes };
}

export async function baseReviewEstimate(_base: string, selection: GameSelection | null): Promise<ReviewEstimate> {
  await delay();
  const games = selection?.ranges ? selection.ranges.reduce((a, [s, e]) => a + e - s, 0) : 5000;
  return { games, plies: games * 82, upToDate: 0, upToDatePlies: 0 };
}

export async function startBaseReview(base: string, selection: GameSelection | null, _s: ReviewSettings, workers: number, _redo = false) {
  const est = await baseReviewEstimate(base, selection);
  clearInterval(timer);
  const t0 = Date.now();
  let done = 0;
  timer = setInterval(() => {
    done = Math.min(est.games, done + workers);
    const finished = done >= est.games;
    if (finished) clearInterval(timer);
    const ev = { done, total: est.games, pliesDone: done * 82, plies: est.plies, failed: 0, elapsedMs: Date.now() - t0, finished, cancelled: false };
    baseListeners.forEach((h) => h(ev));
  }, 300);
}

export async function onGameReview(handler: (ev: GameReviewEvent) => void): Promise<() => void> {
  gameListeners.add(handler);
  return () => gameListeners.delete(handler);
}

export async function onBaseReview(handler: (ev: BaseReviewEvent) => void): Promise<() => void> {
  baseListeners.add(handler);
  return () => baseListeners.delete(handler);
}
