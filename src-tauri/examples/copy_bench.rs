//! Copier-coller et export PGN (étape 21) : 10 000 parties annotées copiées d'une base
//! vers une autre puis exportées doivent redonner exactement le PGN d'origine.
//!
//! Usage : cargo run --release --example copy_bench -- <dossier_base (copie)> [parties]
//!
//! ATTENTION : modifie la base donnée (parties collées à la fin). À lancer sur une COPIE.
//! Les bases d'arrivée sont créées dans le dossier temporaire puis effacées.
//!
//! Mesure, avec des lots de 2 000 parties comme les commandes `paste_games` et
//! `export_games` (sans l'IPC ni le presse-papiers de Windows) :
//! 1. le PGN d'origine : export des parties choisies (annotées d'abord) ;
//! 2. la copie directe dans une base vide (presse-papiers du programme), puis son export ;
//! 3. le collage du PGN (copié ailleurs) dans une autre base vide, puis son export ;
//! 4. l'export de toute la base d'arrivée dans un fichier ;
//! 5. le collage dans la grosse base elle-même : petit lot (index des positions suivi en
//!    mémoire, réouverture) et gros lot (index périmé, à reconstruire).

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use chess_db_lib::parser::{self, ParsedGame};
use chess_db_lib::storage::{Database, MAX_TRACKED_GAMES};

const BATCH: usize = 2_000;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn export(db: &Database, ids: impl Iterator<Item = u64>) -> String {
    let ids: Vec<u64> = ids.collect();
    let mut text = String::new();
    for chunk in ids.chunks(2000) {
        db.export_pgns(chunk, &mut text).map_err(|(id, e)| format!("partie {} : {e}", id + 1)).expect("export");
    }
    text
}

/// Première différence entre deux textes : position et un extrait de chaque côté.
fn compare(label: &str, got: &str, want: &str) -> bool {
    if got == want {
        println!("  {label} : identique à l'original ({} octets)", got.len());
        return true;
    }
    let at = got.bytes().zip(want.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(want.len()));
    let around = |s: &str| {
        let (mut a, mut b) = (at.saturating_sub(80).min(s.len()), (at + 80).min(s.len()));
        while !s.is_char_boundary(a) {
            a -= 1;
        }
        while !s.is_char_boundary(b) {
            b += 1;
        }
        s[a..b].to_owned()
    };
    println!("  {label} : DIFFÉRENT à l'octet {at} ({} contre {} octets)", got.len(), want.len());
    println!("    obtenu  : {:?}", around(got));
    println!("    attendu : {:?}", around(want));
    false
}

