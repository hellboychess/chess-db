//! Validation à grande échelle (étape 19) : ce que l'utilisateur ressent sur une grosse
//! base, avec la mémoire occupée.
//!
//! Usage : cargo run --release --example scale_bench -- <dossier_base>
//!
//! La base n'est que lue. Mesure : ouverture (et mémoire qu'elle occupe), première page
//! de la liste dans l'ordre d'import, tris complets par colonne, recherche d'un joueur
//! (barre d'outils), recherche de position et arbre depuis la position initiale, puis
//! l'ouverture de parties tirées au hasard (annotées et non annotées séparément).
//! Les temps n'incluent pas l'aller-retour IPC ni l'affichage. La mémoire est celle
//! du processus (Windows : jeu de travail privé), lue après chaque étape.

use std::time::Instant;

use chess_db_lib::storage::Database;
use chess_db_lib::storage::query::{GameQuery, QueryCache, SortKey};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Mémoire du processus en Mo : (privée, pic du jeu de travail).
#[cfg(windows)]
fn memory() -> (f64, f64) {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    c.cb = size;
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, size) };
    if ok == 0 {
        return (0.0, 0.0);
    }
    let mb = |b: usize| b as f64 / 1_048_576.0;
    (mb(c.PrivateUsage), mb(c.PeakWorkingSetSize))
}
#[cfg(not(windows))]
fn memory() -> (f64, f64) {
    (0.0, 0.0)
}

fn mem_line(label: &str) {
    let (private, peak) = memory();
    println!("  [mémoire] {label} : {private:.0} Mo privés, pic du jeu de travail {peak:.0} Mo");
}

/// Générateur pseudo-aléatoire simple (xorshift), pour des tirages reproductibles.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage : scale_bench <dossier_base>");
    mem_line("avant ouverture");
    let t = Instant::now();
    let db = Database::open(&dir).expect("ouverture de la base");
    println!(
        "Base « {} » : {} parties, {} joueurs, {} tournois — ouverture {:.0} ms (index des positions {})",
        db.name(),
        db.len(),
        db.player_count(),
        db.event_count(),
        ms(t),
        if db.position_index_ready() { "chargé" } else { "absent ou périmé" }
    );
    mem_line("après ouverture");

    // Liste : première page dans l'ordre d'import, puis tris complets.
    let mut cache = QueryCache::default();
    let t = Instant::now();
    let ids = cache.run(&db, &GameQuery::default());
    let page = db.headers(0, 100);
    println!("Liste, ordre d'import : {} parties, 100 premières lignes en {:.1} ms", ids.len().max(db.len() as usize), ms(t));
    let _ = page;
    for (label, sort, descending) in [
        ("date (récentes d'abord)", SortKey::Date, true),
        ("Blancs (nom)", SortKey::White, false),
        ("Elo Blancs", SortKey::WhiteElo, true),
        ("tournoi", SortKey::Event, false),
        ("ECO", SortKey::Eco, false),
        ("VCS (annotations)", SortKey::Annotations, true),
    ] {
        let mut cache = QueryCache::default();
        let q = GameQuery { sort, descending, ..Default::default() };
        let t = Instant::now();
        let ids = cache.run(&db, &q);
        let t_sort = ms(t);
        let t2 = Instant::now();
        let first: Vec<_> = ids.iter().take(100).filter_map(|&id| db.header(id as u64)).collect();
        println!("  Tri {label} : {t_sort:.0} ms, puis 100 lignes en {:.1} ms", ms(t2));
        let _ = first;
    }
    mem_line("après les tris");

    // Recherche d'un joueur (barre d'outils, les deux couleurs).
    for name in ["carlsen", "kasparov", "dupont"] {
        let mut cache = QueryCache::default();
        let q = GameQuery { player: name.into(), sort: SortKey::Date, descending: true, ..Default::default() };
        let t = Instant::now();
        let ids = cache.run(&db, &q);
        println!("Joueur « {name} » : {} parties en {:.0} ms", ids.len(), ms(t));
    }

    // Position et arbre.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let sicilian = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    if db.position_index_ready() {
        for (label, fen) in [("position initiale", start), ("1.e4 c5", sicilian)] {
            let t = Instant::now();
            let hits = db.position_hits(fen).expect("recherche").map_or(0, |h| h.len());
            let t_hits = ms(t);
            let t2 = Instant::now();
            let tree = db.position_tree(fen, threads).expect("arbre");
            println!(
                "Position {label} : {hits} parties en {t_hits:.0} ms ; arbre ({} coups) en {:.0} ms",
                tree.map_or(0, |t| t.moves.len()),
                ms(t2)
            );
        }
        mem_line("après l'arbre");
    }

    // Ouverture de parties au hasard : annotées et non annotées à part.
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut plain, mut annotated) = (Vec::new(), Vec::new());
    let mut tries = 0;
    while (plain.len() < 1000 || annotated.len() < 1000) && tries < 2_000_000 {
        tries += 1;
        let id = rng.next() % db.len();
        let Some(rec) = db.record(id) else { continue };
        if db.annotation_flags(&rec) != 0 {
            if annotated.len() < 1000 {
                annotated.push(id);
            }
        } else if plain.len() < 1000 {
            plain.push(id);
        }
    }
    for (label, ids) in [("non annotées", &plain), ("annotées", &annotated)] {
        if ids.is_empty() {
            println!("Ouverture de parties {label} : aucune trouvée");
            continue;
        }
        let mut times: Vec<f64> = Vec::with_capacity(ids.len());
        let mut nodes = 0usize;
        for &id in ids {
            let t = Instant::now();
            let g = db.game(id).expect("partie");
            times.push(ms(t));
            nodes += g.nodes.len();
        }
        times.sort_by(f64::total_cmp);
        let avg = times.iter().sum::<f64>() / times.len() as f64;
        println!(
            "Ouverture de {} parties {label} : moyenne {avg:.2} ms, médiane {:.2} ms, pire {:.2} ms ({} nœuds en moyenne)",
            ids.len(),
            times[times.len() / 2],
            times[times.len() - 1],
            nodes / ids.len()
        );
    }
    mem_line("fin");
}
