//! Rapport sur un joueur (menu contextuel des joueurs et des listes de parties).
//!
//! Une seule passe sur `index.bin`, filtrée sur l'identifiant du joueur, comme la fiche
//! de l'onglet Joueurs : quelques dizaines de millisecondes pour 4 millions de parties.
//! Seules les parties du joueur sont ensuite lues en détail (cadence, ouverture).
//!
//! Le Rust ne fournit que les chiffres et les noms d'origine (noms d'ouvertures lichess
//! en anglais, coups en SAN anglaise) : l'interface écrit le document HTML dans sa
//! langue et y place les liens `chessdb://` (voir [`crate::links`]).

use std::collections::HashMap;

use serde::Serialize;

use super::Database;
use super::cadence::Cadence;
use super::openings;
use super::players::Score;
use super::record::FLAG_DELETED;
use crate::parser::fields::{self, GameResult};

/// Ouvertures, adversaires et parties montrés pour chaque couleur.
pub const TOP_OPENINGS: usize = 15;
pub const TOP_OPPONENTS: usize = 15;
pub const STRONGEST_GAMES: usize = 10;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerReport {
    pub name: String,
    /// 0 : aucun Elo connu.
    pub max_elo: u16,
    /// 0 : aucune partie datée.
    pub first_year: u16,
    pub last_year: u16,
    pub white: ColorReport,
    pub black: ColorReport,
}

/// Parties d'une couleur.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ColorReport {
    pub games: u32,
    pub score: Score,
    /// Moyenne des Elo adverses connus (0 : aucun).
    pub average_opponent_elo: u16,
    /// Parties classiques, rapides, blitz.
    pub classical: u32,
    pub rapid: u32,
    pub blitz: u32,
    pub openings: Vec<OpeningStat>,
    pub opponents: Vec<OpponentStat>,
    /// Les parties contre les adversaires les mieux classés.
    pub strongest: Vec<ReportGame>,
}

/// Un code ECO joué avec une couleur.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpeningStat {
    /// 1..=500 (filtre `ecoMin` / `ecoMax`).
    pub eco: u16,
    pub code: String,
    /// Ouverture reconnue la plus fréquente de ces parties : nom lichess anglais et
    /// coups (SAN anglaise) ; vides si l'index des positions n'est pas construit.
    pub name: String,
    pub moves: String,
    pub games: u32,
    pub score: Score,
}

/// Un adversaire rencontré avec une couleur.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpponentStat {
    pub name: String,
    /// Son Elo le plus haut dans la base (0 : inconnu).
    pub max_elo: u16,
    pub games: u32,
    pub rapid: u32,
    pub blitz: u32,
    pub score: Score,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportGame {
    pub id: u32,
    pub white: String,
    pub black: String,
    pub white_elo: u16,
    pub black_elo: u16,
    /// `1-0`, `0-1`, `1/2-1/2`, `*`.
    pub result: String,
    /// `AAAA.MM.JJ`, avec `?` pour ce qui est inconnu.
    pub date: String,
    pub event: String,
    pub eco: u16,
    pub code: String,
    /// Nom lichess anglais de l'ouverture reconnue (vide si aucune).
    pub opening: String,
}

/// Une partie du joueur, lue dans `index.bin`.
struct Played {
    id: u32,
    white: bool,
    opponent: u32,
    opponent_elo: u16,
    date: u32,
    eco: u16,
    opening: u16,
    cadence: Cadence,
    score: Score,
}

fn score_of(result: u8, white: bool) -> Score {
    let mut s = Score::default();
    match (GameResult::from_u8(result), white) {
        (GameResult::WhiteWins, true) | (GameResult::BlackWins, false) => s.wins = 1,
        (GameResult::WhiteWins, false) | (GameResult::BlackWins, true) => s.losses = 1,
        (GameResult::Draw, _) => s.draws = 1,
        (GameResult::Unknown, _) => s.unknown = 1,
    }
    s
}

fn add(a: &mut Score, b: &Score) {
    a.wins += b.wins;
    a.draws += b.draws;
    a.losses += b.losses;
    a.unknown += b.unknown;
}

