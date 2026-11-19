//! Entretien d'une base : compactage, copie de sauvegarde et restauration.
//!
//! Remplacer le contenu d'une base (compactage, restauration sur place) ne touche jamais
//! son dossier avant que la nouvelle version soit complète. Elle est écrite à côté, dans
//! `.<nom>.chessdb-nouvelle` (même dossier parent, donc même disque), synchronisée puis
//! marquée complète ; les deux dossiers sont alors échangés par deux renommages (l'ancien
//! devient `.<nom>.chessdb-ancienne`, effacé ensuite). Une coupure à n'importe quel moment
//! laisse soit l'ancienne base, soit la nouvelle, jamais un mélange : [`recover`] termine
//! ou annule l'échange à la prochaine ouverture.
//!
//! Une copie de sauvegarde est un seul fichier (`.cdbak`) : un en-tête JSON (nom de la
//! base, nombre de parties, date, fichiers), le contenu des fichiers de la base (sans
//! l'index des positions, qui se reconstruit), puis une somme de contrôle par fichier.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{Database, DbError, FLAG_DELETED, FLAG_HAS_FEN, FORMAT_VERSION, IndexRecord, Result, positions, set_meta};
use crate::parser::annot::read_varint;

const NEW_SUFFIX: &str = ".chessdb-nouvelle";
const OLD_SUFFIX: &str = ".chessdb-ancienne";
/// Fichier écrit en dernier dans une nouvelle version : elle est complète et synchronisée.
const COMPLETE_MARK: &str = "complet.chessdb";

/// Extension des copies de sauvegarde.
pub const BACKUP_EXTENSION: &str = "cdbak";
const BACKUP_MAGIC: &[u8; 16] = b"ChessDB backup\0\x01";
const BACKUP_END: &[u8; 4] = b"FIN.";
/// Fichiers d'une base gardés dans une copie de sauvegarde, dans cet ordre.
const BACKUP_FILES: [&str; 4] = ["meta.sqlite", "index.bin", "games.bin", "extras.bin"];
const COPY_BUFFER: usize = 1 << 20;

fn sibling(dir: &Path, suffix: &str) -> PathBuf {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dir.with_file_name(format!(".{name}{suffix}"))
}

/// Dossier où s'écrit la nouvelle version de la base `dir` (compactage, restauration).
pub fn staging_dir(dir: &Path) -> PathBuf {
    sibling(dir, NEW_SUFFIX)
}

fn old_dir(dir: &Path) -> PathBuf {
    sibling(dir, OLD_SUFFIX)
}

/// Dossier de travail d'un remplacement (`.X.chessdb-nouvelle`, `.X.chessdb-ancienne`) :
/// ce n'est pas une base à montrer dans la liste.
pub fn is_work_dir_name(name: &str) -> bool {
    name.starts_with('.') && (name.ends_with(NEW_SUFFIX) || name.ends_with(OLD_SUFFIX))
}

/// Base concernée par un dossier de travail : `P/.X.chessdb-nouvelle` → `P/X`.
pub fn base_of_work_dir(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let inner = name.strip_prefix('.')?;
    let base = inner.strip_suffix(NEW_SUFFIX).or_else(|| inner.strip_suffix(OLD_SUFFIX))?;
    (!base.is_empty()).then(|| path.with_file_name(base))
}

/// Renomme en réessayant un moment : sous Windows, l'indexation ou un antivirus
/// ouvrent parfois les fichiers d'un dossier juste après leur écriture.
pub fn rename_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if tries < 40 && e.kind() != io::ErrorKind::NotFound => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e),
        }
    }
}

fn remove_dir_retry(dir: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) if tries < 20 => {
                tries += 1;
                let _ = e;
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e),
        }
    }
}

/// Force l'écriture d'un fichier sur le disque.
fn sync_file(path: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.sync_all()
}

/// Marque la nouvelle version `staging` comme complète (tous ses fichiers synchronisés).
pub fn mark_complete(staging: &Path) -> io::Result<()> {
    let mark = staging.join(COMPLETE_MARK);
    fs::write(&mark, b"Version complete de la base, prete a remplacer l'ancienne.\n")?;
    sync_file(&mark)
}

