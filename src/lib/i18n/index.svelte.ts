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
import { tr } from "./tr";

/** Langues de l'interface. */
export type Locale = "fr" | "en" | "tr";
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

/**
 * Langues proposées, avec leur nom dans leur propre langue, la balise BCP 47 des formats
 * et `openings` : noms d'ouvertures disponibles dans cette langue (l'anglais = noms
 * lichess d'origine ; sinon un fichier lichess_<langue>.tsv côté Rust).
 */
export const locales: Record<Locale, { name: string; tag: string; openings: boolean }> = {
  fr: { name: "Français", tag: "fr-FR", openings: true },
  en: { name: "English", tag: "en-GB", openings: true },
  tr: { name: "Türkçe", tag: "tr-TR", openings: false },
};

export const isLocale = (v: unknown): v is Locale => typeof v === "string" && v in locales;

const catalogs: Record<Locale, PartialCatalog> = { fr, en, tr };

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

/** Langue des noms d'ouvertures (réactive) : celle de l'interface, sauf réglage précis. */
export const openingLocale = (): Locale => {
  const lang = settings.openingLanguage === "ui" ? locale() : settings.openingLanguage;
  return locales[lang].openings ? lang : "en"; // pas de noms dans cette langue : noms lichess
};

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

/**
 * Minuscules selon la langue : à utiliser pour un libellé inséré dans une phrase
 * (en turc, « I » devient « ı » et « İ » devient « i », ce que toLowerCase() ignore).
 */
export const lower = (text: string): string => text.toLocaleLowerCase(locales[locale()].tag);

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

// --- Messages venant du Rust ---
//
// Le Rust envoie une clé de la section `backend.` et ses paramètres, encodés en
// JSON dans une chaîne : {"$msg":"backend.engine.notFound","path":"…"} (voir
// src-tauri/src/i18n.rs). api.ts traduit ces chaînes à leur arrivée (réponses,
// erreurs, évènements) avec backendText / translateBackend.

const MSG_MARK = '{"$msg"';

/** Fin de l'objet JSON qui commence à `start` (accolade fermante comprise), ou -1. */
function jsonEnd(text: string, start: number): number {
  let depth = 0;
  let inString = false;
  for (let i = start; i < text.length; i++) {
    const c = text[i];
    if (inString) {
      if (c === "\\") i++;
      else if (c === '"') inString = false;
    } else if (c === '"') inString = true;
    else if (c === "{") depth++;
    else if (c === "}" && --depth === 0) return i + 1;
  }
  return -1;
}

/** Texte d'un message décodé : clé connue → traduction ; sinon la clé et ses paramètres. */
function decoded(obj: Record<string, unknown>): string {
  const key = String(obj.$msg);
  const params: Params = {};
  for (const [name, v] of Object.entries(obj)) {
    if (name === "$msg") continue;
    params[name] = typeof v === "number" ? v : backendText(String(v));
  }
  const lang = locale();
  const message = (catalogs[lang] as Record<string, Message | undefined>)[key] ?? (fr as Record<string, Message>)[key];
  if (message === undefined) {
    const rest = Object.entries(params).map(([k, v]) => `${k}=${v}`).join(", ");
    return rest ? `${key} (${rest})` : key;
  }
  return format(message, params, lang);
}

/**
 * Texte venant du Rust, traduit : chaque message {"$msg":…} qu'il contient (seul,
 * au milieu d'un texte, ou en paramètre d'un autre) est remplacé par sa traduction.
 * Un texte sans message est rendu tel quel (ancien message écrit en français).
 */
export function backendText(text: string): string {
  if (!text.includes(MSG_MARK)) return text;
  let out = "";
  let from = 0;
  for (let i = text.indexOf(MSG_MARK); i !== -1; i = text.indexOf(MSG_MARK, from)) {
    const end = jsonEnd(text, i);
    if (end === -1) break;
    let replacement: string;
    try {
      replacement = decoded(JSON.parse(text.slice(i, end)));
    } catch {
      replacement = text.slice(i, end);
    }
    out += text.slice(from, i) + replacement;
    from = end;
  }
  return out + text.slice(from);
}

/** Traduit tous les messages du Rust d'une valeur reçue (objets et tableaux parcourus). */
export function translateBackend<T>(value: T): T {
  if (typeof value === "string") return (value.includes(MSG_MARK) ? backendText(value) : value) as T;
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) value[i] = translateBackend(value[i]);
    return value;
  }
  if (value && typeof value === "object" && !(value instanceof ArrayBuffer) && !ArrayBuffer.isView(value)) {
    const obj = value as Record<string, unknown>;
    for (const k of Object.keys(obj)) obj[k] = translateBackend(obj[k]);
  }
  return value;
}

/**
 * Erreur venant du Rust, traduite. Son nom est vide : `String(e)` et `e.message`
 * donnent tous deux le texte, comme pour les erreurs texte d'avant.
 */
export class BackendError extends Error {
  constructor(raw: unknown) {
    super(typeof raw === "string" ? backendText(raw) : raw instanceof Error ? backendText(raw.message) : backendText(String(raw)));
    this.name = "";
  }
}
