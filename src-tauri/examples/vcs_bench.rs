//! Mesure de la colonne VCS (parties annotées).
//!
//! Usage : cargo run --release --example vcs_bench -- <dossier_base>
//!
//! Premier tri par VCS (calcul des annotations de toutes les parties, puis tri),
//! filtre « annotées seulement », puis les mêmes requêtes une fois le calcul en cache.

use std::time::Instant;

use chess_db_lib::storage::Database;
use chess_db_lib::storage::query::{GameQuery, QueryCache, SortKey};

fn main() {
    let dir = std::env::args().nth(1).expect("usage : vcs_bench <dossier_base>");
    let db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties", db.len());
    let mut cache = QueryCache::default();
    let sort = GameQuery { sort: SortKey::Annotations, descending: true, ..Default::default() };
    let filter = GameQuery { annotated: true, ..Default::default() };
    let t = Instant::now();
    let ids = cache.run(&db, &sort);
    println!("Tri par VCS (calcul compris) : {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let t = Instant::now();
    let n = cache.run(&db, &filter).len();
    println!("Filtre annotées : {n} parties en {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let t = Instant::now();
    let both = GameQuery { annotated: true, sort: SortKey::Date, descending: true, ..Default::default() };
    cache.run(&db, &both);
    println!("Annotées, par date : {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let counts = ids.iter().take(n).fold([0usize; 3], |mut c, &id| {
        let f = db.header(id as u64).unwrap().annotations;
        for (i, bit) in [4u8, 2, 1].iter().enumerate() {
            if f & bit != 0 {
                c[i] += 1;
            }
        }
        c
    });
    println!("Commentées {} · avec variantes {} · avec symboles {}", counts[0], counts[1], counts[2]);
}
