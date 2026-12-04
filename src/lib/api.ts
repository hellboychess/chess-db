// Accès au backend. Dans l'app, appelle les commandes Tauri ; dans un simple
// navigateur (aperçu Vite), répond avec des bases fictives générées en mémoire
// pour pouvoir développer et vérifier l'interface sans le backend. Dans
// l'aperçu, les « fenêtres » sont des pages du même onglet (/, /base, /game).

import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { goto } from "$app/navigation";
import type {
  AnalysisEvent,
  BaseReviewEvent,
  GameReviewEvent,
  ReviewEstimate,
  ReviewNote,
  ReviewSettings,
  ReviewView,
  BackupInfo,
  BaseMoved,
  BaseRenumbered,
  BaseSummary,
  CompactEstimate,
  CompactReport,
  MaintenanceProgress,
  CheckedPosition,
  ClipboardGame,
  CopyReport,
  DatabaseInfo,
  DuplicateScan,
  HeumasRanking,
  EngineConfig,
  EngineInfo,
  ExportReport,
  Game,
  GameQuery,
  GameSelection,
  GamesPage,
  GameWindowParams,
  ImportProgress,
  IndexProgress,
  IndexStatus,
  ImportReport,
  LibraryView,
  OnlinePlayerProfile,
  OnlineProgress,
  OnlineReport,
  OnlineSite,
  PlayerImportOptions,
  TwicInfo,
  TwicRange,
  NameKind,
  NameSuggestion,
  PasteReport,
  PlayerDetail,
  PlayerProfile,
  PlayerQuery,
  PlayersPage,
  ClipboardBaseReport,
  ClipboardSource,
  TournamentQuery,
  TournamentsPage,
  PositionMoves,
  PositionSearch,
  PositionTree,
  SavedGame,
  VerifyReport,
  ModelInfo,
  AiReply,
  AiLevel,
  AiStatus,
  AiEstimate,
  BaseAiEstimate,
  BaseAiEvent,
  AiCommented,
  Review,
  ClaudeStatus,
  ProviderConfig,
  ProviderView,
} from "$lib/chess/types";
import { gamePgn } from "$lib/chess/pgn";
import { settings } from "$lib/settings.svelte";
import { BackendError, t, translateBackend, type Locale } from "$lib/i18n/index.svelte";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Commande Tauri. Les messages du Rust (clé + paramètres, voir src-tauri/src/i18n.rs)
 * sont traduits à l'arrivée, dans la réponse comme dans l'erreur (BackendError).
 */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  let result: T;
  try {
    result = await tauriInvoke<T>(cmd, args);
  } catch (e) {
    throw new BackendError(e);
  }
  return translateBackend(result);
}

const mock = () => import("$lib/mock/database");

// --- Fournisseurs d'IA ---

export async function aiListProviders(): Promise<ProviderView[]> {
  if (inTauri) return invoke<ProviderView[]>("ai_list_providers");
  return (await mock()).aiListProviders();
}

export async function aiSaveProviders(providers: ProviderConfig[]): Promise<ProviderView[]> {
  if (inTauri) return invoke<ProviderView[]>("ai_save_providers", { providers });
  return (await mock()).aiSaveProviders(providers);
}

export async function aiSetKey(id: string, key: string): Promise<void> {
  if (inTauri) return invoke<void>("ai_set_key", { id, key });
  return (await mock()).aiSetKey(id, key);
}

export async function aiDeleteKey(id: string): Promise<void> {
  if (inTauri) return invoke<void>("ai_delete_key", { id });
  return (await mock()).aiDeleteKey(id);
}

export async function aiListModels(id: string): Promise<ModelInfo[]> {
  if (inTauri) return invoke<ModelInfo[]>("ai_list_models", { id });
  return (await mock()).aiListModels(id);
}

/** `lang` : langue de l'interface, pour que la réponse du test soit dans cette langue. */
export async function aiTest(id: string, lang: string): Promise<AiReply> {
  if (inTauri) return invoke<AiReply>("ai_test", { id, lang });
  return (await mock()).aiTest(id, lang);
}

export async function aiClaudeStatus(): Promise<ClaudeStatus> {
  if (inTauri) return invoke<ClaudeStatus>("ai_claude_status");
  return (await mock()).aiClaudeStatus();
}

// --- Bibliothèque ---

export async function getLibrary(): Promise<LibraryView> {
  if (inTauri) return invoke<LibraryView>("get_library");
  return (await mock()).getLibrary();
}

export async function createBase(name: string): Promise<BaseSummary> {
  if (inTauri) return invoke<BaseSummary>("create_base", { name });
  return (await mock()).createBase(name);
}

export async function addBase(path: string): Promise<BaseSummary> {
  if (inTauri) return invoke<BaseSummary>("add_base", { path });
  return (await mock()).addBase(path);
}

/** Retire une base de la liste ; ses fichiers restent sur le disque. */
export async function removeBase(path: string): Promise<void> {
  if (inTauri) return invoke("remove_base", { path });
  return (await mock()).removeBase(path);
}

export async function setMyBasesDir(path: string): Promise<LibraryView> {
  if (inTauri) return invoke<LibraryView>("set_my_bases_dir", { path });
  return (await mock()).getLibrary();
}

// --- Fenêtres ---

/** Paramètres de la fenêtre courante (base, partie) ; dans l'aperçu, ceux de l'adresse. */
export async function windowParams<T>(): Promise<T | null> {
  if (inTauri) return invoke<T | null>("window_params");
  const q = new URLSearchParams(location.search);
  const id = q.get("id");
  return {
    base: q.get("base"),
    id: id === null ? null : Number(id),
    fen: q.get("fen"),
  } as T;
}

export async function openBaseWindow(path: string): Promise<void> {
  if (inTauri) return invoke("open_base_window", { path });
  (await mock()).touchRecent(path);
  await goto(`/base?base=${encodeURIComponent(path)}`);
}

