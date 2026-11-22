//! Heumas : petit moteur intégré qui classe les coups candidats d'une saisie au
//! clic (clic sur une pièce : ses coups ; clic sur une case : les coups qui y
//! arrivent), comme l'assistant de saisie de ChessBase.
//!
//! Indépendant des moteurs UCI : rien à installer, réponse immédiate.
//! Recherche alpha-bêta classique (approfondissement itératif, quiescence sur
//! les prises, extension d'échec, table de transposition, coups « killer »),
//! évaluation matériel + tables de cases, interpolée entre milieu de partie et
//! finale pour le roi. La profondeur (« Heumas Ply ») vient des réglages ; un
//! plafond de nœuds et de temps garantit la réponse : si la profondeur demandée
//! n'est pas atteinte, le classement de la dernière profondeur complète sert.
//!
//! Chaque candidat est cherché avec une fenêtre complète : on veut le score
//! exact de tous, pas seulement du meilleur (le 2ᵉ et le 3ᵉ choix servent au
//! cycle de propositions).

use std::time::{Duration, Instant};

use serde::Serialize;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{Chess, Color, EnPassantMode, Move, Position, Role};

use crate::parser::position_from_fen;

/// Profondeur maximale proposée dans les réglages.
pub const MAX_PLY: u32 = 8;
/// Score d'un mat immédiat ; un mat en n demi-coups vaut `MATE - n`.
pub const MATE: i32 = 30_000;
const INF: i32 = 32_000;
/// Au-delà (en valeur absolue), un score annonce un mat.
const MATE_BOUND: i32 = MATE - 1_000;
/// Profondeur de pile maximale (recherche + quiescence + extensions).
const MAX_DEPTH: usize = 64;
/// Entrées de la table de transposition (puissance de 2, ~3 Mo).
const TT_SIZE: usize = 1 << 17;

/// Plafonds d'une recherche.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub nodes: u64,
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { nodes: 5_000_000, time: Duration::from_millis(500) }
    }
}

/// Un coup candidat et son score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedMove {
    /// Le coup tel qu'il a été demandé (`e2e4`, `e7e8q`, roque roi → case finale).
    pub uci: String,
    /// Centipions du point de vue du camp au trait ; mat : ±(30 000 − demi-coups).
    pub score: i32,
}

/// Les candidats, du meilleur au moins bon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranking {
    pub moves: Vec<RankedMove>,
    /// Profondeur complète atteinte (0 : aucune, ordre heuristique seulement).
    pub depth: u32,
}

/// Classe les coups `candidates` (notation UCI) de la position `fen`, avec une
/// recherche de `ply` demi-coups (borné à 1..=MAX_PLY). Les coups illisibles ou
/// illégaux et les doublons sont ignorés.
pub fn rank(fen: &str, candidates: &[String], ply: u32) -> Result<Ranking, String> {
    let pos = position_from_fen(fen)?;
    let mut moves: Vec<(String, Move)> = Vec::with_capacity(candidates.len());
    for uci in candidates {
        let Some(mv) = UciMove::from_ascii(uci.as_bytes()).ok().and_then(|u| u.to_move(&pos).ok()) else {
            continue;
        };
        if !moves.iter().any(|(_, m)| *m == mv) {
            moves.push((uci.clone(), mv));
        }
    }
    Ok(rank_moves(&pos, moves, ply.clamp(1, MAX_PLY), Limits::default()))
}

/// Classe des coups légaux de `pos` (voir [`rank`]).
pub fn rank_moves(pos: &Chess, moves: Vec<(String, Move)>, ply: u32, limits: Limits) -> Ranking {
    let mut s = Searcher::new(limits);
    let mut root: Vec<(String, Move, i32)> = moves
        .into_iter()
        .map(|(uci, mv)| {
            let key = s.order_key(pos, mv, None, 0);
            (uci, mv, key)
        })
        .collect();
    root.sort_by_key(|r| -r.2);

    let root_hash = hash(pos);
    let mut done = 0;
    let mut scores = Vec::with_capacity(root.len());
    for depth in 1..=ply as i32 {
        scores.clear();
        for (_, mv, _) in &root {
            let mut child = pos.clone();
            child.play_unchecked(*mv);
            s.path.clear();
            s.path.push(root_hash);
            let score = -s.negamax(&child, depth - 1, -INF, INF, 1);
            if s.stopped {
                break;
            }
            scores.push(score);
        }
        if s.stopped {
            break;
        }
        for (r, &score) in root.iter_mut().zip(&scores) {
            r.2 = score;
        }
        // Tri stable : à égalité, l'ordre de la profondeur précédente reste.
        root.sort_by_key(|r| -r.2);
        done = depth as u32;
    }
    if done == 0 {
        // Aucune profondeur complète (plafond minuscule) : ordre heuristique, scores inconnus.
        for r in &mut root {
            r.2 = 0;
        }
    }
    Ranking { moves: root.into_iter().map(|(uci, _, score)| RankedMove { uci, score }).collect(), depth: done }
}

