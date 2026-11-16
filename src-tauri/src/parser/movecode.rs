//! Encodage compact des coups : 1 octet par demi-coup.
//!
//! Un coup est stocké comme son **rang** dans la liste des coups légaux de la
//! position, triée par une clé canonique `(from, to, promotion)`. Il y a au plus
//! 218 coups légaux dans une position d'échecs, donc le rang tient dans un `u8`.
//!
//! Le tri canonique rend l'encodage indépendant de l'ordre de génération de
//! `shakmaty` : une mise à jour de la crate ne peut pas corrompre une base.

use shakmaty::{Chess, Color, EnPassantMode, FromSetup, Move, Position};

/// Clé canonique d'un coup : 6 bits départ, 6 bits arrivée, 3 bits promotion.
/// Le roque est représenté roi → tour (convention shakmaty), ce qui reste unique.
#[inline]
pub fn move_key(m: &Move) -> u16 {
    let from = m.from().map_or(0, |s| s as u16);
    let to = m.to() as u16;
    let promo = m.promotion().map_or(0, |r| r as u16);
    (from << 9) | (to << 3) | promo
}

/// Encode `m` (qui doit être légal dans `pos`) en un octet.
#[inline]
pub fn encode_move(pos: &Chess, m: &Move) -> u8 {
    let key = move_key(m);
    // Rang = nombre de coups légaux dont la clé est plus petite : pas besoin de trier.
    pos.legal_moves().iter().filter(|x| move_key(x) < key).count() as u8
}

/// Code du coup nul (`--`), hors de la plage des rangs (au plus 218 coups légaux).
pub const NULL_MOVE: u8 = 255;

/// Coup nul : le trait passe sans que rien ne bouge (analyse de menace dans les
/// commentaires). `None` si le camp au trait est en échec.
pub fn play_null(pos: &Chess) -> Option<Chess> {
    let mut setup = pos.to_setup(EnPassantMode::Legal);
    setup.turn = !setup.turn;
    setup.ep_square = None;
    setup.halfmoves = setup.halfmoves.saturating_add(1);
    // Comme après un vrai coup : le numéro avance après le coup des Noirs.
    if setup.turn == Color::White {
        setup.fullmoves = setup.fullmoves.saturating_add(1);
    }
    Chess::from_setup(setup, pos.castles().mode()).ok()
}

/// Décode un octet en coup légal de `pos`. `None` si le code est hors limites
/// (base corrompue ou position de départ incohérente).
#[inline]
pub fn decode_move(pos: &Chess, code: u8) -> Option<Move> {
    let mut legals = pos.legal_moves();
    legals.sort_unstable_by_key(move_key);
    legals.get(code as usize).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::san::San;

    fn roundtrip(start: Chess, sans: &[&str]) {
        let mut enc_pos = start.clone();
        let mut codes = Vec::new();
        let mut played = Vec::new();
        for san in sans {
            let m = san.parse::<San>().unwrap().to_move(&enc_pos).unwrap();
            codes.push(encode_move(&enc_pos, &m));
            played.push(m);
            enc_pos.play_unchecked(m);
        }
        let mut dec_pos = start;
        for (code, expected) in codes.iter().zip(&played) {
            let m = decode_move(&dec_pos, *code).expect("code valide");
            assert_eq!(&m, expected);
            dec_pos.play_unchecked(m);
        }
        assert_eq!(dec_pos, enc_pos);
    }

    #[test]
    fn roundtrip_roques_prise_en_passant_promotion() {
        // Contient : deux prises en passant, grand et petit roque, promotion en dame et sous-promotion.
        let sans = [
            "e4", "d5", "e5", "f5", "exf6", "Nc6", "fxg7", "Bd7", "gxh8=N", "e6", "Nf3", "Qe7",
            "Bc4", "O-O-O", "O-O", "a5", "d4", "a4", "b4", "axb3", "Re1", "bxa2", "Bd2", "axb1=Q",
            "Rxb1",
        ];
        roundtrip(Chess::default(), &sans);
    }

    #[test]
    fn code_hors_limites() {
        assert!(decode_move(&Chess::default(), 20).is_none()); // 20 coups légaux : 0..=19
        assert!(decode_move(&Chess::default(), 19).is_some());
    }
}
