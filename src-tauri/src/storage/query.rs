//! Filtrage et tri de la liste des parties.
//!
//! Une requête produit la liste ordonnée des numéros de parties qui la satisfont
//! (4 octets par partie : 40 Mo pour 10 M de parties). La liste est gardée en
//! cache tant que la requête et la base ne changent pas, et la liste de parties de
//! l'interface en lit des tranches au fil du défilement.
//!
//! Filtres : sous-chaîne sans distinction de casse ni d'accents sur les noms. Les noms
//! correspondants sont d'abord cherchés dans la table des noms (quelques centaines
//! de milliers d'entrées), puis les parties sont filtrées par identifiant de nom
//! dans `index.bin`, sans aucune comparaison de chaînes par partie.

use std::cmp::Ordering;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Database;
use super::cadence::Cadence;
use super::interner::Interner;
use super::record::{FLAG_DELETED, IndexRecord};
use super::tournaments::{TournamentKey, edition_codes};
use crate::parser::fields::GameResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKey {
    /// Ordre d'import.
    #[default]
    Id,
    White,
    Black,
    WhiteElo,
    BlackElo,
    /// Moyenne des deux Elo (ou l'Elo connu s'il n'y en a qu'un) : zone Référence.
    AverageElo,
    Result,
    Event,
    Date,
    Eco,
    Plycount,
    /// Colonne VCS : commentaires, puis variantes, puis symboles (voir [`super::annotation_flags`]).
    Annotations,
}

/// Résultat de la partie (recherche multi-critères), sans joueur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResultFilter {
    WhiteWins,
    Draw,
    BlackWins,
    /// 1-0 ou 0-1.
    Decisive,
}

/// À qui s'applique la fourchette d'Elo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EloMode {
    /// Les deux joueurs.
    #[default]
    Both,
    /// Au moins un des deux.
    Either,
    /// La moyenne des deux (l'Elo connu s'il n'y en a qu'un).
    Average,
}

/// Résultat d'une partie pour le joueur cherché.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Win,
    Loss,
    Draw,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GameQuery {
    /// Joueur, avec les Blancs ou avec les Noirs.
    pub player: String,
    pub white: String,
    pub black: String,
    pub event: String,
    pub site: String,
    /// `white` et `black` désignent les deux joueurs, quelle que soit leur couleur.
    pub ignore_colors: bool,
    /// Parties d'un joueur précis (identifiant de nom), avec les Blancs ou les Noirs.
    pub player_id: Option<u32>,
    /// Parties d'un tournoi précis (identifiant de nom).
    pub event_id: Option<u32>,
    /// Parties d'une édition précise d'un tournoi (onglet Tournois, voir [`super::tournaments`]).
    pub tournament: Option<TournamentKey>,
    /// Parties annotées seulement (variantes, commentaires ou symboles).
    pub annotated: bool,
    /// Ne pas montrer les parties supprimées (réglage de la fenêtre Base, pas un critère).
    pub hide_deleted: bool,
    /// Cadences cherchées ; vide ou les trois = pas de filtre.
    pub cadences: Vec<Cadence>,
    /// Garder les parties qui NE satisfont PAS les critères (case « Masquer les parties
    /// trouvées »). Sans critère, sans effet ; `hide_deleted` n'est pas inversé.
    pub invert: bool,
    /// Résultat du point de vue du joueur cherché (`player` ou `player_id`) ;
    /// sans joueur, ce filtre est ignoré.
    pub outcome: Option<Outcome>,
    /// Parties qui atteignent cette position (FEN), transpositions comprises (index des positions).
    pub position: Option<String>,
    /// Résultat de la partie (1-0, ½-½, 0-1 ou décisive).
    pub result: Option<ResultFilter>,
    /// Dates au format AAAAMMJJ, bornes comprises ; une date inconnue (0) est exclue
    /// dès qu'une borne est donnée. Un mois ou un jour inconnu vaut 00.
    pub date_min: Option<u32>,
    pub date_max: Option<u32>,
    /// Fourchette d'Elo, bornes comprises ; un Elo inconnu ne la satisfait jamais.
    pub elo_min: Option<u16>,
    pub elo_max: Option<u16>,
    pub elo_mode: EloMode,
    /// Codes ECO (1 = A00 … 500 = E99), bornes comprises ; code du tag, sinon déduit des coups.
    pub eco_min: Option<u16>,
    pub eco_max: Option<u16>,
    /// Longueur en demi-coups, bornes comprises.
    pub plies_min: Option<u16>,
    pub plies_max: Option<u16>,
    pub sort: SortKey,
    pub descending: bool,
}

impl GameQuery {
    /// Au moins un filtre est donné (sinon toutes les parties).
    pub fn is_filtered(&self) -> bool {
        let searched = !self.player.trim().is_empty() || self.player_id.is_some();
        [&self.player, &self.white, &self.black, &self.event, &self.site].iter().any(|s| !s.trim().is_empty())
            || self.player_id.is_some()
            || self.event_id.is_some()
            || self.tournament.is_some()
            || self.annotated
            || self.position.is_some()
            || (self.outcome.is_some() && searched)
            || self.result.is_some()
            || self.date_min.is_some()
            || self.date_max.is_some()
            || self.elo_min.is_some()
            || self.elo_max.is_some()
            || self.eco_min.is_some()
            || self.eco_max.is_some()
            || self.plies_min.is_some()
            || self.plies_max.is_some()
            || self.cadence_filtered()
    }

