//! Stockage basique d'une base de parties (un dossier) :
//!
//! - `index.bin`   : un [`IndexRecord`] de 48 octets par partie (accès direct par numéro).
//! - `games.bin`   : les coups de la ligne principale, 1 octet par demi-coup, concaténés.
//! - `extras.bin`  : par partie, une entrée `varint longueur` + contenu : tags
//!   supplémentaires (`varint n`, puis n couples `varint nom, varint valeur`, ids des
//!   tables `tag_names` / `tag_values`) suivis du flux d'annotations
//!   ([`parser::annot`]). Une partie sans rien de plus tient en 1 octet.
//! - `meta.sqlite` : noms (joueurs, tournois, lieux, tags), FEN de départ, métadonnées.
//!
//! Les deux fichiers binaires sont lus via `memmap2`. L'import écrit en append ;
//! le nombre de parties validé n'est enregistré dans SQLite qu'après écriture et
//! synchronisation des fichiers binaires. À l'ouverture, tout octet au-delà de ce
//! nombre (import interrompu) est tronqué : la base reste cohérente.
//!
//! Enregistrer une partie modifiée ([`Database::save_pgn`]) écrit sa nouvelle version
//! à la fin de `games.bin` et `extras.bin`, puis réécrit son enregistrement de 48 octets
//! sur place : son numéro ne change pas, l'ancienne version devient de la place perdue
//! (récupérée au compactage). Les longueurs utiles des deux fichiers sont donc notées
//! dans SQLite (`games_len`, `extras_len`) : la dernière partie n'est plus forcément
//! la dernière écrite.

pub mod analyses;
pub mod cadence;
pub mod duplicates;
pub mod explorer;
pub mod interner;
pub mod maintenance;
pub mod openings;
pub mod players;
pub mod positions;
pub mod query;
pub mod record;
pub mod report;
pub mod tournaments;
pub mod verify;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use memmap2::Mmap;
use pgn_reader::Reader;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Serialize;

use crate::parser::annot::{self, read_varint, write_varint};
use cadence::Cadence;
use crate::parser::tree::{self, MoveNode};
use crate::parser::{self, GameVisitor, ParsedGame, fields};
use interner::{Interner, TagValues};
use positions::{BuildInput, BuildReport, Hit, OpeningsIndex, PositionDelta, PositionIndex};
pub use record::{FLAG_DELETED, FLAG_HAS_FEN, FLAG_PARSE_ERROR, IndexRecord, RECORD_SIZE};

