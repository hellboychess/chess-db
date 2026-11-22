// Contrôle des catalogues traduits (dossiers en/, tr/…) par rapport au catalogue
// français de référence :
//   npm run check:i18n                 toutes les langues, toutes les sections
//   npm run check:i18n -- tr           une langue
//   npm run check:i18n -- tr base      une section d'une langue (nom de fichier de fr/)
//
// Erreurs (code de sortie 1) : section ou clé manquante, clé en trop, paramètres
// différents ({nom}), pluriel français traduit par un texte simple, pluriel sans « other ».
// Avertissements : traces probables de français (lettres accentuées propres au français,
// guillemets « », espace avant « : », Maj, Suppr, Entrée, Échap, Mo, Go).
// Node 24 exécute le TypeScript directement (types effacés) : les sections n'importent
// que des types, donc elles se chargent sans compilation.

import { readdirSync, existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

type Plural = { [form: string]: string };
type Message = string | Plural;
type Catalog = Record<string, Message>;

const root = resolve(import.meta.dirname, "../src/lib/i18n");
const [onlyLang, onlySection] = process.argv.slice(2);

const names = (m: Message): Set<string> => {
  const texts = typeof m === "string" ? [m] : Object.values(m);
  const out = new Set<string>();
  for (const t of texts) for (const [, n] of t.matchAll(/\{(\w+)\}/g)) out.add(n);
  if (typeof m !== "string") out.delete("count"); // une forme « one » peut écrire le nombre en lettres
  return out;
};
const same = (a: Set<string>, b: Set<string>) => a.size === b.size && [...a].every((x) => b.has(x));

/** Lettres accentuées signalées : celles du français, sauf celles de la langue contrôlée. */
const ACCENTS: Record<string, RegExp> = {
  default: /[éèêëàâçùûôîïœÉÈÀÇ]/,
  tr: /[éèêëàùûôïœÉÈÀ]/, // le turc a ç, â, î, ö, ü
};
const FRENCH = [
  [/[«»]/, "guillemets « »"],
  [/\w\s[:;!?](\s|$)/, "espace avant la ponctuation"], // (« ?! ou ?? » ne compte pas)
  [/\b(Maj|Suppr|Entrée|Échap|Origine)\b/, "nom de touche français"],
  [/(\d|\})\s?(Mo|Go|ko)\b/, "unité française"], // après un nombre ou un paramètre (« Go to » est de l'anglais)
] as const;

async function load(file: string): Promise<Catalog> {
  const mod = await import(pathToFileURL(file).href);
  const values = Object.values(mod) as Catalog[];
  if (values.length !== 1) throw new Error(`${file} : un seul export attendu`);
  return values[0];
}

let errors = 0;
let warnings = 0;
const error = (msg: string) => (errors++, console.log(`ERREUR  ${msg}`));
const warn = (msg: string) => (warnings++, console.log(`attention  ${msg}`));

const langs = readdirSync(root, { withFileTypes: true })
  .filter((d) => d.isDirectory() && d.name !== "fr")
  .map((d) => d.name)
  .filter((l) => !onlyLang || l === onlyLang);
if (onlyLang && langs.length === 0) error(`langue inconnue : ${onlyLang}`);

const sections = readdirSync(join(root, "fr"))
  .filter((f) => f.endsWith(".ts"))
  .map((f) => f.slice(0, -3))
  .filter((s) => !onlySection || s === onlySection);
if (onlySection && sections.length === 0) error(`section inconnue : ${onlySection}`);

for (const lang of langs) {
  const accents = ACCENTS[lang] ?? ACCENTS.default;
  for (const s of sections) {
    const file = join(root, lang, `${s}.ts`);
    if (!existsSync(file)) {
      error(`${lang}/${s}.ts absent`);
      continue;
    }
    const fr = await load(join(root, "fr", `${s}.ts`));
    const tr = await load(file);
    for (const key of Object.keys(fr)) {
      const f = fr[key];
      const e = tr[key];
      if (e === undefined) {
        error(`${lang} ${key} : absente`);
        continue;
      }
      if (typeof f !== "string" && typeof e === "string") error(`${lang} ${key} : pluriel en français, texte simple traduit`);
      if (typeof e !== "string" && typeof e.other !== "string") error(`${lang} ${key} : pluriel sans forme « other »`);
      const fn = names(f);
      const tn = names(e);
      if (!same(fn, tn)) error(`${lang} ${key} : paramètres {${[...fn].join(", ")}} en français, {${[...tn].join(", ")}} traduits`);
      for (const text of typeof e === "string" ? [e] : Object.values(e)) {
        if (accents.test(text)) warn(`${lang} ${key} : lettre accentuée du français : ${JSON.stringify(text)}`);
        for (const [re, what] of FRENCH) if (re.test(text)) warn(`${lang} ${key} : ${what} : ${JSON.stringify(text)}`);
      }
    }
    for (const key of Object.keys(tr)) if (!(key in fr)) error(`${lang} ${key} : en trop (absente du français)`);
  }
}

console.log(`\n${langs.join(", ")} : ${sections.length} section(s), ${errors} erreur(s), ${warnings} avertissement(s)`);
process.exit(errors ? 1 : 0);
