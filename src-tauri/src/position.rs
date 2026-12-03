//! Coups légaux d'une position et validation d'une position saisie, pour
//! l'échiquier interactif. Fonctions pures : elles ne touchent pas à la base.

use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode, FromSetup, Position, PositionError, PositionErrorKinds, Role};

use crate::parser::position_from_fen;

fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

/// Un coup légal et la position qu'il donne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegalMove {
    /// Départ + arrivée (`e2e4`, `e7e8q`) ; roque noté roi → case finale (`e1g1`).
    pub uci: String,
    pub san: String,
    pub from: String,
    pub to: String,
    /// Pièce de promotion (`q`, `r`, `b`, `n`), absente sinon.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub promotion: Option<char>,
    /// Position après le coup.
    pub fen: String,
}

/// Une position et tout ce qu'il faut pour y jouer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionMoves {
    pub fen: String,
    pub moves: Vec<LegalMove>,
    /// Fin de partie atteinte : `mat`, `pat`, `matériel insuffisant`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
}

/// Le coup `mv`, légal dans `pos`, avec sa notation et la position qu'il donne.
pub fn legal_move(pos: &Chess, mv: shakmaty::Move) -> LegalMove {
    let uci = UciMove::from_move(mv, pos.castles().mode());
    let (from, to) = match &uci {
        UciMove::Normal { from, to, .. } => (from.to_string(), to.to_string()),
        _ => (String::new(), String::new()),
    };
    let mut after = pos.clone();
    let san = SanPlus::from_move_and_play_unchecked(&mut after, mv).to_string();
    LegalMove { uci: uci.to_string(), san, from, to, promotion: mv.promotion().map(Role::char), fen: fen_of(&after) }
}

/// Coups légaux de la position `fen`.
pub fn legal_moves(fen: &str) -> Result<PositionMoves, String> {
    let pos = position_from_fen(fen)?;
    let moves = pos.legal_moves().into_iter().map(|mv| legal_move(&pos, mv)).collect();
    let end = if pos.is_checkmate() {
        Some("mat")
    } else if pos.is_stalemate() {
        Some("pat")
    } else if pos.is_insufficient_material() {
        Some("matériel insuffisant")
    } else {
        None
    };
    Ok(PositionMoves { fen: fen_of(&pos), moves, end: end.map(str::to_owned) })
}

/// Résultat de la validation d'une position saisie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckedPosition {
    /// FEN corrigée (droits de roque et prise en passant impossibles retirés).
    pub fen: String,
    /// Corrections apportées, à signaler à l'utilisateur.
    pub warnings: Vec<String>,
}

/// Raisons du refus d'une position : un message par défaut trouvé (clés `backend.position.*`).
fn explain(kinds: PositionErrorKinds) -> String {
    let reasons: [(PositionErrorKinds, &str); 7] = [
        (PositionErrorKinds::EMPTY_BOARD, crate::msg!("backend.position.emptyBoard")),
        (PositionErrorKinds::MISSING_KING, crate::msg!("backend.position.missingKing")),
        (PositionErrorKinds::TOO_MANY_KINGS, crate::msg!("backend.position.tooManyKings")),
        (PositionErrorKinds::PAWNS_ON_BACKRANK, crate::msg!("backend.position.pawnsOnBackRank")),
        (PositionErrorKinds::OPPOSITE_CHECK, crate::msg!("backend.position.oppositeCheck")),
        (PositionErrorKinds::IMPOSSIBLE_CHECK, crate::msg!("backend.position.impossibleCheck")),
        (PositionErrorKinds::TOO_MUCH_MATERIAL, crate::msg!("backend.position.tooMuchMaterial")),
    ];
    let found: Vec<&str> = reasons.iter().filter(|(k, _)| kinds.contains(*k)).map(|(_, r)| *r).collect();
    if found.is_empty() {
        crate::msg!("backend.position.impossible").to_owned()
    } else {
        // Chaque raison est un message, traduit par l'interface dans la liste.
        crate::msg!("backend.position.refused", reasons = found.join(", "))
    }
}

