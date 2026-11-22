//! Vérification d'une base (fenêtre Maintenance).
//!
//! Relit toutes les parties directement dans les fichiers, en parallèle et hors du
//! verrou de la base (comme la construction de l'index) :
//! - chaque enregistrement de `index.bin` : coups et entrée `extras.bin` lisibles dans
//!   les octets utiles des fichiers (une partie enregistrée n'est plus à la suite de la
//!   précédente), numéros de noms connus, résultat et code ECO valides, FEN de départ
//!   présente et lisible ;
//! - chaque coup de la ligne principale, rejoué depuis la position de départ.
//!
//! Puis, si l'index des positions est à jour, un échantillon de parties réparties dans
//! la base : chacune de leurs positions doit y figurer, et l'ouverture reconnue doit
//! être celle que donne la table.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use memmap2::Mmap;
use serde::Serialize;
use shakmaty::Chess;

use super::openings;
use super::positions::{self, BuildInput, OpeningsIndex, PositionIndex};
use super::record::{FLAG_HAS_FEN, IndexRecord, RECORD_SIZE};
use super::{DbError, Result};
use crate::parser::annot::read_varint;
use crate::parser::{self, movecode};

const CHUNK: u64 = 4096;
const MAX_SAMPLES: usize = 50;
/// Parties contrôlées dans l'index des positions.
const INDEX_SAMPLE: u64 = 1000;

/// Ce qu'il faut pour vérifier une base hors de son verrou.
pub struct VerifyInput {
    /// Dossier, nombre de parties, version du contenu, FEN de départ.
    pub index: BuildInput,
    /// Nombre de joueurs, de tournois et de lieux connus.
    pub names: [u32; 3],
    /// L'index des positions est à jour (il est alors contrôlé).
    pub index_ready: bool,
    /// Parties enregistrées depuis la construction de l'index : leurs entrées y sont
    /// périmées (la base les rejoue en mémoire), elles ne sont pas contrôlées.
    pub edited: HashSet<u32>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub games: u64,
    /// Parties où un problème a été trouvé, et les premiers messages.
    pub games_with_problems: u64,
    pub samples: Vec<String>,
    /// Parties contrôlées dans l'index des positions, et celles qui n'y sont pas conformes.
    pub index_checked: u64,
    pub index_problems: u64,
    /// Ce qu'il est advenu du contrôle de l'index (non fait s'il est absent ou périmé).
    pub index_note: String,
    pub elapsed_ms: u64,
}

fn map_all(path: &Path) -> Result<Option<Mmap>> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if file.metadata()?.len() == 0 {
        return Ok(None);
    }
    // SAFETY : lecture seule ; un import attend la fin de la vérification (voir commands).
    Ok(Some(unsafe { Mmap::map(&file)? }))
}

struct Files<'a> {
    index: &'a [u8],
    games: &'a [u8],
    extras: &'a [u8],
}

impl Files<'_> {
    fn record(&self, id: u64) -> IndexRecord {
        let o = id as usize * RECORD_SIZE;
        IndexRecord::from_bytes(&self.index[o..o + RECORD_SIZE])
    }
}

/// Problème de la partie `id`, ou `None` si elle est saine.
fn check_game(id: u64, f: &Files, input: &VerifyInput) -> Option<String> {
    let rec = f.record(id);
    let useful = f.games.get(..input.index.games_len as usize).unwrap_or(f.games);
    let Some(moves) = useful.get(rec.offset as usize..rec.moves_end() as usize) else {
        return Some(crate::msg!("backend.db.verify.movesBeyond").into());
    };
    let mut p = rec.extras as usize;
    let entry = read_varint(f.extras, &mut p).and_then(|len| f.extras.get(p..p + len as usize));
    let Some(entry) = entry else {
        return Some(crate::msg!("backend.db.verify.extrasTruncated").into());
    };
    let mut q = 0;
    let tags_ok = read_varint(entry, &mut q).is_some_and(|n| (0..n * 2).all(|_| read_varint(entry, &mut q).is_some()));
    if !tags_ok {
        return Some(crate::msg!("backend.db.verify.extraTagsUnreadable").into());
    }
    let [players, events, sites] = input.names;
    if rec.white_id > players || rec.black_id > players || rec.event_id > events || rec.site_id > sites {
        return Some(crate::msg!("backend.db.verify.unknownName").into());
    }
    if rec.result > 3 || rec.eco > 500 {
        return Some(crate::msg!("backend.db.verify.badResultOrEco").into());
    }
    let mut pos = if rec.flags & FLAG_HAS_FEN != 0 {
        match input.index.fens.get(&(id as u32)).map(|fen| parser::position_from_fen(fen)) {
            Some(Ok(p)) => p,
            Some(Err(e)) => return Some(crate::msg!("backend.db.verify.fenUnreadable", error = e.to_string())),
            None => return Some(crate::msg!("backend.db.verify.fenMissing").into()),
        }
    } else {
        Chess::default()
    };
    for (i, &code) in moves.iter().enumerate() {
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
            None => return Some(crate::msg!("backend.db.verify.moveUnreadable", ply = i + 1)),
        }
    }
    None
}

