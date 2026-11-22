// Section du catalogue anglais : barre de menus, menu Window, menus contextuels communs, composants ui/ (traduction de ../fr/menus.ts).

import type { Translation } from "../types";
import type { menus as fr } from "../fr/menus";

export const menus = {
  "menus.bar.label": "Menus",
  "menus.context.defaultLabel": "Menu",
  "menus.splitter.hint": "{label}: drag to resize, double-click for the default size",
  "menus.window.label": "Window",
  "menus.window.home": "Home",
  "menus.window.untitledBase": "Database",
  "menus.window.untitledGame": "Game",
  "menus.window.next": "Next window",
  "menus.window.previous": "Previous window",
  "menus.window.previousShortcut": "Ctrl+Shift+Tab",
  "menus.files.filterPgn": "PGN games",
  "menus.files.filterAll": "All files",
  "menus.files.filterPrograms": "Programs",
  "menus.files.filterBackup": "Chess DB backup",
  "menus.files.engineTitle": "Add a UCI engine",
  "menus.files.importPgnTitle": "Import a PGN file",
  "menus.files.backupSaveTitle": "Database backup",
  "menus.files.backupOpenTitle": "Restore a database backup",
  "menus.sound.previewUnavailable": "Custom sound is not available in the preview.",
} as const satisfies Translation<typeof fr>;
