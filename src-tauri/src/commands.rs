//! Commandes Tauri (IPC) exposées au frontend.
//!
//! Depuis le JS (noms d'arguments en camelCase, convertis par Tauri) :
//! ```js
//! const { invoke } = window.__TAURI__.core;
//! await invoke('get_database_info');
//! await invoke('import_pgn', { path: 'C:\\chess\\twic.pgn' });
//! await invoke('get_games', { query: { player: 'carlsen', sort: 'date', descending: true }, offset: 0, limit: 200 });
//! await invoke('get_game', { id: 42 });
//! await invoke('legal_moves', { fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1' });
//! await invoke('check_position', { fen: '4k3/8/8/8/8/8/8/4K3 w - - 0 1' });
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

use crate::storage::query::{GameQuery, QueryCache};
use crate::storage::{Database, Game, GameHeader, ImportProgress, ImportReport};

pub const IMPORT_PROGRESS_EVENT: &str = "import-progress";
pub const MAX_PAGE_SIZE: usize = 1000;

pub struct AppState {
    pub db: Mutex<Database>,
    pub dir: PathBuf,
    /// Dernière requête de la liste de parties (voir [`QueryCache`]).
    pub query_cache: Mutex<QueryCache>,
    /// Message à afficher au démarrage (base d'un ancien format mise de côté).
    pub notice: Option<String>,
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
    pub notice: Option<String>,
}

#[tauri::command]
pub async fn get_database_info(state: State<'_, AppState>) -> CmdResult<DatabaseInfo> {
    let db = lock_db(&state)?;
    Ok(DatabaseInfo {
        path: state.dir.display().to_string(),
        games: db.len(),
        players: db.player_count(),
        events: db.event_count(),
        notice: state.notice.clone(),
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
    /// Nombre de parties satisfaisant la requête.
    pub total: u64,
    pub offset: u64,
    pub games: Vec<GameHeader>,
}

/// Tranche `[offset, offset + limit)` de la liste filtrée et triée (au plus 1000 lignes).
/// La requête complète est mise en cache : faire défiler la liste ne relance ni
/// filtre ni tri, seuls les en-têtes de la tranche sont lus.
#[tauri::command]
pub async fn get_games(
    state: State<'_, AppState>,
    query: Option<GameQuery>,
    offset: u64,
    limit: usize,
) -> CmdResult<GamesPage> {
    let limit = limit.clamp(1, MAX_PAGE_SIZE);
    let db = lock_db(&state)?;
    let ids = {
        let mut cache = state.query_cache.lock().unwrap_or_else(|p| p.into_inner());
        cache.run(&db, &query.unwrap_or_default())
    };
    let start = (offset as usize).min(ids.len());
    let end = start.saturating_add(limit).min(ids.len());
    let games = ids[start..end].iter().filter_map(|&id| db.header(id as u64)).collect();
    Ok(GamesPage { total: ids.len() as u64, offset, games })
}

/// Partie complète (en-tête, FEN de départ éventuelle, coups SAN).
#[tauri::command]
pub async fn get_game(state: State<'_, AppState>, id: u64) -> CmdResult<Game> {
    lock_db(&state)?.game(id).map_err(|e| e.to_string())
}

/// Coups légaux d'une position, avec le SAN et la FEN atteinte (échiquier interactif).
#[tauri::command]
pub async fn legal_moves(fen: String) -> CmdResult<crate::position::PositionMoves> {
    crate::position::legal_moves(&fen)
}

/// Vérifie une position saisie ; renvoie la FEN corrigée ou la raison du refus.
#[tauri::command]
pub async fn check_position(fen: String) -> CmdResult<crate::position::CheckedPosition> {
    crate::position::check_position(&fen)
}
