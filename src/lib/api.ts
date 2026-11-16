// Accès au backend. Dans l'app, appelle les commandes Tauri ; dans un simple
// navigateur (aperçu Vite), répond avec une base fictive générée en mémoire
// pour pouvoir développer et vérifier l'interface sans le backend.

import { invoke } from "@tauri-apps/api/core";
import type { DatabaseInfo, Game, GameQuery, GamesPage } from "$lib/chess/types";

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
