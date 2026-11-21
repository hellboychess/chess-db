// Traduction de l'interface (module maison, sans étape de compilation).
//
//   t("settings.title")                          → « Paramètres »
//   t("settings.notation.cbMissing", { font })   → paramètres entre accolades
//   t("cle.pluriel", { count: 3 })               → { one, other } choisi par Intl.PluralRules
//   fmt(1234567)                                 → « 1 234 567 » en français, « 1,234,567 » en anglais
//   fmt(new Date(), { dateStyle: "long" })       → date selon la langue
//
// La langue suit le réglage `settings.language` : t() et fmt() le lisent, donc un
// composant qui les appelle dans son gabarit se met à jour tout seul quand la langue
// change (« à la volée »), dans toutes les fenêtres (les réglages sont partagés).
// Un texte calculé une fois hors d'un composant (constante de module) ne suivrait
// pas : y garder la clé, et appeler t() au moment d'afficher.

import { settings } from "$lib/settings.svelte";
import { fr } from "./fr";
import { en } from "./en";

/** Langues de l'interface. */
export type Locale = "fr" | "en";
/** Réglage « Langue » : automatique (langue de Windows) ou une langue précise. */
export type LanguageSetting = "auto" | Locale;

import type { Message, Plural } from "./types";
export type { Message, Plural } from "./types";

/** Clés du catalogue de référence (fr.ts). */
export type Key = keyof typeof fr;
/** Un catalogue : exactement les clés de fr.ts. */
export type Catalog = { readonly [K in Key]: Message };
/**
 * Catalogue en cours de traduction : pas de clé inconnue, mais des clés peuvent
 * manquer (le texte français s'affiche alors). Type de en.ts pendant l'extraction
 * des textes (étape L2) ; en.ts repasse en `Catalog` à l'étape L5.
 */
export type PartialCatalog = Partial<Catalog>;

/** Langues proposées, avec leur nom dans leur propre langue et la balise BCP 47 des formats. */
export const locales: Record<Locale, { name: string; tag: string }> = {
  fr: { name: "Français", tag: "fr-FR" },
  en: { name: "English", tag: "en-GB" },
};

export const isLocale = (v: unknown): v is Locale => typeof v === "string" && v in locales;

const catalogs: Record<Locale, PartialCatalog> = { fr, en };

/** Langue de Windows (celle que WebView2 annonce), si elle est proposée ; sinon l'anglais. */
export function systemLocale(): Locale {
  const langs = typeof navigator === "undefined" ? [] : (navigator.languages ?? [navigator.language]);
  for (const l of langs) {
    const base = l.toLowerCase().split("-")[0];
    if (isLocale(base)) return base;
  }
  return "en";
}

/** Langue en vigueur (réactive : lit le réglage). */
export const locale = (): Locale => (settings.language === "auto" ? systemLocale() : settings.language);

// --- Paramètres typés d'après le texte français ---

/** Noms des paramètres d'un texte : « {font} » → "font". */
type Names<S> = S extends `${string}{${infer N}}${infer R}` ? N | Names<R> : never;
type MessageNames<M> = M extends string ? Names<M> : M extends Plural ? Names<M[keyof M] & string> | "count" : never;
type ParamsOf<K extends Key> = MessageNames<(typeof fr)[K]>;
export type Params = Record<string, string | number>;
/** t("cle") sans paramètre ; t("cle", { … }) avec exactement ceux que le texte attend. */
type Args<K extends Key> = [ParamsOf<K>] extends [never] ? [] : [params: Record<ParamsOf<K>, string | number>];
/**
 * Clé d'un texte sans paramètre : type des tables de noms (`Record<…, PlainKey>`),
 * traduites au moment d'afficher par `t(table[id])`.
 */
export type PlainKey = { [K in Key]: [ParamsOf<K>] extends [never] ? K : never }[Key];

// --- Formats ---

const numberFormats = new Map<string, Intl.NumberFormat>();
const dateFormats = new Map<string, Intl.DateTimeFormat>();
const pluralRules = new Map<string, Intl.PluralRules>();
const collators = new Map<string, Intl.Collator>();