fn copy_batches(src: &Database, dst: &mut Database, ids: &[u64]) {
    for chunk in ids.chunks(BATCH) {
        let games: Vec<ParsedGame> = chunk.iter().map(|&id| src.parsed_game(id).expect("lecture")).collect();
        dst.append_games(&games).expect("collage");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage : copy_bench <dossier_base (copie)> [parties]");
    let wanted: usize = args.next().map_or(10_000, |n| n.parse().expect("nombre de parties"));
    let t = Instant::now();
    let mut db = Database::open(&dir).expect("ouverture de la base");
    println!("Base : {} parties (ouverture {:.0} ms), index des positions : {}", db.len(), ms(t), db.position_index_ready());

    // Parties annotées (variantes, commentaires ou symboles) d'abord, réparties dans la base.
    let t = Instant::now();
    let annotated: Vec<u64> = db.records().filter(|(_, r)| db.annotation_flags(r) != 0).map(|(id, _)| id as u64).collect();
    let step = (annotated.len() / wanted).max(1);
    let mut ids: Vec<u64> = annotated.iter().step_by(step).take(wanted).copied().collect();
    let annotated_taken = ids.len();
    if ids.len() < wanted {
        let have: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let rest = (0..db.len()).filter(|id| !have.contains(id));
        ids.extend(rest.step_by(((db.len() as usize) / wanted).max(1)).take(wanted - ids.len()));
    }
    println!(
        "Choix : {} parties, dont {} annotées (sur {} annotées dans la base) en {:.0} ms",
        ids.len(),
        annotated_taken,
        annotated.len(),
        ms(t)
    );

    let t = Instant::now();
    let original = export(&db, ids.iter().copied());
    println!("1. PGN d'origine : {:.1} Mo en {:.0} ms", original.len() as f64 / 1e6, ms(t));

    let tmp = std::env::temp_dir().join(format!("chess-db-copy-bench-{}", std::process::id()));
    let (dir_b, dir_c) = (tmp.join("copie"), tmp.join("pgn"));
    let mut ok = true;

    // 2. Copie directe d'une base à l'autre.
    let mut b = Database::open(&dir_b).expect("base d'arrivée");
    let t = Instant::now();
    copy_batches(&db, &mut b, &ids);
    println!("2. Copie directe : {} parties en {:.0} ms", b.len(), ms(t));
    drop(b);
    let b = Database::open(&dir_b).expect("réouverture");
    let t = Instant::now();
    let exported = export(&b, 0..b.len());
    println!("   Export de la base d'arrivée : {:.0} ms", ms(t));
    ok &= compare("Copie puis export", &exported, &original);

    // 3. Collage du PGN copié ailleurs (relu par le lecteur de l'import).
    let mut c = Database::open(&dir_c).expect("base d'arrivée");
    let t = Instant::now();
    let parsed = parser::parse_all(original.as_bytes()).expect("lecture du PGN");
    let parse_ms = ms(t);
    for chunk in parsed.chunks(BATCH) {
        c.append_games(chunk).expect("collage");
    }
    println!("3. Collage du PGN : {} parties en {:.0} ms (dont lecture {:.0} ms)", c.len(), ms(t), parse_ms);
    ok &= compare("PGN collé puis export", &export(&c, 0..c.len()), &original);
    drop(c);

    // 4. Export de toute une base dans un fichier, comme `export_games`.
    let file = tmp.join("export.pgn");
    let t = Instant::now();
    let mut w = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&file).expect("fichier"));
    for chunk in (0..b.len()).collect::<Vec<_>>().chunks(BATCH) {
        w.write_all(export(&b, chunk.iter().copied()).as_bytes()).expect("écriture");
    }
    w.flush().expect("écriture");
    w.get_ref().sync_all().expect("synchronisation");
    drop(w);
    let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    println!("4. Export dans un fichier : {} parties, {:.1} Mo en {:.0} ms", b.len(), size as f64 / 1e6, ms(t));
    ok &= compare("Fichier exporté", &std::fs::read_to_string(&file).expect("relecture"), &original);
    drop(b);

    // 5. Collage dans la grosse base : petit lot suivi par l'index, puis gros lot.
    let small = &ids[..ids.len().min(MAX_TRACKED_GAMES / 2)];
    let first = db.len();
    let t = Instant::now();
    let games: Vec<ParsedGame> = small.iter().map(|&id| db.parsed_game(id).expect("lecture")).collect();
    db.append_games(&games).expect("collage");
    println!(
        "5. Collage de {} parties dans la base elle-même : {:.0} ms, index des positions à jour : {}",
        small.len(),
        ms(t),
        db.position_index_ready()
    );
    ok &= compare("Collées dans la grosse base", &export(&db, first..db.len()), &export(&db, small.iter().copied()));
    drop(db);
    let t = Instant::now();
    let mut db = Database::open(&dir).expect("réouverture");
    println!(
        "   Réouverture : {:.0} ms ({} parties rejouées en mémoire), index à jour : {}",
        ms(t),
        db.edited_since_index().len(),
        db.position_index_ready()
    );
    let src: Vec<u64> = (0..first).step_by((first as usize / wanted).max(1)).take(wanted).collect();
    let t = Instant::now();
    for chunk in src.chunks(BATCH) {
        let games: Vec<ParsedGame> = chunk.iter().map(|&id| db.parsed_game(id).expect("lecture")).collect();
        db.append_games(&games).expect("collage");
    }
    println!(
        "   Collage de {} parties de plus : {:.0} ms, index à jour : {} (à reconstruire)",
        src.len(),
        ms(t),
        db.position_index_ready()
    );
    drop(db);

    let _ = std::fs::remove_dir_all(&tmp);
    if !Path::new(&tmp).exists() {
        println!("Bases d'arrivée effacées.");
    }
    println!("{}", if ok { "RÉSULTAT : identique" } else { "RÉSULTAT : différences" });
    if !ok {
        std::process::exit(1);
    }
}
