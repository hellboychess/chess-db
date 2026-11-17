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
//! await invoke('build_position_index', { base });
//! await invoke('get_index_status', { base });
//! await invoke('rebuild_position_index', { base });
//! await invoke('delete_position_index', { base });
//! await invoke('verify_base', { base });
//! await invoke('search_position', { base, fen: 'rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2' });
//! await invoke('get_games', { base, query: { position: fen }, offset: 0, limit: 200 });
//! await invoke('get_position_tree', { base, fen });
//! await invoke('list_engines');
//! await invoke('probe_engine', { path: 'C:\moteurs\stockfish.exe' });
//! await invoke('save_engines', { engines: [{ id: '', name: 'Stockfish', path, options: { Hash: '256' } }] });
//! await invoke('engine_analyse', { engine: id, fen, lines: 3 });
//! await invoke('engine_stop');
//! ```
//! Évènements : `import-progress` (voir [`ImportProgressEvent`]), `index-progress`
//! (construction de l'index des positions, voir [`IndexProgressEvent`]), `verify-progress`
//! (vérification d'une base, même forme), `library-changed`
//! (la liste des bases a changé) et `base-changed` (des parties ont été ajoutées
//! à une base ; la charge utile est son chemin). Moteurs : `engines-changed` (liste
//! des moteurs modifiée) et `engine-analysis` (analyse en cours, envoyée à la seule
//! fenêtre qui l'a demandée, voir [`crate::engine::AnalysisEvent`]).
//!
//! Toutes les commandes sont `async` : elles tournent hors du thread principal
//! et ne gèlent jamais les fenêtres (sous Windows, créer une fenêtre depuis une
//! commande synchrone peut bloquer l'application).

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State, Window};

use crate::engine::{self, EngineConfig, EngineInfo, Engines};
use crate::library::{self, BaseSummary, Library, LibraryView, Location};
use crate::storage::explorer::PositionTree;
use crate::storage::players::{PlayerCache, PlayerDetail, PlayerQuery, PlayerRow};
use crate::storage::positions::{self, BuildReport, IndexStatus};
use crate::storage::verify::{self, VerifyReport};
use crate::storage::query::{GameQuery, NameKind, NameSuggestion, QueryCache, Score};
use crate::storage::{Database, DbError, Game, GameHeader, ImportProgress, ImportReport};
use crate::windows::{self, Windows};

pub const IMPORT_PROGRESS_EVENT: &str = "import-progress";
pub const LIBRARY_CHANGED_EVENT: &str = "library-changed";
pub const BASE_CHANGED_EVENT: &str = "base-changed";
pub const INDEX_PROGRESS_EVENT: &str = "index-progress";
pub const VERIFY_PROGRESS_EVENT: &str = "verify-progress";
pub const ENGINES_CHANGED_EVENT: &str = "engines-changed";
pub const ENGINE_ANALYSIS_EVENT: &str = "engine-analysis";
pub const MAX_PAGE_SIZE: usize = 1000;

/// Une base ouverte : la base elle-même et le cache de sa liste de parties.
pub struct OpenBase {
    pub db: Mutex<Database>,
    pub query_cache: Mutex<QueryCache>,
    /// Statistiques par joueur et liste des joueurs (onglet Joueurs).
    pub player_cache: Mutex<PlayerCache>,
    /// Arbres d'ouvertures récents (fenêtres Partie).
    pub tree_cache: Mutex<TreeCache>,
    /// Un import est en cours : les lectures sont refusées au lieu d'attendre sa fin.
    pub importing: AtomicBool,
    /// Construction de l'index des positions, vérification ou suppression : une seule à
    /// la fois, et jamais pendant un import (qui agrandit les fichiers qu'elles lisent).
    pub indexing: Mutex<()>,
    /// Message à afficher à l'ouverture (base d'un ancien format mise de côté).
    pub notice: Option<String>,
}

