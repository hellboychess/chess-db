//! Cadence d'une partie (classique, rapide, blitz), déduite à la lecture : ni le tag
//! `TimeControl` ni le nom du tournoi ne sont stockés en plus. Seuils de la FIDE (Lois,
//! annexe) : blitz jusqu'à 10 minutes, rapide jusqu'à moins d'une heure, durée =
//! temps de base + 60 × incrément.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cadence {
    Classical = 0,
    Rapid = 1,
    Blitz = 2,
}

/// Cadence d'après le tag `TimeControl` (secondes), `None` si le tag est absent ou illisible.
/// Format : périodes séparées par « : », chacune « [coups/]base[+incrément] » ou « *base »
/// (sablier). Le total additionne les bases et l'incrément de la première période.
pub fn from_time_control(tc: &str) -> Option<Cadence> {
    let tc = tc.trim();
    if matches!(tc, "" | "?" | "-") {
        return None;
    }
    let mut total: u64 = 0;
    let mut first_increment: u64 = 0;
    for (i, period) in tc.split(':').enumerate() {
        let period = period.trim();
        let (base, increment) = if let Some(base) = period.strip_prefix('*') {
            (base.trim().parse::<u64>().ok()?, 0)
        } else {
            let moves_and_time = match period.split_once('/') {
                Some((moves, rest)) => {
                    moves.trim().parse::<u32>().ok()?;
                    rest
                }
                None => period,
            };
            match moves_and_time.split_once('+') {
                Some((base, inc)) => (base.trim().parse::<u64>().ok()?, inc.trim().parse::<u64>().ok()?),
                None => (moves_and_time.trim().parse::<u64>().ok()?, 0),
            }
        };
        if i == 0 {
            first_increment = increment;
        }
        total = total.checked_add(base)?;
    }
    total = total.checked_add(60 * first_increment)?;
    match total {
        0 => None,
        1..=600 => Some(Cadence::Blitz),
        601..=3599 => Some(Cadence::Rapid),
        _ => Some(Cadence::Classical),
    }
}

/// Cadence d'après le nom du tournoi : un mot de « rapide » l'emporte sur un mot de « blitz »
/// (« World Rapid & Blitz » est rapide).
pub fn from_event(event: &str) -> Option<Cadence> {
    const RAPID: [&str; 4] = ["rapid", "rápid", "schnellschach", "quickplay"];
    const BLITZ: [&str; 6] = ["blitz", "bullet", "lightning", "armageddon", "titled tuesday", "speed chess"];
    let event = event.to_lowercase();
    if RAPID.iter().any(|w| event.contains(w)) {
        Some(Cadence::Rapid)
    } else if BLITZ.iter().any(|w| event.contains(w)) {
        Some(Cadence::Blitz)
    } else {
        None
    }
}

/// Cadence d'une partie : le tag `TimeControl` d'abord, sinon le tournoi, sinon classique.
pub fn classify(time_control: Option<&str>, event: &str) -> Cadence {
    time_control.and_then(from_time_control).or_else(|| from_event(event)).unwrap_or(Cadence::Classical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadence_d_apres_le_temps_de_partie() {
        let cas = [
            ("180+2", Cadence::Blitz),
            ("600", Cadence::Blitz),
            ("60", Cadence::Blitz),
            ("0+1", Cadence::Blitz),
            ("*180", Cadence::Blitz),
            ("600+5", Cadence::Rapid),
            ("900+10", Cadence::Rapid),
            ("1800", Cadence::Rapid),
            ("3600", Cadence::Classical),
            ("5400+30", Cadence::Classical),
            ("40/7200:3600", Cadence::Classical),
            ("40/5400+30:1800+30", Cadence::Classical),
            ("1/86400", Cadence::Classical),
        ];
        for (tc, attendu) in cas {
            assert_eq!(from_time_control(tc), Some(attendu), "{tc}");
        }
    }

    #[test]
    fn temps_absent_ou_illisible() {
        for tc in ["?", "-", "G/90", "", "0", "40/", "180+x", "*", "600:"] {
            assert_eq!(from_time_control(tc), None, "{tc:?}");
        }
    }

    #[test]
    fn cadence_d_apres_le_tournoi() {
        assert_eq!(from_event("Tata Steel Masters"), None);
        assert_eq!(from_event("World Blitz 2023"), Some(Cadence::Blitz));
        assert_eq!(from_event("World Rapid & Blitz"), Some(Cadence::Rapid));
        assert_eq!(from_event("Titled Tuesday Blitz"), Some(Cadence::Blitz));
        assert_eq!(from_event("Torneo Rápido"), Some(Cadence::Rapid));
        assert_eq!(from_event("Lichess Bullet Arena"), Some(Cadence::Blitz));
        assert_eq!(from_event("Bundesliga"), None);
    }

    #[test]
    fn le_temps_l_emporte_sur_le_tournoi() {
        assert_eq!(classify(Some("180+2"), "Tata Steel"), Cadence::Blitz);
        assert_eq!(classify(Some("5400+30"), "Blitz Open"), Cadence::Classical);
        assert_eq!(classify(Some("?"), "World Rapid Ch"), Cadence::Rapid);
        assert_eq!(classify(None, "World Rapid Ch"), Cadence::Rapid);
        assert_eq!(classify(None, "Bundesliga"), Cadence::Classical);
    }
}
