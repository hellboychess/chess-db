//! Import en ligne, partie commune : un travail par base (TWIC, joueur Lichess ou
//! Chess.com), annulable, qui télécharge puis importe des lots l'un après l'autre.
//!
//! Le téléchargement se fait SANS tenir la base : on peut consulter ses parties
//! pendant ce temps. Seul l'import d'un lot (quelques dixièmes de seconde) la prend,
//! comme un import de fichier PGN.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::{
    AppState, BASE_CHANGED_EVENT, CmdResult, IMPORT_BUSY, Importing, LIBRARY_CHANGED_EVENT, OpenBase, base,
    ensure_position_index, lock, lock_db,
};
use crate::online::{Cancel, FetchError, Http, Job, player, twic};

pub const ONLINE_PROGRESS_EVENT: &str = "online-progress";
pub const ONLINE_BUSY: &str = crate::msg!("backend.cmd.onlineBusy");

pub use crate::online::Stage as OnlineStage;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineProgress {
    pub base: String,
    pub stage: OnlineStage,
    /// Lot en cours (à partir de 1) et nombre de lots prévus (0 = inconnu).
    pub current: u64,
    pub total: u64,
    /// Ce qui est téléchargé (« TWIC 1671 », « 2026-11 »…).
    pub label: String,
    /// Parties déjà importées par ce travail.
    pub games: u64,
    /// Octets du lot en cours, et sa taille quand le site la donne.
    pub bytes: u64,
    pub bytes_total: Option<u64>,
    pub wait_seconds: u64,
}

/// Bilan d'un import en ligne. Un travail arrêté en route (annulation, réseau)
/// garde les lots déjà importés : `cancelled` ou `error` le dit.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineReport {
    /// Lots importés (numéros, mois, paquets de parties).
    pub lots: u64,
    pub games: u64,
    pub games_with_errors: u64,
    /// Parties déjà présentes dans la base, laissées de côté.
    pub skipped: u64,
    pub cancelled: bool,
    /// Erreur qui a arrêté le travail après au moins un lot importé.
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

/// Un import en ligne en cours dans une base. Enregistré dans `AppState::online`
/// (pour « Annuler ») de sa création à sa destruction.
pub struct OnlineJob {
    app: AppHandle,
    open: Arc<OpenBase>,
    base: String,
    http: Http,
    report: OnlineReport,
    start: Instant,
    progress: Progress,
}

/// Envoi des évènements de progression ; à part du reste du travail pour être
/// modifié pendant un téléchargement (qui emprunte le client HTTP).
struct Progress {
    app: AppHandle,
    /// Dernier état envoyé, repris par les évènements suivants.
    last: OnlineProgress,
    last_emit: Instant,
}

impl Progress {
    fn emit(&mut self, force: bool) {
        if !force && self.last_emit.elapsed() < Duration::from_millis(100) {
            return;
        }
        self.last_emit = Instant::now();
        let _ = self.app.emit(ONLINE_PROGRESS_EVENT, self.last.clone());
    }

    fn bytes(&mut self, bytes: u64, total: Option<u64>) {
        self.last.bytes = bytes;
        self.last.bytes_total = total;
        self.emit(false);
    }

    /// Attente demandée par le site ; l'étape d'avant reprend ensuite.
    fn waiting(&mut self, wait: Duration) {
        let resume = self.last.stage;
        self.last.stage = OnlineStage::Waiting;
        self.last.wait_seconds = wait.as_secs().max(1);
        self.emit(true);
        self.last.stage = resume;
        self.last.wait_seconds = 0;
    }
}

impl OnlineJob {
    /// Commence un travail dans `base` ; refusé si un autre y est déjà en cours.
    pub fn start(app: &AppHandle, state: &AppState, base_path: &str) -> CmdResult<Self> {
        let open = base(state, base_path)?;
        let cancel = Cancel::new();
        {
            let mut jobs = lock(&state.online);
            if jobs.contains_key(base_path) {
                return Err(ONLINE_BUSY.to_owned());
            }
            jobs.insert(base_path.to_owned(), cancel.clone());
        }
        let last = OnlineProgress {
            base: base_path.to_owned(),
            stage: OnlineStage::Listing,
            current: 0,
            total: 0,
            label: String::new(),
            games: 0,
            bytes: 0,
            bytes_total: None,
            wait_seconds: 0,
        };
        Ok(Self {
            app: app.clone(),
            open,
            base: base_path.to_owned(),
            http: Http::new(cancel),
            report: OnlineReport::default(),
            start: Instant::now(),
            progress: Progress { app: app.clone(), last, last_emit: Instant::now() - Duration::from_secs(1) },
        })
    }