    /// Les cadences listées ne sont ni vides ni les trois.
    fn cadence_filtered(&self) -> bool {
        let has = |c| self.cadences.contains(&c);
        !self.cadences.is_empty() && !(has(Cadence::Classical) && has(Cadence::Rapid) && has(Cadence::Blitz))
    }
}

/// Nombre de requêtes gardées en cache : plusieurs listes d'une même fenêtre
/// (onglets Parties et Joueurs) ne se chassent pas l'une l'autre.
const CACHED_QUERIES: usize = 4;

/// Nombre de parties et version du contenu : un enregistrement modifié ou une suppression
/// changent le contenu sans changer le nombre de parties.
type ContentVersion = (u64, u64);

/// Données par partie (un octet chacune), avec la version du contenu qui les a produites.
type PerGame = Option<(ContentVersion, Arc<Vec<u8>>)>;

/// Résultat des dernières requêtes et données dérivées réutilisables d'une requête à l'autre.
#[derive(Default)]
pub struct QueryCache {
    recent: Vec<(GameQuery, ContentVersion, Arc<Vec<u32>>)>,
    player_rank: Option<(usize, Arc<Vec<u32>>)>,
    event_rank: Option<(usize, Arc<Vec<u32>>)>,
    /// Annotations de chaque partie (colonne VCS), calculées au premier besoin.
    annotations: PerGame,
    /// Cadence de chaque partie, calculée au premier besoin.
    cadences: PerGame,
    /// Code d'édition du tournoi de chaque partie (voir [`super::tournaments`]).
    editions: Option<(ContentVersion, Arc<Vec<u32>>)>,
    /// Nombre de parties par nom (joueurs, tournois, lieux), pour l'autocomplétion.
    name_counts: Option<(u64, Arc<NameCounts>)>,
}

/// Sorte de nom proposé à l'autocomplétion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NameKind {
    Player,
    Event,
    Site,
}

/// Nom proposé à l'autocomplétion, avec son nombre de parties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NameSuggestion {
    pub name: String,
    pub games: u32,
}

/// Parties par identifiant de nom : joueurs (Blancs ou Noirs), tournois, lieux.
struct NameCounts {
    players: Vec<u32>,
    events: Vec<u32>,
    sites: Vec<u32>,
}

impl QueryCache {
    /// Numéros des parties satisfaisant `q`, dans l'ordre demandé.
    pub fn run(&mut self, db: &Database, q: &GameQuery) -> Arc<Vec<u32>> {
        let version = (db.len(), db.content_version());
        if let Some(i) = self.recent.iter().position(|(lq, v, _)| lq == q && *v == version) {
            let hit = self.recent.remove(i);
            let ids = hit.2.clone();
            self.recent.push(hit);
            return ids;
        }
        let ids = Arc::new(self.compute(db, q));
        if self.recent.len() >= CACHED_QUERIES {
            self.recent.remove(0);
        }
        self.recent.push((q.clone(), version, ids.clone()));
        ids
    }

