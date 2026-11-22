// Catalogue turc, réuni depuis les sections de tr/ (une par section de fr/, mêmes
// noms de fichiers et d'exports). Type `Catalog` : exactement les clés de fr.ts.
// Conventions de traduction : README.md (« Turc ») ; contrôle des paramètres et des
// pluriels : `npm run check:i18n`.

import type { Catalog } from "./index.svelte";
import { common } from "./tr/common";
import { settings } from "./tr/settings";
import { menus } from "./tr/menus";
import { dialogs } from "./tr/dialogs";
import { home } from "./tr/home";
import { base } from "./tr/base";
import { lists } from "./tr/lists";
import { search } from "./tr/search";
import { game } from "./tr/game";
import { notation } from "./tr/notation";
import { engine } from "./tr/engine";
import { review } from "./tr/review";
import { backend } from "./tr/backend";
import { backend_commands } from "./tr/backend-commands";
import { backend_storage } from "./tr/backend-storage";
import { backend_parser } from "./tr/backend-parser";
import { report } from "./tr/report";
import { online } from "./tr/online";

export const tr: Catalog = {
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
