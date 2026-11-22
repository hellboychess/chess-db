//! Arbre d'ouvertures et zone Référence (étape 16).
//!
//! Pour une position, l'index des positions donne les parties qui l'atteignent et le
//! demi-coup où elles l'atteignent ([`super::Database::position_hits`]). Le coup suivant
//! de chaque partie se lit alors en un octet dans `games.bin` (rang du coup parmi les
//! coups légaux triés, voir [`movecode`]) : toutes ces parties sont dans la même
//! position, le même rang désigne donc le même coup. Rien n'est rejoué.
//!
//! Par coup : nombre de parties, score Blancs / nulle / Noirs, Elo moyen du joueur qui
//! joue le coup et dernière année jouée. Pour la zone Référence : score de la position
//! et joueurs les plus notables (Elo le plus haut atteint dans ces parties).

use std::time::Instant;

use serde::Serialize;
use shakmaty::{Chess, Color, Position};

use super::positions::Hit;
use super::query::Score;
use super::record::{IndexRecord, RECORD_SIZE};
use super::{Database, Result};
use crate::parser::fields::GameResult;
use crate::parser::movecode;
use crate::position::{LegalMove, legal_move};

/// Joueurs notables gardés pour la zone Référence.
const NOTABLE_PLAYERS: usize = 12;
/// Au-delà de ce nombre de parties, le calcul est réparti sur plusieurs fils.
const PARALLEL_ABOVE: usize = 100_000;

/// Un coup joué dans la position.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeMove {
    /// Le coup (SAN, UCI, cases, position atteinte), prêt à être joué sur l'échiquier.
    #[serde(rename = "move")]
    pub mv: LegalMove,
    pub games: u64,
    pub score: Score,
    /// Elo moyen du joueur qui joue le coup (parties où il est connu), 0 si aucun.
    pub average_elo: u16,
    /// Parties où cet Elo est connu.
    pub rated_games: u64,
    /// Dernière année où le coup a été joué (0 si aucune date).
    pub last_year: u16,
}

/// Un joueur des parties qui atteignent la position.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotablePlayer {
    pub id: u32,
    pub name: String,
    /// Elo le plus haut du joueur dans ces parties (0 si inconnu).
    pub elo: u16,
    pub games: u64,
    /// Points marqués par le joueur (une nulle : ½), parties sans résultat exclues.
    pub points: f64,
    /// Parties avec un résultat.
    pub scored: u64,
}

/// Arbre d'ouvertures d'une position.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionTree {
    /// Parties qui atteignent la position (transpositions comprises).
    pub games: u64,
    pub score: Score,
    /// Coups suivants, du plus joué au moins joué.
    pub moves: Vec<TreeMove>,
    /// Parties qui s'arrêtent dans cette position.
    pub ended: u64,
    /// Joueurs les plus notables, du plus fort au moins fort.
    pub players: Vec<NotablePlayer>,
    /// Profondeur de l'index : une position atteinte seulement plus tard n'est pas trouvée.
    pub depth: u16,
    pub elapsed_ms: f64,
}

/// Cumul pour un coup (indice : son code dans `games.bin`).
#[derive(Debug, Clone, Copy, Default)]
struct MoveAcc {
    games: u64,
    results: [u64; 4],
    elo_sum: u64,
    rated: u64,
    last_date: u32,
}

/// Cumuls par numéro de joueur, en tableaux séparés : des tableaux de zéros sont
/// alloués sans être écrits, seules les pages des joueurs rencontrés coûtent.
struct PlayerAcc {
    elo: Vec<u16>,
    games: Vec<u32>,
    /// Demi-points et parties avec un résultat.
    half_points: Vec<u32>,
    scored: Vec<u32>,
}

impl PlayerAcc {
    fn new(n: usize) -> PlayerAcc {
        PlayerAcc { elo: vec![0; n], games: vec![0; n], half_points: vec![0; n], scored: vec![0; n] }
    }
}

/// `index.bin` et `games.bin` projetés : lisibles depuis plusieurs fils, contrairement
/// à la base elle-même (connexion SQLite).
struct Files<'a> {
    index: &'a [u8],
    games: &'a [u8],
}

