//! Tournois d'une base (onglet Tournois de la fenêtre Base, « Envoyer le tournoi dans
//! le presse-papiers »).
//!
//! Un tournoi est un nom de tournoi (tag `Event`) et une édition. L'édition est
//! l'année de la partie : « Tata Steel » 2023 et 2024 sont deux tournois. Exception :
//! un tournoi à cheval sur deux années (Hastings, du 28 décembre au 5 janvier) forme
//! une seule édition, « 2023/24 ». Elle est reconnue aux dates complètes du même nom de
//! tournoi : des parties de part et d'autre du 1er janvier, sans trou de plus de
//! [`MAX_GAP_DAYS`] jours entre deux dates, sur [`MAX_SPAN_DAYS`] jours au plus. Un
//! tournoi qui se joue toute l'année (« Titled Tuesday », chaque semaine) ne passe pas
//! ce dernier critère et reste découpé par année.
//!
//! Code d'édition d'une partie : l'année (`2023`, 0 si inconnue), ou la date de la
//! première partie (`20231228`, toujours plus grande que 10 000 000) pour une édition à
//! cheval sur deux années. Une passe sur `index.bin`, gardée en cache tant que la base
//! ne change pas ; seules les dates de novembre à février sont triées.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Database;
use super::query::{cached_rank, name_filter};
use crate::parser::fields;

/// Trou maximal entre deux dates d'une même édition à cheval sur deux années.
pub const MAX_GAP_DAYS: i64 = 7;
/// Durée maximale d'une édition à cheval sur deux années (première à dernière date).
pub const MAX_SPAN_DAYS: i64 = 45;

/// Un tournoi précis : nom (identifiant) et code d'édition (voir le module).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentKey {
    pub event: u32,
    pub edition: u32,
}

/// Jour, mois et année connus.
fn full_date(d: u32) -> bool {
    d / 10_000 > 0 && (d / 100) % 100 > 0 && d % 100 > 0
}

