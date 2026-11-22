// Section du catalogue français : messages du Rust (storage), voir fr/backend.ts et ../README.md.

import type { Section } from "../types";

export const backend_storage = {
  // --- Erreurs de la base (storage/mod.rs, DbError) ---
  "backend.db.io": "erreur d'E/S : {error}",
  "backend.db.sqlite": "erreur SQLite : {error}",
  "backend.db.corrupt": "base corrompue : {detail}",
  "backend.db.notFound": "partie introuvable : n° {id}",
  "backend.db.oldFormat": "base au format {format}, ancien : réimportez vos fichiers PGN dans une nouvelle base (format {version})",
  "backend.db.unreadableGame": "partie illisible : {error}",
  "backend.db.truncatedAtImport": "partie tronquée à l'import",
  "backend.db.oneGameExpected": {
    one: "une partie attendue, {count} trouvée",
    other: "une partie attendue, {count} trouvées",
  },
  "backend.db.pgnReadInterrupted": {
    one: "lecture PGN interrompue après {count} partie : {error}",
    other: "lecture PGN interrompue après {count} parties : {error}",
  },
  "backend.db.exportInterrupted": "export interrompu",
  "backend.db.basePathUnreadable": "chemin de la base illisible",
  "backend.db.copyPathUnreadable": "chemin de la copie illisible",

  // --- Maintenance : compactage, sauvegarde, restauration (maintenance.rs) ---
  "backend.db.compactChanged": "la base a été modifiée pendant le compactage",
  "backend.db.compactIncomplete": "compactage inachevé",
  "backend.db.swapIncomplete": "la nouvelle version de la base est incomplète",
  "backend.db.notBackup": "ce fichier n'est pas une copie de sauvegarde de Chess DB, ou il est incomplet",
  "backend.db.backupDamaged": "la copie de sauvegarde est abîmée ({file} ne correspond pas à sa somme de contrôle)",

  // --- Détails techniques de corruption (paramètres des messages ci-dessus) ---
  "backend.db.detail.gameError": "partie {id} : {error}",
  "backend.db.detail.positionInvalid": "position invalide : {error}",
  "backend.db.detail.offsetOutOfGames": "offset hors de games.bin : {offset}",
  "backend.db.detail.extrasInvalid": "entrée extras invalide à l'offset {offset}",
  "backend.db.detail.extrasTruncated": "entrée extras tronquée à l'offset {offset}",
  "backend.db.detail.extrasEntryTruncated": "extras.bin : entrée tronquée à l'offset {offset}",
  "backend.db.detail.tooShort": "{name} trop court : {actual} octets, {len} attendus",
  "backend.db.detail.fileShort": "{file} plus court que prévu",
  "backend.db.detail.gamesRead": "{read} parties lues, {expected} attendues",
  "backend.db.detail.indexShort": "index.bin trop court pour {games} parties",
  "backend.db.detail.indexInterrupted": "construction de l'index interrompue",
  "backend.db.detail.sortInterrupted": "tri interrompu",
  "backend.db.detail.table": "table {table} : {error}",

  // --- Index des positions : état affiché dans la fenêtre Maintenance (positions.rs) ---
  "backend.db.index.notBuilt": "L'index n'a pas encore été construit.",
  "backend.db.index.unreadable": "Le fichier de l'index est illisible.",
  "backend.db.index.incomplete": "Le fichier de l'index est incomplet ou abîmé.",
  "backend.db.index.gamesMismatch": "L'index couvre {indexed} parties, la base en compte {games} : des parties ont été ajoutées ou retirées.",
  "backend.db.index.modified": "La base a été modifiée depuis la construction de l'index.",
  "backend.db.index.openingsMissing": "Les ouvertures reconnues manquent.",
  "backend.db.index.openingsChanged": "La table des ouvertures du programme a changé depuis la construction de l'index.",

  // --- Vérification de la base (verify.rs) ---
  "backend.db.verify.movesBeyond": "coups au-delà de la fin de games.bin",
  "backend.db.verify.extrasTruncated": "tags et annotations tronqués dans extras.bin",
  "backend.db.verify.extraTagsUnreadable": "tags supplémentaires illisibles",
  "backend.db.verify.unknownName": "nom de joueur, de tournoi ou de lieu inconnu",
  "backend.db.verify.badResultOrEco": "résultat ou code ECO invalide",
  "backend.db.verify.fenUnreadable": "FEN de départ illisible : {error}",
  "backend.db.verify.fenMissing": "FEN de départ absente",
  "backend.db.verify.moveUnreadable": "coup illisible au demi-coup {ply}",
  "backend.db.verify.sample": "Partie {game} : {problem}",
  "backend.db.verify.indexSkipped": "Index des positions absent ou périmé : non contrôlé (il sera reconstruit).",
  "backend.db.verify.indexChecked": "Index des positions contrôlé sur {checked} parties réparties dans la base : {result}.",
  "backend.db.verify.noAnomaly": "aucune anomalie",
  "backend.db.verify.problems": {
    one: "{count} partie non conforme, reconstruisez l'index",
    other: "{count} parties non conformes, reconstruisez l'index",
  },
  "backend.db.verify.indexUnreadable": "Index des positions illisible : reconstruisez-le.",
} as const satisfies Section<"backend.db">;
