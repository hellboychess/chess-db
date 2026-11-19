//! Recherche des doublons d'une base (fenêtre Base, Fichier › Rechercher les doublons).
//!
//! La recherche ne modifie rien : elle renvoie les numéros des parties à marquer, que le
//! front supprime ensuite avec `set_games_deleted` (suppression réversible).
//!
//! Doublon : même ligne principale (octets de coups) et même position de départ, mêmes
//! joueurs, même résultat, et dates compatibles (chaque composante égale ou inconnue
//! chez l'une des deux parties). Les parties supprimées et sans coups sont ignorées.
//!
//! Dans un paquet de doublons, on garde la version la plus complète (en-tête), sauf
//! parmi les versions annotées : celles dont les annotations diffèrent sont toutes
//! gardées, les identiques n'en gardent qu'une.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::time::Instant;

use serde::Serialize;

use super::record::{FLAG_DELETED, FLAG_HAS_FEN, IndexRecord};
use super::{Database, Result};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateScan {
    /// Parties examinées (ni supprimées ni sans coups).
    pub games: u64,
    /// Groupes de doublons où au moins une partie est à marquer.
    pub groups: u64,
    /// Parties à marquer pour la suppression, croissantes.
    pub marked: Vec<u64>,
    /// Groupes où plusieurs parties sont gardées (versions annotées différentes).
    pub kept_several: u64,
    pub elapsed_ms: u64,
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

/// Partie examinée lors de la vérification exacte : coups, texte FEN (`None` sans
/// drapeau FEN) et enregistrement.
struct Candidate<'a> {
    id: u32,
    rec: IndexRecord,
    moves: &'a [u8],
    fen: Option<String>,
}

fn same_exact(a: &Candidate, b: &Candidate) -> bool {
    a.moves == b.moves
        && a.fen == b.fen
        && a.rec.white_id == b.rec.white_id
        && a.rec.black_id == b.rec.black_id
        && a.rec.result == b.rec.result
}

/// Composantes d'une date AAAAMMJJ : année, mois, jour (0 = inconnu).
fn date_parts(date: u32) -> [u32; 3] {
    [date / 10000, date / 100 % 100, date % 100]
}

/// Nombre de composantes connues d'une date.
fn precision(date: u32) -> usize {
    date_parts(date).iter().filter(|&&p| p != 0).count()
}

fn dates_compatibles(a: u32, b: u32) -> bool {
    let (a, b) = (date_parts(a), date_parts(b));
    (0..3).all(|i| a[i] == 0 || b[i] == 0 || a[i] == b[i])
}

/// Découpe un groupe exact en paquets de dates compatibles : les parties les plus précises
/// d'abord, puis par numéro ; une partie rejoint le premier paquet dont toutes les parties
/// lui sont compatibles.
fn date_packs(mut members: Vec<(u32, IndexRecord)>) -> Vec<Vec<(u32, IndexRecord)>> {
    members.sort_by_key(|&(id, rec)| (Reverse(precision(rec.date)), id));
    let mut packs: Vec<Vec<(u32, IndexRecord)>> = Vec::new();
    for m in members {
        match packs.iter_mut().find(|p| p.iter().all(|q| dates_compatibles(q.1.date, m.1.date))) {
            Some(p) => p.push(m),
            None => packs.push(vec![m]),
        }
    }
    packs
}