/// Termine ou annule le remplacement interrompu (coupure, plantage) du dossier `dir`.
/// Renvoie `true` s'il restait quelque chose à faire.
pub fn recover(dir: &Path) -> io::Result<bool> {
    let new = staging_dir(dir);
    let old = old_dir(dir);
    let (has_new, has_old) = (new.exists(), old.exists());
    if !has_new && !has_old {
        return Ok(false);
    }
    if dir.exists() {
        // Échange terminé (reste l'ancienne version) ou jamais commencé (reste une
        // nouvelle version, complète ou non) : la base en place est la bonne.
        if has_old {
            remove_dir_retry(&old)?;
        }
        if has_new {
            remove_dir_retry(&new)?;
        }
    } else if has_new && new.join(COMPLETE_MARK).exists() {
        // Coupure entre les deux renommages : la nouvelle version est complète.
        rename_retry(&new, dir)?;
        let _ = fs::remove_file(dir.join(COMPLETE_MARK));
        if has_old {
            remove_dir_retry(&old)?;
        }
    } else if has_old {
        rename_retry(&old, dir)?;
        if has_new {
            remove_dir_retry(&new)?;
        }
    } else {
        // Restauration dans une nouvelle base, interrompue avant la fin.
        remove_dir_retry(&new)?;
    }
    Ok(true)
}

/// Met en place la version complète écrite dans [`staging_dir`] à la place de `dir`
/// (qui peut ne pas exister : nouvelle base). Aucun fichier de `dir` ne doit être
/// ouvert : Windows refuse de renommer un dossier dont un fichier est ouvert.
pub fn swap_in(dir: &Path) -> io::Result<()> {
    let new = staging_dir(dir);
    let old = old_dir(dir);
    if !new.join(COMPLETE_MARK).exists() {
        return Err(io::Error::other("la nouvelle version de la base est incomplète"));
    }
    remove_dir_retry(&old)?;
    let had_old = dir.exists();
    if had_old {
        rename_retry(dir, &old)?;
    }
    if let Err(e) = rename_retry(&new, dir) {
        if had_old {
            let _ = rename_retry(&old, dir);
        }
        return Err(e);
    }
    let _ = fs::remove_file(dir.join(COMPLETE_MARK));
    if had_old {
        // Un échec ici ne gêne pas : le dossier sera effacé par `recover`.
        let _ = remove_dir_retry(&old);
    }
    Ok(())
}

/// Efface un dossier de travail abandonné (erreur pendant le compactage ou la restauration).
pub fn discard_staging(dir: &Path) {
    let _ = remove_dir_retry(&staging_dir(dir));
}

/// Taille des fichiers du dossier d'une base (octets).
pub fn dir_size(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|entries| {
            entries.filter_map(|e| e.ok()).filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
        })
        .unwrap_or(0)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn corrupt(msg: impl Into<String>) -> DbError {
    DbError::Corrupt(msg.into())
}

// --- Compactage ---

/// Ce que le compactage retirerait (fenêtre Maintenance).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactEstimate {
    pub games: u64,
    /// Parties supprimées (barrées), retirées par le compactage.
    pub deleted: u64,
    /// Place récupérée dans les fichiers des parties : anciennes versions des parties
    /// enregistrées et parties supprimées (octets, sans compter l'index des positions).
    pub reclaimable: u64,
    /// Taille actuelle du dossier de la base (octets).
    pub size: u64,
}

/// Bilan d'un compactage.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactReport {
    pub games_before: u64,
    pub games_after: u64,
    /// Taille du dossier de la base avant et après (octets).
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub elapsed_ms: u64,
    /// Durée de la construction de l'index des positions, comprise dans `elapsed_ms`.
    pub index_ms: u64,
    /// Numéros des parties retirées, en intervalles `[début, fin)` croissants : chaque
    /// partie suivante perd un numéro par partie retirée avant elle.
    #[serde(skip)]
    pub removed: Vec<(u64, u64)>,
}

impl Database {
    /// Parties gardées par le compactage (non supprimées), dans l'ordre.
    pub fn live_games(&self) -> Vec<u32> {
        self.records().filter(|(_, r)| r.flags & FLAG_DELETED == 0).map(|(id, _)| id).collect()
    }

    /// Longueur totale (varint compris) de l'entrée `extras.bin` qui commence à `offset`.
    fn extras_entry_len(&self, offset: u64) -> Result<usize> {
        let map = self.extras_map.as_deref().unwrap_or(&[]);
        let mut pos = offset as usize;
        let len = read_varint(map, &mut pos).ok_or_else(|| corrupt(format!("entrée extras invalide à l'offset {offset}")))?;
        let end = pos.saturating_add(len as usize);
        if end > map.len() {
            return Err(corrupt(format!("entrée extras tronquée à l'offset {offset}")));
        }
        Ok(end - offset as usize)
    }

