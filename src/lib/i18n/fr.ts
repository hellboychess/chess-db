// Catalogue de référence : les textes de l'interface, en français, réunis depuis
// les sections de fr/ (une par fenêtre ou groupe de composants). Conventions : README.md.

import { common } from "./fr/common";
import { settings } from "./fr/settings";
import { menus } from "./fr/menus";
import { dialogs } from "./fr/dialogs";
import { home } from "./fr/home";
import { base } from "./fr/base";
import { lists } from "./fr/lists";
import { search } from "./fr/search";
import { game } from "./fr/game";
import { notation } from "./fr/notation";
import { engine } from "./fr/engine";
import { review } from "./fr/review";
import { backend } from "./fr/backend";
import { backend_commands } from "./fr/backend-commands";
import { backend_storage } from "./fr/backend-storage";
import { backend_parser } from "./fr/backend-parser";
import { report } from "./fr/report";
import { online } from "./fr/online";

export const fr = {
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
} as const;