    fn compute(&mut self, db: &Database, q: &GameQuery) -> Vec<u32> {
        let player = name_filter(&db.players, &q.player);
        let white = name_filter(&db.players, &q.white);
        let black = name_filter(&db.players, &q.black);
        let event = name_filter(&db.events, &q.event);
        let site = name_filter(&db.sites, &q.site);
        let annotations = (q.annotated || q.sort == SortKey::Annotations).then(|| self.annotations(db));
        // Parties qui atteignent la position : masque par numéro de partie.
        let position: Option<Vec<bool>> = q.position.as_ref().map(|fen| {
            let mut mask = vec![false; db.len() as usize];
            for h in db.position_hits(fen).ok().flatten().unwrap_or_default() {
                if let Some(m) = mask.get_mut(h.game as usize) {
                    *m = true;
                }
            }
            mask
        });
        // Résultat vu du joueur cherché : il peut avoir les Blancs ou les Noirs.
        let searched = player.is_some() || q.player_id.is_some();
        let is_player = |id: u32| player.as_ref().is_some_and(|m| m[id as usize]) || q.player_id == Some(id);
        let outcome_ok = |r: &IndexRecord| {
            let Some(o) = q.outcome.filter(|_| searched) else { return true };
            let (w, b) = (is_player(r.white_id), is_player(r.black_id));
            match (o, GameResult::from_u8(r.result)) {
                (Outcome::Win, GameResult::WhiteWins) | (Outcome::Loss, GameResult::BlackWins) => w,
                (Outcome::Win, GameResult::BlackWins) | (Outcome::Loss, GameResult::WhiteWins) => b,
                (Outcome::Draw, GameResult::Draw) => w || b,
                _ => false,
            }
        };
        let has = |f: &Option<Vec<bool>>, id: u32| f.as_ref().is_none_or(|m| m[id as usize]);
        // Blancs et Noirs, ou les deux noms dans un ordre quelconque.
        let colors_ok = |r: &IndexRecord| {
            (has(&white, r.white_id) && has(&black, r.black_id))
                || (q.ignore_colors && has(&white, r.black_id) && has(&black, r.white_id))
        };
        let result_ok = |r: &IndexRecord| {
            let res = GameResult::from_u8(r.result);
            match q.result {
                None => true,
                Some(ResultFilter::WhiteWins) => res == GameResult::WhiteWins,
                Some(ResultFilter::BlackWins) => res == GameResult::BlackWins,
                Some(ResultFilter::Draw) => res == GameResult::Draw,
                Some(ResultFilter::Decisive) => matches!(res, GameResult::WhiteWins | GameResult::BlackWins),
            }
        };
        let in_range = |v: u32, min: Option<u32>, max: Option<u32>| min.is_none_or(|m| v >= m) && max.is_none_or(|m| v <= m);
        let date_ok = |r: &IndexRecord| {
            (q.date_min.is_none() && q.date_max.is_none()) || (r.date != 0 && in_range(r.date, q.date_min, q.date_max))
        };
        let (elo_min, elo_max) = (q.elo_min.map(u32::from), q.elo_max.map(u32::from));
        let elo_ok = |r: &IndexRecord| {
            if elo_min.is_none() && elo_max.is_none() {
                return true;
            }
            let ok = |e: u32| e != 0 && in_range(e, elo_min, elo_max);
            match q.elo_mode {
                EloMode::Both => ok(r.white_elo as u32) && ok(r.black_elo as u32),
                EloMode::Either => ok(r.white_elo as u32) || ok(r.black_elo as u32),
                // Moyenne : seulement les parties où les deux Elo sont connus (un 2300
                // contre un joueur sans Elo n'a pas de moyenne).
                EloMode::Average => r.white_elo != 0 && r.black_elo != 0 && ok(average_elo(r)),
            }
        };
        let eco_filtered = q.eco_min.is_some() || q.eco_max.is_some();
        let eco_ok = |id: u32, r: &IndexRecord| {
            !eco_filtered || {
                let eco = db.effective_eco(id as u64, r) as u32;
                eco != 0 && in_range(eco, q.eco_min.map(u32::from), q.eco_max.map(u32::from))
            }
        };
        let plies_ok = |r: &IndexRecord| in_range(r.plycount as u32, q.plies_min.map(u32::from), q.plies_max.map(u32::from));
        let editions = q.tournament.map(|t| (t, self.editions(db)));
        let tournament_ok = |id: u32, r: &IndexRecord| {
            editions.as_ref().is_none_or(|(t, e)| r.event_id == t.event && e.get(id as usize) == Some(&t.edition))
        };
        let cadence_filter = q.cadence_filtered();
        let cadences = cadence_filter.then(|| self.cadence_list(db));
        let cadence_ok = |id: u32| {
            cadences.as_ref().is_none_or(|c| q.cadences.iter().any(|w| *w as u8 == c[id as usize]))
        };
        // Critères, sans « masquer les supprimées ».
        let criteria = |id: u32, r: &IndexRecord| {
            colors_ok(r)
                && has(&event, r.event_id)
                && has(&site, r.site_id)
                && result_ok(r)
                && date_ok(r)
                && elo_ok(r)
                && plies_ok(r)
                && eco_ok(id, r)
                && player.as_ref().is_none_or(|m| m[r.white_id as usize] || m[r.black_id as usize])
                && q.player_id.is_none_or(|p| r.white_id == p || r.black_id == p)
                && q.event_id.is_none_or(|e| r.event_id == e)
                && tournament_ok(id, r)
                && (!q.annotated || annotations.as_ref().is_some_and(|a| a[id as usize] != 0))
                && outcome_ok(r)
                && position.as_ref().is_none_or(|m| m[id as usize])
                && cadence_ok(id)
        };
        // Sans aucun critère, l'inversion est ignorée.
        let invert = q.invert && q.is_filtered();
        let matches = |id: u32, r: &IndexRecord| {
            criteria(id, r) != invert && (!q.hide_deleted || r.flags & FLAG_DELETED == 0)
        };
        let records = || db.records();

        let filtered = q.is_filtered() || q.hide_deleted;
        if q.sort == SortKey::Id {
            let mut ids: Vec<u32> = if filtered {
                records().filter(|(id, r)| matches(*id, r)).map(|(id, _)| id).collect()
            } else {
                (0..db.len() as u32).collect()
            };
            if q.descending {
                ids.reverse();
            }
            return ids;
        }

        let players = matches!(q.sort, SortKey::White | SortKey::Black).then(|| self.player_rank(db));
        let events = (q.sort == SortKey::Event).then(|| self.event_rank(db));
        let key = |id: u32, r: &IndexRecord| -> u32 {
            match q.sort {
                SortKey::Annotations => annotations.as_ref().map_or(0, |a| a[id as usize] as u32),
                SortKey::Id => 0,
                SortKey::White => players.as_ref().unwrap()[r.white_id as usize],
                SortKey::Black => players.as_ref().unwrap()[r.black_id as usize],
                SortKey::WhiteElo => r.white_elo as u32,
                SortKey::BlackElo => r.black_elo as u32,
                SortKey::AverageElo => average_elo(r),
                SortKey::Result => result_rank(r.result),
                SortKey::Event => events.as_ref().unwrap()[r.event_id as usize],
                SortKey::Date => r.date,
                SortKey::Eco => db.effective_eco(id as u64, r) as u32,
                SortKey::Plycount => r.plycount as u32,
            }
        };

        let mut keyed: Vec<(u32, u32)> =
            records().filter(|(id, r)| !filtered || matches(*id, r)).map(|(id, r)| (key(id, &r), id)).collect();
        // À clé égale, l'ordre d'import (le plus récent d'abord en ordre décroissant).
        if q.descending {
            keyed.sort_unstable_by(|a, b| b.cmp(a));
        } else {
            keyed.sort_unstable();
        }
        keyed.into_iter().map(|(_, id)| id).collect()
    }