function cached<F>(cache: Map<string, F>, tag: string, options: object | undefined, make: () => F): F {
  const id = options ? `${tag}|${JSON.stringify(options)}` : tag;
  let f = cache.get(id);
  if (!f) cache.set(id, (f = make()));
  return f;
}

/**
 * Nombre ou date écrits selon la langue (formats mis en cache) :
 * `fmt(n)`, `fmt(n, { maximumFractionDigits: 1 })`, `fmt(date, { dateStyle: "long" })`.
 */
export function fmt(value: number, options?: Intl.NumberFormatOptions): string;
export function fmt(value: Date, options?: Intl.DateTimeFormatOptions): string;
export function fmt(value: number | Date, options?: Intl.NumberFormatOptions | Intl.DateTimeFormatOptions): string {
  const tag = locales[locale()].tag;
  if (value instanceof Date)
    return cached(dateFormats, tag, options, () => new Intl.DateTimeFormat(tag, options as Intl.DateTimeFormatOptions)).format(value);
  return cached(numberFormats, tag, options, () => new Intl.NumberFormat(tag, options as Intl.NumberFormatOptions)).format(value);
}

/** Comparaison de textes selon la langue (tri des noms). */
export const collator = (options: Intl.CollatorOptions = { sensitivity: "base", numeric: true }): Intl.Collator => {
  const tag = locales[locale()].tag;
  return cached(collators, tag, options, () => new Intl.Collator(tag, options));
};

// --- Traduction ---

/**
 * Texte d'un message dans une langue donnée (sans réactivité ; exporté pour les
 * vérifications). Un paramètre absent laisse « {nom} » visible plutôt que d'échouer.
 */
export function format(message: Message, params: Params | undefined, lang: Locale): string {
  const tag = locales[lang].tag;
  let text: string;
  if (typeof message === "string") text = message;
  else {
    const n = Number(params?.count ?? 0);
    const rule = cached(pluralRules, tag, undefined, () => new Intl.PluralRules(tag)).select(n);
    text = message[rule] ?? message.other;
  }
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const v = params[name];
    if (v === undefined) return whole;
    return typeof v === "number" ? cached(numberFormats, tag, undefined, () => new Intl.NumberFormat(tag)).format(v) : v;
  });
}

/** Texte traduit dans la langue en vigueur (réactif : à appeler au moment d'afficher). */
export function t<K extends Key>(key: K, ...args: Args<K>): string {
  const lang = locale();
  const message = catalogs[lang][key] ?? fr[key] ?? key;
  return format(message, args[0] as Params | undefined, lang);
}

/** Morceau d'un texte découpé par `tParts` : du texte, ou un emplacement à remplir par le gabarit. */
export type Part = string | { slot: string };

/**
 * Texte traduit découpé autour des paramètres non fournis, pour une phrase qui
 * contient du balisage (touches <kbd>, lien…) : le gabarit parcourt les morceaux et
 * dessine lui-même chaque emplacement. La phrase reste entière dans le catalogue.
 *
 *   "lists.games.empty.hint": "Ajoutez des parties (… {keys})."
 *   {#each tParts("lists.games.empty.hint") as part}
 *     {#if typeof part === "string"}{part}{:else}<kbd>Ctrl</kbd>+<kbd>I</kbd>{/if}
 *   {/each}
 */
export function tParts<K extends Key>(key: K, params?: Partial<Record<ParamsOf<K>, string | number>>): Part[] {
  const lang = locale();
  const message = catalogs[lang][key] ?? fr[key] ?? key;
  // Les paramètres absents restent « {nom} » dans le texte : ce sont les emplacements.
  const text = format(message, params as Params | undefined, lang);
  const parts: Part[] = [];
  let last = 0;
  for (const m of text.matchAll(/\{(\w+)\}/g)) {
    if (m.index > last) parts.push(text.slice(last, m.index));
    parts.push({ slot: m[1] });
    last = m.index + m[0].length;
  }
  if (last < text.length) parts.push(text.slice(last));
  return parts;
}
