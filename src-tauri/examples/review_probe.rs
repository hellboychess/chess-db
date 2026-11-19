//! Analyse d'une partie entière par un moteur (étape 25), en dehors de l'application.
//!
//! ```text
//! cargo run --release --example review_probe -- <moteur.exe> [secondes par coup, 0 = nombre de nœuds du profil] [cœurs] [fichier.pgn]
//! ```
//! Sans PGN, la partie de l'Opéra (Morphy, 1858). Affiche la durée, les coups jugés et le
//! bilan des deux joueurs.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use chess_db_lib::engine::EngineConfig;
use chess_db_lib::parser::{parse_all, position_from_fen};
use chess_db_lib::review::{self, MainLine, ReviewSettings, Runner};

const OPERA: &str = "[White \"Morphy\"]\n[Black \"Duke Karl / Count Isouard\"]\n\n1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6 7. Qb3 Qe7 8. Nc3 c6 9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8 13. Rxd7 Rxd7 14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0\n";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("chemin du moteur");
    let seconds: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let threads: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let pgn = args.get(4).map(|p| std::fs::read_to_string(p).expect("PGN illisible")).unwrap_or_else(|| OPERA.to_owned());
    let game = parse_all(pgn.as_bytes()).unwrap().into_iter().next().expect("une partie");
    let start = game.fen.as_deref().map(|f| position_from_fen(f).unwrap()).unwrap_or_default();
    let line = MainLine::new(start, &game.moves).unwrap();
    let config = EngineConfig { id: "e".into(), name: "moteur".into(), path: path.clone(), options: Default::default(), profile: Default::default() };
    let settings = ReviewSettings { engine: "e".into(), seconds, threads, hash: 256, ..Default::default() };
    let t = Instant::now();
    let mut runner = Runner::start(&config, threads, 256).unwrap();
    println!("Moteur prêt en {:?}", t.elapsed());
    let t = Instant::now();
    let raw = runner.analyse(&line, &settings, &AtomicBool::new(false), |_| {}).unwrap();
    let elapsed = t.elapsed();
    println!("{} positions en {:.1?} ({:.0} ms par position)", raw.len(), elapsed, elapsed.as_millis() as f64 / raw.len() as f64);
    let rv = review::review(&line, &raw);
    for (i, p) in rv.positions.iter().enumerate() {
        let eval = match (p.cp, p.mate, p.end) {
            (Some(c), _, _) => format!("{:+.2}", c as f64 / 100.0),
            (_, Some(m), _) => format!("#{m}"),
            (_, _, Some(e)) => e.to_owned(),
            _ => String::new(),
        };
        let mv = if i == 0 { "départ".to_owned() } else { line.ucis()[i - 1].clone() };
        let j = p.comment.clone().unwrap_or_default();
        println!("{i:3} {mv:6} {eval:>7} prof. {:2} {j}", p.depth);
    }
    for (name, r) in [("Blancs", &rv.white), ("Noirs", &rv.black)] {
        println!(
            "{name} : {} imprécisions, {} erreurs, {} gaffes, perte moyenne {:?}, précision {:.0?} (phases {:.0?})",
            r.inaccuracies, r.mistakes, r.blunders, r.acpl, r.accuracy, r.phases
        );
    }
    println!("Milieu de partie à la position {:?}, finale à {:?}", rv.middlegame, rv.endgame);
    let blob = review::encode(game.fen.as_deref(), &line.codes, &raw, &rv);
    println!("Analyse enregistrée : {} octets", blob.len());
}
