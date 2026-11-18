//! Benchmark d'import PGN.
//!
//! Usage : cargo run --release --example import_bench -- <fichier.pgn> <dossier_base>
//!
//! 1. Passe « parse seul » : pgn-reader + visitor (validation + encodage), sans écriture.
//! 2. Import complet dans une base neuve (le dossier est vidé).
//! 3. Vérification : réouverture, décodage de toutes les parties, et comparaison
//!    d'une empreinte des coups (UCI) calculée par un rejeu indépendant du PGN.

use std::collections::hash_map::DefaultHasher;
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{BufReader, Write};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::Instant;

use chess_db_lib::parser::{self, MAX_PLIES, movecode};
use chess_db_lib::storage::Database;
use chess_db_lib::storage::query::{GameQuery, QueryCache, SortKey};
use pgn_reader::{RawTag, Reader, SanPlus, Visitor};
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Position};

/// Rejeu de référence, indépendant du stockage : empreinte des coups UCI.
struct Reference;
struct RefState {
    pos: Chess,
    hasher: DefaultHasher,
    stopped: bool,
    plies: usize,
}

impl Visitor for Reference {
    type Tags = (Option<Chess>, bool);
    type Movetext = RefState;
    type Output = u64;

    fn begin_tags(&mut self) -> ControlFlow<u64, Self::Tags> {
        ControlFlow::Continue((None, false))
    }
    fn tag(&mut self, t: &mut Self::Tags, name: &[u8], value: RawTag<'_>) -> ControlFlow<u64> {
        if name == b"FEN" {
            match parser::position_from_fen(&parser::fields::decode_text(&value.decode())) {
                Ok(p) => t.0 = Some(p),
                Err(_) => t.1 = true,
            }
        }
        ControlFlow::Continue(())
    }
    fn begin_movetext(&mut self, t: Self::Tags) -> ControlFlow<u64, RefState> {
        ControlFlow::Continue(RefState {
            pos: t.0.unwrap_or_default(),
            hasher: DefaultHasher::new(),
            stopped: t.1,
            plies: 0,
        })
    }
    fn san(&mut self, s: &mut RefState, san_plus: SanPlus) -> ControlFlow<u64> {
        if s.stopped || s.plies >= MAX_PLIES {
            return ControlFlow::Continue(());
        }
        if san_plus.san == shakmaty::san::San::Null {
            match movecode::play_null(&s.pos) {
                Some(p) => {
                    "0000".hash(&mut s.hasher);
                    s.pos = p;
                    s.plies += 1;
                }
                None => s.stopped = true,
            }
            return ControlFlow::Continue(());
        }
        match san_plus.san.to_move(&s.pos) {
            Ok(m) => {
                UciMove::from_move(m, CastlingMode::Chess960).to_string().hash(&mut s.hasher);
                s.pos.play_unchecked(m);
                s.plies += 1;
            }
            Err(_) => s.stopped = true,
        }
        ControlFlow::Continue(())
    }
    fn end_game(&mut self, s: RefState) -> u64 {
        s.hasher.finish()
    }
}