impl Database {
    /// Recherche les doublons de la base (voir le module). `progress(fait, total)` est
    /// appelé environ tous les 1 % pendant le calcul des empreintes, puis à la fin.
    pub fn find_duplicates(&self, progress: &dyn Fn(u64, u64)) -> Result<DuplicateScan> {
        let started = Instant::now();
        let total = self.len();
        let step = (total / 100).max(1);
        let mut scan = DuplicateScan::default();

        // a. Empreinte de chaque partie retenue.
        let mut keys: Vec<(u64, u32)> = Vec::new();
        for (i, (id, rec)) in self.records().enumerate() {
            let done = i as u64 + 1;
            if done.is_multiple_of(step) && done < total {
                progress(done, total);
            }
            if rec.flags & FLAG_DELETED != 0 || rec.plycount == 0 {
                continue;
            }
            scan.games += 1;
            keys.push((self.fingerprint(id, &rec)?, id));
        }
        progress(total, total);
        keys.sort_unstable();

        // b. Égalité exacte à l'intérieur des suites de même empreinte.
        let mut exact_groups: Vec<Vec<(u32, IndexRecord)>> = Vec::new();
        let mut i = 0;
        while i < keys.len() {
            let mut j = i + 1;
            while j < keys.len() && keys[j].0 == keys[i].0 {
                j += 1;
            }
            if j - i >= 2 {
                let mut cands = Vec::with_capacity(j - i);
                for &(_, id) in &keys[i..j] {
                    let Some(rec) = self.record(id as u64) else { continue };
                    let fen = self.start_fen_text(id, &rec)?;
                    cands.push(Candidate { id, rec, moves: self.raw_moves(&rec)?, fen });
                }
                cands.sort_by(|a, b| {
                    a.moves
                        .cmp(b.moves)
                        .then_with(|| a.fen.cmp(&b.fen))
                        .then(a.rec.white_id.cmp(&b.rec.white_id))
                        .then(a.rec.black_id.cmp(&b.rec.black_id))
                        .then(a.rec.result.cmp(&b.rec.result))
                });
                let mut k = 0;
                while k < cands.len() {
                    let mut l = k + 1;
                    while l < cands.len() && same_exact(&cands[k], &cands[l]) {
                        l += 1;
                    }
                    if l - k >= 2 {
                        exact_groups.push(cands[k..l].iter().map(|c| (c.id, c.rec)).collect());
                    }
                    k = l;
                }
            }
            i = j;
        }

        // c. et d. Dates compatibles, puis choix de la partie à garder.
        for group in exact_groups {
            for pack in date_packs(group) {
                if pack.len() < 2 {
                    continue;
                }
                let (marked, kept) = self.judge(&pack)?;
                if !marked.is_empty() {
                    scan.groups += 1;
                }
                if kept > 1 {
                    scan.kept_several += 1;
                }
                scan.marked.extend(marked.into_iter().map(u64::from));
            }
        }

        // e.
        scan.marked.sort_unstable();
        scan.elapsed_ms = started.elapsed().as_millis() as u64;
        Ok(scan)
    }

    /// Empreinte 64 bits d'une partie : coups, position de départ, joueurs, résultat.
    fn fingerprint(&self, id: u32, rec: &IndexRecord) -> Result<u64> {
        let mut h = fnv(FNV_OFFSET, self.raw_moves(rec)?);
        if rec.flags & FLAG_HAS_FEN != 0 {
            h = fnv(h, &[1]);
            if let Some(fen) = self.fen(id as u64)? {
                h = fnv(h, fen.as_bytes());
            }
        } else {
            h = fnv(h, &[0]);
        }
        h = fnv(h, &rec.white_id.to_le_bytes());
        h = fnv(h, &rec.black_id.to_le_bytes());
        Ok(fnv(h, &[rec.result]))
    }

    /// Texte FEN de la position de départ, `None` si la partie part de la position initiale.
    fn start_fen_text(&self, id: u32, rec: &IndexRecord) -> Result<Option<String>> {
        if rec.flags & FLAG_HAS_FEN == 0 {
            return Ok(None);
        }
        Ok(Some(self.fen(id as u64)?.unwrap_or_default()))
    }

    /// Note d'en-tête : plus elle est haute, plus la version est complète.
    fn completeness(&self, rec: &IndexRecord) -> Result<u32> {
        let known = [
            rec.white_elo != 0,
            rec.black_elo != 0,
            rec.eco != 0,
            rec.event_id != 0,
            rec.site_id != 0,
            rec.round != (0, 0),
        ];
        let tags = self.extras(rec)?.0.len();
        Ok(precision(rec.date) as u32 + known.iter().filter(|&&k| k).count() as u32 + tags as u32)
    }

