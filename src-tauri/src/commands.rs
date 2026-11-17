//! Commandes Tauri (IPC) exposées au frontend.
//!
//! Depuis le JS (noms d'arguments en camelCase, convertis par Tauri) :
//! ```js
//! const { invoke } = window.__TAURI__.core;
//! await invoke('get_library');
//! await invoke('create_base', { name: 'Mes parties' });
//! await invoke('open_base_window', { path: 'C:\\…\\Mes parties' });
//! await invoke('get_database_info', { base: 'C:\\…\\Mes parties' });
//! await invoke('import_pgn', { base: 'C:\\…\\Mes parties', path: 'C:\\chess\\twic.pgn' });
//! await invoke('get_games', { base, query: { player: 'carlsen', sort: 'date', descending: true }, offset: 0, limit: 200 });
//! await invoke('get_game', { base, id: 42 });
//! await invoke('get_players', { base, query: { name: 'carl', sort: 'games', descending: true }, offset: 0, limit: 200 });
//! await invoke('get_player', { base, id: 1234 });
//! await invoke('open_game_window', { base, id: 42 });
//! await invoke('legal_moves', { fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1' });
//! await invoke('check_position', { fen: '4k3/8/8/8/8/8/8/4K3 w - - 0 1' });
//! ```
//! Évènements : `import-progress` (voir [`ImportProgressEvent`]), `library-changed`
//! (la liste des bases a changé) et `base-changed` (des parties ont été ajoutées
//! à une base ; la charge utile est son chemin).
//!
//! Toutes les commandes sont `async` : elles tournent hors du thread principal
//! et ne gèlent jamais les fenêtres (sous Windows, créer une fenêtre depuis une
//! commande synchrone peut bloquer l'application).

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State, Window};

use crate::library::{self, BaseSummary, Library, LibraryView, Location};
use crate::storage::players::{PlayerCache, PlayerDetail, PlayerQuery, PlayerRow};
use crate::storage::query::{GameQuery, QueryCache};
use crate::storage::{Database, DbError, Game, GameHeader, ImportProgress, ImportReport};
use crate::windows::{self, Windows};

pub const IMPORT_PROGRESS_EVENT: &str = "import-progress";
pub const LIBRARY_CHANGED_EVENT: &str = "library-changed";
pub const BASE_CHANGED_EVENT: &str = "base-changed";
pub const MAX_PAGE_SIZE: usize = 1000;

/// Une base ouverte : la base elle-même et le cache de sa liste de parties.
pub struct OpenBase {
    pub db: Mutex<Database>,
    pub query_cache: Mutex<QueryCache>,
    /// Statistiques par joueur et liste des joueurs (onglet Joueurs).
    pub player_cache: Mutex<PlayerCache>,
    /// Un import est en cours : les lectures sont refusées au lieu d'attendre sa fin.
    pub importing: AtomicBool,
    /// Message à afficher à l'ouverture (base d'un ancien format mise de côté).
    pub notice: Option<String>,
}

pub struct AppState {
    pub library_file: PathBuf,
    pub library: Mutex<Library>,
    /// Bases ouvertes, par dossier ; elles restent ouvertes jusqu'à la fin du programme.
    pub bases: Mutex<HashMap<PathBuf, Arc<OpenBase>>>,
    pub windows: Mutex<Windows>,
}

/// Erreur renvoyée au JS : la promesse `invoke` est rejetée avec ce message.
type CmdResult<T> = Result<T, String>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub const IMPORT_BUSY: &str = "Un import est en cours dans cette base, réessayez quand il sera terminé.";

/// Accès à la base pour une lecture. Les commandes d'une fenêtre arrivent en même
/// temps (informations, liste, aperçu…) : une lecture attend la fin d'une autre,
/// qui ne dure que quelques millisecondes. Pendant un import seulement, elle est
/// refusée aussitôt plutôt que d'attendre de longues minutes.
fn lock_db(base: &OpenBase) -> CmdResult<MutexGuard<'_, Database>> {
    loop {
        match base.db.try_lock() {
            Ok(guard) => return Ok(guard),
            Err(TryLockError::WouldBlock) if base.importing.load(Ordering::Acquire) => return Err(IMPORT_BUSY.into()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(2)),
            // Une commande a paniqué en tenant le verrou : la base reste utilisable,
            // ses invariants sont garantis par les fichiers (voir storage::Database::reload).
            Err(TryLockError::Poisoned(p)) => return Ok(p.into_inner()),
        }
    }
}

