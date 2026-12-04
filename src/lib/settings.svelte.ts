// Préférences de l'utilisateur, mémorisées localement (fenêtre Paramètres).
// Un stockage indisponible n'empêche rien : les valeurs valent pour la session.
// L'enregistrement est automatique (voir src/routes/+layout.svelte).

import { isPieceSetId, type PieceSetId } from "$lib/chess/pieces";
import type { FigurineStyle } from "$lib/chess/notation";
import type { AiLevel, ReviewProfile } from "$lib/chess/types";
import type { LanguageSetting, Locale, PlainKey } from "$lib/i18n/index.svelte";

const KEY = "chess-db.settings";
/** Ancienne clé du thème (avant l'étape 11), reprise une fois. */
const OLD_THEME_KEY = "chess-db.theme";

export type Theme = "dark" | "light";
export type BoardColors = "brown" | "blue" | "green" | "grey";
export type ListDensity = "compact" | "comfortable";
/** Notation de la fenêtre Partie : feuille de partie en colonnes, ou texte continu. */
export type NotationStyle = "columns" | "inline";

/** Vitesses de glissement des pièces, de instantané à lent (durée en ms ; nom : clé de traduction). */
export const pieceSpeeds = [
  { ms: 0, name: "settings.speed.instant" },
  { ms: 100, name: "settings.speed.fast" },
  { ms: 180, name: "settings.speed.normal" },
  { ms: 280, name: "settings.speed.slowish" },
  { ms: 420, name: "settings.speed.slow" },
] as const satisfies readonly { ms: number; name: PlainKey }[];

export type Settings = {
  /** Langue de l'interface : automatique (langue de Windows), ou une langue précise. */
  language: LanguageSetting;
  /** Langue des noms d'ouvertures : comme l'interface (« ui »), ou une langue précise (noms anglais si « en »). */
  openingLanguage: "ui" | Locale;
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
  /** Figurines et signes de la notation : Unicode, ou la police FigurineCB de ChessBase. */
  figurines: FigurineStyle;
  /** Impression : taille des diagrammes (ajustée à la colonne, ou pourcentage / cm / px de la colonne). */
  diagramSize: DiagramSize;
  /** Impression de plusieurs parties : à la suite les unes des autres, ou une partie par page. */
  printLayout: PrintLayout;
  /** Impression : police des figurines et des signes. `auto` (FigurineCB si installée), `unicode`, ou une famille FigurineCB installée. */
  printFigurines: string;
  /** Construire l'index des positions sans demander (ouverture d'une base, import). */
  autoIndex: boolean;
  /** Fenêtre Base : ne pas montrer les parties supprimées. */
  hideDeleted: boolean;
  /**
   * Base de référence de l'arbre d'ouvertures et de la zone Référence (dossier) ;
   * vide : la base de la partie affichée.
   */
  referenceBase: string;
  /** Moteur de la zone Moteur (identifiant) ; vide : le premier de la liste. */
  engine: string;
  /** Lignes d'analyse de la zone Moteur. */
  engineLines: number;
  /** Flèche du meilleur coup : celui du moteur en marche, ou celui de l'analyse avant un coup jugé. */
  bestArrow: boolean;
  /** Clic droit sur l'échiquier (sans glisser) : reprendre le coup ; sinon, cercle sur la case (comme lichess). */
  rightClickUndo: boolean;
  /** Saisie assistée Heumas : un clic joue le meilleur coup de la pièce ou vers la case ; reprendre puis recliquer propose le suivant. */
  heumas: boolean;
  /** Profondeur de calcul de Heumas, en demi-coups (1 à MAX_HEUMAS_PLY). */
  heumasPly: number;
  /** Analyse assistée : appui long sur une pièce, ses arrivées colorées du vert (meilleur) au rouge (mauvais) selon Heumas. */
  heumasAssist: boolean;
  /** Appréciation du coup affiché (!, ?, !!…) en badge coloré sur l'échiquier, comme lichess. */
  boardGlyphs: boolean;
  /** Fenêtre Partie : barre des signes d'annotation sous la barre d'outils. */
  annotationBar: boolean;
  /** Promotion automatique en dame : pas de choix de la pièce à la promotion. */
  autoQueen: boolean;
  /** Export PGN : `[%eval …]` après chaque coup des parties analysées. */
  exportEvals: boolean;
  /** Son à chaque coup (coup joué ou coup suivant). */
  sound: boolean;
  /** Volume du son des coups, de 0 à 100. */
  soundVolume: number;
  /** Fichiers son choisis par l'utilisateur, par sorte ; vide : son intégré. */
  soundFiles: Record<SoundKind, string>;
  /** Analyse de partie (étape 25) : moteur ("" = celui de la zone Moteur), secondes par coup (0 = un profil), cœurs, Hash en Mo. */
  reviewEngine: string;
  reviewSeconds: number;
  /** Dernier profil d'analyse choisi (utilisé quand `reviewSeconds` vaut 0). */
  reviewProfile: ReviewProfile;
  reviewThreads: number;
  reviewHash: number;
  /** Analyse d'une base : moteurs en parallèle (un cœur chacun). */
  reviewWorkers: number;
  /** Durée mesurée d'une position en qualité Standard avec un cœur, en ms, par moteur (durée estimée). */
  reviewSpeed: Record<string, number>;
  /** Dernier niveau de réflexion choisi pour les commentaires de l'IA. */
  aiLevel: AiLevel;
};