/// Vérifie la base décrite par `input`. `progress(parties vérifiées, total)`.
pub fn verify(input: &VerifyInput, threads: usize, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<VerifyReport> {
    let start = Instant::now();
    let dir = &input.index.dir;
    let games = input.index.games;
    let index_map = map_all(&dir.join("index.bin"))?;
    let index: &[u8] = index_map.as_deref().unwrap_or(&[]);
    if (index.len() as u64) < games * RECORD_SIZE as u64 {
        return Err(DbError::Corrupt(crate::msg!("backend.db.detail.indexShort", games = games)));
    }
    let games_map = map_all(&dir.join("games.bin"))?;
    let extras_map = map_all(&dir.join("extras.bin"))?;
    let files = Files { index, games: games_map.as_deref().unwrap_or(&[]), extras: extras_map.as_deref().unwrap_or(&[]) };

    // 1. Toutes les parties, en parallèle.
    let next = AtomicU64::new(0);
    let done = AtomicU64::new(0);
    let results: Vec<(u64, Vec<(u64, String)>)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads.max(1))
            .map(|_| {
                s.spawn(|| {
                    let (mut count, mut samples) = (0u64, Vec::new());
                    loop {
                        let first = next.fetch_add(CHUNK, Ordering::Relaxed);
                        if first >= games {
                            break;
                        }
                        let last = (first + CHUNK).min(games);
                        for id in first..last {
                            if let Some(msg) = check_game(id, &files, input) {
                                count += 1;
                                if samples.len() < MAX_SAMPLES {
                                    samples.push((id, msg));
                                }
                            }
                        }
                        let d = done.fetch_add(last - first, Ordering::Relaxed) + (last - first);
                        progress(d, games);
                    }
                    (count, samples)
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap_or_default()).collect()
    });
    let mut report = VerifyReport { games, ..Default::default() };
    let mut samples: Vec<(u64, String)> = Vec::new();
    for (count, s) in results {
        report.games_with_problems += count;
        samples.extend(s);
    }
    samples.sort_by_key(|(id, _)| *id);
    report.samples = samples.into_iter().take(MAX_SAMPLES).map(|(id, m)| crate::msg!("backend.db.verify.sample", game = id + 1, problem = m)).collect();

    // 2. Index des positions, sur un échantillon de parties saines.
    report.index_note = if !input.index_ready {
        crate::msg!("backend.db.verify.indexSkipped").into()
    } else {
        let idx = PositionIndex::open_any(dir);
        let ops = idx.as_ref().and_then(|i| OpeningsIndex::open(dir, i.games()));
        match (idx, ops) {
            (Some(idx), Some(ops)) => {
                check_index(&idx, &ops, &files, input, &mut report);
                crate::msg!(
                    "backend.db.verify.indexChecked",
                    checked = report.index_checked,
                    result = match report.index_problems {
                        0 => crate::msg!("backend.db.verify.noAnomaly").to_owned(),
                        n => crate::msg!("backend.db.verify.problems", count = n),
                    }
                )
            }
            _ => crate::msg!("backend.db.verify.indexUnreadable").into(),
        }
    };
    report.elapsed_ms = start.elapsed().as_millis() as u64;
    Ok(report)
}

fn check_index(idx: &PositionIndex, ops: &OpeningsIndex, f: &Files, input: &VerifyInput, report: &mut VerifyReport) {
    let games = input.index.games;
    let n = games.min(INDEX_SAMPLE);
    let depth = idx.depth() as usize;
    let table = openings::table();
    let scan = depth.max(table.max_plies as usize);
    // Les positions fréquentes reviennent d'une partie à l'autre : une lecture chacune.
    let mut cache: HashMap<u64, Vec<positions::Hit>> = HashMap::new();
    let mut hashes = Vec::new();
    for i in 0..n {
        let id = i * games / n;
        if id >= idx.games() || input.edited.contains(&(id as u32)) {
            continue; // enregistrée depuis la construction : rejouée en mémoire par la base
        }
        if check_game(id, f, input).is_some() {
            continue; // déjà signalée
        }
        let rec = f.record(id);
        let has_fen = rec.flags & FLAG_HAS_FEN != 0;
        let start = if has_fen {
            match input.index.fens.get(&(id as u32)).and_then(|fen| parser::position_from_fen(fen).ok()) {
                Some(p) => p,
                None => continue,
            }
        } else {
            Chess::default()
        };
        let moves = &f.games[rec.offset as usize..rec.moves_end() as usize];
        positions::game_hashes(start, moves, scan, &mut hashes);
        report.index_checked += 1;
        let mut ok = true;
        let mut seen: Vec<u64> = Vec::new();
        for (ply, &h) in hashes.iter().enumerate().take(depth + 1).skip(if has_fen { 0 } else { 1 }) {
            if seen.contains(&h) {
                continue; // position répétée : notée à son premier passage
            }
            seen.push(h);
            let hits = cache.entry(h).or_insert_with(|| idx.lookup(h));
            let found = hits.binary_search_by_key(&(id as u32), |x| x.game).ok().map(|k| hits[k].ply);
            if found != Some(ply as u16) {
                ok = false;
                break;
            }
        }
        let expected = if has_fen { Default::default() } else { openings::recognize(hashes.iter().copied()) };
        if ops.get(id) != expected {
            ok = false;
        }
        if !ok {
            report.index_problems += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;

    const PGN: &str = "[White \"A\"]\n[Black \"B\"]\n[Result \"1-0\"]\n\n1. e4 c5 2. Nf3 d6 1-0\n\n\
        [White \"C\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n[SetUp \"1\"]\n[Result \"*\"]\n\n1. e4 Kd7 *\n\n\
        [White \"D\"]\n[Result \"0-1\"]\n\n1. d4 d5 2. c4 e6 {Solide} (2... c6) 0-1\n";

    fn run(db: &Database) -> VerifyReport {
        verify(&db.verify_input().unwrap(), 2, &|_, _| {}).unwrap()
    }

    #[test]
    fn base_saine_et_index_controle() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        let r = run(&db);
        assert_eq!((r.games, r.games_with_problems), (3, 0), "{:?}", r.samples);
        assert!(crate::i18n::is_msg(&r.index_note, "backend.db.verify.indexSkipped"));
        db.build_position_index(positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        let r = run(&db);
        assert_eq!((r.index_checked, r.index_problems), (3, 0), "{}", r.index_note);
        assert!(crate::i18n::is_msg(&r.index_note, "backend.db.verify.indexChecked"));
        let note: serde_json::Value = serde_json::from_str(&r.index_note).unwrap();
        assert!(crate::i18n::is_msg(note["result"].as_str().unwrap(), "backend.db.verify.noAnomaly"));
    }

    #[test]
    fn coup_abime_signale() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut db = Database::open(dir.path()).unwrap();
            db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        }
        // Le 3e coup de la première partie devient un code hors limites.
        let path = dir.path().join("games.bin");
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[2] = 250;
        std::fs::write(&path, bytes).unwrap();
        let db = Database::open(dir.path()).unwrap();
        let r = run(&db);
        assert_eq!(r.games_with_problems, 1);
        assert_eq!(r.samples.len(), 1);
        let sample: serde_json::Value = serde_json::from_str(&r.samples[0]).unwrap();
        assert_eq!(sample["$msg"], "backend.db.verify.sample");
        assert_eq!(sample["game"], 1);
        let problem: serde_json::Value = serde_json::from_str(sample["problem"].as_str().unwrap()).unwrap();
        assert_eq!((problem["$msg"].as_str(), problem["ply"].as_u64()), (Some("backend.db.verify.moveUnreadable"), Some(3)));
    }
}