    /// Ce que le compactage retirerait : parties supprimées et place perdue.
    pub fn compaction_estimate(&self) -> CompactEstimate {
        let (mut live, mut moves, mut extras) = (0u64, 0u64, 0u64);
        for (_, r) in self.records().filter(|(_, r)| r.flags & FLAG_DELETED == 0) {
            live += 1;
            moves += r.plycount as u64;
            extras += self.extras_entry_len(r.extras).unwrap_or(0) as u64;
        }
        let deleted = self.count - live;
        CompactEstimate {
            games: self.count,
            deleted,
            reclaimable: self.games_len.saturating_sub(moves)
                + self.extras_len.saturating_sub(extras)
                + deleted * super::RECORD_SIZE as u64,
            size: dir_size(&self.dir),
        }
    }

    /// Ferme tous les fichiers de la base (projections et SQLite), pour pouvoir renommer
    /// son dossier. La base est inutilisable jusqu'à [`Self::reopen`].
    fn close_files(&mut self) -> Result<()> {
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;
        self.delta = Default::default();
        self.close_readers();
        let old = std::mem::replace(&mut self.conn, Connection::open_in_memory()?);
        old.close().map_err(|(_, e)| DbError::from(e))
    }

    /// Rouvre les fichiers du dossier de la base après [`Self::close_files`].
    fn reopen(&mut self) -> Result<()> {
        self.conn = super::connect(&self.dir)?;
        self.reload()
    }

    /// Remplace le contenu de la base par la version complète écrite dans
    /// [`staging_dir`] (compactage, restauration), puis la relit.
    pub fn replace_with_staging(&mut self) -> Result<()> {
        self.close_files()?;
        let swapped = swap_in(&self.dir);
        let reopened = self.reopen();
        swapped?;
        reopened?;
        // Nouveau fichier écrit en entier : son journal ne doit pas traîner.
        super::checkpoint(&self.conn);
        Ok(())
    }

    /// Compacte la base en une fois (tests, outils de mesure ; le programme passe par les
    /// étapes de [`Compactor`] pour ne verrouiller la base que par moments).
    /// `progress(étape, fait, total)` : étapes « copy » puis « index ».
    pub fn compact(&mut self, threads: usize, progress: &(dyn Fn(&str, u64, u64) + Sync)) -> Result<CompactReport> {
        let started = Instant::now();
        let result = (|| {
            let mut c = Compactor::start(self)?;
            while c.done() < c.total() {
                c.copy_next(self, 50_000)?;
                progress("copy", c.done(), c.total());
            }
            let mut report = c.finish(self)?;
            let t = Instant::now();
            build_staging_index(&self.dir, threads, &|done, total| progress("index", done, total))?;
            report.index_ms = t.elapsed().as_millis() as u64;
            self.replace_with_staging()?;
            report.bytes_after = dir_size(&self.dir);
            report.elapsed_ms = started.elapsed().as_millis() as u64;
            Ok(report)
        })();
        if result.is_err() {
            discard_staging(&self.dir);
        }
        result
    }
}

/// Compactage d'une base par étapes : recopie des parties vivantes par lots dans
/// [`staging_dir`], puis `meta.sqlite` ([`Self::finish`]), puis l'index des positions
/// ([`build_staging_index`]) ; enfin [`Database::replace_with_staging`]. Les noms
/// (joueurs, tournois…) gardent leurs numéros : seules les parties sont renumérotées.
pub struct Compactor {
    staging: PathBuf,
    live: Vec<u32>,
    done: usize,
    games_before: u64,
    bytes_before: u64,
    version: u64,
    index_w: BufWriter<File>,
    games_w: BufWriter<File>,
    extras_w: BufWriter<File>,
    games_len: u64,
    extras_len: u64,
    started: Instant,
}

impl Compactor {
    /// Prépare le compactage de `db` : parties à garder, dossier de travail vide.
    pub fn start(db: &Database) -> Result<Compactor> {
        let started = Instant::now();
        let staging = staging_dir(&db.dir);
        remove_dir_retry(&staging)?;
        fs::create_dir_all(&staging)?;
        let create = |name: &str| -> Result<BufWriter<File>> {
            Ok(BufWriter::with_capacity(COPY_BUFFER, File::create(staging.join(name))?))
        };
        Ok(Compactor {
            live: db.live_games(),
            done: 0,
            games_before: db.count,
            bytes_before: dir_size(&db.dir),
            version: db.content_version,
            index_w: create("index.bin")?,
            games_w: create("games.bin")?,
            extras_w: create("extras.bin")?,
            games_len: 0,
            extras_len: 0,
            staging,
            started,
        })
    }

    /// Parties à recopier, et déjà recopiées.
    pub fn total(&self) -> u64 {
        self.live.len() as u64
    }

    pub fn done(&self) -> u64 {
        self.done as u64
    }

    fn check_unchanged(&self, db: &Database) -> Result<()> {
        if db.content_version != self.version || db.count != self.games_before {
            return Err(DbError::Invalid("la base a été modifiée pendant le compactage".into()));
        }
        Ok(())
    }

