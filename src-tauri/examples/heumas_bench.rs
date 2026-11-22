//! Temps de réponse de Heumas selon la profondeur (« Heumas Ply »).
//!
//! `cargo run --release --example heumas_bench`
//!
//! Pour chaque position : classement des coups d'une pièce (clic sur une pièce)
//! et de tous les coups de la position (pire cas), profondeurs 1 à 8.

use std::time::{Duration, Instant};

use chess_db_lib::heumas::{rank_moves, Limits, MAX_PLY};
use chess_db_lib::parser::position_from_fen;
use shakmaty::uci::UciMove;
use shakmaty::Position;

const POSITIONS: [(&str, &str, &str); 4] = [
    ("Départ", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "g1"),
    ("Italienne", "r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4", "f3"),
    ("Milieu", "r2q1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N2N2/PP2BPPP/R2Q1RK1 w - - 0 10", "d1"),
    ("Finale", "8/5pk1/6p1/3R4/5P2/6K1/r7/8 w - - 0 40", "d5"),
];

fn main() {
    let limits = Limits { nodes: u64::MAX, time: Duration::from_secs(60) };
    for (name, fen, piece) in POSITIONS {
        let pos = position_from_fen(fen).unwrap();
        let all: Vec<_> = pos.legal_moves().into_iter().map(|m| (UciMove::from_standard(m).to_string(), m)).collect();
        let of_piece: Vec<_> = all.iter().filter(|(u, _)| u.starts_with(piece)).cloned().collect();
        println!("{name} ({} coups, {} pour {piece})", all.len(), of_piece.len());
        for ply in 1..=MAX_PLY {
            let t = Instant::now();
            let r1 = rank_moves(&pos, of_piece.clone(), ply, limits);
            let t1 = t.elapsed();
            let t = Instant::now();
            let r2 = rank_moves(&pos, all.clone(), ply, limits);
            let t2 = t.elapsed();
            println!(
                "  ply {ply} : pièce {:>8.1} ms ({} {:+}) | tous {:>8.1} ms ({} {:+})",
                t1.as_secs_f64() * 1e3,
                r1.moves[0].uci,
                r1.moves[0].score,
                t2.as_secs_f64() * 1e3,
                r2.moves[0].uci,
                r2.moves[0].score
            );
            if t2 > Duration::from_secs(20) {
                break;
            }
        }
    }
}
