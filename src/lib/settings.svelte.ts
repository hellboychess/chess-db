// Préférences de l'utilisateur, mémorisées localement (fenêtre Paramètres).
// Un stockage indisponible n'empêche rien : les valeurs valent pour la session.
// L'enregistrement est automatique (voir src/routes/+layout.svelte).

import { isPieceSetId, type PieceSetId } from "$lib/chess/pieces";

const KEY = "chess-db.settings";
/** Ancienne clé du thème (avant l'étape 11), reprise une fois. */
const OLD_THEME_KEY = "chess-db.theme";

export type Theme = "dark" | "light";
export type BoardColors = "brown" | "blue" | "green" | "grey";
export type ListDensity = "compact" | "comfortable";

export type Settings = {
  theme: Theme;
  pieceSet: PieceSetId;
  boardColors: BoardColors;
  coordinates: boolean;
  /** Glissement des pièces d'une case à l'autre. */
  animate: boolean;
  listDensity: ListDensity;
  /** En avançant sur un coup qui a des variantes, proposer de choisir la suite. */
  variationMenu: boolean;
};

export const boardColorNames: Record<BoardColors, string> = {
  brown: "Bois",
  blue: "Bleu",
  green: "Vert",
  grey: "Gris",
};

export const defaults: Settings = {
  theme: "dark",
  pieceSet: "alpha",
  boardColors: "brown",
  coordinates: true,
  animate: true,
  listDensity: "compact",
  variationMenu: true,
};

/** Hauteur d'une ligne de la liste de parties, en px. */
export const rowHeight = (d: ListDensity) => (d === "compact" ? 22 : 28);

const oneOf = <T extends string>(v: unknown, values: readonly T[], fallback: T): T =>
  values.includes(v as T) ? (v as T) : fallback;

function load(): Settings {
  let raw: Record<string, unknown> = {};
  let oldTheme: string | null = null;
  try {
    raw = JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
    oldTheme = localStorage.getItem(OLD_THEME_KEY);
  } catch {
    /* stockage indisponible ou illisible : valeurs par défaut */
  }
  return {
    theme: oneOf(raw.theme ?? oldTheme, ["dark", "light"], defaults.theme),
    pieceSet: isPieceSetId(raw.pieceSet) ? raw.pieceSet : defaults.pieceSet,
    boardColors: oneOf(raw.boardColors, ["brown", "blue", "green", "grey"], defaults.boardColors),
    coordinates: typeof raw.coordinates === "boolean" ? raw.coordinates : defaults.coordinates,
    animate: typeof raw.animate === "boolean" ? raw.animate : defaults.animate,
    listDensity: oneOf(raw.listDensity, ["compact", "comfortable"], defaults.listDensity),
    variationMenu: typeof raw.variationMenu === "boolean" ? raw.variationMenu : defaults.variationMenu,
  };
}

export const settings = $state<Settings>(typeof window === "undefined" ? { ...defaults } : load());

// Une autre fenêtre a changé les préférences : celle-ci les reprend aussitôt.
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key === KEY) Object.assign(settings, load());
  });
}

/** Enregistre les préférences (appelé à chaque modification). */
export function saveSettings() {
  try {
    localStorage.setItem(KEY, JSON.stringify(settings));
    localStorage.removeItem(OLD_THEME_KEY);
  } catch {
    /* stockage indisponible */
  }
}
