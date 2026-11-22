// Recherche de position demandée depuis une fenêtre Partie : la position est
// déposée dans le stockage local (partagé par les fenêtres du programme), puis la
// fenêtre de la base est ouverte ou ramenée devant. La fenêtre Base la reprend à
// son ouverture, ou aussitôt par l'évènement « storage » si elle était déjà ouverte.

import { openBaseWindow } from "$lib/api";
import { figurine } from "$lib/chess/notation";
import type { MoveNode } from "$lib/chess/types";
import { t } from "$lib/i18n/index.svelte";

const KEY = "chessdb.positionSearch";
/** Une demande plus ancienne est ignorée (fenêtre ouverte bien plus tard). */
const MAX_AGE_MS = 20_000;

export type PositionRequest = { base: string; fen: string; label: string; at: number };

/** « 1.e4 c5 2.♘f3 » : coups qui mènent au nœud `n` (variantes comprises). */
export function movesLabel(nodes: MoveNode[], n: number): string {
  const path: MoveNode[] = [];
  for (let i: number | null = n; i !== null && i > 0; i = nodes[i]?.parent ?? null) path.unshift(nodes[i]);
  if (!path.length) return t("search.position.start");
  return path
    .map((m, i) => (m.white ? `${m.number}.${figurine(m.san)}` : i === 0 ? `${m.number}…${figurine(m.san)}` : figurine(m.san)))
    .join(" ");
}

/** Demande à la fenêtre de la base `base` de filtrer sa liste sur la position `fen`. */
export async function requestPositionSearch(base: string, fen: string, label: string): Promise<void> {
  const req: PositionRequest = { base, fen, label, at: Date.now() };
  try {
    localStorage.setItem(KEY, JSON.stringify(req));
  } catch {
    return;
  }
  await openBaseWindow(base);
}

/** Demande en attente pour cette base (et l'efface), ou null. */
export function takePositionSearch(base: string): PositionRequest | null {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const req = JSON.parse(raw) as PositionRequest;
    if (req.base !== base || Date.now() - req.at > MAX_AGE_MS) return null;
    localStorage.removeItem(KEY);
    return req;
  } catch {
    return null;
  }
}

/** Écoute les demandes faites depuis d'autres fenêtres ; renvoie la fonction d'arrêt. */
export function onPositionSearch(base: () => string, handler: (req: PositionRequest) => void): () => void {
  const listener = (e: StorageEvent) => {
    if (e.key !== KEY || !e.newValue) return;
    const req = takePositionSearch(base());
    if (req) handler(req);
  };
  window.addEventListener("storage", listener);
  return () => window.removeEventListener("storage", listener);
}