    fn player_rank(&mut self, db: &Database) -> Arc<Vec<u32>> {
        cached_rank(&mut self.player_rank, &db.players)
    }

    fn event_rank(&mut self, db: &Database) -> Arc<Vec<u32>> {
        cached_rank(&mut self.event_rank, &db.events)
    }

    /// Noms qui contiennent `text` (sans casse ni accents), les plus joués d'abord ;
    /// ceux dont un mot commence par `text` passent devant. Les noms sans partie sont omis.
    pub fn suggest_names(&mut self, db: &Database, kind: NameKind, text: &str, limit: usize) -> Vec<NameSuggestion> {
        let needle: String = folded(text.trim()).collect();
        if needle.is_empty() || limit == 0 {
            return Vec::new();
        }
        let counts = self.name_counts(db);
        let (names, counts) = match kind {
            NameKind::Player => (&db.players, &counts.players),
            NameKind::Event => (&db.events, &counts.events),
            NameKind::Site => (&db.sites, &counts.sites),
        };
        let mut hits: Vec<(bool, u32, u32)> = (1..=names.len() as u32)
            .filter(|&id| counts[id as usize] > 0 && contains_folded(names.name(id), &needle))
            .map(|id| (!word_starts_with(names.name(id), &needle), counts[id as usize], id))
            .collect();
        hits.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then_with(|| compare_names(names.name(a.2), names.name(b.2)))
        });
        hits.into_iter()
            .take(limit)
            .map(|(_, games, id)| NameSuggestion { name: names.name(id).to_owned(), games })
            .collect()
    }

    fn name_counts(&mut self, db: &Database) -> Arc<NameCounts> {
        if let Some((len, c)) = &self.name_counts
            && *len == db.len()
        {
            return c.clone();
        }
        let mut c = NameCounts {
            players: vec![0; db.players.len() + 1],
            events: vec![0; db.events.len() + 1],
            sites: vec![0; db.sites.len() + 1],
        };
        for (_, r) in db.records() {
            let bump = |v: &mut Vec<u32>, id: u32| {
                if let Some(n) = v.get_mut(id as usize) {
                    *n += 1;
                }
            };
            bump(&mut c.players, r.white_id);
            if r.black_id != r.white_id {
                bump(&mut c.players, r.black_id);
            }
            bump(&mut c.events, r.event_id);
            bump(&mut c.sites, r.site_id);
        }
        let c = Arc::new(c);
        self.name_counts = Some((db.len(), c.clone()));
        c
    }

    /// Drapeaux d'annotations de toutes les parties (une passe sur `extras.bin`).
    fn annotations(&mut self, db: &Database) -> Arc<Vec<u8>> {
        let version = (db.len(), db.content_version());
        if let Some((v, a)) = &self.annotations
            && *v == version
        {
            return a.clone();
        }
        let a: Arc<Vec<u8>> = Arc::new(db.records().map(|(_, r)| db.annotation_flags(&r)).collect());
        self.annotations = Some((version, a.clone()));
        a
    }

    /// Cadence de toutes les parties (une passe sur `index.bin` et `extras.bin`).
    /// Code d'édition du tournoi de chaque partie, calculé au premier besoin.
    pub fn editions(&mut self, db: &Database) -> Arc<Vec<u32>> {
        let version = (db.len(), db.content_version());
        if let Some((v, e)) = &self.editions
            && *v == version
        {
            return e.clone();
        }
        let e = Arc::new(edition_codes(db));
        self.editions = Some((version, e.clone()));
        e
    }

    fn cadence_list(&mut self, db: &Database) -> Arc<Vec<u8>> {
        let version = (db.len(), db.content_version());
        if let Some((v, c)) = &self.cadences
            && *v == version
        {
            return c.clone();
        }
        let c = Arc::new(db.cadences());
        self.cadences = Some((version, c.clone()));
        c
    }
}

/// Moyenne des Elo d'une partie ; l'Elo connu s'il n'y en a qu'un, 0 sinon.
fn average_elo(r: &IndexRecord) -> u32 {
    match (r.white_elo as u32, r.black_elo as u32) {
        (0, b) => b,
        (w, 0) => w,
        (w, b) => (w + b) / 2,
    }
}

