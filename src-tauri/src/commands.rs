//! Commandes Tauri (IPC) exposées au frontend.
//!
//! Depuis le JS (noms d'arguments en camelCase, convertis par Tauri) :
//! ```js
//! const { invoke } = window.__TAURI__.core;
//! await invoke('get_database_info');
//! await invoke('import_pgn', { path: 'C:\\chess\\twic.pgn' });
//! await invoke('get_games', { page: 0, pageSize: 100 });
//! await invoke('get_game', { id: 42 });
//! ```
//! L'import émet l'évènement `import-progress` (voir [`ImportProgressEvent`]).
//!
//! Toutes les commandes sont `async` : elles tournent hors du thread principal
//! et ne gèlent jamais la fenêtre.

use std::fs::File;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, TryLockError};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::storage::{Database, Game, GameHeader, ImportProgress, ImportReport};

pub const IMPORT_PROGRESS_EVENT: &str = "import-progress";
pub const MAX_PAGE_SIZE: usize = 1000;

pub struct AppState {
    pub db: Mutex<Database>,
    pub dir: PathBuf,
}

/// Erreur renvoyée au JS : la promesse `invoke` est rejetée avec ce message.
type CmdResult<T> = Result<T, String>;

fn lock_db(state: &AppState) -> CmdResult<MutexGuard<'_, Database>> {
    match state.db.try_lock() {
        Ok(guard) => Ok(guard),
        Err(TryLockError::WouldBlock) => Err("Un import est en cours, réessayez quand il sera terminé.".into()),
        // Une commande a paniqué en tenant le verrou : la base reste utilisable,
        // ses invariants sont garantis par les fichiers (voir storage::Database::reload).
        Err(TryLockError::Poisoned(p)) => Ok(p.into_inner()),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseInfo {
    pub path: String,
    pub games: u64,
    pub players: usize,
    pub events: usize,
}

#[tauri::command]
pub async fn get_database_info(state: State<'_, AppState>) -> CmdResult<DatabaseInfo> {
    let db = lock_db(&state)?;
    Ok(DatabaseInfo {
        path: state.dir.display().to_string(),
        games: db.len(),
        players: db.player_count(),
        events: db.event_count(),
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgressEvent {
    #[serde(flatten)]
    pub progress: ImportProgress,
    pub total_bytes: u64,
}

/// Importe un fichier PGN à la suite de la base courante.
#[tauri::command]
pub async fn import_pgn(app: AppHandle, path: String) -> CmdResult<ImportReport> {
    let file = File::open(&path).map_err(|e| format!("Impossible d'ouvrir « {path} » : {e}"))?;
    let total_bytes = file.metadata().map(|m| m.len()).unwrap_or(0);

    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut db = lock_db(&state)?;
        db.import_pgn(file, |progress| {
            let _ = app.emit(
                IMPORT_PROGRESS_EVENT,
                ImportProgressEvent { progress: progress.clone(), total_bytes },
            );
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Tâche d'import interrompue : {e}"))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamesPage {
    pub total: u64,
    pub page: u64,
    pub page_size: usize,
    pub games: Vec<GameHeader>,
}

/// Liste paginée des en-têtes (pages numérotées à partir de 0, au plus 1000 lignes).
/// Les filtres viendront avec la liste de parties (étape 7) et l'index SQLite.
#[tauri::command]
pub async fn get_games(state: State<'_, AppState>, page: u64, page_size: usize) -> CmdResult<GamesPage> {
    let page_size = page_size.clamp(1, MAX_PAGE_SIZE);
    let db = lock_db(&state)?;
    let start = page.saturating_mul(page_size as u64);
    Ok(GamesPage { total: db.len(), page, page_size, games: db.headers(start, page_size) })
}

/// Partie complète (en-tête, FEN de départ éventuelle, coups SAN).
#[tauri::command]
pub async fn get_game(state: State<'_, AppState>, id: u64) -> CmdResult<Game> {
    lock_db(&state)?.game(id).map_err(|e| e.to_string())
}
