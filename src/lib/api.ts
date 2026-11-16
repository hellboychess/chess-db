// Accès au backend. Dans l'app, appelle les commandes Tauri ; dans un simple
// navigateur (aperçu Vite), répond avec une base fictive générée en mémoire
// pour pouvoir développer et vérifier l'interface sans le backend.

import { invoke } from "@tauri-apps/api/core";
import type {
  CheckedPosition,
  DatabaseInfo,
  Game,
  GameQuery,
  GamesPage,
  ImportProgress,
  ImportReport,
  PositionMoves,
} from "$lib/chess/types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const mock = () => import("$lib/mock/database");

export async function getDatabaseInfo(): Promise<DatabaseInfo> {
  if (inTauri) return invoke<DatabaseInfo>("get_database_info");
  return (await mock()).getDatabaseInfo();
}

export async function getGames(query: GameQuery, offset: number, limit: number): Promise<GamesPage> {
  if (inTauri) return invoke<GamesPage>("get_games", { query, offset, limit });
  return (await mock()).getGames(query, offset, limit);
}

export async function getGame(id: number): Promise<Game> {
  if (inTauri) return invoke<Game>("get_game", { id });
  return (await mock()).getGame(id);
}

/** Coups légaux de la position `fen`. */
export async function legalMoves(fen: string): Promise<PositionMoves> {
  if (inTauri) return invoke<PositionMoves>("legal_moves", { fen });
  return (await import("$lib/mock/movegen")).legalMoves(fen);
}

/** Vérifie une position saisie ; la promesse est rejetée avec la raison du refus. */
export async function checkPosition(fen: string): Promise<CheckedPosition> {
  if (inTauri) return invoke<CheckedPosition>("check_position", { fen });
  return (await import("$lib/mock/movegen")).checkPosition(fen);
}

/** Choix d'un fichier PGN à importer ; `null` si l'utilisateur annule. */
export async function pickPgnFile(): Promise<string | null> {
  if (!inTauri) return (await mock()).pickPgnFile();
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({
    title: "Importer un fichier PGN",
    multiple: false,
    directory: false,
    filters: [
      { name: "Parties PGN", extensions: ["pgn"] },
      { name: "Tous les fichiers", extensions: ["*"] },
    ],
  });
  return typeof path === "string" ? path : null;
}

/** Importe un fichier PGN à la suite de la base ; `onProgress` suit l'avancement. */
export async function importPgn(path: string, onProgress: (p: ImportProgress) => void): Promise<ImportReport> {
  if (!inTauri) return (await mock()).importPgn(path, onProgress);
  const { listen } = await import("@tauri-apps/api/event");
  const stop = await listen<ImportProgress>("import-progress", (e) => onProgress(e.payload));
  try {
    return await invoke<ImportReport>("import_pgn", { path });
  } finally {
    stop();
  }
}
