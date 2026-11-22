// Section du catalogue anglais : mots et textes partagés par plusieurs fenêtres (traduction de ../fr/common.ts).

import type { Translation } from "../types";
import type { common as fr } from "../fr/common";

export const common = {
  "common.ok": "OK",
  "common.cancel": "Cancel",
  "common.close": "Close",
  "common.yes": "Yes",
  "common.no": "No",
  "common.save": "Save",
  "common.open": "Open",
  "common.delete": "Delete",
  "common.rename": "Rename",
  "common.copy": "Copy",
  "common.paste": "Paste",
  "common.export": "Export",
  "common.import": "Import",
  "common.create": "Create",
  "common.add": "Add",
  "common.remove": "Remove",
  "common.choose": "Choose…",
  "common.browse": "Browse…",
  "common.start": "Start",
  "common.stop": "Stop",
  "common.continue": "Continue",
  "common.apply": "Apply",
  "common.search": "Search",
  "common.loading": "Loading…",
  "common.none": "None",
  "common.white": "White",
  "common.black": "Black",
  "common.games": { one: "{count} game", other: "{count} games" },
} as const satisfies Translation<typeof fr>;