/// Version du format des fichiers. Une base d'une autre version est refusée
/// ([`DbError::OldFormat`]) : il faut la réimporter.
pub const FORMAT_VERSION: &str = "2";
const PROGRESS_EVERY: u64 = 4096;
const MAX_ERROR_SAMPLES: usize = 50;

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
-- Le journal est ramené à 64 Mo au plus après chaque remise à zéro (un import en une
-- transaction le fait grossir de centaines de Mo) ; voir aussi `checkpoint`.
PRAGMA journal_size_limit = 67108864;
CREATE TABLE IF NOT EXISTS meta     (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS players  (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS events   (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS sites    (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS game_fen (game_id INTEGER PRIMARY KEY, fen TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS tag_names  (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS tag_values (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
-- Une ligne par partie enregistrée ou ajoutée en petit nombre (coller) : la version du
-- contenu qu'elle a produite. Ces parties sont rejouées en mémoire (voir PositionDelta).
CREATE TABLE IF NOT EXISTS edits (version INTEGER PRIMARY KEY, game_id INTEGER NOT NULL);
-- Une ligne par suppression (ou rétablissement) de parties, ou par lot d'annotations
-- remplacées (analyse) : sa version et le nombre de parties. Les coups ne changent pas : rien à rejouer pour l'index des positions.
CREATE TABLE IF NOT EXISTS deletions (version INTEGER PRIMARY KEY, games INTEGER NOT NULL);
-- Analyse d'une partie par un moteur (étape 25) : empreinte de la ligne principale
-- analysée, moteur, réglages (JSON), date (secondes depuis 1970), positions évaluées
-- (format de review::encode) et bilan (JSON).
CREATE TABLE IF NOT EXISTS analyses (game_id INTEGER PRIMARY KEY, fingerprint INTEGER NOT NULL, engine TEXT NOT NULL,
    settings TEXT NOT NULL, date INTEGER NOT NULL, data BLOB NOT NULL, report TEXT NOT NULL);
-- Import en ligne : ce qui a déjà été importé dans la base (dernier numéro de TWIC,
-- dernière partie d'un joueur Lichess ou Chess.com…), écrit dans la MÊME transaction
-- que les parties (voir Database::import_pgn_marked).
CREATE TABLE IF NOT EXISTS import_sources (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// Au-delà de ce nombre de parties rejouées en mémoire, des parties ajoutées par lot
/// (coller) rendent l'index des positions périmé, comme un import : il est reconstruit
/// au lieu d'alourdir chaque ouverture de la base.
pub const MAX_TRACKED_GAMES: usize = 2000;

#[derive(Debug)]
pub enum DbError {
    Io(io::Error),
    Sqlite(rusqlite::Error),
    /// Détail technique de la corruption, déjà un message (voir `crate::msg!`).
    Corrupt(String),
    NotFound(u64),
    OldFormat(String),
    /// Partie refusée à l'enregistrement (PGN illisible, coup illégal…) : message.
    Invalid(String),
}

// Messages affichés par l'interface : clés `backend.db.*` (voir i18n.rs).
impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            DbError::Io(e) => crate::msg!("backend.db.io", error = e.to_string()),
            DbError::Sqlite(e) => crate::msg!("backend.db.sqlite", error = e.to_string()),
            DbError::Corrupt(detail) => crate::msg!("backend.db.corrupt", detail = detail),
            DbError::NotFound(id) => crate::msg!("backend.db.notFound", id = *id),
            DbError::OldFormat(v) => crate::msg!("backend.db.oldFormat", format = v, version = FORMAT_VERSION),
            DbError::Invalid(message) => message.clone(),
        })
    }
}

impl std::error::Error for DbError {}

impl From<io::Error> for DbError {
    fn from(e: io::Error) -> Self {
        DbError::Io(e)
    }
}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        DbError::Sqlite(e)
    }
}

pub type Result<T> = std::result::Result<T, DbError>;

/// En-tête d'une partie, noms résolus — ce que la liste de parties affichera.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameHeader {
    pub id: u64,
    pub white: String,
    pub black: String,
    pub white_elo: u16,
    pub black_elo: u16,
    pub event: String,
    pub site: String,
    pub date: String,
    pub round: String,
    pub result: String,
    /// Code ECO du tag, sinon déduit de la position (voir `eco_deduced`).
    pub eco: String,
    /// Le code ECO ne vient pas du PGN : il est déduit des coups.
    pub eco_deduced: bool,
    /// Nom de l'ouverture reconnue par position : nom lichess d'origine, en anglais ;
    /// l'interface le traduit (commande `get_opening_names`). Vide si aucune ligne reconnue.
    pub opening: String,
    pub plycount: u16,
    pub has_error: bool,
    /// Colonne VCS : symboles (1), variantes (2), commentaires (4) ; voir [`annot::summary`].
    pub annotations: u8,
    /// Partie supprimée (barrée dans la liste, retirée au compactage).
    pub deleted: bool,
    /// Cadence, déduite du tag `TimeControl` ou du nom du tournoi (voir [`cadence`]).
    pub cadence: Cadence,
}

/// Partie complète : en-tête, position de départ et coups rejoués.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub header: GameHeader,
    /// Tag `FEN` du PGN, si la partie ne part pas de la position initiale.
    pub fen: Option<String>,
    /// Position de départ, toujours renseignée (initiale ou tag `FEN`).
    pub start_fen: String,
    /// Arbre des coups : nœud 0 = position de départ, premier enfant = suite de
    /// la ligne, enfants suivants = variantes (voir [`parser::tree`]).
    pub nodes: Vec<MoveNode>,
    /// Tags supplémentaires du PGN (Annotator, TimeControl…), dans leur ordre.
    pub tags: Vec<(String, String)>,
}

impl Game {
    /// Partie lue dans un PGN (coller dans une fenêtre Partie), hors de toute base :
    /// numéro 0, ouverture non reconnue. Erreur si sa position de départ est invalide.
    pub fn from_parsed(p: &ParsedGame) -> Result<Game> {
        let invalid = |e: String| DbError::Invalid(crate::msg!("backend.db.unreadableGame", error = e));
        let start = match &p.fen {
            Some(f) => parser::position_from_fen(f).map_err(invalid)?,
            None => Default::default(),
        };
        let nodes = tree::build(start, &p.moves, &p.annotations).map_err(invalid)?;
        let header = GameHeader {
            id: 0,
            white: p.white.clone(),
            black: p.black.clone(),
            white_elo: p.white_elo,
            black_elo: p.black_elo,
            event: p.event.clone(),
            site: p.site.clone(),
            date: fields::format_date(p.date),
            round: fields::format_round(p.round),
            result: p.result.as_str().to_owned(),
            eco: fields::format_eco(p.eco),
            eco_deduced: false,
            opening: String::new(),
            plycount: p.moves.len() as u16,
            has_error: p.error.is_some(),
            annotations: annot::summary(&p.annotations),
            deleted: false,
            cadence: cadence::classify(p.tags.iter().find(|(k, _)| k == "TimeControl").map(|(_, v)| v.as_str()), &p.event),
        };
        let start_fen = nodes[0].fen.clone();
        Ok(Game { header, fen: p.fen.clone(), start_fen, nodes, tags: p.tags.clone() })
    }

    /// Ligne principale en notation SAN.
    pub fn sans(&self) -> Vec<&str> {
        let mut out = Vec::new();
        let mut n = 0usize;
        while let Some(&c) = self.nodes[n].children.first() {
            n = c as usize;
            out.push(self.nodes[n].san.as_str());
        }
        out
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub games: u64,
    pub games_with_errors: u64,
    pub bytes_read: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportIssue {
    pub game_id: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub games: u64,
    pub games_with_errors: u64,
    /// Parties dont une variante contenait un coup illégal (fin de variante abandonnée).
    pub games_with_variation_errors: u64,
    pub error_samples: Vec<ImportIssue>,
    pub plies: u64,
    pub new_players: usize,
    pub new_events: usize,
    pub new_sites: usize,
    pub bytes_read: u64,
    pub elapsed_ms: u64,
    /// Erreur irrécupérable du lecteur PGN : l'import s'est arrêté là, les parties
    /// précédentes sont conservées.
    pub fatal: Option<String>,
}

pub struct Database {
    dir: PathBuf,
    conn: Connection,
    players: Interner,
    events: Interner,
    sites: Interner,
    tag_names: Interner,
    /// Valeurs des tags, lues dans SQLite à la demande (voir [`TagValues`]).
    tag_values: TagValues,
    count: u64,
    games_len: u64,
    extras_len: u64,
    index_map: Option<Mmap>,
    games_map: Option<Mmap>,
    extras_map: Option<Mmap>,
    /// Tampon de version du contenu (`meta.content_version`) : augmenté à chaque
    /// modification des parties (import ; plus tard édition, suppression). L'index des
    /// positions note la version qu'il couvre : une autre version le rend périmé, même
    /// si le nombre de parties n'a pas changé.
    content_version: u64,
    /// Index des positions et ouvertures reconnues, s'ils couvrent toutes les parties.
    positions: Option<PositionIndex>,
    openings: Option<OpeningsIndex>,
    /// Parties enregistrées depuis la construction de l'index, rejouées en mémoire.
    delta: PositionDelta,
    /// Connexions SQLite en lecture des threads d'export ([`Self::export_pgns`]), ouvertes
    /// au premier export et fermées avec les fichiers de la base.
    readers: Mutex<Vec<Connection>>,
}

impl Database {
    /// Ouvre (ou crée) la base contenue dans le dossier `dir`.
    pub fn open(dir: impl AsRef<Path>) -> Result<Database> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let conn = connect(&dir)?;
        let mut db = Database {
            dir,
            conn,
            players: Interner::default(),
            events: Interner::default(),
            sites: Interner::default(),
            tag_names: Interner::default(),
            tag_values: TagValues::default(),
            count: 0,
            games_len: 0,
            extras_len: 0,
            index_map: None,
            games_map: None,
            extras_map: None,
            content_version: 0,
            positions: None,
            openings: None,
            delta: PositionDelta::default(),
            readers: Mutex::new(Vec::new()),
        };
        db.reload()?;
        Ok(db)
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.bin")
    }

    fn games_path(&self) -> PathBuf {
        self.dir.join("games.bin")
    }

    fn extras_path(&self) -> PathBuf {
        self.dir.join("extras.bin")
    }

    /// Recharge l'état depuis le disque et tronque les octets non validés.
    fn reload(&mut self) -> Result<()> {
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;
        self.count = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'game_count'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|v| v.parse::<u64>())
            .transpose()
            .map_err(|e| DbError::Corrupt(format!("game_count : {e}")))?
            .unwrap_or(0);
        self.content_version = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'content_version'", [], |r| r.get::<_, String>(0))
            .optional()?
            .map(|v| v.parse::<u64>())
            .transpose()
            .map_err(|e| DbError::Corrupt(format!("content_version : {e}")))?
            .unwrap_or(0);
        self.players = load_interner(&self.conn, "players")?;
        self.events = load_interner(&self.conn, "events")?;
        self.sites = load_interner(&self.conn, "sites")?;
        self.tag_names = load_interner(&self.conn, "tag_names")?;
        // Pas les valeurs des tags : une par partie dans les bases de ChessBase (`GameId`).
        let max: Option<u32> = self.conn.query_row("SELECT MAX(id) FROM tag_values", [], |r| r.get(0))?;
        self.tag_values = TagValues::new(max.unwrap_or(0));

        let mut index = open_rw(&self.index_path())?;
        let index_len = self.count * RECORD_SIZE as u64;
        truncate_to(&index, index_len, "index.bin")?;
        let mut extras = open_rw(&self.extras_path())?;
        (self.games_len, self.extras_len) =
            match (meta_u64(&self.conn, "games_len")?, meta_u64(&self.conn, "extras_len")?) {
                (Some(g), Some(e)) => (g, e),
                // Base d'avant l'enregistrement des parties : les fichiers s'arrêtent à la dernière.
                _ if self.count > 0 => {
                    let mut buf = [0u8; RECORD_SIZE];
                    index.seek(SeekFrom::Start(index_len - RECORD_SIZE as u64))?;
                    index.read_exact(&mut buf)?;
                    let last = IndexRecord::from_bytes(&buf);
                    (last.moves_end(), entry_end(&mut extras, last.extras)?)
                }
                _ => (0, 0),
            };
        truncate_to(&open_rw(&self.games_path())?, self.games_len, "games.bin")?;
        truncate_to(&extras, self.extras_len, "extras.bin")?;
        self.remap()
    }

    fn remap(&mut self) -> Result<()> {
        self.index_map = map_file(&self.index_path(), self.count * RECORD_SIZE as u64)?;
        self.games_map = map_file(&self.games_path(), self.games_len)?;
        self.extras_map = map_file(&self.extras_path(), self.extras_len)?;
        self.load_indexes();
        Ok(())
    }

    /// Projette l'index des positions et les ouvertures s'ils couvrent le contenu actuel,
    /// aux parties enregistrées près : celles-ci sont rejouées en mémoire ([`PositionDelta`]).
    /// Après un import, l'index est périmé (il faut le reconstruire).
    fn load_indexes(&mut self) {
        self.positions = None;
        self.openings = None;
        self.delta = PositionDelta::default();
        let Some(index) = PositionIndex::open_any(&self.dir) else { return };
        let (games, version) = (index.games(), index.version());
        if games > self.count || version > self.content_version {
            return;
        }
        let Ok(edited) = self.edits_since(version) else { return };
        let Ok(deletions) = self.deletions_since(version) else { return };
        // Chaque changement depuis la construction doit être un enregistrement ou une
        // suppression notés (un import n'en note aucun : l'index est alors périmé).
        if edited.len() as u64 + deletions != self.content_version - version {
            return;
        }
        let edited: HashSet<u32> = edited.into_iter().collect();
        if (games..self.count).any(|id| !edited.contains(&(id as u32))) {
            return;
        }
        // Construites avec l'index des positions : elles ne valent que s'il est utilisable.
        let Some(openings) = OpeningsIndex::open(&self.dir, games) else { return };
        let mut delta = PositionDelta::default();
        for &id in &edited {
            let Some(rec) = self.record(id as u64) else { continue };
            let has_fen = rec.flags & FLAG_HAS_FEN != 0;
            let start = if has_fen {
                self.fen(id as u64).ok().flatten().and_then(|f| parser::position_from_fen(&f).ok())
            } else {
                Some(Default::default())
            };
            delta.add_game(id, start, has_fen, self.raw_moves(&rec).unwrap_or(&[]), index.depth());
        }
        self.positions = Some(index);
        self.openings = Some(openings);
        self.delta = delta;
    }

    /// Parties enregistrées ou supprimées après la version `version` (une par version).
    fn edits_since(&self, version: u64) -> Result<Vec<u32>> {
        let mut stmt = self.conn.prepare("SELECT game_id FROM edits WHERE version > ?1")?;
        let rows = stmt.query_map([version as i64], |r| r.get::<_, u32>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Suppressions (ou rétablissements) notées après la version `version`.
    fn deletions_since(&self, version: u64) -> Result<u64> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM deletions WHERE version > ?1", [version as i64], |r| r.get(0))?;
        Ok(n as u64)
    }

    /// Parties enregistrées depuis la construction de l'index des positions.
    pub fn edited_since_index(&self) -> &PositionDelta {
        &self.delta
    }

    /// Tampon de version du contenu (voir le champ `content_version`).
    pub fn content_version(&self) -> u64 {
        self.content_version
    }

    /// Importe un flux PGN à la suite des parties existantes.
    /// `on_progress` est appelé toutes les 4096 parties et à la fin.
    pub fn import_pgn<R: Read>(
        &mut self,
        src: R,
        on_progress: impl FnMut(&ImportProgress),
    ) -> Result<ImportReport> {
        self.import_pgn_marked(src, on_progress, &[])
    }

    /// Comme [`Self::import_pgn`], et note `marks` (clé, valeur) dans la table
    /// `import_sources` dans la même transaction que les parties : après une coupure,
    /// ce qui est noté correspond exactement aux parties présentes. Rien n'est noté
    /// si la lecture du flux a échoué en route (`ImportReport::fatal`).
    pub fn import_pgn_marked<R: Read>(
        &mut self,
        src: R,
        on_progress: impl FnMut(&ImportProgress),
        marks: &[(&str, &str)],
    ) -> Result<ImportReport> {
        let result = self.import_inner(src, on_progress, marks);
        if result.is_err() {
            // Annule l'état en mémoire ; les octets écrits seront tronqués.
            let _ = self.reload();
        }
        result
    }

    fn import_inner<R: Read>(
        &mut self,
        src: R,
        mut on_progress: impl FnMut(&ImportProgress),
        marks: &[(&str, &str)],
    ) -> Result<ImportReport> {
        let start = Instant::now();
        // Libère les projections mémoire avant d'agrandir les fichiers (requis sous Windows).
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;

        let bytes_read = Rc::new(Cell::new(0u64));
        let src = CountingReader { inner: src, count: bytes_read.clone() };
        let mut index_w = BufWriter::with_capacity(1 << 20, open_append(&self.index_path())?);
        let mut games_w = BufWriter::with_capacity(1 << 20, open_append(&self.games_path())?);
        let mut extras_w = BufWriter::with_capacity(1 << 20, open_append(&self.extras_path())?);
        let mut entry = Vec::with_capacity(4096);
        let first_id = self.count;
        let (players0, events0, sites0) = (self.players.len(), self.events.len(), self.sites.len());

        let mut plies = 0u64;
        let mut with_errors = 0u64;
        let mut with_variation_errors = 0u64;
        let mut samples = Vec::new();
        let mut fatal = None;

        let mut fens = Vec::new();
        let mut reader = Reader::new(src);
        let mut visitor = GameVisitor;
        loop {
            let game = match reader.read_game(&mut visitor) {
                Ok(Some(g)) => g,
                Ok(None) => break,
                Err(e) => {
                    fatal = Some(crate::msg!("backend.db.pgnReadInterrupted", count = self.count - first_id, error = e.to_string()));
                    break;
                }
            };
            let id = self.count;
            let mut flags = 0;
            if let Some(msg) = &game.error {
                flags |= FLAG_PARSE_ERROR;
                with_errors += 1;
                if samples.len() < MAX_ERROR_SAMPLES {
                    samples.push(ImportIssue { game_id: id, message: msg.clone() });
                }
            }
            if game.variation_error.is_some() {
                with_variation_errors += 1;
            }
            let plycount = game.moves.len() as u16; // borné par parser::MAX_PLIES
            let rec = self.stage(&game, flags, &mut entry)?;
            if let Some(fen) = game.fen {
                fens.push((id, fen));
            }

            games_w.write_all(&game.moves)?;
            extras_w.write_all(&entry)?;
            index_w.write_all(&rec.to_bytes())?;
            self.count += 1;
            self.games_len += plycount as u64;
            self.extras_len += entry.len() as u64;
            plies += plycount as u64;

            if (self.count - first_id).is_multiple_of(PROGRESS_EVERY) {
                on_progress(&ImportProgress {
                    games: self.count - first_id,
                    games_with_errors: with_errors,
                    bytes_read: bytes_read.get(),
                    elapsed_ms: start.elapsed().as_millis() as u64,
                });
            }
        }

        // Les fichiers binaires sont durables AVANT que le nouveau compte soit validé.
        games_w.flush()?;
        games_w.get_ref().sync_data()?;
        extras_w.flush()?;
        extras_w.get_ref().sync_data()?;
        index_w.flush()?;
        index_w.get_ref().sync_data()?;
        drop((games_w, extras_w, index_w));

        let version = if self.count > first_id { self.content_version + 1 } else { self.content_version };
        let tx = self.conn.transaction()?;
        persist_names(&tx, [&self.players, &self.events, &self.sites, &self.tag_names], &self.tag_values)?;
        {
            let mut fen_stmt = tx.prepare("INSERT OR REPLACE INTO game_fen(game_id, fen) VALUES (?1, ?2)")?;
            for (id, fen) in &fens {
                fen_stmt.execute(params![*id as i64, fen])?;
            }
        }
        set_meta(&tx, "game_count", self.count)?;
        set_meta(&tx, "content_version", version)?;
        set_meta(&tx, "games_len", self.games_len)?;
        set_meta(&tx, "extras_len", self.extras_len)?;
        if fatal.is_none() {
            let mut mark_stmt = tx.prepare(
                "INSERT INTO import_sources(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (key, value) in marks {
                mark_stmt.execute(params![key, value])?;
            }
        }
        tx.commit()?;
        self.content_version = version;
        self.mark_names_persisted();
        checkpoint(&self.conn);
        self.remap()?;

        let elapsed_ms = start.elapsed().as_millis() as u64;
        let games = self.count - first_id;
        on_progress(&ImportProgress {
            games,
            games_with_errors: with_errors,
            bytes_read: bytes_read.get(),
            elapsed_ms,
        });
        Ok(ImportReport {
            games,
            games_with_errors: with_errors,
            games_with_variation_errors: with_variation_errors,
            error_samples: samples,
            plies,
            new_players: self.players.len() - players0,
            new_events: self.events.len() - events0,
            new_sites: self.sites.len() - sites0,
            bytes_read: bytes_read.get(),
            elapsed_ms,
            fatal,
        })
    }

    /// Ce qui a été noté par l'import en ligne (voir [`Self::import_pgn_marked`]), trié par clé.
    pub fn import_sources(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM import_sources ORDER BY key")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Parmi `urls`, celles qu'une partie de la base porte déjà comme lieu (Site, ex.
    /// `https://lichess.org/abcd1234`) ou comme valeur d'un autre tag (Link de
    /// Chess.com) : l'import en ligne laisse ces parties de côté. Une partie supprimée
    /// mais pas encore retirée par un compactage compte aussi.
    pub fn known_urls<'a>(&self, urls: impl IntoIterator<Item = &'a str>) -> Result<HashSet<String>> {
        let mut site = self.conn.prepare("SELECT 1 FROM sites WHERE name = ?1")?;
        let mut tag = self.conn.prepare("SELECT 1 FROM tag_values WHERE name = ?1")?;
        let mut known = HashSet::new();
        for url in urls {
            if site.exists([url])? || tag.exists([url])? {
                known.insert(url.to_owned());
            }
        }
        Ok(known)
    }

    /// Valeur notée sous `key` par l'import en ligne.
    pub fn import_source(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM import_sources WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    /// Force la version enregistrée (tests de migration uniquement).
    #[doc(hidden)]
    pub fn set_format_version_for_tests(&self, version: &str) {
        self.conn.execute("UPDATE meta SET value = ?1 WHERE key = 'format_version'", [version]).unwrap();
    }

    /// Dossier de la base.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Nom affiché de la base (à défaut, celui de son dossier).
    pub fn name(&self) -> String {
        let stored: Option<String> = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'name'", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten();
        stored
            .filter(|n| !n.trim().is_empty())
            .or_else(|| self.dir.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    pub fn set_name(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta(key, value) VALUES('name', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [name],
        )?;
        Ok(())
    }

    /// Nombre de parties dans la base.
    pub fn len(&self) -> u64 {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Identifiant du joueur au nom exact `name` (sans partie : `None`).
    pub fn player_id(&self, name: &str) -> Option<u32> {
        self.players.id(name)
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Tous les enregistrements de `index.bin`, avec leur numéro de partie.
    pub fn records(&self) -> impl Iterator<Item = (u32, IndexRecord)> + '_ {
        self.index_map
            .as_deref()
            .unwrap_or(&[])
            .chunks_exact(RECORD_SIZE)
            .take(self.count as usize)
            .enumerate()
            .map(|(id, b)| (id as u32, IndexRecord::from_bytes(b)))
    }

    pub fn record(&self, id: u64) -> Option<IndexRecord> {
        self.view().record(id)
    }

    /// Octets de coups bruts d'une partie (vue directe dans `games.bin`).
    pub fn raw_moves(&self, rec: &IndexRecord) -> Result<&[u8]> {
        self.view().raw_moves(rec)
    }

    /// Fichiers projetés et noms en mémoire, partageables entre threads.
    fn view(&self) -> GameView<'_> {
        GameView {
            count: self.count,
            index: self.index_map.as_deref().unwrap_or(&[]),
            games: self.games_map.as_deref().unwrap_or(&[]),
            extras: self.extras_map.as_deref().unwrap_or(&[]),
            players: &self.players,
            events: &self.events,
            sites: &self.sites,
            tag_names: &self.tag_names,
            tag_values: &self.tag_values,
        }
    }

    fn header_from(&self, id: u64, r: &IndexRecord) -> GameHeader {
        let opening = openings::table().get(self.game_opening(id).id).map(|x| x.name.clone()).unwrap_or_default();
        let eco = self.effective_eco(id, r);
        GameHeader {
            id,
            white: self.players.name(r.white_id).to_owned(),
            black: self.players.name(r.black_id).to_owned(),
            white_elo: r.white_elo,
            black_elo: r.black_elo,
            event: self.events.name(r.event_id).to_owned(),
            site: self.sites.name(r.site_id).to_owned(),
            date: fields::format_date(r.date),
            round: fields::format_round(r.round),
            result: fields::GameResult::from_u8(r.result).as_str().to_owned(),
            eco: fields::format_eco(eco),
            eco_deduced: r.eco == 0 && eco != 0,
            opening,
            plycount: r.plycount,
            has_error: r.flags & FLAG_PARSE_ERROR != 0,
            annotations: self.annotation_flags(r),
            deleted: r.flags & FLAG_DELETED != 0,
            cadence: self.cadence(r),
        }
    }

    /// Cadence d'une partie : tag `TimeControl` (lu dans `extras.bin`), sinon nom du tournoi.
    /// Un tag illisible est ignoré.
    pub fn cadence(&self, rec: &IndexRecord) -> Cadence {
        let time_control = self.tag_names.id("TimeControl").and_then(|key| {
            let (tags, _) = self.extras(rec).ok()?;
            let (_, value) = tags.into_iter().find(|&(k, _)| k == key)?;
            self.tag_value_text(value)
        });
        cadence::classify(time_control.as_deref(), self.events.name(rec.event_id))
    }

    /// Cadences de toutes les parties (`Cadence as u8`, par numéro de partie). Une requête
    /// SQLite par valeur de `TimeControl` distincte ; sans ce tag dans la base, `extras.bin`
    /// n'est pas lu.
    pub fn cadences(&self) -> Vec<u8> {
        // Index 0 = tournoi inconnu.
        let by_event: Vec<Option<Cadence>> = std::iter::once(None)
            .chain((1..=self.events.len() as u32).map(|id| cadence::from_event(self.events.name(id))))
            .collect();
        let time_control_key = self.tag_names.id("TimeControl");
        let mut by_value: HashMap<u32, Option<Cadence>> = HashMap::new();
        let mut from_value = |value: u32| -> Option<Cadence> {
            if let Some(c) = by_value.get(&value) {
                return *c;
            }
            let c = self.tag_value_text(value).and_then(|tc| cadence::from_time_control(&tc));
            by_value.insert(value, c);
            c
        };
        let mut out = Vec::with_capacity(self.count as usize);
        for (_, r) in self.records() {
            let from_tag = time_control_key.and_then(|key| {
                let (tags, _) = self.extras(&r).ok()?;
                let (_, value) = tags.into_iter().find(|&(k, _)| k == key)?;
                from_value(value)
            });
            let c = from_tag.or_else(|| by_event.get(r.event_id as usize).copied().flatten()).unwrap_or(Cadence::Classical);
            out.push(c as u8);
        }
        out
    }

    /// Texte d'une valeur de tag (`None` si 0 ou illisible).
    fn tag_value_text(&self, value: u32) -> Option<String> {
        if value == 0 {
            return None;
        }
        if let Some(name) = self.tag_values.pending_name(value) {
            return Some(name.to_owned());
        }
        self.conn
            .prepare_cached("SELECT name FROM tag_values WHERE id = ?1")
            .ok()?
            .query_row([value], |r| r.get::<_, String>(0))
            .optional()
            .ok()?
    }

    /// Ce que contiennent les annotations d'une partie (colonne VCS), lu dans
    /// `extras.bin` sans décoder les tags. 0 si l'entrée est illisible.
    pub fn annotation_flags(&self, rec: &IndexRecord) -> u8 {
        let map = self.extras_map.as_deref().unwrap_or(&[]);
        let mut pos = rec.extras as usize;
        let Some(len) = read_varint(map, &mut pos) else { return 0 };
        let Some(entry) = map.get(pos..pos.saturating_add(len as usize)) else { return 0 };
        let mut p = 0;
        let Some(n) = read_varint(entry, &mut p) else { return 0 };
        for _ in 0..n * 2 {
            if read_varint(entry, &mut p).is_none() {
                return 0;
            }
        }
        annot::summary(&entry[p..])
    }

    /// Ouvertures reconnues d'une partie (aucune tant que l'index n'est pas construit).
    pub fn game_opening(&self, id: u64) -> openings::GameOpening {
        if let Some(o) = self.delta.opening(id as u32) {
            return o;
        }
        self.openings.as_ref().map(|o| o.get(id)).unwrap_or_default()
    }

    /// Code ECO du tag, sinon celui déduit des coups (0 si aucun).
    pub fn effective_eco(&self, id: u64, r: &IndexRecord) -> u16 {
        if r.eco != 0 { r.eco } else { openings::table().deduced_eco(self.game_opening(id)) }
    }

    /// Index des positions, s'il est construit et à jour.
    pub fn position_index(&self) -> Option<&PositionIndex> {
        self.positions.as_ref()
    }

    /// L'index des positions et les ouvertures couvrent toutes les parties.
    pub fn position_index_ready(&self) -> bool {
        self.positions.is_some() && self.openings.is_some()
    }

    /// Ce qu'il faut pour construire l'index hors du verrou de la base (voir [`positions::build`]).
    pub fn index_input(&self) -> Result<BuildInput> {
        let mut stmt = self.conn.prepare("SELECT game_id, fen FROM game_fen WHERE game_id < ?1")?;
        let fens = stmt
            .query_map([self.count as i64], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<HashMap<_, _>>>()?;
        Ok(BuildInput {
            dir: self.dir.clone(),
            games: self.count,
            version: self.content_version,
            games_len: self.games_len,
            fens,
        })
    }

    /// Met en place l'index construit par [`positions::build`] dans le dossier de la base.
    pub fn install_position_index(&mut self) -> Result<()> {
        self.positions = None;
        self.openings = None;
        positions::commit(&self.dir)?;
        self.load_indexes();
        // Les enregistrements couverts par le nouvel index ne servent plus.
        if let Some(index) = &self.positions {
            self.conn.execute("DELETE FROM edits WHERE version <= ?1", [index.version() as i64])?;
            self.conn.execute("DELETE FROM deletions WHERE version <= ?1", [index.version() as i64])?;
        }
        Ok(())
    }

    /// Supprime l'index des positions et les ouvertures reconnues (fenêtre Maintenance).
    pub fn delete_position_index(&mut self) -> Result<()> {
        self.positions = None;
        self.openings = None;
        positions::remove(&self.dir)
    }

    /// État des fichiers de l'index, à jour ou non (fenêtre Maintenance).
    pub fn index_status(&self) -> positions::IndexStatus {
        positions::status(&self.dir, self.count, self.content_version, self.position_index_ready())
    }

    /// Ce qu'il faut pour vérifier la base hors de son verrou (voir [`verify::verify`]).
    pub fn verify_input(&self) -> Result<verify::VerifyInput> {
        let index = self.index_input()?;
        Ok(verify::VerifyInput {
            index,
            names: [self.players.len() as u32, self.events.len() as u32, self.sites.len() as u32],
            index_ready: self.position_index_ready(),
            edited: self.delta.games().clone(),
        })
    }

    /// Construit l'index des positions et l'installe (tests, outils de mesure).
    pub fn build_position_index(
        &mut self,
        depth: u16,
        threads: usize,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> Result<BuildReport> {
        let input = self.index_input()?;
        let report = positions::build(&input, &self.dir, depth, threads, progress)?;
        self.install_position_index()?;
        Ok(report)
    }

    /// Parties dont la ligne principale atteint la position `fen` (transpositions
    /// comprises), croissantes. Erreur si la FEN est invalide ; `None` si l'index
    /// n'est pas construit.
    pub fn position_hits(&self, fen: &str) -> Result<Option<Vec<Hit>>> {
        let pos = parser::position_from_fen(fen).map_err(|e| DbError::Corrupt(crate::msg!("backend.db.detail.positionInvalid", error = e.to_string())))?;
        let Some(index) = &self.positions else { return Ok(None) };
        let hash = openings::hash(&pos);
        let mut hits = self.delta.apply(hash, index.lookup(hash));
        if hash == openings::hash(&Default::default()) {
            // La position initiale n'est pas notée : toutes les parties sans FEN y passent.
            let mut all: Vec<Hit> = self
                .records()
                .filter(|(_, r)| r.flags & FLAG_HAS_FEN == 0)
                .map(|(id, _)| Hit { game: id, ply: 0 })
                .collect();
            all.extend(hits);
            all.sort_unstable_by_key(|h| (h.game, h.ply));
            all.dedup_by_key(|h| h.game);
            return Ok(Some(all));
        }
        positions::verify(&mut hits, hash, |game, ply| {
            let rec = self.record(game as u64)?;
            let start = match rec.flags & FLAG_HAS_FEN {
                0 => Default::default(),
                _ => parser::position_from_fen(&self.fen(game as u64).ok()??).ok()?,
            };
            positions::hash_at(start, self.raw_moves(&rec).ok()?, ply)
        });
        Ok(Some(hits))
    }

    pub fn header(&self, id: u64) -> Option<GameHeader> {
        self.record(id).map(|r| self.header_from(id, &r))
    }

    /// En-têtes `[start, start + limit)` — base de la future pagination `get_games`.
    pub fn headers(&self, start: u64, limit: usize) -> Vec<GameHeader> {
        let end = self.count.min(start.saturating_add(limit as u64));
        (start..end).filter_map(|id| self.header(id)).collect()
    }

    /// Entrée `extras.bin` d'une partie : tags supplémentaires (ids) et flux d'annotations.
    pub fn extras(&self, rec: &IndexRecord) -> Result<Extras<'_>> {
        self.view().extras(rec)
    }

    fn tag_strings(&self, tags: &[(u32, u32)]) -> Result<Vec<(String, String)>> {
        self.view().tag_strings(&self.conn, tags, &mut ValueCache::new())
    }

    pub fn fen(&self, id: u64) -> Result<Option<String>> {
        game_fen(&self.conn, id)
    }

    /// Partie complète avec ses coups en notation SAN.
    pub fn game(&self, id: u64) -> Result<Game> {
        let rec = self.record(id).ok_or(DbError::NotFound(id))?;
        let fen = if rec.flags & FLAG_HAS_FEN != 0 { self.fen(id)? } else { None };
        let corrupt = |e: String| DbError::Corrupt(crate::msg!("backend.db.detail.gameError", id = id, error = e.to_string()));
        let start = match &fen {
            Some(f) => parser::position_from_fen(f).map_err(corrupt)?,
            None => Default::default(),
        };
        let (tags, annotations) = self.extras(&rec)?;
        let nodes = tree::build(start, self.raw_moves(&rec)?, annotations).map_err(corrupt)?;
        let start_fen = nodes[0].fen.clone();
        let tags = self.tag_strings(&tags)?;
        Ok(Game { header: self.header_from(id, &rec), fen, start_fen, nodes, tags })
    }

    /// Enregistre une partie donnée en PGN (une seule) : remplace la partie `target`, qui
    /// garde son numéro, ou l'ajoute à la fin de la base (`None`). Renvoie son numéro.
    /// Une partie supprimée le reste. Sûreté : les nouveaux octets sont écrits et
    /// synchronisés avant que l'enregistrement d'index ne pointe vers eux ; une coupure
    /// laisse l'ancienne version intacte.
    pub fn save_pgn(&mut self, target: Option<u64>, pgn: &str) -> Result<u64> {
        let mut games = parser::parse_all(pgn.as_bytes())?;
        if games.len() != 1 {
            return Err(DbError::Invalid(crate::msg!("backend.db.oneGameExpected", count = games.len())));
        }
        let game = games.pop().expect("une partie");
        if let Some(e) = game.error.as_ref().or(game.variation_error.as_ref()) {
            return Err(DbError::Invalid(crate::msg!("backend.db.unreadableGame", error = e.to_string())));
        }
        if let Some(id) = target
            && id >= self.count
        {
            return Err(DbError::NotFound(id));
        }
        let result = self.save_inner(target, &game);
        if result.is_err() {
            // Annule l'état en mémoire ; les octets écrits au-delà des longueurs validées
            // seront tronqués.
            let _ = self.reload();
        }
        result
    }

    fn save_inner(&mut self, target: Option<u64>, game: &ParsedGame) -> Result<u64> {
        let id = target.unwrap_or(self.count);
        let kept = target.and_then(|t| self.record(t)).map_or(0, |r| r.flags & FLAG_DELETED);
        // Libère les projections mémoire avant d'écrire (requis sous Windows).
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;

        let mut entry = Vec::new();
        let rec = self.stage(game, kept, &mut entry)?;

        // 1. Coups, tags et annotations à la suite des octets utiles, synchronisés.
        write_at(&self.games_path(), self.games_len, &game.moves)?;
        write_at(&self.extras_path(), self.extras_len, &entry)?;
        let games_len = self.games_len + game.moves.len() as u64;
        let extras_len = self.extras_len + entry.len() as u64;
        let version = self.content_version + 1;
        let count = self.count.max(id + 1);

        // 2. Noms, FEN, longueurs et version dans SQLite. Une partie ajoutée a son
        //    enregistrement écrit avant (le compte validé la rend visible) ; une partie
        //    remplacée, après (jusque-là, l'ancienne version reste en place).
        let record_at = id * RECORD_SIZE as u64;
        if target.is_none() {
            write_at(&self.index_path(), record_at, &rec.to_bytes())?;
        }
        let tx = self.conn.transaction()?;
        persist_names(&tx, [&self.players, &self.events, &self.sites, &self.tag_names], &self.tag_values)?;
        match &game.fen {
            Some(f) => tx.execute(
                "INSERT INTO game_fen(game_id, fen) VALUES (?1, ?2)
                 ON CONFLICT(game_id) DO UPDATE SET fen = excluded.fen",
                params![id as i64, f],
            )?,
            None => tx.execute("DELETE FROM game_fen WHERE game_id = ?1", [id as i64])?,
        };
        tx.execute("INSERT INTO edits(version, game_id) VALUES (?1, ?2)", params![version as i64, id as i64])?;
        set_meta(&tx, "game_count", count)?;
        set_meta(&tx, "content_version", version)?;
        set_meta(&tx, "games_len", games_len)?;
        set_meta(&tx, "extras_len", extras_len)?;
        tx.commit()?;
        self.count = count;
        self.games_len = games_len;
        self.extras_len = extras_len;
        self.content_version = version;
        self.mark_names_persisted();
        if target.is_some() {
            write_at(&self.index_path(), record_at, &rec.to_bytes())?;
        }
        self.remap()?;
        Ok(id)
    }

    /// Index et entrée `extras.bin` d'une partie à écrire à la fin des fichiers (noms et
    /// tags enregistrés dans les tables en mémoire). `flags` : suppression, erreur ;
    /// la présence d'une FEN est ajoutée ici.
    fn stage(&mut self, game: &ParsedGame, mut flags: u8, entry: &mut Vec<u8>) -> Result<IndexRecord> {
        if game.fen.is_some() {
            flags |= FLAG_HAS_FEN;
        }
        let mut tags = Vec::with_capacity(game.tags.len());
        for (k, v) in &game.tags {
            let k = self.tag_names.intern(k);
            let conn = &self.conn;
            let v = self.tag_values.intern(v, |name| {
                conn.prepare_cached("SELECT id FROM tag_values WHERE name = ?1")?.query_row([name], |r| r.get(0)).optional()
            })?;
            if k != 0 && v != 0 {
                tags.push((k, v));
            }
        }
        extras_entry(&tags, &game.annotations, entry);
        Ok(IndexRecord {
            white_id: self.players.intern(&game.white),
            black_id: self.players.intern(&game.black),
            event_id: self.events.intern(&game.event),
            site_id: self.sites.intern(&game.site),
            date: game.date,
            offset: self.games_len,
            white_elo: game.white_elo,
            black_elo: game.black_elo,
            eco: game.eco,
            plycount: game.moves.len() as u16, // borné par parser::MAX_PLIES
            result: game.result as u8,
            flags,
            round: game.round,
            extras: self.extras_len,
        })
    }

    fn mark_names_persisted(&mut self) {
        self.players.mark_persisted();
        self.events.mark_persisted();
        self.sites.mark_persisted();
        self.tag_names.mark_persisted();
        self.tag_values.mark_persisted();
    }

    /// Partie telle que stockée, prête à être ajoutée à une autre base ([`Self::append_games`]) :
    /// noms, tags, coups, annotations et FEN, sans passer par le PGN. Une partie marquée en
    /// erreur à l'import le reste ; la marque de suppression n'est pas reprise.
    pub fn parsed_game(&self, id: u64) -> Result<ParsedGame> {
        self.parsed_game_with(id, &mut ValueCache::new())
    }

    /// Parties `ids` telles que stockées ([`Self::parsed_game`]), lues en un lot : une valeur
    /// de tag répétée (PlyCount, Annotator…) n'est lue qu'une fois dans SQLite.
    pub fn parsed_games(&self, ids: &[u64]) -> Result<Vec<ParsedGame>> {
        let mut cache = ValueCache::new();
        ids.iter().map(|&id| self.parsed_game_with(id, &mut cache)).collect()
    }

    fn parsed_game_with(&self, id: u64, cache: &mut ValueCache) -> Result<ParsedGame> {
        let rec = self.record(id).ok_or(DbError::NotFound(id))?;
        let fen = if rec.flags & FLAG_HAS_FEN != 0 { self.fen(id)? } else { None };
        let (tags, annotations) = self.extras(&rec)?;
        Ok(ParsedGame {
            white: self.players.name(rec.white_id).to_owned(),
            black: self.players.name(rec.black_id).to_owned(),
            event: self.events.name(rec.event_id).to_owned(),
            site: self.sites.name(rec.site_id).to_owned(),
            date: rec.date,
            round: rec.round,
            result: fields::GameResult::from_u8(rec.result),
            eco: rec.eco,
            white_elo: rec.white_elo,
            black_elo: rec.black_elo,
            fen,
            moves: self.raw_moves(&rec)?.to_vec(),
            tags: self.view().tag_strings(&self.conn, &tags, cache)?,
            annotations: annotations.to_vec(),
            error: (rec.flags & FLAG_PARSE_ERROR != 0).then(|| crate::msg!("backend.db.truncatedAtImport").to_owned()),
            variation_error: None,
        })
    }

    /// Ajoute des parties à la fin de la base en une seule fois : une transaction, une
    /// synchronisation des fichiers (coller des parties). Renvoie le numéro de la première.
    /// Elles gardent tags, variantes, commentaires et marque d'erreur. Si l'index des
    /// positions est à jour et que peu de parties sont à rejouer en mémoire
    /// ([`MAX_TRACKED_GAMES`]), il le reste ; sinon il devient périmé, comme après un import.
    pub fn append_games(&mut self, games: &[ParsedGame]) -> Result<u64> {
        let first = self.count;
        if games.is_empty() {
            return Ok(first);
        }
        let result = self.append_inner(games);
        if result.is_err() {
            // Annule l'état en mémoire ; les octets écrits au-delà des longueurs validées
            // seront tronqués.
            let _ = self.reload();
        }
        result.map(|_| first)
    }

    fn append_inner(&mut self, games: &[ParsedGame]) -> Result<()> {
        let track = self.position_index_ready() && self.delta.len() + games.len() <= MAX_TRACKED_GAMES;
        // Libère les projections mémoire avant d'agrandir les fichiers (requis sous Windows).
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;

        let first = self.count;
        let mut index_w = BufWriter::with_capacity(1 << 20, open_append(&self.index_path())?);
        let mut games_w = BufWriter::with_capacity(1 << 20, open_append(&self.games_path())?);
        let mut extras_w = BufWriter::with_capacity(1 << 20, open_append(&self.extras_path())?);
        let mut entry = Vec::with_capacity(4096);
        for game in games {
            let flags = if game.error.is_some() { FLAG_PARSE_ERROR } else { 0 };
            let rec = self.stage(game, flags, &mut entry)?;
            games_w.write_all(&game.moves)?;
            extras_w.write_all(&entry)?;
            index_w.write_all(&rec.to_bytes())?;
            self.count += 1;
            self.games_len += game.moves.len() as u64;
            self.extras_len += entry.len() as u64;
        }
        // Les fichiers binaires sont durables AVANT que le nouveau compte soit validé.
        for w in [&mut games_w, &mut extras_w, &mut index_w] {
            w.flush()?;
            w.get_ref().sync_data()?;
        }
        drop((games_w, extras_w, index_w));

        let tx = self.conn.transaction()?;
        persist_names(&tx, [&self.players, &self.events, &self.sites, &self.tag_names], &self.tag_values)?;
        let mut version = self.content_version;
        {
            let mut fen_stmt = tx.prepare("INSERT OR REPLACE INTO game_fen(game_id, fen) VALUES (?1, ?2)")?;
            let mut edit_stmt = tx.prepare("INSERT INTO edits(version, game_id) VALUES (?1, ?2)")?;
            for (i, game) in games.iter().enumerate() {
                let id = first + i as u64;
                if let Some(fen) = &game.fen {
                    fen_stmt.execute(params![id as i64, fen])?;
                }
                if track {
                    version += 1;
                    edit_stmt.execute(params![version as i64, id as i64])?;
                }
            }
        }
        if !track {
            // Aucune ligne notée : l'index des positions est périmé (reconstruit ensuite).
            version += 1;
        }
        set_meta(&tx, "game_count", self.count)?;
        set_meta(&tx, "content_version", version)?;
        set_meta(&tx, "games_len", self.games_len)?;
        set_meta(&tx, "extras_len", self.extras_len)?;
        tx.commit()?;
        self.content_version = version;
        self.mark_names_persisted();
        if games.len() > 1 {
            checkpoint(&self.conn);
        }
        self.remap()
    }

    /// Marque des parties comme supprimées (ou annule leur suppression). Elles restent
    /// dans la base jusqu'au compactage. Renvoie le nombre de parties changées.
    /// Une seule version du contenu pour tout le lot : rien à rejouer pour l'index des
    /// positions (les coups ne changent pas), même pour toute la base.
    pub fn set_deleted(&mut self, ids: &[u64], deleted: bool) -> Result<usize> {
        let mut changed = Vec::new();
        for &id in ids {
            let rec = self.record(id).ok_or(DbError::NotFound(id))?;
            if (rec.flags & FLAG_DELETED != 0) != deleted {
                changed.push((id, rec));
            }
        }
        changed.sort_unstable_by_key(|&(id, _)| id);
        changed.dedup_by_key(|&mut (id, _)| id);
        if changed.is_empty() {
            return Ok(0);
        }
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;
        let version = self.content_version + 1;
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO deletions(version, games) VALUES (?1, ?2)", params![version as i64, changed.len() as i64])?;
        set_meta(&tx, "content_version", version)?;
        tx.commit()?;
        self.content_version = version;
        let written = (|| -> Result<()> {
            let mut file = open_rw(&self.index_path())?;
            // Parties consécutives (tout sélectionner) : une écriture par suite.
            let mut buf = Vec::new();
            let mut i = 0;
            while i < changed.len() {
                let start = changed[i].0;
                buf.clear();
                while i < changed.len() && changed[i].0 == start + (buf.len() / RECORD_SIZE) as u64 {
                    let rec = changed[i].1;
                    buf.extend_from_slice(&IndexRecord { flags: rec.flags ^ FLAG_DELETED, ..rec }.to_bytes());
                    i += 1;
                }
                file.seek(SeekFrom::Start(start * RECORD_SIZE as u64))?;
                file.write_all(&buf)?;
            }
            file.sync_data()?;
            Ok(())
        })();
        self.remap()?;
        written.map(|_| changed.len())
    }

    /// Partie au format PGN : tags, ligne principale, variantes, commentaires et NAG.
    pub fn export_pgn(&self, id: u64) -> Result<String> {
        let mut out = String::new();
        self.view().pgn(&self.conn, id, &mut out, &mut ValueCache::new(), None)?;
        Ok(out)
    }

    /// PGN des parties `ids`, dans l'ordre, ajouté à `out` : le texte de [`Self::export_pgn`]
    /// à l'octet près, fabriqué sur tous les cœurs (chaque thread a sa connexion SQLite
    /// en lecture pour les FEN et les valeurs de tags). Erreur : la première partie
    /// illisible dans l'ordre, et la raison.
    pub fn export_pgns(&self, ids: &[u64], out: &mut String) -> std::result::Result<(), (u64, DbError)> {
        self.export_pgns_with(ids, out, false)
    }

    /// Comme [`Self::export_pgns`] ; avec `evals`, les parties dont l'analyse enregistrée
    /// porte sur leurs coups actuels reçoivent un `[%eval …]` après chaque coup principal.
    pub fn export_pgns_with(&self, ids: &[u64], out: &mut String, evals: bool) -> std::result::Result<(), (u64, DbError)> {
        /// Parties prises à la fois par un thread.
        const PART: usize = 16;
        let analysed = if evals && !ids.is_empty() {
            Some(self.analysed_among(ids).map_err(|e| (ids[0], e))?)
        } else {
            None
        };
        let analysed = analysed.as_ref();
        let view = self.view();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(ids.len() / PART);
        if threads < 2 {
            let mut cache = ValueCache::new();
            return ids.iter().try_for_each(|&id| view.pgn(&self.conn, id, out, &mut cache, analysed).map_err(|e| (id, e)));
        }
        let mut readers = self.readers.lock().unwrap_or_else(PoisonError::into_inner);
        while readers.len() < threads {
            readers.push(open_reader(&self.dir).map_err(|e| (ids[0], e))?);
        }
        let parts: Vec<&[u64]> = ids.chunks(PART).collect();
        let next = AtomicUsize::new(0);
        type Part = std::result::Result<String, (u64, DbError)>;
        let done: Vec<Vec<(usize, Part)>> = std::thread::scope(|s| {
            let workers: Vec<_> = readers[..threads]
                .iter_mut()
                .map(|conn| {
                    let (view, parts, next) = (&view, &parts, &next);
                    s.spawn(move || {
                        let mut done = Vec::new();
                        let mut cache = ValueCache::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(part) = parts.get(i) else { break };
                            let mut text = String::new();
                            let r = part.iter().try_for_each(|&id| view.pgn(conn, id, &mut text, &mut cache, analysed).map_err(|e| (id, e)));
                            let failed = r.is_err();
                            done.push((i, r.map(|_| text)));
                            if failed {
                                break;
                            }
                        }
                        done
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().expect("thread d'export")).collect()
        });
        let mut texts: Vec<Option<Part>> = (0..parts.len()).map(|_| None).collect();
        for (i, part) in done.into_iter().flatten() {
            texts[i] = Some(part);
        }
        for (i, part) in texts.into_iter().enumerate() {
            match part {
                Some(Ok(text)) => out.push_str(&text),
                Some(Err(e)) => return Err(e),
                // Tous les threads se sont arrêtés sur une erreur, rencontrée plus haut.
                None => return Err((parts[i][0], DbError::Invalid(crate::msg!("backend.db.exportInterrupted").into()))),
            }
        }
        Ok(())
    }

    /// Parties de `ids` qui ont une analyse enregistrée.
    fn analysed_among(&self, ids: &[u64]) -> Result<HashSet<u64>> {
        let (lo, hi) = ids.iter().fold((u64::MAX, 0), |(lo, hi), &id| (lo.min(id), hi.max(id)));
        let mut stmt = self.conn.prepare_cached("SELECT game_id FROM analyses WHERE game_id BETWEEN ?1 AND ?2")?;
        let rows = stmt.query_map([lo as i64, hi as i64], |r| r.get::<_, i64>(0))?;
        let found: HashSet<u64> = rows.map(|r| r.map(|id| id as u64)).collect::<rusqlite::Result<_>>()?;
        Ok(if found.len() > ids.len() { ids.iter().copied().filter(|id| found.contains(id)).collect() } else { found })
    }

    /// Ferme les connexions des threads d'export (avant de remplacer les fichiers).
    fn close_readers(&mut self) {
        self.readers.get_mut().unwrap_or_else(PoisonError::into_inner).clear();
    }
}

/// Vue d'une base partageable entre threads : fichiers projetés et noms en mémoire. Ce qui
/// vit dans SQLite (FEN, valeurs de tags) est lu par la connexion donnée à chaque appel.
struct GameView<'a> {
    count: u64,
    index: &'a [u8],
    games: &'a [u8],
    extras: &'a [u8],
    players: &'a Interner,
    events: &'a Interner,
    sites: &'a Interner,
    tag_names: &'a Interner,
    tag_values: &'a TagValues,
}

impl<'a> GameView<'a> {
    fn record(&self, id: u64) -> Option<IndexRecord> {
        if id >= self.count {
            return None;
        }
        let start = id as usize * RECORD_SIZE;
        self.index.get(start..start + RECORD_SIZE).map(IndexRecord::from_bytes)
    }

    fn raw_moves(&self, rec: &IndexRecord) -> Result<&'a [u8]> {
        if rec.plycount == 0 {
            return Ok(&[]);
        }
        self.games
            .get(rec.offset as usize..rec.moves_end() as usize)
            .ok_or_else(|| DbError::Corrupt(crate::msg!("backend.db.detail.offsetOutOfGames", offset = rec.offset)))
    }

    fn extras(&self, rec: &IndexRecord) -> Result<Extras<'a>> {
        let corrupt = || DbError::Corrupt(crate::msg!("backend.db.detail.extrasInvalid", offset = rec.extras));
        let map = self.extras;
        let mut pos = rec.extras as usize;
        let len = read_varint(map, &mut pos).ok_or_else(corrupt)? as usize;
        let entry = map.get(pos..pos.saturating_add(len)).ok_or_else(corrupt)?;
        let mut p = 0;
        let n = read_varint(entry, &mut p).ok_or_else(corrupt)?;
        let mut tags = Vec::with_capacity(n.min(64) as usize);
        for _ in 0..n {
            let k = read_varint(entry, &mut p).ok_or_else(corrupt)? as u32;
            let v = read_varint(entry, &mut p).ok_or_else(corrupt)? as u32;
            tags.push((k, v));
        }
        Ok((tags, &entry[p..]))
    }

    /// Noms et valeurs des tags supplémentaires (valeur inconnue : « ? »). Les valeurs lues
    /// dans SQLite sont gardées dans `cache`, qui ne vit que le temps d'un lot.
    fn tag_strings(&self, conn: &Connection, tags: &[(u32, u32)], cache: &mut ValueCache) -> Result<Vec<(String, String)>> {
        let mut out = Vec::with_capacity(tags.len());
        for &(k, v) in tags {
            let value = if v == 0 {
                None
            } else if let Some(name) = self.tag_values.pending_name(v) {
                Some(name.to_owned())
            } else if let Some(name) = cache.get(&v) {
                Some(name.to_string())
            } else {
                let name: Option<String> =
                    conn.prepare_cached("SELECT name FROM tag_values WHERE id = ?1")?.query_row([v], |r| r.get(0)).optional()?;
                if let Some(name) = &name {
                    cache.insert(v, name.as_str().into());
                }
                name
            };
            out.push((self.tag_names.name(k).to_owned(), value.unwrap_or_else(|| "?".to_owned())));
        }
        Ok(out)
    }

    /// Ajoute à `out` la partie `id` au format PGN (voir [`Database::export_pgn`]).
    /// `analysed` : parties dont l'analyse enregistrée donne des `[%eval …]` (si elle est à jour).
    fn pgn(&self, conn: &Connection, id: u64, out: &mut String, cache: &mut ValueCache, analysed: Option<&HashSet<u64>>) -> Result<()> {
        let rec = self.record(id).ok_or(DbError::NotFound(id))?;
        let fen = if rec.flags & FLAG_HAS_FEN != 0 { game_fen(conn, id)? } else { None };
        let (tags, annotations) = self.extras(&rec)?;
        let unknown = |s: &str| if s.is_empty() { "?".to_owned() } else { s.to_owned() };
        let result = fields::GameResult::from_u8(rec.result).as_str();

        let mut header: Vec<(String, String)> = vec![
            ("Event".into(), unknown(self.events.name(rec.event_id))),
            ("Site".into(), unknown(self.sites.name(rec.site_id))),
            ("Date".into(), fields::format_date(rec.date)),
            ("Round".into(), unknown(&fields::format_round(rec.round))),
            ("White".into(), unknown(self.players.name(rec.white_id))),
            ("Black".into(), unknown(self.players.name(rec.black_id))),
            ("Result".into(), result.to_owned()),
        ];
        // Un code ECO déduit des coups n'est pas un tag de la partie : il n'est pas écrit.
        if rec.eco != 0 {
            header.push(("ECO".into(), fields::format_eco(rec.eco)));
        }
        if rec.white_elo > 0 {
            header.push(("WhiteElo".into(), rec.white_elo.to_string()));
        }
        if rec.black_elo > 0 {
            header.push(("BlackElo".into(), rec.black_elo.to_string()));
        }
        if let Some(f) = &fen {
            header.push(("SetUp".into(), "1".into()));
            header.push(("FEN".into(), f.clone()));
        }
        header.extend(self.tag_strings(conn, &tags, cache)?);

        let start = match &fen {
            Some(f) => parser::position_from_fen(f).map_err(|e| DbError::Corrupt(crate::msg!("backend.db.detail.gameError", id = id, error = e.to_string())))?,
            None => Default::default(),
        };
        let moves = self.raw_moves(&rec)?;
        let with_evals = match analysed {
            Some(set) if set.contains(&id) => {
                let blob: Option<Vec<u8>> = conn
                    .prepare_cached("SELECT data FROM analyses WHERE game_id = ?1")?
                    .query_row([id as i64], |r| r.get(0))
                    .optional()?;
                blob.and_then(|b| crate::review::stored_evals(&b, fen.as_deref(), moves))
                    .map(|evals| crate::review::with_evals(moves.len(), annotations, &evals))
                    .transpose()
                    .map_err(|e| DbError::Corrupt(crate::msg!("backend.db.detail.gameError", id = id, error = e.to_string())))?
            }
            _ => None,
        };
        let annotations = with_evals.as_deref().unwrap_or(annotations);
        let movetext = parser::write::movetext(start, moves, annotations, result)
            .map_err(|e| DbError::Corrupt(crate::msg!("backend.db.detail.gameError", id = id, error = e.to_string())))?;

        for (k, v) in header {
            out.push_str(&format!("[{k} \"{}\"]\n", v.replace('\\', "\\\\").replace('"', "\\\"")));
        }
        out.push('\n');
        out.push_str(&movetext);
        out.push_str("\n\n");
        Ok(())
    }
}

/// Entrée `extras.bin` décodée : tags supplémentaires (ids nom, valeur) et flux d'annotations.
pub type Extras<'a> = (Vec<(u32, u32)>, &'a [u8]);

/// Valeurs de tags déjà lues dans SQLite pendant un lot (copie, export), par id.
type ValueCache = HashMap<u32, Box<str>>;

/// FEN de départ de la partie `id`, si elle en a une.
fn game_fen(conn: &Connection, id: u64) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached("SELECT fen FROM game_fen WHERE game_id = ?1")?
        .query_row([id as i64], |r| r.get(0))
        .optional()?)
}

/// Connexion en lecture seule à `meta.sqlite` du dossier `dir` (threads d'export).
fn open_reader(dir: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI;
    Ok(Connection::open_with_flags(dir.join("meta.sqlite"), flags)?)
}

/// Recopie le journal WAL dans la base et le vide (après les grosses écritures : import,
/// collage en lot, compactage). Sans effet si un lecteur l'en empêche.
fn checkpoint(conn: &Connection) {
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
}

/// Connexion à `meta.sqlite` du dossier `dir` (créé au besoin), format vérifié.
fn connect(dir: &Path) -> Result<Connection> {
    let conn = Connection::open(dir.join("meta.sqlite"))?;
    conn.execute_batch(SCHEMA)?;
    let version: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'format_version'", [], |r| r.get(0))
        .optional()?;
    match version {
        Some(v) if v != FORMAT_VERSION => return Err(DbError::OldFormat(v)),
        Some(_) => {}
        None => {
            conn.execute("INSERT INTO meta(key, value) VALUES('format_version', ?1)", [FORMAT_VERSION])?;
        }
    }
    Ok(conn)
}

fn load_interner(conn: &Connection, table: &str) -> Result<Interner> {
    let mut stmt = conn.prepare(&format!("SELECT id, name FROM {table} ORDER BY id"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Interner::load(rows).map_err(|e| DbError::Corrupt(crate::msg!("backend.db.detail.table", table = table, error = e.to_string())))
}

/// Écrit les noms ajoutés en mémoire depuis le dernier enregistrement (joueurs, tournois,
/// lieux, noms de tags), puis les valeurs de tags nouvelles.
fn persist_names(conn: &Connection, names: [&Interner; 4], values: &TagValues) -> Result<()> {
    for (table, names) in ["players", "events", "sites", "tag_names"].into_iter().zip(names) {
        let mut stmt = conn.prepare(&format!("INSERT INTO {table}(id, name) VALUES (?1, ?2)"))?;
        for (id, name) in names.pending() {
            stmt.execute(params![id, name])?;
        }
    }
    let mut stmt = conn.prepare("INSERT INTO tag_values(id, name) VALUES (?1, ?2)")?;
    for (id, name) in values.pending() {
        stmt.execute(params![id, name])?;
    }
    Ok(())
}

/// Valeur numérique de `meta`, si elle existe.
fn meta_u64(conn: &Connection, key: &str) -> Result<Option<u64>> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get::<_, String>(0))
        .optional()?
        .map(|v| v.parse::<u64>().map_err(|e| DbError::Corrupt(format!("{key} : {e}"))))
        .transpose()
}

fn set_meta(conn: &Connection, key: &str, value: u64) -> Result<()> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value.to_string()],
    )?;
    Ok(())
}