/// Score d'une liste de parties.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub white_wins: u64,
    pub draws: u64,
    pub black_wins: u64,
    /// Parties sans résultat (`*`).
    pub unknown: u64,
}

impl Score {
    pub fn of(db: &Database, ids: &[u32]) -> Score {
        let mut s = Score::default();
        for &id in ids {
            match db.record(id as u64).map(|r| GameResult::from_u8(r.result)) {
                Some(GameResult::WhiteWins) => s.white_wins += 1,
                Some(GameResult::BlackWins) => s.black_wins += 1,
                Some(GameResult::Draw) => s.draws += 1,
                _ => s.unknown += 1,
            }
        }
        s
    }
}

/// Ordre alphabétique des noms : `rank[id]`. Les noms inconnus (id 0) passent en dernier.
pub(super) fn cached_rank(slot: &mut Option<(usize, Arc<Vec<u32>>)>, names: &Interner) -> Arc<Vec<u32>> {
    if let Some((len, rank)) = slot {
        if *len == names.len() {
            return rank.clone();
        }
    }
    let n = names.len();
    let mut order: Vec<u32> = (1..=n as u32).collect();
    order.sort_by(|&a, &b| compare_names(names.name(a), names.name(b)));
    let mut rank = vec![u32::MAX; n + 1];
    for (i, id) in order.into_iter().enumerate() {
        rank[id as usize] = i as u32;
    }
    let rank = Arc::new(rank);
    *slot = Some((n, rank.clone()));
    rank
}

/// Comparaison sans casse ni accents (« Élise » entre « Ding » et « Giri »),
/// puis exacte pour départager.
fn compare_names(a: &str, b: &str) -> Ordering {
    folded(a).cmp(folded(b)).then_with(|| a.cmp(b))
}

const ACCENTED: &str = "àáâãäåāăąçćčďèéêëēėęěìíîïīįıñńňòóôõöøōőŕřśšşßťùúûüūůűųýÿźżžłđ";
const BASE: &str = "aaaaaaaaacccdeeeeeeeeiiiiiiinnnoooooooorrsssstuuuuuuuuyyzzzld";

/// Caractère en minuscule et sans accent (alphabets latins), pour la recherche et le tri.
fn fold_char(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().map(|l| {
        if l.is_ascii() {
            return l;
        }
        match ACCENTED.chars().position(|a| a == l) {
            Some(i) => BASE.as_bytes()[i] as char,
            None => l,
        }
    })
}

fn folded(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().flat_map(fold_char)
}

/// 1-0, ½-½, 0-1, puis parties sans résultat.
fn result_rank(r: u8) -> u32 {
    match r {
        1 => 0,
        3 => 1,
        2 => 2,
        _ => 3,
    }
}

/// Masque `id → le nom contient le motif`, ou `None` si le filtre est vide.
/// Un motif entre guillemets (`"Wang, Yu"`) désigne le nom exact, toujours sans casse
/// ni accents : il ne prend pas « Wang, Yue » (liens des rapports, menus des joueurs).
pub(super) fn name_filter(names: &Interner, pattern: &str) -> Option<Vec<bool>> {
    let pattern = pattern.trim();
    let exact = pattern.len() >= 2 && pattern.starts_with('"') && pattern.ends_with('"');
    let needle: String = folded(if exact { pattern[1..pattern.len() - 1].trim() } else { pattern }).collect();
    if needle.is_empty() {
        return None;
    }
    let mut mask = vec![false; names.len() + 1];
    for id in 1..=names.len() as u32 {
        let name = names.name(id);
        mask[id as usize] = if exact { folded(name).eq(needle.chars()) } else { contains_folded(name, &needle) };
    }
    Some(mask)
}

/// Motif de [`name_filter`] qui désigne exactement `name`.
pub fn exact_name(name: &str) -> String {
    format!("\"{name}\"")
}

/// Un mot de `name` (début, ou après un caractère qui n'est ni lettre ni chiffre)
/// commence par `needle` (déjà replié).
fn word_starts_with(name: &str, needle: &str) -> bool {
    let f: String = folded(name).collect();
    f.match_indices(needle).any(|(i, _)| i == 0 || !f[..i].chars().next_back().is_some_and(char::is_alphanumeric))
}

