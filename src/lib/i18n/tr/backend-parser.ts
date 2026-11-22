// Section du catalogue turc : messages du Rust de lecture et d'écriture PGN (parser/), voir backend.ts et ../README.md (traduction de ../fr/backend-parser.ts).

import type { Translation } from "../types";
import type { backend_parser as fr } from "../fr/backend-parser";

export const backend_parser = {
  // --- Import : partie et coups (parser/mod.rs) ---
  "backend.pgn.badFen": "Geçersiz FEN “{fen}”: {error}",
  "backend.pgn.gameTruncated": "oyun kesilmiş: çok fazla yarım hamle",
  "backend.pgn.moveRefused": "“{san}” hamlesi yarım hamle no: {ply} için reddedildi: {error}",
  "backend.pgn.variationAborted": "“{san}” hamlesinde varyant iptal edildi: {error}",
  "backend.pgn.nullInCheck": "olanaksız boş hamle: şah altında",
  "backend.pgn.badCodeAt": "yarım hamle no: {ply} için geçersiz hamle kodu",

  // --- Lecture et écriture des variantes (parser/tree.rs, parser/write.rs) ---
  "backend.pgn.badCode": "geçersiz hamle kodu",
  "backend.pgn.mainInVariation": "varyant içinde MAIN",
  "backend.pgn.mainBeyond": "ana hattın ötesinde MAIN",
  "backend.pgn.moveOutsideVariation": "varyant dışında MOVE",
  "backend.pgn.noMoveToReplace": "değiştirilecek hamlesi olmayan varyant",
  "backend.pgn.endWithoutStart": "başlangıcı olmayan varyant sonu",
  "backend.pgn.notClosed": "varyant kapatılmamış",

  // --- Flux d'annotations stocké (parser/annot.rs) ---
  "backend.pgn.annotInvalid": "geçersiz açıklama akışı: {what}",
  "backend.pgn.annotMainTruncated": "kesilmiş MAIN",
  "backend.pgn.annotByteMissing": "eksik bayt",
  "backend.pgn.annotLengthTruncated": "kesilmiş uzunluk",
  "backend.pgn.annotCommentTruncated": "kesilmiş yorum",
  "backend.pgn.annotNotUtf8": "yorum UTF-8 değil",
  "backend.pgn.annotToken": "belirteç {code}",
} as const satisfies Translation<typeof fr>;
