// Section du catalogue français : mots et textes partagés par plusieurs fenêtres (voir ../README.md).

import type { Section } from "../types";

export const common = {
  "common.ok": "OK",
  "common.cancel": "Annuler",
  "common.close": "Fermer",
  "common.yes": "Oui",
  "common.no": "Non",
  "common.save": "Enregistrer",
  "common.open": "Ouvrir",
  "common.delete": "Supprimer",
  "common.rename": "Renommer",
  "common.copy": "Copier",
  "common.paste": "Coller",
  "common.export": "Exporter",
  "common.import": "Importer",
  "common.create": "Créer",
  "common.add": "Ajouter",
  "common.remove": "Retirer",
  "common.choose": "Choisir…",
  "common.browse": "Parcourir…",
  "common.start": "Lancer",
  "common.stop": "Arrêter",
  "common.continue": "Continuer",
  "common.apply": "Appliquer",
  "common.search": "Rechercher",
  "common.loading": "Chargement…",
  "common.none": "Aucun",
  "common.white": "Blancs",
  "common.black": "Noirs",
  "common.games": { one: "{count} partie", other: "{count} parties" },
} as const satisfies Section<"common">;
