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
//! await invoke('find_duplicates', { base }); // ne modifie rien : marquer ensuite avec set_games_deleted
//! await invoke('search_position', { base, fen: 'rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2' });
//! await invoke('get_games', { base, query: { position: fen }, offset: 0, limit: 200 });
//! await invoke('get_position_tree', { base, fen });
//! await invoke('list_engines');
//! await invoke('probe_engine', { path: 'C:\moteurs\stockfish.exe' });
//! await invoke('save_engines', { engines: [{ id: '', name: 'Stockfish', path, options: { Hash: '256' } }] });
//! await invoke('engine_analyse', { engine: id, fen, lines: 3 });
//! await invoke('engine_stop');
//! const selection = { query: { sort: 'date' }, ranges: [[0, 10], [42, 43]] }; // lignes de la liste
//! await invoke('copy_games', { base, selection });
//! await invoke('paste_games', { base });
//! await invoke('set_selection_deleted', { base, selection, deleted: true });
//! await invoke('export_games', { base, selection, path: 'C:\\chess\\export.pgn' }); // selection: null = toute la base
//! await invoke('copy_text', { text: pgn });
//! await invoke('clipboard_game');
//! await invoke('write_pgn_file', { path, pgn });
//! await invoke('set_language', { ui: 'fr' });
//! await invoke('get_opening_names', { lang: 'fr' }); // { "Sicilian Defense: …": "Défense sicilienne: …" }, {} pour 'en'
//! ```
//! Évènements : `import-progress` (voir [`ImportProgressEvent`]), `index-progress`
//! (construction de l'index des positions, voir [`IndexProgressEvent`]), `verify-progress`
//! (vérification d'une base, même forme), `duplicates-progress` (recherche de doublons,
//! même forme), `library-changed`
//! (la liste des bases a changé) et `base-changed` (des parties ont été ajoutées
//! à une base ; la charge utile est son chemin). Moteurs : `engines-changed` (liste
//! des moteurs modifiée) et `engine-analysis` (analyse en cours, envoyée à la seule
//! fenêtre qui l'a demandée, voir [`crate::engine::AnalysisEvent`]). Coller et exporter :
//! `paste-progress` et `export-progress` (même forme que `index-progress`). Entretien :
//! `maintenance-progress` (compactage, sauvegarde, restauration, voir
//! [`MaintenanceProgressEvent`]), `base-renumbered` (parties renumérotées par un compactage
//! ou base remplacée par une restauration, voir [`BaseRenumbered`]) et `base-moved` (base
//! renommée ou supprimée, voir [`BaseMoved`]) ; `save-request` (l'accueil demande à une
//! fenêtre Partie d'enregistrer sa partie avant de quitter).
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

use std::io::Write;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, Window};
use tauri_plugin_opener::OpenerExt;

use crate::engine::{self, EngineConfig, EngineInfo, Engines};
use crate::i18n;
use crate::review::{self, MainLine, Note, RawPosition, Review, ReviewSettings, Runner};
use crate::storage::analyses::StoredAnalysis;
use crate::library::{self, BaseSummary, Library, LibraryView, Location};
use crate::storage::explorer::PositionTree;
use crate::storage::maintenance::{self, BackupInfo, CompactEstimate, CompactReport, Compactor};
use crate::storage::players::{PlayerCache, PlayerDetail, PlayerQuery, PlayerRow};
use crate::storage::report::{self, PlayerReport};
use crate::storage::tournaments::{self, TournamentCache, TournamentKey, TournamentQuery, TournamentRow};
use crate::storage::positions::{self, BuildReport, IndexStatus};
use crate::storage::duplicates::DuplicateScan;
use crate::storage::verify::{self, VerifyReport};
use crate::storage::query::{GameQuery, NameKind, NameSuggestion, QueryCache, Score, SortKey};
use crate::parser::ParsedGame;
use crate::storage::{Database, DbError, FLAG_DELETED, Game, GameHeader, ImportProgress, ImportReport};
use crate::windows::{self, Windows};

pub mod base_ai;
pub mod online;

pub const IMPORT_PROGRESS_EVENT: &str = "import-progress";
pub const LIBRARY_CHANGED_EVENT: &str = "library-changed";
pub const BASE_CHANGED_EVENT: &str = "base-changed";
pub const INDEX_PROGRESS_EVENT: &str = "index-progress";
pub const VERIFY_PROGRESS_EVENT: &str = "verify-progress";
pub const DUPLICATES_PROGRESS_EVENT: &str = "duplicates-progress";
pub const ENGINES_CHANGED_EVENT: &str = "engines-changed";
pub const ENGINE_ANALYSIS_EVENT: &str = "engine-analysis";
pub const MAX_PAGE_SIZE: usize = 1000;

/// Une base ouverte : la base elle-même et le cache de sa liste de parties.
pub struct OpenBase {
    pub db: Mutex<Database>,
    pub query_cache: Mutex<QueryCache>,
    /// Statistiques par joueur et liste des joueurs (onglet Joueurs).
    pub player_cache: Mutex<PlayerCache>,
    /// Statistiques par tournoi et liste des tournois (onglet Tournois).
    pub tournament_cache: Mutex<TournamentCache>,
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
    /// Fournisseurs d'IA de l'utilisateur et leurs clés (gestionnaire d'identifiants).
    pub ai: Arc<crate::ai::Providers>,
    /// Fenêtres dont la partie a des modifications non enregistrées (question en quittant).
    pub unsaved: Mutex<std::collections::HashSet<String>>,
    /// Dernières parties copiées d'une liste (Ctrl+C), pour les coller dans une base.
    pub clipboard: Mutex<Option<CopiedGames>>,
    /// Analyses de parties en cours (étape 25), par fenêtre : de quoi les arrêter.
    pub reviews: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Analyses de parties pas encore enregistrées (partie hors base ou modifiée), par fenêtre.
    pub review_pending: Mutex<HashMap<String, PendingReview>>,
    /// Imports en ligne en cours, par base : de quoi les annuler (voir `online`).
    pub online: Mutex<HashMap<String, crate::online::Cancel>>,
    /// Fichier PGN qui a lancé le programme (double-clic), en attente de l'accueil (`pgn_open`).
    pub pending_pgn: Mutex<Option<String>>,
}

/// Erreur renvoyée au JS : la promesse `invoke` est rejetée avec ce message.
type CmdResult<T> = Result<T, String>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub const IMPORT_BUSY: &str = crate::msg!("backend.cmd.importBusy");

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
            let notice = crate::msg!("backend.cmd.oldFormat", version = version.as_str(), path = backup.display().to_string());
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
    // Compactage ou restauration interrompus : terminés ou annulés avant d'ouvrir.
    let _ = maintenance::recover(&dir);
    if !library::is_base(&dir) {
        return Err(crate::msg!("backend.cmd.baseNotFound", path = dir.display().to_string()));
    }
    let (db, notice) = open_database(&dir).map_err(|e| crate::msg!("backend.cmd.openFailed", path = dir.display().to_string(), error = e.to_string()))?;
    let open = Arc::new(OpenBase {
        db: Mutex::new(db),
        query_cache: Mutex::default(),
        player_cache: Mutex::default(),
        tournament_cache: Mutex::default(),
        tree_cache: Mutex::default(),
        importing: AtomicBool::new(false),
        indexing: Mutex::default(),
        notice,
    });
    bases.insert(dir, open.clone());
    Ok(open)
}

fn save_library(state: &AppState, lib: &Library) -> CmdResult<()> {
    lib.save(&state.library_file).map_err(|e| crate::msg!("backend.cmd.libraryWriteFailed", error = e.to_string()))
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
    open_base_dir(&app, &state, Path::new(&path), None)
}

/// Ouvre la fenêtre de la base `dir` et la note dans les récentes ; `search` : recherche
/// à appliquer à son onglet Parties (lien `chessdb://games`, voir [`crate::links`]).
pub fn open_base_dir(app: &AppHandle, state: &AppState, dir: &Path, search: Option<serde_json::Value>) -> CmdResult<()> {
    let _ = maintenance::recover(dir);
    if !library::is_base(dir) {
        return Err(crate::msg!("backend.cmd.baseNotFound", path = dir.display().to_string()));
    }
    let title = {
        let mut lib = lock(&state.library);
        // Le presse-papiers n'entre pas dans les bases récentes.
        if dir != clipboard_dir(state) {
            lib.touch(dir);
            save_library(state, &lib)?;
        }
        library::summary(dir, Location::Added).name
    };
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    windows::open_base(app, &mut lock(&state.windows), dir, &title, search).map_err(|e| e.to_string())
}

/// Ouvre la partie `id` de la base `dir` dans une fenêtre Partie (lien `chessdb://game`).
pub fn open_game_link(app: &AppHandle, state: &AppState, dir: &Path, id: u64) -> CmdResult<()> {
    let open = base(state, &dir.display().to_string())?;
    let count = lock_db(&open)?.len();
    if id >= count {
        return Err(crate::msg!("backend.cmd.linkGameNotFound", id = id + 1, path = dir.display().to_string()));
    }
    windows::open_game(app, &mut lock(&state.windows), Some(&dir.display().to_string()), Some(id), None).map_err(|e| e.to_string())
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

/// Langue choisie dans l'interface pour les messages (voir [`crate::i18n`]).
#[tauri::command]
pub async fn set_language(ui: i18n::Lang) -> CmdResult<()> {
    i18n::set(ui);
    Ok(())
}

/// Noms d'ouvertures traduits dans une langue : nom lichess anglais → nom traduit (voir
/// [`crate::storage::openings`]). Table vide pour l'anglais ou une langue sans traduction ;
/// l'interface garde le nom anglais quand il n'y figure pas.
#[tauri::command]
pub async fn get_opening_names(lang: i18n::Lang) -> CmdResult<HashMap<String, String>> {
    Ok(crate::storage::openings::table().names(lang).cloned().unwrap_or_default())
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
        Err(crate::msg!("backend.cmd.windowClosed").into())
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
    let file = File::open(&path).map_err(|e| crate::msg!("backend.cmd.openFailed", path = path.as_str(), error = e.to_string()))?;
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
    .map_err(|e| crate::msg!("backend.cmd.importInterrupted", error = e.to_string()))??;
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

pub const INDEX_MISSING: &str = crate::msg!("backend.cmd.indexMissing");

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
        crate::parser::position_from_fen(fen).map_err(|e| crate::msg!("backend.cmd.invalidPosition", error = e.to_string()))?;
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
    *lock(&open.tournament_cache) = TournamentCache::default();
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
        let id = db.save_pgn(id, &pgn).map_err(|e| crate::msg!("backend.cmd.saveFailed", error = e.to_string()))?;
        let header = db.header(id).ok_or_else(|| crate::msg!("backend.cmd.gameNotFoundAfterSave", game = id + 1))?;
        forget_caches(&open);
        Ok(SavedGame { id, header })
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.saveInterrupted", error = e.to_string()))??;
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
        let n = db.set_deleted(&ids, deleted).map_err(|e| crate::msg!("backend.cmd.deleteFailed", error = e.to_string()))?;
        if n > 0 {
            forget_caches(&open);
        }
        Ok(n)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.deleteInterrupted", error = e.to_string()))??;
    if changed > 0 {
        let _ = app.emit(BASE_CHANGED_EVENT, base);
    }
    Ok(changed)
}

// --- Sélection, presse-papiers et export ---

/// Parties choisies dans une liste : les lignes `ranges` (début inclus, fin exclue, places
/// dans la liste triée et filtrée par `query`), ou toute la liste si `ranges` est absent.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GameSelection {
    pub query: GameQuery,
    pub ranges: Option<Vec<(u64, u64)>>,
}

/// Numéros des parties choisies, dans l'ordre de la liste.
fn selection_ids(open: &OpenBase, db: &Database, sel: &GameSelection) -> CmdResult<Vec<u64>> {
    if sel.query.position.is_some() && db.position_index().is_none() {
        return Err(INDEX_MISSING.into());
    }
    let ids = lock(&open.query_cache).run(db, &sel.query);
    let Some(ranges) = &sel.ranges else { return Ok(ids.iter().map(|&id| id as u64).collect()) };
    let mut out = Vec::new();
    for &(start, end) in ranges {
        let end = (end as usize).min(ids.len());
        let start = (start as usize).min(end);
        out.extend(ids[start..end].iter().map(|&id| id as u64));
    }
    Ok(out)
}

/// Parties copiées (Ctrl+C dans une liste) : le presse-papiers propre au programme. Le
/// presse-papiers de Windows reçoit leur PGN ; tant qu'il le contient encore, coller
/// recopie les parties directement d'une base à l'autre (sans relire le PGN).
#[derive(Debug, Clone)]
pub struct CopiedGames {
    base: PathBuf,
    ids: Vec<u64>,
    /// Version du contenu de la base au moment de la copie.
    version: u64,
    /// Empreinte du texte placé dans le presse-papiers de Windows.
    text_hash: u64,
    /// Ce texte est le PGN des parties (sinon un simple message : copie trop grande).
    pgn: bool,
}