/// Marque l'import en cours pendant sa durée de vie.
struct Importing<'a>(&'a AtomicBool);

impl Drop for Importing<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Ouvre une base ; une base d'un ancien format est renommée (jamais supprimée)
/// et remplacée par une base vide, avec un message pour l'utilisateur.
pub fn open_database(dir: &Path) -> Result<(Database, Option<String>), Box<dyn std::error::Error>> {
    match Database::open(dir) {
        Ok(db) => Ok((db, None)),
        Err(DbError::OldFormat(version)) => {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut backup = dir.with_file_name(format!("{name}-format-{version}"));
            let mut n = 2;
            while backup.exists() {
                backup = dir.with_file_name(format!("{name}-format-{version}-{n}"));
                n += 1;
            }
            std::fs::rename(dir, &backup)?;
            let notice = format!(
                "Cette base était dans un ancien format (version {version}). Elle a été mise de côté dans « {} » ; \
                 réimportez vos fichiers PGN pour retrouver vos parties avec leurs commentaires et variantes.",
                backup.display()
            );
            Ok((Database::open(dir)?, Some(notice)))
        }
        Err(e) => Err(e.into()),
    }
}

/// La base `path`, ouverte au premier usage.
fn base(state: &AppState, path: &str) -> CmdResult<Arc<OpenBase>> {
    let dir = PathBuf::from(path);
    let mut bases = lock(&state.bases);
    if let Some(b) = bases.get(&dir) {
        return Ok(b.clone());
    }
    if !library::is_base(&dir) {
        return Err(format!("La base « {} » est introuvable.", dir.display()));
    }
    let (db, notice) = open_database(&dir).map_err(|e| format!("Impossible d'ouvrir « {} » : {e}", dir.display()))?;
    let open = Arc::new(OpenBase {
        db: Mutex::new(db),
        query_cache: Mutex::default(),
        player_cache: Mutex::default(),
        importing: AtomicBool::new(false),
        notice,
    });
    bases.insert(dir, open.clone());
    Ok(open)
}

fn save_library(state: &AppState, lib: &Library) -> CmdResult<()> {
    lib.save(&state.library_file).map_err(|e| format!("Impossible d'enregistrer la liste des bases : {e}"))
}

// --- Bibliothèque ---

#[tauri::command]
pub async fn get_library(state: State<'_, AppState>) -> CmdResult<LibraryView> {
    Ok(lock(&state.library).view())
}

/// Change le dossier « Mes bases ».
#[tauri::command]
pub async fn set_my_bases_dir(app: AppHandle, state: State<'_, AppState>, path: String) -> CmdResult<LibraryView> {
    let mut lib = lock(&state.library);
    lib.my_bases_dir = PathBuf::from(path);
    save_library(&state, &lib)?;
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(lib.view())
}

/// Crée une base vide dans « Mes bases ».
#[tauri::command]
pub async fn create_base(app: AppHandle, state: State<'_, AppState>, name: String) -> CmdResult<BaseSummary> {
    let dir = lock(&state.library).new_base_dir(&name)?;
    let db = Database::open(&dir).map_err(|e| e.to_string())?;
    db.set_name(library::check_name(&name)?).map_err(|e| e.to_string())?;
    drop(db);
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(library::summary(&dir, Location::Mine))
}

/// Ajoute à la liste une base située dans un autre dossier.
#[tauri::command]
pub async fn add_base(app: AppHandle, state: State<'_, AppState>, path: String) -> CmdResult<BaseSummary> {
    let dir = PathBuf::from(path);
    let mut lib = lock(&state.library);
    lib.add(&dir)?;
    save_library(&state, &lib)?;
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(library::summary(&dir, Location::Added))
}