    /// Termine le travail : index des positions des nouvelles parties (si `index`),
    /// puis bilan. `outcome` est le résultat du travail lui-même : une annulation ou une
    /// erreur après au moins un lot importé devient un bilan partiel, pas une erreur.
    pub fn finish(mut self, outcome: Result<(), String>, index: bool) -> CmdResult<OnlineReport> {
        match outcome {
            Ok(()) => {}
            Err(e) if crate::i18n::is_msg(&e, "backend.cmd.onlineCancelled") => self.report.cancelled = true,
            Err(e) if self.report.lots == 0 => return Err(e),
            Err(e) => self.report.error = Some(e),
        }
        if self.report.games > 0 {
            if index {
                self.stage(OnlineStage::Indexing, 0, 0, "");
                ensure_position_index(&self.app, &self.open, &self.base, false)?;
            }
            let _ = self.app.emit(BASE_CHANGED_EVENT, self.base.clone());
            let _ = self.app.emit(LIBRARY_CHANGED_EVENT, ());
        }
        self.report.elapsed_ms = self.start.elapsed().as_millis() as u64;
        Ok(self.report.clone())
    }
}

impl Job for OnlineJob {
    fn http(&self) -> &Http {
        &self.http
    }

    /// Change d'étape et envoie l'évènement de progression.
    fn stage(&mut self, stage: OnlineStage, current: u64, total: u64, label: &str) {
        let last = &mut self.progress.last;
        last.stage = stage;
        last.current = current;
        last.total = total;
        last.label = label.to_owned();
        last.bytes = 0;
        last.bytes_total = None;
        last.wait_seconds = 0;
        last.games = self.report.games;
        self.progress.emit(true);
    }

    /// Télécharge `url` en mémoire en tenant la barre de progression à jour.
    fn download(&mut self, url: &str, accept: Option<&str>, limit: u64) -> Result<Vec<u8>, FetchError> {
        let progress = std::cell::RefCell::new(&mut self.progress);
        self.http.get_bytes(
            url,
            accept,
            limit,
            &mut |n, total| progress.borrow_mut().bytes(n, total),
            &mut |wait| progress.borrow_mut().waiting(wait),
        )
    }

    fn source(&self, key: &str) -> Result<Option<String>, String> {
        lock_db(&self.open)?.import_source(key).map_err(|e| e.to_string())
    }

    /// Importe un lot de texte PGN d'un bloc, et note `marks` dans la base dans la même
    /// transaction. Un lot sans partie note quand même `marks` (numéro vide, par exemple).
    fn import_lot(&mut self, pgn: &[u8], marks: &[(&str, &str)]) -> Result<u64, String> {
        let (current, total, label) =
            (self.progress.last.current, self.progress.last.total, self.progress.last.label.clone());
        self.stage(OnlineStage::Importing, current, total, &label);
        let open = self.open.clone();
        let report = {
            if open.importing.swap(true, Ordering::AcqRel) {
                return Err(IMPORT_BUSY.to_owned());
            }
            let _importing = Importing(&open.importing);
            // Une construction d'index lit les fichiers que l'import agrandit : attendre sa fin.
            let _indexing = lock(&open.indexing);
            let mut db = lock(&open.db);
            db.import_pgn_marked(Cursor::new(pgn), |_| {}, marks).map_err(|e| e.to_string())?
        };
        if let Some(fatal) = &report.fatal {
            // Texte lu en mémoire : n'arrive que pour un flux vraiment illisible.
            return Err(fatal.clone());
        }
        self.report.lots += 1;
        self.report.games += report.games;
        self.report.games_with_errors += report.games_with_errors;
        if report.games > 0 {
            let _ = self.app.emit(BASE_CHANGED_EVENT, self.base.clone());
        }
        self.progress.last.games = self.report.games;
        self.progress.emit(true);
        Ok(report.games)
    }

    fn skipped(&mut self, n: u64) {
        self.report.skipped += n;
    }

    fn known_urls(&self, urls: &[&str]) -> Result<std::collections::HashSet<String>, String> {
        lock_db(&self.open)?.known_urls(urls.iter().copied()).map_err(|e| e.to_string())
    }
}