export type DiagramMode = "fit" | "percent" | "cm" | "px";
export type PrintLayout = "continuous" | "perPage";
export type DiagramSize = { mode: DiagramMode; value: number };

/** Largeur de la colonne d'impression, en cm. */
export const COLUMN_CM = 8.05;

/** Valeur par défaut de chaque mode (percent : %, cm, px). */
export const diagramDefaultValue: Record<DiagramMode, number> = { fit: 100, percent: 100, cm: COLUMN_CM, px: 304 };

/** Largeur d'un diagramme imprimé en cm, bornée à [1, COLUMN_CM] ; `undefined` : toute la colonne. */
export function diagramWidthCm(s: { diagramSize: DiagramSize }): number | undefined {
  const { mode, value } = s.diagramSize;
  if (mode === "fit") return undefined;
  const cm = mode === "percent" ? (COLUMN_CM * value) / 100 : mode === "cm" ? value : (value * 2.54) / 96;
  return Math.min(COLUMN_CM, Math.max(1, cm));
}

/** Sons des pièces : coup simple, prise. */
export type SoundKind = "move" | "capture";

/** Lignes d'analyse au plus (comme côté Rust, engine::MAX_LINES). */
export const MAX_ENGINE_LINES = 8;

/** Profondeur de calcul de Heumas au plus, en demi-coups. */
export const MAX_HEUMAS_PLY = 8;

/** Noms des couleurs de cases (clés de traduction). */
export const boardColorNames: Record<BoardColors, PlainKey> = {
  brown: "settings.board.color.brown",
  blue: "settings.board.color.blue",
  green: "settings.board.color.green",
  grey: "settings.board.color.grey",
};

export const defaults: Settings = {
  language: "auto",
  openingLanguage: "ui",
  theme: "dark",
  pieceSet: "alpha",
  boardColors: "brown",
  coordinates: true,
  pieceDuration: 180,
  listDensity: "compact",
  variationMenu: true,
  notation: "columns",
  figurines: "unicode",
  diagramSize: { mode: "fit", value: 100 },
  printLayout: "continuous",
  printFigurines: "auto",
  autoIndex: true,
  hideDeleted: false,
  referenceBase: "",
  engine: "",
  engineLines: 3,
  bestArrow: true,
  rightClickUndo: true,
  heumas: true,
  heumasPly: 4,
  heumasAssist: true,
  boardGlyphs: true,
  annotationBar: true,
  autoQueen: false,
  exportEvals: true,
  sound: true,
  soundVolume: 70,
  soundFiles: { move: "", capture: "" },
  reviewEngine: "",
  reviewSeconds: 0,
  reviewProfile: "balanced",
  reviewThreads: 1,
  reviewHash: 256,
  reviewWorkers: 1,
  reviewSpeed: {},
  aiLevel: "medium",
};

/** Hauteur d'une ligne de la liste de parties, en px. */
export const rowHeight = (d: ListDensity) => (d === "compact" ? 22 : 28);

const oneOf = <T extends string>(v: unknown, values: readonly T[], fallback: T): T =>
  values.includes(v as T) ? (v as T) : fallback;

function loadSoundFiles(raw: Record<string, unknown>): Record<SoundKind, string> {
  const files = (raw.soundFiles ?? {}) as Record<string, unknown>;
  const str = (v: unknown) => (typeof v === "string" ? v : "");
  return {
    // `soundFile` : réglage d'un seul son, d'avant les sons par sorte.
    move: str(files.move) || str(raw.soundFile),
    capture: str(files.capture),
  };
}

const intIn = (v: unknown, min: number, max: number, fallback: number) =>
  Number.isInteger(v) && (v as number) >= min && (v as number) <= max ? (v as number) : fallback;

function loadSpeeds(v: unknown): Record<string, number> {
  const out: Record<string, number> = {};
  if (v && typeof v === "object")
    for (const [k, ms] of Object.entries(v)) if (typeof ms === "number" && ms > 0 && ms < 600_000) out[k] = ms;
  return out;
}