/// Cumuls d'une partie des parties trouvées.
struct Acc {
    moves: Box<[MoveAcc; 256]>,
    results: [u64; 4],
    ended: u64,
    /// Par numéro de joueur ; `touched` liste les joueurs rencontrés.
    players: PlayerAcc,
    touched: Vec<u32>,
}

impl Acc {
    fn new(players: usize) -> Acc {
        Acc {
            moves: Box::new([MoveAcc::default(); 256]),
            results: [0; 4],
            ended: 0,
            players: PlayerAcc::new(players + 1),
            touched: Vec::new(),
        }
    }

    fn player(&mut self, id: u32, elo: u16, half_points: Option<u32>) {
        let (i, p) = (id as usize, &mut self.players);
        if i >= p.games.len() {
            return;
        }
        if p.games[i] == 0 {
            self.touched.push(id);
        }
        p.games[i] += 1;
        p.elo[i] = p.elo[i].max(elo);
        if let Some(h) = half_points {
            p.half_points[i] += h;
            p.scored[i] += 1;
        }
    }

    fn add(&mut self, files: &Files, hit: Hit, turn: Color) {
        let o = hit.game as usize * RECORD_SIZE;
        let Some(bytes) = files.index.get(o..o + RECORD_SIZE) else { return };
        let rec = IndexRecord::from_bytes(bytes);
        let result = GameResult::from_u8(rec.result);
        self.results[result as usize] += 1;
        let next = if hit.ply < rec.plycount { files.games.get(rec.offset as usize + hit.ply as usize).copied() } else { None };
        match next {
            Some(code) => {
                let m = &mut self.moves[code as usize];
                m.games += 1;
                m.results[result as usize] += 1;
                let elo = if turn == Color::White { rec.white_elo } else { rec.black_elo };
                if elo > 0 {
                    m.elo_sum += elo as u64;
                    m.rated += 1;
                }
                m.last_date = m.last_date.max(rec.date);
            }
            None => self.ended += 1,
        }
        let (white, black) = match result {
            GameResult::WhiteWins => (Some(2), Some(0)),
            GameResult::BlackWins => (Some(0), Some(2)),
            GameResult::Draw => (Some(1), Some(1)),
            GameResult::Unknown => (None, None),
        };
        if rec.white_id != 0 {
            self.player(rec.white_id, rec.white_elo, white);
        }
        if rec.black_id != 0 {
            self.player(rec.black_id, rec.black_elo, black);
        }
    }

    fn merge(&mut self, other: Acc) {
        for (a, b) in self.moves.iter_mut().zip(other.moves.iter()) {
            a.games += b.games;
            for i in 0..4 {
                a.results[i] += b.results[i];
            }
            a.elo_sum += b.elo_sum;
            a.rated += b.rated;
            a.last_date = a.last_date.max(b.last_date);
        }
        for i in 0..4 {
            self.results[i] += other.results[i];
        }
        self.ended += other.ended;
        let (a, b) = (&mut self.players, &other.players);
        for id in other.touched {
            let i = id as usize;
            if a.games[i] == 0 {
                self.touched.push(id);
            }
            a.games[i] += b.games[i];
            a.elo[i] = a.elo[i].max(b.elo[i]);
            a.half_points[i] += b.half_points[i];
            a.scored[i] += b.scored[i];
        }
    }
}

fn score_of(results: &[u64; 4]) -> Score {
    Score {
        white_wins: results[GameResult::WhiteWins as usize],
        draws: results[GameResult::Draw as usize],
        black_wins: results[GameResult::BlackWins as usize],
        unknown: results[GameResult::Unknown as usize],
    }
}