/// `hay` contient `needle` (déjà replié), sans distinction de casse ni d'accents.
fn contains_folded(hay: &str, needle: &str) -> bool {
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        n.len() <= h.len() && h.windows(n.len()).any(|w| w.iter().zip(n).all(|(a, b)| a.to_ascii_lowercase() == *b))
    } else {
        folded(hay).collect::<String>().contains(needle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::fields::parse_eco;

    const PGN: &str = r#"[White "Carlsen, Magnus"]
[Black "Giri, Anish"]
[Event "Tata Steel"]
[Site "Wijk aan Zee"]
[Date "2024.01.20"]
[WhiteElo "2830"]
[ECO "C20"]
[Result "1/2-1/2"]

1. e4 e5 1/2-1/2

[White "Giri, Anish"]
[Black "Ding, Liren"]
[Event "Norway Chess"]
[Site "Stavanger"]
[Date "2023.05.30"]
[WhiteElo "2760"]
[BlackElo "2790"]
[ECO "D06"]
[Result "1-0"]

1. d4 d5 2. c4 1-0

[White "Ding, Liren"]
[Black "Carlsen, Magnus"]
[Event "Tata Steel"]
[Site "Wijk aan Zee"]
[Date "2025.01.18"]
[WhiteElo "2780"]
[Result "0-1"]

1. c4 0-1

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

    fn run(db: &Database, q: GameQuery) -> Vec<u32> {
        QueryCache::default().run(db, &q).to_vec()
    }

    #[test]
    fn tables_d_accents_alignees() {
        assert_eq!(ACCENTED.chars().count(), BASE.len());
        assert_eq!(folded("Öztürk, Łukasz").collect::<String>(), "ozturk, lukasz");
    }

    #[test]
    fn sans_filtre_ordre_d_import() {
        let (_d, db) = db();
        assert_eq!(run(&db, GameQuery::default()), [0, 1, 2, 3]);
        assert_eq!(run(&db, GameQuery { descending: true, ..Default::default() }), [3, 2, 1, 0]);
    }

    #[test]
    fn filtres_par_nom() {
        let (_d, db) = db();
        let q = |player: &str| GameQuery { player: player.into(), ..Default::default() };
        assert_eq!(run(&db, q("carlsen")), [0, 2]);
        assert_eq!(run(&db, q("  GIRI ")), [0, 1]);
        assert_eq!(run(&db, q("élise")), [3]); // non ASCII
        assert_eq!(run(&db, q("odon")), [3]); // sans accents
        assert_eq!(run(&db, q("inconnu")), Vec::<u32>::new());
        let w = GameQuery { white: "ding".into(), ..Default::default() };
        assert_eq!(run(&db, w), [2]);
        let ev = GameQuery { event: "tata".into(), black: "carlsen".into(), ..Default::default() };
        assert_eq!(run(&db, ev), [2]);
    }

    #[test]
    fn nom_exact_entre_guillemets() {
        let (_d, db) = db();
        let w = |name: &str| GameQuery { white: name.into(), ..Default::default() };
        assert_eq!(run(&db, w(&exact_name("Ding, Liren"))), [2]);
        assert_eq!(run(&db, w(&exact_name("DING, LIREN"))), [2]); // sans casse
        assert_eq!(run(&db, w(&exact_name("Elise, Odon"))), [3]); // sans accents
        assert_eq!(run(&db, w(&exact_name("Ding"))), Vec::<u32>::new()); // pas une partie du nom
        assert_eq!(run(&db, w("\"\"")), [0, 1, 2, 3]); // guillemets vides : pas de filtre
        let p = GameQuery { player: exact_name("Carlsen, Magnus"), ..Default::default() };
        assert_eq!(run(&db, p), [0, 2]);
    }

    #[test]
    fn tris() {
        let (_d, db) = db();
        let s = |sort, descending| GameQuery { sort, descending, ..Default::default() };
        assert_eq!(run(&db, s(SortKey::Date, false)), [3, 1, 0, 2]); // date inconnue = 0
        assert_eq!(run(&db, s(SortKey::Date, true)), [2, 0, 1, 3]);
        assert_eq!(run(&db, s(SortKey::White, false)), [0, 2, 3, 1]); // Carlsen, Ding, Élise, Giri
        assert_eq!(run(&db, s(SortKey::WhiteElo, true)), [0, 2, 1, 3]);
        assert_eq!(run(&db, s(SortKey::Result, false)), [1, 0, 2, 3]);
        assert_eq!(run(&db, s(SortKey::Plycount, false)), [3, 2, 0, 1]);
        // Tournoi : « ? » (inconnu) en dernier.
        assert_eq!(run(&db, s(SortKey::Event, false)), [1, 0, 2, 3]);
    }

    #[test]
    fn resultat_du_joueur_cherche() {
        let (_d, db) = db();
        let q = |player: &str, outcome| GameQuery { player: player.into(), outcome: Some(outcome), ..Default::default() };
        // 0 : Carlsen-Giri ½-½ ; 1 : Giri-Ding 1-0 ; 2 : Ding-Carlsen 0-1.
        assert_eq!(run(&db, q("carlsen", Outcome::Win)), [2]);
        assert_eq!(run(&db, q("carlsen", Outcome::Draw)), [0]);
        assert_eq!(run(&db, q("carlsen", Outcome::Loss)), Vec::<u32>::new());
        assert_eq!(run(&db, q("ding", Outcome::Loss)), [1, 2]);
        // Sans joueur cherché, le filtre est ignoré.
        assert_eq!(run(&db, q("", Outcome::Win)).len(), 4);
    }

    #[test]
    fn colonne_vcs_filtre_et_tri() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        let pgn = "[White \"A\"]\n\n1. e4 {[%clk 0:10:00]} e5 *\n\n\
                   [White \"B\"]\n\n1. e4 $1 e5 *\n\n\
                   [White \"C\"]\n\n1. e4 (1. d4 d5) e5 {Solide.} *\n\n\
                   [White \"D\"]\n\n1. e4 (1. c4) e5 *\n";
        db.import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        let flags: Vec<u8> = (0..4).map(|id| db.header(id).unwrap().annotations).collect();
        assert_eq!(flags, [0, 1, 6, 2]); // horloge seule : rien ; S ; C+V ; V
        let annotated = GameQuery { annotated: true, ..Default::default() };
        assert_eq!(run(&db, annotated), [1, 2, 3]);
        let sorted = GameQuery { sort: SortKey::Annotations, descending: true, ..Default::default() };
        assert_eq!(run(&db, sorted), [2, 3, 1, 0]);
    }

    #[test]
    fn filtre_par_position() {
        let (_d, mut db) = db();
        db.build_position_index(60, 2, &|_, _| {}).unwrap();
        let q = |fen: &str| GameQuery { position: Some(fen.into()), ..Default::default() };
        // Après 1. e4 e5 : partie 0 ; après 1. c4 : partie 2 ; position initiale : toutes.
        assert_eq!(run(&db, q("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2")), [0]);
        let c4 = "rnbqkbnr/pppppppp/8/8/2P5/8/PP1PPPPP/RNBQKBNR b KQkq - 0 1";
        assert_eq!(run(&db, q(c4)), [2]);
        assert_eq!(run(&db, q("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")), [0, 1, 2, 3]);
        // Combiné avec un autre filtre, et score.
        let carlsen = GameQuery { player: "carlsen".into(), ..q(c4) };
        let ids = run(&db, carlsen);
        assert_eq!(ids, [2]);
        assert_eq!(Score::of(&db, &ids), Score { black_wins: 1, ..Default::default() });
    }

    #[test]
    fn criteres_multiples() {
        let (_d, db) = db();
        let q = GameQuery::default;
        // 0 : Carlsen-Giri ½-½ 2024, 2 demi-coups ; 1 : Giri-Ding 1-0 2023, 3 ; 2 : Ding-Carlsen 0-1 2025, 1 ; 3 : sans date, 0.
        let colors = |white: &str, black: &str, ignore_colors| GameQuery { white: white.into(), black: black.into(), ignore_colors, ..q() };
        assert_eq!(run(&db, colors("giri", "carlsen", false)), Vec::<u32>::new());
        assert_eq!(run(&db, colors("giri", "carlsen", true)), [0]);
        assert_eq!(run(&db, colors("carlsen", "", true)), [0, 2]);
        assert_eq!(run(&db, colors("", "ding", true)), [1, 2]);

        let result = |r| GameQuery { result: Some(r), ..q() };
        assert_eq!(run(&db, result(ResultFilter::WhiteWins)), [1]);
        assert_eq!(run(&db, result(ResultFilter::Draw)), [0]);
        assert_eq!(run(&db, result(ResultFilter::Decisive)), [1, 2]);

        assert_eq!(run(&db, GameQuery { date_min: Some(20240000), ..q() }), [0, 2]);
        assert_eq!(run(&db, GameQuery { date_max: Some(20239999), ..q() }), [1]);
        assert_eq!(run(&db, GameQuery { date_min: Some(20240101), date_max: Some(20241231), ..q() }), [0]);

        let elo = |min, elo_mode| GameQuery { elo_min: Some(min), elo_mode, ..q() };
        assert_eq!(run(&db, elo(2700, EloMode::Both)), [1]); // les autres ont un Elo inconnu
        assert_eq!(run(&db, elo(2770, EloMode::Both)), Vec::<u32>::new());
        assert_eq!(run(&db, elo(2770, EloMode::Either)), [0, 1, 2]);
        // Moyenne : les deux Elo doivent être connus (la partie 0 n'en a qu'un).
        assert_eq!(run(&db, elo(2800, EloMode::Average)), Vec::<u32>::new());
        assert_eq!(run(&db, elo(2700, EloMode::Average)), [1]);
        assert_eq!(run(&db, GameQuery { elo_max: Some(2770), elo_mode: EloMode::Either, ..q() }), [1]);

        let eco = |a: &str, b: &str| GameQuery { eco_min: Some(parse_eco(a)), eco_max: Some(parse_eco(b)), ..q() };
        assert_eq!(run(&db, eco("C00", "C99")), [0]);
        assert_eq!(run(&db, eco("A00", "E99")), [0, 1]); // sans code : exclue

        assert_eq!(run(&db, GameQuery { plies_min: Some(2), ..q() }), [0, 1]);
        assert_eq!(run(&db, GameQuery { plies_max: Some(1), ..q() }), [2, 3]);
        assert_eq!(run(&db, GameQuery { site: "WIJK".into(), ..q() }), [0, 2]);
        // Combinés.
        let all = GameQuery { site: "wijk".into(), result: Some(ResultFilter::Decisive), date_min: Some(20250000), ..q() };
        assert!(all.is_filtered());
        assert_eq!(run(&db, all), [2]);
        assert!(!q().is_filtered());
    }

    #[test]
    fn autocompletion_des_noms() {
        let (_d, db) = db();
        let mut cache = QueryCache::default();
        let names = |cache: &mut QueryCache, kind, text: &str| -> Vec<(String, u32)> {
            cache.suggest_names(&db, kind, text, 10).into_iter().map(|s| (s.name, s.games)).collect()
        };
        assert_eq!(names(&mut cache, NameKind::Player, "car"), [("Carlsen, Magnus".into(), 2)]);
        // Début d'un mot (prénom) ; sans accents.
        assert_eq!(names(&mut cache, NameKind::Player, "magnus"), [("Carlsen, Magnus".into(), 2)]);
        assert_eq!(names(&mut cache, NameKind::Player, "odon"), [("Élise, Ödön".into(), 1)]);
        // « i » : aucun mot ne commence par i ; les plus joués d'abord, puis l'ordre alphabétique.
        let i: Vec<String> = names(&mut cache, NameKind::Player, "i").into_iter().map(|(n, _)| n).collect();
        assert_eq!(i, ["Ding, Liren", "Giri, Anish", "Élise, Ödön"]);
        // « e » : « Élise » commence par e, passe devant Carlsen et Ding (plus joués).
        let e: Vec<String> = names(&mut cache, NameKind::Player, "e").into_iter().map(|(n, _)| n).collect();
        assert_eq!(e, ["Élise, Ödön", "Carlsen, Magnus", "Ding, Liren"]);
        assert_eq!(names(&mut cache, NameKind::Event, "steel"), [("Tata Steel".into(), 2)]);
        assert_eq!(names(&mut cache, NameKind::Site, "zee"), [("Wijk aan Zee".into(), 2)]);
        assert!(names(&mut cache, NameKind::Player, "  ").is_empty());
    }

    #[test]
    fn cache_invalide_apres_import() {
        let (_d, mut db) = db();
        let mut cache = QueryCache::default();
        let q = GameQuery { player: "carlsen".into(), ..Default::default() };
        assert_eq!(cache.run(&db, &q).len(), 2);
        db.import_pgn(&b"[White \"Carlsen, Magnus\"]\n\n1. e4 *\n"[..], |_| {}).unwrap();
        assert_eq!(cache.run(&db, &q).len(), 3);
    }

    #[test]
    fn cache_invalide_apres_suppression() {
        let (_d, mut db) = db();
        let mut cache = QueryCache::default();
        let q = GameQuery { hide_deleted: true, ..Default::default() };
        assert_eq!(cache.run(&db, &q).to_vec(), [0, 1, 2, 3]);
        // Le nombre de parties ne change pas, mais le contenu oui.
        db.set_deleted(&[0], true).unwrap();
        assert_eq!(cache.run(&db, &q).to_vec(), [1, 2, 3]);
    }

    #[test]
    fn cadence_des_parties_filtre_et_inversion() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        let pgn = "[White \"A\"]\n[Event \"Club\"]\n[TimeControl \"180+2\"]\n\n1. e4 *\n\n\
                   [White \"B\"]\n[Event \"World Rapid Ch\"]\n\n1. d4 *\n\n\
                   [White \"C\"]\n[Event \"Blitz Open\"]\n[TimeControl \"5400+30\"]\n\n1. c4 *\n\n\
                   [White \"D\"]\n\n1. Nf3 *\n";
        db.import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        // Le tag l'emporte sur le tournoi ; sans tag, le tournoi ; sinon classique.
        let cadences: Vec<Cadence> = (0..4).map(|id| db.header(id).unwrap().cadence).collect();
        assert_eq!(cadences, [Cadence::Blitz, Cadence::Rapid, Cadence::Classical, Cadence::Classical]);
        assert_eq!(db.cadences(), [2, 1, 0, 0]);

        let by = |cs: Vec<Cadence>| GameQuery { cadences: cs, ..Default::default() };
        assert_eq!(run(&db, by(vec![Cadence::Blitz])), [0]);
        assert_eq!(run(&db, by(vec![Cadence::Rapid, Cadence::Classical])), [1, 2, 3]);
        // Les trois cadences : pas de filtre.
        let all = by(vec![Cadence::Blitz, Cadence::Rapid, Cadence::Classical]);
        assert!(!all.is_filtered());
        assert_eq!(run(&db, all), [0, 1, 2, 3]);

        // Inversion : les parties qui ne sont pas blitz ; sans critère, toutes les parties.
        let inverse = |cs: Vec<Cadence>| GameQuery { invert: true, ..by(cs) };
        assert_eq!(run(&db, inverse(vec![Cadence::Blitz])), [1, 2, 3]);
        let sans_critere = GameQuery { invert: true, ..Default::default() };
        assert!(!sans_critere.is_filtered());
        assert_eq!(run(&db, sans_critere), [0, 1, 2, 3]);

        // Masquer les supprimées n'est pas inversé.
        db.set_deleted(&[1], true).unwrap();
        let masquees = GameQuery { hide_deleted: true, ..inverse(vec![Cadence::Classical]) };
        assert_eq!(run(&db, masquees), [0]);
        let sans_inversion = GameQuery { hide_deleted: true, ..by(vec![Cadence::Classical]) };
        assert_eq!(run(&db, sans_inversion), [2, 3]);
    }
}