/// Entrée de `extras.bin`, longueur varint comprise : tags supplémentaires puis annotations.
fn extras_entry(tags: &[(u32, u32)], annotations: &[u8], out: &mut Vec<u8>) {
    let mut body = Vec::with_capacity(annotations.len() + 1 + tags.len() * 4);
    write_varint(&mut body, tags.len() as u64);
    for &(k, v) in tags {
        write_varint(&mut body, k as u64);
        write_varint(&mut body, v as u64);
    }
    body.extend_from_slice(annotations);
    out.clear();
    write_varint(out, body.len() as u64);
    out.extend_from_slice(&body);
}

/// Écrit `bytes` à la position `at` du fichier (créé s'il manque), puis synchronise.
fn write_at(path: &Path, at: u64, bytes: &[u8]) -> Result<()> {
    let mut file = open_rw(path)?;
    file.seek(SeekFrom::Start(at))?;
    file.write_all(bytes)?;
    file.sync_data()?;
    Ok(())
}

/// Fin de l'entrée `extras.bin` qui commence à `offset` (après sa longueur varint).
fn entry_end(file: &mut File, offset: u64) -> Result<u64> {
    let mut buf = [0u8; 10];
    file.seek(SeekFrom::Start(offset))?;
    let n = file.read(&mut buf)?;
    let mut pos = 0;
    let len = read_varint(&buf[..n], &mut pos)
        .ok_or_else(|| DbError::Corrupt(crate::msg!("backend.db.detail.extrasEntryTruncated", offset = offset)))?;
    Ok(offset + pos as u64 + len)
}