/// Arbre d'ouvertures de la position `pos`, pour les parties `hits` qui l'atteignent.
pub fn tree(db: &Database, pos: &Chess, hits: &[Hit], threads: usize) -> PositionTree {
    let start = Instant::now();
    let turn = pos.turn();
    let players = db.player_count();
    let files = Files { index: db.index_map.as_deref().unwrap_or(&[]), games: db.games_map.as_deref().unwrap_or(&[]) };
    let files = &files;
    let acc = if hits.len() > PARALLEL_ABOVE && threads > 1 {
        let chunk = hits.len().div_ceil(threads);
        std::thread::scope(|s| {
            let parts: Vec<_> = hits
                .chunks(chunk)
                .map(|part| {
                    s.spawn(move || {
                        let mut acc = Acc::new(players);
                        for &h in part {
                            acc.add(files, h, turn);
                        }
                        acc
                    })
                })
                .collect();
            let mut parts = parts.into_iter().map(|p| p.join().expect("calcul de l'arbre interrompu"));
            let mut acc = parts.next().unwrap_or_else(|| Acc::new(players));
            for p in parts {
                acc.merge(p);
            }
            acc
        })
    } else {
        let mut acc = Acc::new(players);
        for &h in hits {
            acc.add(files, h, turn);
        }
        acc
    };

    // Les codes ne valent que pour cette position : on les décode une seule fois chacun.
    let mut legals = pos.legal_moves();
    legals.sort_unstable_by_key(movecode::move_key);
    let mut moves: Vec<TreeMove> = acc
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.games > 0)
        .filter_map(|(code, m)| {
            let mv = *legals.get(code)?;
            Some(TreeMove {
                mv: legal_move(pos, mv),
                games: m.games,
                score: score_of(&m.results),
                average_elo: m.elo_sum.checked_div(m.rated).unwrap_or(0) as u16,
                rated_games: m.rated,
                last_year: (m.last_date / 10000) as u16,
            })
        })
        .collect();
    moves.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.mv.san.cmp(&b.mv.san)));

    let mut notable: Vec<u32> = acc.touched.clone();
    let p = &acc.players;
    let key = |id: &u32| (p.elo[*id as usize], p.games[*id as usize]);
    let k = NOTABLE_PLAYERS.min(notable.len());
    if k > 0 && notable.len() > k {
        notable.select_nth_unstable_by(k - 1, |a, b| key(b).cmp(&key(a)));
        notable.truncate(k);
    }
    notable.sort_by(|a, b| key(b).cmp(&key(a)).then_with(|| a.cmp(b)));
    let players = notable
        .into_iter()
        .map(|id| {
            let i = id as usize;
            NotablePlayer {
                id,
                name: db.players.name(id).to_owned(),
                elo: p.elo[i],
                games: p.games[i] as u64,
                points: p.half_points[i] as f64 / 2.0,
                scored: p.scored[i] as u64,
            }
        })
        .collect();

    PositionTree {
        games: hits.len() as u64,
        score: score_of(&acc.results),
        moves,
        ended: acc.ended,
        players,
        depth: db.position_index().map_or(0, |i| i.depth()),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    }
}

