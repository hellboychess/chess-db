//! Enregistrement de taille fixe de `index.bin` (48 octets, little-endian).
//!
//! | octets | champ        | type |
//! |--------|--------------|------|
//! | 0..4   | white_id     | u32  |
//! | 4..8   | black_id     | u32  |
//! | 8..12  | event_id     | u32  |
//! | 12..16 | site_id      | u32  |
//! | 16..20 | date         | u32 (AAAAMMJJ) |
//! | 20..28 | offset       | u64 (dans games.bin) |
//! | 28..30 | white_elo    | u16  |
//! | 30..32 | black_elo    | u16  |
//! | 32..34 | eco          | u16 (1..=500) |
//! | 34..36 | plycount     | u16 (= octets dans games.bin) |
//! | 36     | result       | u8   |
//! | 37     | flags        | u8   |
//! | 38..40 | round        | u8 + u8 |
//! | 40..48 | extras       | u64 (dans extras.bin : tags supplémentaires + annotations) |

pub const RECORD_SIZE: usize = 48;

/// La partie a une position de départ non standard (FEN dans SQLite `game_fen`).
pub const FLAG_HAS_FEN: u8 = 1 << 0;
/// Une anomalie a été rencontrée à l'import (ligne tronquée au dernier coup valide).
pub const FLAG_PARSE_ERROR: u8 = 1 << 1;
/// Partie supprimée par l'utilisateur : barrée dans la liste, retirée au compactage.
pub const FLAG_DELETED: u8 = 1 << 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IndexRecord {
    pub white_id: u32,
    pub black_id: u32,
    pub event_id: u32,
    pub site_id: u32,
    pub date: u32,
    pub offset: u64,
    pub white_elo: u16,
    pub black_elo: u16,
    pub eco: u16,
    pub plycount: u16,
    pub result: u8,
    pub flags: u8,
    pub round: (u8, u8),
    /// Début de l'entrée de la partie dans `extras.bin` (longueur varint + contenu).
    pub extras: u64,
}

impl IndexRecord {
    pub fn to_bytes(&self) -> [u8; RECORD_SIZE] {
        let mut b = [0u8; RECORD_SIZE];
        b[0..4].copy_from_slice(&self.white_id.to_le_bytes());
        b[4..8].copy_from_slice(&self.black_id.to_le_bytes());
        b[8..12].copy_from_slice(&self.event_id.to_le_bytes());
        b[12..16].copy_from_slice(&self.site_id.to_le_bytes());
        b[16..20].copy_from_slice(&self.date.to_le_bytes());
        b[20..28].copy_from_slice(&self.offset.to_le_bytes());
        b[28..30].copy_from_slice(&self.white_elo.to_le_bytes());
        b[30..32].copy_from_slice(&self.black_elo.to_le_bytes());
        b[32..34].copy_from_slice(&self.eco.to_le_bytes());
        b[34..36].copy_from_slice(&self.plycount.to_le_bytes());
        b[36] = self.result;
        b[37] = self.flags;
        b[38] = self.round.0;
        b[39] = self.round.1;
        b[40..48].copy_from_slice(&self.extras.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8]) -> IndexRecord {
        let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        IndexRecord {
            white_id: u32_at(0),
            black_id: u32_at(4),
            event_id: u32_at(8),
            site_id: u32_at(12),
            date: u32_at(16),
            offset: u64::from_le_bytes(b[20..28].try_into().unwrap()),
            white_elo: u16_at(28),
            black_elo: u16_at(30),
            eco: u16_at(32),
            plycount: u16_at(34),
            result: b[36],
            flags: b[37],
            round: (b[38], b[39]),
            extras: u64::from_le_bytes(b[40..48].try_into().unwrap()),
        }
    }

    pub fn moves_end(&self) -> u64 {
        self.offset + self.plycount as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_octets() {
        let r = IndexRecord {
            white_id: 1,
            black_id: u32::MAX,
            event_id: 42,
            site_id: 7,
            date: 20240120,
            offset: 1 << 40,
            white_elo: 2830,
            black_elo: 2749,
            eco: 265,
            plycount: 87,
            result: 3,
            flags: FLAG_HAS_FEN | FLAG_PARSE_ERROR,
            round: (7, 3),
            extras: 1 << 33,
        };
        assert_eq!(IndexRecord::from_bytes(&r.to_bytes()), r);
    }
}