/// Au-delà, le presse-papiers de Windows ne reçoit qu'un message (le PGN pèserait
/// des dizaines de Mo) ; coller dans une base du programme marche toujours.
pub const CLIPBOARD_PGN_MAX_GAMES: usize = 20_000;
/// Parties lues puis écrites à la fois (coller, exporter) : la base n'est verrouillée
/// que le temps d'un lot, ses listes restent consultables.
const BATCH: usize = 2_000;
pub const PASTE_PROGRESS_EVENT: &str = "paste-progress";
pub const EXPORT_PROGRESS_EVENT: &str = "export-progress";

fn text_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

fn clipboard_set(text: &str) -> CmdResult<()> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text))
        .map_err(|e| crate::msg!("backend.cmd.clipboardWriteFailed", error = e.to_string()))
}

/// Texte du presse-papiers de Windows ; message clair s'il n'en contient pas.
fn clipboard_get() -> CmdResult<String> {
    let mut c = arboard::Clipboard::new().map_err(|e| crate::msg!("backend.cmd.clipboardUnavailable", error = e.to_string()))?;
    match c.get_text() {
        Ok(t) => Ok(t),
        Err(arboard::Error::ContentNotAvailable) => Err(NOTHING_TO_PASTE.into()),
        Err(e) => Err(crate::msg!("backend.cmd.clipboardReadFailed", error = e.to_string())),
    }
}

pub const NOTHING_TO_PASTE: &str = crate::msg!("backend.cmd.nothingToPaste");

/// PGN des parties `ids` de la base, lu par lots (la base n'est verrouillée que le temps
/// d'un lot) ; `each` reçoit le texte de chaque lot et le nombre de parties écrites.
fn export_batches(open: &OpenBase, ids: &[u64], evals: bool, mut each: impl FnMut(&str, u64) -> CmdResult<()>) -> CmdResult<()> {
    let mut done = 0u64;
    let mut text = String::new();
    for chunk in ids.chunks(BATCH) {
        text.clear();
        {
            let db = lock_db(open)?;
            // Fabriqué sur tous les cœurs, écrit dans l'ordre.
            db.export_pgns_with(chunk, &mut text, evals).map_err(|(id, e)| crate::msg!("backend.cmd.gameError", game = id + 1, error = e.to_string()))?;
        }
        done += chunk.len() as u64;
        each(&text, done)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyReport {
    pub games: u64,
    /// Le presse-papiers de Windows a reçu le PGN des parties (sinon : copie trop grande).
    pub pgn: bool,
}

/// Copie des parties (Ctrl+C) : PGN dans le presse-papiers de Windows et copie propre
/// au programme, pour les coller dans une autre base avec leurs annotations.
#[tauri::command]
pub async fn copy_games(app: AppHandle, state: State<'_, AppState>, base: String, selection: GameSelection) -> CmdResult<CopyReport> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (ids, version) = {
            let db = lock_db(&open)?;
            (selection_ids(&open, &db, &selection)?, db.content_version())
        };
        if ids.is_empty() {
            return Err(crate::msg!("backend.cmd.noGamesToCopy").to_owned());
        }
        let pgn = ids.len() <= CLIPBOARD_PGN_MAX_GAMES;
        let text = if pgn {
            let mut all = String::new();
            export_batches(&open, &ids, false, |text, _| {
                all.push_str(text);
                Ok(())
            })?;
            all
        } else {
            // Texte lu hors du programme (collé ailleurs) : dans la langue de l'interface.
            match i18n::ui() {
                i18n::Lang::Fr => format!(
                    "Chess DB : {} parties copiées, trop nombreuses pour le presse-papiers de Windows.\n\
                     Collez-les dans une base de Chess DB, ou utilisez « Exporter en PGN » pour en faire un fichier.\n",
                    ids.len()
                ),
                i18n::Lang::En => format!(
                    "Chess DB: {} games copied, too many for the Windows clipboard.\n\
                     Paste them into a Chess DB database, or use “Export as PGN” to make a file.\n",
                    ids.len()
                ),
                i18n::Lang::Tr => format!(
                    "Chess DB: {} oyun kopyalandı; Windows panosu için çok fazla.\n\
                     Bunları bir Chess DB veritabanına yapıştırın ya da dosya oluşturmak için “PGN olarak dışa aktar” komutunu kullanın.\n",
                    ids.len()
                ),
            }
        };
        clipboard_set(&text)?;
        let games = ids.len() as u64;
        let state = app.state::<AppState>();
        *lock(&state.clipboard) = Some(CopiedGames { base: PathBuf::from(&base), ids, version, text_hash: text_hash(&text), pgn });
        Ok(CopyReport { games, pgn })
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.copyInterrupted", error = e.to_string()))?
}

/// Met un texte dans le presse-papiers de Windows (PGN de la partie d'une fenêtre Partie).
#[tauri::command]
pub async fn copy_text(text: String) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || clipboard_set(&text))
        .await
        .map_err(|e| crate::msg!("backend.cmd.copyInterrupted", error = e.to_string()))?
}

/// Parties d'un texte collé : un PGN copié ailleurs (navigateur, ChessBase, lichess).
/// Un texte qui n'a rien d'une partie (ni coup ni tag) est ignoré.
fn games_from_text(text: &str) -> CmdResult<Vec<ParsedGame>> {
    let games = crate::parser::parse_all(text.as_bytes()).map_err(|e| crate::msg!("backend.cmd.pgnUnreadable", error = e.to_string()))?;
    let games: Vec<ParsedGame> = games
        .into_iter()
        .filter(|g| !g.moves.is_empty() || g.fen.is_some() || !g.white.is_empty() || !g.black.is_empty() || !g.event.is_empty())
        .collect();
    if games.is_empty() {
        return Err(NOTHING_TO_PASTE.into());
    }
    Ok(games)
}

/// Les parties copiées dans le programme, si le presse-papiers de Windows contient
/// encore ce qui a été copié, et s'il faut les lire dans leur base plutôt que dans le texte
/// (base inchangée depuis la copie, ou texte qui n'est pas du PGN).
fn copied_games(state: &AppState, text: &str) -> Option<CopiedGames> {
    let clip = lock(&state.clipboard).clone()?;
    if clip.text_hash != text_hash(text) {
        return None;
    }
    if clip.pgn {
        let open = base(state, &clip.base.to_string_lossy()).ok()?;
        let db = lock_db(&open).ok()?;
        if db.content_version() != clip.version {
            return None;
        }
    }
    Some(clip)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteReport {
    /// Parties ajoutées, à partir du numéro `first_id`.
    pub games: u64,
    pub first_id: u64,
    /// Parties tronquées sur un coup illégal (PGN collé), gardées et marquées comme à l'import.
    pub games_with_errors: u64,
    /// Copiées depuis une base du programme (sinon : PGN du presse-papiers relu).
    pub from_copy: bool,
}

/// Ajoute un lot de parties à la fin de `target` et le compte dans `report`.
fn append_batch(target: &OpenBase, games: &[ParsedGame], report: &mut PasteReport) -> CmdResult<()> {
    let mut db = lock_db(target)?;
    let first = db.append_games(games).map_err(|e| crate::msg!("backend.cmd.pasteFailed", error = e.to_string()))?;
    if report.games == 0 {
        report.first_id = first;
    }
    report.games += games.len() as u64;
    report.games_with_errors += games.iter().filter(|g| g.error.is_some()).count() as u64;
    Ok(())
}

/// Recopie les parties `ids` de `source` à la fin de `target`, par lots (chaque base n'est
/// verrouillée que le temps d'un lot ; `source` et `target` peuvent être la même base).
/// L'appelant tient `target.indexing`.
fn copy_ids(source: &OpenBase, ids: &[u64], target: &OpenBase, report: &mut PasteReport, emit: &dyn Fn(u64, u64, bool)) -> CmdResult<()> {
    let total = ids.len() as u64;
    emit(0, total, false);
    for chunk in ids.chunks(BATCH) {
        let games = {
            let db = lock_db(source)?;
            db.parsed_games(chunk)
        }
        .map_err(|e| crate::msg!("backend.cmd.copiedReadFailed", error = e.to_string()))?;
        append_batch(target, &games, report)?;
        emit(report.games, total, false);
    }
    Ok(())
}

/// Copie des parties choisies dans une liste vers une autre base (menu contextuel
/// « Copier vers une base… »), sans passer par le presse-papiers : annotations, FEN et
/// marques d'erreur gardées. Avancement : évènements `paste-progress` au nom de la base
/// visée ; son index des positions suit comme pour un collage.
#[tauri::command]
pub async fn copy_games_to(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    selection: GameSelection,
    target: String,
    index: Option<bool>,
) -> CmdResult<PasteReport> {
    let source = self::base(&state, &base)?;
    let dest = self::base(&state, &target)?;
    let emitter = app.clone();
    let target_path = target.clone();
    let report = tauri::async_runtime::spawn_blocking(move || -> CmdResult<PasteReport> {
        let ids = {
            let db = lock_db(&source)?;
            selection_ids(&source, &db, &selection)?
        };
        if ids.is_empty() {
            return Err(crate::msg!("backend.cmd.noGamesToCopy").to_owned());
        }
        let emit = |done: u64, total: u64, finished: bool| {
            let _ = emitter.emit(PASTE_PROGRESS_EVENT, IndexProgressEvent { base: target_path.clone(), done, total, finished });
        };
        let mut report = PasteReport { games: 0, first_id: 0, games_with_errors: 0, from_copy: true };
        {
            let _indexing = lock(&dest.indexing);
            copy_ids(&source, &ids, &dest, &mut report, &emit)?;
            forget_caches(&dest);
        }
        emit(report.games, report.games, true);
        let _ = emitter.emit(BASE_CHANGED_EVENT, target_path.clone());
        let _ = emitter.emit(LIBRARY_CHANGED_EVENT, ());
        if index.unwrap_or(true) {
            ensure_position_index(&emitter, &dest, &target_path, false)?;
        }
        Ok(report)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.copyInterrupted", error = e.to_string()))??;
    let _ = app.emit(BASE_CHANGED_EVENT, target);
    Ok(report)
}

/// Colle à la fin de la base les parties du presse-papiers (Ctrl+V) : celles copiées
/// dans le programme, avec leurs annotations, ou le PGN copié ailleurs. Avancement :
/// évènements `paste-progress`. L'index des positions suit, ou est reconstruit ensuite
/// pour un gros collage (sauf si `index` vaut `false`).
#[tauri::command]
pub async fn paste_games(app: AppHandle, state: State<'_, AppState>, base: String, index: Option<bool>) -> CmdResult<PasteReport> {
    let target = self::base(&state, &base)?;
    let emitter = app.clone();
    let base_path = base.clone();
    let report = tauri::async_runtime::spawn_blocking(move || -> CmdResult<PasteReport> {
        let state = emitter.state::<AppState>();
        let text = clipboard_get()?;
        let copied = copied_games(&state, &text);
        let emit = |done: u64, total: u64, finished: bool| {
            let _ = emitter.emit(PASTE_PROGRESS_EVENT, IndexProgressEvent { base: base_path.clone(), done, total, finished });
        };
        let mut report = PasteReport { games: 0, first_id: 0, games_with_errors: 0, from_copy: copied.is_some() };
        {
            // Une construction d'index ou une vérification lit les fichiers : attendre sa fin.
            let _indexing = lock(&target.indexing);
            match copied {
                Some(clip) => {
                    let source = self::base(&state, &clip.base.to_string_lossy())?;
                    copy_ids(&source, &clip.ids, &target, &mut report, &emit)?;
                }
                None => {
                    let games = games_from_text(&text)?;
                    let total = games.len() as u64;
                    emit(0, total, false);
                    for chunk in games.chunks(BATCH) {
                        append_batch(&target, chunk, &mut report)?;
                        emit(report.games, total, false);
                    }
                }
            }
            forget_caches(&target);
        }
        emit(report.games, report.games, true);
        let _ = emitter.emit(BASE_CHANGED_EVENT, base_path.clone());
        let _ = emitter.emit(LIBRARY_CHANGED_EVENT, ());
        // Gros collage : l'index des positions est reconstruit, la liste reste consultable.
        if index.unwrap_or(true) {
            ensure_position_index(&emitter, &target, &base_path, false)?;
        }
        Ok(report)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.pasteInterrupted", error = e.to_string()))??;
    let _ = app.emit(BASE_CHANGED_EVENT, base);
    Ok(report)
}

/// Partie collée dans une fenêtre Partie : la première du presse-papiers, et leur nombre.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardGame {
    pub game: Game,
    pub games: u64,
}

/// Première partie du presse-papiers (PGN, ou parties copiées dans le programme), pour
/// l'ouvrir dans une fenêtre Partie hors de toute base.
#[tauri::command]
pub async fn clipboard_game(app: AppHandle) -> CmdResult<ClipboardGame> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let text = clipboard_get()?;
        let (first, games) = match copied_games(&state, &text) {
            // Copie trop grande pour le presse-papiers de Windows : lue dans sa base.
            Some(clip) if !clip.pgn => {
                let source = self::base(&state, &clip.base.to_string_lossy())?;
                let db = lock_db(&source)?;
                (db.parsed_game(clip.ids[0]).map_err(|e| e.to_string())?, clip.ids.len() as u64)
            }
            _ => {
                let mut games = games_from_text(&text)?;
                let n = games.len() as u64;
                (games.swap_remove(0), n)
            }
        };
        let game = Game::from_parsed(&first).map_err(|e| e.to_string())?;
        Ok(ClipboardGame { game, games })
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.pasteInterrupted", error = e.to_string()))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub games: u64,
    pub bytes: u64,
    pub elapsed_ms: u64,
}

/// Exporte en PGN dans le fichier `path` (remplacé s'il existe) : les parties choisies
/// d'une liste, ou toute la base sans les parties supprimées (`selection` absent).
/// Avancement : évènements `export-progress`. `evals` : évaluations des analyses
/// enregistrées (`[%eval …]`) après chaque coup des parties analysées.
#[tauri::command]
pub async fn export_games(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    selection: Option<GameSelection>,
    path: String,
    evals: Option<bool>,
) -> CmdResult<ExportReport> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let t = Instant::now();
        let ids = {
            let db = lock_db(&open)?;
            match &selection {
                Some(sel) => selection_ids(&open, &db, sel)?,
                None => db.records().filter(|(_, r)| r.flags & FLAG_DELETED == 0).map(|(id, _)| id as u64).collect(),
            }
        };
        let total = ids.len() as u64;
        let emit = |done: u64, finished: bool| {
            let _ = app.emit(EXPORT_PROGRESS_EVENT, IndexProgressEvent { base: base.clone(), done, total, finished });
        };
        emit(0, false);
        let written = (|| -> CmdResult<u64> {
            let file = File::create(&path).map_err(|e| crate::msg!("backend.io.createDir", path = path.as_str(), error = e.to_string()))?;
            let mut w = std::io::BufWriter::with_capacity(1 << 20, file);
            let mut bytes = 0u64;
            let io = |e: std::io::Error| crate::msg!("backend.cmd.writeFailed", path = path.as_str(), error = e.to_string());
            export_batches(&open, &ids, evals.unwrap_or(false), |text, done| {
                w.write_all(text.as_bytes()).map_err(io)?;
                bytes += text.len() as u64;
                emit(done, false);
                Ok(())
            })?;
            w.flush().map_err(io)?;
            w.get_ref().sync_all().map_err(io)?;
            Ok(bytes)
        })();
        emit(total, true);
        Ok(ExportReport { games: total, bytes: written?, elapsed_ms: t.elapsed().as_millis() as u64 })
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.exportInterrupted", error = e.to_string()))?
}

/// Écrit un texte PGN dans un fichier (exporter la partie d'une fenêtre Partie).
#[tauri::command]
pub async fn write_pgn_file(path: String, pgn: String) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || std::fs::write(&path, pgn).map_err(|e| crate::msg!("backend.cmd.fileWriteFailed", path = path.as_str(), error = e.to_string())))
        .await
        .map_err(|e| crate::msg!("backend.cmd.exportInterrupted", error = e.to_string()))?
}