// --- Recherche ---

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Bound {
    #[default]
    Exact,
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy, Default)]
struct Entry {
    key: u64,
    depth: i8,
    bound: Bound,
    score: i32,
    best: Option<Move>,
}

struct Searcher {
    limits: Limits,
    start: Instant,
    nodes: u64,
    stopped: bool,
    tt: Vec<Entry>,
    killers: [[Option<Move>; 2]; MAX_DEPTH],
    /// Positions de la ligne en cours (répétition = nulle).
    path: Vec<u64>,
}

fn hash(pos: &Chess) -> u64 {
    pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// Score de mat ramené à la position rangée (indépendant de la distance à la racine).
fn to_tt(score: i32, ply: usize) -> i32 {
    if score > MATE_BOUND {
        score + ply as i32
    } else if score < -MATE_BOUND {
        score - ply as i32
    } else {
        score
    }
}

fn from_tt(score: i32, ply: usize) -> i32 {
    if score > MATE_BOUND {
        score - ply as i32
    } else if score < -MATE_BOUND {
        score + ply as i32
    } else {
        score
    }
}

impl Searcher {
    fn new(limits: Limits) -> Self {
        Searcher {
            limits,
            start: Instant::now(),
            nodes: 0,
            stopped: false,
            tt: vec![Entry::default(); TT_SIZE],
            killers: [[None; 2]; MAX_DEPTH],
            path: Vec::with_capacity(MAX_DEPTH),
        }
    }

    fn tick(&mut self) {
        self.nodes += 1;
        if self.nodes >= self.limits.nodes || (self.nodes & 1023 == 0 && self.start.elapsed() >= self.limits.time) {
            self.stopped = true;
        }
    }

    /// Ordre d'essai : coup de la table, prises (victime la plus forte par
    /// l'attaquant le plus faible), promotions, killers, puis gain de case.
    fn order_key(&self, pos: &Chess, mv: Move, tt_move: Option<Move>, ply: usize) -> i32 {
        if tt_move == Some(mv) {
            return 1_000_000;
        }
        let promo = mv.promotion().map_or(0, value);
        if let Some(victim) = mv.capture() {
            return 100_000 + 10 * value(victim) - value(mv.role()) + promo;
        }
        if promo > 0 {
            return 90_000 + promo;
        }
        if ply < MAX_DEPTH {
            if self.killers[ply][0] == Some(mv) {
                return 80_000;
            }
            if self.killers[ply][1] == Some(mv) {
                return 79_000;
            }
        }
        match mv.from() {
            Some(from) => {
                let white = pos.turn() == Color::White;
                pst(mv.role(), white, mv.to().to_usize(), 24) - pst(mv.role(), white, from.to_usize(), 24)
            }
            None => 0,
        }
    }

    fn negamax(&mut self, pos: &Chess, mut depth: i32, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.tick();
        if self.stopped {
            return 0;
        }
        let key = hash(pos);
        if self.path.contains(&key) || pos.is_insufficient_material() {
            return 0;
        }
        let in_check = pos.is_check();
        if in_check && ply < MAX_DEPTH - 16 {
            depth += 1;
        }
        if depth <= 0 {
            return self.quiesce(pos, alpha, beta, ply);
        }
        if ply >= MAX_DEPTH - 1 {
            return evaluate(pos);
        }

        let slot = (key as usize) & (TT_SIZE - 1);
        let entry = self.tt[slot];
        let mut tt_move = None;
        if entry.key == key {
            tt_move = entry.best;
            if entry.depth as i32 >= depth {
                let score = from_tt(entry.score, ply);
                match entry.bound {
                    Bound::Exact => return score,
                    Bound::Lower if score >= beta => return score,
                    Bound::Upper if score <= alpha => return score,
                    _ => {}
                }
            }
        }

        let legal = pos.legal_moves();
        if legal.is_empty() {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }
        let mut ordered: Vec<(i32, Move)> = legal.iter().map(|&mv| (self.order_key(pos, mv, tt_move, ply), mv)).collect();
        ordered.sort_unstable_by_key(|o| -o.0);

        let alpha0 = alpha;
        let mut best = -INF;
        let mut best_move = None;
        self.path.push(key);
        for (_, mv) in ordered {
            let mut child = pos.clone();
            child.play_unchecked(mv);
            let score = -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1);
            if self.stopped {
                self.path.pop();
                return 0;
            }
            if score > best {
                best = score;
                best_move = Some(mv);
            }
            if score > alpha {
                alpha = score;
                if alpha >= beta {
                    if !mv.is_capture() && mv.promotion().is_none() && self.killers[ply][0] != Some(mv) {
                        self.killers[ply][1] = self.killers[ply][0];
                        self.killers[ply][0] = Some(mv);
                    }
                    break;
                }
            }
        }
        self.path.pop();

        let bound = if best >= beta {
            Bound::Lower
        } else if best > alpha0 {
            Bound::Exact
        } else {
            Bound::Upper
        };
        self.tt[slot] = Entry { key, depth: depth.min(i8::MAX as i32) as i8, bound, score: to_tt(best, ply), best: best_move };
        best
    }

    /// Quiescence : prises et promotions seulement (toutes les parades en échec),
    /// pour ne pas évaluer une position au milieu d'un échange.
    fn quiesce(&mut self, pos: &Chess, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.tick();
        if self.stopped {
            return 0;
        }
        let in_check = pos.is_check();
        let mut best = -INF;
        if !in_check {
            let stand = evaluate(pos);
            if stand >= beta || ply >= MAX_DEPTH - 1 {
                return stand;
            }
            best = stand;
            alpha = alpha.max(stand);
        }
        let legal = pos.legal_moves();
        if in_check && legal.is_empty() {
            return -MATE + ply as i32;
        }
        if in_check && ply >= MAX_DEPTH - 1 {
            return evaluate(pos);
        }
        let mut ordered: Vec<(i32, Move)> = legal
            .iter()
            .filter(|mv| in_check || mv.is_capture() || mv.promotion().is_some())
            .map(|&mv| (self.order_key(pos, mv, None, MAX_DEPTH), mv))
            .collect();
        ordered.sort_unstable_by_key(|o| -o.0);
        for (_, mv) in ordered {
            let mut child = pos.clone();
            child.play_unchecked(mv);
            let score = -self.quiesce(&child, -beta, -alpha, ply + 1);
            if self.stopped {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        break;
                    }
                }
            }
        }
        best
    }
}