pub struct AppState {
    pub library_file: PathBuf,
    pub library: Mutex<Library>,
    /// Bases ouvertes, par dossier ; elles restent ouvertes jusqu'à la fin du programme.
    pub bases: Mutex<HashMap<PathBuf, Arc<OpenBase>>>,
    pub windows: Mutex<Windows>,
    /// Moteurs UCI de l'utilisateur et analyses en cours, par fenêtre.
    pub engines: Arc<Engines>,
    /// Fenêtres dont la partie a des modifications non enregistrées (question en quittant).
    pub unsaved: Mutex<std::collections::HashSet<String>>,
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
        tree_cache: Mutex::default(),
        importing: AtomicBool::new(false),
        indexing: Mutex::default(),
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

/// La fenêtre a (ou n'a plus) une partie modifiée non enregistrée.
#[tauri::command]
pub async fn set_unsaved(window: Window, state: State<'_, AppState>, unsaved: bool) -> CmdResult<()> {
    let mut set = lock(&state.unsaved);
    if unsaved {
        set.insert(window.label().to_owned());
    } else {
        set.remove(window.label());
    }
    Ok(())
}

/// Quitte le programme, même si des parties ne sont pas enregistrées (choix de l'utilisateur).
#[tauri::command]
pub async fn quit_app(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    state.engines.stop_all();
    app.exit(0);
    Ok(())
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
    /// L'index des positions (et les ouvertures reconnues) couvre toutes les parties.
    pub position_index: bool,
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
        position_index: db.position_index_ready(),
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
pub async fn import_pgn(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    path: String,
    index: Option<bool>,
) -> CmdResult<ImportReport> {
    let open = self::base(&state, &base)?;
    let file = File::open(&path).map_err(|e| format!("Impossible d'ouvrir « {path} » : {e}"))?;
    let total_bytes = file.metadata().map(|m| m.len()).unwrap_or(0);

    let emitter = app.clone();
    let base_path = base.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        if open.importing.swap(true, Ordering::AcqRel) {
            return Err(IMPORT_BUSY.to_owned());
        }
        let report = {
            let _importing = Importing(&open.importing);
            // Une construction d'index lit les fichiers que l'import agrandit : attendre sa fin.
            let _indexing = lock(&open.indexing);
            // Attend la fin des lectures en cours ; les suivantes seront refusées.
            let mut db = lock(&open.db);
            db.import_pgn(file, |progress| {
                let _ = emitter.emit(
                    IMPORT_PROGRESS_EVENT,
                    ImportProgressEvent { base: base_path.clone(), progress: progress.clone(), total_bytes },
                );
            })
            .map_err(|e| e.to_string())?
        };
        let _ = emitter.emit(BASE_CHANGED_EVENT, base_path.clone());
        // Index des positions des nouvelles parties (sauf si l'utilisateur l'a désactivé
        // dans les Paramètres) ; la liste reste consultable pendant ce temps.
        if index.unwrap_or(true) {
            ensure_position_index(&emitter, &open, &base_path, false)?;
        }
        Ok(report)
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
    /// Score Blancs / nulle / Noirs des parties de la liste, quand elle est filtrée par position.
    pub score: Option<Score>,
}

pub const INDEX_MISSING: &str = "L'index des positions de cette base n'est pas encore construit.";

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
    let query = query.unwrap_or_default();
    if let Some(fen) = &query.position {
        crate::parser::position_from_fen(fen).map_err(|e| format!("Position invalide : {e}"))?;
        if db.position_index().is_none() {
            return Err(INDEX_MISSING.into());
        }
    }
    let ids = lock(&open.query_cache).run(&db, &query);
    let start = (offset as usize).min(ids.len());
    let end = start.saturating_add(limit).min(ids.len());
    let games = ids[start..end].iter().filter_map(|&id| db.header(id as u64)).collect();
    // Score des parties trouvées (pas pour la base entière, qu'il faudrait relire en entier).
    let score = query.is_filtered().then(|| Score::of(&db, &ids));
    Ok(GamesPage { total: ids.len() as u64, offset, games, score })
}

/// Partie complète (en-tête, FEN de départ éventuelle, arbre des coups).
#[tauri::command]
pub async fn get_game(state: State<'_, AppState>, base: String, id: u64) -> CmdResult<Game> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    db.game(id).map_err(|e| e.to_string())
}

/// Partie enregistrée : son numéro (nouveau pour une partie ajoutée) et son en-tête.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGame {
    pub id: u64,
    pub header: GameHeader,
}

