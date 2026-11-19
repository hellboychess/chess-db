// Disposition d'une fenêtre (taille des zones, zones affichées), mémorisée
// localement par sorte de fenêtre et enregistrée à chaque modification.
// Un stockage indisponible n'empêche rien : la disposition vaut pour la session.

type Layout = Record<string, number | boolean | string>;

const layouts = new Map<string, { value: Layout; reset: () => void }>();

/**
 * Disposition réactive enregistrée sous `chess-db.layout.<name>`. Les valeurs
 * lues sont contrôlées : une clé absente ou d'un autre type reprend sa valeur
 * par défaut.
 */
export function persistedLayout<T extends Layout>(name: string, defaults: T): { value: T; reset: () => void } {
  const existing = layouts.get(name);
  if (existing) return existing as { value: T; reset: () => void };
  const key = `chess-db.layout.${name}`;
  let raw: Record<string, unknown> = {};
  try {
    raw = JSON.parse(localStorage.getItem(key) ?? "{}") ?? {};
  } catch {
    /* stockage indisponible ou illisible */
  }
  const initial = { ...defaults };
  for (const k of Object.keys(defaults) as (keyof T)[]) {
    const v = raw[k as string];
    if (typeof v === typeof defaults[k] && (typeof v !== "number" || (Number.isFinite(v) && v > 0))) {
      initial[k] = v as T[keyof T];
    }
  }
  const value = $state(initial);
  $effect.root(() => {
    $effect(() => {
      const json = JSON.stringify(value);
      try {
        localStorage.setItem(key, json);
      } catch {
        /* stockage indisponible */
      }
    });
  });
  const layout = { value, reset: () => void Object.assign(value, defaults) };
  layouts.set(name, layout);
  return layout;
}
