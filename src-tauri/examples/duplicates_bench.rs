//! Mesure de la recherche de doublons (étape « Rechercher les doublons »).
//!
//! Usage : cargo run --release --example duplicates_bench -- <dossier_base>
//!
//! Ouvre la base, lance `find_duplicates` et affiche le bilan (sans la liste des numéros,
//! seulement leur nombre) et la durée de la recherche. Ne modifie aucune partie.

use std::time::Instant;

use chess_db_lib::storage::Database;

fn main() {
    let dir = std::env::args().nth(1).expect("usage : duplicates_bench <dossier_base>");
    let db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties", db.len());

    let t = Instant::now();
    let scan = db.find_duplicates(&|_, _| {}).expect("recherche des doublons");
    let ms = t.elapsed().as_secs_f64() * 1000.0;

    println!("Parties examinées : {}", scan.games);
    println!("Groupes avec une partie à marquer : {}", scan.groups);
    println!("Parties à marquer : {}", scan.marked.len());
    println!("Groupes gardant plusieurs parties : {}", scan.kept_several);
    println!("Durée (recherche) : {ms:.0} ms (rapport : {} ms)", scan.elapsed_ms);
}