    /// Recopie au plus `n` parties de plus : coups, tags et annotations tels quels.
    pub fn copy_next(&mut self, db: &Database, n: usize) -> Result<()> {
        self.check_unchanged(db)?;
        let end = (self.done + n).min(self.live.len());
        let extras = db.extras_map.as_deref().unwrap_or(&[]);
        for &id in &self.live[self.done..end] {
            let rec = db.record(id as u64).ok_or(DbError::NotFound(id as u64))?;
            let moves = db.raw_moves(&rec)?;
            let len = db.extras_entry_len(rec.extras)?;
            let entry = &extras[rec.extras as usize..rec.extras as usize + len];
            let new = IndexRecord { offset: self.games_len, extras: self.extras_len, flags: rec.flags & !FLAG_DELETED, ..rec };
            self.games_w.write_all(moves)?;
            self.extras_w.write_all(entry)?;
            self.index_w.write_all(&new.to_bytes())?;
            self.games_len += moves.len() as u64;
            self.extras_len += len as u64;
        }
        self.done = end;
        Ok(())
    }

    /// Termine les fichiers des parties et écrit `meta.sqlite` : noms et tags repris tels
    /// quels, FEN de départ renumérotées, plus de parties modifiées en attente.
    pub fn finish(mut self, db: &Database) -> Result<CompactReport> {
        self.check_unchanged(db)?;
        if self.done != self.live.len() {
            return Err(DbError::Invalid("compactage inachevé".into()));
        }
        for w in [&mut self.index_w, &mut self.games_w, &mut self.extras_w] {
            w.flush()?;
            w.get_ref().sync_all()?;
        }
        let meta = self.staging.join("meta.sqlite");
        let path = meta.to_str().ok_or_else(|| DbError::Invalid("chemin de la base illisible".into()))?;
        db.conn.execute("VACUUM INTO ?1", [path])?;
        {
            let mut conn = Connection::open(&meta)?;
            let tx = conn.transaction()?;
            tx.execute_batch("DELETE FROM edits; DELETE FROM deletions;")?;
            let fens: Vec<(u32, String)> = {
                let mut stmt = tx.prepare("SELECT game_id, fen FROM game_fen")?;
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?
            };
            tx.execute("DELETE FROM game_fen", [])?;
            {
                let mut insert = tx.prepare("INSERT INTO game_fen(game_id, fen) VALUES (?1, ?2)")?;
                for (old, fen) in fens {
                    let Ok(new) = self.live.binary_search(&old) else { continue };
                    let has_fen = db.record(old as u64).is_some_and(|r| r.flags & FLAG_HAS_FEN != 0);
                    if has_fen {
                        insert.execute(params![new as i64, fen])?;
                    }
                }
            }
            // Analyses des parties gardées, renumérotées ; celles des parties retirées disparaissent.
            let analyses: Vec<i64> = {
                let mut stmt = tx.prepare("SELECT game_id FROM analyses ORDER BY game_id")?;
                stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
            };
            {
                let mut drop_stmt = tx.prepare("DELETE FROM analyses WHERE game_id = ?1")?;
                let mut move_stmt = tx.prepare("UPDATE analyses SET game_id = ?2 WHERE game_id = ?1")?;
                // Croissant : un nouveau numéro n'est jamais plus grand que l'ancien.
                for old in analyses {
                    match self.live.binary_search(&(old as u32)) {
                        Ok(new) if new as i64 != old => {
                            move_stmt.execute(params![old, new as i64])?;
                        }
                        Ok(_) => {}
                        Err(_) => {
                            drop_stmt.execute([old])?;
                        }
                    }
                }
            }
            set_meta(&tx, "game_count", self.live.len() as u64)?;
            set_meta(&tx, "games_len", self.games_len)?;
            set_meta(&tx, "extras_len", self.extras_len)?;
            // Tout ce qui dépend des numéros (listes, arbres, index) doit être refait.
            set_meta(&tx, "content_version", self.version + 1)?;
            tx.commit()?;
            conn.close().map_err(|(_, e)| DbError::from(e))?;
        }
        sync_file(&meta)?;

        let mut removed = Vec::new();
        let mut next = 0u64;
        for &id in &self.live {
            if id as u64 > next {
                removed.push((next, id as u64));
            }
            next = id as u64 + 1;
        }
        if next < self.games_before {
            removed.push((next, self.games_before));
        }
        Ok(CompactReport {
            games_before: self.games_before,
            games_after: self.live.len() as u64,
            bytes_before: self.bytes_before,
            bytes_after: 0,
            elapsed_ms: self.started.elapsed().as_millis() as u64,
            index_ms: 0,
            removed,
        })
    }
}