// --- Évaluation ---

fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight => 320,
        Role::Bishop => 330,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 2_000,
    }
}

// Tables de cases vues par les Blancs, 8ᵉ rangée en premier (comme un diagramme) :
// une pièce blanche sur la case `s` (a1 = 0) se lit à l'indice `s ^ 56`, une
// pièce noire à l'indice `s` (symétrie verticale).
#[rustfmt::skip]
const PAWN: [i32; 64] = [
     0,  0,  0,  0,  0,  0,  0,  0,
    50, 50, 50, 50, 50, 50, 50, 50,
    10, 10, 20, 30, 30, 20, 10, 10,
     5,  5, 10, 25, 25, 10,  5,  5,
     0,  0,  0, 20, 20,  0,  0,  0,
     5, -5,-10,  0,  0,-10, -5,  5,
     5, 10, 10,-20,-20, 10, 10,  5,
     0,  0,  0,  0,  0,  0,  0,  0,
];
#[rustfmt::skip]
const KNIGHT: [i32; 64] = [
   -50,-40,-30,-30,-30,-30,-40,-50,
   -40,-20,  0,  0,  0,  0,-20,-40,
   -30,  0, 10, 15, 15, 10,  0,-30,
   -30,  5, 15, 20, 20, 15,  5,-30,
   -30,  0, 15, 20, 20, 15,  0,-30,
   -30,  5, 10, 15, 15, 10,  5,-30,
   -40,-20,  0,  5,  5,  0,-20,-40,
   -50,-40,-30,-30,-30,-30,-40,-50,
];
#[rustfmt::skip]
const BISHOP: [i32; 64] = [
   -20,-10,-10,-10,-10,-10,-10,-20,
   -10,  0,  0,  0,  0,  0,  0,-10,
   -10,  0,  5, 10, 10,  5,  0,-10,
   -10,  5,  5, 10, 10,  5,  5,-10,
   -10,  0, 10, 10, 10, 10,  0,-10,
   -10, 10, 10, 10, 10, 10, 10,-10,
   -10,  5,  0,  0,  0,  0,  5,-10,
   -20,-10,-10,-10,-10,-10,-10,-20,
];
#[rustfmt::skip]
const ROOK: [i32; 64] = [
     0,  0,  0,  0,  0,  0,  0,  0,
     5, 10, 10, 10, 10, 10, 10,  5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
     0,  0,  0,  5,  5,  0,  0,  0,
];
#[rustfmt::skip]
const QUEEN: [i32; 64] = [
   -20,-10,-10, -5, -5,-10,-10,-20,
   -10,  0,  0,  0,  0,  0,  0,-10,
   -10,  0,  5,  5,  5,  5,  0,-10,
    -5,  0,  5,  5,  5,  5,  0, -5,
     0,  0,  5,  5,  5,  5,  0, -5,
   -10,  5,  5,  5,  5,  5,  0,-10,
   -10,  0,  5,  0,  0,  0,  0,-10,
   -20,-10,-10, -5, -5,-10,-10,-20,
];
#[rustfmt::skip]
const KING_MIDDLE: [i32; 64] = [
   -30,-40,-40,-50,-50,-40,-40,-30,
   -30,-40,-40,-50,-50,-40,-40,-30,
   -30,-40,-40,-50,-50,-40,-40,-30,
   -30,-40,-40,-50,-50,-40,-40,-30,
   -20,-30,-30,-40,-40,-30,-30,-20,
   -10,-20,-20,-20,-20,-20,-20,-10,
    20, 20,  0,  0,  0,  0, 20, 20,
    20, 30, 10,  0,  0, 10, 30, 20,
];
#[rustfmt::skip]
const KING_END: [i32; 64] = [
   -50,-40,-30,-20,-20,-30,-40,-50,
   -30,-20,-10,  0,  0,-10,-20,-30,
   -30,-10, 20, 30, 30, 20,-10,-30,
   -30,-10, 30, 40, 40, 30,-10,-30,
   -30,-10, 30, 40, 40, 30,-10,-30,
   -30,-10, 20, 30, 30, 20,-10,-30,
   -30,-30,  0,  0,  0,  0,-30,-30,
   -50,-30,-30,-30,-30,-30,-30,-50,
];