impl Database {
    /// Arbre d'ouvertures de la position `fen`. Erreur si la FEN est invalide ; `None`
    /// si l'index des positions n'est pas construit.
    pub fn position_tree(&self, fen: &str, threads: usize) -> Result<Option<PositionTree>> {
        let start = Instant::now();
        let pos = crate::parser::position_from_fen(fen)
            .map_err(|e| super::DbError::Corrupt(crate::msg!("backend.db.detail.positionInvalid", error = e.to_string())))?;
        let Some(hits) = self.position_hits(fen)? else { return Ok(None) };
        let mut t = tree(self, &pos, &hits, threads);
        t.elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        Ok(Some(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::positions::DEFAULT_DEPTH;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    const PGN: &str = "[White \"Carlsen\"]\n[Black \"A\"]\n[WhiteElo \"2850\"]\n[BlackElo \"2600\"]\n[Date \"2019.01.01\"]\n[Result \"1-0\"]\n\n1. e4 c5 2. Nf3 d6 1-0\n\n\
        [White \"B\"]\n[Black \"Carlsen\"]\n[WhiteElo \"2500\"]\n[BlackElo \"2860\"]\n[Date \"2021.05.01\"]\n[Result \"0-1\"]\n\n1. e4 c5 2. Nc3 Nc6 0-1\n\n\
        [White \"C\"]\n[Black \"D\"]\n[Date \"2015.??.??\"]\n[Result \"1/2-1/2\"]\n\n1. Nf3 c5 2. e4 d6 1/2-1/2\n\n\
        [White \"E\"]\n[Black \"F\"]\n[WhiteElo \"2400\"]\n[Result \"*\"]\n\n1. e4 c5 *\n\n\
        [White \"G\"]\n[Black \"H\"]\n[Result \"1-0\"]\n\n1. d4 d5 1-0\n";

    fn base() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        db.build_position_index(DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        (dir, db)
    }

    #[test]
    fn coups_suivants_apres_1e4_c5() {
        let (_d, db) = base();
        // Après 1.e4 c5 : parties 0, 1 et 3.
        let fen = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let t = db.position_tree(fen, 1).unwrap().unwrap();
        assert_eq!(t.games, 3);
        assert_eq!(t.ended, 1); // la partie 3 s'arrête là
        assert_eq!((t.score.white_wins, t.score.draws, t.score.black_wins, t.score.unknown), (1, 0, 1, 1));
        let sans: Vec<&str> = t.moves.iter().map(|m| m.mv.san.as_str()).collect();
        assert_eq!(sans, ["Nc3", "Nf3"]); // à égalité de parties : ordre alphabétique
        let nf3 = &t.moves[1];
        assert_eq!(nf3.games, 1);
        assert_eq!(nf3.mv.uci, "g1f3");
        assert_eq!(nf3.average_elo, 2850);
        assert_eq!(nf3.last_year, 2019);
        assert_eq!(t.moves[0].last_year, 2021);
        assert_eq!(t.moves[0].average_elo, 2500);
        // La partie 2 transpose (2.e4 après 1.Cf3 c5) : son coup suivant est 2...d6, côté Noirs.
        let black_fen = "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2";
        let t = db.position_tree(black_fen, 1).unwrap().unwrap();
        assert_eq!(t.games, 2);
        assert_eq!(t.moves.len(), 1);
        assert_eq!(t.moves[0].mv.san, "d6");
        assert_eq!(t.moves[0].games, 2);
        assert_eq!(t.moves[0].average_elo, 2600); // seule la partie 0 a l'Elo des Noirs
        assert_eq!(t.moves[0].last_year, 2019);
    }

    #[test]
    fn position_initiale_et_joueurs_notables() {
        let (_d, db) = base();
        let t = db.position_tree(START, 1).unwrap().unwrap();
        assert_eq!(t.games, 5);
        let sans: Vec<(&str, u64)> = t.moves.iter().map(|m| (m.mv.san.as_str(), m.games)).collect();
        assert_eq!(sans, [("e4", 3), ("Nf3", 1), ("d4", 1)]);
        assert_eq!(t.players[0].name, "Carlsen");
        assert_eq!(t.players[0].elo, 2860);
        assert_eq!(t.players[0].games, 2);
        assert_eq!(t.players[0].points, 2.0);
        // Calcul réparti : même résultat.
        let par = tree(&db, &Chess::default(), &db.position_hits(START).unwrap().unwrap(), 3);
        assert_eq!(par.moves.len(), t.moves.len());
    }

    #[test]
    fn cumuls_fusionnes() {
        let (_d, db) = base();
        let hits = db.position_hits(START).unwrap().unwrap();
        let files = Files { index: db.index_map.as_deref().unwrap(), games: db.games_map.as_deref().unwrap() };
        let one = |hs: &[Hit]| {
            let mut a = Acc::new(db.player_count());
            for &h in hs {
                a.add(&files, h, Color::White);
            }
            a
        };
        let mut a = one(&hits[..2]);
        a.merge(one(&hits[2..]));
        let all = one(&hits);
        assert_eq!(a.results, all.results);
        assert_eq!(a.touched.len(), all.touched.len());
        for code in 0..256 {
            assert_eq!(a.moves[code].games, all.moves[code].games);
            assert_eq!(a.moves[code].elo_sum, all.moves[code].elo_sum);
        }
    }
}