/// Relit la nouvelle version de la base `dir` (écrite dans [`staging_dir`]), y construit
/// l'index des positions et les ouvertures, puis la marque complète, prête pour
/// [`Database::replace_with_staging`].
pub fn build_staging_index(dir: &Path, threads: usize, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<()> {
    let staging = staging_dir(dir);
    {
        let mut db = Database::open(&staging)?;
        db.build_position_index(positions::DEFAULT_DEPTH, threads, progress)?;
    }
    // Fermée : SQLite a reporté son journal dans le fichier.
    sync_file(&staging.join("meta.sqlite"))?;
    mark_complete(&staging)?;
    Ok(())
}

// --- Copies de sauvegarde ---

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub name: String,
    pub len: u64,
}

/// En-tête d'une copie de sauvegarde.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    /// Nom de la base sauvegardée.
    pub name: String,
    pub games: u64,
    /// Date de la copie (millisecondes depuis 1970).
    pub created_ms: u64,
    /// Version du format des fichiers de la base.
    pub format: String,
    pub files: Vec<BackupFile>,
    /// Taille du fichier de sauvegarde (octets), lue sur le disque.
    #[serde(default, skip_deserializing)]
    pub size: u64,
}

/// Ce qu'il faut pour écrire une copie de sauvegarde hors du verrou de la base : un
/// instantané de `meta.sqlite` et les longueurs utiles des fichiers des parties.
pub struct BackupSource {
    dir: PathBuf,
    meta_copy: PathBuf,
    info: BackupInfo,
}

impl Drop for BackupSource {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.meta_copy);
    }
}

impl Database {
    /// Instantané pour une copie de sauvegarde dans le fichier `backup` : `meta.sqlite`
    /// recopié à côté de ce fichier. Les fichiers des parties sont lus ensuite par
    /// [`write_backup`], hors du verrou de la base : aucune écriture ne doit avoir lieu
    /// entre-temps (les commandes tiennent le verrou `indexing`, que prend toute écriture).
    pub fn backup_source(&self, backup: &Path) -> Result<BackupSource> {
        let meta_copy = &temp_beside(backup, "meta");
        match fs::remove_file(meta_copy) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        let path = meta_copy.to_str().ok_or_else(|| DbError::Invalid("chemin de la copie illisible".into()))?;
        self.conn.execute("VACUUM INTO ?1", [path])?;
        let mut src = BackupSource {
            dir: self.dir.clone(),
            meta_copy: meta_copy.to_path_buf(),
            info: BackupInfo {
                name: self.name(),
                games: self.count,
                created_ms: now_ms(),
                format: FORMAT_VERSION.to_owned(),
                files: Vec::new(),
                size: 0,
            },
        };
        let meta_len = fs::metadata(meta_copy)?.len();
        let lens = [meta_len, self.count * super::RECORD_SIZE as u64, self.games_len, self.extras_len];
        src.info.files = BACKUP_FILES.iter().zip(lens).map(|(n, len)| BackupFile { name: (*n).to_owned(), len }).collect();
        Ok(src)
    }

    /// Écrit une copie de sauvegarde de la base dans `path` en une fois (tests, outils).
    pub fn backup(&self, path: &Path, progress: &dyn Fn(u64, u64)) -> Result<BackupInfo> {
        let src = self.backup_source(path)?;
        write_backup(&src, path, progress)
    }
}

/// Fichier temporaire à côté de `path` : `path.<suffixe>.tmp`.
fn temp_beside(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(format!(".{suffix}.tmp"));
    PathBuf::from(s)
}