/// Vérifie une position saisie. Les droits de roque et la case de prise en
/// passant impossibles sont retirés avec un avertissement ; les autres
/// défauts (roi absent, pion en première rangée…) rendent la position refusée.
pub fn check_position(fen: &str) -> Result<CheckedPosition, String> {
    let parsed = Fen::from_ascii(fen.trim().as_bytes()).map_err(|e| crate::msg!("backend.position.badFen", error = e.to_string()))?;
    let setup = parsed.into_setup();
    let mut warnings = Vec::new();
    let pos = match Chess::from_setup(setup, CastlingMode::Standard) {
        Ok(pos) => pos,
        Err(err) => {
            let kinds = err.kinds();
            let fixable = PositionErrorKinds::INVALID_CASTLING_RIGHTS | PositionErrorKinds::INVALID_EP_SQUARE;
            if !(kinds - fixable).is_empty() {
                return Err(explain(kinds));
            }
            if kinds.contains(PositionErrorKinds::INVALID_CASTLING_RIGHTS) {
                warnings.push(crate::msg!("backend.position.castlingRemoved").to_owned());
            }
            if kinds.contains(PositionErrorKinds::INVALID_EP_SQUARE) {
                warnings.push(crate::msg!("backend.position.epRemoved").to_owned());
            }
            let fixed: Result<Chess, PositionError<Chess>> =
                err.ignore_invalid_castling_rights().or_else(PositionError::ignore_invalid_ep_square);
            fixed.map_err(|e| explain(e.kinds()))?
        }
    };
    Ok(CheckedPosition { fen: fen_of(&pos), warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn vingt_coups_au_depart() {
        let p = legal_moves(START).unwrap();
        assert_eq!(p.moves.len(), 20);
        let e4 = p.moves.iter().find(|m| m.uci == "e2e4").unwrap();
        assert_eq!((e4.san.as_str(), e4.from.as_str(), e4.to.as_str()), ("e4", "e2", "e4"));
        assert_eq!(e4.fen, "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1");
        assert!(p.end.is_none());
    }

    #[test]
    fn roque_et_promotion() {
        let p = legal_moves("r3k2r/1P6/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        let castle = p.moves.iter().find(|m| m.san == "O-O").unwrap();
        assert_eq!((castle.uci.as_str(), castle.to.as_str()), ("e1g1", "g1"));
        let promos: Vec<_> = p.moves.iter().filter(|m| m.from == "b7" && m.to == "b8").collect();
        assert_eq!(promos.len(), 4);
        assert!(promos.iter().any(|m| m.promotion == Some('q') && m.uci == "b7b8q"));
        let take = p.moves.iter().find(|m| m.uci == "b7a8n").unwrap();
        assert_eq!(take.san, "bxa8=N");
    }

    #[test]
    fn mat_et_pat() {
        let mat = legal_moves("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3").unwrap();
        assert_eq!((mat.moves.len(), mat.end.as_deref()), (0, Some("mat")));
        let pat = legal_moves("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert_eq!(pat.end.as_deref(), Some("pat"));
    }

    #[test]
    fn position_saisie() {
        // Roques impossibles : retirés avec un avertissement.
        let ok = check_position("4k3/8/8/8/8/8/8/4K3 w KQkq - 0 1").unwrap();
        assert_eq!(ok.fen, "4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        assert_eq!(ok.warnings.len(), 1);
        // Défauts bloquants : message « position refusée » avec ses raisons.
        let missing = check_position("8/8/8/8/8/8/8/4K3 w - - 0 1").unwrap_err();
        assert!(crate::i18n::is_msg(&missing, "backend.position.refused"), "{missing}");
        assert!(missing.contains("backend.position.missingKing"), "{missing}");
        assert!(check_position("4k3/8/8/8/8/8/8/P3K3 w - - 0 1").unwrap_err().contains("backend.position.pawnsOnBackRank"));
        assert!(crate::i18n::is_msg(&check_position("n'importe quoi").unwrap_err(), "backend.position.badFen"));
        assert!(check_position(START).unwrap().warnings.is_empty());
    }
}
