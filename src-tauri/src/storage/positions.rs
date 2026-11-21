//! Index des positions (`positions.bin`) et ouvertures reconnues (`openings.bin`).
//!
//! Pour chaque partie, chaque position des `depth` premiers demi-coups de la ligne
//! principale est notée avec son hash Zobrist 64 bits ([`openings::hash`]), le numéro de
//! la partie et le demi-coup. La position de départ n'est notée que pour les parties
//! qui partent d'une FEN : toutes les autres la partagent.
//!
//! # `positions.bin` : fichier trié maison
//!
//! - En-tête de 64 octets (voir [`Header`]).
//! - Répertoire : `2^B + 1` décalages `u64` (début de chaque seau dans les données).
//!   Le seau d'une position est formé des `B` bits de poids fort de son hash.
//! - Données : par seau, des groupes triés par hash. Un groupe réunit les parties d'une
//!   même position :
//!   - `u32` : les 31 bits du hash qui suivent ceux du seau, décalés d'un rang, et le bit
//!     0 à 1 si le groupe contient plusieurs parties ;
//!   - une seule partie : `varint partie`, `varint demi-coup` ;
//!   - plusieurs : `varint n`, `varint longueur en octets`, puis n fois
//!     `varint écart avec la partie précédente`, `varint demi-coup` (parties croissantes).
//!
//! Le hash est donc vérifié sur `B + 31` bits (51 bits pour un million de seaux) ; un
//! petit résultat est en plus vérifié par rejeu des parties sur les 64 bits.
//! Une partie qui revient à une position déjà vue n'est notée qu'une fois (premier passage).
//!
//! # `openings.bin`
//!
//! En-tête de 24 octets (`CDBOPN02`, empreinte des coups de la table d'ouvertures,
//! nombre de parties), puis 2 octets par partie : ligne lichess reconnue
//! ([`openings::GameOpening`]).
//!
//! # Construction
//!
//! Depuis `index.bin` et `games.bin` seulement (aucun réimport) : les parties sont
//! rejouées en parallèle, les entrées réparties dans 256 fichiers temporaires selon les
//! 8 premiers bits du hash, puis chaque fichier est trié en mémoire et encodé.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use memmap2::Mmap;
use serde::Serialize;
use shakmaty::Chess;

use super::openings::{self, GameOpening};
use super::record::{FLAG_HAS_FEN, IndexRecord, RECORD_SIZE};
use super::{DbError, Result};
use crate::parser::annot::{read_varint, write_varint};
use crate::parser::{self, movecode};

/// Profondeur par défaut : positions des 60 premiers demi-coups.
pub const DEFAULT_DEPTH: u16 = 60;
/// Profondeur « toutes les positions » (bornée par la longueur maximale d'une partie).
pub const FULL_DEPTH: u16 = u16::MAX;

pub const POSITIONS_FILE: &str = "positions.bin";
pub const OPENINGS_FILE: &str = "openings.bin";
const TMP_SUFFIX: &str = ".tmp";

const MAGIC: &[u8; 8] = b"CDBPOS01";
const OPENINGS_MAGIC: &[u8; 8] = b"CDBOPN02";
/// Octets par partie dans `openings.bin`.
const OPENING_SIZE: usize = 2;
const HEADER_SIZE: usize = 64;
const OPENINGS_HEADER: usize = 24;
const PARTITION_BITS: u32 = 8;
const PARTITIONS: usize = 1 << PARTITION_BITS;
/// Taille d'une entrée dans les fichiers temporaires : hash, partie, demi-coup.
const RAW_ENTRY: usize = 14;
/// Parties traitées d'un bloc par un fil de calcul.
const CHUNK: u64 = 2048;
/// Nombre moyen visé de groupes par seau.
const PER_BUCKET: u64 = 64;
/// En dessous de ce nombre de parties trouvées, chacune est vérifiée par rejeu.
const VERIFY_BELOW: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Header {
    depth: u16,
    bucket_bits: u32,
    /// Nombre de parties de la base au moment de la construction.
    games: u64,
    /// Entrées (partie, demi-coup) et groupes (positions distinctes, à la troncature près).
    entries: u64,
    groups: u64,
    data_len: u64,
    /// Tampon de version du contenu de la base au moment de la construction
    /// (0 pour les index construits avant son introduction, comme les bases d'alors).
    version: u64,
}

impl Header {
    fn to_bytes(self) -> [u8; HEADER_SIZE] {
        let mut b = [0u8; HEADER_SIZE];
        b[0..8].copy_from_slice(MAGIC);
        b[8..10].copy_from_slice(&self.depth.to_le_bytes());
        b[10] = self.bucket_bits as u8;
        b[16..24].copy_from_slice(&self.games.to_le_bytes());
        b[24..32].copy_from_slice(&self.entries.to_le_bytes());
        b[32..40].copy_from_slice(&self.groups.to_le_bytes());
        b[40..48].copy_from_slice(&self.data_len.to_le_bytes());
        b[48..56].copy_from_slice(&self.version.to_le_bytes());
        b
    }