/** Nouvelle fenêtre de partie : une partie d'une base, ou une position à jouer. */
export async function openGameWindow(p: Partial<GameWindowParams>): Promise<void> {
  const params = { base: p.base ?? null, id: p.id ?? null, fen: p.fen ?? null };
  if (inTauri) return invoke("open_game_window", params);
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) if (v !== null) q.set(k, String(v));
  await goto(`/game?${q}`);
}

export async function showHome(): Promise<void> {
  if (inTauri) return invoke("show_home");
  await goto("/");
}

export async function setWindowTitle(title: string): Promise<void> {
  document.title = title;
  if (!inTauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow().setTitle(title);
  // Les menus « Fenêtre » des autres fenêtres affichent ce titre.
  const { emit } = await import("@tauri-apps/api/event");
  await emit("windows-changed");
}

/** Une fenêtre ouverte du programme (menu « Fenêtre »). */
export type WindowInfo = { label: string; title: string; kind: "main" | "base" | "game"; current: boolean };

/** Fenêtres ouvertes ; dans l'aperçu, seulement la page affichée. */
export async function listWindows(): Promise<WindowInfo[]> {
  if (inTauri) return invoke<WindowInfo[]>("list_windows");
  const path = location.pathname;
  const kind = path.startsWith("/base") ? "base" : path.startsWith("/game") ? "game" : "main";
  return [{ label: kind, title: document.title, kind, current: true }];
}

/** Ramène devant une autre fenêtre du programme. */
export async function focusWindow(label: string): Promise<void> {
  if (inTauri) return invoke("focus_window", { label });
}

/** Écoute un évènement du backend ; renvoie la fonction qui arrête l'écoute. */
async function on<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(event, (e) => handler(translateBackend(e.payload)));
}

