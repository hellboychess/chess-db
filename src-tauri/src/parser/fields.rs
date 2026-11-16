//! Conversion des valeurs de tags PGN vers des champs compacts, et retour.

use encoding_rs::WINDOWS_1252;

/// Décode une valeur de tag : UTF-8 si valide, sinon Windows-1252 (sur-ensemble
/// de Latin-1, l'encodage de la plupart des vieilles bases PGN).
pub fn decode_text(bytes: &[u8]) -> String {
    let s = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(),
    };
    let trimmed = s.trim();
    if trimmed.len() == s.len() { s } else { trimmed.to_owned() }
}

/// Résultat d'une partie, stocké sur 1 octet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum GameResult {
    #[default]
    Unknown = 0,
    WhiteWins = 1,
    BlackWins = 2,
    Draw = 3,
}

impl GameResult {
    pub fn parse(s: &str) -> GameResult {
        match s.trim() {
            "1-0" => GameResult::WhiteWins,
            "0-1" => GameResult::BlackWins,
            "1/2-1/2" | "½-½" => GameResult::Draw,
            _ => GameResult::Unknown,
        }
    }

    pub fn from_u8(v: u8) -> GameResult {
        match v {
            1 => GameResult::WhiteWins,
            2 => GameResult::BlackWins,
            3 => GameResult::Draw,
            _ => GameResult::Unknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            GameResult::WhiteWins => "1-0",
            GameResult::BlackWins => "0-1",
            GameResult::Draw => "1/2-1/2",
            GameResult::Unknown => "*",
        }
    }
}

/// Date PGN `AAAA.MM.JJ` → `AAAAMMJJ` (u32). Les parties inconnues (`??`) valent 0,
/// ce qui conserve l'ordre de tri chronologique. Date totalement inconnue → 0.
pub fn parse_date(s: &str) -> u32 {
    let mut parts = s.trim().split(['.', '/', '-']);
    let mut num = |max: u32| -> u32 {
        parts
            .next()
            .and_then(|p| p.parse::<u32>().ok())
            .filter(|&v| v <= max)
            .unwrap_or(0)
    };
    let year = num(9999);
    let month = num(12);
    let day = num(31);
    year * 10000 + month * 100 + day
}

pub fn format_date(d: u32) -> String {
    let (y, m, j) = (d / 10000, (d / 100) % 100, d % 100);
    let part = |v: u32, w: usize| if v == 0 { "?".repeat(w) } else { format!("{v:0w$}") };
    format!("{}.{}.{}", part(y, 4), part(m, 2), part(j, 2))
}

/// Code ECO `B90` → 1..=500 (0 = absent ou invalide).
pub fn parse_eco(s: &str) -> u16 {
    let b = s.trim().as_bytes();
    if b.len() != 3 || !(b'A'..=b'E').contains(&b[0]) || !b[1].is_ascii_digit() || !b[2].is_ascii_digit() {
        return 0;
    }
    (b[0] - b'A') as u16 * 100 + (b[1] - b'0') as u16 * 10 + (b[2] - b'0') as u16 + 1
}

pub fn format_eco(v: u16) -> String {
    if v == 0 || v > 500 {
        return String::new();
    }
    let v = v - 1;
    format!("{}{:02}", (b'A' + (v / 100) as u8) as char, v % 100)
}

/// Elo : entier 1..=65535, sinon 0.
pub fn parse_elo(s: &str) -> u16 {
    s.trim().parse::<u16>().unwrap_or(0)
}

/// Ronde `5` ou `5.12` → (5, 12). Non numérique ou > 255 → 0.
pub fn parse_round(s: &str) -> (u8, u8) {
    let mut it = s.trim().splitn(2, '.');
    let major = it.next().and_then(|p| p.parse::<u8>().ok()).unwrap_or(0);
    let minor = it.next().and_then(|p| p.parse::<u8>().ok()).unwrap_or(0);
    if major == 0 { (0, 0) } else { (major, minor) }
}

pub fn format_round((major, minor): (u8, u8)) -> String {
    match (major, minor) {
        (0, _) => String::new(),
        (m, 0) => m.to_string(),
        (m, n) => format!("{m}.{n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse_date("2024.03.15"), 20240315);
        assert_eq!(parse_date("2024.??.??"), 20240000);
        assert_eq!(parse_date("????.??.??"), 0);
        assert_eq!(parse_date("1999"), 19990000);
        assert_eq!(parse_date("2024.13.40"), 20240000);
        assert_eq!(format_date(20240315), "2024.03.15");
        assert_eq!(format_date(20240000), "2024.??.??");
        assert_eq!(format_date(0), "????.??.??");
    }

    #[test]
    fn eco() {
        assert_eq!(parse_eco("A00"), 1);
        assert_eq!(parse_eco("E99"), 500);
        assert_eq!(format_eco(parse_eco("B90")), "B90");
        assert_eq!(parse_eco("F00"), 0);
        assert_eq!(parse_eco("?"), 0);
        assert_eq!(format_eco(0), "");
    }

    #[test]
    fn rondes_et_elo() {
        assert_eq!(parse_round("5"), (5, 0));
        assert_eq!(parse_round("5.12"), (5, 12));
        assert_eq!(parse_round("?"), (0, 0));
        assert_eq!(format_round((5, 12)), "5.12");
        assert_eq!(parse_elo("2750"), 2750);
        assert_eq!(parse_elo("-"), 0);
    }

    #[test]
    fn texte_latin1() {
        // "Café" encodé en Latin-1 : é = 0xE9
        assert_eq!(decode_text(b"Caf\xe9 "), "Café");
        assert_eq!(decode_text("Café".as_bytes()), "Café");
    }
}
