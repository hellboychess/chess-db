//! Diagrammes d'un livre : les seuls coups de la ligne principale marqués `[#]` (`marked`), avec ou sans
//! analyse enregistrée (décision de Pierre, T14). Les indices sont ceux des nœuds de la ligne principale.
//! `choose` et `review_matching` (choix d'après l'analyse) restent, débranchés : voir leur en-tête.

use std::collections::BTreeSet;

use crate::i18n::Lang;
use crate::review::{self, Judgment, MainLine, PositionReview};
use crate::storage::{Database, Game};

use super::book::{self, Book};

const MIN_PICKS: usize = 4;
const MAX_PICKS: usize = 7;
const GAP: usize = 4;

/// Indices (dans `g.nodes`) des nœuds de la ligne principale, du nœud 0 au dernier coup.
fn main_nodes(g: &Game) -> Vec<usize> {
    let mut v = vec![0usize];
    while let Some(&c) = g.nodes[*v.last().unwrap()].children.first() {
        v.push(c as usize);
    }
    v
}

/// Nœuds de la ligne principale marqués `[#]`.
pub fn marked(g: &Game) -> BTreeSet<usize> {
    main_nodes(g)
        .into_iter()
        .skip(1)
        .filter(|&i| book::clean_all(&g.nodes[i].comments_after).1)
        .collect()
}

// DISABLED: diagrammes choisis par l'analyse — 2026-12-03 / phase 1.1 T14
// Original intent: pour une partie analysée, 4 à 7 diagrammes aux erreurs et plus grands écarts de `chances`.
// Why disabled: essai de Pierre (T14) : 4 diagrammes marqués, une dizaine imprimés, invisibles dans la
//   notation ; il veut ses seuls marqueurs `[#]` (« aucun diagramme d'analyse »).
// Re-enable if: Pierre demande que l'analyse propose des diagrammes (de préférence en posant des `[#]`
//   visibles à l'ajout des annotations, sans doubler un coup déjà marqué).
/// Les nœuds à illustrer. `review[i]` est la position après `i` demi-coups.
#[allow(dead_code)]
pub fn choose(g: &Game, review: Option<&[PositionReview]>) -> BTreeSet<usize> {
    let line = main_nodes(g);
    let mut set = marked(g);
    let last = line.len() - 1;
    let Some(rv) = review else {
        return set;
    };
    if last == 0 {
        return set;
    }
    let plies = last.min(rv.len().saturating_sub(1));
    // (grave, écart, demi-coup) : erreurs et gaffes d'abord, puis écart décroissant, puis partie précédente.
    let mut cands: Vec<(bool, f64, usize)> = (1..=plies)
        .map(|i| {
            let grave = matches!(rv[i].judgment, Some(Judgment::Mistake | Judgment::Blunder));
            (grave, (rv[i].chances - rv[i - 1].chances).abs(), i)
        })
        .collect();
    cands.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let mut ply_of: Vec<usize> = set.iter().filter_map(|n| line.iter().position(|x| x == n)).collect();
    let mut picks = 0;
    // Écart de 4 demi-coups ; s'il manque des diagrammes pour atteindre 4, on resserre (2 puis 1).
    for gap in [GAP, 2, 1] {
        for &(_, _, i) in &cands {
            if picks >= if gap == GAP { MAX_PICKS } else { MIN_PICKS } {
                break;
            }
            if !ply_of.contains(&i) && ply_of.iter().all(|&p| p.abs_diff(i) >= gap) {
                ply_of.push(i);
                set.insert(line[i]);
                picks += 1;
            }
        }
    }
    set
}

/// Le livre d'une partie de la base : diagrammes aux seuls coups marqués `[#]`.
pub fn book_for(db: &Database, id: u64, lang: Lang) -> Result<Book, String> {
    let g = db.game(id).map_err(|e| e.to_string())?;
    Ok(book::from_game_with(&g, lang, &marked(&g)))
}

