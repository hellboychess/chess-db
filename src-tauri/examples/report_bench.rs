//! Mesure du rapport sur un joueur (menu contextuel « Rapport sur le joueur »).
//!
//! Usage : cargo run --release --example report_bench -- <dossier_base> [nom exact du joueur]
//!
//! Sans nom, prend le joueur qui a le plus de parties. Mesure la commande
//! `get_player_report` : statistiques des joueurs (Elo max des adversaires, gardées en
//! cache ensuite), puis le calcul du rapport lui-même, à froid et une seconde fois.
//! Avec `REPORT_JSON=<fichier>`, écrit aussi le rapport en JSON (celui que reçoit l'interface).

use std::time::Instant;

use chess_db_lib::storage::Database;
use chess_db_lib::storage::players::{PlayerCache, PlayerQuery, PlayerSort};
use chess_db_lib::storage::report::player_report;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage : report_bench <dossier_base> [joueur]");
    let t = Instant::now();
    let db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties, {} joueurs (ouverture {:.0} ms)", db.len(), db.player_count(), ms(t));

    let mut players = PlayerCache::default();
    let t = Instant::now();
    let id = match args.next() {
        Some(name) => db.player_id(&name).expect("joueur inconnu"),
        None => players.run(&db, &PlayerQuery { sort: PlayerSort::Games, descending: true, ..Default::default() })[0],
    };
    let row = players.row(&db, id).expect("joueur sans partie");
    println!("Joueur : {} ({} parties) — statistiques des joueurs : {:.0} ms", row.name, row.games, ms(t));

    for pass in ["à froid", "seconde fois"] {
        let t = Instant::now();
        let r = player_report(&db, id, &mut |p| players.row(&db, p).map_or(0, |r| r.max_elo)).expect("rapport");
        println!(
            "Rapport ({pass}) : {:.0} ms — Blancs {} parties, {} ouvertures, {} adversaires ; Noirs {} parties",
            ms(t),
            r.white.games,
            r.white.openings.len(),
            r.white.opponents.len(),
            r.black.games
        );
        // REPORT_JSON=<fichier> : le rapport tel que l'interface le reçoit.
        if let Some(path) = std::env::var_os("REPORT_JSON") {
            std::fs::write(path, serde_json::to_string_pretty(&r).unwrap()).expect("écriture du JSON");
        }
    }
}