/// Valeur de case d'une pièce ; `phase` = 24 en début de partie, 0 sans pièces.
fn pst(role: Role, white: bool, square: usize, phase: i32) -> i32 {
    let i = if white { square ^ 56 } else { square };
    match role {
        Role::Pawn => PAWN[i],
        Role::Knight => KNIGHT[i],
        Role::Bishop => BISHOP[i],
        Role::Rook => ROOK[i],
        Role::Queen => QUEEN[i],
        Role::King => (KING_MIDDLE[i] * phase + KING_END[i] * (24 - phase)) / 24,
    }
}

/// Évaluation statique du point de vue du camp au trait.
fn evaluate(pos: &Chess) -> i32 {
    let board = pos.board();
    let mut phase = 0;
    let mut bishops = [0; 2];
    for (_, piece) in board.iter() {
        phase += match piece.role {
            Role::Knight | Role::Bishop => 1,
            Role::Rook => 2,
            Role::Queen => 4,
            _ => 0,
        };
        if piece.role == Role::Bishop {
            bishops[(piece.color == Color::Black) as usize] += 1;
        }
    }
    let phase = phase.min(24);
    let mut score = 0;
    for (sq, piece) in board.iter() {
        let white = piece.color == Color::White;
        let v = if piece.role == Role::King { 0 } else { value(piece.role) } + pst(piece.role, white, sq.to_usize(), phase);
        score += if white { v } else { -v };
    }
    if bishops[0] >= 2 {
        score += 30;
    }
    if bishops[1] >= 2 {
        score -= 30;
    }
    if pos.turn() == Color::White { score } else { -score }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_from(fen: &str, from: &str) -> Vec<String> {
        crate::position::legal_moves(fen).unwrap().moves.into_iter().filter(|m| m.from == from).map(|m| m.uci).collect()
    }

    fn order(r: &Ranking) -> Vec<&str> {
        r.moves.iter().map(|m| m.uci.as_str()).collect()
    }

    #[test]
    fn mat_en_un_en_tete() {
        let fen = "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1";
        for ply in [1, 4] {
            let r = rank(fen, &all_from(fen, "a1"), ply).unwrap();
            assert_eq!(r.moves[0].uci, "a1a8", "profondeur {ply}");
            assert_eq!(r.moves[0].score, MATE - 1);
            assert_eq!(r.depth, ply);
        }
    }

    #[test]
    fn prend_la_dame_en_prise() {
        let fen = "4k3/8/8/3q4/8/8/3R4/4K3 w - - 0 1";
        let r = rank(fen, &all_from(fen, "d2"), 3).unwrap();
        assert_eq!(r.moves[0].uci, "d2d5");
        assert!(r.moves[0].score > 400, "{:?}", r.moves);
    }

    #[test]
    fn reprend_avec_le_pion_pas_avec_la_dame() {
        // d5 est défendu par e6 : la prise de dame perd la dame.
        let fen = "4k3/8/4p3/3p4/2P5/8/8/3QK3 w - - 0 1";
        let r = rank(fen, &["d1d5".into(), "c4d5".into()], 4).unwrap();
        assert_eq!(order(&r), ["c4d5", "d1d5"]);
        assert!(r.moves[0].score - r.moves[1].score > 500, "{:?}", r.moves);
    }

    #[test]
    fn ne_met_pas_le_cavalier_en_prise() {
        // c5 est pris par b6, f6 (échec) par g7 ; c3 est sûre.
        let fen = "4k3/6p1/1p6/8/4N3/8/8/4K3 w - - 0 1";
        let r = rank(fen, &["e4c5".into(), "e4f6".into(), "e4c3".into()], 4).unwrap();
        assert_eq!(r.moves[0].uci, "e4c3");
        assert!(r.moves[1].score < -100 && r.moves[2].score < -100, "{:?}", r.moves);
    }

    #[test]
    fn coups_illegaux_et_doublons_ignores() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let r = rank(fen, &["e2e4".into(), "e2e5".into(), "zz".into(), "e2e4".into(), "g1f3".into()], 2).unwrap();
        let mut got = order(&r);
        got.sort();
        assert_eq!(got, ["e2e4", "g1f3"]);
    }

    #[test]
    fn roque_note_roi_vers_case_finale() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        let r = rank(fen, &["e1g1".into(), "e1c1".into(), "e1f1".into()], 2).unwrap();
        assert_eq!(r.moves.len(), 3);
    }

    #[test]
    fn plafond_de_noeuds_respecte() {
        let pos = position_from_fen("r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3").unwrap();
        let moves: Vec<(String, Move)> = pos.legal_moves().into_iter().map(|m| (String::new(), m)).collect();
        let n = moves.len();
        let r = rank_moves(&pos, moves, MAX_PLY, Limits { nodes: 20_000, time: Duration::from_secs(10) });
        assert_eq!(r.moves.len(), n);
        assert!(r.depth < MAX_PLY);
    }

    #[test]
    fn pat_vaut_zero_et_mat_passe_devant() {
        // Df7 pate le roi h8 ; De4 garde l'avantage ; Dg7 mate.
        let fen = "7k/8/5KQ1/8/8/8/8/8 w - - 0 1";
        let r = rank(fen, &["g6f7".into(), "g6e4".into(), "g6g7".into()], 3).unwrap();
        assert_eq!(order(&r), ["g6g7", "g6e4", "g6f7"]);
        assert_eq!(r.moves[0].score, MATE - 1);
        assert_eq!(r.moves[2].score, 0);
    }
}