/// Les listes, joueurs et arbres en cache décrivent l'ancien contenu de la base.
fn forget_caches(open: &OpenBase) {
    *lock(&open.query_cache) = QueryCache::default();
    *lock(&open.player_cache) = PlayerCache::default();
    *lock(&open.tree_cache) = Default::default();
}

/// Enregistre une partie donnée en PGN : remplace la partie `id` (même numéro) ou
/// l'ajoute à la fin de la base (`id` absent). Les autres fenêtres sont prévenues
/// (évènement `base-changed`).
#[tauri::command]
pub async fn save_game(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    id: Option<u64>,
    pgn: String,
) -> CmdResult<SavedGame> {
    let open = self::base(&state, &base)?;
    let saved = tauri::async_runtime::spawn_blocking(move || -> CmdResult<SavedGame> {
        // Une construction d'index ou une vérification lit les fichiers : attendre sa fin.
        let _indexing = lock(&open.indexing);
        let mut db = lock_db(&open)?;
        let id = db.save_pgn(id, &pgn).map_err(|e| format!("Enregistrement impossible : {e}"))?;
        let header = db.header(id).ok_or_else(|| format!("Partie {} introuvable après l'enregistrement.", id + 1))?;
        forget_caches(&open);
        Ok(SavedGame { id, header })
    })
    .await
    .map_err(|e| format!("Enregistrement interrompu : {e}"))??;
    let _ = app.emit(BASE_CHANGED_EVENT, base);
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(saved)
}

