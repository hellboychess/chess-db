//! Mesure de l'onglet Tournois et de l'envoi d'un tournoi dans le presse-papiers.
//!
//! Usage : cargo run --release --example tournaments_bench -- <dossier_base>
//!
//! Mesure les codes d'édition (une passe sur index.bin et le tri des dates de novembre à
//! février), les statistiques par tournoi, une page de la liste, puis les parties du plus
//! gros tournoi. Affiche aussi les éditions reconnues à cheval sur deux années.

use std::time::Instant;

use chess_db_lib::storage::Database;
use chess_db_lib::storage::query::{GameQuery, QueryCache, SortKey};
use chess_db_lib::storage::tournaments::{TournamentCache, TournamentQuery, TournamentSort};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage : tournaments_bench <dossier_base>");
    let t = Instant::now();
    let db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties (ouverture {:.0} ms)", db.len(), ms(t));

    let mut queries = QueryCache::default();
    let t = Instant::now();
    let editions = queries.editions(&db);
    println!("Codes d'édition : {:.0} ms", ms(t));
    let crossing = {
        let mut starts: Vec<u32> = editions.iter().copied().filter(|&e| e >= 10_000_000).collect();
        starts.sort_unstable();
        starts.dedup();
        starts.len()
    };
    println!("Éditions à cheval sur deux années (dates de début distinctes) : {crossing}");

    let mut cache = TournamentCache::default();
    let t = Instant::now();
    let (total, page) = cache.page(&db, &editions, &TournamentQuery::default(), 0, 200);
    println!("Statistiques + liste par nom : {total} tournois en {:.0} ms ({} lignes)", ms(t), page.len());
    let t = Instant::now();
    let q = TournamentQuery { sort: TournamentSort::Games, descending: true, ..Default::default() };
    let (_, biggest) = cache.page(&db, &editions, &q, 0, 20);
    println!("Tri par nombre de parties : {:.0} ms", ms(t));
    let (_, all) = cache.page(&db, &editions, &TournamentQuery::default(), 0, usize::MAX);
    for r in all.iter().filter(|r| r.year.contains('/')).take(30) {
        println!("  à cheval : {} {} — {} parties, {} → {}", r.name, r.year, r.games, r.first_date, r.last_date);
    }
    let t = Instant::now();
    let (n, _) = cache.page(&db, &editions, &TournamentQuery { name: "hastings".into(), ..Default::default() }, 0, 50);
    println!("Filtre « hastings » : {n} tournois en {:.1} ms", ms(t));

    if let Some(top) = biggest.first() {
        let t = Instant::now();
        let q = GameQuery { tournament: Some(top.key), sort: SortKey::Date, ..Default::default() };
        let ids = queries.run(&db, &q);
        println!("Parties de « {} {} » : {} en {:.0} ms", top.name, top.year, ids.len(), ms(t));
    }
}
