//! Noms d'ouvertures, reconnus par position (insensibles aux transpositions).
//!
//! - `data/openings/lichess.tsv` : environ 3 900 lignes « ECO, nom, coups » du dépôt
//!   lichess-org/chess-openings (domaine public). Chaque ligne est rejouée et la
//!   position atteinte est indexée par son hash Zobrist.
//! - `data/openings/lichess_<langue>.tsv` : traductions des noms lichess (« nom anglais,
//!   tabulation, nom traduit »), déclarées dans [`TRANSLATIONS`]. Un nom absent reste en
//!   anglais. L'anglais n'a pas de fichier : ce sont les noms lichess d'origine.
//!
//! Le Rust n'envoie que le nom lichess d'origine. L'interface reçoit la table d'une
//! langue par la commande `get_opening_names` ([`OpeningTable::names`]) et traduit
//! les noms à l'affichage.
//!
//! L'ouverture d'une partie est la dernière position de sa ligne principale présente
//! dans la table (calculée avec l'index des positions, voir [`super::positions`]).
//! Les numéros d'ouvertures ne dépendent que des coups de la table : corriger un nom
//! ou une traduction ne demande pas de reconstruire l'index.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use shakmaty::san::San;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{Chess, EnPassantMode, Position};

use crate::i18n::Lang;
use crate::parser::fields;

const LICHESS: &str = include_str!("../../data/openings/lichess.tsv");

/// Traductions disponibles, par langue. Ajouter une langue : un fichier
/// `data/openings/lichess_<langue>.tsv` et une ligne ici.
const TRANSLATIONS: &[(Lang, &str)] = &[(Lang::Fr, include_str!("../../data/openings/lichess_fr.tsv"))];

/// Une ligne de la table lichess.
#[derive(Debug)]
pub struct Opening {
    /// Code ECO 1..=500 (voir [`fields::parse_eco`]).
    pub eco: u16,
    /// Nom lichess, en anglais.
    pub name: String,
    /// Nombre de demi-coups de la ligne.
    pub plies: u16,
    /// Coups de la ligne en SAN anglaise, sans numéros : « e4 e5 Nf3 Nc6 Bb5 ».
    pub moves: String,
}

/// Ouverture reconnue d'une partie : numéro de sa ligne dans la table (0 = aucune).
/// 2 octets par partie dans `openings.bin`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameOpening {
    pub id: u16,
}

pub struct OpeningTable {
    /// `openings[id - 1]`.
    openings: Vec<Opening>,
    by_hash: HashMap<u64, u16>,
    /// Hash de toute position atteinte sur une ligne de la table (fins de ligne et demi-coups
    /// intermédiaires), pour savoir si une position est de la théorie connue.
    theory: HashSet<u64>,
    /// Nom lichess anglais → nom traduit, pour chaque langue de [`TRANSLATIONS`].
    translations: Vec<(Lang, HashMap<String, String>)>,
    /// Empreinte des coups de la table : un `openings.bin` construit avec d'autres
    /// lignes doit être recalculé (les numéros d'ouvertures ont changé).
    pub fingerprint: u64,
    /// Ligne la plus longue, en demi-coups : inutile de chercher plus loin dans une partie.
    pub max_plies: u16,
}