/// Supprime des parties (ou annule leur suppression) ; elles restent dans la base,
/// barrées, jusqu'au compactage. Renvoie le nombre de parties changées.
#[tauri::command]
pub async fn set_games_deleted(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    ids: Vec<u64>,
    deleted: bool,
) -> CmdResult<usize> {
    let open = self::base(&state, &base)?;
    let changed = tauri::async_runtime::spawn_blocking(move || -> CmdResult<usize> {
        let _indexing = lock(&open.indexing);
        let mut db = lock_db(&open)?;
        let n = db.set_deleted(&ids, deleted).map_err(|e| format!("Suppression impossible : {e}"))?;
        if n > 0 {
            forget_caches(&open);
        }
        Ok(n)
    })
    .await
    .map_err(|e| format!("Suppression interrompue : {e}"))??;
    if changed > 0 {
        let _ = app.emit(BASE_CHANGED_EVENT, base);
    }
    Ok(changed)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayersPage {
    /// Nombre de joueurs satisfaisant la requête.
    pub total: u64,
    pub offset: u64,
    pub players: Vec<PlayerRow>,
}

/// Autocomplétion de la recherche : noms de joueurs, tournois ou lieux qui contiennent `text`.
#[tauri::command]
pub async fn suggest_names(
    state: State<'_, AppState>,
    base: String,
    kind: NameKind,
    text: String,
    limit: usize,
) -> CmdResult<Vec<NameSuggestion>> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    Ok(lock(&open.query_cache).suggest_names(&db, kind, &text, limit.clamp(1, 50)))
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

// --- Index des positions ---

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexProgressEvent {
    pub base: String,
    /// Parties traitées et total ; `finished` à la fin (index en place ou abandonné).
    pub done: u64,
    pub total: u64,
    pub finished: bool,
}

/// Construit l'index des positions de la base s'il manque ou n'est plus à jour (base
/// d'avant l'étape 15, import). La base n'est verrouillée qu'au début et à la fin : la
/// liste reste consultable pendant la construction. `None` si l'index était à jour.
fn ensure_position_index(app: &AppHandle, open: &OpenBase, base: &str, force: bool) -> CmdResult<Option<BuildReport>> {
    let _building = lock(&open.indexing);
    let input = {
        let db = lock_db(open)?;
        if db.position_index_ready() && !force {
            return Ok(None);
        }
        db.index_input().map_err(|e| e.to_string())?
    };
    let total = input.games;
    let last = AtomicU64::new(u64::MAX);
    let emit = |done: u64, finished: bool| {
        let _ = app.emit(INDEX_PROGRESS_EVENT, IndexProgressEvent { base: base.to_owned(), done, total, finished });
    };
    emit(0, false);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let built = positions::build(&input, &input.dir, positions::DEFAULT_DEPTH, threads, &|done, total| {
        // Un évènement par pour cent au plus.
        let pct = done * 100 / total.max(1);
        if last.swap(pct, Ordering::Relaxed) != pct {
            emit(done, false);
        }
    });
    let result = built.map_err(|e| format!("Construction de l'index des positions impossible : {e}")).and_then(|report| {
        let mut db = lock_db(open)?;
        db.install_position_index().map_err(|e| e.to_string())?;
        // Les listes en cache ignoraient les codes ECO déduits (tri par ECO).
        *lock(&open.query_cache) = QueryCache::default();
        Ok(Some(report))
    });
    emit(total, true);
    if result.is_ok() {
        // Les noms d'ouvertures et les codes ECO déduits apparaissent dans les listes.
        let _ = app.emit(BASE_CHANGED_EVENT, base.to_owned());
    }
    result
}

/// Construit l'index des positions de la base s'il le faut (évènements `index-progress`).
#[tauri::command]
pub async fn build_position_index(app: AppHandle, state: State<'_, AppState>, base: String) -> CmdResult<Option<BuildReport>> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || ensure_position_index(&app, &open, &base, false))
        .await
        .map_err(|e| format!("Construction de l'index interrompue : {e}"))?
}

/// État de l'index des positions de la base (fenêtre Maintenance).
#[tauri::command]
pub async fn get_index_status(state: State<'_, AppState>, base: String) -> CmdResult<IndexStatus> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    Ok(db.index_status())
}

/// Reconstruit l'index des positions même s'il est à jour (fenêtre Maintenance).
#[tauri::command]
pub async fn rebuild_position_index(app: AppHandle, state: State<'_, AppState>, base: String) -> CmdResult<Option<BuildReport>> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || ensure_position_index(&app, &open, &base, true))
        .await
        .map_err(|e| format!("Construction de l'index interrompue : {e}"))?
}

/// Supprime l'index des positions de la base pour libérer de la place ; il sera
/// reconstruit à la prochaine ouverture de la base (si la construction automatique est
/// activée) ou à la première recherche de position.
#[tauri::command]
pub async fn delete_position_index(app: AppHandle, state: State<'_, AppState>, base: String) -> CmdResult<()> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _building = lock(&open.indexing);
        let mut db = lock_db(&open)?;
        db.delete_position_index().map_err(|e| format!("Impossible de supprimer l'index : {e}"))?;
        *lock(&open.query_cache) = QueryCache::default();
        drop(db);
        let _ = app.emit(BASE_CHANGED_EVENT, base);
        Ok(())
    })
    .await
    .map_err(|e| format!("Suppression interrompue : {e}"))?
}

