//! Joueurs d'une base (onglet Joueurs de la fenêtre Base).
//!
//! Les statistiques de chaque joueur (nombre de parties, Elo le plus haut, première
//! et dernière année) viennent d'une seule passe sur `index.bin`, gardée en cache
//! tant que la base ne change pas. La fiche d'un joueur (score, tournois) refait
//! une passe filtrée sur son identifiant : quelques millisecondes pour 500 000
//! parties, sans aucune comparaison de chaînes.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Database;
use super::query::{cached_rank, name_filter};
use crate::parser::fields;

#[derive(Debug, Clone, Copy, Default)]
struct Stats {
    games: u32,
    max_elo: u16,
    /// 0 : aucune partie datée.
    first_year: u16,
    last_year: u16,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRow {
    pub id: u32,
    pub name: String,
    pub games: u32,
    /// 0 : aucun Elo connu.
    pub max_elo: u16,
    /// 0 : aucune partie datée.
    pub first_year: u16,
    pub last_year: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayerSort {
    #[default]
    Name,
    Games,
    MaxElo,
    FirstYear,
    LastYear,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerQuery {
    /// Sous-chaîne du nom, sans casse ni accents.
    pub name: String,
    pub sort: PlayerSort,
    pub descending: bool,
}

/// Résultats d'un joueur : gains, nulles, pertes, parties sans résultat.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub unknown: u32,
}

impl Score {
    fn add(&mut self, result: u8, white: bool) {
        match (fields::GameResult::from_u8(result), white) {
            (fields::GameResult::WhiteWins, true) | (fields::GameResult::BlackWins, false) => self.wins += 1,
            (fields::GameResult::WhiteWins, false) | (fields::GameResult::BlackWins, true) => self.losses += 1,
            (fields::GameResult::Draw, _) => self.draws += 1,
            (fields::GameResult::Unknown, _) => self.unknown += 1,
        }
    }

    fn merge(&mut self, o: &Score) {
        self.wins += o.wins;
        self.draws += o.draws;
        self.losses += o.losses;
        self.unknown += o.unknown;
    }
}

/// Un tournoi d'un joueur : ses parties et son score dans ce tournoi.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEvent {
    /// Identifiant du tournoi (0 : tournoi inconnu).
    pub id: u32,
    pub name: String,
    pub games: u32,
    pub score: Score,
    /// Dates extrêmes des parties (`AAAA.MM.JJ`, `????.??.??` si inconnue).
    pub first_date: String,
    pub last_date: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDetail {
    pub player: PlayerRow,
    pub white: Score,
    pub black: Score,
    /// Du plus récent au plus ancien (tournois sans date à la fin).
    pub events: Vec<PlayerEvent>,
}

/// Statistiques par joueur et dernière liste demandée, pour une base.
#[derive(Default)]
pub struct PlayerCache {
    stats: Option<(u64, Arc<Vec<Stats>>)>,
    rank: Option<(usize, Arc<Vec<u32>>)>,
    last: Option<(PlayerQuery, u64, Arc<Vec<u32>>)>,
}

impl PlayerCache {
    fn stats(&mut self, db: &Database) -> Arc<Vec<Stats>> {
        if let Some((len, s)) = &self.stats {
            if *len == db.len() {
                return s.clone();
            }
        }
        let mut stats = vec![Stats::default(); db.players.len() + 1];
        for (_, r) in db.records() {
            let year = (r.date / 10_000) as u16;
            for (id, elo) in [(r.white_id, r.white_elo), (r.black_id, r.black_elo)] {
                let s = &mut stats[id as usize];
                s.games += 1;
                s.max_elo = s.max_elo.max(elo);
                if year > 0 {
                    s.first_year = if s.first_year == 0 { year } else { s.first_year.min(year) };
                    s.last_year = s.last_year.max(year);
                }
            }
        }
        stats[0] = Stats::default(); // joueurs inconnus : pas une ligne de la liste
        let stats = Arc::new(stats);
        self.stats = Some((db.len(), stats.clone()));
        stats
    }

    /// Identifiants des joueurs satisfaisant `q`, dans l'ordre demandé.
    pub fn run(&mut self, db: &Database, q: &PlayerQuery) -> Arc<Vec<u32>> {
        if let Some((lq, len, ids)) = &self.last {
            if lq == q && *len == db.len() {
                return ids.clone();
            }
        }
        let stats = self.stats(db);
        let rank = cached_rank(&mut self.rank, &db.players);
        let mask = name_filter(&db.players, &q.name);
        let mut ids: Vec<u32> = (1..stats.len() as u32)
            .filter(|&id| stats[id as usize].games > 0 && mask.as_ref().is_none_or(|m| m[id as usize]))
            .collect();
        let key = |id: u32| -> u32 {
            let s = &stats[id as usize];
            match q.sort {
                PlayerSort::Name => 0,
                PlayerSort::Games => s.games,
                PlayerSort::MaxElo => s.max_elo as u32,
                PlayerSort::FirstYear => s.first_year as u32,
                PlayerSort::LastYear => s.last_year as u32,
            }
        };
        // À clé égale, l'ordre alphabétique (toujours croissant).
        ids.sort_unstable_by(|&a, &b| {
            let k = key(a).cmp(&key(b));
            let k = if q.descending { k.reverse() } else { k };
            let by_name = rank[a as usize].cmp(&rank[b as usize]);
            if q.sort == PlayerSort::Name && q.descending { k.then(by_name.reverse()) } else { k.then(by_name) }
        });
        let ids = Arc::new(ids);
        self.last = Some((q.clone(), db.len(), ids.clone()));
        ids
    }

    pub fn row(&mut self, db: &Database, id: u32) -> Option<PlayerRow> {
        let stats = self.stats(db);
        let s = stats.get(id as usize).filter(|s| s.games > 0)?;
        Some(PlayerRow {
            id,
            name: db.players.name(id).to_owned(),
            games: s.games,
            max_elo: s.max_elo,
            first_year: s.first_year,
            last_year: s.last_year,
        })
    }

    /// Fiche d'un joueur : score avec chaque couleur et tournois joués.
    pub fn detail(&mut self, db: &Database, id: u32) -> Option<PlayerDetail> {
        let player = self.row(db, id)?;
        let mut white = Score::default();
        let mut black = Score::default();
        // tournoi → (parties, score, première date, dernière date)
        let mut events: HashMap<u32, (u32, Score, u32, u32)> = HashMap::new();
        for (_, r) in db.records() {
            let as_white = r.white_id == id;
            if !as_white && r.black_id != id {
                continue;
            }
            let mut s = Score::default();
            s.add(r.result, as_white);
            if as_white { white.merge(&s) } else { black.merge(&s) }
            let e = events.entry(r.event_id).or_insert((0, Score::default(), u32::MAX, 0));
            e.0 += 1;
            e.1.merge(&s);
            if r.date > 0 {
                e.2 = e.2.min(r.date);
                e.3 = e.3.max(r.date);
            }
        }
        let mut events: Vec<_> = events.into_iter().collect();
        // Plus récent d'abord (sans date : à la fin) ; à date égale, par nom.
        events.sort_by(|(a, ea), (b, eb)| eb.3.cmp(&ea.3).then_with(|| db.events.name(*a).cmp(db.events.name(*b))));
        let events = events
            .into_iter()
            .map(|(eid, (games, score, first, last))| PlayerEvent {
                id: eid,
                name: db.events.name(eid).to_owned(),
                games,
                score,
                first_date: fields::format_date(if first == u32::MAX { 0 } else { first }),
                last_date: fields::format_date(last),
            })
            .collect();
        Some(PlayerDetail { player, white, black, events })
    }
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
[Result "1/2-1/2"]

1. e4 e5 1/2-1/2

[White "Giri, Anish"]
[Black "Carlsen, Magnus"]
[Event "Norway Chess 2023"]
[Date "2023.05.30"]
[WhiteElo "2760"]
[BlackElo "2853"]
[Result "1-0"]

1. d4 d5 2. c4 1-0

[White "Carlsen, Magnus"]
[Black "Ding, Liren"]
[Event "Tata Steel 2024"]
[Date "2024.01.21"]
[WhiteElo "2830"]
[Result "1-0"]

1. c4 1-0

[White "Élise, Ödön"]
[Black "?"]
[Result "*"]

*
"#;

    fn db() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(PGN.as_bytes(), |_| {}).unwrap();
        (dir, db)
    }

    fn names(db: &Database, cache: &mut PlayerCache, q: PlayerQuery) -> Vec<String> {
        cache.run(db, &q).iter().map(|&id| db.players.name(id).to_owned()).collect()
    }

    #[test]
    fn liste_triee_et_filtree() {
        let (_d, db) = db();
        let mut c = PlayerCache::default();
        let q = |sort, descending| PlayerQuery { sort, descending, ..Default::default() };
        assert_eq!(names(&db, &mut c, q(PlayerSort::Name, false)), ["Carlsen, Magnus", "Ding, Liren", "Élise, Ödön", "Giri, Anish"]);
        assert_eq!(names(&db, &mut c, q(PlayerSort::Name, true)), ["Giri, Anish", "Élise, Ödön", "Ding, Liren", "Carlsen, Magnus"]);
        // À nombre de parties égal : ordre alphabétique.
        assert_eq!(names(&db, &mut c, q(PlayerSort::Games, true)), ["Carlsen, Magnus", "Giri, Anish", "Ding, Liren", "Élise, Ödön"]);
        assert_eq!(names(&db, &mut c, q(PlayerSort::MaxElo, true))[0], "Carlsen, Magnus");
        let f = PlayerQuery { name: "ODON".into(), ..Default::default() };
        assert_eq!(names(&db, &mut c, f), ["Élise, Ödön"]);

        let carlsen = c.run(&db, &PlayerQuery::default())[0];
        let row = c.row(&db, carlsen).unwrap();
        assert_eq!((row.games, row.max_elo, row.first_year, row.last_year), (3, 2853, 2023, 2024));
        let elise_id = c.run(&db, &q(PlayerSort::Name, false))[2];
        let elise = c.row(&db, elise_id).unwrap();
        assert_eq!((elise.games, elise.max_elo, elise.first_year), (1, 0, 0));
        assert!(c.row(&db, 0).is_none());
    }

    #[test]
    fn fiche_joueur() {
        let (_d, db) = db();
        let mut c = PlayerCache::default();
        let carlsen = c.run(&db, &PlayerQuery::default())[0];
        let d = c.detail(&db, carlsen).unwrap();
        assert_eq!(d.white, Score { wins: 1, draws: 1, losses: 0, unknown: 0 });
        assert_eq!(d.black, Score { wins: 0, draws: 0, losses: 1, unknown: 0 });
        assert_eq!(d.events.len(), 2);
        assert_eq!(d.events[0].name, "Tata Steel 2024");
        assert_eq!(d.events[0].games, 2);
        assert_eq!(d.events[0].score, Score { wins: 1, draws: 1, losses: 0, unknown: 0 });
        assert_eq!((d.events[0].first_date.as_str(), d.events[0].last_date.as_str()), ("2024.01.20", "2024.01.21"));
        assert_eq!(d.events[1].name, "Norway Chess 2023");

        // Les parties du joueur, et d'un de ses tournois, par identifiant exact.
        use super::super::query::{GameQuery, QueryCache};
        let mut qc = QueryCache::default();
        let games = qc.run(&db, &GameQuery { player_id: Some(carlsen), ..Default::default() });
        assert_eq!(*games, [0, 1, 2]);
        let q = GameQuery { player_id: Some(carlsen), event_id: Some(d.events[0].id), ..Default::default() };
        assert_eq!(*qc.run(&db, &q), [0, 2]);
    }
}