fn open_rw(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().append(true).create(true).open(path)
}

fn truncate_to(file: &File, len: u64, name: &str) -> Result<()> {
    let actual = file.metadata()?.len();
    if actual < len {
        return Err(DbError::Corrupt(crate::msg!("backend.db.detail.tooShort", name = name, actual = actual, len = len)));
    }
    if actual > len {
        file.set_len(len)?;
    }
    Ok(())
}

fn map_file(path: &Path, len: u64) -> Result<Option<Mmap>> {
    if len == 0 {
        return Ok(None);
    }
    let file = File::open(path)?;
    // SAFETY : seul ce processus modifie ces fichiers, et uniquement pendant un import,
    // qui libère les projections avant d'écrire puis les recrée ensuite.
    let map = unsafe { Mmap::map(&file)? };
    if (map.len() as u64) < len {
        return Err(DbError::Corrupt(crate::msg!("backend.db.detail.fileShort", file = path.display().to_string())));
    }
    Ok(Some(map))
}

struct CountingReader<R> {
    inner: R,
    count: Rc<Cell<u64>>,
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.count.set(self.count.get() + n as u64);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PGN_A: &[u8] = br#"[Event "Open A"]
[Site "Paris"]
[Date "2025.06.01"]
[Round "1"]
[White "Dupont, Jean"]
[Black "Martin, Paul"]
[Result "1-0"]
[WhiteElo "2210"]
[ECO "C20"]

1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0

[Event "Open A"]
[Site "Paris"]
[Date "2025.06.01"]
[Round "2"]
[White "Martin, Paul"]
[Black "Dupont, Jean"]
[Result "0-1"]

1. d4 d5 2. Kd3 0-1

[Event "Etude"]
[FEN "8/8/8/8/8/5k2/4p3/4K3 w - - 0 1"]
[SetUp "1"]
[Result "0-1"]

1. Kd2 Kf2 2. Kc2 e1=Q 0-1
"#;