impl Drop for OnlineJob {
    fn drop(&mut self) {
        let state = self.app.state::<AppState>();
        lock(&state.online).remove(&self.base);
    }
}

/// Arrête l'import en ligne en cours dans `base` : le lot en cours de téléchargement
/// est abandonné, les lots déjà importés restent.
#[tauri::command]
pub fn cancel_online_import(state: State<'_, AppState>, base: String) {
    if let Some(cancel) = lock(&state.online).get(&base) {
        cancel.cancel();
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportSource {
    pub key: String,
    pub value: String,
}

/// Ce que les imports en ligne précédents ont noté dans la base (dernier numéro de
/// TWIC, dernière partie de chaque joueur…).
#[tauri::command]
pub async fn get_import_sources(state: State<'_, AppState>, base: String) -> CmdResult<Vec<ImportSource>> {
    let open = self::base(&state, &base)?;
    let rows = lock_db(&open)?.import_sources().map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(|(key, value)| ImportSource { key, value }).collect())
}

/// Le travail tourne-t-il encore dans `base` ? (fenêtre rouverte pendant un import).
#[tauri::command]
pub fn online_import_running(state: State<'_, AppState>, base: String) -> bool {
    lock(&state.online).contains_key(&base)
}

/// Valeur notée sous `key` dans `base` par un import précédent ; aucune pour une base
/// pas encore créée (`None` : l'import se fera dans une nouvelle base).
fn imported<T: std::str::FromStr>(state: &AppState, base: Option<&str>, key: &str) -> CmdResult<Option<T>> {
    let Some(base) = base.filter(|b| !b.is_empty()) else { return Ok(None) };
    let open = self::base(state, base)?;
    let value = lock_db(&open)?.import_source(key).map_err(|e| e.to_string())?;
    Ok(value.and_then(|v| v.parse().ok()))
}

/// Dernier numéro de The Week in Chess paru, derniers numéros avec leur date, et
/// dernier numéro déjà importé dans `base` (aucun sans base).
#[tauri::command]
pub async fn twic_info(state: State<'_, AppState>, base: Option<String>) -> CmdResult<twic::TwicInfo> {
    let last = imported(&state, base.as_deref(), twic::LAST_KEY)?;
    tauri::async_runtime::spawn_blocking(move || {
        let http = Http::new(Cancel::new());
        twic::info(&http, twic::SITE, last).map_err(|e| e.message(twic::SITE))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.importInterrupted", error = e.to_string()))?
}

/// Importe des numéros de The Week in Chess dans `base`, un lot par numéro ; l'index
/// des positions est complété à la fin (sauf `index` = false).
#[tauri::command]
pub async fn import_twic(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    range: twic::TwicRange,
    index: Option<bool>,
) -> CmdResult<OnlineReport> {
    let mut job = OnlineJob::start(&app, &state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = twic::import(&mut job, twic::SITE, range);
        job.finish(outcome, index.unwrap_or(true))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.importInterrupted", error = e.to_string()))?
}

/// Fiche d'un joueur Lichess ou Chess.com (parties par cadence, classements), avec la
/// dernière de ses parties déjà importée dans `base` (aucune sans base).
#[tauri::command]
pub async fn player_profile(
    state: State<'_, AppState>,
    base: Option<String>,
    site: player::PlayerSite,
    username: String,
) -> CmdResult<player::PlayerProfile> {
    let user = player::check_username(&username)?.to_owned();
    let last = imported(&state, base.as_deref(), &site.mark_key(&user))?;
    tauri::async_runtime::spawn_blocking(move || player::profile(&Http::new(Cancel::new()), site, &user, last))
        .await
        .map_err(|e| crate::msg!("backend.cmd.importInterrupted", error = e.to_string()))?
}

/// Importe dans `base` les parties d'un joueur Lichess ou Chess.com ; celles qui y
/// sont déjà (même adresse) sont laissées de côté.
#[tauri::command]
pub async fn import_player(
    app: AppHandle,
    state: State<'_, AppState>,
    base: String,
    options: player::PlayerImport,
    index: Option<bool>,
) -> CmdResult<OnlineReport> {
    player::check_username(&options.username)?;
    let mut job = OnlineJob::start(&app, &state, &base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = player::import(&mut job, &options);
        job.finish(outcome, index.unwrap_or(true))
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.importInterrupted", error = e.to_string()))?
}
