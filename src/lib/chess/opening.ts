// Affichage du nom d'ouverture d'une partie : toujours « nom (ECO) ».

import type { GameHeader } from "$lib/chess/types";
import { t } from "$lib/i18n/index.svelte";

/** « Défense sicilienne, variante Najdorf (B90) » ; le code seul s'il n'y a pas de nom. */
export function openingLabel(h: Pick<GameHeader, "eco" | "opening">): string {
  if (h.opening && h.eco) return `${h.opening} (${h.eco})`;
  return h.opening || h.eco;
}

/** Infobulle : nom lichess d'origine (si le nom est traduit) et origine du code ECO. */
export function openingTitle(h: Pick<GameHeader, "eco" | "ecoDeduced" | "openingDetail">): string {
  const lines: string[] = [];
  if (h.openingDetail) lines.push(t("notation.opening.lichess", { name: h.openingDetail }));
  if (h.eco && h.ecoDeduced) lines.push(t("notation.opening.ecoDeduced", { eco: h.eco }));
  return lines.join("\n");
}