/// Son des coups choisi par l'utilisateur (Paramètres) : ses octets bruts, décodés
/// par la fenêtre. Limité à 5 Mo, un son de coup en fait quelques dizaines de Ko.
#[tauri::command]
pub async fn read_sound_file(path: String) -> CmdResult<tauri::ipc::Response> {
    const MAX: u64 = 5 * 1024 * 1024;
    tauri::async_runtime::spawn_blocking(move || {
        let len = std::fs::metadata(&path).map_err(|e| crate::msg!("backend.cmd.readFailed", path = path.as_str(), error = e.to_string()))?.len();
        if len > MAX {
            return Err(crate::msg!("backend.cmd.soundTooBig", path = path.as_str()));
        }
        std::fs::read(&path)
            .map(tauri::ipc::Response::new)
            .map_err(|e| crate::msg!("backend.cmd.readFailed", path = path.as_str(), error = e.to_string()))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.readInterrupted", error = e.to_string()))?
}

/// Supprime les parties choisies dans une liste (ou annule leur suppression).
#[tauri::command]
pub async fn set_selection_deleted(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    selection: GameSelection,
    deleted: bool,
) -> CmdResult<usize> {
    let open = self::base(&state, &base)?;
    let changed = tauri::async_runtime::spawn_blocking(move || -> CmdResult<usize> {
        let _indexing = lock(&open.indexing);
        let mut db = lock_db(&open)?;
        let ids = selection_ids(&open, &db, &selection)?;
        let n = db.set_deleted(&ids, deleted).map_err(|e| crate::msg!("backend.cmd.deleteFailed", error = e.to_string()))?;
        if n > 0 {
            forget_caches(&open);
        }
        Ok(n)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.deleteInterrupted", error = e.to_string()))??;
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
    detail.ok_or_else(|| crate::msg!("backend.cmd.playerNotFound", id = id))
}

/// Rapport sur un joueur, désigné par son identifiant ou son nom exact (colonnes Blancs
/// et Noirs des listes de parties). L'interface en fait un document HTML (`save_report`).
#[tauri::command]
pub async fn get_player_report(state: State<'_, AppState>, base: String, id: Option<u32>, name: Option<String>) -> CmdResult<PlayerReport> {
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    let id = id.or_else(|| name.as_deref().and_then(|n| db.player_id(n))).unwrap_or(0);
    let mut players = lock(&open.player_cache);
    let report = report::player_report(&db, id, &mut |p| players.row(&db, p).map_or(0, |r| r.max_elo));
    report.ok_or_else(|| crate::msg!("backend.cmd.playerNotFound", id = id))
}

pub const PRINT_PROGRESS_EVENT: &str = "print-progress";

/// Cœur de `print_games` (sans AppHandle) : `count` livres fournis un à un par `make`, un seul
/// PDF écrit dans `path` (un DOCX si `path` finit par `.docx`) (une partie sans titre : la mise en page d'une partie ; sinon page de titre
/// puis les parties à la suite). `emit(fait, total, fini)` suit l'avancement.
fn print_core(
    count: usize,
    mut make: impl FnMut(usize) -> CmdResult<crate::print::book::Book>,
    title: Option<&str>,
    subtitle: Option<&str>,
    diagram_width_cm: Option<f32>,
    page_per_game: bool,
    figurine_font: &str,
    path: &str,
    emit: impl Fn(u64, u64, bool),
    pdf: impl FnOnce(&str) -> CmdResult<()>,
) -> CmdResult<()> {
    if count == 0 {
        return Err(crate::msg!("backend.cmd.printNoGames").to_owned());
    }
    let total = count as u64;
    emit(0, total, false);
    let mut books = Vec::with_capacity(count);
    for i in 0..count {
        books.push(make(i)?);
        emit(i as u64 + 1, total, false);
    }
    if path.to_lowercase().ends_with(".docx") {
        let bytes = crate::print::docx::books_docx_layout(&books, title, subtitle, diagram_width_cm, page_per_game, figurine_font)?;
        return std::fs::write(path, bytes).map_err(|e| e.to_string());
    }
    let html = crate::print::html::books_html_layout(&books, title, subtitle, diagram_width_cm, page_per_game, figurine_font);
    pdf(&html)
}

/// Les polices FigurineCB installées et incorporables (familles), pour le choix des Paramètres.
#[tauri::command]
pub fn print_figurine_fonts() -> Vec<String> {
    crate::print::fonts::figurinecb_families()
}

/// Imprime des parties en PDF dans `path`, l'ouvre et renvoie son chemin. Source : `pgn` (texte
/// collé) ou les parties choisies de `base` (`selection` absent : toute la base sans les parties
/// supprimées). Diagrammes : les seuls coups marqués `[#]` (T14). `game` : la partie de la base d'où
/// vient le texte collé (servait à l'analyse enregistrée, débranchée, voir `print::diagrams::choose`). `title` : page de titre (avec `subtitle`) ; plusieurs parties en ont toujours une.
/// Avancement : évènements `print-progress`.
#[tauri::command]
pub async fn print_games(
    app: AppHandle,
    state: State<'_, AppState>,
    base: Option<String>,
    selection: Option<GameSelection>,
    pgn: Option<String>,
    game: Option<u64>,
    title: Option<String>,
    subtitle: Option<String>,
    diagram_width_cm: Option<f32>,
    page_per_game: Option<bool>,
    figurine_font: Option<String>,
    path: String,
) -> CmdResult<String> {
    let lang = i18n::ui();
    let open = match &base {
        Some(b) if pgn.is_none() || game.is_some() => Some(self::base(&state, b)?),
        _ => None,
    };
    let label = base.clone().unwrap_or_default();
    let shown = path.clone();
    let emitter = app.clone();
    let printer = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let emit = |done: u64, total: u64, finished: bool| {
            let _ = emitter.emit(PRINT_PROGRESS_EVENT, IndexProgressEvent { base: label.clone(), done, total, finished });
        };
        let title_ref = title.as_deref();
        let sub_ref = subtitle.as_deref();
        if let Some(text) = &pgn {
            let parsed = crate::parser::parse_all(text.as_bytes()).map_err(|e| crate::msg!("backend.cmd.gamesReadFailed", error = e.to_string()))?;
            print_core(
                parsed.len(),
                |i| {
                    let g = Game::from_parsed(&parsed[i]).map_err(|e| crate::msg!("backend.cmd.gameError", game = i as u64 + 1, error = e.to_string()))?;
                    Ok(crate::print::book::from_game_with(&g, lang, &crate::print::diagrams::marked(&g)))
                },
                title_ref,
                sub_ref,
                diagram_width_cm,
                page_per_game.unwrap_or(false),
                figurine_font.as_deref().unwrap_or("auto"),
                &path,
                emit,
                |html| crate::print::pdf::html_to_pdf(&printer, html, &path),
            )?;
        } else {
            let open = open.as_ref().ok_or_else(|| crate::msg!("backend.cmd.gameNotFound").to_owned())?;
            let ids = {
                let db = lock_db(open)?;
                match &selection {
                    Some(sel) => selection_ids(&open, &db, sel)?,
                    None => db.records().filter(|(_, r)| r.flags & FLAG_DELETED == 0).map(|(id, _)| id as u64).collect(),
                }
            };
            print_core(
                ids.len(),
                |i| {
                    let db = lock_db(open)?;
                    crate::print::diagrams::book_for(&db, ids[i], lang).map_err(|e| crate::msg!("backend.cmd.gameError", game = ids[i] + 1, error = e))
                },
                title_ref,
                sub_ref,
                diagram_width_cm,
                page_per_game.unwrap_or(false),
                figurine_font.as_deref().unwrap_or("auto"),
                &path,
                emit,
                |html| crate::print::pdf::html_to_pdf(&printer, html, &path),
            )?;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;
    app.opener().open_path(shown.clone(), None::<&str>).map_err(|e| crate::msg!("backend.cmd.printOpenFailed", path = shown.as_str(), error = e.to_string()))?;
    Ok(shown)
}

/// Enregistre un rapport HTML dans `Documents/Chess DB/<folder>/<file_name>` (noms
/// traduits par l'interface, caractères interdits retirés), l'ouvre dans le navigateur
/// par défaut et renvoie son chemin.
#[tauri::command]
pub async fn save_report(app: AppHandle, folder: String, file_name: String, html: String) -> CmdResult<String> {
    let clean = |s: &str| -> String {
        let s: String = s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
        s.trim().trim_end_matches('.').trim().to_owned()
    };
    let (folder, file_name) = (clean(&folder), clean(&file_name));
    if folder.is_empty() || file_name.is_empty() {
        return Err(crate::msg!("backend.cmd.reportBadName").to_owned());
    }
    let documents = app.path().document_dir().map_err(|e| e.to_string())?;
    let dir = documents.join("Chess DB").join(folder);
    std::fs::create_dir_all(&dir).map_err(|e| crate::msg!("backend.io.createDir", path = dir.display().to_string(), error = e.to_string()))?;
    let path = dir.join(format!("{file_name}.html"));
    std::fs::write(&path, html).map_err(|e| crate::msg!("backend.cmd.reportWriteFailed", path = path.display().to_string(), error = e.to_string()))?;
    let shown = path.display().to_string();
    app.opener().open_path(shown.clone(), None::<&str>).map_err(|e| crate::msg!("backend.cmd.reportOpenFailed", path = shown.as_str(), error = e.to_string()))?;
    Ok(shown)
}

// --- Tournois ---

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentsPage {
    /// Nombre de tournois satisfaisant la requête.
    pub total: u64,
    pub offset: u64,
    pub tournaments: Vec<TournamentRow>,
}

/// Tranche `[offset, offset + limit)` de la liste des tournois (un tournoi = un nom et
/// une édition, voir `storage::tournaments`). Ses parties se lisent avec `get_games`
/// et `query.tournament`.
#[tauri::command]
pub async fn get_tournaments(
    state: State<'_, AppState>,
    base: String,
    query: Option<TournamentQuery>,
    offset: u64,
    limit: usize,
) -> CmdResult<TournamentsPage> {
    let limit = limit.clamp(1, MAX_PAGE_SIZE);
    let open = self::base(&state, &base)?;
    let db = lock_db(&open)?;
    let editions = lock(&open.query_cache).editions(&db);
    let (total, tournaments) =
        lock(&open.tournament_cache).page(&db, &editions, &query.unwrap_or_default(), offset as usize, limit);
    Ok(TournamentsPage { total, offset, tournaments })
}

// --- Base temporaire « Presse-papiers » ---

/// Dossier de la base temporaire « Presse-papiers », dans le dossier de données du
/// programme (ni dans Mes bases, ni dans les bases récentes).
fn clipboard_dir(state: &AppState) -> PathBuf {
    state.library_file.parent().map_or_else(|| PathBuf::from("Presse-papiers"), |d| d.join("Presse-papiers"))
}

/// Ce qu'on envoie dans la base « Presse-papiers ».
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ClipboardSource {
    /// Un tournoi de l'onglet Tournois.
    Tournament { key: TournamentKey },
    /// Le tournoi de la partie `game` (même édition).
    TournamentOf { game: u64 },
    /// Un joueur (identifiant de nom), avec les Blancs et les Noirs.
    Player { id: u32 },
    /// Le joueur des Blancs (`white`) ou des Noirs de la partie `game`.
    PlayerOf { game: u64, white: bool },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBaseReport {
    pub path: String,
    pub name: String,
    pub games: u64,
}

/// Chemin de la base « Presse-papiers » (elle n'existe qu'une fois remplie).
#[tauri::command]
pub async fn clipboard_base_path(state: State<'_, AppState>) -> CmdResult<String> {
    Ok(clipboard_dir(&state).display().to_string())
}

/// Écrit à côté de `dir` (dossier de travail du remplacement) une base nommée `name` avec
/// les parties `ids` de `source`, par lots, et la marque complète ; elle reste à mettre en
/// place (`replace_with_staging` si la base est ouverte, sinon `maintenance::swap_in`).
/// En cas d'erreur, le dossier de travail est effacé.
fn write_clipboard(source: &OpenBase, dir: &Path, name: &str, ids: &[u64], emit: &dyn Fn(u64, bool)) -> CmdResult<()> {
    let staging = maintenance::staging_dir(dir);
    maintenance::discard_staging(dir);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| crate::msg!("backend.io.createDir", path = parent.display().to_string(), error = e.to_string()))?;
    }
    let written = (|| -> CmdResult<()> {
        let mut db = Database::open(&staging).map_err(|e| crate::msg!("backend.cmd.clipboardCreateFailed", error = e.to_string()))?;
        db.set_name(name).map_err(|e| e.to_string())?;
        emit(0, false);
        let mut done = 0;
        for chunk in ids.chunks(BATCH) {
            let games = lock_db(source)?.parsed_games(chunk).map_err(|e| crate::msg!("backend.cmd.gamesReadFailed", error = e.to_string()))?;
            db.append_games(&games).map_err(|e| crate::msg!("backend.cmd.clipboardCopyFailed", error = e.to_string()))?;
            done += games.len() as u64;
            emit(done, false);
        }
        drop(db);
        maintenance::mark_complete(&staging).map_err(|e| crate::msg!("backend.cmd.clipboardCreateFailed", error = e.to_string()))
    })();
    if written.is_err() {
        maintenance::discard_staging(dir);
    }
    written
}

/// Requête et libellé d'un tournoi : « Tata Steel 2024 », « Hastings 2023/24 ».
fn tournament_query(db: &Database, key: TournamentKey) -> (GameQuery, String) {
    (GameQuery { tournament: Some(key), ..Default::default() }, tournaments::label(db, key))
}

/// Requête et libellé des parties d'un joueur, avec les deux couleurs.
fn player_query(db: &Database, id: u32) -> CmdResult<(GameQuery, String)> {
    if id == 0 {
        return Err(crate::msg!("backend.cmd.playerNoName").to_owned());
    }
    Ok((GameQuery { player_id: Some(id), ..Default::default() }, tournaments::player_name(db, id)))
}

/// Remplace le contenu de la base « Presse-papiers » par les parties d'un tournoi ou d'un
/// joueur de `base` (parties supprimées exclues), dans l'ordre des dates. La nouvelle
/// version est écrite à côté puis mise en place comme une restauration : `base` peut être
/// le presse-papiers lui-même. Évènements `paste-progress` (au nom du presse-papiers),
/// puis `base-renumbered` et `base-changed` s'il était ouvert ; son index des positions suit.
#[tauri::command]
pub async fn fill_clipboard_base(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    source: ClipboardSource,
) -> CmdResult<ClipboardBaseReport> {
    let open = self::base(&state, &base)?;
    let dir = clipboard_dir(&state);
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<ClipboardBaseReport> {
        let state = emitter.state::<AppState>();
        let path = dir.display().to_string();
        // Parties visées et nom du presse-papiers.
        let (ids, label) = {
            let db = lock_db(&open)?;
            let (query, label) = match source {
                ClipboardSource::Tournament { key } => tournament_query(&db, key),
                ClipboardSource::TournamentOf { game } => {
                    let editions = lock(&open.query_cache).editions(&db);
                    let key = tournaments::tournament_of(&db, &editions, game).ok_or(crate::msg!("backend.cmd.gameNoTournament"))?;
                    tournament_query(&db, key)
                }
                ClipboardSource::Player { id } => player_query(&db, id)?,
                ClipboardSource::PlayerOf { game, white } => {
                    let r = db.record(game).ok_or(crate::msg!("backend.cmd.gameNotFound"))?;
                    player_query(&db, if white { r.white_id } else { r.black_id })?
                }
            };
            let query = GameQuery { hide_deleted: true, sort: SortKey::Date, ..query };
            let ids: Vec<u64> = lock(&open.query_cache).run(&db, &query).iter().map(|&id| id as u64).collect();
            (ids, label)
        };
        if ids.is_empty() {
            return Err(crate::msg!("backend.cmd.noGamesToSend").to_owned());
        }
        let name = format!("Presse-papiers – {label}");
        let total = ids.len() as u64;
        let emit = |done: u64, finished: bool| {
            let _ = emitter.emit(PASTE_PROGRESS_EVENT, IndexProgressEvent { base: path.clone(), done, total, finished });
        };
        if let Err(e) = write_clipboard(&open, &dir, &name, &ids, &emit) {
            emit(0, true);
            return Err(e);
        }
        // Mise en place : base ouverte remplacée (fenêtres prévenues), sinon simple échange.
        let opened = lock(&state.bases).get(&dir).cloned();
        let placed = match &opened {
            Some(clip) => {
                let _busy = lock(&clip.indexing);
                replace_open_base(&state, clip, &dir)
            }
            None => maintenance::swap_in(&dir).map_err(|e| {
                maintenance::discard_staging(&dir);
                crate::msg!("backend.cmd.clipboardPlaceFailed", error = e.to_string())
            }),
        };
        emit(total, true);
        placed?;
        if opened.is_some() {
            let _ = emitter.emit(BASE_RENUMBERED_EVENT, BaseRenumbered { base: path.clone(), removed: None });
            let _ = emitter.emit(BASE_CHANGED_EVENT, path.clone());
        }
        let clip = self::base(&state, &path)?;
        ensure_position_index(&emitter, &clip, &path, false)?;
        Ok(ClipboardBaseReport { path, name, games: total })
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.clipboardInterrupted", error = e.to_string()))?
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
    let result = built.map_err(|e| crate::msg!("backend.cmd.indexBuildFailed", error = e.to_string())).and_then(|report| {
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
        .map_err(|e| crate::msg!("backend.cmd.indexBuildInterrupted", error = e.to_string()))?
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
        .map_err(|e| crate::msg!("backend.cmd.indexBuildInterrupted", error = e.to_string()))?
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
        db.delete_position_index().map_err(|e| crate::msg!("backend.cmd.indexDeleteFailed", error = e.to_string()))?;
        *lock(&open.query_cache) = QueryCache::default();
        drop(db);
        let _ = app.emit(BASE_CHANGED_EVENT, base);
        Ok(())
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.deleteInterrupted", error = e.to_string()))?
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
        report.map_err(|e| crate::msg!("backend.cmd.verifyFailed", error = e.to_string()))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.verifyInterrupted", error = e.to_string()))?
}

/// Recherche les doublons de la base (évènements `duplicates-progress`). Ne modifie rien :
/// le front marque les parties renvoyées avec `set_games_deleted`.
#[tauri::command]
pub async fn find_duplicates(app: AppHandle, state: State<'_, AppState>, base: String) -> CmdResult<DuplicateScan> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let db = lock_db(&open)?;
        let total = db.len();
        let last = AtomicU64::new(u64::MAX);
        let emit = |done: u64, finished: bool| {
            let _ = app.emit(DUPLICATES_PROGRESS_EVENT, IndexProgressEvent { base: base.clone(), done, total, finished });
        };
        emit(0, false);
        let scan = db
            .find_duplicates(&|done, total| {
                let pct = done * 100 / total.max(1);
                if last.swap(pct, Ordering::Relaxed) != pct {
                    emit(done, false);
                }
            })
            .map_err(|e| e.to_string())?;
        emit(total, true);
        Ok(scan)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.searchInterrupted", error = e.to_string()))?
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
    crate::parser::position_from_fen(&fen).map_err(|e| crate::msg!("backend.cmd.invalidPosition", error = e.to_string()))?;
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
    .map_err(|e| crate::msg!("backend.cmd.searchInterrupted", error = e.to_string()))?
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
            crate::parser::position_from_fen(&fen).map_err(|e| crate::msg!("backend.cmd.invalidPosition", error = e.to_string()))?;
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
    .map_err(|e| crate::msg!("backend.cmd.treeInterrupted", error = e.to_string()))?
}

// --- Entretien des bases : compactage, sauvegarde, restauration, renommer, supprimer ---

pub const MAINTENANCE_PROGRESS_EVENT: &str = "maintenance-progress";
pub const BASE_RENUMBERED_EVENT: &str = "base-renumbered";
pub const BASE_MOVED_EVENT: &str = "base-moved";
pub const SAVE_REQUEST_EVENT: &str = "save-request";
pub const BASE_BUSY: &str = crate::msg!("backend.cmd.baseBusy");

/// Avancement d'un compactage, d'une copie de sauvegarde ou d'une restauration.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceProgressEvent {
    /// Base concernée (pour une restauration : le fichier de sauvegarde).
    pub key: String,
    /// `backup` (copie de sauvegarde), `copy` (recopie des parties), `index` (index des
    /// positions), `restore` (lecture de la copie de sauvegarde) ; vide à la fin.
    pub step: &'static str,
    pub done: u64,
    pub total: u64,
    pub finished: bool,
}

/// Les parties d'une base ont changé de numéro. `removed` : numéros retirés par un
/// compactage, en intervalles `[début, fin)` croissants (une partie perd un numéro par
/// partie retirée avant elle) ; absent quand la base a été remplacée (restauration) :
/// les anciens numéros ne désignent plus rien.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseRenumbered {
    pub base: String,
    pub removed: Option<Vec<(u64, u64)>>,
}

/// Une base a été renommée (`to` : son nouveau dossier) ou supprimée (`to` absent).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseMoved {
    pub from: String,
    pub to: Option<String>,
}

/// Avancement envoyé au plus une fois par pour cent et par étape.
struct Progress<'a> {
    app: &'a AppHandle,
    key: String,
    last: Mutex<(&'static str, u64)>,
}

impl<'a> Progress<'a> {
    fn new(app: &'a AppHandle, key: &str) -> Progress<'a> {
        Progress { app, key: key.to_owned(), last: Mutex::new(("", u64::MAX)) }
    }

    fn emit(&self, step: &'static str, done: u64, total: u64) {
        let pct = done * 100 / total.max(1);
        {
            let mut last = lock(&self.last);
            if *last == (step, pct) {
                return;
            }
            *last = (step, pct);
        }
        let ev = MaintenanceProgressEvent { key: self.key.clone(), step, done, total, finished: false };
        let _ = self.app.emit(MAINTENANCE_PROGRESS_EVENT, ev);
    }

    fn finish(&self) {
        let ev = MaintenanceProgressEvent { key: self.key.clone(), step: "", done: 0, total: 0, finished: true };
        let _ = self.app.emit(MAINTENANCE_PROGRESS_EVENT, ev);
    }
}

/// Le presse-papiers du programme ne désigne plus les parties de cette base (numéros changés).
fn forget_clipboard(state: &AppState, dir: &Path) {
    let mut clip = lock(&state.clipboard);
    if clip.as_ref().is_some_and(|c| c.base == dir) {
        *clip = None;
    }
}

/// Remplace la base ouverte par la nouvelle version écrite à côté (compactage,
/// restauration), après la fin des lectures en cours. Si la base ne peut pas être
/// relue, elle est fermée : la prochaine commande la rouvrira depuis le disque.
fn replace_open_base(state: &AppState, open: &OpenBase, dir: &Path) -> CmdResult<()> {
    let replaced = lock(&open.db).replace_with_staging();
    forget_caches(open);
    forget_clipboard(state, dir);
    replaced.map_err(|e| {
        maintenance::discard_staging(dir);
        lock(&state.bases).remove(dir);
        crate::msg!("backend.cmd.replaceFailed", error = e.to_string())
    })
}

/// Copie de sauvegarde de la base ouverte dans `path` ; l'appelant tient `open.indexing`
/// (aucune écriture pendant la copie), la base n'est verrouillée que le temps de l'instantané.
fn backup_locked(open: &OpenBase, path: &Path, progress: &Progress) -> CmdResult<BackupInfo> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| crate::msg!("backend.io.createDir", path = parent.display().to_string(), error = e.to_string()))?;
    }
    let src = lock_db(open)?.backup_source(path).map_err(|e| crate::msg!("backend.cmd.backupFailed", error = e.to_string()))?;
    maintenance::write_backup(&src, path, &|done, total| progress.emit("backup", done, total))
        .map_err(|e| crate::msg!("backend.cmd.backupFailed", error = e.to_string()))
}

/// Ce que le compactage retirerait (fenêtre Maintenance).
#[tauri::command]
pub async fn compact_estimate(state: State<'_, AppState>, base: String) -> CmdResult<CompactEstimate> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || Ok(lock_db(&open)?.compaction_estimate()))
        .await
        .map_err(|e| crate::msg!("backend.cmd.computeInterrupted", error = e.to_string()))?
}

/// Compacte la base : la réécrit sans les parties supprimées ni les anciennes versions
/// des parties enregistrées, renumérote les parties et reconstruit l'index des positions.
/// Avec `backup`, une copie de sauvegarde est d'abord écrite dans ce fichier. La liste
/// reste consultable jusqu'à l'échange final des fichiers (évènements `maintenance-progress`,
/// puis `base-renumbered` et `base-changed`).
#[tauri::command]
pub async fn compact_base(app: AppHandle, state: State<'_, AppState>, base: String, backup: Option<String>) -> CmdResult<CompactReport> {
    let open = self::base(&state, &base)?;
    let emitter = app.clone();
    let key = base.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        let state = emitter.state::<AppState>();
        let dir = PathBuf::from(&key);
        let progress = Progress::new(&emitter, &key);
        // Ni enregistrement, ni collage, ni import, ni construction d'index pendant ce temps.
        let _busy = lock(&open.indexing);
        let run = || -> CmdResult<CompactReport> {
            let fail = |e: DbError| crate::msg!("backend.cmd.compactFailed", error = e.to_string());
            let started = Instant::now();
            if let Some(path) = &backup {
                backup_locked(&open, Path::new(path), &progress)?;
            }
            let mut c = Compactor::start(&*lock_db(&open)?).map_err(fail)?;
            progress.emit("copy", 0, c.total());
            while c.done() < c.total() {
                c.copy_next(&*lock_db(&open)?, 20_000).map_err(fail)?;
                progress.emit("copy", c.done(), c.total());
            }
            let mut report = c.finish(&*lock_db(&open)?).map_err(fail)?;
            let t = Instant::now();
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
            maintenance::build_staging_index(&dir, threads, &|done, total| progress.emit("index", done, total)).map_err(fail)?;
            report.index_ms = t.elapsed().as_millis() as u64;
            replace_open_base(&state, &open, &dir)?;
            report.bytes_after = maintenance::dir_size(&dir);
            report.elapsed_ms = started.elapsed().as_millis() as u64;
            Ok(report)
        };
        let result = run();
        if result.is_err() {
            maintenance::discard_staging(&dir);
        }
        progress.finish();
        result
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.compactInterrupted", error = e.to_string()))??;
    let removed = Some(report.removed.clone());
    let _ = app.emit(BASE_RENUMBERED_EVENT, BaseRenumbered { base: base.clone(), removed });
    let _ = app.emit(BASE_CHANGED_EVENT, base);
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(report)
}

/// Dossier proposé pour les copies de sauvegarde (créé au besoin).
#[tauri::command]
pub async fn backup_dir(state: State<'_, AppState>) -> CmdResult<String> {
    let dir = lock(&state.library).backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| crate::msg!("backend.io.createDir", path = dir.display().to_string(), error = e.to_string()))?;
    Ok(dir.display().to_string())
}

/// Écrit une copie de sauvegarde de la base dans le fichier `path` (évènements
/// `maintenance-progress`, étape `backup`). La liste reste consultable pendant ce temps.
#[tauri::command]
pub async fn backup_base(app: AppHandle, state: State<'_, AppState>, base: String, path: String) -> CmdResult<BackupInfo> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let progress = Progress::new(&app, &base);
        let result = {
            let _busy = lock(&open.indexing);
            backup_locked(&open, Path::new(&path), &progress)
        };
        progress.finish();
        result
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.backupInterrupted", error = e.to_string()))?
}

/// En-tête d'une copie de sauvegarde (nom de la base, parties, date), avant de la restaurer.
#[tauri::command]
pub async fn backup_info(path: String) -> CmdResult<BackupInfo> {
    tauri::async_runtime::spawn_blocking(move || {
        maintenance::read_backup_info(Path::new(&path)).map_err(|e| crate::msg!("backend.cmd.fileError", path = path.as_str(), error = e.to_string()))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.readInterrupted", error = e.to_string()))?
}

/// Dossier libre dans « Mes bases » pour une base restaurée : son nom, sinon « nom (restaurée) »…
fn restored_dir(my_bases: &Path, name: &str) -> (PathBuf, String) {
    let name = library::check_name(name).unwrap_or("Base restaurée").to_owned();
    let free = |n: &str| {
        let dir = my_bases.join(n);
        (!dir.exists() && !maintenance::staging_dir(&dir).exists()).then_some(dir)
    };
    let mut candidate = name.clone();
    let mut k = 1;
    loop {
        if let Some(dir) = free(&candidate) {
            return (dir, candidate);
        }
        k += 1;
        candidate = if k == 2 { format!("{name} (restaurée)") } else { format!("{name} (restaurée {})", k - 1) };
    }
}

/// Restaure une copie de sauvegarde : dans une nouvelle base de « Mes bases » (`target`
/// absent), ou à la place de la base `target`, qui garde son nom. Les fichiers sont
/// vérifiés (sommes de contrôle) avant de remplacer quoi que ce soit. Évènements
/// `maintenance-progress` (clé : le fichier de sauvegarde), puis pour une base remplacée
/// `base-renumbered` et `base-changed` ; son index des positions est reconstruit (sauf si
/// `index` vaut `false`).
#[tauri::command]
pub async fn restore_backup(
    app: AppHandle,
    path: String,
    target: Option<String>,
    index: Option<bool>,
) -> CmdResult<BaseSummary> {
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<BaseSummary> {
        let state = emitter.state::<AppState>();
        let progress = Progress::new(&emitter, &path);
        let file = PathBuf::from(&path);
        let fail = |e: DbError| crate::msg!("backend.cmd.restoreFailed", error = e.to_string());
        let result = (|| match &target {
            Some(base) => {
                let dir = PathBuf::from(base);
                let open = self::base(&state, base)?;
                {
                    let _busy = lock(&open.indexing);
                    let name = lock_db(&open)?.name();
                    maintenance::restore_backup(&file, &dir, Some(&name), &|d, t| progress.emit("restore", d, t)).map_err(fail)?;
                    replace_open_base(&state, &open, &dir)?;
                }
                let _ = emitter.emit(BASE_RENUMBERED_EVENT, BaseRenumbered { base: base.clone(), removed: None });
                let _ = emitter.emit(BASE_CHANGED_EVENT, base.clone());
                let _ = emitter.emit(LIBRARY_CHANGED_EVENT, ());
                if index.unwrap_or(true) {
                    ensure_position_index(&emitter, &open, base, false)?;
                }
                let location = lock(&state.library).location_of(&dir);
                Ok(library::summary(&dir, location))
            }
            None => {
                let info = maintenance::read_backup_info(&file).map_err(fail)?;
                let my_bases = lock(&state.library).my_bases_dir.clone();
                std::fs::create_dir_all(&my_bases).map_err(|e| crate::msg!("backend.io.createDir", path = my_bases.display().to_string(), error = e.to_string()))?;
                let (dir, name) = restored_dir(&my_bases, &info.name);
                maintenance::restore_backup(&file, &dir, Some(&name), &|d, t| progress.emit("restore", d, t)).map_err(fail)?;
                maintenance::swap_in(&dir).map_err(|e| crate::msg!("backend.cmd.restoreFailed", error = e.to_string()))?;
                let _ = emitter.emit(LIBRARY_CHANGED_EVENT, ());
                Ok(library::summary(&dir, Location::Mine))
            }
        })();
        progress.finish();
        result
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.restoreInterrupted", error = e.to_string()))?
}

type OpenBases = HashMap<PathBuf, Arc<OpenBase>>;

/// Ferme une base pour renommer ou supprimer son dossier : refusé si sa fenêtre est
/// ouverte ou si un travail l'occupe. Le verrou des bases reste tenu par l'appelant :
/// elle ne peut pas être rouverte entre-temps.
fn close_base<'a>(app: &AppHandle, state: &'a AppState, dir: &Path) -> CmdResult<MutexGuard<'a, OpenBases>> {
    if app.get_webview_window(&windows::label_for_base(dir)).is_some() {
        let name = library::summary(dir, Location::Mine).name;
        return Err(crate::msg!("backend.cmd.baseWindowOpen", name = name.as_str()));
    }
    let mut bases = lock(&state.bases);
    if let Some(open) = bases.remove(dir) {
        if Arc::strong_count(&open) > 1 {
            bases.insert(dir.to_path_buf(), open);
            return Err(BASE_BUSY.into());
        }
        // Dernière référence : la base se ferme ici (fichiers et SQLite).
        drop(open);
    }
    Ok(bases)
}

/// Renomme une base : son nom affiché et son dossier. Les fenêtres Partie ouvertes sur
/// elle suivent (évènement `base-moved`).
#[tauri::command]
pub async fn rename_base(app: AppHandle, path: String, name: String) -> CmdResult<BaseSummary> {
    let name = library::check_name(&name)?.to_owned();
    let emitter = app.clone();
    let from = path.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || -> CmdResult<BaseSummary> {
        let state = emitter.state::<AppState>();
        let dir = PathBuf::from(&from);
        let _ = maintenance::recover(&dir);
        if !library::is_base(&dir) {
            return Err(crate::msg!("backend.cmd.baseNotFound", path = from.as_str()));
        }
        let target = dir.with_file_name(&name);
        let same = target == dir;
        // Sous Windows, changer seulement des majuscules garde le même dossier.
        let case_only = !same && target.to_string_lossy().to_lowercase() == dir.to_string_lossy().to_lowercase();
        if !same && !case_only && target.exists() {
            return Err(crate::msg!("backend.cmd.nameTaken", name = name.as_str()));
        }
        let bases = close_base(&emitter, &state, &dir)?;
        if !same {
            maintenance::rename_retry(&dir, &target)
                .map_err(|e| crate::msg!("backend.cmd.renameFailed", path = dir.display().to_string(), error = e.to_string()))?;
        }
        library::write_name(&target, &name).map_err(|e| crate::msg!("backend.cmd.renamedNameNotSaved", error = e.to_string()))?;
        drop(bases);
        {
            let mut lib = lock(&state.library);
            lib.moved(&dir, &target);
            save_library(&state, &lib)?;
        }
        if let Some(c) = lock(&state.clipboard).as_mut()
            && c.base == dir
        {
            c.base = target.clone();
        }
        let location = lock(&state.library).location_of(&target);
        Ok(library::summary(&target, location))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.renameInterrupted", error = e.to_string()))??;
    let _ = app.emit(BASE_MOVED_EVENT, BaseMoved { from: path, to: Some(summary.path.clone()) });
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(summary)
}

/// Supprime une base : son dossier part dans la corbeille de Windows (où l'on peut le
/// récupérer) et elle quitte la liste. Évènement `base-moved` (`to` absent).
#[tauri::command]
pub async fn delete_base(app: AppHandle, path: String) -> CmdResult<()> {
    let emitter = app.clone();
    let from = path.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        let state = emitter.state::<AppState>();
        let dir = PathBuf::from(&from);
        let _ = maintenance::recover(&dir);
        if !library::is_base(&dir) {
            return Err(crate::msg!("backend.cmd.baseNotFound", path = from.as_str()));
        }
        let bases = close_base(&emitter, &state, &dir)?;
        library::move_to_trash(&dir)?;
        drop(bases);
        let mut lib = lock(&state.library);
        lib.remove(&dir);
        save_library(&state, &lib)?;
        drop(lib);
        forget_clipboard(&state, &dir);
        Ok(())
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.deleteInterrupted", error = e.to_string()))??;
    let _ = app.emit(BASE_MOVED_EVENT, BaseMoved { from: path, to: None });
    let _ = app.emit(LIBRARY_CHANGED_EVENT, ());
    Ok(())
}

/// Fenêtres dont la partie n'est pas enregistrée (question en quittant le programme).
#[tauri::command]
pub async fn unsaved_windows(app: AppHandle, window: Window, state: State<'_, AppState>) -> CmdResult<Vec<windows::WindowInfo>> {
    let unsaved = lock(&state.unsaved).clone();
    Ok(windows::list(&app, window.label()).into_iter().filter(|w| unsaved.contains(&w.label)).collect())
}

/// Demande à chaque fenêtre dont la partie n'est pas enregistrée de l'enregistrer
/// (évènement `save-request`) ; renvoie leurs étiquettes.
#[tauri::command]
pub async fn request_saves(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    let labels: Vec<String> = lock(&state.unsaved).iter().cloned().collect();
    for label in &labels {
        let _ = app.emit_to(label.as_str(), SAVE_REQUEST_EVENT, ());
    }
    Ok(labels)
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

// --- Fournisseurs d'IA ---

/// Fournisseurs d'IA de l'utilisateur, avec pour chacun : a-t-il une clé ? (la clé ne sort jamais).
#[tauri::command]
pub async fn ai_list_providers(state: State<'_, AppState>) -> CmdResult<Vec<crate::ai::ProviderView>> {
    Ok(state.ai.list())
}

/// Remplace la liste des fournisseurs (identifiants attribués aux nouveaux, un seul actif) et la renvoie.
#[tauri::command]
pub async fn ai_save_providers(state: State<'_, AppState>, providers: Vec<crate::ai::ProviderConfig>) -> CmdResult<Vec<crate::ai::ProviderView>> {
    state.ai.save(providers)
}

/// Enregistre la clé d'API du fournisseur `id` dans le gestionnaire d'identifiants.
#[tauri::command]
pub async fn ai_set_key(state: State<'_, AppState>, id: String, key: String) -> CmdResult<()> {
    state.ai.set_key(&id, &key)
}

/// Supprime la clé d'API du fournisseur `id`.
#[tauri::command]
pub async fn ai_delete_key(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.ai.delete_key(&id)
}

/// Modèles proposés par le fournisseur `id`.
#[tauri::command]
pub async fn ai_list_models(state: State<'_, AppState>, id: String) -> CmdResult<Vec<crate::ai::ModelInfo>> {
    let (p, key) = ai_provider(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || crate::ai::client::list_models(&p, key.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

/// Bouton Tester : une question courte au fournisseur `id`, réponse dans la langue `lang` de l'interface.
#[tauri::command]
pub async fn ai_test(state: State<'_, AppState>, id: String, lang: String) -> CmdResult<crate::ai::AiReply> {
    let (p, key) = ai_provider(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || crate::ai::client::test(&p, key.as_deref(), &lang))
        .await
        .map_err(|e| e.to_string())?
}

/// Claude Code est-il installé et connecté ? (lit seulement la sortie de la CLI)
#[tauri::command]
pub async fn ai_claude_status() -> CmdResult<crate::ai::claude_code::ClaudeStatus> {
    tauri::async_runtime::spawn_blocking(crate::ai::claude_code::claude_status)
        .await
        .map_err(|e| e.to_string())
}

/// Le fournisseur `id` et sa clé (lue ici, jamais renvoyée à l'interface).
fn ai_provider(state: &AppState, id: &str) -> CmdResult<(crate::ai::ProviderConfig, Option<String>)> {
    let p = state.ai.get(id).ok_or_else(|| crate::msg!("backend.ai.unknown"))?;
    Ok((p, state.ai.key(id)?))
}

/// Lance le programme `path` le temps de lire son nom et ses options.
#[tauri::command]
pub async fn probe_engine(path: String) -> CmdResult<EngineInfo> {
    tauri::async_runtime::spawn_blocking(move || engine::probe(&path))
        .await
        .map_err(|e| crate::msg!("backend.cmd.engineReadInterrupted", error = e.to_string()))?
}

/// Mémoire vive de la machine en Mo (`null` si inconnue) : plafond de l'option `Hash` des moteurs.
#[tauri::command]
pub fn system_ram_mb() -> Option<u64> {
    engine::system_ram_mb()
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
        .map_err(|e| crate::msg!("backend.cmd.engineStartInterrupted", error = e.to_string()))?
}

/// Arrête le moteur de la fenêtre qui le demande (zone Moteur masquée).
#[tauri::command]
pub async fn engine_stop(window: Window, state: State<'_, AppState>) -> CmdResult<()> {
    let engines = Arc::clone(&state.engines);
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || engines.stop(&label))
        .await
        .map_err(|e| crate::msg!("backend.cmd.engineStopInterrupted", error = e.to_string()))
}

// --- Échiquier ---

/// Coups légaux d'une position, avec le SAN et la FEN atteinte (échiquier interactif).
#[tauri::command]
pub async fn legal_moves(fen: String) -> CmdResult<crate::position::PositionMoves> {
    crate::position::legal_moves(&fen)
}

/// Heumas : classe les coups candidats (UCI) de la position, du meilleur au moins bon.
/// Le calcul peut prendre jusqu'à 500 ms : il tourne hors du fil de l'interface.
#[tauri::command]
pub async fn heumas_rank(fen: String, moves: Vec<String>, ply: u32) -> CmdResult<crate::heumas::Ranking> {
    tauri::async_runtime::spawn_blocking(move || crate::heumas::rank(&fen, &moves, ply))
        .await
        .map_err(|e| crate::msg!("backend.cmd.computeInterrupted", error = e.to_string()))?
}

/// Vérifie une position saisie ; renvoie la FEN corrigée ou la raison du refus.
#[tauri::command]
pub async fn check_position(fen: String) -> CmdResult<crate::position::CheckedPosition> {
    crate::position::check_position(&fen)
}

// --- Analyse de parties (étape 25) ---

/// Analyse d'une partie dans une fenêtre Partie : progression puis résultat (évènement
/// envoyé à la seule fenêtre qui l'a demandée, voir [`GameReviewEvent`]).
pub const GAME_REVIEW_EVENT: &str = "game-review";
/// Analyse d'une sélection ou d'une base dans une fenêtre Base (voir [`BaseReviewEvent`]).
pub const BASE_REVIEW_EVENT: &str = "base-review";
/// Intervalle entre deux envois de la progression.
const REVIEW_EMIT_EVERY: Duration = Duration::from_millis(250);

/// Une analyse prête à afficher.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewView {
    pub review: Review,
    /// Ligne principale analysée, en UCI : la fenêtre la compare à la partie affichée.
    pub moves: Vec<String>,
    pub engine: String,
    pub settings: ReviewSettings,
    /// Date de l'analyse, en secondes depuis 1970.
    pub date: i64,
    /// Les coups de la partie enregistrée ont changé depuis l'analyse.
    pub stale: bool,
    /// Analyse enregistrée dans la base.
    pub saved: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameReviewEvent {
    /// Positions évaluées, sur `total`.
    pub done: usize,
    pub total: usize,
    pub elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<ReviewView>,
    pub finished: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Analyse d'une partie hors base (ou dont les coups ont changé) : gardée en mémoire par
/// fenêtre, puis enregistrée avec la partie si ses coups sont toujours les mêmes.
pub struct PendingReview {
    fingerprint: i64,
    analysis: StoredAnalysis,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn start_position(fen: Option<&str>) -> CmdResult<shakmaty::Chess> {
    match fen {
        Some(f) => crate::parser::position_from_fen(f).map_err(|e| crate::msg!("backend.cmd.startPositionUnreadable", error = e.to_string())),
        None => Ok(Default::default()),
    }
}

fn review_view(line: &MainLine, raw: &[RawPosition], engine: &str, settings: &ReviewSettings, date: i64, stale: bool, saved: bool) -> ReviewView {
    ReviewView {
        review: review::review(line, raw),
        moves: line.ucis().to_vec(),
        engine: engine.to_owned(),
        settings: settings.clone(),
        date,
        stale,
        saved,
    }
}

fn stored_analysis(fen: Option<&str>, line: &MainLine, raw: &[RawPosition], rv: &Review, engine: &str, settings: &ReviewSettings) -> StoredAnalysis {
    StoredAnalysis {
        fingerprint: review::fingerprint(fen, &line.codes),
        engine: engine.to_owned(),
        settings: serde_json::to_string(settings).unwrap_or_default(),
        date: now_secs(),
        data: review::encode(fen, &line.codes, raw, rv),
        report: serde_json::json!({ "white": rv.white, "black": rv.black }).to_string(),
    }
}

/// Une seule analyse par fenêtre : la précédente est arrêtée.
fn start_job(state: &AppState, label: &str) -> Arc<AtomicBool> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(old) = lock(&state.reviews).insert(label.to_owned(), Arc::clone(&cancel)) {
        old.store(true, Ordering::Relaxed);
    }
    cancel
}

fn end_job(app: &AppHandle, label: &str, cancel: &Arc<AtomicBool>) {
    let state = app.state::<AppState>();
    let mut jobs = lock(&state.reviews);
    if jobs.get(label).is_some_and(|c| Arc::ptr_eq(c, cancel)) {
        jobs.remove(label);
    }
}

/// Analyse la ligne principale d'une partie (`moves` en UCI depuis `fen`) pour la fenêtre qui
/// le demande. Si la partie est la partie `id` de `base` et que ses coups n'ont pas changé,
/// l'analyse y est enregistrée à la fin ; sinon elle attend l'enregistrement de la partie
/// ([`attach_review`]).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_game_review(
    app: AppHandle,
    window: Window,
    state: State<'_, AppState>,
    base: Option<String>,
    id: Option<u64>,
    fen: Option<String>,
    moves: Vec<String>,
    settings: ReviewSettings,
) -> CmdResult<()> {
    let config = state.engines.get(&settings.engine).ok_or(crate::msg!("backend.engine.unknown"))?;
    let line = MainLine::from_uci(start_position(fen.as_deref())?, &moves)?;
    let open = base.as_deref().map(|b| self::base(&state, b)).transpose()?;
    let label = window.label().to_owned();
    let cancel = start_job(&state, &label);
    lock(&state.review_pending).remove(&label);
    std::thread::spawn(move || {
        let emit = |ev: GameReviewEvent| {
            let _ = app.emit_to(label.as_str(), GAME_REVIEW_EVENT, ev);
        };
        let t0 = Instant::now();
        let total = line.len() + 1;
        let mut last = Instant::now() - REVIEW_EMIT_EVERY;
        let result = engine_run(&config, &settings).and_then(|mut runner| {
            runner.analyse(&line, &settings, &cancel, |raw| {
                if last.elapsed() >= REVIEW_EMIT_EVERY && raw.len() < total {
                    last = Instant::now();
                    let view = review_view(&line, raw, &config.name, &settings, now_secs(), false, false);
                    emit(GameReviewEvent { done: raw.len(), total, elapsed_ms: t0.elapsed().as_millis() as u64, view: Some(view), finished: false, error: None });
                }
            })
        });
        match result {
            Ok(raw) => {
                let rv = review::review(&line, &raw);
                let analysis = stored_analysis(fen.as_deref(), &line, &raw, &rv, &config.name, &settings);
                let saved = match (&open, id) {
                    (Some(open), Some(id)) => lock_db(open).ok().is_some_and(|mut db| {
                        let same = db.main_line(id).is_ok_and(|(f, c)| review::fingerprint(f.as_deref(), &c) == analysis.fingerprint);
                        same && db.save_analyses(&[(id, analysis.clone())]).is_ok()
                    }),
                    _ => false,
                };
                if !saved {
                    let state = app.state::<AppState>();
                    lock(&state.review_pending).insert(label.clone(), PendingReview { fingerprint: analysis.fingerprint, analysis });
                }
                let view = review_view(&line, &raw, &config.name, &settings, now_secs(), false, saved);
                emit(GameReviewEvent { done: total, total, elapsed_ms: t0.elapsed().as_millis() as u64, view: Some(view), finished: true, error: None });
            }
            Err(e) => emit(GameReviewEvent { done: 0, total, elapsed_ms: t0.elapsed().as_millis() as u64, view: None, finished: true, error: Some(e) }),
        }
        end_job(&app, &label, &cancel);
    });
    Ok(())
}

fn engine_run(config: &EngineConfig, settings: &ReviewSettings) -> CmdResult<Runner> {
    Runner::start(config, settings.threads, settings.hash)
}

/// Arrête l'analyse de la fenêtre qui le demande (partie ou base). Ce qui est déjà
/// enregistré le reste.
#[tauri::command]
pub async fn stop_review(window: Window, state: State<'_, AppState>) -> CmdResult<()> {
    if let Some(cancel) = lock(&state.reviews).remove(window.label()) {
        cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Analyse enregistrée de la partie `id`, s'il y en a une.
#[tauri::command]
pub async fn get_game_review(state: State<'_, AppState>, base: String, id: u64) -> CmdResult<Option<ReviewView>> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<Option<ReviewView>> {
        let db = lock_db(&open)?;
        let Some(a) = db.analysis(id).map_err(|e| e.to_string())? else { return Ok(None) };
        let (fen, codes) = db.main_line(id).map_err(|e| e.to_string())?;
        drop(db);
        let stale = review::fingerprint(fen.as_deref(), &codes) != a.fingerprint;
        let Some((afen, acodes, raw)) = review::decode(&a.data) else { return Ok(None) };
        let line = MainLine::new(start_position(afen.as_deref())?, &acodes)?;
        let settings: ReviewSettings = serde_json::from_str(&a.settings).unwrap_or_default();
        Ok(Some(review_view(&line, &raw, &a.engine, &settings, a.date, stale, true)))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.analysisReadInterrupted", error = e.to_string()))?
}

/// La partie de la fenêtre vient d'être enregistrée (partie `id` de `base`) : son analyse
/// en attente y est enregistrée si les coups n'ont pas changé. Vrai si c'est fait.
#[tauri::command]
pub async fn attach_review(window: Window, state: State<'_, AppState>, base: String, id: u64) -> CmdResult<bool> {
    let Some(pending) = lock(&state.review_pending).remove(window.label()) else { return Ok(false) };
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<bool> {
        let mut db = lock_db(&open)?;
        let (fen, codes) = db.main_line(id).map_err(|e| e.to_string())?;
        if review::fingerprint(fen.as_deref(), &codes) != pending.fingerprint {
            return Ok(false);
        }
        db.save_analyses(&[(id, pending.analysis)]).map_err(|e| crate::msg!("backend.cmd.analysisSaveFailed", error = e.to_string()))?;
        Ok(true)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.analysisSaveInterrupted", error = e.to_string()))?
}

/// Efface l'analyse de la fenêtre Partie : son attente, et l'analyse enregistrée de la partie
/// `id` de `base` s'il y en a une. Vrai si une analyse enregistrée a été supprimée.
#[tauri::command]
pub async fn delete_game_review(window: Window, state: State<'_, AppState>, base: Option<String>, id: Option<u64>) -> CmdResult<bool> {
    lock(&state.review_pending).remove(window.label());
    let (Some(base), Some(id)) = (base, id) else { return Ok(false) };
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<bool> {
        let mut db = lock_db(&open)?;
        db.delete_analysis(id).map_err(|e| crate::msg!("backend.cmd.analysisDeleteFailed", error = e.to_string()))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.analysisDeleteInterrupted", error = e.to_string()))?
}

/// Annotation demandée par la fenêtre Partie : coup (numéro de demi-coup), signe,
/// commentaire et ligne du moteur en UCI.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteRequest {
    pub ply: usize,
    pub nag: u8,
    pub comment: String,
    #[serde(default)]
    pub line: Vec<String>,
}

/// Ajoute les annotations d'une analyse à une partie donnée en PGN (signe, commentaire,
/// ligne du moteur en variante) ; renvoie la partie annotée, à enregistrer ensuite.
#[tauri::command]
pub async fn annotate_game(pgn: String, notes: Vec<NoteRequest>) -> CmdResult<Game> {
    let mut games = crate::parser::parse_all(pgn.as_bytes()).map_err(|e| e.to_string())?;
    let mut g = games.pop().filter(|_| games.is_empty()).ok_or(crate::msg!("backend.cmd.oneGameExpected"))?;
    if let Some(e) = &g.error {
        return Err(crate::msg!("backend.cmd.gameUnreadable", error = e.to_string()));
    }
    let line = MainLine::new(start_position(g.fen.as_deref())?, &g.moves)?;
    let notes: Vec<Note> = notes
        .into_iter()
        .filter(|n| n.ply >= 1 && n.ply <= line.len())
        .map(|n| Note { ply: n.ply, nag: n.nag, comment: n.comment, line: review::pv_codes(line.position(n.ply - 1), &n.line) })
        .collect();
    g.annotations = review::annotate(g.moves.len(), &g.annotations, &notes)?;
    Game::from_parsed(&g).map_err(|e| e.to_string())
}

/// Fournisseur d'IA actif et sa clé (lue ici, jamais renvoyée à l'interface).
fn ai_active(state: &AppState) -> CmdResult<(crate::ai::ProviderConfig, Option<String>)> {
    let p = state.ai.list().into_iter().map(|v| v.config).find(|c| c.active).ok_or(crate::msg!("backend.ai.noActive"))?;
    let key = state.ai.key(&p.id)?;
    Ok((p, key))
}

/// Fournisseur d'IA actif pour l'interface : son nom et s'il règle la réflexion.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub provider: Option<String>,
    pub supports_reasoning: bool,
}

#[tauri::command]
pub fn ai_status(state: State<'_, AppState>) -> AiStatus {
    match state.ai.list().into_iter().map(|v| v.config).find(|c| c.active) {
        Some(p) => AiStatus { supports_reasoning: crate::ai::client::supports_reasoning(&p, p.model.as_deref().unwrap_or("")), provider: Some(p.name) },
        None => AiStatus { provider: None, supports_reasoning: false },
    }
}

/// Coût prévu d'un commentaire de partie par l'IA, avant l'appel.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiEstimate {
    pub input_tokens: u32,
    pub output_tokens_expected: u32,
    pub output_tokens_max: u32,
    /// Dollars pour la sortie attendue ; `None` sans prix connu ou avec un abonnement.
    pub cost: Option<f64>,
    /// Dollars pour la sortie maximale.
    pub cost_max: Option<f64>,
    /// Date du prix de la table.
    pub price_date: Option<String>,
    /// Claude Code : abonnement, pas de coût au jeton.
    pub subscription: bool,
    pub model: Option<String>,
}

/// Estimation chiffrée : prix de la table (`price_for`) du modèle du fournisseur, sans prix `None`.
fn ai_estimate(p: &crate::ai::ProviderConfig, (input, expected, max): (u32, u32, u32)) -> AiEstimate {
    let subscription = p.kind == crate::ai::ProviderKind::ClaudeCode;
    let model = p.model.as_deref().map(str::trim).filter(|m| !m.is_empty()).map(str::to_owned);
    let row = if subscription { None } else { model.as_deref().and_then(crate::ai::models::price_for) };
    let money = |out: u32| row.map(|r| (input as f64 * r.price_in + out as f64 * r.price_out) / 1_000_000.0);
    AiEstimate {
        input_tokens: input,
        output_tokens_expected: expected,
        output_tokens_max: max,
        cost: money(expected),
        cost_max: money(max),
        price_date: row.map(|r| r.date.clone()),
        subscription,
        model,
    }
}

/// Estime d'avance le commentaire de la partie `pgn` par l'IA (`review` : l'analyse de l'interface,
/// le champ `view.review` de l'événement de `start_game_review`).
#[tauri::command]
pub async fn ai_estimate_game(state: State<'_, AppState>, pgn: String, review: Review, level: crate::ai::client::Level) -> CmdResult<AiEstimate> {
    let (p, _) = ai_active(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let tokens = crate::ai::comments::estimate_game(&pgn, &review, crate::i18n::ui(), level)?;
        Ok(ai_estimate(&p, tokens))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Fait commenter la partie `pgn` par l'IA active et renvoie la partie commentée, à enregistrer ensuite.
#[tauri::command]
pub async fn ai_comment_game(state: State<'_, AppState>, pgn: String, review: Review, level: crate::ai::client::Level) -> CmdResult<crate::ai::comments::Commented> {
    let (p, key) = ai_active(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::ai::comments::comment_game(&pgn, &review, crate::i18n::ui(), level, |system, user, schema, max_tokens, timeout, reasoning| {
            crate::ai::client::complete_json(&p, key.as_deref(), system, user, schema, max_tokens, timeout, reasoning)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Parties d'une base à analyser : nombre, demi-coups, et celles dont l'analyse est à jour.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewEstimate {
    pub games: u64,
    pub plies: u64,
    /// Parties déjà analysées, coups inchangés (sautées).
    pub up_to_date: u64,
    pub up_to_date_plies: u64,
}

/// Parties choisies (toute la base si `selection` est absent), sans les parties supprimées.
fn review_ids(open: &OpenBase, db: &Database, selection: Option<&GameSelection>) -> CmdResult<Vec<u64>> {
    let ids = match selection {
        Some(sel) => selection_ids(open, db, sel)?,
        None => (0..db.len()).collect(),
    };
    Ok(ids.into_iter().filter(|&id| db.record(id).is_some_and(|r| r.flags & FLAG_DELETED == 0)).collect())
}

/// Parties à analyser et leur nombre de demi-coups, pour annoncer la durée.
#[tauri::command]
pub async fn base_review_estimate(state: State<'_, AppState>, base: String, selection: Option<GameSelection>) -> CmdResult<ReviewEstimate> {
    let open = self::base(&state, &base)?;
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<ReviewEstimate> {
        let db = lock_db(&open)?;
        let ids = review_ids(&open, &db, selection.as_ref())?;
        let done = db.analysis_fingerprints().map_err(|e| e.to_string())?;
        let mut est = ReviewEstimate::default();
        for id in ids {
            let (fen, codes) = db.main_line(id).map_err(|e| e.to_string())?;
            let plies = codes.len() as u64 + 1;
            est.games += 1;
            est.plies += plies;
            if done.get(&id).is_some_and(|&fp| fp == review::fingerprint(fen.as_deref(), &codes)) {
                est.up_to_date += 1;
                est.up_to_date_plies += plies;
            }
        }
        Ok(est)
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.estimateInterrupted", error = e.to_string()))?
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseReviewEvent {
    /// Parties analysées et enregistrées, sur `total`.
    pub done: u64,
    pub total: u64,
    /// Demi-coups évalués, sur `plies` (pour le temps restant).
    pub plies_done: u64,
    pub plies: u64,
    /// Parties non analysées (moteur en erreur, partie modifiée entre-temps).
    pub failed: u64,
    pub elapsed_ms: u64,
    pub finished: bool,
    pub cancelled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Une partie analysée par un des moteurs, en attente d'écriture.
struct Analysed {
    id: u64,
    fen: Option<String>,
    line: MainLine,
    raw: Vec<RawPosition>,
}

/// Parties écrites à la fois au plus, et délai au plus entre deux écritures.
const REVIEW_WRITE_BATCH: usize = 50;
const REVIEW_WRITE_EVERY: Duration = Duration::from_secs(5);

/// Écrit un lot de parties analysées : annotations ajoutées (signe, commentaire, ligne du
/// moteur en variante) et analyse enregistrée. Une partie dont les coups ont changé
/// pendant l'analyse est laissée telle quelle. Renvoie le nombre de parties écrites.
fn write_reviews(open: &OpenBase, batch: &mut Vec<Analysed>, engine: &str, settings: &ReviewSettings) -> CmdResult<(u64, u64)> {
    if batch.is_empty() {
        return Ok((0, 0));
    }
    let _indexing = lock(&open.indexing);
    let mut db = lock_db(open)?;
    let mut annotations = Vec::with_capacity(batch.len());
    let mut rows = Vec::with_capacity(batch.len());
    let mut skipped = 0;
    for a in batch.drain(..) {
        let current = db.main_line(a.id).map_err(|e| e.to_string())?;
        if current.0 != a.fen || current.1 != a.line.codes {
            skipped += 1;
            continue;
        }
        let parsed = db.parsed_game(a.id).map_err(|e| e.to_string())?;
        let rv = review::review(&a.line, &a.raw);
        let notes = review::notes(&rv, &a.raw);
        annotations.push((a.id, review::annotate(parsed.moves.len(), &parsed.annotations, &notes)?));
        rows.push((a.id, stored_analysis(a.fen.as_deref(), &a.line, &a.raw, &rv, engine, settings)));
    }
    db.replace_annotations(&annotations).map_err(|e| crate::msg!("backend.cmd.saveFailed", error = e.to_string()))?;
    db.save_analyses(&rows).map_err(|e| crate::msg!("backend.cmd.analysisSaveFailed", error = e.to_string()))?;
    drop(db);
    forget_caches(open);
    Ok((rows.len() as u64, skipped))
}

/// Ajoute aux parties `ids` les annotations de leur analyse enregistrée (signe, commentaire, ligne du moteur
/// en variante), sans refaire l'analyse. Une partie sans analyse lisible ou dont les coups ont changé est laissée.
/// Renvoie le nombre de parties réécrites.
fn annotate_stored(open: &OpenBase, ids: &[u64]) -> CmdResult<u64> {
    let mut written = 0;
    for chunk in ids.chunks(REVIEW_WRITE_BATCH) {
        let _indexing = lock(&open.indexing);
        let mut db = lock_db(open)?;
        let mut annotations = Vec::with_capacity(chunk.len());
        for &id in chunk {
            let Some(stored) = db.analysis(id).map_err(|e| e.to_string())? else { continue };
            let Some((fen, codes, raw)) = review::decode(&stored.data) else { continue };
            let current = db.main_line(id).map_err(|e| e.to_string())?;
            if current.0 != fen || current.1 != codes {
                continue;
            }
            let line = MainLine::new(start_position(fen.as_deref())?, &codes)?;
            let rv = review::review(&line, &raw);
            let notes = review::notes(&rv, &raw);
            let parsed = db.parsed_game(id).map_err(|e| e.to_string())?;
            let new = review::annotate(parsed.moves.len(), &parsed.annotations, &notes)?;
            if new != parsed.annotations {
                annotations.push((id, new));
            }
        }
        if !annotations.is_empty() {
            db.replace_annotations(&annotations).map_err(|e| crate::msg!("backend.cmd.saveFailed", error = e.to_string()))?;
            written += annotations.len() as u64;
        }
        drop(db);
        forget_caches(open);
    }
    Ok(written)
}

/// Analyse les parties choisies d'une base (toute la base si `selection` est absent) avec
/// `workers` moteurs en parallèle (les `settings.threads` cœurs partagés entre eux) ; chaque partie analysée est remplacée
/// dans la base par sa version annotée, et son analyse enregistrée. Les parties déjà
/// analysées dont les coups n'ont pas changé sont sautées, sauf avec `redo`. Progression
/// par `base-review`, à la fenêtre qui le demande.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_base_review(
    app: AppHandle,
    window: Window,
    state: State<'_, AppState>,
    base: String,
    selection: Option<GameSelection>,
    settings: ReviewSettings,
    workers: u32,
    redo: bool,
) -> CmdResult<()> {
    let config = state.engines.get(&settings.engine).ok_or(crate::msg!("backend.engine.unknown"))?;
    let open = self::base(&state, &base)?;
    let (ids, plies, stored_ids) = {
        let open = Arc::clone(&open);
        tauri::async_runtime::spawn_blocking(move || -> CmdResult<(Vec<u64>, u64, Vec<u64>)> {
            let db = lock_db(&open)?;
            let ids = review_ids(&open, &db, selection.as_ref())?;
            let done = if redo { HashMap::new() } else { db.analysis_fingerprints().map_err(|e| e.to_string())? };
            let mut keep = Vec::with_capacity(ids.len());
            let mut stored = Vec::new();
            let mut plies = 0;
            for id in ids {
                let (fen, codes) = db.main_line(id).map_err(|e| e.to_string())?;
                if done.get(&id).is_some_and(|&fp| fp == review::fingerprint(fen.as_deref(), &codes)) {
                    stored.push(id);
                    continue;
                }
                plies += codes.len() as u64 + 1;
                keep.push(id);
            }
            Ok((keep, plies, stored))
        })
        .await
        .map_err(|e| crate::msg!("backend.cmd.prepInterrupted", error = e.to_string()))??
    };
    let label = window.label().to_owned();
    let cancel = start_job(&state, &label);
    // `settings.threads` : cœurs en tout, partagés entre les moteurs (jamais plus de moteurs que de parties).
    let workers = (workers.clamp(1, 64) as usize).min(ids.len().max(1));
    let settings = ReviewSettings { threads: (settings.threads / workers as u32).max(1), ..settings };
    std::thread::spawn(move || {
        let t0 = Instant::now();
        // Parties déjà analysées (coups inchangés) : leurs annotations sont ajoutées à partir de l'analyse enregistrée.
        if !stored_ids.is_empty() && annotate_stored(&open, &stored_ids).is_ok_and(|n| n > 0) {
            let _ = app.emit(BASE_CHANGED_EVENT, base.clone());
        }
        let total = ids.len() as u64;
        let queue = Arc::new(Mutex::new(std::collections::VecDeque::from(ids)));
        let plies_done = Arc::new(AtomicU64::new(0));
        let (tx, rx) = std::sync::mpsc::channel::<Result<Analysed, (u64, String)>>();
        let mut handles = Vec::new();
        for _ in 0..workers.min(total.max(1) as usize) {
            let (queue, tx, cancel, open, config, settings, plies_done) =
                (Arc::clone(&queue), tx.clone(), Arc::clone(&cancel), Arc::clone(&open), config.clone(), settings.clone(), Arc::clone(&plies_done));
            handles.push(std::thread::spawn(move || {
                let mut runner: Option<Runner> = None;
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let Some(id) = lock(&queue).pop_front() else { break };
                    let read = lock_db(&open).and_then(|db| db.main_line(id).map_err(|e| e.to_string()));
                    let result = read.and_then(|(fen, codes)| {
                        let line = MainLine::new(start_position(fen.as_deref())?, &codes)?;
                        if runner.is_none() {
                            runner = Some(engine_run(&config, &settings)?);
                        }
                        let r = runner.as_mut().expect("moteur lancé");
                        let mut seen = 0;
                        let raw = r.analyse(&line, &settings, &cancel, |raw| {
                            plies_done.fetch_add((raw.len() - seen) as u64, Ordering::Relaxed);
                            seen = raw.len();
                        });
                        match raw {
                            Ok(raw) => Ok(Analysed { id, fen, line, raw }),
                            Err(e) => {
                                // Moteur arrêté ou perdu : relancé pour la partie suivante.
                                runner = None;
                                Err(e)
                            }
                        }
                    });
                    if let Err(e) = &result
                        && e == review::CANCELLED
                    {
                        break;
                    }
                    if tx.send(result.map_err(|e| (id, e))).is_err() {
                        break;
                    }
                }
            }));
        }
        drop(tx);

        let mut ev = BaseReviewEvent { total, plies, ..Default::default() };
        let emit = |ev: &BaseReviewEvent| {
            let _ = app.emit_to(label.as_str(), BASE_REVIEW_EVENT, ev);
        };
        let mut batch = Vec::new();
        let mut last_write = Instant::now();
        let mut last_emit = Instant::now() - REVIEW_EMIT_EVERY;
        let mut errors = Vec::new();
        loop {
            let msg = rx.recv_timeout(REVIEW_EMIT_EVERY);
            let closed = matches!(msg, Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
            match msg {
                Ok(Ok(a)) => batch.push(a),
                Ok(Err((_, e))) => {
                    ev.failed += 1;
                    if errors.len() < 3 && !errors.contains(&e) {
                        errors.push(e);
                    }
                }
                Err(_) => {}
            }
            if closed || batch.len() >= REVIEW_WRITE_BATCH || (!batch.is_empty() && last_write.elapsed() >= REVIEW_WRITE_EVERY) {
                match write_reviews(&open, &mut batch, &config.name, &settings) {
                    Ok((written, skipped)) => {
                        ev.done += written;
                        ev.failed += skipped;
                        if written > 0 {
                            let _ = app.emit(BASE_CHANGED_EVENT, base.clone());
                        }
                    }
                    Err(e) => {
                        cancel.store(true, Ordering::Relaxed);
                        errors.insert(0, e);
                    }
                }
                last_write = Instant::now();
            }
            ev.plies_done = plies_done.load(Ordering::Relaxed);
            ev.elapsed_ms = t0.elapsed().as_millis() as u64;
            if closed {
                break;
            }
            if last_emit.elapsed() >= REVIEW_EMIT_EVERY {
                last_emit = Instant::now();
                emit(&ev);
            }
        }
        for h in handles {
            let _ = h.join();
        }
        ev.finished = true;
        ev.cancelled = cancel.load(Ordering::Relaxed);
        ev.error = (!errors.is_empty()).then(|| errors.join(" "));
        emit(&ev);
        end_job(&app, &label, &cancel);
    });
    Ok(())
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
            tournament_cache: Mutex::default(),
            tree_cache: Mutex::default(),
            importing: AtomicBool::new(false),
            indexing: Mutex::default(),
            notice: None,
        })
    }

    #[test]
    fn presse_papiers_ecrit_a_cote_puis_remplace() {
        let tmp = tempfile::tempdir().unwrap();
        let source = open_base(&tmp.path().join("Source"));
        let pgn: String = (0..5)
            .map(|i| format!("[Event \"T{}\"]
[White \"A\"]
[Black \"B\"]
[Result \"1-0\"]

1. e4 1-0

", i % 2))
            .collect();
        lock(&source.db).import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        let dir = tmp.path().join("Presse-papiers");
        let none = |_: u64, _: bool| {};
        // Première fois : le presse-papiers n'existe pas encore.
        write_clipboard(&source, &dir, "Presse-papiers – T0", &[0, 2, 4], &none).unwrap();
        maintenance::swap_in(&dir).unwrap();
        let clip = open_base(&dir);
        assert_eq!(lock(&clip.db).len(), 3);
        assert_eq!(lock(&clip.db).name(), "Presse-papiers – T0");
        // Presse-papiers ouvert, rempli depuis lui-même : remplacé sur place.
        write_clipboard(&clip, &dir, "Presse-papiers – T1", &[1], &none).unwrap();
        lock(&clip.db).replace_with_staging().unwrap();
        assert_eq!(lock(&clip.db).len(), 1);
        assert_eq!(lock(&clip.db).name(), "Presse-papiers – T1");
        assert!(!maintenance::staging_dir(&dir).exists());
    }

    #[test]
    fn texte_colle_sans_partie_refuse() {
        assert_eq!(games_from_text("Bonjour, voici un texte quelconque.").err().as_deref(), Some(NOTHING_TO_PASTE));
        assert_eq!(games_from_text("").err().as_deref(), Some(NOTHING_TO_PASTE));
        // Coups seuls (copiés d'une page web) ou PGN complet : acceptés.
        assert_eq!(games_from_text("1. e4 e5 2. Nf3 Nc6 *").unwrap()[0].moves.len(), 4);
        let two = "[White \"A\"]
[Black \"B\"]

1. d4 *

[White \"C\"]

1. c4 *
";
        assert_eq!(games_from_text(two).unwrap().len(), 2);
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

    #[test]
    fn print_zero_games_is_error() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("none.pdf");
        let e = print_core(0, |_| unreachable!(), None, None, None, false, "auto", out.to_str().unwrap(), |_, _, _| {}, |_| Ok(())).unwrap_err();
        assert!(e.contains("printNoGames"), "{e}");
        assert!(!out.exists());
    }

    #[test]
    fn pasted_pgn_uses_stored_review_only_when_moves_match() {
        use crate::review::{self, Eval, MainLine, RawPosition};
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let pgn = "[White \"A\"]
[Black \"B\"]

1. e4 e5 2. Nf3 Nc6 *

";
        let base = open_base(&dir.join("base"));
        lock(&base.db).import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        let parsed = crate::parser::parse_all(pgn.as_bytes()).unwrap();
        let line = MainLine::new(Default::default(), &parsed[0].moves).unwrap();
        let raw = vec![RawPosition { eval: Eval::Cp(20), depth: 1, line: vec![] }; parsed[0].moves.len() + 1];
        let rv = review::review(&line, &raw);
        let a = StoredAnalysis {
            fingerprint: review::fingerprint(None, &parsed[0].moves),
            engine: "SF".into(),
            settings: "{}".into(),
            date: 1,
            data: review::encode(None, &parsed[0].moves, &raw, &rv),
            report: "{}".into(),
        };
        let mut db = lock(&base.db);
        db.save_analyses(&[(0, a)]).unwrap();
        let used = crate::print::diagrams::review_matching(&db, 0, None, &parsed[0].moves).expect("analyse utilisée");
        assert_eq!(used.positions.len(), parsed[0].moves.len() + 1);
        assert!(crate::print::diagrams::review_matching(&db, 0, None, &parsed[0].moves[..2]).is_none());
        assert!(crate::print::diagrams::review_matching(&db, 0, Some("8/8/8/8/8/8/8/K1k5 w - - 0 1"), &parsed[0].moves).is_none());
        // T14 : partie analysée, aucun coup marqué : aucun diagramme imprimé.
        let b = crate::print::diagrams::book_for(&db, 0, i18n::Lang::Fr).unwrap();
        assert!(!b.items.iter().any(|i| matches!(i, crate::print::book::Item::Diagram { .. })));
        drop(db);
        drop(base);
        let _ = std::fs::remove_dir_all(dir.join("base"));
    }

    #[test]
    fn print_core_writes_docx_for_docx_path() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let out = dir.join("core.DOCX");
        let book = crate::print::book::Book {
            title: "t".into(),
            subtitle: "s".into(),
            running_head: "h".into(),
            notes: String::new(),
            white: String::new(),
            black: String::new(),
            opening: String::new(),
            intro: String::new(),
            items: vec![],
            result: "*".into(),
            lang: i18n::Lang::Fr,
        };
        print_core(1, |_| Ok(book.clone()), None, None, None, false, "auto", out.to_str().unwrap(), |_, _, _| {}, |_| Err("pdf".into())).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[..2], b"PK");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn print_three_games_of_copied_base() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let fixture = include_str!("print/testdata/fixture.pgn");
        let short = "[Event \"E\"]
[White \"A\"]
[Black \"B\"]
[Result \"1-0\"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 1-0

";
        let base = open_base(&dir.join("base"));
        lock(&base.db).import_pgn(format!("{fixture}

{short}{short}").as_bytes(), |_| {}).unwrap();
        let ids: Vec<u64> = lock_db(&base).unwrap().records().map(|(id, _)| id as u64).take(3).collect();
        assert_eq!(ids.len(), 3);
        let out = dir.join("three.pdf");
        let events = std::cell::RefCell::new(Vec::new());
        let html_seen = std::cell::RefCell::new(String::new());
        print_core(
            ids.len(),
            |i| {
                let db = lock_db(&base)?;
                crate::print::diagrams::book_for(&db, ids[i], i18n::ui())
            },
            Some("Trois parties"),
            Some("Essai"),
            None,
            false,
            "auto",
            out.to_str().unwrap(),
            |d, t, f| events.borrow_mut().push((d, t, f)),
            |html| {
                *html_seen.borrow_mut() = html.to_owned();
                Ok(())
            },
        )
        .unwrap();
        // Le PDF lui-même (WebView2) ne se teste qu'avec une application.
        assert!(html_seen.borrow().contains("<html") && html_seen.borrow().contains("Trois parties"));
        assert_eq!(events.borrow().last(), Some(&(3, 3, false)));
        drop(base);
        let _ = std::fs::remove_dir_all(dir.join("base"));
    }
}
