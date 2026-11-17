//! Mesure de l'index des positions (étape 15).
//!
//! Usage : cargo run --release --example positions_bench -- <dossier_base> [dossier_sortie] [--lmdb] [--full]
//!
//! La base n'est que lue : l'index est construit dans `dossier_sortie` (par défaut un
//! dossier temporaire). Mesure la construction depuis `games.bin` (60 demi-coups, et
//! toutes les positions avec `--full`), la taille par position, puis des recherches
//! (positions fréquentes et rares) avec le score Blancs / nulle / Noirs. Avec `--lmdb`,
//! les mêmes entrées sont aussi chargées dans LMDB (crate heed) pour comparer.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chess_db_lib::parser::{self, movecode};
use chess_db_lib::storage::Database;
use chess_db_lib::storage::openings::{self, hash};
use chess_db_lib::storage::positions::{self, DEFAULT_DEPTH, FULL_DEPTH, Hit, PositionIndex};
use shakmaty::san::San;
use shakmaty::{Chess, Position};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn after(sans: &str) -> Chess {
    let mut pos = Chess::default();
    for s in sans.split_whitespace() {
        let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
        pos.play_unchecked(m);
    }
    pos
}

/// Position d'une partie au demi-coup `ply` (ligne principale).
fn game_position(db: &Database, id: u64, ply: usize) -> Option<Chess> {
    let rec = db.record(id)?;
    let mut pos = Chess::default();
    for &c in db.raw_moves(&rec).ok()?.iter().take(ply) {
        let m = movecode::decode_move(&pos, c)?;
        pos.play_unchecked(m);
    }
    Some(pos)
}

/// Recherche complète telle que la fait la commande : index, vérification des petits
/// résultats par rejeu, score.
fn search(db: &Database, idx: &PositionIndex, pos: &Chess) -> (Vec<Hit>, [u32; 4]) {
    let h = hash(pos);
    let mut hits = idx.lookup(h);
    positions::verify(&mut hits, h, |g, ply| {
        let rec = db.record(g as u64)?;
        positions::hash_at(Chess::default(), db.raw_moves(&rec).ok()?, ply)
    });
    let mut score = [0u32; 4];
    for hit in &hits {
        score[db.record(hit.game as u64).unwrap().result as usize] += 1;
    }
    (hits, score)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().expect("usage : positions_bench <dossier_base> [dossier_sortie] [--lmdb] [--full]");
    let out: PathBuf = args
        .get(1)
        .filter(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("chess-db-positions-bench"));
    let lmdb = args.iter().any(|a| a == "--lmdb");
    let full = args.iter().any(|a| a == "--full");
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());

    let t = Instant::now();
    let db = Database::open(dir).expect("ouverture de la base");
    println!("Base : {} parties (ouverture {:.0} ms), {threads} fils de calcul", db.len(), ms(t));
    let t = Instant::now();
    let table = openings::table();
    let (lines, translated) = table.len();
    println!("Table lichess : {lines} lignes, {translated} noms traduits, chargée en {:.0} ms", ms(t));
    let input = db.index_input().unwrap();

    let mut depths = vec![DEFAULT_DEPTH];
    if full {
        depths.push(FULL_DEPTH);
    }
    for depth in depths {
        let out_dir = out.join(if depth == FULL_DEPTH { "full".to_owned() } else { depth.to_string() });
        std::fs::create_dir_all(&out_dir).unwrap();
        let r = positions::build(&input, &out_dir, depth, threads, &|_, _| {}).expect("construction");
        positions::commit(&out_dir).unwrap();
        let label = if depth == FULL_DEPTH { "toutes les positions".to_owned() } else { format!("{depth} demi-coups") };
        println!(
            "\nIndex ({label}) : {:.1} s (rejeu {:.1} s, tri {:.1} s), {} entrées, {} positions distinctes",
            r.elapsed_ms as f64 / 1000.0,
            r.replay_ms as f64 / 1000.0,
            r.sort_ms as f64 / 1000.0,
            r.entries,
            r.groups
        );
        println!(
            "  positions.bin : {:.1} Mo, soit {:.2} octets par entrée ; openings.bin : {:.1} Mo",
            r.file_size as f64 / 1e6,
            r.file_size as f64 / r.entries as f64,
            std::fs::metadata(out_dir.join(positions::OPENINGS_FILE)).unwrap().len() as f64 / 1e6
        );
        let idx = PositionIndex::open(&out_dir, db.len(), db.content_version()).expect("index illisible");

        let rare_game = db.len() / 2;
        let mut cases: Vec<(String, Chess)> = [
            ("1.e4", "e4"),
            ("1.e4 c5 (fréquente)", "e4 c5"),
            ("1.d4 Cf6 2.c4 e6", "d4 Nf6 c4 e6"),
            ("Najdorf (5...a6)", "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6"),
            ("Berlinoise (4.O-O Cxe4)", "e4 e5 Nf3 Nc6 Bb5 Nf6 O-O Nxe4"),
        ]
        .iter()
        .map(|(l, s)| (l.to_string(), after(s)))
        .collect();
        for ply in [16, 24, 40] {
            if let Some(p) = game_position(&db, rare_game, ply) {
                cases.push((format!("partie {rare_game}, demi-coup {ply} (rare)"), p));
            }
        }
        let mut worst_rare: f64 = 0.0;
        for (label, pos) in &cases {
            let _ = search(&db, &idx, pos); // à chaud
            let t = Instant::now();
            let (hits, s) = search(&db, &idx, pos);
            let dt = ms(t);
            if label.contains("rare") {
                worst_rare = worst_rare.max(dt);
            }
            let n = hits.len().max(1) as f64;
            println!(
                "  {label} : {} parties en {dt:.2} ms — 1-0 {:.0} %, ½ {:.0} %, 0-1 {:.0} %",
                hits.len(),
                s[1] as f64 * 100.0 / n,
                s[3] as f64 * 100.0 / n,
                s[2] as f64 * 100.0 / n
            );
        }
        println!("  Pire position rare : {worst_rare:.2} ms (objectif 50 ms)");

        if lmdb && depth == DEFAULT_DEPTH {
            lmdb_compare(&idx, &out.join("lmdb"), &cases);
        }
    }

    // Une partie : rejeu et ouverture reconnue (ce que fait l'affichage de la liste).
    let h = db.header(0).unwrap();
    println!("\nPartie 0 : ECO {} ({}), « {} » / « {} »", h.eco, if h.eco_deduced { "déduit" } else { "tag" }, h.opening, h.opening_detail);
    let _ = parser::position_from_fen; // (outil de mesure)
}