/// Vérifie toutes les parties de la base et, s'il est à jour, l'index des positions
/// (évènements `verify-progress`). La liste reste consultable pendant ce temps.
#[tauri::command]
pub async fn verify_base(app: AppHandle, state: State<'_, AppState>, base: String) -> CmdResult<VerifyReport> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = lock(&open.indexing);
        let input = lock_db(&open)?.verify_input().map_err(|e| e.to_string())?;
        let total = input.index.games;
        let last = AtomicU64::new(u64::MAX);
        let emit = |done: u64, finished: bool| {
            let _ = app.emit(VERIFY_PROGRESS_EVENT, IndexProgressEvent { base: base.clone(), done, total, finished });
        };
        emit(0, false);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let report = verify::verify(&input, threads, &|done, total| {
            let pct = done * 100 / total.max(1);
            if last.swap(pct, Ordering::Relaxed) != pct {
                emit(done, false);
            }
        });
        emit(total, true);
        report.map_err(|e| format!("Vérification impossible : {e}"))
    })
    .await
    .map_err(|e| format!("Vérification interrompue : {e}"))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionSearch {
    /// Parties de la base qui atteignent la position (transpositions comprises).
    pub games: u64,
    pub score: Score,
    /// Profondeur de l'index : une position atteinte plus tard n'est pas trouvée.
    pub depth: u16,
    pub elapsed_ms: f64,
}

/// Parties de la base qui atteignent la position `fen`, avec leur score. Construit
/// l'index d'abord s'il manque. La liste filtrée se lit avec `get_games` et `query.position`.
#[tauri::command]
pub async fn search_position(app: AppHandle, state: State<'_, AppState>, base: String, fen: String) -> CmdResult<PositionSearch> {
    crate::parser::position_from_fen(&fen).map_err(|e| format!("Position invalide : {e}"))?;
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        ensure_position_index(&app, &open, &base, false)?;
        let db = lock_db(&open)?;
        let t = Instant::now();
        let hits = db.position_hits(&fen).map_err(|e| e.to_string())?.ok_or(INDEX_MISSING)?;
        let ids: Vec<u32> = hits.iter().map(|h| h.game).collect();
        let score = Score::of(&db, &ids);
        let depth = db.position_index().map_or(0, |i| i.depth());
        Ok(PositionSearch { games: ids.len() as u64, score, depth, elapsed_ms: t.elapsed().as_secs_f64() * 1000.0 })
    })
    .await
    .map_err(|e| format!("Recherche interrompue : {e}"))?
}

/// Arbres d'ouvertures gardés par base : revenir sur une position (coup précédent,
/// début de partie) ne relance pas le calcul, qui prend jusqu'à 0,1 s pour la position
/// initiale de 2,4 M parties.
const CACHED_TREES: usize = 64;

#[derive(Default)]
pub struct TreeCache {
    /// Version du contenu de la base et nombre de parties pour lesquels les arbres valent.
    key: (u64, u64),
    /// Du plus ancien au plus récent : (FEN, arbre).
    recent: Vec<(String, Arc<PositionTree>)>,
}

impl TreeCache {
    fn get(&mut self, key: (u64, u64), fen: &str) -> Option<Arc<PositionTree>> {
        if self.key != key {
            self.key = key;
            self.recent.clear();
            return None;
        }
        let i = self.recent.iter().position(|(f, _)| f == fen)?;
        let hit = self.recent.remove(i);
        let tree = hit.1.clone();
        self.recent.push(hit);
        Some(tree)
    }

    fn put(&mut self, key: (u64, u64), fen: String, tree: Arc<PositionTree>) {
        if self.key != key {
            self.key = key;
            self.recent.clear();
        }
        if self.recent.len() >= CACHED_TREES {
            self.recent.remove(0);
        }
        self.recent.push((fen, tree));
    }
}

/// Arbre d'ouvertures de la position `fen` dans la base : coups suivants (parties, score,
/// Elo moyen, dernière année), score de la position et joueurs notables. `null` si
/// l'index des positions n'est pas construit (il ne l'est pas ici : voir `build_position_index`).
#[tauri::command]
pub async fn get_position_tree(state: State<'_, AppState>, base: String, fen: String) -> CmdResult<Option<PositionTree>> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        // Clé du cache : la FEN sans les compteurs de coups (même position, même arbre).
        let key_fen: String = fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ");
        let db = lock_db(&open)?;
        if db.position_index().is_none() {
            crate::parser::position_from_fen(&fen).map_err(|e| format!("Position invalide : {e}"))?;
            return Ok(None);
        }
        let version = (db.content_version(), db.len());
        if let Some(tree) = lock(&open.tree_cache).get(version, &key_fen) {
            return Ok(Some(PositionTree { elapsed_ms: 0.0, ..(*tree).clone() }));
        }
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let tree = db.position_tree(&fen, threads).map_err(|e| e.to_string())?.ok_or(INDEX_MISSING)?;
        lock(&open.tree_cache).put(version, key_fen, Arc::new(tree.clone()));
        Ok(Some(tree))
    })
    .await
    .map_err(|e| format!("Calcul de l'arbre interrompu : {e}"))?
}

