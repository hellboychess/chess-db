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
/** Notation de la fenêtre Partie : feuille de partie en colonnes, ou texte continu. */
export type NotationStyle = "columns" | "inline";

/** Vitesses de glissement des pièces, de instantané à lent (durée en ms). */
export const pieceSpeeds = [
  { ms: 0, name: "Instantané" },
  { ms: 100, name: "Rapide" },
  { ms: 180, name: "Normal" },
  { ms: 280, name: "Assez lent" },
  { ms: 420, name: "Lent" },
] as const;

export type Settings = {
  theme: Theme;
  pieceSet: PieceSetId;
  boardColors: BoardColors;
  coordinates: boolean;
  /** Durée du glissement des pièces d'une case à l'autre, en ms (0 : instantané). */
  pieceDuration: number;
  listDensity: ListDensity;
  /** En avançant sur un coup qui a des variantes, proposer de choisir la suite. */
  variationMenu: boolean;
  notation: NotationStyle;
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
  pieceDuration: 180,
  listDensity: "compact",
  variationMenu: true,
  notation: "columns",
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
    pieceDuration: pieceSpeeds.some((s) => s.ms === raw.pieceDuration)
      ? (raw.pieceDuration as number)
      : raw.animate === false // réglage d'avant l'étape 14 : glissement oui / non
        ? 0
        : defaults.pieceDuration,
    listDensity: oneOf(raw.listDensity, ["compact", "comfortable"], defaults.listDensity),
    variationMenu: typeof raw.variationMenu === "boolean" ? raw.variationMenu : defaults.variationMenu,
    notation: oneOf(raw.notation, ["columns", "inline"], defaults.notation),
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
