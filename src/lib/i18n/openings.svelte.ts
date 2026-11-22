// Noms d'ouvertures traduits à l'affichage (module maison, voir README.md).
//
// Le Rust donne toujours le nom lichess d'origine, en anglais (« Sicilian Defense:
// Najdorf Variation »). La table nom anglais → nom traduit d'une langue est demandée au
// backend la première fois qu'on en a besoin, une seule fois par fenêtre. Tant qu'elle
// n'est pas arrivée (ou si elle n'a pas pu être chargée), le nom anglais s'affiche ; à
// son arrivée, les textes qui appellent openingName() se mettent à jour tout seuls.

import { getOpeningNames } from "$lib/api";
import { openingLocale, type Locale } from "./index.svelte";

/** Tables chargées, par langue (absentes tant qu'elles ne sont pas arrivées). */
let tables = $state.raw<Partial<Record<Locale, Record<string, string>>>>({});
/** Langues déjà demandées au backend (une requête par langue, même si elle échoue). */
const requested = new Set<Locale>();

function load(lang: Locale) {
  if (requested.has(lang)) return;
  requested.add(lang);
  // Asynchrone : la promesse modifie l'état à son arrivée, jamais pendant le rendu.
  getOpeningNames(lang)
    .then((table) => (tables = { ...tables, [lang]: table }))
    .catch(() => {
      /* erreur de chargement : noms anglais */
    });
}

/**
 * Nom d'ouverture à afficher, dans la langue des noms d'ouvertures (réactif : à appeler
 * au moment d'afficher). `lichess` est le nom anglais d'origine.
 */
export function openingName(lichess: string): string {
  if (!lichess) return lichess;
  const lang = openingLocale();
  if (lang === "en") return lichess;
  const table = tables[lang];
  if (!table) {
    load(lang);
    return lichess;
  }
  return table[lichess] ?? lichess;
}

/**
 * `openingName`, une fois la table de la langue arrivée : pour un document écrit en une
 * fois (rapport sur un joueur), qui ne se met pas à jour ensuite.
 */
export async function loadedOpeningName(): Promise<(lichess: string) => string> {
  const lang = openingLocale();
  if (lang !== "en" && !tables[lang]) {
    requested.add(lang);
    try {
      const table = await getOpeningNames(lang);
      tables = { ...tables, [lang]: table };
    } catch {
      /* erreur de chargement : noms anglais */
    }
  }
  return openingName;
}
