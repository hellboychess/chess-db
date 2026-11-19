// Analyse de toute une partie par un moteur (étape 25) : qualités proposées, durée
// estimée, signes des jugements et annotations à ajouter à la partie.

import type { EngineConfig, Judgment, MoveNode, ReviewNote, ReviewView } from "$lib/chess/types";
import { settings } from "$lib/settings.svelte";

/** Qualités proposées : 0 = Standard (nombre fixe de nœuds), puis secondes par coup. */
export const QUALITIES = [0, 1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240, 300];

export function qualityLabel(seconds: number): string {
  if (seconds === 0) return "Standard";
  return seconds < 60 ? `${seconds} s par coup` : `${seconds / 60} min par coup`;
}

/** Mémoire du moteur proposée, en Mo. */
export const HASH_SIZES = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192];

/** Durée d'une position en qualité Standard avec un cœur, tant qu'aucune analyse ne l'a mesurée. */
const STANDARD_MS = 800;
/** Durée d'une position en Standard pour un moteur à réseau de neurones, avant mesure. */
const STANDARD_MS_NEURAL = 400;
/** Nombre de nœuds par position en Standard pour un moteur à réseau de neurones (voir Rust). */
const STANDARD_NODES_NEURAL = 20000;

/** Moteur à réseau de neurones (Lc0, Leela), d'après son nom ou le nom de son programme. */
export function isNeural(e: EngineConfig | undefined): boolean {
  if (!e) return false;
  const file = e.path.split(/[/\\]/).pop() ?? "";
  return [e.name, file].some((s) => {
    const l = s.toLowerCase();
    return l.includes("lc0") || l.includes("leela");
  });
}

/** Clé des vitesses mesurées : un moteur neuronal est mesuré avec son propre budget de nœuds. */
const speedKey = (e: EngineConfig) => (isNeural(e) ? `${e.id}@${STANDARD_NODES_NEURAL}` : e.id);

/** Durée estimée d'une position, en ms. */
export function msPerPosition(engine: EngineConfig | undefined, seconds: number, threads: number): number {
  if (seconds > 0) return seconds * 1000 + 30;
  if (!engine) return STANDARD_MS;
  if (isNeural(engine)) return settings.reviewSpeed[speedKey(engine)] ?? STANDARD_MS_NEURAL;
  const one = settings.reviewSpeed[engine.id] ?? STANDARD_MS;
  // Plusieurs cœurs n'accélèrent pas tout à fait en proportion.
  return one / Math.pow(Math.max(1, threads), 0.8);
}

/** Retient la vitesse mesurée d'une analyse Standard (pour les estimations suivantes). */
export function rememberSpeed(engine: EngineConfig | undefined, threads: number, positions: number, elapsedMs: number) {
  if (!engine || positions < 10 || elapsedMs <= 0) return;
  // Un moteur neuronal n'accélère pas avec les cœurs (il tourne sur la carte graphique).
  const neural = isNeural(engine);
  const one = (elapsedMs / positions) * (neural ? 1 : Math.pow(Math.max(1, threads), 0.8));
  settings.reviewSpeed = { ...settings.reviewSpeed, [speedKey(engine)]: Math.round(one) };
}

/** « 45 s », « 3 min », « 1 h 20 min », « 3 j 4 h ». */
export function formatDuration(ms: number): string {
  const s = Math.max(1, Math.round(ms / 1000));
  if (s < 60) return `${s} s`;
  const min = Math.round(s / 60);
  if (min < 60) return `${min} min`;
  const h = Math.floor(min / 60);
  if (h < 48) return min % 60 ? `${h} h ${min % 60} min` : `${h} h`;
  const d = Math.floor(h / 24);
  return h % 24 ? `${d} j ${h % 24} h` : `${d} j`;
}

/** Au-delà, la durée est annoncée comme longue avant de lancer l'analyse d'une base. */
export const LONG_REVIEW_MS = 60 * 60 * 1000;

export const judgmentSign: Record<Judgment, string> = { inaccuracy: "?!", mistake: "?", blunder: "??" };
export const judgmentNag: Record<Judgment, number> = { inaccuracy: 6, mistake: 2, blunder: 4 };
/** Classe de couleur des signes (celles de la notation). */
export const judgmentClass: Record<Judgment, string> = { inaccuracy: "nag-dubious", mistake: "nag-mistake", blunder: "nag-blunder" };

/** Nœuds de la ligne principale : position de départ, puis un par demi-coup. */
export function mainLine(nodes: MoveNode[]): number[] {
  const out = nodes.length ? [0] : [];
  let n = 0;
  while (nodes[n]?.children.length) {
    n = nodes[n].children[0];
    out.push(n);
  }
  return out;
}

/** Demi-coups communs à l'analyse et à la ligne principale affichée. */
export function matchingPlies(view: ReviewView, nodes: MoveNode[], line: number[]): number {
  let k = 0;
  while (k < view.moves.length && k + 1 < line.length && nodes[line[k + 1]].uci === view.moves[k]) k++;
  return k;
}

/** Annotations à ajouter à la partie : une par coup jugé. */
export function reviewNotes(view: ReviewView): ReviewNote[] {
  const notes: ReviewNote[] = [];
  view.review.positions.forEach((p, ply) => {
    if (!p.judgment || ply === 0) return;
    notes.push({ ply, nag: judgmentNag[p.judgment], comment: p.comment ?? "", line: (p.line ?? []).map((m) => m.uci) });
  });
  return notes;
}

/** « 19 novembre 2026 ». */
export const reviewDate = (secs: number) =>
  new Date(secs * 1000).toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" });