/// Retire une base de la liste (ses fichiers restent sur le disque).
#[tauri::command]
pub async fn remove_base(app: AppHandle, state: State<'_, AppState>, path: String) -> CmdResult<()> {
    let mut lib = lock(&state.library);
    lib.remove(Path::new(&path));
    save_library(&state, &lib)?;
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(())
}

// --- Fenêtres ---

/// Paramètres de la fenêtre qui appelle (base, partie) ; `null` pour l'accueil.
#[tauri::command]
pub async fn window_params(window: Window, state: State<'_, AppState>) -> CmdResult<serde_json::Value> {
    Ok(lock(&state.windows).params(window.label()))
}

/// Ouvre la fenêtre d'une base (ou la ramène devant) et la note dans les récentes.
#[tauri::command]
pub async fn open_base_window(app: AppHandle, state: State<'_, AppState>, path: String) -> CmdResult<()> {
    let dir = PathBuf::from(&path);
    if !library::is_base(&dir) {
        return Err(format!("La base « {path} » est introuvable."));
    }
    let title = {
        let mut lib = lock(&state.library);
        lib.touch(&dir);
        save_library(&state, &lib)?;
        library::summary(&dir, Location::Added).name
    };
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    windows::open_base(&app, &mut lock(&state.windows), &dir, &title).map_err(|e| e.to_string())
}

/// Ouvre une nouvelle fenêtre de partie : la partie `id` de `base`, ou une
/// partie à jouer depuis `fen` (position initiale si absente).
#[tauri::command]
pub async fn open_game_window(
    app: AppHandle,
    state: State<'_, AppState>,
    base: Option<String>,
    id: Option<u64>,
    fen: Option<String>,
) -> CmdResult<()> {
    windows::open_game(&app, &mut lock(&state.windows), base.as_deref(), id, fen.as_deref()).map_err(|e| e.to_string())
}

/// Fenêtres ouvertes du programme (menu « Fenêtre »), celle qui appelle marquée.
#[tauri::command]
pub async fn list_windows(app: AppHandle, window: Window) -> CmdResult<Vec<windows::WindowInfo>> {
    Ok(windows::list(&app, window.label()))
}

/// Ramène devant une autre fenêtre du programme.
#[tauri::command]
pub async fn focus_window(app: AppHandle, label: String) -> CmdResult<()> {
    if windows::focus(&app, &label) {
        Ok(())
    } else {
        Err("Cette fenêtre a été fermée.".into())
    }
}

#[tauri::command]
pub async fn show_home(app: AppHandle) -> CmdResult<()> {
    windows::show_home(&app);
    Ok(())
}

// --- Contenu d'une base ---

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseInfo {
    pub path: String,
    pub name: String,
    pub games: u64,
    pub players: usize,
    pub events: usize,
    pub notice: Option<String>,
}

