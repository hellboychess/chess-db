// Section du catalogue français : barre de menus, menu Fenêtre, menus contextuels communs, composants ui/ (voir ../README.md).

import type { Section } from "../types";

export const menus = {
  "menus.bar.label": "Menus",
  "menus.context.defaultLabel": "Menu",
  "menus.splitter.hint": "{label} : glisser pour redimensionner, double-clic pour la taille par défaut",
  "menus.window.label": "Fenêtre",
  "menus.window.home": "Accueil",
  "menus.window.untitledBase": "Base",
  "menus.window.untitledGame": "Partie",
  "menus.window.next": "Fenêtre suivante",
  "menus.window.previous": "Fenêtre précédente",
  "menus.window.previousShortcut": "Ctrl+Maj+Tab",
  "menus.files.filterPgn": "Parties PGN",
  "menus.files.filterAll": "Tous les fichiers",
  "menus.files.filterPrograms": "Programmes",
  "menus.files.filterBackup": "Copie de sauvegarde Chess DB",
  "menus.files.engineTitle": "Ajouter un moteur UCI",
  "menus.files.importPgnTitle": "Importer un fichier PGN",
  "menus.files.backupSaveTitle": "Copie de sauvegarde de la base",
  "menus.files.backupOpenTitle": "Restaurer une copie de sauvegarde",
  "menus.sound.previewUnavailable": "Son personnalisé indisponible dans l'aperçu.",
} as const satisfies Section<"menus">;