    fn from_bytes(b: &[u8]) -> Option<Header> {
        if b.len() < HEADER_SIZE || &b[0..8] != MAGIC {
            return None;
        }
        let u64_at = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        Some(Header {
            depth: u16::from_le_bytes([b[8], b[9]]),
            bucket_bits: b[10] as u32,
            games: u64_at(16),
            entries: u64_at(24),
            groups: u64_at(32),
            data_len: u64_at(40),
            version: u64_at(48),
        })
    }

    fn dir_len(&self) -> usize {
        ((1usize << self.bucket_bits) + 1) * 8
    }
}

/// Une partie qui atteint la position, et à quel demi-coup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub game: u32,
    pub ply: u16,
}

/// Index des positions projeté en mémoire.
pub struct PositionIndex {
    map: Mmap,
    header: Header,
}

impl PositionIndex {
    /// Ouvre `positions.bin` s'il couvre exactement `games` parties dans la version
    /// `version` du contenu de la base.
    pub fn open(dir: &Path, games: u64, version: u64) -> Option<PositionIndex> {
        Self::open_any(dir).filter(|i| i.header.games == games && i.header.version == version)
    }

    /// Ouvre `positions.bin` quel que soit le contenu qu'il couvre (voir [`Self::games`],
    /// [`Self::version`]) : la base décide s'il reste utilisable avec un [`PositionDelta`].
    pub fn open_any(dir: &Path) -> Option<PositionIndex> {
        let file = File::open(dir.join(POSITIONS_FILE)).ok()?;
        // SAFETY : le fichier n'est remplacé que par renommage, après libération de la projection.
        let map = unsafe { Mmap::map(&file).ok()? };
        let header = Header::from_bytes(&map)?;
        if !header_fits(&header, map.len() as u64) {
            return None;
        }
        Some(PositionIndex { map, header })
    }

    /// Nombre de parties de la base lors de la construction.
    pub fn games(&self) -> u64 {
        self.header.games
    }

    /// Version du contenu de la base lors de la construction.
    pub fn version(&self) -> u64 {
        self.header.version
    }

    pub fn depth(&self) -> u16 {
        self.header.depth
    }

    pub fn entries(&self) -> u64 {
        self.header.entries
    }

    pub fn groups(&self) -> u64 {
        self.header.groups
    }

    pub fn file_size(&self) -> u64 {
        self.map.len() as u64
    }

    /// Parties (croissantes) dont la ligne principale passe par la position de hash `hash`.
    pub fn lookup(&self, hash: u64) -> Vec<Hit> {
        let bits = self.header.bucket_bits;
        let bucket = (hash >> (64 - bits)) as usize;
        let dir = &self.map[HEADER_SIZE..HEADER_SIZE + self.header.dir_len()];
        let off = |i: usize| u64::from_le_bytes(dir[i * 8..i * 8 + 8].try_into().unwrap()) as usize;
        let data = &self.map[HEADER_SIZE + self.header.dir_len()..];
        let (Some(bytes), want) = (data.get(off(bucket)..off(bucket + 1)), check_bits(hash, bits)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut p = 0;
        while p + 4 <= bytes.len() {
            let word = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
            p += 4;
            let check = word >> 1;
            if word & 1 == 0 {
                let (Some(game), Some(ply)) = (read_varint(bytes, &mut p), read_varint(bytes, &mut p)) else { break };
                if check == want {
                    out.push(Hit { game: game as u32, ply: ply as u16 });
                }
            } else {
                let (Some(n), Some(len)) = (read_varint(bytes, &mut p), read_varint(bytes, &mut p)) else { break };
                let end = p + len as usize;
                if check == want {
                    let mut game = 0u64;
                    out.reserve(n as usize);
                    for _ in 0..n {
                        let (Some(d), Some(ply)) = (read_varint(bytes, &mut p), read_varint(bytes, &mut p)) else { break };
                        game += d;
                        out.push(Hit { game: game as u32, ply: ply as u16 });
                    }
                }
                p = end;
            }
            if check > want {
                break; // groupes triés : la position n'est pas plus loin
            }
        }
        // Plusieurs hashes complets peuvent partager les mêmes 51 bits : groupes voisins.
        if out.windows(2).any(|w| w[0].game >= w[1].game) {
            out.sort_unstable_by_key(|h| (h.game, h.ply));
            out.dedup_by_key(|h| h.game);
        }
        out
    }
}

impl PositionIndex {
    /// Clé de groupe d'un hash, telle que la donne [`Self::for_each_group`].
    pub fn group_key(&self, hash: u64) -> u64 {
        hash >> (33 - self.header.bucket_bits)
    }

