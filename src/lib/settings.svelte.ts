// Préférences de l'utilisateur, mémorisées localement.
// Un stockage indisponible n'empêche rien : les valeurs valent pour la session.
// (Le thème a son propre module, src/lib/theme.ts.)

import { isPieceSetId, type PieceSetId } from "$lib/chess/pieces";

const KEY = "chess-db.settings";

type Settings = { pieceSet: PieceSetId };
const defaults: Settings = { pieceSet: "alpha" };

function load(): Settings {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { pieceSet: isPieceSetId(raw?.pieceSet) ? raw.pieceSet : defaults.pieceSet };
  } catch {
    return { ...defaults };
  }
}

export const settings = $state<Settings>(typeof window === "undefined" ? { ...defaults } : load());

/** Enregistre les préférences ; à appeler après une modification. */
export function saveSettings() {
  try {
    localStorage.setItem(KEY, JSON.stringify(settings));
  } catch {
    /* stockage indisponible */
  }
}
