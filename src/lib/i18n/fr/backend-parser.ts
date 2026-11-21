// Section du catalogue français : messages du Rust de lecture et d'écriture PGN
// (parser/), voir fr/backend.ts et ../README.md.

import type { Section } from "../types";

export const backend_parser = {
  // --- Import : partie et coups (parser/mod.rs) ---
  "backend.pgn.badFen": "FEN invalide « {fen} » : {error}",
  "backend.pgn.gameTruncated": "partie tronquée : trop de demi-coups",
  "backend.pgn.moveRefused": "coup « {san} » refusé au demi-coup {ply} : {error}",
  "backend.pgn.variationAborted": "variante abandonnée au coup « {san} » : {error}",
  "backend.pgn.nullInCheck": "coup nul impossible : le roi est en échec",
  "backend.pgn.badCodeAt": "code de coup invalide au demi-coup {ply}",

  // --- Lecture et écriture des variantes (parser/tree.rs, parser/write.rs) ---
  "backend.pgn.badCode": "code de coup invalide",
  "backend.pgn.mainInVariation": "MAIN dans une variante",
  "backend.pgn.mainBeyond": "MAIN au-delà de la ligne principale",
  "backend.pgn.moveOutsideVariation": "MOVE hors variante",
  "backend.pgn.noMoveToReplace": "variante sans coup à remplacer",
  "backend.pgn.endWithoutStart": "fin de variante sans début",
  "backend.pgn.notClosed": "variante non refermée",

  // --- Flux d'annotations stocké (parser/annot.rs) ---
  "backend.pgn.annotInvalid": "flux d'annotations invalide : {what}",
  "backend.pgn.annotMainTruncated": "MAIN tronqué",
  "backend.pgn.annotByteMissing": "octet manquant",
  "backend.pgn.annotLengthTruncated": "longueur tronquée",
  "backend.pgn.annotCommentTruncated": "commentaire tronqué",
  "backend.pgn.annotNotUtf8": "commentaire non UTF-8",
  "backend.pgn.annotToken": "jeton {code}",
} as const satisfies Section<"backend.pgn">;
