//! Aller-retour PGN → base → PGN : vérifie que l'import conserve tout.
//!
//! Usage : cargo run --release --example roundtrip -- <fichier.pgn> <dossier_base>
//!
//! 1. Import du fichier dans une base neuve (le dossier est vidé).
//! 2. Pour chaque partie : export PGN depuis la base, relecture de cet export, et
//!    comparaison avec la lecture du fichier d'origine (tags, ligne principale,
//!    variantes, commentaires, NAG).
//!
//! Écarts tolérés : noms inconnus (« ? », vide) confondus ; anomalies de lecture
//! (ligne tronquée, variante abandonnée) qui, par construction, ne se retrouvent
//! pas dans l'export.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;
use std::time::Instant;

use chess_db_lib::parser::{self, ParsedGame};
use chess_db_lib::storage::Database;

fn normalized(mut g: ParsedGame) -> ParsedGame {
    for s in [&mut g.white, &mut g.black, &mut g.event, &mut g.site] {
        if matches!(s.as_str(), "?" | "-") {
            s.clear();
        }
    }
    g.error = None;
    g.variation_error = None;
    g
}

fn first_difference(a: &ParsedGame, b: &ParsedGame) -> String {
    let fields: [(&str, String, String); 10] = [
        ("white", a.white.clone(), b.white.clone()),
        ("black", a.black.clone(), b.black.clone()),
        ("event", a.event.clone(), b.event.clone()),
        ("site", a.site.clone(), b.site.clone()),
        ("date/round/result", format!("{} {:?} {:?}", a.date, a.round, a.result), format!("{} {:?} {:?}", b.date, b.round, b.result)),
        ("eco/elo", format!("{} {} {}", a.eco, a.white_elo, a.black_elo), format!("{} {} {}", b.eco, b.white_elo, b.black_elo)),
        ("fen", format!("{:?}", a.fen), format!("{:?}", b.fen)),
        ("moves", format!("{:?}", a.moves), format!("{:?}", b.moves)),
        ("tags", format!("{:?}", a.tags), format!("{:?}", b.tags)),
        ("annotations", format!("{} octets", a.annotations.len()), format!("{} octets", b.annotations.len())),
    ];
    for (name, x, y) in fields {
        if x != y {
            let cut = |s: &str| s.chars().take(160).collect::<String>();
            return format!("{name} : « {} » ≠ « {} »", cut(&x), cut(&y));
        }
    }
    "annotations (même longueur, contenu différent)".into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage : roundtrip <fichier.pgn> <dossier_base>");
        std::process::exit(2);
    }
    let (pgn_path, db_dir) = (Path::new(&args[1]), Path::new(&args[2]));
    if db_dir.exists() {
        fs::remove_dir_all(db_dir)?;
    }

    let t = Instant::now();
    let mut db = Database::open(db_dir)?;
    let report = db.import_pgn(BufReader::with_capacity(1 << 20, File::open(pgn_path)?), |_| {})?;
    println!(
        "Import : {} parties en {:.1} s ({} avec anomalie, {} avec variante tronquée)",
        report.games,
        t.elapsed().as_secs_f64(),
        report.games_with_errors,
        report.games_with_variation_errors
    );

    let t = Instant::now();
    let (mut id, mut compared, mut mismatches, mut annotated, mut export_bytes) = (0u64, 0u64, 0u64, 0u64, 0usize);
    let (mut nodes, mut max_nodes, mut tree_s) = (0usize, (0usize, 0u64), 0f64);
    parser::for_each_game(BufReader::with_capacity(1 << 20, File::open(pgn_path)?), |original| {
        // Arbre des coups (get_game) : doit se construire pour chaque partie.
        let t_tree = Instant::now();
        let game = db.game(id).expect("arbre des coups");
        tree_s += t_tree.elapsed().as_secs_f64();
        nodes += game.nodes.len();
        if game.nodes.len() > max_nodes.0 {
            max_nodes = (game.nodes.len(), id);
        }
        let exported = db.export_pgn(id).expect("export");
        export_bytes += exported.len();
        let reread = parser::parse_all(exported.as_bytes()).expect("relecture");
        if !original.annotations.is_empty() {
            annotated += 1;
        }
        let (a, b) = (normalized(original), normalized(reread.into_iter().next().unwrap_or_default()));
        if a != b {
            mismatches += 1;
            if mismatches <= 5 {
                println!("  ÉCART partie {} : {}", id + 1, first_difference(&a, &b));
            }
        }
        compared += 1;
        id += 1;
    })?;
    println!(
        "Aller-retour : {compared} parties comparées ({annotated} annotées) en {:.1} s, export {:.1} Mo — {}",
        t.elapsed().as_secs_f64(),
        export_bytes as f64 / 1e6,
        if mismatches == 0 { "aucun écart".to_owned() } else { format!("{mismatches} ÉCART(S)") }
    );
    println!(
        "get_game (arbre) : {} nœuds au total, {:.3} ms en moyenne ; la plus grande partie (n° {}) a {} nœuds",
        nodes,
        tree_s * 1000.0 / compared.max(1) as f64,
        max_nodes.1 + 1,
        max_nodes.0
    );
    if mismatches > 0 {
        std::process::exit(1);
    }
    Ok(())
}