    /// Parcourt toutes les positions dans l'ordre du fichier : clé de `B + 31` bits
    /// (seau puis bits de contrôle) et parties (outils de mesure).
    pub fn for_each_group(&self, mut f: impl FnMut(u64, &[Hit])) {
        let bits = self.header.bucket_bits;
        let dir = &self.map[HEADER_SIZE..HEADER_SIZE + self.header.dir_len()];
        let off = |i: usize| u64::from_le_bytes(dir[i * 8..i * 8 + 8].try_into().unwrap()) as usize;
        let data = &self.map[HEADER_SIZE + self.header.dir_len()..];
        let mut hits = Vec::new();
        for bucket in 0..1usize << bits {
            let bytes = &data[off(bucket)..off(bucket + 1)];
            let mut p = 0;
            while p + 4 <= bytes.len() {
                let word = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
                p += 4;
                hits.clear();
                let n = if word & 1 == 0 {
                    1
                } else {
                    let n = read_varint(bytes, &mut p).unwrap_or(0);
                    read_varint(bytes, &mut p);
                    n
                };
                let mut game = 0u64;
                for _ in 0..n {
                    let (Some(d), Some(ply)) = (read_varint(bytes, &mut p), read_varint(bytes, &mut p)) else { return };
                    game = if word & 1 == 0 { d } else { game + d };
                    hits.push(Hit { game: game as u32, ply: ply as u16 });
                }
                f(((bucket as u64) << 31) | (word >> 1) as u64, &hits);
            }
        }
    }
}

fn header_fits(h: &Header, file_len: u64) -> bool {
    (PARTITION_BITS..=30).contains(&h.bucket_bits) && file_len == (HEADER_SIZE + h.dir_len()) as u64 + h.data_len
}

/// État de l'index d'une base (fenêtre Maintenance).
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    /// Les fichiers de l'index existent.
    pub present: bool,
    /// L'index couvre le contenu actuel et sert aux recherches.
    pub up_to_date: bool,
    /// Pourquoi l'index n'est pas à jour (absent, base modifiée…), sinon `None`.
    pub reason: Option<String>,
    /// Parties couvertes par l'index, profondeur en demi-coups, entrées, positions distinctes.
    pub games: u64,
    pub depth: u16,
    pub entries: u64,
    pub groups: u64,
    /// Taille de `positions.bin` et `openings.bin`, en octets.
    pub size: u64,
    /// Date de construction (millisecondes depuis 1970, heure du fichier).
    pub built_at: Option<u64>,
}

/// État de l'index du dossier `dir` pour une base de `games` parties en version `version`.
pub fn status(dir: &Path, games: u64, version: u64, ready: bool) -> IndexStatus {
    let mut s = IndexStatus { up_to_date: ready, ..Default::default() };
    let path = dir.join(POSITIONS_FILE);
    let opening_size = fs::metadata(dir.join(OPENINGS_FILE)).map_or(0, |m| m.len());
    let Ok(meta) = fs::metadata(&path) else {
        s.reason = (!ready).then(|| "L'index n'a pas encore été construit.".to_owned());
        return s;
    };
    s.present = true;
    s.size = meta.len() + opening_size;
    s.built_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64);
    let mut head = [0u8; HEADER_SIZE];
    let header = File::open(&path).and_then(|mut f| f.read_exact(&mut head)).ok().and_then(|_| Header::from_bytes(&head));
    let Some(h) = header else {
        s.reason = Some("Le fichier de l'index est illisible.".into());
        return s;
    };
    (s.games, s.depth, s.entries, s.groups) = (h.games, h.depth, h.entries, h.groups);
    if ready {
        return s;
    }
    s.reason = Some(if !header_fits(&h, meta.len()) {
        "Le fichier de l'index est incomplet ou abîmé.".into()
    } else if h.games != games {
        format!("L'index couvre {} parties, la base en compte {} : des parties ont été ajoutées ou retirées.", h.games, games)
    } else if h.version != version {
        "La base a été modifiée depuis la construction de l'index.".into()
    } else if opening_size == 0 {
        "Les ouvertures reconnues manquent.".into()
    } else {
        "La table des ouvertures du programme a changé depuis la construction de l'index.".into()
    });
    s
}