/// Hash Zobrist 64 bits d'une position (sans les compteurs de coups ; prise en
/// passant seulement si elle est jouable, pour que les transpositions se rejoignent).
#[inline]
pub fn hash(pos: &Chess) -> u64 {
    pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// Empreinte FNV-1a, stable d'une version du programme à l'autre.
pub fn fnv1a(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in *p {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// Retire d'un nom « A, B, C » une partie identique à celle qui la précède, sans
/// compter les majuscules, les tirets et les espaces : « Gambit dame refusé,
/// gambit-dame refusé, variante classique » → « Gambit dame refusé, variante classique ».
pub fn without_repeats(name: &str) -> String {
    let key = |s: &str| -> String {
        s.to_lowercase().split(|c: char| c == '-' || c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in name.split(", ") {
        if parts.last().is_none_or(|prev| key(prev) != key(part)) {
            parts.push(part);
        }
    }
    parts.join(", ")
}

/// Lit un fichier de traductions : une ligne d'en-tête, puis « nom anglais, tabulation,
/// nom traduit ». Une traduction vide est ignorée ; les répétitions sont retirées.
fn parse_translations(tsv: &str) -> HashMap<String, String> {
    tsv.lines()
        .skip(1)
        .filter_map(|l| l.split_once('\t'))
        .filter(|(_, tr)| !tr.trim().is_empty())
        .map(|(en, tr)| (en.to_owned(), without_repeats(tr.trim())))
        .collect()
}

impl OpeningTable {
    fn load() -> OpeningTable {
        let mut openings = Vec::new();
        let mut by_hash = HashMap::new();
        let mut theory = HashSet::new();
        let mut max_plies = 0;
        let mut moves_fp: u64 = fnv1a(&[]);
        for line in LICHESS.lines().skip(1) {
            let mut cols = line.split('\t');
            let (Some(eco), Some(name), Some(moves)) = (cols.next(), cols.next(), cols.next()) else { continue };
            let mut pos = Chess::default();
            let mut plies = 0u16;
            let mut ok = true;
            let mut line: Vec<&str> = Vec::new();
            let mut reached: Vec<u64> = Vec::new();
            for tok in moves.split_whitespace() {
                if tok.ends_with('.') {
                    continue; // numéro de coup
                }
                match tok.parse::<San>().ok().and_then(|s| s.to_move(&pos).ok()) {
                    Some(m) => {
                        pos.play_unchecked(m);
                        plies += 1;
                        line.push(tok);
                        reached.push(hash(&pos));
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok || plies == 0 {
                continue;
            }
            theory.extend(reached);
            moves_fp = fnv1a(&[&moves_fp.to_le_bytes(), moves.as_bytes()]);
            openings.push(Opening { eco: fields::parse_eco(eco), name: name.to_owned(), plies, moves: line.join(" ") });
            max_plies = max_plies.max(plies);
            // Deux lignes qui transposent : la première (la plus générale) garde la position.
            by_hash.entry(hash(&pos)).or_insert(openings.len() as u16);
        }
        let translations = TRANSLATIONS.iter().map(|(lang, tsv)| (*lang, parse_translations(tsv))).collect();
        OpeningTable { openings, by_hash, theory, translations, fingerprint: moves_fp, max_plies }
    }

    /// Ligne qui aboutit à cette position (hash de [`hash`]).
    #[inline]
    pub fn lookup(&self, hash: u64) -> Option<u16> {
        self.by_hash.get(&hash).copied()
    }

    /// Vrai si la position (hash de [`hash`]) se trouve sur une ligne de la table, à sa fin ou à
    /// un demi-coup intermédiaire. Sert à savoir ce qui est de la théorie connue, pas à classer
    /// une partie (voir [`lookup`](Self::lookup) et [`recognize`]).
    #[inline]
    pub fn in_theory(&self, hash: u64) -> bool {
        self.theory.contains(&hash)
    }

    pub fn get(&self, id: u16) -> Option<&Opening> {
        id.checked_sub(1).and_then(|i| self.openings.get(i as usize))
    }

    /// Code ECO déduit de la position, 0 si aucune ligne reconnue.
    pub fn deduced_eco(&self, o: GameOpening) -> u16 {
        self.get(o.id).map_or(0, |x| x.eco)
    }

    /// Table « nom lichess anglais → nom traduit » d'une langue. `None` pour l'anglais
    /// (les noms lichess d'origine) ou une langue sans fichier de traduction.
    pub fn names(&self, lang: Lang) -> Option<&HashMap<String, String>> {
        self.translations.iter().find(|(l, _)| *l == lang).map(|(_, names)| names)
    }

    /// Lignes de la table, et noms traduits (toutes langues confondues).
    pub fn len(&self) -> (usize, usize) {
        (self.openings.len(), self.translations.iter().map(|(_, names)| names.len()).sum())
    }
}

/// La table, chargée au premier usage (quelques millisecondes).
pub fn table() -> &'static OpeningTable {
    static TABLE: OnceLock<OpeningTable> = OnceLock::new();
    TABLE.get_or_init(OpeningTable::load)
}

/// Ouverture reconnue le long d'une suite de positions (hash par demi-coup) : la
/// dernière position présente dans la table.
pub fn recognize(hashes: impl IntoIterator<Item = u64>) -> GameOpening {
    let t = table();
    let mut found = GameOpening::default();
    for h in hashes.into_iter().take(t.max_plies as usize + 1) {
        if let Some(id) = t.lookup(h) {
            found.id = id;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(sans: &[&str]) -> Vec<u64> {
        let mut pos = Chess::default();
        let mut out = vec![hash(&pos)];
        for s in sans {
            let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
            pos.play_unchecked(m);
            out.push(hash(&pos));
        }
        out
    }

    #[test]
    fn table_chargee() {
        let t = table();
        assert!(t.len().0 > 3000, "{:?}", t.len());
        assert!(t.max_plies >= 20 && t.max_plies < 60, "{}", t.max_plies);
    }

    #[test]
    fn noms_sans_doublon() {
        assert_eq!(
            without_repeats("Gambit dame refusé, gambit-dame refusé, variante classique"),
            "Gambit dame refusé, variante classique"
        );
        assert_eq!(without_repeats("Défense indienne, système de Londres"), "Défense indienne, système de Londres");
        assert_eq!(without_repeats("Partie espagnole"), "Partie espagnole");
    }

    #[test]
    fn variante_nommee_par_position() {
        let t = table();
        let trompo = recognize(line(&["d4", "Nf6", "Bg5"]));
        assert_eq!(t.get(trompo.id).unwrap().name, "Trompowsky Attack");
        assert_eq!(fields::format_eco(t.deduced_eco(trompo)), "A45");
        let london = recognize(line(&["d4", "Nf6", "Bf4"]));
        assert!(t.get(london.id).unwrap().name.contains("London System"), "{}", t.get(london.id).unwrap().name);
    }

    #[test]
    fn transposition_reconnue() {
        let t = table();
        let a = recognize(line(&["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6"]));
        let b = recognize(line(&["e4", "c5", "Nf3", "d6", "Nc3", "a6", "d4", "cxd4", "Nxd4", "Nf6"]));
        assert_eq!(a, b);
        assert_eq!(t.get(a.id).unwrap().name, "Sicilian Defense: Najdorf Variation");
        assert_eq!(fields::format_eco(t.deduced_eco(a)), "B90");
    }

    #[test]
    fn position_intermediaire_en_theorie_sans_etre_une_fin_de_ligne() {
        let t = table();
        // Aucune ligne de la table ne finit après 7...Ne4 (elles continuent par 8.c3), mais la position est sur leur chemin.
        let h = *line(&["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7", "d4", "exd4", "e5", "Ne4"][..]).last().unwrap();
        assert!(t.in_theory(h));
        assert_eq!(t.lookup(h), None);
    }

    #[test]
    fn names_francais() {
        let fr = table().names(Lang::Fr).expect("traductions françaises");
        assert_eq!(fr.get("Sicilian Defense: Najdorf Variation").map(String::as_str), Some("Défense sicilienne: Variante Najdorf"));
        assert!(fr.get("Nom absent de la table").is_none());
    }

    #[test]
    fn anglais_sans_table() {
        assert!(table().names(Lang::En).is_none());
    }

    #[test]
    fn traduction_passee_par_without_repeats() {
        let names = parse_translations(
            "en\tfr\nGambit\tGambit dame refusé, gambit-dame refusé, variante classique\nVide\t  \nSans\tSans doublon\n",
        );
        assert_eq!(names.get("Gambit").map(String::as_str), Some("Gambit dame refusé, variante classique"));
        assert!(!names.contains_key("Vide"), "une traduction vide est ignorée");
        assert_eq!(names.get("Sans").map(String::as_str), Some("Sans doublon"));
        assert!(!names.contains_key("en"), "la ligne d'en-tête est ignorée");
    }
}