/// Numéro de jour d'une date AAAAMMJJ complète (calendrier grégorien, jours depuis 1970).
fn day_number(d: u32) -> i64 {
    let (y, m, j) = ((d / 10_000) as i64, ((d / 100) % 100) as i64, (d % 100) as i64);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + j - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Libellé d'une édition : « 2023 », « 2023/24 », vide si l'année est inconnue.
pub fn edition_label(edition: u32) -> String {
    match edition {
        0 => String::new(),
        e if e < 10_000_000 => e.to_string(),
        e => {
            let y = e / 10_000;
            format!("{y}/{:02}", (y + 1) % 100)
        }
    }
}

/// Code d'édition de chaque partie, par numéro de partie.
pub fn edition_codes(db: &Database) -> Vec<u32> {
    let mut codes = Vec::with_capacity(db.len() as usize);
    // (tournoi, jour, partie) des dates complètes de novembre à février : seules
    // candidates à une édition à cheval sur deux années.
    let mut around_new_year: Vec<(u32, i64, u32)> = Vec::new();
    for (id, r) in db.records() {
        codes.push(r.date / 10_000);
        let month = (r.date / 100) % 100;
        if r.event_id != 0 && full_date(r.date) && (month >= 11 || month <= 2) {
            around_new_year.push((r.event_id, day_number(r.date), id));
        }
    }
    around_new_year.sort_unstable();
    let mut i = 0;
    while i < around_new_year.len() {
        // Une grappe : même tournoi, dates sans trou de plus de MAX_GAP_DAYS jours.
        let mut j = i + 1;
        while j < around_new_year.len()
            && around_new_year[j].0 == around_new_year[i].0
            && around_new_year[j].1 - around_new_year[j - 1].1 <= MAX_GAP_DAYS
        {
            j += 1;
        }
        let (first, last) = (&around_new_year[i], &around_new_year[j - 1]);
        let year = |game: u32| codes[game as usize];
        if year(first.2) != year(last.2) && last.1 - first.1 <= MAX_SPAN_DAYS {
            let start = db.record(first.2 as u64).map_or(0, |r| r.date);
            for &(_, _, game) in &around_new_year[i..j] {
                codes[game as usize] = start;
            }
        }
        i = j;
    }
    codes
}

#[derive(Debug, Clone, Copy)]
struct Stats {
    key: TournamentKey,
    games: u32,
    elo_sum: u64,
    elo_count: u32,
    /// Lieu de la première partie qui en a un (0 : inconnu).
    site: u32,
    /// Dates complètes ou partielles extrêmes (0 : aucune).
    first: u32,
    last: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TournamentRow {
    pub key: TournamentKey,
    pub name: String,
    /// « 2023 », « 2023/24 », vide si l'année est inconnue.
    pub year: String,
    pub site: String,
    pub games: u32,
    /// Moyenne des Elo connus des joueurs (0 : aucun).
    pub average_elo: u16,
    /// Dates extrêmes (`AAAA.MM.JJ`, `????.??.??` si inconnue).
    pub first_date: String,
    pub last_date: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TournamentSort {
    #[default]
    Name,
    Year,
    Site,
    Games,
    AverageElo,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TournamentQuery {
    /// Sous-chaîne du nom du tournoi ou du lieu, sans casse ni accents.
    pub name: String,
    pub sort: TournamentSort,
    pub descending: bool,
}

/// Tournois de la base et dernière liste demandée.
#[derive(Default)]
pub struct TournamentCache {
    stats: Option<((u64, u64), Arc<Vec<Stats>>)>,
    event_rank: Option<(usize, Arc<Vec<u32>>)>,
    site_rank: Option<(usize, Arc<Vec<u32>>)>,
    last: Option<(TournamentQuery, (u64, u64), Arc<Vec<u32>>)>,
}

impl TournamentCache {
    /// Statistiques par tournoi ; `editions` : codes d'édition par partie ([`edition_codes`]).
    fn stats(&mut self, db: &Database, editions: &[u32]) -> Arc<Vec<Stats>> {
        let version = (db.len(), db.content_version());
        if let Some((v, s)) = &self.stats
            && *v == version
        {
            return s.clone();
        }
        let mut at: HashMap<TournamentKey, usize> = HashMap::new();
        let mut stats: Vec<Stats> = Vec::new();
        for (id, r) in db.records() {
            if r.event_id == 0 {
                continue;
            }
            let key = TournamentKey { event: r.event_id, edition: editions.get(id as usize).copied().unwrap_or(0) };
            let i = *at.entry(key).or_insert_with(|| {
                stats.push(Stats { key, games: 0, elo_sum: 0, elo_count: 0, site: 0, first: 0, last: 0 });
                stats.len() - 1
            });
            let s = &mut stats[i];
            s.games += 1;
            for elo in [r.white_elo, r.black_elo] {
                if elo > 0 {
                    s.elo_sum += elo as u64;
                    s.elo_count += 1;
                }
            }
            if s.site == 0 {
                s.site = r.site_id;
            }
            if r.date > 0 {
                s.first = if s.first == 0 { r.date } else { s.first.min(r.date) };
                s.last = s.last.max(r.date);
            }
        }
        let stats = Arc::new(stats);
        self.stats = Some((version, stats.clone()));
        stats
    }

    /// Tournois satisfaisant `q` (positions dans la table des statistiques), dans l'ordre demandé.
    fn run(&mut self, db: &Database, editions: &[u32], q: &TournamentQuery) -> (Arc<Vec<Stats>>, Arc<Vec<u32>>) {
        let stats = self.stats(db, editions);
        let version = (db.len(), db.content_version());
        if let Some((lq, v, rows)) = &self.last
            && lq == q
            && *v == version
        {
            return (stats, rows.clone());
        }
        let events = cached_rank(&mut self.event_rank, &db.events);
        let sites = cached_rank(&mut self.site_rank, &db.sites);
        let (event_mask, site_mask) = (name_filter(&db.events, &q.name), name_filter(&db.sites, &q.name));
        let shown = |s: &Stats| {
            event_mask.as_ref().is_none_or(|m| m[s.key.event as usize])
                || site_mask.as_ref().is_some_and(|m| m.get(s.site as usize).copied().unwrap_or(false))
        };
        let mut rows: Vec<u32> = (0..stats.len() as u32).filter(|&i| shown(&stats[i as usize])).collect();
        // Année d'une édition, pour le tri (une édition à cheval compte pour sa première année).
        let year = |s: &Stats| if s.key.edition >= 10_000_000 { s.key.edition / 10_000 } else { s.key.edition };
        let key = |s: &Stats| -> u64 {
            match q.sort {
                TournamentSort::Name => 0,
                TournamentSort::Year => year(s) as u64,
                TournamentSort::Site => sites[s.site as usize] as u64,
                TournamentSort::Games => s.games as u64,
                TournamentSort::AverageElo => s.elo_sum / s.elo_count.max(1) as u64,
            }
        };
        // À clé égale : nom, puis édition la plus récente.
        rows.sort_unstable_by(|&a, &b| {
            let (sa, sb) = (&stats[a as usize], &stats[b as usize]);
            let k = key(sa).cmp(&key(sb));
            let k = if q.descending { k.reverse() } else { k };
            let by_name = events[sa.key.event as usize].cmp(&events[sb.key.event as usize]);
            let by_name = if q.sort == TournamentSort::Name && q.descending { by_name.reverse() } else { by_name };
            k.then(by_name).then(year(sb).cmp(&year(sa)))
        });
        let rows = Arc::new(rows);
        self.last = Some((q.clone(), version, rows.clone()));
        (stats, rows)
    }

    /// Tranche `[offset, offset + limit)` de la liste des tournois, et leur nombre.
    pub fn page(&mut self, db: &Database, editions: &[u32], q: &TournamentQuery, offset: usize, limit: usize) -> (u64, Vec<TournamentRow>) {
        let (stats, rows) = self.run(db, editions, q);
        let start = offset.min(rows.len());
        let end = start.saturating_add(limit).min(rows.len());
        let page = rows[start..end].iter().map(|&i| row(db, &stats[i as usize])).collect();
        (rows.len() as u64, page)
    }

    /// Le tournoi `key`, s'il a des parties.
    pub fn get(&mut self, db: &Database, editions: &[u32], key: TournamentKey) -> Option<TournamentRow> {
        let stats = self.stats(db, editions);
        stats.iter().find(|s| s.key == key).map(|s| row(db, s))
    }
}

fn row(db: &Database, s: &Stats) -> TournamentRow {
    TournamentRow {
        key: s.key,
        name: db.events.name(s.key.event).to_owned(),
        year: edition_label(s.key.edition),
        site: if s.site == 0 { String::new() } else { db.sites.name(s.site).to_owned() },
        games: s.games,
        average_elo: if s.elo_count == 0 { 0 } else { (s.elo_sum / s.elo_count as u64) as u16 },
        first_date: fields::format_date(s.first),
        last_date: fields::format_date(s.last),
    }
}

/// Libellé d'un tournoi : « Tata Steel 2024 », « Hastings 2023/24 » (l'année n'est
/// ajoutée que si le nom ne la contient pas déjà).
pub fn label(db: &Database, key: TournamentKey) -> String {
    let name = db.events.name(key.event).to_owned();
    if key.edition == 0 {
        return name;
    }
    // Année déjà dans le nom (« Rilton Cup 2022-23 », « Tata Steel 2024 ») : pas répétée.
    let first = if key.edition >= 10_000_000 { key.edition / 10_000 } else { key.edition };
    let years = if key.edition >= 10_000_000 { vec![first, first + 1] } else { vec![first] };
    if years.iter().any(|y| name.contains(&y.to_string())) { name } else { format!("{name} {}", edition_label(key.edition)) }
}

/// Nom d'un joueur (identifiant de nom).
pub fn player_name(db: &Database, id: u32) -> String {
    db.players.name(id).to_owned()
}

/// Le tournoi de la partie `id`.
pub fn tournament_of(db: &Database, editions: &[u32], id: u64) -> Option<TournamentKey> {
    let r = db.record(id)?;
    (r.event_id != 0).then(|| TournamentKey { event: r.event_id, edition: editions.get(id as usize).copied().unwrap_or(0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(event: &str, date: &str, white: &str) -> String {
        format!("[Event \"{event}\"]\n[Site \"Ici\"]\n[Date \"{date}\"]\n[White \"{white}\"]\n[Black \"B\"]\n[WhiteElo \"2500\"]\n[Result \"1-0\"]\n\n1. e4 1-0\n\n")
    }

    fn db(games: &[String]) -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(games.concat().as_bytes(), |_| {}).unwrap();
        (dir, db)
    }

    #[test]
    fn jours() {
        assert_eq!(day_number(19700101), 0);
        assert_eq!(day_number(20240101) - day_number(20231228), 4);
        assert_eq!(day_number(20240301) - day_number(20240228), 2); // année bissextile
    }

    #[test]
    fn editions_par_annee_et_a_cheval() {
        let (_d, db) = db(&[
            // Hastings 2022/23 puis 2023/24 : deux éditions à cheval.
            game("Hastings", "2022.12.28", "A"),
            game("Hastings", "2023.01.03", "A"),
            game("Hastings", "2023.12.28", "A"),
            game("Hastings", "2024.01.04", "A"),
            // Tata Steel : en janvier seulement, une édition par année.
            game("Tata Steel", "2023.01.20", "A"),
            game("Tata Steel", "2024.01.20", "A"),
            game("Tata Steel", "2024.??.??", "A"),
            // Chaque semaine toute l'année : découpé par année même autour du 1er janvier.
            game("Titled Tuesday", "2023.11.28", "A"),
            game("Titled Tuesday", "2023.12.05", "A"),
            game("Titled Tuesday", "2023.12.12", "A"),
            game("Titled Tuesday", "2023.12.19", "A"),
            game("Titled Tuesday", "2023.12.26", "A"),
            game("Titled Tuesday", "2024.01.02", "A"),
            game("Titled Tuesday", "2024.01.09", "A"),
            game("Titled Tuesday", "2024.01.16", "A"),
            game("Titled Tuesday", "2024.01.23", "A"),
        ]);
        let codes = edition_codes(&db);
        assert_eq!(&codes[0..4], [20221228, 20221228, 20231228, 20231228]);
        assert_eq!(&codes[4..7], [2023, 2024, 2024]);
        assert_eq!(&codes[7..12], [2023; 5]);
        assert_eq!(&codes[12..16], [2024; 4]);
        assert_eq!(edition_label(20231228), "2023/24");
        assert_eq!(edition_label(1999), "1999");
        assert_eq!(edition_label(0), "");

        let mut c = TournamentCache::default();
        let q = TournamentQuery { sort: TournamentSort::Year, descending: true, ..Default::default() };
        let (total, rows) = c.page(&db, &codes, &q, 0, 100);
        assert_eq!(total, 6);
        let labels: Vec<String> = rows.iter().map(|r| format!("{} {}", r.name, r.year)).collect();
        // Plus récente d'abord ; à année égale (2023, 2023/24…), par nom.
        assert_eq!(labels[0], "Tata Steel 2024");
        assert_eq!(labels[1], "Titled Tuesday 2024");
        assert!(labels.contains(&"Hastings 2023/24".to_owned()));
        let hastings = rows.iter().find(|r| r.year == "2023/24").unwrap();
        assert_eq!((hastings.games, hastings.average_elo), (2, 2500));
        assert_eq!((hastings.first_date.as_str(), hastings.last_date.as_str()), ("2023.12.28", "2024.01.04"));
        assert_eq!(hastings.site, "Ici");
        assert_eq!(tournament_of(&db, &codes, 3), Some(hastings.key));
        assert_eq!(label(&db, hastings.key), "Hastings 2023/24");
        let tata = rows.iter().find(|r| r.name == "Tata Steel").unwrap();
        assert_eq!(label(&db, tata.key), "Tata Steel 2024");

        let f = TournamentQuery { name: "tata".into(), ..Default::default() };
        assert_eq!(c.page(&db, &codes, &f, 0, 100).0, 2);
    }
}
