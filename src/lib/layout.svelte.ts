// Disposition de la fenêtre principale : taille des panneaux et panneaux affichés.
// Mémorisée localement, comme les préférences ; « Réinitialiser la disposition »
// (menu Affichage) revient aux valeurs par défaut.
//
//   ┌──────────────┬────────────────────┬────────────┐
//   │  Échiquier   │  Notation          │  Infos     │  ← hauteur : topHeight
//   ├──────────────┴────────────────────┴────────────┤
//   │  Liste des parties                             │
//   └────────────────────────────────────────────────┘
//      boardWidth                          infoWidth

const KEY = "chess-db.layout";

export type Layout = {
  /** Hauteur de la zone partie (échiquier, notation, infos), en px. */
  topHeight: number;
  /** Largeur de la colonne de l'échiquier, en px. */
  boardWidth: number;
  /** Largeur du panneau Informations, en px. */
  infoWidth: number;
  showInfo: boolean;
  showList: boolean;
};

export const layoutDefaults: Layout = {
  topHeight: 470,
  boardWidth: 430,
  infoWidth: 260,
  showInfo: true,
  showList: true,
};

const num = (v: unknown, fallback: number) => (typeof v === "number" && Number.isFinite(v) && v > 0 ? v : fallback);
const bool = (v: unknown, fallback: boolean) => (typeof v === "boolean" ? v : fallback);

function load(): Layout {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
    return {
      topHeight: num(raw.topHeight, layoutDefaults.topHeight),
      boardWidth: num(raw.boardWidth, layoutDefaults.boardWidth),
      infoWidth: num(raw.infoWidth, layoutDefaults.infoWidth),
      showInfo: bool(raw.showInfo, layoutDefaults.showInfo),
      showList: bool(raw.showList, layoutDefaults.showList),
    };
  } catch {
    return { ...layoutDefaults };
  }
}

export const layout = $state<Layout>(typeof window === "undefined" ? { ...layoutDefaults } : load());

export function saveLayout() {
  try {
    localStorage.setItem(KEY, JSON.stringify(layout));
  } catch {
    /* stockage indisponible */
  }
}

export function resetLayout() {
  Object.assign(layout, layoutDefaults);
}