    const PGN_B: &[u8] = br#"[Event "Open B"]
[White "Dupont, Jean"]
[Black "Nouveau, Joueur"]
[Result "1/2-1/2"]

1. c4 c5 1/2-1/2
"#;

    #[test]
    fn import_relecture_et_reouverture() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut db = Database::open(dir.path()).unwrap();
            let report = db.import_pgn(PGN_A, |_| {}).unwrap();
            assert_eq!(report.games, 3);
            assert_eq!(report.games_with_errors, 1);
            assert_eq!(report.error_samples[0].game_id, 1);
            assert_eq!(report.new_players, 2);
            assert_eq!(report.plies, 7 + 2 + 4); // la partie 1 est tronquée avant Kd3
            assert_eq!(report.fatal, None);
        }
        let mut db = Database::open(dir.path()).unwrap();
        assert_eq!(db.len(), 3);

        let g0 = db.game(0).unwrap();
        assert_eq!(g0.header.white, "Dupont, Jean");
        assert_eq!(g0.header.black, "Martin, Paul");
        assert_eq!(g0.header.event, "Open A");
        assert_eq!(g0.header.site, "Paris");
        assert_eq!(g0.header.date, "2025.06.01");
        assert_eq!(g0.header.round, "1");
        assert_eq!(g0.header.result, "1-0");
        assert_eq!(g0.header.white_elo, 2210);
        assert_eq!(g0.header.eco, "C20");
        assert_eq!(g0.sans(), ["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#"]);

        let g1 = db.game(1).unwrap();
        assert!(g1.header.has_error);
        assert_eq!(g1.sans(), ["d4", "d5"]);

        let g2 = db.game(2).unwrap();
        assert_eq!(g2.fen.as_deref(), Some("8/8/8/8/8/5k2/4p3/4K3 w - - 0 1"));
        assert_eq!(g2.sans(), ["Kd2", "Kf2", "Kc2", "e1=Q"]);
        assert_eq!(g2.header.white, "?");

        // Second import : les noms existants sont réutilisés.
        let report = db.import_pgn(PGN_B, |_| {}).unwrap();
        assert_eq!(report.games, 1);
        assert_eq!(report.new_players, 1);
        assert_eq!(db.player_count(), 3);
        assert_eq!(db.game(3).unwrap().sans(), ["c4", "c5"]);
        assert_eq!(db.headers(2, 10).len(), 2);
        assert!(matches!(db.game(4), Err(DbError::NotFound(4))));
    }

    #[test]
    fn tags_annotations_et_export_pgn() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        let pgn = "[Event \"Biel\"]\n[White \"Salem, AR\"]\n[Black \"Aravindh\"]\n[Result \"0-1\"]\n\
                   [Annotator \"Aravindh\"]\n[TimeControl \"40/7200\"]\n\n\
                   {[%evp 0,56] Partie décisive} 1. d4 d5 2. c4 (2. Nf3 $5 {[%cal Gf6f5]}) 2... dxc4 $14 0-1\n";
        let report = db.import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        assert_eq!((report.games, report.games_with_variation_errors), (1, 0));
        let g = db.game(0).unwrap();
        assert_eq!(g.tags, [("Annotator".to_owned(), "Aravindh".to_owned()), ("TimeControl".to_owned(), "40/7200".to_owned())]);
        let out = db.export_pgn(0).unwrap();
        assert!(out.starts_with("[Event \"Biel\"]\n[Site \"?\"]\n[Date \"????.??.??\"]\n"));
        assert!(out.contains("[Annotator \"Aravindh\"]\n[TimeControl \"40/7200\"]\n\n"));
        assert!(out.ends_with("0-1\n\n"));
        assert!(out.replace('\n', " ").contains(
            "{[%evp 0,56] Partie décisive} 1. d4 d5 2. c4 (2. Nf3 $5 {[%cal Gf6f5]}) 2... dxc4 $14 0-1"
        ));
        // Réimport de l'export : même contenu.
        db.import_pgn(out.as_bytes(), |_| {}).unwrap();
        assert_eq!(db.export_pgn(1).unwrap(), out);
    }

    #[test]
    fn tampon_de_version() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        assert_eq!(db.content_version(), 0);
        db.import_pgn(PGN_A, |_| {}).unwrap();
        assert_eq!(db.content_version(), 1);
        db.import_pgn(&b""[..], |_| {}).unwrap(); // aucune partie : pas de changement
        assert_eq!(db.content_version(), 1);
        db.build_position_index(positions::DEFAULT_DEPTH, 1, &|_, _| {}).unwrap();
        assert!(db.position_index_ready());
        drop(db);
        // Même nombre de parties mais contenu modifié (simulé) : l'index est périmé.
        let db = Database::open(dir.path()).unwrap();
        assert!(db.position_index_ready());
        db.conn.execute("UPDATE meta SET value = '7' WHERE key = 'content_version'", []).unwrap();
        drop(db);
        let mut db = Database::open(dir.path()).unwrap();
        assert!(!db.position_index_ready());
        assert!(crate::i18n::is_msg(&db.index_status().reason.unwrap(), "backend.db.index.modified"));
        db.build_position_index(positions::DEFAULT_DEPTH, 1, &|_, _| {}).unwrap();
        assert!(db.position_index_ready());
        db.delete_position_index().unwrap();
        assert!(!db.position_index_ready());
        assert!(!db.index_status().present);
    }

    #[test]
    fn ancien_format_refuse() {
        let dir = tempfile::tempdir().unwrap();
        {
            let db = Database::open(dir.path()).unwrap();
            db.set_format_version_for_tests("1");
        }
        assert!(matches!(Database::open(dir.path()), Err(DbError::OldFormat(v)) if v == "1"));
    }

    #[test]
    fn octets_orphelins_tronques_a_la_reouverture() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut db = Database::open(dir.path()).unwrap();
            db.import_pgn(PGN_A, |_| {}).unwrap();
        }
        let extras_len = fs::metadata(dir.path().join("extras.bin")).unwrap().len();
        // Simule un import interrompu : octets écrits mais jamais validés dans SQLite.
        for f in ["index.bin", "games.bin", "extras.bin"] {
            let mut file = open_append(&dir.path().join(f)).unwrap();
            file.write_all(&[0xAB; 57]).unwrap();
        }
        let mut db = Database::open(dir.path()).unwrap();
        assert_eq!(db.len(), 3);
        assert_eq!(fs::metadata(dir.path().join("index.bin")).unwrap().len(), 3 * RECORD_SIZE as u64);
        assert_eq!(fs::metadata(dir.path().join("games.bin")).unwrap().len(), 7 + 2 + 4);
        assert_eq!(fs::metadata(dir.path().join("extras.bin")).unwrap().len(), extras_len);
        db.import_pgn(PGN_B, |_| {}).unwrap();
        assert_eq!(db.game(3).unwrap().sans(), ["c4", "c5"]);
    }

    const EDITED: &str = r#"[Event "Open A"]
