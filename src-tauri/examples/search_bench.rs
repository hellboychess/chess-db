//! Mesure de la recherche multi-critères (étape 17).
//!
//! Usage : cargo run --release --example search_bench -- <dossier_base>
//!
//! Mesure ce que fait la commande `get_games` pour quelques recherches combinées
//! (liste des numéros de parties triée, puis score), et l'autocomplétion des noms.
//! Chaque recherche part d'un cache vide. Les temps n'incluent pas l'aller-retour
//! IPC ni l'affichage.

use std::time::Instant;

use chess_db_lib::parser::fields::parse_eco;
use chess_db_lib::storage::Database;
use chess_db_lib::storage::query::{EloMode, GameQuery, NameKind, QueryCache, ResultFilter, Score, SortKey};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage : search_bench <dossier_base>");
    let t = Instant::now();
    let db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties (ouverture {:.0} ms)", db.len(), ms(t));

    let sicilian = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let searches: Vec<(&str, GameQuery)> = vec![
        ("Elo ≥ 2600 (les deux), 2015–2024, décisives", GameQuery {
            elo_min: Some(2600),
            date_min: Some(20150000),
            date_max: Some(20249999),
            result: Some(ResultFilter::Decisive),
            ..Default::default()
        }),
        ("ECO B90–B99, Elo moyen ≥ 2500, tri par date", GameQuery {
            eco_min: Some(parse_eco("B90")),
            eco_max: Some(parse_eco("B99")),
            elo_min: Some(2500),
            elo_mode: EloMode::Average,
            sort: SortKey::Date,
            descending: true,
            ..Default::default()
        }),
        ("Carlsen contre Nakamura, couleurs ignorées", GameQuery {
            white: "carlsen".into(),
            black: "nakamura".into(),
            ignore_colors: true,
            ..Default::default()
        }),
        ("Tournoi « olympiad », 20 à 40 coups", GameQuery {
            event: "olympiad".into(),
            plies_min: Some(39),
            plies_max: Some(80),
            ..Default::default()
        }),
        ("Après 1.e4 c5, Elo ≥ 2700 (un des deux), 1-0", GameQuery {
            position: Some(sicilian.into()),
            elo_min: Some(2700),
            elo_mode: EloMode::Either,
            result: Some(ResultFilter::WhiteWins),
            ..Default::default()
        }),
    ];
    for (label, q) in &searches {
        let mut cache = QueryCache::default();
        let t = Instant::now();
        let ids = cache.run(&db, q);
        let t_run = ms(t);
        let t2 = Instant::now();
        let score = Score::of(&db, &ids);
        let t_score = ms(t2);
        println!(
            "  {label} : {} parties en {t_run:.1} ms, score en {t_score:.1} ms (1-0 {} · ½ {} · 0-1 {})",
            ids.len(),
            score.white_wins,
            score.draws,
            score.black_wins
        );
    }

    let mut cache = QueryCache::default();
    for (kind, text) in [(NameKind::Player, "carl"), (NameKind::Player, "kas"), (NameKind::Event, "olymp"), (NameKind::Site, "wijk")] {
        let t = Instant::now();
        let names = cache.suggest_names(&db, kind, text, 12);
        let first: Vec<String> = names.iter().take(3).map(|n| format!("{} ({})", n.name, n.games)).collect();
        println!("  Autocomplétion {kind:?} « {text} » : {} noms en {:.1} ms — {}", names.len(), ms(t), first.join(", "));
    }
}
