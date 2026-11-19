// Analyse de toute une partie par un moteur (étape 25) : profils d'analyse, temps fixes,
// durée estimée, signes des jugements et annotations à ajouter à la partie.

import type { EngineConfig, Judgment, MoveNode, ReviewNote, ReviewProfile, ReviewView } from "$lib/chess/types";
import { settings } from "$lib/settings.svelte";

/** Profils d'analyse, du plus rapide au plus profond. */
export const PROFILES: ReviewProfile[] = ["fast", "balanced", "deep"];

export const PROFILE_LABELS: Record<ReviewProfile, string> = { fast: "Rapide", balanced: "Équilibrée", deep: "Profonde" };

/** Durée par position, par rapport au profil Équilibrée. */
export const PROFILE_FACTOR: Record<ReviewProfile, number> = { fast: 0.2, balanced: 1, deep: 10 };

/** Explication de chaque profil, pour un débutant. */
export const PROFILE_HELP: Record<ReviewProfile, string> = {
  fast: "Survol rapide : repère les grosses fautes (gaffes) en quelques secondes par partie, mais peut laisser passer des erreurs plus fines. Idéal pour trier beaucoup de parties.",
  balanced: "Le bon compromis, comparable à l'analyse de lichess : les erreurs et imprécisions sont trouvées de façon fiable. Recommandé.",
  deep: "Analyse très poussée, environ 10 fois plus longue qu'Équilibrée : à réserver à vos parties importantes ou aux positions complexes. Sur une base entière, comptez des heures, voire des jours ; l'ordinateur calcule à plein pendant tout ce temps.",
};

/** Temps fixes proposés, en secondes par coup (quand aucun profil n'est choisi). */
export const QUALITIES = [1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240, 300];

/** Libellé d'une qualité : le profil si `seconds` vaut 0, sinon le temps fixe par coup. */
export function qualityLabel(seconds: number, profile?: ReviewProfile): string {
  if (seconds === 0) return PROFILE_LABELS[profile ?? "balanced"];
  return seconds < 60 ? `${seconds} s par coup` : `${seconds / 60} min par coup`;
}

/** Mémoire du moteur proposée, en Mo. */
export const HASH_SIZES = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192];

/** Durée d'une position au profil Équilibrée avec un cœur, tant qu'aucune analyse ne l'a mesurée. */
const STANDARD_MS = 800;
/** Durée d'une position au profil Équilibrée pour un moteur à réseau de neurones, avant mesure. */
const STANDARD_MS_NEURAL = 400;
/** Nombre de nœuds par position au profil Équilibrée pour un moteur à réseau de neurones (voir Rust). */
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

/**
 * Durée estimée d'une position, en ms. Avec un profil (`seconds` = 0), la durée mesurée
 * du profil Équilibrée est multipliée par le facteur du profil.
 */
export function msPerPosition(
  engine: EngineConfig | undefined,
  seconds: number,
  threads: number,
  profile: ReviewProfile = "balanced",
): number {
  if (seconds > 0) return seconds * 1000 + 30;
  const factor = PROFILE_FACTOR[profile];
  if (!engine) return STANDARD_MS * factor;
  if (isNeural(engine)) return (settings.reviewSpeed[speedKey(engine)] ?? STANDARD_MS_NEURAL) * factor;
  const one = settings.reviewSpeed[engine.id] ?? STANDARD_MS;
  // Plusieurs cœurs n'accélèrent pas tout à fait en proportion.
  return (one / Math.pow(Math.max(1, threads), 0.8)) * factor;
}

/** Retient la vitesse mesurée d'une analyse (pour les estimations suivantes), ramenée au profil Équilibrée. */
export function rememberSpeed(
  engine: EngineConfig | undefined,
  threads: number,
  positions: number,
  elapsedMs: number,
  profile: ReviewProfile = "balanced",
) {
  if (!engine || positions < 10 || elapsedMs <= 0) return;
  // Un moteur neuronal n'accélère pas avec les cœurs (il tourne sur la carte graphique).
  const neural = isNeural(engine);
  const one = ((elapsedMs / positions) * (neural ? 1 : Math.pow(Math.max(1, threads), 0.8))) / PROFILE_FACTOR[profile];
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