/// Écrit la copie de sauvegarde décrite par `src` dans le fichier `path` (remplacé s'il
/// existe, seulement une fois la copie complète). `progress(octets écrits, total)`.
pub fn write_backup(src: &BackupSource, path: &Path, progress: &dyn Fn(u64, u64)) -> Result<BackupInfo> {
    let tmp = temp_beside(path, "part");
    let result = (|| -> Result<BackupInfo> {
        let header = serde_json::to_vec(&src.info).map_err(|e| DbError::Invalid(e.to_string()))?;
        let total: u64 = src.info.files.iter().map(|f| f.len).sum();
        let mut w = BufWriter::with_capacity(COPY_BUFFER, File::create(&tmp)?);
        w.write_all(BACKUP_MAGIC)?;
        w.write_all(&(header.len() as u32).to_le_bytes())?;
        w.write_all(&header)?;
        let mut crcs = Vec::new();
        let mut done = 0u64;
        let mut buf = vec![0u8; COPY_BUFFER];
        for f in &src.info.files {
            let from = if f.name == "meta.sqlite" { src.meta_copy.clone() } else { src.dir.join(&f.name) };
            let mut r = File::open(&from)?.take(f.len);
            let mut crc = crc32fast::Hasher::new();
            let mut left = f.len;
            while left > 0 {
                let n = r.read(&mut buf)?;
                if n == 0 {
                    return Err(corrupt(format!("{} plus court que prévu", f.name)));
                }
                crc.update(&buf[..n]);
                w.write_all(&buf[..n])?;
                left -= n as u64;
                done += n as u64;
                progress(done, total);
            }
            crcs.push(crc.finalize());
        }
        for c in crcs {
            w.write_all(&c.to_le_bytes())?;
        }
        w.write_all(BACKUP_END)?;
        w.flush()?;
        w.get_ref().sync_all()?;
        drop(w);
        rename_retry(&tmp, path)?;
        let mut info = src.info.clone();
        info.size = fs::metadata(path)?.len();
        Ok(info)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn invalid_backup() -> DbError {
    DbError::Invalid("ce fichier n'est pas une copie de sauvegarde de Chess DB, ou il est incomplet".into())
}

/// Lit l'en-tête d'une copie de sauvegarde et vérifie sa taille.
pub fn read_backup_info(path: &Path) -> Result<BackupInfo> {
    let mut f = File::open(path)?;
    let (info, _) = read_header(&mut f)?;
    Ok(info)
}

/// En-tête et taille de l'en-tête (magie, longueur et JSON compris).
fn read_header(f: &mut File) -> Result<(BackupInfo, u64)> {
    let size = f.metadata()?.len();
    let mut magic = [0u8; 16];
    f.read_exact(&mut magic).map_err(|_| invalid_backup())?;
    if &magic != BACKUP_MAGIC {
        return Err(invalid_backup());
    }
    let mut len = [0u8; 4];
    f.read_exact(&mut len).map_err(|_| invalid_backup())?;
    let len = u32::from_le_bytes(len) as u64;
    if len > 1 << 20 {
        return Err(invalid_backup());
    }
    let mut json = vec![0u8; len as usize];
    f.read_exact(&mut json).map_err(|_| invalid_backup())?;
    let mut info: BackupInfo = serde_json::from_slice(&json).map_err(|_| invalid_backup())?;
    let names: Vec<&str> = info.files.iter().map(|f| f.name.as_str()).collect();
    if names != BACKUP_FILES {
        return Err(invalid_backup());
    }
    let head = 16 + 4 + len;
    let data: u64 = info.files.iter().map(|f| f.len).sum();
    if head + data + 4 * info.files.len() as u64 + BACKUP_END.len() as u64 != size {
        return Err(invalid_backup());
    }
    info.size = size;
    Ok((info, head))
}

/// Écrit la base contenue dans la copie de sauvegarde `path` dans [`staging_dir`]`(dir)`,
/// vérifie les sommes de contrôle et que la base s'ouvre, lui donne le nom `name` (s'il
/// est donné) puis la marque complète. Ensuite : [`swap_in`] (nouvelle base) ou
/// [`Database::replace_with_staging`] (base ouverte remplacée). `progress(octets, total)`.
pub fn restore_backup(path: &Path, dir: &Path, name: Option<&str>, progress: &dyn Fn(u64, u64)) -> Result<BackupInfo> {
    let staging = staging_dir(dir);
    let result = (|| -> Result<BackupInfo> {
        let mut f = File::open(path)?;
        let (info, _) = read_header(&mut f)?;
        if info.format != FORMAT_VERSION {
            return Err(DbError::OldFormat(info.format.clone()));
        }
        remove_dir_retry(&staging)?;
        fs::create_dir_all(&staging)?;
        let total: u64 = info.files.iter().map(|f| f.len).sum();
        let mut done = 0u64;
        let mut crcs = Vec::new();
        let mut buf = vec![0u8; COPY_BUFFER];
        let mut r = io::BufReader::with_capacity(COPY_BUFFER, f);
        for file in &info.files {
            let out_path = staging.join(&file.name);
            let mut out = BufWriter::with_capacity(COPY_BUFFER, File::create(&out_path)?);
            let mut crc = crc32fast::Hasher::new();
            let mut left = file.len;
            while left > 0 {
                let want = (left as usize).min(buf.len());
                r.read_exact(&mut buf[..want]).map_err(|_| invalid_backup())?;
                crc.update(&buf[..want]);
                out.write_all(&buf[..want])?;
                left -= want as u64;
                done += want as u64;
                progress(done, total);
            }
            out.flush()?;
            out.get_ref().sync_all()?;
            crcs.push(crc.finalize());
        }
        for (file, crc) in info.files.iter().zip(crcs) {
            let mut stored = [0u8; 4];
            r.read_exact(&mut stored).map_err(|_| invalid_backup())?;
            if u32::from_le_bytes(stored) != crc {
                return Err(DbError::Invalid(format!(
                    "la copie de sauvegarde est abîmée ({} ne correspond pas à sa somme de contrôle)",
                    file.name
                )));
            }
        }
        {
            let db = Database::open(&staging)?;
            if db.len() != info.games {
                return Err(corrupt(format!("{} parties lues, {} attendues", db.len(), info.games)));
            }
            if let Some(n) = name {
                db.set_name(n)?;
            }
        }
        sync_file(&staging.join("meta.sqlite"))?;
        mark_complete(&staging)?;
        Ok(info)
    })();
    if result.is_err() {
        let _ = remove_dir_retry(&staging);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::verify;

    const PGN: &str = "[Event \"A\"]\n[White \"Un\"]\n[Black \"Deux\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Nf3 {bien} Nc6 (2... d6 $5) 3. Bb5 1-0\n\n\
[Event \"B\"]\n[White \"Trois\"]\n[Black \"Un\"]\n[Result \"0-1\"]\n\n1. d4 d5 2. c4 0-1\n\n\
[Event \"C\"]\n[White \"Deux\"]\n[Black \"Trois\"]\n[Result \"*\"]\n[FEN \"8/8/8/8/8/5k2/4p3/4K3 w - - 0 1\"]\n[SetUp \"1\"]\n\n1. Kd2 Kf2 *\n\n\
[Event \"D\"]\n[White \"Quatre\"]\n[Black \"Un\"]\n[Result \"1/2-1/2\"]\n[Annotator \"Moi\"]\n\n1. c4 c5 1/2-1/2\n\n\
[Event \"E\"]\n[White \"Cinq\"]\n[Black \"Six\"]\n[Result \"1-0\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n[SetUp \"1\"]\n\n1. e4 Kd7 1-0\n\n";

    fn export_all(db: &Database, ids: impl IntoIterator<Item = u64>) -> String {
        ids.into_iter().map(|id| db.export_pgn(id).unwrap()).collect()
    }

    fn verify_ok(db: &Database) {
        let report = verify::verify(&db.verify_input().unwrap(), 2, &|_, _| {}).unwrap();
        assert_eq!(report.games_with_problems, 0, "{:?}", report.samples);
    }

    #[test]
    fn compactage_garde_les_parties_vivantes() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Ma base");
        let mut db = Database::open(&dir).unwrap();
        db.set_name("Ma base").unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        db.build_position_index(positions::DEFAULT_DEPTH, 1, &|_, _| {}).unwrap();
        // Partie 0 enregistrée deux fois (anciennes versions = place perdue), parties 1 et 3 supprimées.
        let edited = db.export_pgn(0).unwrap().replace("{bien}", "{très bien}");
        db.save_pgn(Some(0), &edited).unwrap();
        let edited = edited.replace("{très bien}", "{excellent}");
        db.save_pgn(Some(0), &edited).unwrap();
        db.set_deleted(&[1, 3], true).unwrap();
        let analysis = |fp: i64| super::super::analyses::StoredAnalysis { fingerprint: fp, engine: "SF".into(), settings: "{}".into(), date: 0, data: vec![1], report: "{}".into() };
        db.save_analyses(&[(1, analysis(1)), (2, analysis(2)), (4, analysis(4))]).unwrap();
        let estimate = db.compaction_estimate();
        assert_eq!(estimate.deleted, 2);
        assert!(estimate.reclaimable > 0);
        let before = export_all(&db, [0, 2, 4]);

        let report = db.compact(2, &|_, _, _| {}).unwrap();
        assert_eq!((report.games_before, report.games_after), (5, 3));
        assert_eq!(report.removed, [(1, 2), (3, 4)]);
        assert_eq!(db.len(), 3);
        assert_eq!(export_all(&db, 0..3), before);
        assert!(db.export_pgn(0).unwrap().contains("{excellent}"));
        // Analyses renumérotées avec leurs parties, celle de la partie retirée disparue.
        assert_eq!(db.analysis_fingerprints().unwrap(), std::collections::HashMap::from([(1, 2), (2, 4)]));
        assert_eq!(db.game(2).unwrap().fen.as_deref(), Some("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1"));
        assert!(db.position_index_ready());
        assert_eq!(db.name(), "Ma base");
        assert_eq!(db.compaction_estimate().reclaimable, 0);
        assert!(!staging_dir(&dir).exists() && !old_dir(&dir).exists());
        verify_ok(&db);
        // Recherche de position : les parties renumérotées sont trouvées.
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        assert_eq!(db.position_hits(fen).unwrap().unwrap().iter().map(|h| h.game).collect::<Vec<_>>(), [0]);
        drop(db);
        // Rouverte : même contenu, rien à rejouer.
        let db = Database::open(&dir).unwrap();
        assert_eq!(export_all(&db, 0..3), before);
        assert!(db.position_index_ready() && db.edited_since_index().is_empty());
        // La base enregistre toujours normalement.
        drop(db);
        let mut db = Database::open(&dir).unwrap();
        let id = db.save_pgn(None, "[White \"Sept\"]\n[Result \"*\"]\n\n1. g3 *\n").unwrap();
        assert_eq!(id, 3);
        verify_ok(&db);
    }

    #[test]
    fn reprise_apres_coupure() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("B");
        Database::open(&dir).unwrap().import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        // Coupure pendant l'écriture de la nouvelle version : elle est abandonnée.
        fs::create_dir_all(staging_dir(&dir)).unwrap();
        fs::write(staging_dir(&dir).join("games.bin"), b"xx").unwrap();
        assert!(recover(&dir).unwrap());
        assert!(!staging_dir(&dir).exists());
        assert_eq!(Database::open(&dir).unwrap().len(), 5);

        // Coupure entre les deux renommages, nouvelle version complète : elle est mise en place.
        {
            let mut db = Database::open(&dir).unwrap();
            db.set_deleted(&[0], true).unwrap();
            let mut c = Compactor::start(&db).unwrap();
            c.copy_next(&db, 100).unwrap();
            c.finish(&db).unwrap();
        }
        build_staging_index(&dir, 1, &|_, _| {}).unwrap();
        fs::rename(&dir, old_dir(&dir)).unwrap();
        assert!(!dir.exists());
        assert!(recover(&dir).unwrap());
        assert!(!old_dir(&dir).exists() && !staging_dir(&dir).exists());
        assert_eq!(Database::open(&dir).unwrap().len(), 4);

        // Coupure après le premier renommage, nouvelle version incomplète : l'ancienne revient.
        fs::rename(&dir, old_dir(&dir)).unwrap();
        fs::create_dir_all(staging_dir(&dir)).unwrap();
        assert!(recover(&dir).unwrap());
        assert_eq!(Database::open(&dir).unwrap().len(), 4);
        assert!(!recover(&dir).unwrap());
        assert_eq!(base_of_work_dir(&staging_dir(&dir)), Some(dir.clone()));
        assert!(is_work_dir_name(".B.chessdb-ancienne") && !is_work_dir_name("B"));
    }

    #[test]
    fn sauvegarde_et_restauration() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Club");
        let mut db = Database::open(&dir).unwrap();
        db.set_name("Club").unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        db.set_deleted(&[2], true).unwrap();
        let before = export_all(&db, 0..5);
        let file = root.path().join("Club 2026-11-17.cdbak");
        let info = db.backup(&file, &|_, _| {}).unwrap();
        assert_eq!((info.name.as_str(), info.games), ("Club", 5));
        assert_eq!(read_backup_info(&file).unwrap().size, fs::metadata(&file).unwrap().len());
        assert!(!temp_beside(&file, "meta").exists());

        // Restauration dans une nouvelle base.
        let copy = root.path().join("Club (restaurée)");
        restore_backup(&file, &copy, Some("Club (restaurée)"), &|_, _| {}).unwrap();
        swap_in(&copy).unwrap();
        let restored = Database::open(&copy).unwrap();
        assert_eq!(export_all(&restored, 0..5), before);
        assert!(restored.header(2).unwrap().deleted);
        assert_eq!(restored.name(), "Club (restaurée)");
        verify_ok(&restored);
        drop(restored);

        // Restauration sur place, base ouverte : retour à l'état sauvegardé.
        db.save_pgn(None, "[White \"Nouveau\"]\n[Result \"*\"]\n\n1. e4 *\n").unwrap();
        assert_eq!(db.len(), 6);
        restore_backup(&file, &dir, None, &|_, _| {}).unwrap();
        db.replace_with_staging().unwrap();
        assert_eq!(db.len(), 5);
        assert_eq!(export_all(&db, 0..5), before);
        verify_ok(&db);

        // Fichier abîmé : refusé, rien n'est remplacé.
        let mut bytes = fs::read(&file).unwrap();
        let n = bytes.len();
        bytes[n - 20] ^= 0xFF;
        let bad = root.path().join("abîmée.cdbak");
        fs::write(&bad, &bytes).unwrap();
        assert!(restore_backup(&bad, &dir, None, &|_, _| {}).unwrap_err().to_string().contains("abîmée"));
        assert!(!staging_dir(&dir).exists());
        fs::write(&bad, b"rien").unwrap();
        assert!(read_backup_info(&bad).is_err());
    }
}
