// Section du catalogue turc : barre de menus, menu Fenêtre, menus contextuels communs, composants ui/ (voir ../README.md) (traduction de ../fr/menus.ts).

import type { Translation } from "../types";
import type { menus as fr } from "../fr/menus";

export const menus = {
  "menus.bar.label": "Menüler",
  "menus.context.defaultLabel": "Menü",
  "menus.splitter.hint": "{label}: boyutu değiştirmek için sürükleyin, varsayılan boyut için çift tıklayın",
  "menus.window.label": "Pencere",
  "menus.window.home": "Ana sayfa",
  "menus.window.untitledBase": "Veritabanı",
  "menus.window.untitledGame": "Oyun",
  "menus.window.next": "Sonraki pencere",
  "menus.window.previous": "Önceki pencere",
  "menus.window.previousShortcut": "Ctrl+Shift+Tab",
  "menus.files.filterPgn": "PGN oyunları",
  "menus.files.filterAll": "Tüm dosyalar",
  "menus.files.filterPrograms": "Programlar",
  "menus.files.filterBackup": "Chess DB yedeği",
  "menus.files.engineTitle": "UCI motoru ekle",
  "menus.files.importPgnTitle": "PGN dosyası içe aktar",
  "menus.files.backupSaveTitle": "Veritabanı yedeği",
  "menus.files.backupOpenTitle": "Bir yedeği geri yükleyin",
  "menus.sound.previewUnavailable": "Özel ses önizlemede kullanılamıyor.",
} as const satisfies Translation<typeof fr>;
