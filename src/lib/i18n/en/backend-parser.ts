// Section du catalogue anglais : messages du Rust de lecture et d'écriture PGN (parser/), voir backend.ts et ../README.md (traduction de ../fr/backend-parser.ts).

import type { Translation } from "../types";
import type { backend_parser as fr } from "../fr/backend-parser";

export const backend_parser = {
  // --- Import : partie et coups (parser/mod.rs) ---
  "backend.pgn.badFen": "Invalid FEN “{fen}”: {error}",
  "backend.pgn.gameTruncated": "game truncated: too many half-moves",
  "backend.pgn.moveRefused": "move “{san}” refused at half-move {ply}: {error}",
  "backend.pgn.variationAborted": "variation abandoned at move “{san}”: {error}",
  "backend.pgn.nullInCheck": "impossible null move: the king is in check",
  "backend.pgn.badCodeAt": "invalid move code at half-move {ply}",

  // --- Lecture et écriture des variantes (parser/tree.rs, parser/write.rs) ---
  "backend.pgn.badCode": "invalid move code",
  "backend.pgn.mainInVariation": "MAIN in a variation",
  "backend.pgn.mainBeyond": "MAIN beyond the main line",
  "backend.pgn.moveOutsideVariation": "MOVE outside a variation",
  "backend.pgn.noMoveToReplace": "variation without a move to replace",
  "backend.pgn.endWithoutStart": "end of variation without a start",
  "backend.pgn.notClosed": "variation not closed",

  // --- Flux d'annotations stocké (parser/annot.rs) ---
  "backend.pgn.annotInvalid": "invalid annotation stream: {what}",
  "backend.pgn.annotMainTruncated": "truncated MAIN",
  "backend.pgn.annotByteMissing": "missing byte",
  "backend.pgn.annotLengthTruncated": "truncated length",
  "backend.pgn.annotCommentTruncated": "truncated comment",
  "backend.pgn.annotNotUtf8": "comment not UTF-8",
  "backend.pgn.annotToken": "token {code}",
} as const satisfies Translation<typeof fr>;