#[tauri::command]
pub async fn get_database_info(state: State<'_, AppState>, base: String) -> CmdResult<DatabaseInfo> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    Ok(DatabaseInfo {
        path: db.dir().display().to_string(),
        name: db.name(),
        games: db.len(),
        players: db.player_count(),
        events: db.event_count(),
        notice: open.notice.clone(),
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgressEvent {
    /// Base dans laquelle l'import a lieu.
    pub base: String,
    #[serde(flatten)]
    pub progress: ImportProgress,
    pub total_bytes: u64,
}

/// Importe un fichier PGN à la suite de la base `base`.
#[tauri::command]
pub async fn import_pgn(app: AppHandle, state: State<'_, AppState>, base: String, path: String) -> CmdResult<ImportReport> {
    let open = self::base(&state, &base)?;
    let file = File::open(&path).map_err(|e| format!("Impossible d'ouvrir « {path} » : {e}"))?;
    let total_bytes = file.metadata().map(|m| m.len()).unwrap_or(0);

    let emitter = app.clone();
    let base_path = base.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        if open.importing.swap(true, Ordering::AcqRel) {
            return Err(IMPORT_BUSY.to_owned());
        }
        let _importing = Importing(&open.importing);
        // Attend la fin des lectures en cours ; les suivantes seront refusées.
        let mut db = lock(&open.db);
        db.import_pgn(file, |progress| {
            let _ = emitter.emit(
                IMPORT_PROGRESS_EVENT,
                ImportProgressEvent { base: base_path.clone(), progress: progress.clone(), total_bytes },
            );
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Tâche d'import interrompue : {e}"))??;
    let _ = app.emit(BASE_CHANGED_EVENT, base);
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(report)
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
    base: String,
    query: Option<GameQuery>,
    offset: u64,
    limit: usize,
) -> CmdResult<GamesPage> {
    let limit = limit.clamp(1, MAX_PAGE_SIZE);
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    let ids = lock(&open.query_cache).run(&db, &query.unwrap_or_default());
    let start = (offset as usize).min(ids.len());
    let end = start.saturating_add(limit).min(ids.len());
    let games = ids[start..end].iter().filter_map(|&id| db.header(id as u64)).collect();
    Ok(GamesPage { total: ids.len() as u64, offset, games })
}

/// Partie complète (en-tête, FEN de départ éventuelle, arbre des coups).
#[tauri::command]
pub async fn get_game(state: State<'_, AppState>, base: String, id: u64) -> CmdResult<Game> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    db.game(id).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayersPage {
    /// Nombre de joueurs satisfaisant la requête.
    pub total: u64,
    pub offset: u64,
    pub players: Vec<PlayerRow>,
}

/// Tranche `[offset, offset + limit)` de la liste des joueurs filtrée et triée.
#[tauri::command]
pub async fn get_players(
    state: State<'_, AppState>,
    base: String,
    query: Option<PlayerQuery>,
    offset: u64,
    limit: usize,
) -> CmdResult<PlayersPage> {
    let limit = limit.clamp(1, MAX_PAGE_SIZE);
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    let mut cache = lock(&open.player_cache);
    let ids = cache.run(&db, &query.unwrap_or_default());
    let start = (offset as usize).min(ids.len());
    let end = start.saturating_add(limit).min(ids.len());
    let players = ids[start..end].iter().filter_map(|&id| cache.row(&db, id)).collect();
    Ok(PlayersPage { total: ids.len() as u64, offset, players })
}

/// Fiche d'un joueur : score avec les Blancs et les Noirs, tournois joués.
/// Ses parties se lisent avec `get_games` et `query.playerId`.
#[tauri::command]
pub async fn get_player(state: State<'_, AppState>, base: String, id: u32) -> CmdResult<PlayerDetail> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    let detail = lock(&open.player_cache).detail(&db, id);
    detail.ok_or_else(|| format!("Joueur introuvable (n° {id})."))
}

// --- Échiquier ---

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn open_base(dir: &Path) -> Arc<OpenBase> {
        Arc::new(OpenBase {
            db: Mutex::new(Database::open(dir).unwrap()),
            query_cache: Mutex::default(),
            player_cache: Mutex::default(),
            importing: AtomicBool::new(false),
            notice: None,
        })
    }

    #[test]
    fn lectures_simultanees_attendent_import_refuse() {
        let dir = tempfile::tempdir().unwrap();
        let base = open_base(dir.path());

        // Une lecture en cours (verrou tenu 80 ms) : la suivante attend au lieu d'échouer.
        let b = base.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = std::thread::spawn(move || {
            let _g = lock_db(&b).unwrap();
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(80));
        });
        rx.recv().unwrap();
        let t = Instant::now();
        assert!(lock_db(&base).is_ok());
        assert!(t.elapsed() >= Duration::from_millis(40));
        reader.join().unwrap();

        // Pendant un import, une lecture est refusée aussitôt.
        let b = base.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let importer = std::thread::spawn(move || {
            b.importing.store(true, Ordering::Release);
            let _flag = Importing(&b.importing);
            let _g = lock(&b.db);
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(50));
        });
        rx.recv().unwrap();
        assert_eq!(lock_db(&base).err().as_deref(), Some(IMPORT_BUSY));
        importer.join().unwrap();
        assert!(!base.importing.load(Ordering::Acquire));
        assert!(lock_db(&base).is_ok());
    }
}
