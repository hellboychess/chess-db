// Thème de l'interface : sombre par défaut, clair en option.
// Le choix est mémorisé localement ; un stockage indisponible n'empêche rien.

export type Theme = "dark" | "light";

const KEY = "chess-db.theme";

export function storedTheme(): Theme {
  try {
    return localStorage.getItem(KEY) === "light" ? "light" : "dark";
  } catch {
    return "dark";
  }
}

export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    /* stockage indisponible : le thème vaut pour la session */
  }
}
