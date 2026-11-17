//! Mesure de l'arbre d'ouvertures (étape 16).
//!
//! Usage : cargo run --release --example tree_bench -- <dossier_base>
//!
//! La base n'est que lue. Si son index des positions manque, la base est copiée dans un
//! dossier temporaire et l'index y est construit. Mesure l'arbre de quelques positions
//! (position initiale, ouvertures fréquentes, positions rares), puis le parcours de
//! parties coup par coup, comme quand on navigue dans la fenêtre Partie.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chess_db_lib::parser::movecode;
use chess_db_lib::storage::Database;
use chess_db_lib::storage::explorer::PositionTree;
use chess_db_lib::storage::positions::DEFAULT_DEPTH;
use chess_db_lib::storage::record::FLAG_HAS_FEN;
use shakmaty::fen::Fen;
use shakmaty::san::San;
use shakmaty::{Chess, EnPassantMode, Position};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn fen(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

fn after(sans: &str) -> Chess {
    let mut pos = Chess::default();
    for s in sans.split_whitespace() {
        let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
        pos.play_unchecked(m);
    }
    pos
}

/// Positions de la ligne principale d'une partie (sans FEN de départ), demi-coups 0 à `max`.
fn game_positions(db: &Database, id: u64, max: usize) -> Vec<Chess> {
    let Some(rec) = db.record(id) else { return vec![] };
    if rec.flags & FLAG_HAS_FEN != 0 {
        return vec![];
    }
    let mut pos = Chess::default();
    let mut out = vec![pos.clone()];
    for &c in db.raw_moves(&rec).unwrap_or(&[]).iter().take(max) {
        let Some(m) = movecode::decode_move(&pos, c) else { break };
        pos.play_unchecked(m);
        out.push(pos.clone());
    }
    out
}

fn copy_base(from: &Path, to: &Path) {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to).unwrap();
    for name in ["index.bin", "games.bin", "extras.bin", "meta.sqlite"] {
        std::fs::copy(from.join(name), to.join(name)).unwrap();
    }
}

fn summary(t: &PositionTree) -> String {
    let moves: Vec<String> = t
        .moves
        .iter()
        .take(4)
        .map(|m| {
            let s = &m.score;
            let n = (s.white_wins + s.draws + s.black_wins).max(1) as f64;
            format!("{} {} ({:.0} % Blancs, Elo {}, {})", m.mv.san, m.games, (s.white_wins as f64 + s.draws as f64 / 2.0) * 100.0 / n, m.average_elo, m.last_year)
        })
        .collect();
    moves.join(" · ")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().expect("usage : tree_bench <dossier_base>"));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());

    let t = Instant::now();
    let mut db = Database::open(&dir).expect("ouverture de la base");
    if db.position_index().is_none() {
        let copy = std::env::temp_dir().join("chess-db-tree-bench");
        println!("Index des positions absent : copie de la base dans {} et construction", copy.display());
        drop(db);
        copy_base(&dir, &copy);
        db = Database::open(&copy).unwrap();
        let r = db.build_position_index(DEFAULT_DEPTH, threads, &|_, _| {}).unwrap();
        println!("  construit en {:.1} s", r.elapsed_ms as f64 / 1000.0);
    }
    println!("Base : {} parties, {} joueurs (ouverture {:.0} ms), {threads} fils de calcul", db.len(), db.player_count(), ms(t));

    // 1. Positions choisies : premier appel (fichiers peut-être pas encore en mémoire), puis meilleur de 5.
    let cases = [
        ("Position initiale", ""),
        ("1.e4", "e4"),
        ("1.e4 c5", "e4 c5"),
        ("1.d4 Cf6 2.c4 e6", "d4 Nf6 c4 e6"),
        ("Najdorf (5...a6)", "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6"),
        ("Berlinoise (4.O-O Cxe4)", "e4 e5 Nf3 Nc6 Bb5 Nf6 O-O Nxe4"),
    ];
    println!("\nArbre d'une position (premier appel / meilleur de 5) :");
    for (label, sans) in cases {
        let f = fen(&after(sans));
        let t = Instant::now();
        let tree = db.position_tree(&f, threads).unwrap().unwrap();
        let first = ms(t);
        let mut best = f64::MAX;
        for _ in 0..5 {
            let t = Instant::now();
            let _ = db.position_tree(&f, threads).unwrap();
            best = best.min(ms(t));
        }
        let one = {
            let t = Instant::now();
            let _ = db.position_tree(&f, 1).unwrap();
            ms(t)
        };
        println!(
            "  {label} : {} parties, {} coups, {first:.1} ms / {best:.1} ms (un seul fil : {one:.1} ms)\n    {}\n    joueurs : {}",
            tree.games,
            tree.moves.len(),
            summary(&tree),
            tree.players.iter().take(4).map(|p| format!("{} {}", p.name, p.elo)).collect::<Vec<_>>().join(", ")
        );
    }

    // 2. Navigation : 40 parties réparties dans la base, chaque position des 60 premiers demi-coups.
    let mut times: Vec<f64> = Vec::new();
    let mut worst = (0.0, String::new());
    let step = (db.len() / 40).max(1);
    for g in (0..db.len()).step_by(step as usize).take(40) {
        for (ply, pos) in game_positions(&db, g, DEFAULT_DEPTH as usize).iter().enumerate().skip(1) {
            let f = fen(pos);
            let t = Instant::now();
            let tree = db.position_tree(&f, threads).unwrap().unwrap();
            let dt = ms(t);
            if dt > worst.0 {
                worst = (dt, format!("partie {g}, demi-coup {ply}, {} parties", tree.games));
            }
            times.push(dt);
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = times.len();
    let mean = times.iter().sum::<f64>() / n.max(1) as f64;
    println!(
        "\nNavigation (40 parties, demi-coups 1 à 60, {n} positions) : moyenne {mean:.2} ms, médiane {:.2} ms, 99e centile {:.2} ms, pire {:.1} ms ({})",
        times[n / 2],
        times[n * 99 / 100],
        worst.0,
        worst.1
    );
}