fn lmdb_compare(idx: &PositionIndex, dir: &Path, cases: &[(String, Chess)]) {
    use heed::types::{Bytes, U64};
    use heed::{CommitOrAbort, DatabaseFlags, EnvOpenOptions, PutFlags, byteorder::BE};
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    let env = unsafe { EnvOpenOptions::new().map_size(6 << 30).max_dbs(2).open(dir).unwrap() };
    let t = Instant::now();
    let wtxn = env.write_txn().unwrap();
    let db = env
        .create_databases_and_commit(wtxn, |dbo, wtxn| {
            dbo.database_options()
                .types::<U64<BE>, Bytes>()
                .name("positions")
                .flags(DatabaseFlags::DUP_SORT)
                .create(wtxn)
                .map(CommitOrAbort::<_, ()>::Commit)
        })
        .unwrap()
        .unwrap_commit();
    let mut wtxn = env.write_txn().unwrap();
    let mut n = 0u64;
    idx.for_each_group(|key, hits| {
        for h in hits {
            let mut v = [0u8; 6];
            v[0..4].copy_from_slice(&h.game.to_be_bytes());
            v[4..6].copy_from_slice(&h.ply.to_be_bytes());
            db.put_with_flags(&mut wtxn, PutFlags::APPEND_DUP, &key, &v).unwrap();
            n += 1;
        }
    });
    wtxn.commit().unwrap();
    let build = ms(t);
    let info = env.info();
    let used = (info.last_page_number as u64 + 1) * 4096;
    println!(
        "\n  LMDB (clé = hash, valeurs triées partie + demi-coup) : {n} entrées chargées en {:.1} s, {:.1} Mo utilisés, soit {:.2} octets par entrée",
        build / 1000.0,
        used as f64 / 1e6,
        used as f64 / n as f64
    );
    let rtxn = env.read_txn().unwrap();
    for (label, pos) in cases {
        let h = hash(pos);
        let key = idx.group_key(h);
        let t = Instant::now();
        let count = db.get_duplicates(&rtxn, &key).unwrap().map_or(0, |it| it.count());
        println!("  LMDB {label} : {count} parties en {:.2} ms (lecture seule, sans score)", ms(t));
    }
}
