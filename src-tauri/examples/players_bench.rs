//! Mesure de l'onglet Joueurs (étape 14).
//!
//! Usage : cargo run --release --example players_bench -- <dossier_base>
//!
//! Mesure ce que font les commandes `get_players`, `get_player` et `get_games`
//! (parties du joueur, les plus récentes d'abord) : construction des statistiques
//! par joueur, première page de la liste, puis pour quelques joueurs le temps entre
//! le choix d'un joueur et la disponibilité de ses tournois et de sa première page
//! de parties. Les temps n'incluent pas l'aller-retour IPC ni l'affichage.

use std::time::Instant;

use chess_db_lib::storage::Database;
use chess_db_lib::storage::players::{PlayerCache, PlayerQuery, PlayerSort};
use chess_db_lib::storage::query::{GameQuery, QueryCache, SortKey};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage : players_bench <dossier_base>");
    let t = Instant::now();
    let db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties, {} joueurs (ouverture {:.0} ms)", db.len(), db.player_count(), ms(t));

    let mut players = PlayerCache::default();
    let t = Instant::now();
    let ids = players.run(&db, &PlayerQuery::default());
    println!("Liste des joueurs par nom (statistiques + tri) : {} joueurs en {:.1} ms", ids.len(), ms(t));
    let t = Instant::now();
    let page: Vec<_> = ids[..200.min(ids.len())].iter().filter_map(|&id| players.row(&db, id)).collect();
    println!("Première page de 200 joueurs : {:.2} ms ({} lignes)", ms(t), page.len());
    let t = Instant::now();
    let by_games = players.run(&db, &PlayerQuery { sort: PlayerSort::Games, descending: true, ..Default::default() });
    println!("Tri par nombre de parties : {:.1} ms", ms(t));
    let t = Instant::now();
    let filtered = players.run(&db, &PlayerQuery { name: "carl".into(), ..Default::default() });
    println!("Filtre « carl » : {} joueurs en {:.1} ms", filtered.len(), ms(t));

    // Joueurs choisis : le plus prolifique, un joueur moyen, un joueur à une partie.
    let picks = [by_games[0], by_games[by_games.len() / 50], by_games[by_games.len() - 1]];
    let mut games = QueryCache::default();
    let mut worst: f64 = 0.0;
    for id in picks {
        let t = Instant::now();
        let detail = players.detail(&db, id).unwrap();
        let t_detail = ms(t);
        let t2 = Instant::now();
        let q = GameQuery { player_id: Some(id), sort: SortKey::Date, descending: true, ..Default::default() };
        let list = games.run(&db, &q);
        let headers: Vec<_> = list.iter().take(200).filter_map(|&g| db.header(g as u64)).collect();
        let t_games = ms(t2);
        let total = t_detail + t_games;
        worst = worst.max(total);
        println!(
            "  {} : {} parties, {} tournois — fiche {:.1} ms, parties {:.1} ms ({} en-têtes), total {:.1} ms",
            detail.player.name,
            list.len(),
            detail.events.len(),
            t_detail,
            t_games,
            headers.len(),
            total
        );
        // Un tournoi choisi : parties du joueur dans ce tournoi.
        let ev = &detail.events[0];
        let t = Instant::now();
        let q = GameQuery { player_id: Some(id), event_id: Some(ev.id), sort: SortKey::Date, ..Default::default() };
        let n = games.run(&db, &q).len();
        println!("    tournoi « {} » : {} parties en {:.1} ms", ev.name, n, ms(t));
    }
    println!("Pire cas pour afficher un joueur : {worst:.1} ms (objectif : moins de 200 ms)");
}