/** PGN ouvert depuis l'Explorateur alors que le programme tourne déjà. */
export const onOpenPgn = (handler: (path: string) => void) => on<string>("open-pgn", handler);
/** PGN qui a lancé le programme (double-clic), une seule fois ; `null` sinon. */
export async function takePendingPgn(): Promise<string | null> {
  return inTauri ? invoke<string | null>("take_pending_pgn") : null;
}
/** Familles FigurineCB installées et incorporables (choix de la police d'impression). */
export async function printFigurineFonts(): Promise<string[]> {
  return inTauri ? invoke<string[]>("print_figurine_fonts") : [];
}
/** Associe les fichiers .pgn à Chess DB pour l'utilisateur courant. */
export async function associatePgn(): Promise<void> {
  if (inTauri) await invoke("associate_pgn");
}
/** La liste des bases a changé (création, ajout, retrait, import, ouverture). */
export const onLibraryChanged = (handler: () => void) => on("library-changed", handler);
/** Une fenêtre s'est ouverte, fermée ou a changé de titre. */
export const onWindowsChanged = (handler: () => void) => on("windows-changed", handler);
/** Recherche à appliquer à l'onglet Parties de cette fenêtre Base (lien chessdb://games). */
export async function onBaseSearch(handler: (search: Partial<GameQuery>) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { getCurrentWebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  // Évènement adressé à cette seule fenêtre.
  return getCurrentWebviewWindow().listen<Partial<GameQuery>>("base-search", (e) => handler(e.payload));
}
/** Un lien chessdb:// n'a pas pu s'ouvrir (accueil) : le message, déjà traduit. */
export const onLinkFailed = (handler: (message: string) => void) => on<string>("link-failed", handler);
/** Des parties ont été ajoutées à une base (son chemin), ou son index des positions est prêt. */
export const onBaseChanged = (handler: (base: string) => void) => on<string>("base-changed", handler);

/** Avancement de la construction de l'index des positions d'une base (toutes les bases). */
export async function onIndexProgress(handler: (p: IndexProgress) => void): Promise<() => void> {
  if (inTauri) return on<IndexProgress>("index-progress", handler);
  return (await mock()).onIndexProgress(handler);
}

// --- Contenu d'une base ---

export async function getDatabaseInfo(base: string): Promise<DatabaseInfo> {
  if (inTauri) return invoke<DatabaseInfo>("get_database_info", { base });
  return (await mock()).getDatabaseInfo(base);
}

export async function getGames(base: string, query: GameQuery, offset: number, limit: number): Promise<GamesPage> {
  if (inTauri) return invoke<GamesPage>("get_games", { base, query, offset, limit });
  return (await mock()).getGames(base, query, offset, limit);
}

export async function getGame(base: string, id: number): Promise<Game> {
  if (inTauri) return invoke<Game>("get_game", { base, id });
  return (await mock()).getGame(base, id);
}

/**
 * Enregistre la partie dans la base : remplace la partie `id` (même numéro) ou l'ajoute
 * à la fin (`id` nul). La partie est transmise en PGN, relu par le lecteur de l'import.
 */
export async function saveGame(base: string, id: number | null, game: Game): Promise<SavedGame> {
  if (inTauri) return invoke<SavedGame>("save_game", { base, id, pgn: gamePgn(game) });
  return (await mock()).saveGame(base, id, game);
}

/** Langue de l'interface, aussi celle des messages venant de Rust. */
export async function setLanguage(ui: Locale): Promise<void> {
  if (inTauri) await invoke("set_language", { ui });
}

/** Table nom d'ouverture lichess (anglais) → nom traduit ; vide pour l'anglais. */
export async function getOpeningNames(lang: Locale): Promise<Record<string, string>> {
  if (inTauri) return invoke<Record<string, string>>("get_opening_names", { lang });
  return (await mock()).getOpeningNames(lang);
}

/** La fenêtre a (ou n'a plus) une partie modifiée non enregistrée (question en quittant). */
export async function setUnsaved(unsaved: boolean): Promise<void> {
  if (inTauri) await invoke("set_unsaved", { unsaved });
}

/** Quitte le programme sans enregistrer les parties modifiées des autres fenêtres. */
export async function quitApp(): Promise<void> {
  if (inTauri) await invoke("quit_app");
}

/** Fermer l'accueil quitterait le programme : fenêtres dont la partie n'est pas enregistrée. */
export const onQuitBlocked = (handler: (windows: string[]) => void) => on<string[]>("quit-blocked", handler);

/** Supprime des parties (ou annule leur suppression) ; renvoie le nombre de parties changées. */
export async function setGamesDeleted(base: string, ids: number[], deleted: boolean): Promise<number> {
  if (inTauri) return invoke<number>("set_games_deleted", { base, ids, deleted });
  return (await mock()).setGamesDeleted(base, ids, deleted);
}

/** Supprime les parties choisies dans une liste (ou les rétablit) ; renvoie le nombre de parties changées. */
export async function setSelectionDeleted(base: string, selection: GameSelection, deleted: boolean): Promise<number> {
  if (inTauri) return invoke<number>("set_selection_deleted", { base, selection, deleted });
  return (await mock()).setSelectionDeleted(base, selection, deleted);
}

// --- Presse-papiers et export ---

/**
 * Copie des parties d'une liste : leur PGN va dans le presse-papiers de Windows, et le
 * programme garde la copie pour les coller dans une autre base avec leurs annotations.
 */
export async function copyGames(base: string, selection: GameSelection): Promise<CopyReport> {
  if (inTauri) return invoke<CopyReport>("copy_games", { base, selection });
  return (await mock()).copyGames(base, selection);
}

/**
 * Colle à la fin de la base les parties du presse-papiers : celles copiées dans le programme,
 * ou un PGN copié ailleurs (navigateur, ChessBase, lichess). `onProgress` suit l'avancement ;
 * avec `index`, l'index des positions est mis à jour ensuite s'il le faut.
 */
export async function pasteGames(base: string, onProgress: (p: IndexProgress) => void, index = true): Promise<PasteReport> {
  if (!inTauri) return (await mock()).pasteGames(base, onProgress);
  const stop = await on<IndexProgress>("paste-progress", (p) => {
    if (p.base === base) onProgress(p);
  });
  try {
    return await invoke<PasteReport>("paste_games", { base, index });
  } finally {
    stop();
  }
}

/**
 * Copie les parties choisies d'une liste de `base` à la fin de la base `target` (menu
 * contextuel « Copier vers une base… »), sans passer par le presse-papiers.
 */
export async function copyGamesTo(
  base: string,
  selection: GameSelection,
  target: string,
  onProgress: (p: IndexProgress) => void,
  index = true,
): Promise<PasteReport> {
  if (!inTauri) return (await mock()).copyGamesTo(base, selection, target, onProgress);
  const stop = await on<IndexProgress>("paste-progress", (p) => {
    if (p.base === target) onProgress(p);
  });
  try {
    return await invoke<PasteReport>("copy_games_to", { base, selection, target, index });
  } finally {
    stop();
  }
}

/** Met un texte (le PGN d'une partie) dans le presse-papiers de Windows. */
export async function copyText(text: string): Promise<void> {
  if (inTauri) return invoke("copy_text", { text });
  await navigator.clipboard.writeText(text);
}

/** Première partie du presse-papiers, pour l'ouvrir dans une fenêtre Partie ; rejeté s'il n'y en a pas. */
export async function clipboardGame(): Promise<ClipboardGame> {
  if (inTauri) return invoke<ClipboardGame>("clipboard_game");
  return (await mock()).clipboardGame();
}

/**
 * Exporte en PGN dans le fichier `path` : les parties choisies d'une liste, ou toute la
 * base sans ses parties supprimées (`selection` nul). `onProgress` suit l'avancement.
 */
export async function exportGames(
  base: string,
  selection: GameSelection | null,
  path: string,
  onProgress: (p: IndexProgress) => void,
): Promise<ExportReport> {
  if (!inTauri) return (await mock()).exportGames(base, selection, onProgress);
  const stop = await on<IndexProgress>("export-progress", (p) => {
    if (p.base === base) onProgress(p);
  });
  try {
    return await invoke<ExportReport>("export_games", { base, selection, path, evals: settings.exportEvals });
  } finally {
    stop();
  }
}

/**
 * Imprime en PDF dans le fichier `path` : les parties d'une base (`base` et `selection`, nul =
 * toute la base) ou un PGN donné (`pgn`, ex. la partie d'une fenêtre avec ses changements).
 */
export async function printGames(
  src: { base?: string; selection?: GameSelection | null; pgn?: string; game?: number; title?: string; subtitle?: string; diagramWidthCm?: number; pagePerGame?: boolean; figurineFont?: string },
  path: string,
  onProgress: (p: IndexProgress) => void,
): Promise<ExportReport> {
  const { base = null, selection = null, pgn = null, game = null, title = null, subtitle = null, diagramWidthCm = null, pagePerGame = false, figurineFont = "auto" } = src;
  if (!inTauri) return (await mock()).printGames(base ?? "", selection, pgn, path, onProgress);
  const stop = await on<IndexProgress>("print-progress", (p) => {
    if (!base || p.base === base) onProgress(p);
  });
  try {
    return await invoke<ExportReport>("print_games", { base, selection, pgn, game, title, subtitle, diagramWidthCm, pagePerGame, figurineFont, path });
  } finally {
    stop();
  }
}

/** Écrit le PGN d'une partie dans un fichier. */
export async function writePgnFile(path: string, pgn: string): Promise<void> {
  if (inTauri) return invoke("write_pgn_file", { path, pgn });
}

/**
 * Choix du fichier à écrire (PGN, ou PDF avec `extension`, qui propose aussi Word) ; `null` si l'utilisateur annule.
 * Pour "pdf", une extension autre que .pdf/.docx est remplacée par .pdf.
 */
export async function pickSaveFile(title: string, defaultName: string, extension: "pgn" | "pdf" = "pgn"): Promise<string | null> {
  if (!inTauri) return (await mock()).pickSaveFile(defaultName);
  const { save } = await import("@tauri-apps/plugin-dialog");
  const filters =
    extension === "pdf"
      ? [
          { name: t("dialogs.print.filterPdf"), extensions: ["pdf"] },
          { name: t("dialogs.print.filterDocx"), extensions: ["docx"] },
        ]
      : [{ name: t("menus.files.filterPgn"), extensions: [extension] }];
  const path = await save({ title, defaultPath: defaultName, filters });
  if (path && extension === "pdf" && !/\.(pdf|docx)$/i.test(path)) return `${path}.pdf`;
  return path ?? null;
}

/** Autocomplétion : noms (joueurs, tournois ou lieux) qui contiennent `text`, les plus joués d'abord. */
export async function suggestNames(base: string, kind: NameKind, text: string, limit = 12): Promise<NameSuggestion[]> {
  if (inTauri) return invoke<NameSuggestion[]>("suggest_names", { base, kind, text, limit });
  return (await mock()).suggestNames(base, kind, text, limit);
}

/** Tranche de la liste des joueurs de la base, filtrée et triée. */
export async function getPlayers(base: string, query: PlayerQuery, offset: number, limit: number): Promise<PlayersPage> {
  if (inTauri) return invoke<PlayersPage>("get_players", { base, query, offset, limit });
  return (await mock()).getPlayers(base, query, offset, limit);
}

/** Fiche d'un joueur : score par couleur et tournois (ses parties : `getGames` avec `playerId`). */
export async function getPlayer(base: string, id: number): Promise<PlayerDetail> {
  if (inTauri) return invoke<PlayerDetail>("get_player", { base, id });
  return (await mock()).getPlayer(base, id);
}

/** Rapport sur un joueur, désigné par son identifiant ou son nom exact. */
export async function getPlayerReport(base: string, player: { id: number } | { name: string }): Promise<PlayerProfile> {
  const args = "id" in player ? { id: player.id } : { name: player.name };
  if (inTauri) return invoke<PlayerProfile>("get_player_report", { base, ...args });
  return (await mock()).getPlayerReport(base, player);
}

/**
 * Enregistre un rapport HTML dans Documents/Chess DB/`folder`/`fileName`.html et l'ouvre
 * dans le navigateur par défaut ; renvoie son chemin. Dans l'aperçu : nouvel onglet.
 */
export async function saveReport(folder: string, fileName: string, html: string): Promise<string> {
  if (inTauri) return invoke<string>("save_report", { folder, fileName, html });
  const url = URL.createObjectURL(new Blob([html], { type: "text/html" }));
  window.open(url, "_blank");
  return `${fileName}.html`;
}

/** Tranche de la liste des tournois de la base (un nom et une édition), filtrée et triée. */
export async function getTournaments(base: string, query: TournamentQuery, offset: number, limit: number): Promise<TournamentsPage> {
  if (inTauri) return invoke<TournamentsPage>("get_tournaments", { base, query, offset, limit });
  return (await mock()).getTournaments(base, query, offset, limit);
}

// --- Base temporaire « Presse-papiers » ---

/** Chemin de la base « Presse-papiers » (dans le dossier de données du programme). */
export async function clipboardBasePath(): Promise<string> {
  if (inTauri) return invoke<string>("clipboard_base_path");
  return (await mock()).clipboardBasePath();
}

/**
 * Remplace le contenu de la base « Presse-papiers » par les parties d'un tournoi ou d'un
 * joueur de `base` ; la fenêtre du presse-papiers s'ouvre ensuite avec `openBaseWindow`.
 */
export async function fillClipboardBase(base: string, source: ClipboardSource): Promise<ClipboardBaseReport> {
  if (inTauri) return invoke<ClipboardBaseReport>("fill_clipboard_base", { base, source });
  return (await mock()).fillClipboardBase(base, source);
}

// --- Index des positions ---

/**
 * Construit l'index des positions de la base s'il manque ou n'est plus à jour
 * (bases d'avant l'étape 15) ; l'avancement arrive par `onIndexProgress`.
 */
export async function buildPositionIndex(base: string): Promise<void> {
  if (inTauri) {
    await invoke("build_position_index", { base });
    return;
  }
  return (await mock()).buildPositionIndex(base);
}

/** État de l'index des positions (fenêtre Maintenance). */
export async function getIndexStatus(base: string): Promise<IndexStatus> {
  if (inTauri) return invoke<IndexStatus>("get_index_status", { base });
  return (await mock()).getIndexStatus(base);
}

/** Reconstruit l'index même s'il est à jour ; l'avancement arrive par `onIndexProgress`. */
export async function rebuildPositionIndex(base: string): Promise<void> {
  if (inTauri) {
    await invoke("rebuild_position_index", { base });
    return;
  }
  return (await mock()).buildPositionIndex(base, true);
}

/** Supprime l'index des positions (il sera reconstruit plus tard). */
export async function deletePositionIndex(base: string): Promise<void> {
  if (inTauri) return invoke("delete_position_index", { base });
  return (await mock()).deletePositionIndex(base);
}

/** Vérifie toutes les parties de la base (et l'index s'il est à jour). */
export async function verifyBase(base: string, onProgress: (p: IndexProgress) => void): Promise<VerifyReport> {
  if (!inTauri) return (await mock()).verifyBase(base, onProgress);
  const stop = await on<IndexProgress>("verify-progress", (p) => {
    if (p.base === base) onProgress(p);
  });
  try {
    return await invoke<VerifyReport>("verify_base", { base });
  } finally {
    stop();
  }
}

/** Recherche les doublons de la base (ne modifie rien : voir `setGamesDeleted` pour marquer). */
export async function findDuplicates(base: string): Promise<DuplicateScan> {
  if (inTauri) return invoke<DuplicateScan>("find_duplicates", { base });
  return (await mock()).findDuplicates(base);
}

/** Avancement de la recherche de doublons (même forme que la vérification). */
export async function onDuplicatesProgress(handler: (p: IndexProgress) => void): Promise<() => void> {
  if (inTauri) return on<IndexProgress>("duplicates-progress", handler);
  return (await mock()).onDuplicatesProgress(handler);
}

// --- Entretien des bases : compactage, sauvegarde, restauration, renommer, supprimer ---

/** Avancement d'un compactage, d'une copie de sauvegarde ou d'une restauration (toutes les bases). */
export async function onMaintenanceProgress(handler: (p: MaintenanceProgress) => void): Promise<() => void> {
  if (inTauri) return on<MaintenanceProgress>("maintenance-progress", handler);
  return (await mock()).onMaintenanceProgress(handler);
}
/** Parties d'une base renumérotées (compactage) ou base remplacée (restauration). */
export const onBaseRenumbered = (handler: (ev: BaseRenumbered) => void) => on<BaseRenumbered>("base-renumbered", handler);
/** Base renommée ou supprimée. */
export const onBaseMoved = (handler: (ev: BaseMoved) => void) => on<BaseMoved>("base-moved", handler);

/**
 * Nouveau numéro d'une partie après un compactage qui a retiré les numéros `removed`
 * (intervalles [début, fin[ croissants) ; `null` si elle a été retirée.
 */
export function renumbered(id: number, removed: [number, number][]): number | null {
  let shift = 0;
  for (const [start, end] of removed) {
    if (id < start) break;
    if (id < end) return null;
    shift += end - start;
  }
  return id - shift;
}

/** Ce que le compactage retirerait (parties supprimées, place perdue). */
export async function compactEstimate(base: string): Promise<CompactEstimate> {
  if (inTauri) return invoke<CompactEstimate>("compact_estimate", { base });
  return (await mock()).compactEstimate(base);
}

/**
 * Compacte la base (définitif) ; avec `backup`, écrit d'abord une copie de sauvegarde dans
 * ce fichier. L'avancement arrive par `onMaintenanceProgress` (clé : la base).
 */
export async function compactBase(base: string, backup: string | null): Promise<CompactReport> {
  if (inTauri) return invoke<CompactReport>("compact_base", { base, backup });
  return (await mock()).compactBase(base, backup);
}

/** Dossier proposé pour les copies de sauvegarde (créé au besoin). */
export async function backupDir(): Promise<string> {
  if (inTauri) return invoke<string>("backup_dir");
  return "C:\\Users\\Vous\\Documents\\Chess DB\\Sauvegardes";
}

/** Nom proposé pour une copie de sauvegarde : « Nom de la base 2026-11-17 22h40.cdbak ». */
export function backupFileName(baseName: string, date = new Date()): string {
  const two = (n: number) => String(n).padStart(2, "0");
  const stamp = `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())} ${two(date.getHours())}h${two(date.getMinutes())}`;
  const name = baseName.replace(/[\\/:*?"<>|]+/g, " ").trim() || "Base";
  return `${name} ${stamp}.cdbak`;
}

/** Chemin proposé pour une nouvelle copie de sauvegarde de la base `baseName`. */
export async function suggestedBackupPath(baseName: string): Promise<string> {
  return `${await backupDir()}\\${backupFileName(baseName)}`;
}

/** Écrit une copie de sauvegarde de la base dans `path` (avancement : `onMaintenanceProgress`). */
export async function backupBase(base: string, path: string): Promise<BackupInfo> {
  if (inTauri) return invoke<BackupInfo>("backup_base", { base, path });
  return (await mock()).backupBase(base, path);
}

/** En-tête d'une copie de sauvegarde (nom, parties, date), avant de la restaurer. */
export async function backupInfo(path: string): Promise<BackupInfo> {
  if (inTauri) return invoke<BackupInfo>("backup_info", { path });
  return (await mock()).backupInfo(path);
}

/**
 * Restaure une copie de sauvegarde : dans une nouvelle base de Mes bases (`target` nul) ou
 * à la place de la base `target`. Avancement : `onMaintenanceProgress` (clé : le fichier).
 */
export async function restoreBackup(path: string, target: string | null, index = true): Promise<BaseSummary> {
  if (inTauri) return invoke<BaseSummary>("restore_backup", { path, target, index });
  return (await mock()).restoreBackup(path, target);
}

/** Renomme une base (nom affiché et dossier) ; sa fenêtre doit être fermée. */
export async function renameBase(path: string, name: string): Promise<BaseSummary> {
  if (inTauri) return invoke<BaseSummary>("rename_base", { path, name });
  return (await mock()).renameBase(path, name);
}

/** Met une base dans la corbeille de Windows ; sa fenêtre doit être fermée. */
export async function deleteBase(path: string): Promise<void> {
  if (inTauri) return invoke("delete_base", { path });
  return (await mock()).deleteBase(path);
}

/** Choix du fichier où écrire une copie de sauvegarde ; `null` si l'utilisateur annule. */
export async function pickBackupSaveFile(defaultPath: string): Promise<string | null> {
  if (!inTauri) return defaultPath;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({
    title: t("menus.files.backupSaveTitle"),
    defaultPath,
    filters: [{ name: t("menus.files.filterBackup"), extensions: ["cdbak"] }],
  });
  return path ?? null;
}

/** Choix d'une copie de sauvegarde à restaurer ; `null` si l'utilisateur annule. */
export async function pickBackupFile(): Promise<string | null> {
  if (!inTauri) return (await mock()).pickBackupFile();
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({
    title: t("menus.files.backupOpenTitle"),
    defaultPath: await backupDir(),
    multiple: false,
    directory: false,
    filters: [{ name: t("menus.files.filterBackup"), extensions: ["cdbak"] }],
  });
  return typeof path === "string" ? path : null;
}

/** Fenêtres dont la partie n'est pas enregistrée (pour quitter). */
export async function unsavedWindows(): Promise<WindowInfo[]> {
  if (inTauri) return invoke<WindowInfo[]>("unsaved_windows");
  return [];
}

/** Demande aux fenêtres Partie non enregistrées d'enregistrer leur partie. */
export async function requestSaves(): Promise<string[]> {
  if (inTauri) return invoke<string[]>("request_saves");
  return [];
}

/** L'accueil demande à cette fenêtre Partie d'enregistrer sa partie (avant de quitter). */
export async function onSaveRequest(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { getCurrentWebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  // Évènement adressé à cette seule fenêtre.
  return getCurrentWebviewWindow().listen("save-request", () => handler());
}

/** Parties de la base qui atteignent la position, avec leur score (construit l'index au besoin). */
export async function searchPosition(base: string, fen: string): Promise<PositionSearch> {
  if (inTauri) return invoke<PositionSearch>("search_position", { base, fen });
  return (await mock()).searchPosition(base, fen);
}

/**
 * Arbre d'ouvertures de la position dans la base (coups suivants, score, joueurs
 * notables) ; `null` si l'index des positions de la base n'est pas construit.
 */
export async function getPositionTree(base: string, fen: string): Promise<PositionTree | null> {
  if (inTauri) return invoke<PositionTree | null>("get_position_tree", { base, fen });
  return (await mock()).getPositionTree(base, fen);
}

// --- Échiquier ---

/** Coups légaux de la position `fen`. */
export async function legalMoves(fen: string): Promise<PositionMoves> {
  if (inTauri) return invoke<PositionMoves>("legal_moves", { fen });
  return (await import("$lib/mock/movegen")).legalMoves(fen);
}

/** Classe les coups candidats (UCI) de la position, du meilleur au moins bon (Heumas). */
export async function heumasRank(fen: string, moves: string[], ply: number): Promise<HeumasRanking> {
  if (inTauri) return invoke<HeumasRanking>("heumas_rank", { fen, moves, ply });
  return (await import("$lib/mock/movegen")).heumasRank(fen, moves, ply);
}

/** Vérifie une position saisie ; la promesse est rejetée avec la raison du refus. */
export async function checkPosition(fen: string): Promise<CheckedPosition> {
  if (inTauri) return invoke<CheckedPosition>("check_position", { fen });
  return (await import("$lib/mock/movegen")).checkPosition(fen);
}

// --- Moteurs UCI ---

const mockEngine = () => import("$lib/mock/engine");

/** Moteurs de l'utilisateur. */
export async function listEngines(): Promise<EngineConfig[]> {
  if (inTauri) return invoke<EngineConfig[]>("list_engines");
  return (await mockEngine()).listEngines();
}

/** Remplace la liste des moteurs ; renvoie la liste enregistrée (identifiants des nouveaux). */
export async function saveEngines(engines: EngineConfig[]): Promise<EngineConfig[]> {
  if (inTauri) return invoke<EngineConfig[]>("save_engines", { engines });
  return (await mockEngine()).saveEngines(engines);
}

/** Lance le programme le temps de lire son nom et ses options ; rejeté si ce n'est pas un moteur UCI. */
export async function probeEngine(path: string): Promise<EngineInfo> {
  if (inTauri) return invoke<EngineInfo>("probe_engine", { path });
  return (await mockEngine()).probeEngine(path);
}

/** Mémoire vive de la machine en Mo ; null si inconnue (pas de plafond). */
export async function systemRamMb(): Promise<number | null> {
  if (inTauri) return invoke<number | null>("system_ram_mb");
  return null;
}

/**
 * Analyse `fen` avec le moteur `engine` et `lines` lignes, à la place de la position
 * précédente de cette fenêtre ; l'analyse arrive par `onEngineAnalysis`.
 */
export async function engineAnalyse(engine: string, fen: string, lines: number): Promise<void> {
  if (inTauri) return invoke("engine_analyse", { engine, fen, lines });
  return (await mockEngine()).engineAnalyse(engine, fen, lines);
}

/** Arrête le moteur de cette fenêtre. */
export async function engineStop(): Promise<void> {
  if (inTauri) return invoke("engine_stop");
  return (await mockEngine()).engineStop();
}

/** Analyse en cours du moteur de cette fenêtre. */
export async function onEngineAnalysis(handler: (ev: AnalysisEvent) => void): Promise<() => void> {
  if (!inTauri) return (await mockEngine()).onEngineAnalysis(handler);
  const { getCurrentWebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  // Évènement adressé à cette seule fenêtre.
  return getCurrentWebviewWindow().listen<AnalysisEvent>("engine-analysis", (e) => handler(translateBackend(e.payload)));
}

/** La liste des moteurs a changé (dans n'importe quelle fenêtre). */
export async function onEnginesChanged(handler: () => void): Promise<() => void> {
  if (!inTauri) return (await mockEngine()).onEnginesChanged(handler);
  return on("engines-changed", handler);
}

/** Choix du programme d'un moteur ; `null` si l'utilisateur annule. */
export async function pickEngineFile(): Promise<string | null> {
  if (!inTauri) return (await mockEngine()).pickEngineFile();
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({
    title: t("menus.files.engineTitle"),
    multiple: false,
    directory: false,
    filters: [
      { name: t("menus.files.filterPrograms"), extensions: ["exe"] },
      { name: t("menus.files.filterAll"), extensions: ["*"] },
    ],
  });
  return typeof path === "string" ? path : null;
}

// --- Fichiers ---

/** Choix d'un fichier PGN à importer ; `null` si l'utilisateur annule. */
export async function pickPgnFile(): Promise<string | null> {
  if (!inTauri) return (await mock()).pickPgnFile();
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({
    title: t("menus.files.importPgnTitle"),
    multiple: false,
    directory: false,
    filters: [
      { name: t("menus.files.filterPgn"), extensions: ["pgn"] },
      { name: t("menus.files.filterAll"), extensions: ["*"] },
    ],
  });
  return typeof path === "string" ? path : null;
}

/** Choix d'un fichier son (coup, prise) ; `null` si l'utilisateur annule (ou hors de l'app). */
export async function pickSoundFile(name: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({
    title: t("sound.pickTitle", { name }),
    multiple: false,
    directory: false,
    filters: [
      { name: t("sound.filterSounds"), extensions: ["wav", "mp3", "ogg", "flac"] },
      { name: t("sound.filterAll"), extensions: ["*"] },
    ],
  });
  return typeof path === "string" ? path : null;
}

/** Contenu d'un fichier son choisi par l'utilisateur. */
export async function readSoundFile(path: string): Promise<ArrayBuffer> {
  if (!inTauri) throw new Error(t("menus.sound.previewUnavailable"));
  return invoke<ArrayBuffer>("read_sound_file", { path });
}

/** Choix d'un dossier ; `null` si l'utilisateur annule. */
export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri) return (await mock()).pickFolder();
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({ title, directory: true, multiple: false });
  return typeof path === "string" ? path : null;
}

/** Montre un dossier dans l'Explorateur. */
export async function revealFolder(path: string): Promise<void> {
  if (!inTauri) return;
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
  await revealItemInDir(path);
}

/**
 * Importe un fichier PGN à la suite de la base `base` ; `onProgress` suit l'avancement.
 * Avec `index`, l'index des positions est ensuite reconstruit (avancement : `onIndexProgress`).
 */
export async function importPgn(
  base: string,
  path: string,
  onProgress: (p: ImportProgress) => void,
  index = true,
): Promise<ImportReport> {
  if (!inTauri) return (await mock()).importPgn(base, path, onProgress);
  const { listen } = await import("@tauri-apps/api/event");
  const stop = await listen<ImportProgress & { base: string }>("import-progress", (e) => {
    if (e.payload.base === base) onProgress(translateBackend(e.payload));
  });
  try {
    return await invoke<ImportReport>("import_pgn", { base, path, index });
  } finally {
    stop();
  }
}

// --- Import depuis Internet (The Week in Chess, joueur Lichess ou Chess.com) ---

const mockOnline = () => import("$lib/mock/online");

/** Ouvre une adresse web dans le navigateur. */
export async function openUrl(url: string): Promise<void> {
  if (!inTauri) {
    window.open(url, "_blank", "noopener");
    return;
  }
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}

/** Dernier numéro de TWIC paru, derniers numéros avec leur date, dernier importé dans `base` (null : nouvelle base). */
export async function twicInfo(base: string | null): Promise<TwicInfo> {
  if (!inTauri) return (await mockOnline()).twicInfo(base);
  return invoke<TwicInfo>("twic_info", { base });
}

/** Fiche d'un joueur, avec la date de sa dernière partie déjà importée dans `base` (null : nouvelle base). */
export async function playerProfile(base: string | null, site: OnlineSite, username: string): Promise<OnlinePlayerProfile> {
  if (!inTauri) return (await mockOnline()).playerProfile(base, site, username);
  return invoke<OnlinePlayerProfile>("player_profile", { base, site, username });
}

/** Suit l'import en ligne de `base` le temps de `work`. */
async function withOnlineProgress<T>(base: string, onProgress: (p: OnlineProgress) => void, work: () => Promise<T>): Promise<T> {
  const { listen } = await import("@tauri-apps/api/event");
  const stop = await listen<OnlineProgress>("online-progress", (e) => {
    if (e.payload.base === base) onProgress(e.payload);
  });
  try {
    return await work();
  } finally {
    stop();
  }
}

/**
 * Importe des numéros de The Week in Chess dans `base` (un lot par numéro). Avec `index`,
 * l'index des positions est complété à la fin (avancement : `onIndexProgress`).
 */
export async function importTwic(
  base: string,
  range: TwicRange,
  onProgress: (p: OnlineProgress) => void,
  index = true,
): Promise<OnlineReport> {
  if (!inTauri) return (await mockOnline()).importTwic(base, range, onProgress);
  return withOnlineProgress(base, onProgress, () => invoke<OnlineReport>("import_twic", { base, range, index }));
}

/** Importe dans `base` les parties d'un joueur Lichess ou Chess.com (doublons écartés). */
export async function importPlayer(
  base: string,
  options: PlayerImportOptions,
  onProgress: (p: OnlineProgress) => void,
  index = true,
): Promise<OnlineReport> {
  if (!inTauri) return (await mockOnline()).importPlayer(base, options, onProgress);
  return withOnlineProgress(base, onProgress, () => invoke<OnlineReport>("import_player", { base, options, index }));
}

/** Arrête l'import en ligne de `base` : les lots déjà importés restent. */
export async function cancelOnlineImport(base: string): Promise<void> {
  if (!inTauri) return (await mockOnline()).cancelOnlineImport(base);
  await invoke("cancel_online_import", { base });
}

// --- Analyse de toute une partie, d'une sélection ou d'une base (étape 25) ---

const mockReview = () => import("$lib/mock/review");

/**
 * Analyse la ligne principale (`moves` en UCI depuis `fen`, `null` = position initiale) pour
 * cette fenêtre ; progression et résultat par `onGameReview`. Si c'est la partie `id` de
 * `base` et que ses coups n'ont pas changé, l'analyse y est enregistrée.
 */
/** Fournisseur d'IA actif (nom, réglage de la réflexion), pour la fenêtre d'analyse. */
export async function aiStatus(): Promise<AiStatus> {
  if (inTauri) return invoke<AiStatus>("ai_status");
  return (await mock()).aiStatus();
}

/** Coût prévu du commentaire de la partie par l'IA, avant l'appel. */
export async function aiEstimateGame(game: Game, review: Review, level: AiLevel): Promise<AiEstimate> {
  if (inTauri) return invoke<AiEstimate>("ai_estimate_game", { pgn: gamePgn(game), review, level });
  return (await mock()).aiEstimateGame(game, review, level);
}

/** Coût prévu des commentaires de l'IA sur les parties choisies (toute la base si `selection` est `null`). */
export async function aiEstimateBase(base: string, selection: GameSelection | null, level: AiLevel, redo: boolean): Promise<BaseAiEstimate> {
  if (inTauri) return invoke<BaseAiEstimate>("ai_estimate_base", { base, selection, level, redo });
  return (await mock()).aiEstimateBase(base, selection, level, redo);
}

/**
 * Fait commenter les parties choisies par l'IA et les réécrit dans la base (`redo` : aussi celles déjà
 * commentées par une IA). Progression par `onBaseAi` ; `stopReview` l'arrête.
 */
export async function startBaseAi(base: string, selection: GameSelection | null, level: AiLevel, redo: boolean): Promise<void> {
  if (inTauri) return invoke("start_base_ai", { base, selection, level, redo });
  return (await mock()).startBaseAi(base, selection, level, redo);
}

/** Progression du lot de commentaires de l'IA lancé par cette fenêtre. */
export async function onBaseAi(handler: (ev: BaseAiEvent) => void): Promise<() => void> {
  if (!inTauri) return (await mock()).onBaseAi(handler);
  return windowListen("base-ai", handler);
}

/** La partie commentée par l'IA d'après l'analyse du moteur, avec ce qui a été écrit ou écarté. */
export async function aiCommentGame(game: Game, review: Review, level: AiLevel): Promise<AiCommented> {
  if (inTauri) return invoke<AiCommented>("ai_comment_game", { pgn: gamePgn(game), review, level });
  return (await mock()).aiCommentGame(game, review, level);
}

export async function startGameReview(
  base: string | null,
  id: number | null,
  fen: string | null,
  moves: string[],
  settings: ReviewSettings,
): Promise<void> {
  if (inTauri) return invoke("start_game_review", { base, id, fen, moves, settings });
  return (await mockReview()).startGameReview(base, id, fen, moves, settings);
}

/** Arrête l'analyse de cette fenêtre (partie ou base). */
export async function stopReview(): Promise<void> {
  if (inTauri) return invoke("stop_review");
  (await mock()).stopBaseAi();
  return (await mockReview()).stopReview();
}

/** Analyse enregistrée de la partie `id`, ou `null`. */
export async function getGameReview(base: string, id: number): Promise<ReviewView | null> {
  if (inTauri) return invoke<ReviewView | null>("get_game_review", { base, id });
  return (await mockReview()).getGameReview(base, id);
}

/** La partie vient d'être enregistrée : son analyse en attente y est enregistrée si les coups sont les mêmes. */
export async function attachReview(base: string, id: number): Promise<boolean> {
  if (inTauri) return invoke<boolean>("attach_review", { base, id });
  return (await mockReview()).attachReview(base, id);
}

/** Efface l'analyse de la fenêtre (en attente) et, si elle est donnée, l'analyse enregistrée de la partie. */
export async function deleteGameReview(base: string | null, id: number | null): Promise<boolean> {
  if (inTauri) return invoke<boolean>("delete_game_review", { base, id });
  return (await mockReview()).deleteGameReview(base, id);
}

/** La partie avec les annotations de l'analyse (signe, commentaire, ligne du moteur en variante). */
export async function annotateGame(game: Game, notes: ReviewNote[]): Promise<Game> {
  if (inTauri) return invoke<Game>("annotate_game", { pgn: gamePgn(game), notes });
  return (await mockReview()).annotateGame(game, notes);
}

/** Parties à analyser (toute la base si `selection` est `null`), pour annoncer la durée. */
export async function baseReviewEstimate(base: string, selection: GameSelection | null): Promise<ReviewEstimate> {
  if (inTauri) return invoke<ReviewEstimate>("base_review_estimate", { base, selection });
  return (await mockReview()).baseReviewEstimate(base, selection);
}

/**
 * Analyse des parties d'une base avec `workers` moteurs en parallèle ; chaque partie est
 * remplacée par sa version annotée. Progression par `onBaseReview`.
 */
export async function startBaseReview(
  base: string,
  selection: GameSelection | null,
  settings: ReviewSettings,
  workers: number,
  redo: boolean,
): Promise<void> {
  if (inTauri) return invoke("start_base_review", { base, selection, settings, workers, redo });
  return (await mockReview()).startBaseReview(base, selection, settings, workers, redo);
}

async function windowListen<T>(event: string, handler: (p: T) => void): Promise<() => void> {
  const { getCurrentWebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  // Évènement adressé à cette seule fenêtre.
  return getCurrentWebviewWindow().listen<T>(event, (e) => handler(translateBackend(e.payload)));
}

/** Progression et résultat de l'analyse de la partie de cette fenêtre. */
export async function onGameReview(handler: (ev: GameReviewEvent) => void): Promise<() => void> {
  if (!inTauri) return (await mockReview()).onGameReview(handler);
  return windowListen("game-review", handler);
}

/** Progression de l'analyse d'une sélection ou d'une base lancée par cette fenêtre. */
export async function onBaseReview(handler: (ev: BaseReviewEvent) => void): Promise<() => void> {
  if (!inTauri) return (await mockReview()).onBaseReview(handler);
  return windowListen("base-review", handler);
}
