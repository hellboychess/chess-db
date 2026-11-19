//! Essai d'un moteur UCI réel, sans l'interface : lecture de ses options, puis
//! analyse de deux positions à la suite (la deuxième demandée pendant la première
//! recherche), avec le délai de la première ligne et l'absence de mélange.
//!
//! cargo run --example engine_probe -- "C:\chemin\stockfish.exe" [secondes]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chess_db_lib::engine::{AnalysisEvent, EngineConfig, Engines, probe};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const SICILIAN: &str = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2";

fn show(ev: &AnalysisEvent) {
    println!(
        "  profondeur {} ({}), {} nœuds, {} kn/s, {} ms",
        ev.depth,
        ev.seldepth,
        ev.nodes,
        ev.nps / 1000,
        ev.time_ms
    );
    for l in &ev.lines {
        let score = match (l.score.cp, l.score.mate) {
            (_, Some(m)) => format!("#{m}"),
            (Some(cp), _) => format!("{:+.2}", cp as f64 / 100.0),
            _ => "?".into(),
        };
        let moves: Vec<&str> = l.moves.iter().take(10).map(|m| m.san.as_str()).collect();
        println!("  {}. {score:>6} ({}) {}", l.multipv, l.depth, moves.join(" "));
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("chemin du moteur");
    let secs: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(3);

    let t = Instant::now();
    let info = probe(&path).expect("moteur");
    println!("{} ({}) : {} options, lu en {:?}", info.name, info.author, info.options.len(), t.elapsed());
    for o in info.options.iter().filter(|o| ["Hash", "Threads", "MultiPV", "UCI_AnalyseMode"].contains(&o.name.as_str())) {
        println!("  {} {} défaut {:?} [{:?}, {:?}]", o.name, o.kind, o.default, o.min, o.max);
    }

    let dir = tempfile::tempdir().unwrap();
    let engines = Engines::load(dir.path().join("engines.json"));
    let saved = engines
        .save(vec![EngineConfig {
            id: String::new(),
            name: info.name.clone(),
            path: path.clone(),
            options: BTreeMap::from([("Hash".into(), "128".into())]),
            profile: Default::default(),
        }])
        .unwrap();
    let id = saved[0].id.clone();

    let events: Arc<Mutex<Vec<(Duration, AnalysisEvent)>>> = Arc::default();
    let start = Instant::now();
    let sink = Arc::clone(&events);
    let emit = Arc::new(move |ev: &AnalysisEvent| sink.lock().unwrap().push((start.elapsed(), ev.clone())));

    engines.analyse("essai", &id, START, 3, emit.clone()).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let switch = start.elapsed();
    engines.analyse("essai", &id, SICILIAN, 3, emit).unwrap();
    std::thread::sleep(Duration::from_secs(secs));
    let t = Instant::now();
    engines.stop("essai");
    println!("Arrêt en {:?}", t.elapsed());

    let events = events.lock().unwrap();
    let first = events.iter().find(|(_, e)| e.fen == START && !e.lines.is_empty());
    let first_after = events.iter().find(|(at, e)| *at > switch && e.fen == SICILIAN && !e.lines.is_empty());
    println!("{} envois en {:?}", events.len(), start.elapsed());
    if let Some((at, _)) = first {
        println!("Première ligne (position initiale) après {at:?}");
    }
    if let Some((at, _)) = first_after {
        println!("Première ligne après le changement de position : {:?}", *at - switch);
    }
    // Aucune ligne de la position initiale ne doit arriver après le changement avec la FEN de la Sicilienne.
    let mixed = events.iter().filter(|(_, e)| e.fen == SICILIAN).any(|(_, e)| e.lines.iter().any(|l| l.moves[0].san == "e4"));
    println!("Lignes mélangées : {}", if mixed { "OUI (erreur)" } else { "non" });
    if let Some((_, ev)) = events.iter().rev().find(|(_, e)| e.fen == START) {
        println!("Position initiale, dernier envoi :");
        show(ev);
    }
    if let Some((_, ev)) = events.last() {
        println!("Sicilienne, dernier envoi :");
        show(ev);
    }
}
