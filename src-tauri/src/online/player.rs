//! Parties d'un joueur Lichess ou Chess.com : ce qui est commun aux deux sites
//! (options d'import, cadences, profil, nettoyage du PGN).
//!
//! Chaque base note, par joueur et par site, l'instant de la dernière partie importée
//! (millisecondes depuis 1970) sous `lichess:<pseudo>` ou `chesscom:<pseudo>` :
//! « depuis le dernier import » repart de là. Une partie déjà présente dans la base
//! (même adresse de partie) est laissée de côté.

use serde::{Deserialize, Serialize};

use super::{FetchError, Http, Job};

/// Cadence, au sens de Lichess (temps estimé = base + 40 × incrément : bullet < 3 min,
/// blitz < 8 min, rapide < 25 min, sinon longue) ; correspondance = parties par jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Speed {
    Bullet,
    Blitz,
    Rapid,
    Classical,
    Correspondence,
}

impl Speed {
    pub const ALL: [Speed; 5] = [Speed::Bullet, Speed::Blitz, Speed::Rapid, Speed::Classical, Speed::Correspondence];

    /// Cadence d'une partie à la pendule (secondes, incrément en secondes).
    pub fn of_clock(base: u64, increment: u64) -> Speed {
        match base + 40 * increment {
            t if t < 180 => Speed::Bullet,
            t if t < 480 => Speed::Blitz,
            t if t < 1500 => Speed::Rapid,
            _ => Speed::Classical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayerSite {
    Lichess,
    ChessCom,
}

impl PlayerSite {
    /// Clé de `import_sources` du joueur.
    pub fn mark_key(self, username: &str) -> String {
        let site = match self {
            PlayerSite::Lichess => "lichess",
            PlayerSite::ChessCom => "chesscom",
        };
        format!("{site}:{}", username.to_lowercase())
    }
}

/// Parties à importer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum Period {
    All,
    /// Depuis ce jour (AAAA-MM-JJ, temps universel).
    Since { date: String },
    /// Après la dernière partie déjà importée dans la base.
    Next,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerImport {
    pub site: PlayerSite,
    pub username: String,
    pub period: Period,
    /// Cadences gardées ; vide = toutes.
    #[serde(default)]
    pub speeds: Vec<Speed>,
    #[serde(default)]
    pub rated_only: bool,
    /// Garder le temps à la pendule de chaque coup ([%clk …]).
    #[serde(default)]
    pub clocks: bool,
}

impl PlayerImport {
    pub fn wants(&self, speed: Speed) -> bool {
        self.speeds.is_empty() || self.speeds.contains(&speed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedStat {
    pub speed: Speed,
    pub games: u64,
    pub rating: Option<u32>,
}

/// Fiche d'un joueur, montrée avant l'import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfile {
    pub site: PlayerSite,
    /// Pseudo avec ses majuscules.
    pub username: String,
    pub title: Option<String>,
    /// Page du joueur sur le site.
    pub url: String,
    /// Inscription (millisecondes depuis 1970).
    pub created: Option<i64>,
    /// Compte fermé ou suspendu.
    pub closed: bool,
    /// Parties par cadence (échecs classiques seulement, sans les variantes).
    pub speeds: Vec<SpeedStat>,
    /// Dernière partie déjà importée dans la base (millisecondes depuis 1970).
    pub last_imported: Option<i64>,
}

/// Pseudo accepté : lettres, chiffres, `_` et `-` (règles des deux sites), ce qui
/// garde aussi l'adresse des requêtes intacte.
pub fn check_username(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if (2..=30).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        Ok(name)
    } else {
        Err(crate::msg!("backend.cmd.onlinePlayerInvalidName", name = name))
    }
}

/// Erreur d'une requête sur le joueur : 404 = joueur inconnu.
pub fn player_error(name: &str, url: &str) -> impl FnOnce(FetchError) -> String {
    let name = name.to_owned();
    let url = url.to_owned();
    move |e| match e {
        FetchError::NotFound => crate::msg!("backend.cmd.onlinePlayerNotFound", name = name.as_str()),
        e => e.message(&url),
    }
}

/// Jour AAAA-MM-JJ → millisecondes depuis 1970 (minuit, temps universel).
pub fn date_ms(date: &str) -> Result<i64, String> {
    let bad = || crate::msg!("backend.cmd.onlinePlayerBadDate", date = date);
    let mut parts = date.trim().splitn(3, '-').map(|p| p.parse::<i64>());
    let (Some(Ok(y)), Some(Ok(m)), Some(Ok(d))) = (parts.next(), parts.next(), parts.next()) else {
        return Err(bad());
    };
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(bad());
    }
    // Jours depuis 1970 (algorithme de H. Hinnant, calendrier grégorien).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Ok((era * 146_097 + doe - 719_468) * 86_400_000)
}

/// Premier instant voulu par `period` (millisecondes), d'après la marque de la base.
pub fn period_start(period: &Period, mark: Option<i64>, username: &str) -> Result<i64, String> {
    match period {
        Period::All => Ok(0),
        Period::Since { date } => date_ms(date),
        Period::Next => mark
            .map(|m| m + 1)
            .ok_or_else(|| crate::msg!("backend.cmd.onlinePlayerNothingImported", name = username)),
    }
}

/// Nettoie le PGN d'une partie : retire les tags `drop_tags` (valeurs propres à chaque
/// partie, qui grossiraient la table des valeurs de tags sans servir) et, si
/// `clocks` est faux, les temps à la pendule ([%clk …]) avec les commentaires vides
/// qu'ils laissent. Le texte finit par une ligne vide.
pub fn clean_pgn(pgn: &str, drop_tags: &[&str], clocks: bool) -> String {
    let pgn = pgn.trim();
    let (header, movetext) = match pgn.find("\n\n") {
        Some(i) if pgn.starts_with('[') => (&pgn[..i], &pgn[i..]),
        _ => ("", pgn),
    };
    let mut out = String::with_capacity(pgn.len() + 2);
    for line in header.lines() {
        let tag = line.trim_start().strip_prefix('[').and_then(|l| l.split_whitespace().next());
        if tag.is_some_and(|t| drop_tags.contains(&t)) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !header.is_empty() {
        out.push('\n');
    }
    let moves = movetext.trim_start_matches('\n');
    if clocks {
        out.push_str(moves);
    } else {
        out.push_str(&without_clocks(moves));
    }
    out.push_str("\n\n");
    out
}

/// Retire les commandes [%clk …] et les commentaires { } devenus vides.
fn without_clocks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else { break };
        let comment = &rest[open + 1..open + len];
        let mut kept = String::new();
        let mut c = comment;
        while let Some(i) = c.find("[%clk") {
            kept.push_str(&c[..i]);
            c = c[i..].find(']').map_or("", |j| &c[i + j + 1..]);
        }
        kept.push_str(c);
        let before = &rest[..open];
        if kept.trim().is_empty() {
            // « 1. e4 {[%clk 0:03:00]} 1... e5 » → « 1. e4 1... e5 »
            out.push_str(before.trim_end());
            rest = &rest[open + len + 1..];
            if !rest.starts_with(char::is_whitespace) && !rest.is_empty() {
                out.push(' ');
            }
        } else {
            out.push_str(before);
            out.push('{');
            out.push_str(kept.trim());
            out.push('}');
            rest = &rest[open + len + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// Valeur d'un tag dans le PGN d'une partie.
pub fn tag_value<'a>(pgn: &'a str, tag: &str) -> Option<&'a str> {
    for line in pgn.lines() {
        let line = line.trim();
        if !line.starts_with('[') {
            if line.is_empty() {
                continue;
            }
            break;
        }
        if let Some(rest) = line[1..].strip_prefix(tag)
            && rest.starts_with(char::is_whitespace)
        {
            let v = rest.trim_start().strip_prefix('"')?;
            return v.rfind('"').map(|e| &v[..e]);
        }
    }
    None
}

/// Une partie téléchargée, prête à être triée.
pub struct Fetched {
    /// Adresses sous lesquelles la partie peut déjà être dans la base.
    pub urls: Vec<String>,
    pub pgn: String,
}

/// Importe un lot : écarte les parties déjà présentes, importe les autres et note
/// `mark` sous `key` (toujours, même si toutes étaient connues, pour avancer).
pub fn import_batch(job: &mut impl Job, games: Vec<Fetched>, key: &str, mark: i64) -> Result<(), String> {
    let urls: Vec<&str> = games.iter().flat_map(|g| g.urls.iter().map(String::as_str)).collect();
    let known = job.known_urls(&urls)?;
    let mut pgn = String::new();
    let mut skipped = 0;
    for g in &games {
        if g.urls.iter().any(|u| known.contains(u)) {
            skipped += 1;
        } else {
            pgn.push_str(&g.pgn);
        }
    }
    job.skipped(skipped);
    job.import_lot(pgn.as_bytes(), &[(key, &mark.to_string())])?;
    Ok(())
}

/// Fiche du joueur, avec la dernière partie déjà importée dans la base.
pub fn profile(http: &Http, site: PlayerSite, username: &str, last_imported: Option<i64>) -> Result<PlayerProfile, String> {
    let username = check_username(username)?;
    let mut p = match site {
        PlayerSite::Lichess => super::lichess::profile(http, super::lichess::SITE, username)?,
        PlayerSite::ChessCom => super::chesscom::profile(http, super::chesscom::API, username)?,
    };
    p.last_imported = last_imported;
    Ok(p)
}

/// Importe les parties du joueur selon `options`.
pub fn import(job: &mut impl Job, options: &PlayerImport) -> Result<(), String> {
    match options.site {
        PlayerSite::Lichess => super::lichess::import(job, super::lichess::SITE, options),
        PlayerSite::ChessCom => super::chesscom::import(job, super::chesscom::API, options),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date_ms("1970-01-01"), Ok(0));
        assert_eq!(date_ms("2018-12-15"), Ok(1_544_832_000_000));
        assert_eq!(date_ms("2024-02-29"), Ok(1_709_164_800_000));
        assert!(date_ms("2024-13-01").is_err());
        assert!(date_ms("hier").is_err());
    }

    #[test]
    fn speeds() {
        assert_eq!(Speed::of_clock(60, 0), Speed::Bullet);
        assert_eq!(Speed::of_clock(120, 1), Speed::Bullet); // 2+1 : bullet sur Lichess
        assert_eq!(Speed::of_clock(180, 0), Speed::Blitz);
        assert_eq!(Speed::of_clock(180, 2), Speed::Blitz);
        assert_eq!(Speed::of_clock(600, 0), Speed::Rapid);
        assert_eq!(Speed::of_clock(900, 10), Speed::Rapid);
        assert_eq!(Speed::of_clock(1800, 0), Speed::Classical);
    }

    #[test]
    fn usernames() {
        assert_eq!(check_username(" Hikaru "), Ok("Hikaru"));
        assert_eq!(check_username("Dr-Nykter_stein1"), Ok("Dr-Nykter_stein1"));
        assert!(check_username("a").is_err());
        assert!(check_username("a/b").is_err());
        assert!(check_username("x?y=1").is_err());
    }

    const CC: &str = "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[CurrentPosition \"8/8 b - -\"]\n[ECOUrl \"https://x\"]\n[Link \"https://www.chess.com/game/live/692667823\"]\n\n1. e4 {[%clk 0:03:00]} 1... e5 {[%clk 0:02:59.1]} 2. Nf3 {Bon coup [%clk 0:02:57.6]} 1-0\n";

    #[test]
    fn cleaning() {
        let c = clean_pgn(CC, &["CurrentPosition", "ECOUrl"], false);
        assert_eq!(
            c,
            "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Link \"https://www.chess.com/game/live/692667823\"]\n\n1. e4 1... e5 2. Nf3 {Bon coup} 1-0\n\n"
        );
        let c = clean_pgn(CC, &[], true);
        assert!(c.contains("[CurrentPosition") && c.contains("{[%clk 0:03:00]}"));
        assert!(c.contains("\"]\n\n1. e4"), "{c}");
        assert!(c.ends_with("1-0\n\n"));
        assert_eq!(tag_value(CC, "Link"), Some("https://www.chess.com/game/live/692667823"));
        assert_eq!(tag_value(CC, "Site"), Some("Chess.com"));
        assert_eq!(tag_value(CC, "Black"), None);
    }
}