fn fmt_int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage : import_bench <fichier.pgn> <dossier_base>");
        std::process::exit(2);
    }
    let pgn_path = Path::new(&args[1]);
    let db_dir = Path::new(&args[2]);
    let pgn_size = fs::metadata(pgn_path)?.len();
    println!("Fichier : {} ({:.1} Mo)", pgn_path.display(), mb(pgn_size));

    // 1. Parse seul
    let t = Instant::now();
    let mut n_parse = 0u64;
    let mut plies_parse = 0u64;
    parser::for_each_game(BufReader::with_capacity(1 << 20, File::open(pgn_path)?), |g| {
        n_parse += 1;
        plies_parse += g.moves.len() as u64;
    })?;
    let parse_s = t.elapsed().as_secs_f64();
    println!(
        "\n[1] Parse seul      : {} parties, {} demi-coups en {:.3} s → {} parties/min ({:.0} Mo/s)",
        fmt_int(n_parse),
        fmt_int(plies_parse),
        parse_s,
        fmt_int((n_parse as f64 / parse_s * 60.0) as u64),
        mb(pgn_size) / parse_s
    );

    // 2. Import complet
    if db_dir.exists() {
        fs::remove_dir_all(db_dir)?;
    }
    let mut db = Database::open(db_dir)?;
    let t = Instant::now();
    let report = db.import_pgn(File::open(pgn_path)?, |p| {
        if p.games % (1 << 18) == 0 {
            print!("\r    … {} parties ({:.0} %)", fmt_int(p.games), p.bytes_read as f64 * 100.0 / pgn_size as f64);
            let _ = std::io::stdout().flush();
        }
    })?;
    let import_s = t.elapsed().as_secs_f64();
    println!(
        "\r[2] Import complet  : {} parties en {:.3} s → {} parties/min (objectif > 200 000)",
        fmt_int(report.games),
        import_s,
        fmt_int((report.games as f64 / import_s * 60.0) as u64)
    );
    println!(
        "    Nouveaux noms   : {} joueurs, {} tournois, {} lieux",
        fmt_int(report.new_players as u64),
        fmt_int(report.new_events as u64),
        fmt_int(report.new_sites as u64)
    );
    println!("    Parties avec anomalie : {}", fmt_int(report.games_with_errors));
    for issue in report.error_samples.iter().take(5) {
        println!("      - partie {} : {}", issue.game_id, issue.message);
    }
    if let Some(f) = &report.fatal {
        println!("    ARRÊT : {f}");
    }

    let size = |f: &str| fs::metadata(db_dir.join(f)).map(|m| m.len()).unwrap_or(0);
    let (idx, games, sql) = (size("index.bin"), size("games.bin"), size("meta.sqlite") + size("meta.sqlite-wal"));
    let extras = size("extras.bin");
    println!(
        "    Taille base     : index.bin {:.2} Mo, games.bin {:.2} Mo ({:.2} octet/demi-coup), extras.bin {:.2} Mo, \
         SQLite {:.2} Mo — total {:.1} % du PGN",
        mb(idx),
        mb(games),
        games as f64 / report.plies.max(1) as f64,
        mb(extras),
        mb(sql),
        (idx + games + extras + sql) as f64 * 100.0 / pgn_size as f64
    );
    println!("    Variantes tronquées : {} partie(s)", fmt_int(report.games_with_variation_errors));
    println!("    Journal SQLite (meta.sqlite-wal), base ouverte : {:.2} Mo", mb(size("meta.sqlite-wal")));
    drop(db);

    // 3. Vérification
    let t = Instant::now();
    let db = Database::open(db_dir)?;
    let open_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    let mut stored_hashes = Vec::with_capacity(db.len() as usize);
    let mut decoded_plies = 0u64;
    for id in 0..db.len() {
        let rec = db.record(id).unwrap();
        let fen = if rec.flags & chess_db_lib::storage::FLAG_HAS_FEN != 0 { db.fen(id)? } else { None };
        let mut pos = match &fen {
            Some(f) => parser::position_from_fen(f)?,
            None => Chess::default(),
        };
        let mut h = DefaultHasher::new();
        for &code in db.raw_moves(&rec)? {
            if code == movecode::NULL_MOVE {
                pos = movecode::play_null(&pos).ok_or("coup nul invalide")?;
                "0000".hash(&mut h);
            } else {
                let m = movecode::decode_move(&pos, code).ok_or("code de coup invalide")?;
                UciMove::from_move(m, CastlingMode::Chess960).to_string().hash(&mut h);
                pos.play_unchecked(m);
            }
            decoded_plies += 1;
        }
        stored_hashes.push(h.finish());
    }
    let decode_s = t.elapsed().as_secs_f64();

    let mut reference = Vec::with_capacity(stored_hashes.len());
    let mut reader = Reader::new(BufReader::with_capacity(1 << 20, File::open(pgn_path)?));
    while let Some(h) = reader.read_game(&mut Reference)? {
        reference.push(h);
    }
    let mismatches = reference.iter().zip(&stored_hashes).filter(|(a, b)| a != b).count();
    let ok = reference.len() == stored_hashes.len() && mismatches == 0;

    let t = Instant::now();
    let page = db.headers(db.len() / 2, 500);
    let page_ms = t.elapsed().as_secs_f64() * 1000.0;
    // Requêtes de la liste de parties (cache neuf à chaque fois : temps à froid).
    let sample_player = db.header(db.len() / 2).map(|h| h.white).unwrap_or_default();
    let surname = sample_player.split(',').next().unwrap_or("").trim().to_owned();
    let queries = [
        ("tri par date ↓", GameQuery { sort: SortKey::Date, descending: true, ..Default::default() }),
        ("tri par Blancs", GameQuery { sort: SortKey::White, ..Default::default() }),
        ("filtre joueur", GameQuery { player: surname.clone(), ..Default::default() }),
        ("filtre + tri Elo", GameQuery { player: surname.clone(), sort: SortKey::WhiteElo, ..Default::default() }),
    ];
    let mut query_lines = Vec::new();
    for (name, q) in &queries {
        let t = Instant::now();
        let n = QueryCache::default().run(&db, q).len();
        query_lines.push(format!("    {name:<17}: {:.1} ms ({} parties)", t.elapsed().as_secs_f64() * 1000.0, fmt_int(n as u64)));
    }

    let t = Instant::now();
    let sample = db.game(db.len() / 2)?;
    let game_ms = t.elapsed().as_secs_f64() * 1000.0;

    println!(
        "\n[3] Réouverture    : {open_ms:.1} ms (chargement de {} noms)",
        fmt_int((db.player_count() + db.event_count()) as u64)
    );
    println!(
        "    Décodage total  : {} demi-coups en {:.3} s → {} parties/s",
        fmt_int(decoded_plies),
        decode_s,
        fmt_int((db.len() as f64 / decode_s) as u64)
    );
    println!("    Page de 500 en-têtes : {page_ms:.2} ms ({} lignes)", page.len());
    println!("    get_game (1 partie)  : {game_ms:.3} ms");
    println!("  Requêtes (joueur « {surname} ») :");
    for l in &query_lines {
        println!("{l}");
    }
    println!(
        "    Fidélité        : {} — {} parties comparées au rejeu de référence, {} écart(s)",
        if ok { "OK" } else { "ÉCHEC" },
        fmt_int(reference.len() as u64),
        mismatches
    );

    let h = &sample.header;
    let preview: Vec<&str> = sample.sans().into_iter().take(12).collect();
    println!(
        "\nExemple (partie n° {}) : {} ({}) – {} ({}), {} {} ronde {}, {} [{}] {} demi-coups\n    {} …",
        h.id, h.white, h.white_elo, h.black, h.black_elo, h.event, h.date, h.round, h.result, h.eco, h.plycount,
        preview.join(" ")
    );

    if !ok {
        std::process::exit(1);
    }
    Ok(())
}
