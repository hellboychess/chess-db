// Section du catalogue anglais : messages du Rust (storage), voir backend.ts et ../README.md (traduction de ../fr/backend-storage.ts).

import type { Translation } from "../types";
import type { backend_storage as fr } from "../fr/backend-storage";

export const backend_storage = {
  // --- Erreurs de la base (storage/mod.rs, DbError) ---
  "backend.db.io": "I/O error: {error}",
  "backend.db.sqlite": "SQLite error: {error}",
  "backend.db.corrupt": "corrupt database: {detail}",
  "backend.db.notFound": "game not found: no. {id}",
  "backend.db.oldFormat": "database in format {format}, an old one: re-import your PGN files into a new database (format {version})",
  "backend.db.unreadableGame": "unreadable game: {error}",
  "backend.db.truncatedAtImport": "game truncated on import",
  "backend.db.oneGameExpected": {
    one: "one game expected, {count} game found",
    other: "one game expected, {count} games found",
  },
  "backend.db.pgnReadInterrupted": {
    one: "PGN reading interrupted after {count} game: {error}",
    other: "PGN reading interrupted after {count} games: {error}",
  },
  "backend.db.exportInterrupted": "export interrupted",
  "backend.db.basePathUnreadable": "unreadable database path",
  "backend.db.copyPathUnreadable": "unreadable copy path",

  // --- Maintenance : compactage, sauvegarde, restauration (maintenance.rs) ---
  "backend.db.compactChanged": "the database was modified during compaction",
  "backend.db.compactIncomplete": "incomplete compaction",
  "backend.db.swapIncomplete": "the new version of the database is incomplete",
  "backend.db.notBackup": "this file is not a Chess DB backup copy, or it is incomplete",
  "backend.db.backupDamaged": "the backup copy is damaged ({file} does not match its checksum)",

  // --- Détails techniques de corruption (paramètres des messages ci-dessus) ---
  "backend.db.detail.gameError": "game {id}: {error}",
  "backend.db.detail.positionInvalid": "invalid position: {error}",
  "backend.db.detail.offsetOutOfGames": "offset outside games.bin: {offset}",
  "backend.db.detail.extrasInvalid": "invalid extras entry at offset {offset}",
  "backend.db.detail.extrasTruncated": "truncated extras entry at offset {offset}",
  "backend.db.detail.extrasEntryTruncated": "extras.bin: truncated entry at offset {offset}",
  "backend.db.detail.tooShort": "{name} too short: {actual} bytes, {len} expected",
  "backend.db.detail.fileShort": "{file} shorter than expected",
  "backend.db.detail.gamesRead": "{read} games read, {expected} expected",
  "backend.db.detail.indexShort": "index.bin too short for {games} games",
  "backend.db.detail.indexInterrupted": "building the index interrupted",
  "backend.db.detail.sortInterrupted": "sort interrupted",
  "backend.db.detail.table": "table {table}: {error}",

  // --- Index des positions : état affiché dans la fenêtre Maintenance (positions.rs) ---
  "backend.db.index.notBuilt": "The index has not been built yet.",
  "backend.db.index.unreadable": "The index file is unreadable.",
  "backend.db.index.incomplete": "The index file is incomplete or damaged.",
  "backend.db.index.gamesMismatch": "The index covers {indexed} games, but the database has {games}: games have been added or removed.",
  "backend.db.index.modified": "The database has been modified since the index was built.",
  "backend.db.index.openingsMissing": "The recognised openings are missing.",
  "backend.db.index.openingsChanged": "The program's opening table has changed since the index was built.",

  // --- Vérification de la base (verify.rs) ---
  "backend.db.verify.movesBeyond": "moves beyond the end of games.bin",
  "backend.db.verify.extrasTruncated": "tags and annotations truncated in extras.bin",
  "backend.db.verify.extraTagsUnreadable": "additional tags unreadable",
  "backend.db.verify.unknownName": "unknown player, tournament or site name",
  "backend.db.verify.badResultOrEco": "invalid result or ECO code",
  "backend.db.verify.fenUnreadable": "unreadable starting FEN: {error}",
  "backend.db.verify.fenMissing": "starting FEN missing",
  "backend.db.verify.moveUnreadable": "unreadable move at half-move {ply}",
  "backend.db.verify.sample": "Game {game}: {problem}",
  "backend.db.verify.indexSkipped": "Position index missing or outdated: not checked (it will be rebuilt).",
  "backend.db.verify.indexChecked": "Position index checked on {checked} games spread across the database: {result}.",
  "backend.db.verify.noAnomaly": "no anomaly",
  "backend.db.verify.problems": {
    one: "{count} game does not conform: rebuild the index",
    other: "{count} games do not conform: rebuild the index",
  },
  "backend.db.verify.indexUnreadable": "Position index unreadable: rebuild it.",
} as const satisfies Translation<typeof fr>;
