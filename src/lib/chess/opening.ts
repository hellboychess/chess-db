// Affichage du nom d'ouverture d'une partie : toujours « nom (ECO) ».

import type { GameHeader } from "$lib/chess/types";
import { t } from "$lib/i18n/index.svelte";
import { openingName } from "$lib/i18n/openings.svelte";

/** « Défense sicilienne: Variante Najdorf (B90) » ; le code seul s'il n'y a pas de nom. */
export function openingLabel(h: Pick<GameHeader, "eco" | "opening">): string {
  const name = h.opening ? openingName(h.opening) : "";
  if (name && h.eco) return `${name} (${h.eco})`;
  return name || h.eco;
}

/** Infobulle : nom lichess d'origine (si le nom affiché est traduit) et origine du code ECO. */
export function openingTitle(h: Pick<GameHeader, "eco" | "ecoDeduced" | "opening">): string {
  const lines: string[] = [];
  if (h.opening && openingName(h.opening) !== h.opening) lines.push(t("notation.opening.lichess", { name: h.opening }));
  if (h.eco && h.ecoDeduced) lines.push(t("notation.opening.ecoDeduced", { eco: h.eco }));
  return lines.join("\n");
}