/// L'analyse enregistrée de la partie `id` si son empreinte est celle de la ligne `fen` + `codes`
/// (la partie de la base, ou une partie collée dont les coups sont les mêmes), sinon `None`.
/// DISABLED avec `choose` (voir son en-tête).
#[allow(dead_code)]
pub fn review_matching(db: &Database, id: u64, fen: Option<&str>, codes: &[u8]) -> Option<review::Review> {
    let a = db.analysis(id).ok()??;
    if review::fingerprint(fen, codes) != a.fingerprint {
        return None;
    }
    let (afen, acodes, raw) = review::decode(&a.data)?;
    let start = match afen.as_deref() {
        Some(f) => crate::parser::position_from_fen(f).ok()?,
        None => Default::default(),
    };
    let line = MainLine::new(start, &acodes).ok()?;
    Some(review::review(&line, &raw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_all;
    use crate::print::book::Item;

    fn game(pgn: &str) -> Game {
        let parsed = parse_all(pgn.as_bytes()).expect("lecture");
        Game::from_parsed(&parsed[0]).expect("partie")
    }

    fn pos(chances: f64, judgment: Option<Judgment>) -> PositionReview {
        PositionReview { cp: None, mate: None, end: None, chances, depth: 10, best: None, judgment, accuracy: None, loss: None, comment: None, line: vec![] }
    }

    const LONG: &str = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 Nbd7 11. Nbd2 Bb7 12. Bc2 Re8 *";

    /// Courbe en dents de scie : écarts croissants avec le coup.
    fn curve(plies: usize) -> Vec<PositionReview> {
        let mut c = 0.0;
        (0..=plies)
            .map(|i| {
                c += if i % 2 == 0 { 0.01 * i as f64 } else { -0.005 * i as f64 };
                pos(c, if i == 9 || i == 20 { Some(Judgment::Blunder) } else { None })
            })
            .collect()
    }

    fn plies_of(g: &Game, set: &BTreeSet<usize>) -> Vec<usize> {
        let line = main_nodes(g);
        set.iter().map(|n| line.iter().position(|x| x == n).unwrap()).collect()
    }

    #[test]
    fn reviewed_game_gets_4_to_7_spaced_picks_only() {
        let g = game(LONG);
        let last = main_nodes(&g).len() - 1;
        let rv = curve(last);
        let set = choose(&g, Some(&rv));
        let autos = plies_of(&g, &set);
        assert!((4..=7).contains(&autos.len()), "{autos:?}");
        assert!(autos.contains(&9) && autos.contains(&20), "gaffes en premier: {autos:?}");
        for w in autos.windows(2) {
            assert!(w[1] - w[0] >= 4, "{autos:?}");
        }
    }

    #[test]
    fn marked_moves_always_get_a_diagram() {
        let g = game("1. e4 {[#] début} e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 Nbd7 11. Nbd2 Bb7 12. Bc2 Re8 *");
        let last = main_nodes(&g).len() - 1;
        let set = choose(&g, Some(&curve(last)));
        assert!(plies_of(&g, &set).contains(&1));
        let b = book::from_game_with(&g, Lang::Fr, &set);
        assert_eq!(b.items.iter().filter(|i| matches!(i, Item::Diagram { .. })).count(), set.len());
        let Some(Item::Diagram { caption, .. }) = b.items.iter().find(|i| matches!(i, Item::Diagram { .. })) else { panic!() };
        assert_eq!(caption, "Après 1.e4");
        // sans analyse : le coup marqué seulement
        assert_eq!(plies_of(&g, &choose(&g, None)), [1]);
    }

    #[test]
    fn no_review_gets_marked_only() {
        let g = game("1. e4 e5 2. Nf3 Nc6 *");
        assert!(choose(&g, None).is_empty());
        let g = game("1. e4 e5 2. Nf3 {[#]} Nc6 *");
        assert_eq!(plies_of(&g, &choose(&g, None)), [3]);
        let g = game("1. e4 e5 2. Nf3 {bon} Nc6 *");
        assert!(choose(&g, None).is_empty());
    }

    #[test]
    fn analysis_pick_on_a_marked_move_is_not_doubled() {
        // gaffe au demi-coup 9, déjà marqué : un seul diagramme là, et 4 à 7 choix d'analyse en plus au plus
        let g = game("1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O {[#]} Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 Nbd7 11. Nbd2 Bb7 12. Bc2 Re8 *");
        let last = main_nodes(&g).len() - 1;
        let set = choose(&g, Some(&curve(last)));
        let plies = plies_of(&g, &set);
        assert_eq!(plies.iter().filter(|&&p| p == 9).count(), 1);
        assert!((5..=8).contains(&plies.len()), "{plies:?}");
        let b = book::from_game_with(&g, Lang::Fr, &set);
        assert_eq!(b.items.iter().filter(|i| matches!(i, Item::Diagram { .. })).count(), set.len());
    }

    #[test]
    fn captions_per_language() {
        let g = game("1. e4 e5 2. Nf3 Nc6 *");
        let set: BTreeSet<usize> = [3, 4].into_iter().collect();
        let cap = |lang| {
            book::from_game_with(&g, lang, &set)
                .items
                .into_iter()
                .filter_map(|i| if let Item::Diagram { caption, .. } = i { Some(caption) } else { None })
                .collect::<Vec<_>>()
        };
        assert_eq!(cap(Lang::Fr), ["Après 2.Cf3", "Après 2...Cc6"]);
        assert_eq!(cap(Lang::En), ["After 2.Nf3", "After 2...Nc6"]);
        assert_eq!(cap(Lang::Tr), ["2.Af3 sonrası", "2...Ac6 sonrası"]);
    }

    #[test]
    fn marker_survives_storage_and_export() {
        let src = b"[Event \"T\"]\n[White \"A\"]\n[Black \"B\"]\n[Result \"*\"]\n\n1. e4 e5 2. Nf3 {[#] clef} Nc6 *\n";
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path()).unwrap();
        db.import_pgn(&src[..], |_| {}).unwrap();
        let g = db.game(0).unwrap();
        assert_eq!(plies_of(&g, &marked(&g)), [3]);
        assert!(db.export_pgn(0).unwrap().contains("[#]"));
        let b = book_for(&db, 0, Lang::En).unwrap();
        assert!(b.items.iter().any(|i| matches!(i, Item::Diagram { caption, .. } if caption == "After 2.Nf3")));
    }
}
