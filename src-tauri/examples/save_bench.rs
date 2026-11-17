//! Mesure de l'enregistrement des parties (étape 20).
//!
//! Usage : cargo run --release --example save_bench -- <dossier_base>
//!
//! ATTENTION : modifie la base. À lancer sur une COPIE (jamais sur une base de travail).
//! Mesure : remplacer une partie (avec un commentaire ajouté), en ajouter une, en
//! supprimer puis rétablir une, rechercher une position après ces changements (index
//! corrigé en mémoire), puis rouvrir la base. Les temps n'incluent pas l'IPC.

use std::time::Instant;

use chess_db_lib::storage::Database;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage : save_bench <dossier_base (copie)>");
    let t = Instant::now();
    let mut db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties (ouverture {:.0} ms), index des positions : {}", db.len(), ms(t), db.position_index_ready());

    let ids = [0, db.len() / 2, db.len() - 1];
    for &id in &ids {
        let pgn = db.export_pgn(id).expect("export");
        // Un commentaire ajouté avant le résultat (dernier jeton du texte des coups).
        let edited = match pgn.trim_end().rsplit_once(char::is_whitespace) {
            Some((moves, result)) => format!("{moves} {{Revu le 17 novembre.}} {result}\n"),
            None => pgn.clone(),
        };
        let t = Instant::now();
        db.save_pgn(Some(id), &edited).expect("remplacement");
        println!("  Remplacer la partie {} : {:.1} ms", id + 1, ms(t));
    }

    let pgn = db.export_pgn(ids[1]).expect("export");
    let t = Instant::now();
    let new_id = db.save_pgn(None, &pgn).expect("ajout");
    println!("  Ajouter une partie (n° {}) : {:.1} ms", new_id + 1, ms(t));

    let t = Instant::now();
    db.set_deleted(&[ids[0]], true).expect("suppression");
    println!("  Supprimer une partie : {:.1} ms", ms(t));
    let t = Instant::now();
    db.set_deleted(&[ids[0]], false).expect("rétablissement");
    println!("  Rétablir une partie : {:.1} ms", ms(t));

    if db.position_index_ready() {
        let sicilian = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let t = Instant::now();
        let hits = db.position_hits(sicilian).expect("recherche").expect("index");
        println!(
            "  Après 1.e4 c5 : {} parties en {:.1} ms ({} parties rejouées en mémoire)",
            hits.len(),
            ms(t),
            db.edited_since_index().len()
        );
    }
    drop(db);
    let t = Instant::now();
    let db = Database::open(&dir).expect("réouverture");
    println!("  Réouverture : {:.0} ms ; partie {} : {} demi-coups", ms(t), ids[1] + 1, db.game(ids[1]).unwrap().sans().len());
}
