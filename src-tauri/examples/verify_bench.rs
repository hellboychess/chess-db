//! Mesure de la vérification d'une base (fenêtre Maintenance, étape 15).
//!
//! Usage : cargo run --release --example verify_bench -- <dossier_base>
//!
//! La base n'est que lue. Affiche la durée et le compte rendu de la vérification.

use std::time::Instant;

use chess_db_lib::storage::Database;
use chess_db_lib::storage::verify;

fn main() {
    let dir = std::env::args().nth(1).expect("usage : verify_bench <dossier_base>");
    let db = Database::open(&dir).expect("ouverture de la base");
    let status = db.index_status();
    println!("Base : {} parties ; index : {:?}", db.len(), status);
    let input = db.verify_input().expect("lecture des FEN");
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let t = Instant::now();
    let r = verify::verify(&input, threads, &|_, _| {}).expect("vérification");
    println!(
        "Vérification : {:.1} s, {} parties à problème sur {}",
        t.elapsed().as_secs_f64(),
        r.games_with_problems,
        r.games
    );
    for s in &r.samples {
        println!("  {s}");
    }
    println!("{}", r.index_note);
}