/// Supprime les fichiers de l'index (et ceux d'une construction interrompue).
pub fn remove(dir: &Path) -> Result<()> {
    for name in [POSITIONS_FILE, OPENINGS_FILE] {
        for file in [name.to_owned(), format!("{name}{TMP_SUFFIX}")] {
            match fs::remove_file(dir.join(file)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
    }
    let _ = fs::remove_dir_all(dir.join("positions.build"));
    Ok(())
}

/// Les 31 bits du hash qui suivent les `bits` bits du seau.
#[inline]
fn check_bits(hash: u64, bits: u32) -> u32 {
    ((hash << bits) >> 33) as u32
}

/// Ouvertures reconnues de toutes les parties, projetées en mémoire.
pub struct OpeningsIndex {
    map: Mmap,
}

impl OpeningsIndex {
    /// Ouvre `openings.bin` s'il couvre `games` parties et date des tables actuelles.
    pub fn open(dir: &Path, games: u64) -> Option<OpeningsIndex> {
        let file = File::open(dir.join(OPENINGS_FILE)).ok()?;
        // SAFETY : comme pour `positions.bin`.
        let map = unsafe { Mmap::map(&file).ok()? };
        if map.len() < OPENINGS_HEADER || &map[0..8] != OPENINGS_MAGIC {
            return None;
        }
        let fp = u64::from_le_bytes(map[8..16].try_into().unwrap());
        let n = u64::from_le_bytes(map[16..24].try_into().unwrap());
        if fp != openings::table().fingerprint
            || n != games
            || map.len() as u64 != OPENINGS_HEADER as u64 + OPENING_SIZE as u64 * n
        {
            return None;
        }
        Some(OpeningsIndex { map })
    }

    pub fn get(&self, game: u64) -> GameOpening {
        let i = OPENINGS_HEADER + game as usize * OPENING_SIZE;
        match self.map.get(i..i + OPENING_SIZE) {
            Some(b) => GameOpening { id: u16::from_le_bytes([b[0], b[1]]) },
            None => GameOpening::default(),
        }
    }
}

/// Bilan d'une construction.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildReport {
    pub games: u64,
    pub depth: u16,
    pub entries: u64,
    pub groups: u64,
    pub file_size: u64,
    pub elapsed_ms: u64,
    /// Rejeu des parties et répartition, puis tri et écriture.
    pub replay_ms: u64,
    pub sort_ms: u64,
}

/// Ce qu'il faut pour construire l'index d'une base : son dossier, son nombre de
/// parties et les FEN de départ des parties qui en ont une.
pub struct BuildInput {
    pub dir: PathBuf,
    pub games: u64,
    /// Tampon de version du contenu, recopié dans l'en-tête de l'index.
    pub version: u64,
    /// Octets utiles de `games.bin` (les parties remplacées n'y sont plus dans l'ordre).
    pub games_len: u64,
    pub fens: HashMap<u32, String>,
}

fn corrupt(msg: impl Into<String>) -> DbError {
    DbError::Corrupt(msg.into())
}

fn map_prefix(path: &Path, len: u64) -> Result<Option<Mmap>> {
    if len == 0 {
        return Ok(None);
    }
    let file = File::open(path)?;
    // SAFETY : lecture seule ; l'import attend la fin d'une construction (voir commands).
    let map = unsafe { Mmap::map(&file)? };
    if (map.len() as u64) < len {
        return Err(corrupt(format!("{} plus court que prévu", path.display())));
    }
    Ok(Some(map))
}

/// Hashes des positions de la ligne principale d'une partie, du départ (indice 0) au
/// demi-coup `max_ply` au plus.
pub(crate) fn game_hashes(start: Chess, moves: &[u8], max_ply: usize, out: &mut Vec<u64>) {
    out.clear();
    let mut pos = start;
    out.push(openings::hash(&pos));
    for &code in moves.iter().take(max_ply) {
        let next = if code == movecode::NULL_MOVE {
            movecode::play_null(&pos)
        } else {
            movecode::decode_move(&pos, code).map(|m| {
                let mut p = pos.clone();
                shakmaty::Position::play_unchecked(&mut p, m);
                p
            })
        };
        match next {
            Some(p) => pos = p,
            None => break,
        }
        out.push(openings::hash(&pos));
    }
}

/// Entrées d'une partie dans l'index : `emit(hash, demi-coup)` pour chaque position des
/// `depth` premiers demi-coups (premier passage seulement ; la position de départ
/// seulement pour une partie partant d'une FEN). Renvoie l'ouverture reconnue.
fn game_entries(
    start: Chess,
    has_fen: bool,
    moves: &[u8],
    depth: u16,
    hashes: &mut Vec<u64>,
    seen: &mut Vec<u64>,
    mut emit: impl FnMut(u64, u16) -> io::Result<()>,
) -> io::Result<GameOpening> {
    let scan = (depth as usize).max(openings::table().max_plies as usize);
    game_hashes(start, moves, scan, hashes);
    let opening = if has_fen { GameOpening::default() } else { openings::recognize(hashes.iter().copied()) };
    seen.clear();
    let first_ply = if has_fen { 0 } else { 1 };
    for (ply, &h) in hashes.iter().enumerate().take(depth as usize + 1).skip(first_ply) {
        if seen.contains(&h) {
            continue;
        }
        seen.push(h);
        emit(h, ply as u16)?;
    }
    Ok(opening)
}

/// Parties enregistrées, supprimées ou ajoutées depuis la construction de l'index : leurs
/// entrées dans `positions.bin` (et `openings.bin`) ne valent plus. Elles sont rejouées
/// et tenues en mémoire ; l'index complet est reconstruit au compactage ou à la demande.
#[derive(Debug, Default)]
pub struct PositionDelta {
    games: HashSet<u32>,
    hits: HashMap<u64, Vec<Hit>>,
    openings: HashMap<u32, GameOpening>,
}

impl PositionDelta {
    /// Ajoute la partie `id` telle qu'elle est maintenant (`start` : `None` si sa FEN
    /// de départ est illisible ; elle n'a alors aucune entrée).
    pub fn add_game(&mut self, id: u32, start: Option<Chess>, has_fen: bool, moves: &[u8], depth: u16) {
        self.games.insert(id);
        let Some(start) = start else {
            self.openings.insert(id, GameOpening::default());
            return;
        };
        let (mut hashes, mut seen) = (Vec::new(), Vec::new());
        let hits = &mut self.hits;
        let opening = game_entries(start, has_fen, moves, depth, &mut hashes, &mut seen, |h, ply| {
            hits.entry(h).or_default().push(Hit { game: id, ply });
            Ok(())
        })
        .unwrap_or_default();
        self.openings.insert(id, opening);
    }

    /// Nombre de parties rejouées.
    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    pub fn contains(&self, id: u32) -> bool {
        self.games.contains(&id)
    }

    /// Numéros des parties rejouées.
    pub fn games(&self) -> &HashSet<u32> {
        &self.games
    }

    /// Résultat de `positions.bin` pour `hash`, corrigé : anciennes entrées des parties
    /// rejouées écartées, nouvelles ajoutées ; parties croissantes.
    pub fn apply(&self, hash: u64, mut hits: Vec<Hit>) -> Vec<Hit> {
        if self.games.is_empty() {
            return hits;
        }
        hits.retain(|h| !self.games.contains(&h.game));
        if let Some(extra) = self.hits.get(&hash) {
            hits.extend_from_slice(extra);
            hits.sort_unstable_by_key(|h| (h.game, h.ply));
        }
        hits
    }

    /// Ouverture reconnue d'une partie rejouée.
    pub fn opening(&self, id: u32) -> Option<GameOpening> {
        self.openings.get(&id).copied()
    }
}

/// Construit `positions.bin.tmp` et `openings.bin.tmp` dans `out_dir` (voir [`commit`]).
/// `progress(parties traitées, total)` est appelé au fil du rejeu.
pub fn build(
    input: &BuildInput,
    out_dir: &Path,
    depth: u16,
    threads: usize,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<BuildReport> {
    let start = Instant::now();
    let games = input.games;
    let index_map = map_prefix(&input.dir.join("index.bin"), games * RECORD_SIZE as u64)?;
    let index: &[u8] = index_map.as_deref().unwrap_or(&[]);
    let games_map = map_prefix(&input.dir.join("games.bin"), input.games_len)?;
    let moves_all: &[u8] = games_map.as_deref().unwrap_or(&[]);

    let work = out_dir.join("positions.build");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)?;
    let result = build_inner(input, out_dir, &work, depth, threads.max(1), progress, index, moves_all, start);
    let _ = fs::remove_dir_all(&work);
    result
}

#[allow(clippy::too_many_arguments)]
fn build_inner(
    input: &BuildInput,
    out_dir: &Path,
    work: &Path,
    depth: u16,
    threads: usize,
    progress: &(dyn Fn(u64, u64) + Sync),
    index: &[u8],
    moves_all: &[u8],
    start: Instant,
) -> Result<BuildReport> {
    let games = input.games;
    let partitions: Vec<Mutex<BufWriter<File>>> = (0..PARTITIONS)
        .map(|p| Ok(Mutex::new(BufWriter::with_capacity(1 << 16, File::create(work.join(format!("{p:03}.raw")))?))))
        .collect::<io::Result<_>>()?;
    let next = AtomicU64::new(0);
    let done = AtomicU64::new(0);
    let raw_entries = AtomicU64::new(0);
    let table = openings::table();

    // 1. Rejeu des parties, en parallèle, et répartition des entrées par partition.
    let chunks: Vec<(u64, Vec<GameOpening>)> = std::thread::scope(|s| -> Result<Vec<_>> {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| -> Result<Vec<(u64, Vec<GameOpening>)>> {
                    let mut local: Vec<Vec<u8>> = (0..PARTITIONS).map(|_| Vec::with_capacity(1 << 14)).collect();
                    let mut results = Vec::new();
                    let mut hashes = Vec::with_capacity(256);
                    let mut seen: Vec<u64> = Vec::with_capacity(256);
                    let mut count = 0u64;
                    loop {
                        let first = next.fetch_add(CHUNK, Ordering::Relaxed);
                        if first >= games {
                            break;
                        }
                        let last = (first + CHUNK).min(games);
                        let mut ops = Vec::with_capacity((last - first) as usize);
                        for id in first..last {
                            let o = id as usize * RECORD_SIZE;
                            let rec = IndexRecord::from_bytes(&index[o..o + RECORD_SIZE]);
                            let moves = moves_all.get(rec.offset as usize..rec.moves_end() as usize).unwrap_or(&[]);
                            let has_fen = rec.flags & FLAG_HAS_FEN != 0;
                            let start_pos = if has_fen {
                                match input.fens.get(&(id as u32)).map(|f| parser::position_from_fen(f)) {
                                    Some(Ok(p)) => p,
                                    _ => {
                                        ops.push(GameOpening::default());
                                        continue;
                                    }
                                }
                            } else {
                                Chess::default()
                            };
                            let opening = game_entries(start_pos, has_fen, moves, depth, &mut hashes, &mut seen, |h, ply| {
                                let part = (h >> (64 - PARTITION_BITS)) as usize;
                                let buf = &mut local[part];
                                buf.extend_from_slice(&h.to_le_bytes());
                                buf.extend_from_slice(&(id as u32).to_le_bytes());
                                buf.extend_from_slice(&ply.to_le_bytes());
                                count += 1;
                                if buf.len() >= (1 << 16) - RAW_ENTRY {
                                    partitions[part].lock().unwrap().write_all(buf)?;
                                    buf.clear();
                                }
                                Ok(())
                            })?;
                            ops.push(opening);
                        }
                        results.push((first, ops));
                        let d = done.fetch_add(last - first, Ordering::Relaxed) + (last - first);
                        progress(d, games);
                    }
                    for (p, buf) in local.iter().enumerate() {
                        if !buf.is_empty() {
                            partitions[p].lock().unwrap().write_all(buf)?;
                        }
                    }
                    raw_entries.fetch_add(count, Ordering::Relaxed);
                    Ok(results)
                })
            })
            .collect();
        let mut all = Vec::new();
        for w in workers {
            all.extend(w.join().map_err(|_| corrupt("construction de l'index interrompue"))??);
        }
        Ok(all)
    })?;
    for p in partitions {
        p.into_inner().unwrap().flush()?;
    }
    let replay_ms = start.elapsed().as_millis() as u64;

    // Ouvertures reconnues, dans l'ordre des parties.
    let mut ops = vec![GameOpening::default(); games as usize];
    for (first, list) in chunks {
        for (i, o) in list.into_iter().enumerate() {
            ops[first as usize + i] = o;
        }
    }
    let mut ow = BufWriter::new(File::create(out_dir.join(format!("{OPENINGS_FILE}{TMP_SUFFIX}")))?);
    ow.write_all(OPENINGS_MAGIC)?;
    ow.write_all(&table.fingerprint.to_le_bytes())?;
    ow.write_all(&games.to_le_bytes())?;
    for o in &ops {
        ow.write_all(&o.id.to_le_bytes())?;
    }
    ow.flush()?;
    ow.get_ref().sync_data()?;
    drop(ow);

    // 2. Tri de chaque partition et encodage, par lots de `threads` partitions.
    let sort_start = Instant::now();
    let raw = raw_entries.load(Ordering::Relaxed);
    let bits = (raw / PER_BUCKET).max(1).next_power_of_two().trailing_zeros().clamp(PARTITION_BITS, 30);
    let per_part = 1usize << (bits - PARTITION_BITS);
    let mut header =
        Header { depth, bucket_bits: bits, games, entries: 0, groups: 0, data_len: 0, version: input.version };
    let path = out_dir.join(format!("{POSITIONS_FILE}{TMP_SUFFIX}"));
    let mut out = BufWriter::with_capacity(1 << 20, File::create(&path)?);
    out.write_all(&[0u8; HEADER_SIZE])?;
    out.write_all(&vec![0u8; header.dir_len()])?;
    let mut directory: Vec<u64> = Vec::with_capacity((1 << bits) + 1);
    let mut p = 0;
    while p < PARTITIONS {
        let batch: Vec<usize> = (p..(p + threads).min(PARTITIONS)).collect();
        let encoded: Vec<Result<Encoded>> = std::thread::scope(|s| {
            let hs: Vec<_> = batch.iter().map(|&q| s.spawn(move || encode_partition(&work.join(format!("{q:03}.raw")), bits))).collect();
            hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(corrupt("tri interrompu")))).collect()
        });
        for (q, enc) in batch.iter().zip(encoded) {
            let enc = enc?;
            debug_assert_eq!(enc.buckets.len(), per_part);
            for b in &enc.buckets {
                directory.push(header.data_len + b);
            }
            out.write_all(&enc.bytes)?;
            header.data_len += enc.bytes.len() as u64;
            header.entries += enc.entries;
            header.groups += enc.groups;
            let _ = fs::remove_file(work.join(format!("{q:03}.raw")));
        }
        p += batch.len();
    }
    directory.push(header.data_len);
    out.flush()?;
    let mut file = out.into_inner().map_err(|e| e.into_error())?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&header.to_bytes())?;
    let mut dir_bytes = Vec::with_capacity(header.dir_len());
    for d in &directory {
        dir_bytes.extend_from_slice(&d.to_le_bytes());
    }
    file.write_all(&dir_bytes)?;
    file.sync_data()?;
    let file_size = file.metadata()?.len();

    Ok(BuildReport {
        games,
        depth,
        entries: header.entries,
        groups: header.groups,
        file_size,
        elapsed_ms: start.elapsed().as_millis() as u64,
        replay_ms,
        sort_ms: sort_start.elapsed().as_millis() as u64,
    })
}