/// Rapport sur le joueur `id` ; `None` s'il n'a aucune partie (supprimées exclues).
/// `max_elo` : Elo le plus haut d'un joueur dans la base (statistiques de l'onglet Joueurs).
pub fn player_report(db: &Database, id: u32, max_elo: &mut dyn FnMut(u32) -> u16) -> Option<PlayerReport> {
    if id == 0 {
        return None;
    }
    let table = openings::table();
    let mut played: Vec<Played> = Vec::new();
    let (mut own_max, mut first_year, mut last_year) = (0u16, 0u16, 0u16);
    for (gid, r) in db.records() {
        let white = r.white_id == id;
        if (!white && r.black_id != id) || r.flags & FLAG_DELETED != 0 {
            continue;
        }
        let (own_elo, opponent, opponent_elo) =
            if white { (r.white_elo, r.black_id, r.black_elo) } else { (r.black_elo, r.white_id, r.white_elo) };
        own_max = own_max.max(own_elo);
        let year = (r.date / 10_000) as u16;
        if year > 0 {
            first_year = if first_year == 0 { year } else { first_year.min(year) };
            last_year = last_year.max(year);
        }
        let opening = db.game_opening(gid as u64);
        played.push(Played {
            id: gid,
            white,
            opponent,
            opponent_elo,
            date: r.date,
            eco: if r.eco != 0 { r.eco } else { table.deduced_eco(opening) },
            opening: opening.id,
            cadence: db.cadence(&r),
            score: score_of(r.result, white),
        });
    }
    if played.is_empty() {
        return None;
    }
    let white = color_report(db, played.iter().filter(|p| p.white), max_elo);
    let black = color_report(db, played.iter().filter(|p| !p.white), max_elo);
    Some(PlayerReport {
        name: db.players.name(id).to_owned(),
        max_elo: own_max,
        first_year,
        last_year,
        white,
        black,
    })
}

fn color_report<'a>(db: &Database, games: impl Iterator<Item = &'a Played>, max_elo: &mut dyn FnMut(u32) -> u16) -> ColorReport {
    let table = openings::table();
    let games: Vec<&Played> = games.collect();
    let mut c = ColorReport { games: games.len() as u32, ..Default::default() };
    let (mut elo_sum, mut elo_n) = (0u64, 0u64);
    // ECO → (parties, score, ouvertures reconnues → parties)
    let mut ecos: HashMap<u16, (u32, Score, HashMap<u16, u32>)> = HashMap::new();
    // adversaire → (parties, rapides, blitz, score)
    let mut opponents: HashMap<u32, (u32, u32, u32, Score)> = HashMap::new();
    for p in &games {
        add(&mut c.score, &p.score);
        match p.cadence {
            Cadence::Classical => c.classical += 1,
            Cadence::Rapid => c.rapid += 1,
            Cadence::Blitz => c.blitz += 1,
        }
        if p.opponent_elo > 0 {
            elo_sum += p.opponent_elo as u64;
            elo_n += 1;
        }
        if p.eco != 0 {
            let e = ecos.entry(p.eco).or_default();
            e.0 += 1;
            add(&mut e.1, &p.score);
            if p.opening != 0 {
                *e.2.entry(p.opening).or_default() += 1;
            }
        }
        if p.opponent != 0 {
            let o = opponents.entry(p.opponent).or_default();
            o.0 += 1;
            o.1 += (p.cadence == Cadence::Rapid) as u32;
            o.2 += (p.cadence == Cadence::Blitz) as u32;
            add(&mut o.3, &p.score);
        }
    }
    c.average_opponent_elo = elo_sum.checked_div(elo_n).unwrap_or(0) as u16;

    // Les plus jouées d'abord ; à égalité, dans l'ordre des codes.
    let mut ecos: Vec<_> = ecos.into_iter().collect();
    ecos.sort_by(|(ea, a), (eb, b)| b.0.cmp(&a.0).then(ea.cmp(eb)));
    c.openings = ecos
        .into_iter()
        .take(TOP_OPENINGS)
        .map(|(eco, (games, score, recognized))| {
            // L'ouverture la plus fréquente ; à égalité, la plus générale (la première de la table).
            let best = recognized.into_iter().max_by(|(ia, na), (ib, nb)| na.cmp(nb).then(ib.cmp(ia)));
            let line = best.and_then(|(o, _)| table.get(o));
            OpeningStat {
                eco,
                code: fields::format_eco(eco),
                name: line.map(|o| o.name.clone()).unwrap_or_default(),
                moves: line.map(|o| o.moves.clone()).unwrap_or_default(),
                games,
                score,
            }
        })
        .collect();

    // Les plus rencontrés d'abord ; à égalité, par nom.
    let mut opponents: Vec<_> = opponents.into_iter().collect();
    opponents.sort_by(|(ia, a), (ib, b)| b.0.cmp(&a.0).then_with(|| db.players.name(*ia).cmp(db.players.name(*ib))));
    c.opponents = opponents
        .into_iter()
        .take(TOP_OPPONENTS)
        .map(|(oid, (games, rapid, blitz, score))| OpponentStat {
            name: db.players.name(oid).to_owned(),
            max_elo: max_elo(oid),
            games,
            rapid,
            blitz,
            score,
        })
        .collect();

    // Adversaire le mieux classé d'abord ; à égalité, la partie la plus récente.
    let mut strong: Vec<&&Played> = games.iter().filter(|p| p.opponent_elo > 0).collect();
    strong.sort_by(|a, b| b.opponent_elo.cmp(&a.opponent_elo).then(b.date.cmp(&a.date)).then(b.id.cmp(&a.id)));
    c.strongest = strong.into_iter().take(STRONGEST_GAMES).filter_map(|p| report_game(db, p)).collect();
    c
}