[Site "Lyon"]
[Date "2025.06.01"]
[Round "1"]
[White "Dupont, Jean"]
[Black "Inédit, Joueur"]
[Result "1/2-1/2"]
[Annotator "Pierre"]

{Partie revue.} 1. e4 e5 2. Nf3 $1 (2. Qh5 Nc6 {piège}) 2... Nc6 3. Bb5 a6 1/2-1/2
"#;

    #[test]
    fn enregistrer_remplacer_ajouter_et_rouvrir() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut db = Database::open(dir.path()).unwrap();
            db.import_pgn(PGN_A, |_| {}).unwrap();
            let version = db.content_version();
            // Remplacer la partie 0 : même numéro, nouveaux coups, noms et annotations.
            assert_eq!(db.save_pgn(Some(0), EDITED).unwrap(), 0);
            assert_eq!(db.len(), 3);
            assert_eq!(db.content_version(), version + 1);
            let g = db.game(0).unwrap();
            assert_eq!(g.sans(), ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]);
            assert_eq!((g.header.black.as_str(), g.header.site.as_str(), g.header.result.as_str()), ("Inédit, Joueur", "Lyon", "1/2-1/2"));
            assert_eq!(g.tags, [("Annotator".to_owned(), "Pierre".to_owned())]);
            let words = |t: &str| t.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(words(db.export_pgn(0).unwrap().split("\n\n").nth(1).unwrap()), words(EDITED.split("\n\n").nth(1).unwrap()));
            // Les autres parties n'ont pas bougé.
            assert_eq!(db.game(1).unwrap().sans(), ["d4", "d5"]);
            // Ajouter une partie (position de départ donnée).
            let study = "[White \"Etude\"]\n[FEN \"8/8/8/8/8/5k2/4p3/4K3 w - - 0 1\"]\n[SetUp \"1\"]\n[Result \"*\"]\n\n1. Kd2 *\n";
            assert_eq!(db.save_pgn(None, study).unwrap(), 3);
            assert_eq!(db.len(), 4);
            assert_eq!(db.game(3).unwrap().fen.as_deref(), Some("8/8/8/8/8/5k2/4p3/4K3 w - - 0 1"));
            // Remplacer une partie à FEN par une partie normale retire sa FEN.
            db.save_pgn(Some(2), "[White \"X\"]\n[Result \"*\"]\n\n1. e4 *\n").unwrap();
            assert_eq!(db.game(2).unwrap().fen, None);
            // Refusés : coup illégal, numéro inconnu, plusieurs parties.
            assert!(db.save_pgn(Some(1), "[White \"X\"]\n\n1. e5 *\n").is_err());
            assert!(db.save_pgn(Some(9), EDITED).is_err());
            assert!(db.save_pgn(None, &format!("{EDITED}\n{EDITED}")).is_err());
            assert_eq!(db.game(1).unwrap().sans(), ["d4", "d5"]);
            assert_eq!(db.len(), 4);
        }
        // Après réouverture : rien n'est tronqué, la partie remplacée est la nouvelle.
        let mut db = Database::open(dir.path()).unwrap();
        assert_eq!(db.len(), 4);
        assert_eq!(db.game(0).unwrap().sans(), ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]);
        assert_eq!(db.game(3).unwrap().sans(), ["Kd2"]);
        // Un import après des enregistrements s'ajoute derrière les octets utiles.
        db.import_pgn(PGN_B, |_| {}).unwrap();
        assert_eq!(db.game(4).unwrap().sans(), ["c4", "c5"]);
        assert_eq!(db.game(0).unwrap().sans(), ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]);
        let report = verify::verify(&db.verify_input().unwrap(), 2, &|_, _| {}).unwrap();
        assert_eq!(report.games_with_problems, 0, "{:?}", report.samples);
    }

    #[test]
    fn supprimer_et_annuler() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN_A, |_| {}).unwrap();
        assert_eq!(db.set_deleted(&[0, 2], true).unwrap(), 2);
        assert_eq!(db.set_deleted(&[0], true).unwrap(), 0);
        assert!(db.header(0).unwrap().deleted && !db.header(1).unwrap().deleted && db.header(2).unwrap().deleted);
        // Enregistrer une partie supprimée la laisse supprimée.
        db.save_pgn(Some(2), EDITED).unwrap();
        assert!(db.header(2).unwrap().deleted);
        drop(db);
        let mut db = Database::open(dir.path()).unwrap();
        assert!(db.header(0).unwrap().deleted);
        assert_eq!(db.set_deleted(&[0, 2], false).unwrap(), 2);
        assert!(!db.header(0).unwrap().deleted && !db.header(2).unwrap().deleted);
        assert!(db.set_deleted(&[7], true).is_err());
    }

    #[test]
    fn index_des_positions_suit_les_enregistrements() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN_A, |_| {}).unwrap();
        db.build_position_index(positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        let after = |sans: &[&str]| {
            let mut pos = shakmaty::Chess::default();
            for s in sans {
                let m = s.parse::<shakmaty::san::San>().unwrap().to_move(&pos).unwrap();
                shakmaty::Position::play_unchecked(&mut pos, m);
            }
            shakmaty::fen::Fen::from_position(&pos, shakmaty::EnPassantMode::Legal).to_string()
        };
        let games = |db: &Database, fen: &str| -> Vec<u32> {
            db.position_hits(fen).unwrap().unwrap().iter().map(|h| h.game).collect()
        };
        let qh5 = after(&["e4", "e5", "Qh5"]);
        let nf3 = after(&["e4", "e5", "Nf3", "Nc6"]);
        assert_eq!(games(&db, &qh5), [0]);
        assert!(games(&db, &nf3).is_empty());
        // Partie 0 remplacée, partie 3 ajoutée : l'index reste utilisable, corrigé en mémoire.
        db.save_pgn(Some(0), EDITED).unwrap();
        db.save_pgn(None, "[White \"Y\"]\n[Result \"*\"]\n\n1. e4 e5 2. Nf3 Nc6 *\n").unwrap();
        assert!(db.position_index_ready());
        assert_eq!(db.edited_since_index().len(), 2);
        assert!(games(&db, &qh5).is_empty());
        assert_eq!(games(&db, &nf3), [0, 3]);
        assert!(!db.header(3).unwrap().opening.is_empty());
        // Toujours vrai après réouverture.
        drop(db);
        let mut db = Database::open(dir.path()).unwrap();
        assert!(db.position_index_ready());
        assert_eq!(games(&db, &nf3), [0, 3]);
        let report = verify::verify(&db.verify_input().unwrap(), 2, &|_, _| {}).unwrap();
        assert_eq!(report.index_problems, 0);
        // Un import rend l'index périmé ; la reconstruction efface les enregistrements notés.
        db.import_pgn(PGN_B, |_| {}).unwrap();
        assert!(!db.position_index_ready());
        db.build_position_index(positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        assert!(db.edited_since_index().is_empty());
        assert_eq!(games(&db, &nf3), [0, 3]);
        let left: i64 = db.conn.query_row("SELECT COUNT(*) FROM edits", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    const ANNOTATED: &[u8] = br#"[Event "Analyse"]
[Site "Lyon"]
[Date "2024.03.??"]
[Round "2.1"]
[White "Blanc, A"]
[Black "Noir, B"]
[Result "1/2-1/2"]
[ECO "B90"]
[WhiteElo "2400"]
[Annotator "Pierre"]
[TimeControl "40/7200"]

{Partie commentee.} 1. e4 $1 {Le meilleur.} c5 (1... e5 2. Nf3 (2. Bc4 Nf6) 2... Nc6 $5) 2. Nf3 d6 {Najdorf} 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1/2-1/2

[Event "Etude"]
[Site "?"]
[Date "????.??.??"]
[Round "?"]
[White "?"]
[Black "?"]
[Result "0-1"]
[SetUp "1"]
[FEN "8/8/8/8/8/5k2/4p3/4K3 w - - 0 1"]

1. Kd2 {seul coup} Kf2 0-1

"#;

    fn export_all(db: &Database) -> String {
        (0..db.len()).map(|id| db.export_pgn(id).unwrap()).collect()
    }

    #[test]
    fn copier_coller_entre_bases_sans_perte() {
        let (a, b, c) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut src = Database::open(a.path()).unwrap();
        src.import_pgn(ANNOTATED, |_| {}).unwrap();
        src.import_pgn(PGN_A, |_| {}).unwrap();
        let original = export_all(&src);

        // Copie directe (presse-papiers du programme) : tags, annotations, FEN, erreur.
        let mut dst = Database::open(b.path()).unwrap();
        dst.import_pgn(PGN_B, |_| {}).unwrap();
        let games: Vec<ParsedGame> = (0..src.len()).map(|id| src.parsed_game(id).unwrap()).collect();
        let first = dst.append_games(&games).unwrap();
        assert_eq!(first, 1);
        assert_eq!(dst.len(), 1 + src.len());
        let pasted: String = (first..dst.len()).map(|id| dst.export_pgn(id).unwrap()).collect();
        assert_eq!(pasted, original);
        assert_eq!(dst.header(first).unwrap().annotations, src.header(0).unwrap().annotations);
        let errors = |db: &Database, from: u64| (from..db.len()).map(|id| db.header(id).unwrap().has_error).collect::<Vec<_>>();
        assert_eq!(errors(&dst, first), errors(&src, 0), "une partie tronquée le reste");
        // Rien n'est perdu à la réouverture.
        drop(dst);
        let dst = Database::open(b.path()).unwrap();
        let reread: String = (first..dst.len()).map(|id| dst.export_pgn(id).unwrap()).collect();
        assert_eq!(reread, original);

        // PGN du presse-papiers relu : le même texte à l'export.
        let mut via_text = Database::open(c.path()).unwrap();
        via_text.append_games(&parser::parse_all(original.as_bytes()).unwrap()).unwrap();
        assert_eq!(export_all(&via_text), original);
    }

    #[test]
    fn coller_garde_ou_perime_l_index_des_positions() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN_A, |_| {}).unwrap();
        db.build_position_index(positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        // Petit collage : parties rejouées en mémoire, l'index reste à jour.
        let pasted = parser::parse_all(ANNOTATED).unwrap();
        db.append_games(&pasted).unwrap();
        assert!(db.position_index_ready());
        assert_eq!(db.edited_since_index().len(), 2);
        let line = Game::from_parsed(&pasted[0]).unwrap();
        let mut n = 0;
        for _ in 0..10 {
            n = line.nodes[n].children[0] as usize;
        }
        let najdorf = line.nodes[n].fen.clone();
        let hits: Vec<u32> = db.position_hits(&najdorf).unwrap().unwrap().iter().map(|h| h.game).collect();
        assert_eq!(hits, [3]);
        // Suppression de tout le lot : une seule version, rien de plus à rejouer.
        let all: Vec<u64> = (0..db.len()).collect();
        assert_eq!(db.set_deleted(&all, true).unwrap(), 5);
        assert!(db.position_index_ready());
        assert_eq!(db.edited_since_index().len(), 2);
        assert!((0..db.len()).all(|id| db.header(id).unwrap().deleted));
        assert_eq!(db.set_deleted(&[4, 1, 1, 3], false).unwrap(), 3);
        drop(db);
        let mut db = Database::open(dir.path()).unwrap();
        assert!(db.position_index_ready());
        let deleted: Vec<bool> = (0..db.len()).map(|id| db.header(id).unwrap().deleted).collect();
        assert_eq!(deleted, [true, false, true, false, false]);
        // Gros collage : l'index devient périmé, comme après un import.
        let many = vec![pasted[0].clone(); MAX_TRACKED_GAMES];
        db.append_games(&many).unwrap();
        assert!(!db.position_index_ready());
        assert_eq!(db.len(), 5 + MAX_TRACKED_GAMES as u64);
        db.build_position_index(positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        let left: i64 = db.conn.query_row("SELECT COUNT(*) FROM deletions", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    /// Valeurs de tags du PGN `n` : un `GameId` propre à la partie et un `Annotator` commun.
    fn tagged(n: u32, annotator: &str) -> String {
        format!(
            "[Event \"T\"]\n[White \"A{n}\"]\n[Black \"B\"]\n[Result \"1-0\"]\n[GameId \"{n}\"]\n[Annotator \"{annotator}\"]\n\n1. e4 e5 1-0\n\n"
        )
    }

    fn tag_value_count(db: &Database) -> i64 {
        db.conn.query_row("SELECT COUNT(*) FROM tag_values", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn valeurs_de_tags_lues_dans_sqlite() {
        let dir = tempfile::tempdir().unwrap();
        let first: String = (0..100).map(|n| tagged(n, "Pierre")).collect();
        {
            let mut db = Database::open(dir.path()).unwrap();
            db.import_pgn(first.as_bytes(), |_| {}).unwrap();
            // 100 GameId + 1 Annotator, écrits ; plus rien en mémoire.
            assert_eq!(tag_value_count(&db), 101);
            assert_eq!(db.tag_values.len(), 101);
            assert_eq!(db.tag_values.pending().count(), 0);
        }
        let mut db = Database::open(dir.path()).unwrap();
        let tags = |db: &Database, id: u64| db.game(id).unwrap().tags;
        let pair = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        assert_eq!(tags(&db, 42), [pair("GameId", "42"), pair("Annotator", "Pierre")]);
        assert!(db.export_pgn(42).unwrap().contains("[Result \"1-0\"]\n[GameId \"42\"]\n[Annotator \"Pierre\"]\n\n"));

        // Enregistrer : une valeur déjà connue (réutilisée) et une nouvelle.
        db.save_pgn(Some(3), &tagged(7, "Nouvel annotateur")).unwrap();
        assert_eq!(tag_value_count(&db), 102);
        assert_eq!(tags(&db, 3), [pair("GameId", "7"), pair("Annotator", "Nouvel annotateur")]);
        let (ids, _) = db.extras(&db.record(3).unwrap()).unwrap();
        let (ids7, _) = db.extras(&db.record(7).unwrap()).unwrap();
        assert_eq!(ids[0], ids7[0], "valeur existante retrouvée par son nom");

        // Import dans une base non vide : valeurs existantes retrouvées, nouvelles ajoutées.
        let second: String = (95..110).map(|n| tagged(n, "Pierre")).collect();
        db.import_pgn(second.as_bytes(), |_| {}).unwrap();
        assert_eq!(tag_value_count(&db), 102 + 10);
        // Collage en lot : même chose, les ids restent contigus.
        let pasted = parser::parse_all((105..120).map(|n| tagged(n, "Autre")).collect::<String>().as_bytes()).unwrap();
        db.append_games(&pasted).unwrap();
        assert_eq!(tag_value_count(&db), 112 + 10 + 1);
        let (min, max): (i64, i64) = db.conn.query_row("SELECT MIN(id), MAX(id) FROM tag_values", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((min, max), (1, 123));
        let before = export_all(&db);
        drop(db);
        let db = Database::open(dir.path()).unwrap();
        assert_eq!(export_all(&db), before);
        assert_eq!(tags(&db, 100 + 14), [pair("GameId", "109"), pair("Annotator", "Pierre")]);
        assert_eq!(tags(&db, 115 + 14), [pair("GameId", "119"), pair("Annotator", "Autre")]);
        // L'export sur plusieurs threads donne le même texte, dans l'ordre.
        let ids: Vec<u64> = (0..db.len()).rev().collect();
        let mut text = String::new();
        db.export_pgns(&ids, &mut text).unwrap();
        assert_eq!(text, ids.iter().map(|&id| db.export_pgn(id).unwrap()).collect::<String>());
        // Lecture en lot (cache des valeurs) : les mêmes parties qu'une par une.
        let batch = db.parsed_games(&ids).unwrap();
        for (g, &id) in batch.iter().zip(&ids) {
            assert_eq!(g.tags, db.parsed_game(id).unwrap().tags);
        }
        let mut text = String::new();
        let err = db.export_pgns(&[1, 2, 999, 3], &mut text).unwrap_err();
        assert_eq!(err.0, 999);
    }

    #[test]
    fn journal_wal_vide_apres_import() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        let pgn: String = (0..3000).map(|n| tagged(n, "Pierre")).collect();
        db.import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        let wal = fs::metadata(dir.path().join("meta.sqlite-wal")).map_or(0, |m| m.len());
        assert_eq!(wal, 0);
    }

    #[test]
    fn partie_collee_hors_base() {
        let games = parser::parse_all(ANNOTATED).unwrap();
        let g = Game::from_parsed(&games[0]).unwrap();
        assert_eq!(g.header.white, "Blanc, A");
        assert_eq!(g.header.eco, "B90");
        assert_eq!(g.header.annotations, 7);
        assert_eq!(g.sans().len(), 10);
        assert!(g.tags.iter().any(|(k, v)| k == "Annotator" && v == "Pierre"));
        let etude = Game::from_parsed(&games[1]).unwrap();
        assert_eq!(etude.start_fen, "8/8/8/8/8/5k2/4p3/4K3 w - - 0 1");
    }

    /// Lecteur qui échoue : un flux coupé en route.
    struct Broken;

    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("coupure"))
        }
    }

    #[test]
    fn import_note_les_sources_dans_la_meme_transaction() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut db = Database::open(dir.path()).unwrap();
            assert_eq!(db.import_sources().unwrap(), vec![]);
            db.import_pgn_marked(PGN_A, |_| {}, &[("twic.last", "1670")]).unwrap();
            db.import_pgn_marked(PGN_B, |_| {}, &[("twic.last", "1671"), ("lichess:abc", "17")]).unwrap();
            // Un lot vide note quand même (numéro sans partie).
            db.import_pgn_marked(&b""[..], |_| {}, &[("chesscom:abc", "2026-11")]).unwrap();
            // Flux illisible : rien n'est noté.
            let report = db.import_pgn_marked(Broken, |_| {}, &[("twic.last", "9999")]).unwrap();
            assert!(report.fatal.is_some());
        }
        let mut db = Database::open(dir.path()).unwrap();
        assert_eq!(db.len(), 4);
        assert_eq!(db.import_source("twic.last").unwrap().as_deref(), Some("1671"));
        assert_eq!(db.known_urls(["Paris", "Lyon"]).unwrap(), HashSet::from(["Paris".to_owned()]));
        assert_eq!(db.import_source("inconnue").unwrap(), None);
        let expected = vec![
            ("chesscom:abc".to_owned(), "2026-11".to_owned()),
            ("lichess:abc".to_owned(), "17".to_owned()),
            ("twic.last".to_owned(), "1671".to_owned()),
        ];
        assert_eq!(db.import_sources().unwrap(), expected);
        // Le compactage (nouvelle version de meta.sqlite) garde ce qui a été noté.
        db.set_deleted(&[0], true).unwrap();
        db.compact(2, &|_, _, _| {}).unwrap();
        assert_eq!(db.len(), 3);
        assert_eq!(db.import_sources().unwrap(), expected);
    }
}