struct Encoded {
    bytes: Vec<u8>,
    /// Début de chaque seau de la partition, relatif au début de la partition.
    buckets: Vec<u64>,
    entries: u64,
    groups: u64,
}

fn encode_partition(path: &Path, bits: u32) -> Result<Encoded> {
    let mut raw = Vec::new();
    BufReader::new(File::open(path)?).read_to_end(&mut raw)?;
    let mut items: Vec<(u64, u32, u16)> = raw
        .chunks_exact(RAW_ENTRY)
        .map(|c| {
            (
                u64::from_le_bytes(c[0..8].try_into().unwrap()),
                u32::from_le_bytes(c[8..12].try_into().unwrap()),
                u16::from_le_bytes([c[12], c[13]]),
            )
        })
        .collect();
    drop(raw);
    items.sort_unstable();

    let per_part = 1usize << (bits - PARTITION_BITS);
    let part_first_bucket = items.first().map_or(0, |i| ((i.0 >> (64 - bits)) as usize) & !(per_part - 1));
    let mut enc = Encoded { bytes: Vec::with_capacity(items.len() * 7), buckets: Vec::with_capacity(per_part), entries: 0, groups: 0 };
    let mut group: Vec<(u32, u16)> = Vec::new();
    let mut body = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let key = items[i].0 >> (33 - bits);
        let bucket = (items[i].0 >> (64 - bits)) as usize - part_first_bucket;
        while enc.buckets.len() <= bucket {
            enc.buckets.push(enc.bytes.len() as u64);
        }
        group.clear();
        while i < items.len() && items[i].0 >> (33 - bits) == key {
            group.push((items[i].1, items[i].2));
            i += 1;
        }
        // Plusieurs hashes de mêmes 51 bits : un seul groupe, chaque partie une fois.
        group.sort_unstable();
        group.dedup_by_key(|g| g.0);
        let check = check_bits(items[i - 1].0, bits);
        if group.len() == 1 {
            enc.bytes.extend_from_slice(&(check << 1).to_le_bytes());
            write_varint(&mut enc.bytes, group[0].0 as u64);
            write_varint(&mut enc.bytes, group[0].1 as u64);
        } else {
            body.clear();
            let mut prev = 0u32;
            for &(g, ply) in &group {
                write_varint(&mut body, (g - prev) as u64);
                write_varint(&mut body, ply as u64);
                prev = g;
            }
            enc.bytes.extend_from_slice(&((check << 1) | 1).to_le_bytes());
            write_varint(&mut enc.bytes, group.len() as u64);
            write_varint(&mut enc.bytes, body.len() as u64);
            enc.bytes.extend_from_slice(&body);
        }
        enc.entries += group.len() as u64;
        enc.groups += 1;
    }
    while enc.buckets.len() < per_part {
        enc.buckets.push(enc.bytes.len() as u64);
    }
    Ok(enc)
}

