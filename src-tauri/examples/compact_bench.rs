//! Mesure du compactage, de la copie de sauvegarde et de la restauration (étape 22).
//!
//! Usage : cargo run --release --example compact_bench -- <dossier_base (copie)> [tous_les_N]
//!
//! ATTENTION : modifie la base. À lancer sur une COPIE (jamais sur une base de travail).
//! Prépare la base comme un utilisateur l'aurait fait : une partie sur N supprimée (100 par
//! défaut), quelques parties enregistrées deux fois (anciennes versions = place perdue).
//! Puis : export PGN des parties vivantes (empreinte), compactage, même export après
//! (doit être identique), vérification complète ; copie de sauvegarde, restauration dans
//! un autre dossier, même export et vérification. Les dossiers restaurés sont effacés.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chess_db_lib::storage::maintenance::{read_backup_info, restore_backup, swap_in};
use chess_db_lib::storage::verify;
use chess_db_lib::storage::{Database, FLAG_DELETED};

fn secs(t: Instant) -> f64 {
    t.elapsed().as_secs_f64()
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / 1e6
}

/// Empreinte (CRC32 et taille) de l'export PGN des parties `ids`, dans l'ordre.
fn export_print(db: &Database, ids: impl Iterator<Item = u64>) -> (u32, u64, u64) {
    let mut crc = crc32fast::Hasher::new();
    let (mut games, mut bytes) = (0u64, 0u64);
    let ids: Vec<u64> = ids.collect();
    let mut pgn = String::new();
    for chunk in ids.chunks(2000) {
        pgn.clear();
        db.export_pgns(chunk, &mut pgn).unwrap_or_else(|(id, e)| panic!("export de la partie {} : {e}", id + 1));
        crc.update(pgn.as_bytes());
        bytes += pgn.len() as u64;
        games += chunk.len() as u64;
    }
    (crc.finalize(), games, bytes)
}

fn check(db: &Database, what: &str) {
    let t = Instant::now();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let r = verify::verify(&db.verify_input().expect("vérification"), threads, &|_, _| {}).expect("vérification");
    println!(
        "  Vérification {what} : {} anomalie(s) sur {} parties ; {} ({:.1} s)",
        r.games_with_problems,
        r.games,
        r.index_note,
        secs(t)
    );
    assert_eq!(r.games_with_problems, 0, "{:?}", r.samples);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("usage : compact_bench <dossier_base (copie)> [tous_les_N]"));
    let every: u64 = args.next().map_or(100, |n| n.parse().expect("N entier"));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());

    let t = Instant::now();
    let mut db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties (ouverture {:.1} s), index des positions : {}", db.len(), secs(t), db.position_index_ready());
    if !db.position_index_ready() {
        let t = Instant::now();
        db.build_position_index(chess_db_lib::storage::positions::DEFAULT_DEPTH, threads, &|_, _| {}).expect("index");
        println!("  Index des positions construit : {:.1} s", secs(t));
    }

    // 1. Parties supprimées et parties enregistrées deux fois.
    let t = Instant::now();
    let doomed: Vec<u64> = (0..db.len()).filter(|id| id % every == every / 2).collect();
    db.set_deleted(&doomed, true).expect("suppression");
    println!("Préparation : {} parties supprimées ({:.2} s)", doomed.len(), secs(t));
    let t = Instant::now();
    let edited: Vec<u64> = (0..20).map(|k| k * db.len() / 20).filter(|id| id % every != every / 2).collect();
    for &id in &edited {
        for note in ["Première relecture.", "Seconde relecture."] {
            let pgn = db.export_pgn(id).expect("export");
            let pgn = match pgn.trim_end().rsplit_once(char::is_whitespace) {
                Some((moves, result)) => format!("{moves} {{{note}}} {result}\n"),
                None => pgn,
            };
            db.save_pgn(Some(id), &pgn).expect("enregistrement");
        }
    }
    println!("  {} parties enregistrées deux fois ({:.2} s)", edited.len(), secs(t));
    let estimate = db.compaction_estimate();
    println!(
        "  À retirer : {} parties supprimées, {:.1} Mo récupérables ; dossier {:.0} Mo",
        estimate.deleted,
        mb(estimate.reclaimable),
        mb(estimate.size)
    );

    // 2. Export des parties vivantes avant compactage.
    let t = Instant::now();
    let live: Vec<u64> = db.records().filter(|(_, r)| r.flags & FLAG_DELETED == 0).map(|(id, _)| id as u64).collect();
    let before = export_print(&db, live.iter().copied());
    println!("Export avant : {} parties, {:.0} Mo de PGN, crc {:08x} ({:.1} s)", before.1, mb(before.2), before.0, secs(t));

    // 3. Compactage.
    let t = Instant::now();
    let steps = std::sync::Mutex::new(Vec::<(String, Instant)>::new());
    let report = db
        .compact(threads, &|step, _, _| {
            let mut s = steps.lock().unwrap();
            if s.last().is_none_or(|(last, _)| last != step) {
                s.push((step.to_owned(), Instant::now()));
            }
        })
        .expect("compactage");
    let total = secs(t);
    println!(
        "Compactage : {:.1} s (dont index des positions {:.1} s) ; {} → {} parties ; dossier {:.0} → {:.0} Mo",
        total,
        report.index_ms as f64 / 1000.0,
        report.games_before,
        report.games_after,
        mb(report.bytes_before),
        mb(report.bytes_after)
    );
    let s = steps.into_inner().unwrap();
    if let Some((_, copy_start)) = s.first() {
        let index_start = s.iter().find(|(n, _)| n == "index").map(|(_, i)| *i);
        if let Some(i) = index_start {
            println!("  Recopie des parties et meta.sqlite : {:.1} s", (i - *copy_start).as_secs_f64());
        }
    }
    assert_eq!(report.games_after, live.len() as u64);

    // 4. Même export après, vérification.
    let t = Instant::now();
    let after = export_print(&db, 0..db.len());
    println!("Export après : {} parties, crc {:08x} ({:.1} s)", after.1, after.0, secs(t));
    assert_eq!(after, before, "l'export a changé avec le compactage");
    println!("  Export identique avant / après compactage.");
    check(&db, "après compactage");
    let sicilian = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let t = Instant::now();
    let hits = db.position_hits(sicilian).expect("recherche").expect("index");
    println!("  Après 1.e4 c5 : {} parties en {:.1} ms", hits.len(), t.elapsed().as_secs_f64() * 1000.0);

    // 5. Copie de sauvegarde puis restauration dans un autre dossier.
    let parent = dir.parent().unwrap_or(Path::new("."));
    let file = parent.join("compact_bench.cdbak");
    let t = Instant::now();
    let info = db.backup(&file, &|_, _| {}).expect("copie de sauvegarde");
    println!("Copie de sauvegarde : {:.0} Mo en {:.1} s", mb(info.size), secs(t));
    let restored = parent.join("compact_bench restaurée");
    let t = Instant::now();
    let header = read_backup_info(&file).expect("en-tête");
    restore_backup(&file, &restored, Some("Restaurée"), &|_, _| {}).expect("restauration");
    swap_in(&restored).expect("mise en place");
    println!("Restauration : {} parties en {:.1} s", header.games, secs(t));
    let r = Database::open(&restored).expect("base restaurée");
    let again = export_print(&r, 0..r.len());
    assert_eq!(again, before, "la base restaurée diffère");
    println!("  Export de la base restaurée identique.");
    check(&r, "de la base restaurée (sans index des positions)");
    drop(r);
    let _ = std::fs::remove_dir_all(&restored);
    let _ = std::fs::remove_file(&file);
}