// --- Moteurs ---

/// Moteurs UCI de l'utilisateur.
#[tauri::command]
pub async fn list_engines(state: State<'_, AppState>) -> CmdResult<Vec<EngineConfig>> {
    Ok(state.engines.list())
}

/// Remplace la liste des moteurs (identifiants attribués aux nouveaux) et la renvoie.
#[tauri::command]
pub async fn save_engines(app: AppHandle, state: State<'_, AppState>, engines: Vec<EngineConfig>) -> CmdResult<Vec<EngineConfig>> {
    let saved = state.engines.save(engines)?;
    let _ = app.emit(ENGINES_CHANGED_EVENT, ());
    Ok(saved)
}

/// Lance le programme `path` le temps de lire son nom et ses options.
#[tauri::command]
pub async fn probe_engine(path: String) -> CmdResult<EngineInfo> {
    tauri::async_runtime::spawn_blocking(move || engine::probe(&path))
        .await
        .map_err(|e| format!("Lecture du moteur interrompue : {e}"))?
}

/// Analyse la position `fen` avec le moteur `engine` pour la fenêtre qui le demande
/// (son moteur est lancé ou relancé au besoin) ; l'analyse arrive par `engine-analysis`.
#[tauri::command]
pub async fn engine_analyse(app: AppHandle, window: Window, state: State<'_, AppState>, engine: String, fen: String, lines: u32) -> CmdResult<()> {
    let engines = Arc::clone(&state.engines);
    let label = window.label().to_owned();
    let target = label.clone();
    let emit: engine::Emit = Arc::new(move |ev| {
        let _ = app.emit_to(target.as_str(), ENGINE_ANALYSIS_EVENT, ev);
    });
    tauri::async_runtime::spawn_blocking(move || engines.analyse(&label, &engine, &fen, lines, emit))
        .await
        .map_err(|e| format!("Lancement du moteur interrompu : {e}"))?
}

/// Arrête le moteur de la fenêtre qui le demande (zone Moteur masquée).
#[tauri::command]
pub async fn engine_stop(window: Window, state: State<'_, AppState>) -> CmdResult<()> {
    let engines = Arc::clone(&state.engines);
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || engines.stop(&label))
        .await
        .map_err(|e| format!("Arrêt du moteur interrompu : {e}"))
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
            tree_cache: Mutex::default(),
            importing: AtomicBool::new(false),
            indexing: Mutex::default(),
            notice: None,
        })
    }

    #[test]
    fn cache_des_arbres_vide_quand_la_base_change() {
        let tree = Arc::new(PositionTree {
            games: 1,
            score: Score::default(),
            moves: vec![],
            ended: 1,
            players: vec![],
            depth: 60,
            elapsed_ms: 0.0,
        });
        let mut cache = TreeCache::default();
        cache.put((1, 10), "fen a".into(), tree.clone());
        assert!(cache.get((1, 10), "fen a").is_some());
        assert!(cache.get((1, 10), "fen b").is_none());
        // Import (nouvelle version du contenu) : les arbres gardés ne valent plus.
        assert!(cache.get((2, 12), "fen a").is_none());
        for i in 0..CACHED_TREES + 1 {
            cache.put((2, 12), format!("fen {i}"), tree.clone());
        }
        assert_eq!(cache.recent.len(), CACHED_TREES);
        assert!(cache.get((2, 12), "fen 0").is_none()); // le plus ancien est sorti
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