/// Remplace les fichiers de l'index par ceux construits par [`build`]. Les projections
/// de l'ancien index doivent être libérées avant (Windows refuse de remplacer un
/// fichier projeté).
pub fn commit(dir: &Path) -> Result<()> {
    for name in [OPENINGS_FILE, POSITIONS_FILE] {
        let tmp = dir.join(format!("{name}{TMP_SUFFIX}"));
        if tmp.exists() {
            fs::rename(&tmp, dir.join(name))?;
        }
    }
    Ok(())
}

/// Vérifie par rejeu que chaque partie trouvée atteint bien la position (hash complet).
pub fn verify(hits: &mut Vec<Hit>, hash: u64, game_hashes_at: impl Fn(u32, u16) -> Option<u64>) {
    if hits.len() < VERIFY_BELOW {
        hits.retain(|h| game_hashes_at(h.game, h.ply) == Some(hash));
    }
}

/// Hash de la position d'une partie au demi-coup `ply` (rejeu depuis `start`).
pub fn hash_at(start: Chess, moves: &[u8], ply: u16) -> Option<u64> {
    let mut hashes = Vec::with_capacity(ply as usize + 1);
    game_hashes(start, moves, ply as usize, &mut hashes);
    hashes.get(ply as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;
    use shakmaty::san::San;
    use shakmaty::{Position, fen::Fen};

    fn pos_after(sans: &[&str]) -> Chess {
        let mut pos = Chess::default();
        for s in sans {
            let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
            pos.play_unchecked(m);
        }
        pos
    }

    const PGN: &str = "[White \"A\"]\n[Result \"1-0\"]\n\n1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1-0\n\n\
        [White \"B\"]\n[Result \"0-1\"]\n\n1. Nf3 d6 2. e4 c5 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 6. Be3 0-1\n\n\
        [White \"C\"]\n[Result \"1/2-1/2\"]\n\n1. d4 Nf6 2. Bf4 g6 3. Nf3 Nh5 4. Bg5 Nf6 5. Bf4 Nh5 1/2-1/2\n\n\
        [White \"D\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n[SetUp \"1\"]\n[Result \"*\"]\n\n1. e4 Kd7 *\n";

    fn base() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        db.build_position_index(DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        (dir, db)
    }

    #[test]
    fn transpositions_et_premier_passage() {
        let (_d, db) = base();
        let idx = db.position_index().unwrap();
        // Najdorf : parties 0 (demi-coup 10) et 1 (demi-coup 10, autre ordre de coups).
        let najdorf = openings::hash(&pos_after(&["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6"]));
        assert_eq!(idx.lookup(najdorf), [Hit { game: 0, ply: 10 }, Hit { game: 1, ply: 10 }]);
        // Position répétée dans la partie 2 : notée une fois, au premier passage (demi-coup 4).
        let rep = openings::hash(&pos_after(&["d4", "Nf6", "Bf4", "g6", "Nf3", "Nh5"]));
        assert_eq!(idx.lookup(rep), [Hit { game: 2, ply: 6 }]);
        let rep4 = openings::hash(&pos_after(&["d4", "Nf6", "Bf4", "g6"]));
        assert_eq!(idx.lookup(rep4), [Hit { game: 2, ply: 4 }]);
        // Partie partant d'une FEN : sa position de départ est notée (demi-coup 0).
        let fen: Fen = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1".parse().unwrap();
        let start: Chess = fen.into_position(shakmaty::CastlingMode::Standard).unwrap();
        assert_eq!(idx.lookup(openings::hash(&start)), [Hit { game: 3, ply: 0 }]);
        // Position absente.
        assert!(idx.lookup(openings::hash(&pos_after(&["a4", "a5"]))).is_empty());
        assert_eq!(idx.depth(), DEFAULT_DEPTH);
    }

    #[test]
    fn ouvertures_reconnues_et_eco_deduit() {
        let (_d, db) = base();
        let h = db.header(0).unwrap();
        assert_eq!(h.eco, "B90");
        assert!(h.eco_deduced);
        let najdorf = "Sicilian Defense: Najdorf Variation";
        assert!(h.opening == najdorf || h.opening_detail == najdorf, "{} / {}", h.opening, h.opening_detail);
        let london = db.header(2).unwrap();
        // 1. d4 Cf6 2. Ff4 g6 3. Cf3 Ch5 : la dernière position connue de la table.
        assert!(!london.opening.is_empty());
        assert!(london.eco.starts_with('A') || london.eco.starts_with('D'), "{}", london.eco);
        // Partie partant d'une FEN : aucune ouverture.
        assert_eq!(db.header(3).unwrap().opening, "");
    }

    #[test]
    fn profondeur_limitee() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        db.build_position_index(4, 1, &|_, _| {}).unwrap();
        let idx = db.position_index().unwrap();
        // Parties 0 et 1 (1. Cf3 d6 2. e4 c5 transpose).
        assert_eq!(idx.lookup(openings::hash(&pos_after(&["e4", "c5", "Nf3", "d6"]))).len(), 2);
        assert!(idx.lookup(openings::hash(&pos_after(&["e4", "c5", "Nf3", "d6", "d4"]))).is_empty());
        // Les ouvertures sont reconnues au-delà de la profondeur de l'index.
        assert_eq!(db.header(0).unwrap().eco, "B90");
    }

    #[test]
    fn index_perime_apres_import() {
        let (_d, mut db) = base();
        assert!(db.position_index().is_some());
        db.import_pgn(&b"[White \"E\"]\n\n1. e4 c5 *\n"[..], |_| {}).unwrap();
        assert!(db.position_index().is_none());
        db.build_position_index(DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        let after_c5 = openings::hash(&pos_after(&["e4", "c5"]));
        assert_eq!(db.position_index().unwrap().lookup(after_c5), [Hit { game: 0, ply: 2 }, Hit { game: 4, ply: 2 }]);
    }
}
