// Moteur fictif pour l'aperçu dans un navigateur : des lignes légales (générateur
// de coups maison) aux évaluations inventées, dont la profondeur augmente comme
// celle d'un vrai moteur. Il ne joue pas aux échecs : il sert à vérifier l'interface.

import { legalMoves } from "./movegen";
import type { AnalysisEvent, AnalysisLine, EngineConfig, EngineInfo, LegalMove } from "$lib/chess/types";

let engines: EngineConfig[] = [
  { id: "fictif", name: "Moteur fictif 1.0", path: "C:\\Moteurs\\fictif.exe", options: { Hash: "256" } },
  // Second moteur (neuronal, d'après son nom) : pour essayer le choix du moteur.
  { id: "fictif-lc0", name: "Lc0 fictif 0.31", path: "C:\\Moteurs\\lc0.exe", options: {} },
];
const changed = new Set<() => void>();
const listeners = new Set<(ev: AnalysisEvent) => void>();
let timer: ReturnType<typeof setInterval> | undefined;

const delay = (ms = 40) => new Promise((r) => setTimeout(r, ms));

export async function listEngines(): Promise<EngineConfig[]> {
  await delay();
  return structuredClone(engines);
}

export async function saveEngines(list: EngineConfig[]): Promise<EngineConfig[]> {
  await delay();
  engines = list.map((e, i) => ({ ...structuredClone(e), id: e.id || `m${Date.now().toString(36)}${i}` }));
  changed.forEach((h) => h());
  return structuredClone(engines);
}

export async function probeEngine(path: string): Promise<EngineInfo> {
  await delay(300);
  if (!/\.exe$/i.test(path)) throw new Error("Ce programme ne répond pas comme un moteur UCI.");
  const name = path.split(/[\\/]/).pop()!.replace(/\.exe$/i, "");
  return {
    name: name === "fictif" ? "Moteur fictif 1.0" : name,
    author: "Chess DB (aperçu)",
    options: [
      { name: "Threads", kind: "spin", default: "1", min: 1, max: 64, vars: [] },
      { name: "Hash", kind: "spin", default: "16", min: 1, max: 32768, vars: [] },
      { name: "MultiPV", kind: "spin", default: "1", min: 1, max: 256, vars: [] },
      { name: "Ponder", kind: "check", default: "false", min: null, max: null, vars: [] },
      { name: "Style", kind: "combo", default: "Normal", min: null, max: null, vars: ["Solide", "Normal", "Agressif"] },
      { name: "SyzygyPath", kind: "string", default: "", min: null, max: null, vars: [] },
      { name: "Clear Hash", kind: "button", default: null, min: null, max: null, vars: [] },
    ],
  };
}

export async function pickEngineFile(): Promise<string | null> {
  await delay();
  return "C:\\Moteurs\\autre-moteur.exe";
}

export async function onEnginesChanged(handler: () => void): Promise<() => void> {
  changed.add(handler);
  return () => changed.delete(handler);
}

export async function onEngineAnalysis(handler: (ev: AnalysisEvent) => void): Promise<() => void> {
  listeners.add(handler);
  return () => listeners.delete(handler);
}

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

/** Ligne fictive : le coup `first`, puis des coups choisis d'après la position. */
function line(first: LegalMove, length: number): LegalMove[] {
  const moves = [first];
  while (moves.length < length) {
    const next = legalMoves(moves[moves.length - 1].fen).moves;
    if (!next.length) break;
    moves.push(next[hash(moves[moves.length - 1].fen) % next.length]);
  }
  return moves;
}

export async function engineAnalyse(engine: string, fen: string, lines: number): Promise<void> {
  await delay(20);
  clearInterval(timer);
  const all = legalMoves(fen).moves;
  const seed = hash(fen);
  const white = fen.split(" ")[1] !== "b";
  const chosen = [...all].sort((a, b) => hash(a.uci + seed) - hash(b.uci + seed)).slice(0, lines);
  let depth = 0;
  const start = Date.now();
  const tick = () => {
    depth++;
    const ms = Date.now() - start;
    const out: AnalysisLine[] = chosen.map((m, i) => {
      const base = ((hash(m.uci + fen) % 120) - 30 - i * 25) * (white ? 1 : -1);
      return { multipv: i + 1, depth, score: { cp: base + ((depth * 7) % 11) - 5 }, moves: line(m, Math.min(4 + depth, 14)) };
    });
    // Les lignes restent rangées de la meilleure à la moins bonne pour le camp qui joue.
    out.sort((a, b) => (white ? b.score.cp! - a.score.cp! : a.score.cp! - b.score.cp!)).forEach((l, i) => (l.multipv = i + 1));
    const nodes = Math.round(1.2e6 * (ms / 1000) + depth * 1000);
    const ev: AnalysisEvent = { fen, engine, depth, seldepth: depth + 6, nodes, nps: 1_200_000, timeMs: ms, lines: out };
    listeners.forEach((h) => h(ev));
    if (depth >= 30) clearInterval(timer);
  };
  if (all.length) timer = setInterval(tick, 350);
  else {
    const end = legalMoves(fen).end === "mat" ? "mat" : "pat";
    listeners.forEach((h) => h({ fen, engine, depth: 0, seldepth: 0, nodes: 0, nps: 0, timeMs: 0, lines: [], end }));
  }
}

export async function engineStop(): Promise<void> {
  clearInterval(timer);
}
