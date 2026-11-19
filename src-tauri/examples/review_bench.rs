//! Analyse de plusieurs parties d'une base par un moteur (étape 25), comme « Analyser les
//! parties » de la fenêtre Base : plusieurs moteurs en parallèle (un cœur chacun), puis
//! chaque partie remplacée par sa version annotée et son analyse enregistrée. Sur une
//! base TEMPORAIRE, importée depuis un PGN.
//!
//! ```text
//! cargo run --release --example review_bench -- <moteur.exe> <fichier.pgn> [parties] [moteurs] [secondes, 0 = nombre de nœuds du profil]
//! ```

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chess_db_lib::engine::EngineConfig;
use chess_db_lib::parser::{parse_all, position_from_fen};
use chess_db_lib::review::{self, MainLine, ReviewSettings, Runner};
use chess_db_lib::storage::Database;
use chess_db_lib::storage::analyses::StoredAnalysis;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let engine = args.get(1).expect("chemin du moteur").clone();
    let pgn_path = args.get(2).expect("fichier PGN");
    let games: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(8);
    let workers: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
    let seconds: u32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);

    // Les premières parties du PGN, dans une base temporaire.
    // Le début du fichier suffit (8 Mo au plus).
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(pgn_path).expect("PGN illisible"), 8 << 20), &mut bytes).unwrap();
    let mut cut = 0;
    let mut seen = 0;
    for (i, w) in bytes.windows(7).enumerate() {
        if w == b"[Event " && (i == 0 || bytes[i - 1] == b'\n') {
            seen += 1;
            if seen > games {
                cut = i;
                break;
            }
        }
    }
    let slice = if cut > 0 { &bytes[..cut] } else { &bytes[..] };
    let dir = std::env::temp_dir().join(format!("chess-db-review-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut db = Database::open(&dir).unwrap();
    db.import_pgn(slice, |_| {}).unwrap();
    db.build_position_index(chess_db_lib::storage::positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
    let n = db.len();
    let before: Vec<String> = (0..n).map(|id| db.export_pgn(id).unwrap()).collect();
    println!("{n} parties importées dans {}", dir.display());

    let config = EngineConfig { id: "e".into(), name: "moteur".into(), path: engine, options: Default::default(), profile: Default::default() };
    let settings = ReviewSettings { engine: "e".into(), seconds, threads: 1, hash: 64, ..Default::default() };
    let lines: Vec<(Option<String>, Vec<u8>)> = (0..n).map(|id| db.main_line(id).unwrap()).collect();
    let queue = Arc::new(Mutex::new((0..n).collect::<Vec<u64>>()));
    let results = Arc::new(Mutex::new(Vec::new()));
    let cancel = Arc::new(AtomicBool::new(false));
    let t = Instant::now();
    let handles: Vec<_> = (0..workers)
        .map(|_| {
            let (queue, results, cancel, config, settings, lines) =
                (queue.clone(), results.clone(), cancel.clone(), config.clone(), settings.clone(), lines.clone());
            std::thread::spawn(move || {
                let mut runner = Runner::start(&config, 1, settings.hash).unwrap();
                loop {
                    let Some(id) = queue.lock().unwrap().pop() else { break };
                    let (fen, codes) = &lines[id as usize];
                    let start = fen.as_deref().map(|f| position_from_fen(f).unwrap()).unwrap_or_default();
                    let line = MainLine::new(start, codes).unwrap();
                    let raw = runner.analyse(&line, &settings, &cancel, |_| {}).unwrap();
                    results.lock().unwrap().push((id, fen.clone(), line, raw));
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let elapsed = t.elapsed();
    let plies: usize = lines.iter().map(|(_, c)| c.len() + 1).sum();
    println!("{plies} positions en {elapsed:.1?} avec {workers} moteurs ({:.0} ms par position et par moteur)", elapsed.as_millis() as f64 * workers as f64 / plies as f64);

    // Écriture : annotations ajoutées et analyses enregistrées, en un lot.
    let t = Instant::now();
    let results = std::mem::take(&mut *results.lock().unwrap());
    let mut annotations = Vec::new();
    let mut rows = Vec::new();
    let mut judged = 0;
    for (id, fen, line, raw) in &results {
        let parsed = db.parsed_game(*id).unwrap();
        let rv = review::review(line, raw);
        let notes = review::notes(&rv, raw);
        judged += notes.len();
        annotations.push((*id, review::annotate(parsed.moves.len(), &parsed.annotations, &notes).unwrap()));
        rows.push((
            *id,
            StoredAnalysis {
                fingerprint: review::fingerprint(fen.as_deref(), &line.codes),
                engine: "moteur".into(),
                settings: serde_json::to_string(&settings).unwrap(),
                date: 0,
                data: review::encode(fen.as_deref(), &line.codes, raw, &rv),
                report: serde_json::json!({ "white": rv.white, "black": rv.black }).to_string(),
            },
        ));
    }
    db.replace_annotations(&annotations).unwrap();
    db.save_analyses(&rows).unwrap();
    println!("{judged} coups jugés, écrits en {:.1?} ; index des positions toujours prêt : {}", t.elapsed(), db.position_index_ready());
    drop(db);

    // Relue : les annotations d'avant sont toujours là, les coups n'ont pas changé.
    let db = Database::open(&dir).unwrap();
    assert!(db.position_index_ready());
    for id in 0..n {
        let after = db.export_pgn(id).unwrap();
        let (fen, codes) = db.main_line(id).unwrap();
        assert_eq!((fen, codes), lines[id as usize]);
        let a = db.analysis(id).unwrap().expect("analyse enregistrée");
        assert_eq!(a.fingerprint, review::fingerprint(lines[id as usize].0.as_deref(), &lines[id as usize].1));
        assert!(after.len() >= before[id as usize].len());
        if id == 0 {
            println!("--- Partie 1 annotée ---\n{after}");
        }
    }
    println!("Vérifié : {n} parties relues, coups inchangés, analyses enregistrées.");
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}