function loadDiagramSize(v: unknown): DiagramSize {
  const o = (v && typeof v === "object" ? v : {}) as Record<string, unknown>;
  const mode = oneOf(o.mode, ["fit", "percent", "cm", "px"] as const, defaults.diagramSize.mode);
  const value = typeof o.value === "number" && Number.isFinite(o.value) && o.value > 0 ? o.value : diagramDefaultValue[mode];
  return { mode, value };
}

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
    language: oneOf(raw.language, ["auto", "fr", "en", "tr"] as const, defaults.language),
    openingLanguage: oneOf(raw.openingLanguage, ["ui", "fr", "en"] as const, defaults.openingLanguage),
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
    figurines: oneOf(raw.figurines, ["unicode", "figurinecb"], defaults.figurines),
    diagramSize: loadDiagramSize(raw.diagramSize),
    printFigurines: typeof raw.printFigurines === "string" && raw.printFigurines ? raw.printFigurines : defaults.printFigurines,
    printLayout: oneOf(raw.printLayout, ["continuous", "perPage"] as const, defaults.printLayout),
    autoIndex: typeof raw.autoIndex === "boolean" ? raw.autoIndex : defaults.autoIndex,
    hideDeleted: typeof raw.hideDeleted === "boolean" ? raw.hideDeleted : defaults.hideDeleted,
    referenceBase: typeof raw.referenceBase === "string" ? raw.referenceBase : defaults.referenceBase,
    engine: typeof raw.engine === "string" ? raw.engine : defaults.engine,
    engineLines:
      Number.isInteger(raw.engineLines) && (raw.engineLines as number) >= 1 && (raw.engineLines as number) <= MAX_ENGINE_LINES
        ? (raw.engineLines as number)
        : defaults.engineLines,
    bestArrow: typeof raw.bestArrow === "boolean" ? raw.bestArrow : defaults.bestArrow,
    rightClickUndo: typeof raw.rightClickUndo === "boolean" ? raw.rightClickUndo : defaults.rightClickUndo,
    heumas: typeof raw.heumas === "boolean" ? raw.heumas : defaults.heumas,
    heumasPly: intIn(raw.heumasPly, 1, MAX_HEUMAS_PLY, defaults.heumasPly),
    heumasAssist: typeof raw.heumasAssist === "boolean" ? raw.heumasAssist : defaults.heumasAssist,
    boardGlyphs: typeof raw.boardGlyphs === "boolean" ? raw.boardGlyphs : defaults.boardGlyphs,
    annotationBar: typeof raw.annotationBar === "boolean" ? raw.annotationBar : defaults.annotationBar,
    autoQueen: typeof raw.autoQueen === "boolean" ? raw.autoQueen : defaults.autoQueen,
    exportEvals: typeof raw.exportEvals === "boolean" ? raw.exportEvals : defaults.exportEvals,
    sound: typeof raw.sound === "boolean" ? raw.sound : defaults.sound,
    soundVolume:
      Number.isInteger(raw.soundVolume) && (raw.soundVolume as number) >= 0 && (raw.soundVolume as number) <= 100
        ? (raw.soundVolume as number)
        : defaults.soundVolume,
    soundFiles: loadSoundFiles(raw),
    reviewEngine: typeof raw.reviewEngine === "string" ? raw.reviewEngine : defaults.reviewEngine,
    reviewSeconds: intIn(raw.reviewSeconds, 0, 300, defaults.reviewSeconds),
    reviewProfile: oneOf(raw.reviewProfile, ["fast", "balanced", "deep"] as const, defaults.reviewProfile),
    reviewThreads: intIn(raw.reviewThreads, 1, 256, defaults.reviewThreads),
    reviewHash: intIn(raw.reviewHash, 1, 65536, defaults.reviewHash),
    reviewWorkers: intIn(raw.reviewWorkers, 1, 64, defaults.reviewWorkers),
    reviewSpeed: loadSpeeds(raw.reviewSpeed),
    aiLevel: oneOf(raw.aiLevel, ["low", "medium", "high"] as const, defaults.aiLevel),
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

// --- Police FigurineCB (ChessBase) ---

/** Nom de famille de la police de figurines de ChessBase (non fournie avec le programme). */
export const FIGURINE_CB_FONT = "FigurineCB AriesSP";

let cbInstalled: boolean | null = null;

/**
 * La police FigurineCB est installée : ses figurines (¢ £ ¤…) n'ont pas la même
 * largeur que dans les polices génériques. Mesuré une fois par fenêtre.
 */
export function figurineCbInstalled(): boolean {
  if (cbInstalled !== null) return cbInstalled;
  if (typeof document === "undefined") return false;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) return (cbInstalled = false);
  const sample = "¢£¤¥¦§±²‡";
  cbInstalled = ["monospace", "serif"].some((generic) => {
    ctx.font = `40px ${generic}`;
    const fallback = ctx.measureText(sample).width;
    ctx.font = `40px "${FIGURINE_CB_FONT}", ${generic}`;
    return ctx.measureText(sample).width !== fallback;
  });
  return cbInstalled;
}

/** Style de figurines à employer : FigurineCB seulement si elle est choisie et installée. */
export const figurineStyle = (): FigurineStyle =>
  settings.figurines === "figurinecb" && figurineCbInstalled() ? "figurinecb" : "unicode";