fn report_game(db: &Database, p: &Played) -> Option<ReportGame> {
    let r = db.record(p.id as u64)?;
    let opening = openings::table().get(p.opening);
    Some(ReportGame {
        id: p.id,
        white: db.players.name(r.white_id).to_owned(),
        black: db.players.name(r.black_id).to_owned(),
        white_elo: r.white_elo,
        black_elo: r.black_elo,
        result: GameResult::from_u8(r.result).as_str().to_owned(),
        date: fields::format_date(r.date),
        event: db.events.name(r.event_id).to_owned(),
        eco: p.eco,
        code: fields::format_eco(p.eco),
        opening: opening.map(|o| o.name.clone()).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PGN: &str = r#"[White "Carlsen, Magnus"]
[Black "Giri, Anish"]
[Event "Tata Steel 2024"]
[Date "2024.01.20"]
[WhiteElo "2830"]
[BlackElo "2749"]
[ECO "C65"]
[Result "1/2-1/2"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 1/2-1/2

[White "Giri, Anish"]
[Black "Carlsen, Magnus"]
[Event "World Blitz 2023"]
[Date "2023.12.30"]
[WhiteElo "2760"]
[BlackElo "2853"]
[Result "1-0"]

1. d4 d5 2. c4 1-0

[White "Carlsen, Magnus"]
[Black "Ding, Liren"]
[Event "Tata Steel 2024"]
[Date "2024.01.21"]
[WhiteElo "2830"]
[BlackElo "2780"]
[ECO "C65"]
[Result "1-0"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 1-0

[White "Carlsen, Magnus"]
[Black "Giri, Anish"]
[Event "Norway Rapid"]
[Date "2025.05.30"]
[WhiteElo "2837"]
[BlackElo "2730"]
[TimeControl "900+10"]
[Result "0-1"]

1. c4 e5 0-1
"#;

    #[test]
    fn rapport_par_couleur() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        let carlsen = db.players.id("Carlsen, Magnus").unwrap();
        let r = player_report(&db, carlsen, &mut |_| 2800).unwrap();
        assert_eq!((r.max_elo, r.first_year, r.last_year), (2853, 2023, 2025));

        let w = &r.white;
        assert_eq!(w.games, 3);
        assert_eq!(w.score, Score { wins: 1, draws: 1, losses: 1, unknown: 0 });
        assert_eq!(w.average_opponent_elo, (2749 + 2780 + 2730) / 3);
        assert_eq!((w.classical, w.rapid, w.blitz), (2, 1, 0));
        assert_eq!(w.openings[0].code, "C65");
        assert_eq!(w.openings[0].games, 2);
        // Giri : deux parties avec les Blancs, dont une rapide.
        assert_eq!(w.opponents[0].name, "Giri, Anish");
        assert_eq!((w.opponents[0].games, w.opponents[0].rapid, w.opponents[0].blitz), (2, 1, 0));
        assert_eq!(w.opponents[0].max_elo, 2800);
        // Adversaire le mieux classé d'abord.
        let elos: Vec<u16> = w.strongest.iter().map(|g| g.black_elo).collect();
        assert_eq!(elos, [2780, 2749, 2730]);
        assert_eq!(w.strongest[0].result, "1-0");

        let b = &r.black;
        assert_eq!((b.games, b.blitz), (1, 1));
        assert_eq!(b.score.losses, 1);
        assert_eq!(b.strongest[0].white, "Giri, Anish");

        assert!(player_report(&db, 0, &mut |_| 0).is_none());
    }
}