    /// Décide d'un paquet de doublons : numéros à marquer, et nombre de parties gardées.
    fn judge(&self, pack: &[(u32, IndexRecord)]) -> Result<(Vec<u32>, usize)> {
        // Clé de classement : la meilleure note d'abord, puis le plus petit numéro.
        let mut plain = Vec::new();
        let mut annotated = Vec::new();
        for &(id, rec) in pack {
            let key = (Reverse(self.completeness(&rec)?), id);
            if self.annotation_flags(&rec) != 0 {
                annotated.push((key, self.extras(&rec)?.1));
            } else {
                plain.push(key);
            }
        }
        plain.sort_unstable();
        annotated.sort_unstable_by_key(|a| a.0);

        let mut marked = Vec::new();
        let mut kept = 0;
        if annotated.is_empty() {
            for (n, &(_, id)) in plain.iter().enumerate() {
                if n == 0 {
                    kept += 1;
                } else {
                    marked.push(id);
                }
            }
        } else {
            // Une version non annotée ne vaut rien face à une version annotée.
            marked.extend(plain.iter().map(|&(_, id)| id));
            let mut streams: HashSet<&[u8]> = HashSet::new();
            for &((_, id), stream) in &annotated {
                if streams.insert(stream) {
                    kept += 1;
                } else {
                    marked.push(id);
                }
            }
        }
        marked.sort_unstable();
        Ok((marked, kept))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une partie PGN : en-têtes de base, en-têtes supplémentaires, puis coups.
    fn jeu(blancs: &str, noirs: &str, date: &str, resultat: &str, extra: &str, coups: &str) -> String {
        format!(
            "[White \"{blancs}\"]\n[Black \"{noirs}\"]\n[Date \"{date}\"]\n[Result \"{resultat}\"]\n{extra}\n{coups}\n\n"
        )
    }

    /// Base temporaire contenant les parties données, dans l'ordre.
    fn base(parties: &[String]) -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(parties.concat().as_bytes(), |_| {}).unwrap();
        (dir, db)
    }

    fn chercher(db: &Database) -> DuplicateScan {
        db.find_duplicates(&|_, _| {}).unwrap()
    }

    const COUPS: &str = "1. e4 e5 2. Nf3 Nc6 1-0";
    const COMPLET: &str = "[ECO \"C44\"]\n[WhiteElo \"2800\"]\n[BlackElo \"2700\"]\n[Event \"Tournoi\"]\n[Site \"Paris\"]\n[Round \"3\"]";

    #[test]
    fn meme_partie_deux_fois_une_marquee() {
        let (_d, db) = base(&[jeu("A", "B", "2020.05.17", "1-0", "", COUPS), jeu("A", "B", "2020.05.17", "1-0", COMPLET, COUPS)]);
        let s = chercher(&db);
        assert_eq!(s.games, 2);
        assert_eq!(s.groups, 1);
        assert_eq!(s.marked, vec![0], "la version la moins complète est marquée");
        assert_eq!(s.kept_several, 0);
    }

    #[test]
    fn date_partielle_compatible() {
        let (_d, db) = base(&[jeu("A", "B", "2020.??.??", "1-0", "", COUPS), jeu("A", "B", "2020.05.17", "1-0", "", COUPS)]);
        let s = chercher(&db);
        assert_eq!(s.groups, 1);
        assert_eq!(s.marked, vec![0], "la date la plus précise est gardée");
    }

    #[test]
    fn mois_differents_pas_doublon() {
        let (_d, db) = base(&[jeu("A", "B", "2020.05.??", "1-0", "", COUPS), jeu("A", "B", "2020.06.??", "1-0", "", COUPS)]);
        let s = chercher(&db);
        assert_eq!(s.groups, 0);
        assert!(s.marked.is_empty());
    }

    #[test]
    fn resultat_different_pas_doublon() {
        let (_d, db) = base(&[jeu("A", "B", "2020.05.17", "1-0", "", COUPS), jeu("A", "B", "2020.05.17", "0-1", "", "1. e4 e5 2. Nf3 Nc6 0-1")]);
        let s = chercher(&db);
        assert_eq!(s.groups, 0);
        assert!(s.marked.is_empty());
    }

