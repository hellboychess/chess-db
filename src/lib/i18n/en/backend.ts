// Section du catalogue anglais : messages envoyés par le Rust (clé + paramètres, voir src-tauri/src/i18n.rs) (traduction de ../fr/backend.ts). Un paramètre `error` contient souvent le message du système (langue de Windows) ou un autre message du Rust, traduit lui aussi.

import type { Translation } from "../types";
import type { backend as fr } from "../fr/backend";

export const backend = {
  // --- Fichiers ---
  "backend.io.createDir": "Cannot create “{path}”: {error}",

  // --- Moteurs (engine.rs) ---
  "backend.engine.notFound": "Engine program not found: {path}",
  "backend.engine.launchFailed": "Cannot start the engine: {error}",
  "backend.engine.noStdin": "Engine input unavailable",
  "backend.engine.noStdout": "Engine output unavailable",
  "backend.engine.notUci": "This program does not respond like a UCI engine.",
  "backend.engine.noAnswer": "The engine does not respond: {error}",
  "backend.engine.stopped": "The engine has stopped.",
  "backend.engine.noProgram": "An engine has no program.",
  "backend.engine.unknown": "This engine is no longer in the list of engines.",
  "backend.engine.badPosition": "Unreadable position: {error}",

  // --- Fournisseurs d'IA (ai/mod.rs) ---
  "backend.ai.saveFailed": "Could not save the AI provider list: {error}",
  "backend.ai.keyStore": "Credential manager unavailable: {error}",
  "backend.ai.unknown": "This provider is no longer in the AI provider list.",
  "backend.ai.noActive": "No AI provider is active: pick one in Settings > Artificial intelligence.",
  "backend.ai.emptyKey": "The API key is empty.",
  "backend.ai.timeout": "The provider did not answer in time.",
  "backend.ai.connect": "Cannot reach the provider: {error}",
  "backend.ai.auth": "Key rejected by the provider (code {status}): {detail}",
  "backend.ai.noModel": "Model not found at the provider: {detail}",
  "backend.ai.rateLimit": "Too many requests or quota reached: {detail}",
  "backend.ai.httpError": "Provider error (code {status}): {detail}",
  "backend.ai.badReply": "Unreadable reply, not JSON: {text}",
  "backend.ai.truncated": "Reply cut off at the token limit (thinking level: {level}); choose a lower level.",
  "backend.ai.truncatedPlain": "Reply cut off at the token limit.",
  "backend.ai.claudeNotInstalled": "Claude Code is not installed on this computer.",
  "backend.ai.claudeLoggedOut": "Claude Code is not logged in: run `claude` in a terminal, then /login.",
  "backend.ai.claudeUnknown": "Cannot tell whether Claude Code is logged in.",
  "backend.ai.claudeError": "Claude Code returned an error: {detail}",
  "backend.ai.claudeExit": "Claude Code stopped (code {code}): {detail}",
  "backend.ai.noModelChosen": "No model is chosen for this provider.",
  "backend.ai.noBaseUrl": "The provider address is empty.",

  // --- Bibliothèque des bases (library.rs) ---
  "backend.library.nameEmpty": "Give the database a name.",
  "backend.library.nameTooLong": "The name is too long ({max} characters at most).",
  "backend.library.nameChar": "The character “{char}” is not allowed in a database name.",
  "backend.library.nameDot": "The name cannot end with a dot.",
  "backend.library.trashCancelled": "Deletion cancelled.",
  "backend.library.trashFailed": "Cannot move “{path}” to the Recycle Bin (code {code}).",
  "backend.library.noTrash": "The Recycle Bin is not available here: delete “{path}” by hand.",
  "backend.library.exists": "A database or folder named “{name}” already exists in My databases.",
  "backend.library.notBase": "“{path}” is not a Chess DB database (meta.sqlite file not found).",

  // --- Position saisie (position.rs) ---
  "backend.position.badFen": "Unreadable FEN: {error}",
  "backend.position.impossible": "Impossible position.",
  "backend.position.refused": "Impossible position: {reasons}.",
  "backend.position.emptyBoard": "the board is empty",
  "backend.position.missingKing": "a king is missing",
  "backend.position.tooManyKings": "one side has several kings",
  "backend.position.pawnsOnBackRank": "a pawn is on the first or last rank",
  "backend.position.oppositeCheck": "the side not to move is in check",
  "backend.position.impossibleCheck": "the check cannot have been reached",
  "backend.position.tooMuchMaterial": "one side has too many pieces",
  "backend.position.castlingRemoved": "Impossible castling rights removed.",
  "backend.position.epRemoved": "Impossible en passant square removed.",

  // --- Analyse de partie (review.rs) ---
  "backend.review.cancelled": "Analysis stopped.",
  "backend.review.unreadableMove": "unreadable move at half-move {ply}",
  "backend.review.badNullMove": "impossible null move at half-move {ply}",
  "backend.review.illegalMove": "illegal move at half-move {ply}: {uci}",
  "backend.review.engineTimeout": "The engine {name} does not respond.",
  "backend.review.engineStopped": "The engine {name} has stopped.",
} as const satisfies Translation<typeof fr>;
