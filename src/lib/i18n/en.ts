// Catalogue anglais, réuni depuis les sections de en/ (une par section de fr/, mêmes
// noms de fichiers et d'exports). Type `Catalog` : exactement les clés de fr.ts.
// Conventions de traduction : README.md (« Anglais ») ; contrôle des paramètres et des
// pluriels : `npm run check:i18n`.

import type { Catalog } from "./index.svelte";
import { common } from "./en/common";
import { settings } from "./en/settings";
import { menus } from "./en/menus";
import { dialogs } from "./en/dialogs";
import { home } from "./en/home";
import { base } from "./en/base";
import { lists } from "./en/lists";
import { search } from "./en/search";
import { game } from "./en/game";
import { notation } from "./en/notation";
import { engine } from "./en/engine";
import { review } from "./en/review";
import { backend } from "./en/backend";
import { backend_commands } from "./en/backend-commands";
import { backend_storage } from "./en/backend-storage";
import { backend_parser } from "./en/backend-parser";
import { report } from "./en/report";
import { online } from "./en/online";

export const en: Catalog = {
  ...common,
  ...settings,
  ...menus,
  ...dialogs,
  ...home,
  ...base,
  ...lists,
  ...search,
  ...game,
  ...notation,
  ...engine,
  ...review,
  ...backend,
  ...backend_commands,
  ...backend_storage,
  ...backend_parser,
  ...report,
  ...online,
};