    #[test]
    fn joueurs_inverses_pas_doublon() {
        let (_d, db) = base(&[jeu("A", "B", "2020.05.17", "1-0", "", COUPS), jeu("B", "A", "2020.05.17", "1-0", "", COUPS)]);
        let s = chercher(&db);
        assert_eq!(s.groups, 0);
        assert!(s.marked.is_empty());
    }

    #[test]
    fn annotee_gardee_non_annotee_marquee() {
        let annotee = jeu("A", "B", "2020.05.17", "1-0", "", "1. e4 {Bon coup} e5 2. Nf3 Nc6 1-0");
        let simple = jeu("A", "B", "2020.05.17", "1-0", COMPLET, COUPS);
        let (_d, db) = base(&[annotee, simple]);
        let s = chercher(&db);
        assert_eq!(s.groups, 1);
        assert_eq!(s.marked, vec![1], "la non annotée est marquée, même plus complète");
        assert_eq!(s.kept_several, 0);
    }

    #[test]
    fn deux_annotees_identiques_une_marquee() {
        let coups = "1. e4 {Bon coup} e5 2. Nf3 Nc6 1-0";
        let (_d, db) = base(&[
            jeu("A", "B", "2020.05.17", "1-0", COMPLET, coups),
            jeu("A", "B", "2020.05.17", "1-0", "", coups),
        ]);
        let s = chercher(&db);
        assert_eq!(s.groups, 1);
        assert_eq!(s.marked, vec![1]);
        assert_eq!(s.kept_several, 0);
    }

    #[test]
    fn deux_annotees_differentes_toutes_gardees() {
        let (_d, db) = base(&[
            jeu("A", "B", "2020.05.17", "1-0", "", "1. e4 {Bon coup} e5 2. Nf3 Nc6 1-0"),
            jeu("A", "B", "2020.05.17", "1-0", "", "1. e4 {Coup douteux} e5 2. Nf3 Nc6 1-0"),
        ]);
        let s = chercher(&db);
        assert!(s.marked.is_empty());
        assert_eq!(s.groups, 0);
        assert_eq!(s.kept_several, 1);
    }

    #[test]
    fn partie_supprimee_ignoree() {
        let (_d, mut db) = base(&[jeu("A", "B", "2020.05.17", "1-0", "", COUPS), jeu("A", "B", "2020.05.17", "1-0", "", COUPS)]);
        db.set_deleted(&[0], true).unwrap();
        let s = chercher(&db);
        assert_eq!(s.games, 1);
        assert_eq!(s.groups, 0);
        assert!(s.marked.is_empty());
    }

    #[test]
    fn parties_sans_coups_ignorees() {
        let (_d, db) = base(&[jeu("A", "B", "2020.05.17", "*", "", "*"), jeu("A", "B", "2020.05.17", "*", "", "*")]);
        let s = chercher(&db);
        assert_eq!(s.games, 0);
        assert_eq!(s.groups, 0);
        assert!(s.marked.is_empty());
    }

    #[test]
    fn position_de_depart_differente_pas_doublon() {
        let avec_fen = |fen: &str| format!("[SetUp \"1\"]\n[FEN \"{fen}\"]");
        let (_d, db) = base(&[
            jeu("A", "B", "2020.05.17", "*", &avec_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1"), "1. Kd2 Kd7 *"),
            jeu("A", "B", "2020.05.17", "*", &avec_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1"), "1. Kd2 Kd7 *"),
            jeu("A", "B", "2020.05.17", "*", &avec_fen("4k3/8/8/8/8/8/8/3K4 w - - 0 1"), "1. Kd2 Kd7 *"),
        ]);
        let s = chercher(&db);
        assert_eq!(s.groups, 1, "seules les parties 0 et 1 partent de la même position");
        assert_eq!(s.marked, vec![1]);
    }
}
