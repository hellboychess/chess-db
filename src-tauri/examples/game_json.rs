//! Exporte une partie au format JSON renvoyé par la commande `get_game`.
//!
//! Usage : cargo run --example game_json -- <fichier.pgn> [numéro, 0 par défaut]
//!
//! Sert à produire les parties de démonstration de l'interface
//! (src/lib/chess/demo-game.json), affichées quand l'app tourne hors de Tauri.

use std::fs::File;

use chess_db_lib::storage::Database;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage : game_json <fichier.pgn> [numéro]")?;
    let id: u64 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(0);

    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    let report = db.import_pgn(File::open(&path)?, |_| {})?;
    if let Some(e) = report.error_samples.first() {
        eprintln!("attention : {e:?}");
    }
    println!("{}", serde_json::to_string_pretty(&db.game(id)?)?);
    Ok(())
}
