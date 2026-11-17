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
use super::interner::Interner;
use super::record::IndexRecord;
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
    /// Parties d'un joueur précis (identifiant de nom), avec les Blancs ou les Noirs.
    pub player_id: Option<u32>,
    /// Parties d'un tournoi précis (identifiant de nom).
    pub event_id: Option<u32>,
    /// Parties annotées seulement (variantes, commentaires ou symboles).
    pub annotated: bool,
    /// Résultat du point de vue du joueur cherché (`player` ou `player_id`) ;
    /// sans joueur, ce filtre est ignoré.
    pub outcome: Option<Outcome>,
    /// Parties qui atteignent cette position (FEN), transpositions comprises (index des positions).
    pub position: Option<String>,
    pub sort: SortKey,
    pub descending: bool,
}

/// Nombre de requêtes gardées en cache : plusieurs listes d'une même fenêtre
/// (onglets Parties et Joueurs) ne se chassent pas l'une l'autre.
const CACHED_QUERIES: usize = 4;

/// Résultat des dernières requêtes et données dérivées réutilisables d'une requête à l'autre.
#[derive(Default)]
pub struct QueryCache {
    recent: Vec<(GameQuery, u64, Arc<Vec<u32>>)>,
    player_rank: Option<(usize, Arc<Vec<u32>>)>,
    event_rank: Option<(usize, Arc<Vec<u32>>)>,
    /// Annotations de chaque partie (colonne VCS), calculées au premier besoin.
    annotations: Option<(u64, Arc<Vec<u8>>)>,
}

impl QueryCache {
    /// Numéros des parties satisfaisant `q`, dans l'ordre demandé.
    pub fn run(&mut self, db: &Database, q: &GameQuery) -> Arc<Vec<u32>> {
        if let Some(i) = self.recent.iter().position(|(lq, len, _)| lq == q && *len == db.len()) {
            let hit = self.recent.remove(i);
            let ids = hit.2.clone();
            self.recent.push(hit);
            return ids;
        }
        let ids = Arc::new(self.compute(db, q));
        if self.recent.len() >= CACHED_QUERIES {
            self.recent.remove(0);
        }
        self.recent.push((q.clone(), db.len(), ids.clone()));
        ids
    }

    fn compute(&mut self, db: &Database, q: &GameQuery) -> Vec<u32> {
        let player = name_filter(&db.players, &q.player);
        let white = name_filter(&db.players, &q.white);
        let black = name_filter(&db.players, &q.black);
        let event = name_filter(&db.events, &q.event);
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
        let matches = |id: u32, r: &IndexRecord| {
            let has = |f: &Option<Vec<bool>>, id: u32| f.as_ref().is_none_or(|m| m[id as usize]);
            has(&white, r.white_id)
                && has(&black, r.black_id)
                && has(&event, r.event_id)
                && player.as_ref().is_none_or(|m| m[r.white_id as usize] || m[r.black_id as usize])
                && q.player_id.is_none_or(|p| r.white_id == p || r.black_id == p)
                && q.event_id.is_none_or(|e| r.event_id == e)
                && (!q.annotated || annotations.as_ref().is_some_and(|a| a[id as usize] != 0))
                && outcome_ok(r)
                && position.as_ref().is_none_or(|m| m[id as usize])
        };
        let records = || db.records();

        let filtered = q.player.trim().len() + q.white.trim().len() + q.black.trim().len() + q.event.trim().len() > 0
            || q.player_id.is_some()
            || q.event_id.is_some()
            || q.annotated
            || q.position.is_some()
            || (q.outcome.is_some() && searched);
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

    /// Drapeaux d'annotations de toutes les parties (une passe sur `extras.bin`).
    fn annotations(&mut self, db: &Database) -> Arc<Vec<u8>> {
        if let Some((len, a)) = &self.annotations {
            if *len == db.len() {
                return a.clone();
            }
        }
        let a: Arc<Vec<u8>> = Arc::new(db.records().map(|(_, r)| db.annotation_flags(&r)).collect());
        self.annotations = Some((db.len(), a.clone()));
        a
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
pub(super) fn name_filter(names: &Interner, pattern: &str) -> Option<Vec<bool>> {
    let needle: String = folded(pattern.trim()).collect();
    if needle.is_empty() {
        return None;
    }
    let mut mask = vec![false; names.len() + 1];
    for id in 1..=names.len() as u32 {
        mask[id as usize] = contains_folded(names.name(id), &needle);
    }
    Some(mask)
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

    const PGN: &str = r#"[White "Carlsen, Magnus"]
[Black "Giri, Anish"]
[Event "Tata Steel"]
[Date "2024.01.20"]
[WhiteElo "2830"]
[Result "1/2-1/2"]

1. e4 e5 1/2-1/2

[White "Giri, Anish"]
[Black "Ding, Liren"]
[Event "Norway Chess"]
[Date "2023.05.30"]
[WhiteElo "2760"]
[Result "1-0"]

1. d4 d5 2. c4 1-0

[White "Ding, Liren"]
[Black "Carlsen, Magnus"]
[Event "Tata Steel"]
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
    fn cache_invalide_apres_import() {
        let (_d, mut db) = db();
        let mut cache = QueryCache::default();
        let q = GameQuery { player: "carlsen".into(), ..Default::default() };
        assert_eq!(cache.run(&db, &q).len(), 2);
        db.import_pgn(&b"[White \"Carlsen, Magnus\"]\n\n1. e4 *\n"[..], |_| {}).unwrap();
        assert_eq!(cache.run(&db, &q).len(), 3);
    }
}
