//! Arbre des coups d'une partie, prêt pour l'affichage : chaque nœud porte son
//! coup (SAN, UCI), la position atteinte (FEN), ses NAG et ses commentaires.
//!
//! Le nœud 0 est la position de départ. Les enfants d'un nœud sont les suites
//! possibles : le premier continue la ligne, les suivants sont les variantes.
//! La ligne principale s'obtient donc en suivant toujours le premier enfant.

use serde::Serialize;
use shakmaty::fen::Fen;
use shakmaty::{Chess, Color, EnPassantMode, Position};

use super::annot::{Token, tokens};
use super::play_code;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveNode {
    /// Nœud précédent ; absent pour la position de départ.
    pub parent: Option<u32>,
    pub children: Vec<u32>,
    /// Vide pour la position de départ.
    pub san: String,
    pub uci: String,
    /// Position après le coup.
    pub fen: String,
    /// Numéro du coup (`12` pour `12. Nf3` comme pour `12... Nf6`).
    pub number: u32,
    /// Coup joué par les Blancs.
    pub white: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nags: Vec<u8>,
    /// Commentaires placés avant le coup (début de variante).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comments_before: Vec<String>,
    /// Commentaires après le coup ; sur le nœud 0, commentaire d'introduction.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comments_after: Vec<String>,
}

fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

/// Une ligne en cours de parcours (ligne principale ou variante).
struct Line {
    node: usize,
    /// Nœud d'où part la ligne.
    start: usize,
    /// Une variante (pas la ligne principale) : avant son premier coup, un
    /// commentaire précède ce coup.
    variation: bool,
    moved: bool,
    pending_before: Vec<String>,
}

/// Construit l'arbre depuis la ligne principale encodée et le flux d'annotations.
pub fn build(start: Chess, main: &[u8], annotations: &[u8]) -> Result<Vec<MoveNode>, String> {
    let mut nodes = vec![MoveNode {
        fen: fen_of(&start),
        number: start.fullmoves().get(),
        white: start.turn() == Color::Black,
        ..Default::default()
    }];
    let mut positions = vec![start];
    let mut lines = vec![Line { node: 0, start: 0, variation: false, moved: false, pending_before: Vec::new() }];
    let mut next_main = 0usize;

    let play = |nodes: &mut Vec<MoveNode>, positions: &mut Vec<Chess>, line: &mut Line, code: u8| -> Result<(), String> {
        let before = &positions[line.node];
        let (number, white) = (before.fullmoves().get(), before.turn() == Color::White);
        let mut pos = before.clone();
        let (san, uci) = play_code(&mut pos, code).ok_or(crate::msg!("backend.pgn.badCode"))?;
        let idx = nodes.len();
        nodes.push(MoveNode {
            parent: Some(line.node as u32),
            san,
            uci,
            fen: fen_of(&pos),
            number,
            white,
            comments_before: std::mem::take(&mut line.pending_before),
            ..Default::default()
        });
        nodes[line.node].children.push(idx as u32);
        positions.push(pos);
        line.node = idx;
        line.moved = true;
        Ok(())
    };

    for tok in tokens(annotations) {
        match tok? {
            Token::Main(n) => {
                if lines.len() != 1 {
                    return Err(crate::msg!("backend.pgn.mainInVariation").into());
                }
                for _ in 0..n {
                    let code = *main.get(next_main).ok_or(crate::msg!("backend.pgn.mainBeyond"))?;
                    next_main += 1;
                    play(&mut nodes, &mut positions, &mut lines[0], code)?;
                }
            }
            Token::Move(code) => {
                if lines.len() < 2 {
                    return Err(crate::msg!("backend.pgn.moveOutsideVariation").into());
                }
                let line = lines.last_mut().expect("variante");
                play(&mut nodes, &mut positions, line, code)?;
            }
            Token::VarStart => {
                // La variante remplace le dernier coup : elle part de son parent.
                let last = lines.last().expect("ligne").node;
                let from = nodes[last].parent.ok_or(crate::msg!("backend.pgn.noMoveToReplace"))? as usize;
                lines.push(Line { node: from, start: from, variation: true, moved: false, pending_before: Vec::new() });
            }
            Token::VarEnd => {
                if lines.len() < 2 {
                    return Err(crate::msg!("backend.pgn.endWithoutStart").into());
                }
                let line = lines.pop().expect("variante");
                // Commentaire d'une variante restée sans coup : rattaché au coup d'où elle part.
                nodes[line.start].comments_after.extend(line.pending_before);
            }
            Token::Comment(text) => {
                let line = lines.last_mut().expect("ligne");
                if line.variation && !line.moved {
                    line.pending_before.push(text.to_owned());
                } else {
                    nodes[line.node].comments_after.push(text.to_owned());
                }
            }
            Token::Nag(n) => {
                let node = lines.last().expect("ligne").node;
                if node != 0 {
                    nodes[node].nags.push(n);
                }
            }
        }
    }
    if lines.len() != 1 {
        return Err(crate::msg!("backend.pgn.notClosed").into());
    }
    while let Some(&code) = main.get(next_main) {
        next_main += 1;
        play(&mut nodes, &mut positions, &mut lines[0], code)?;
    }
    Ok(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_all;

    #[test]
    fn arbre_avec_variantes_commentaires_et_nag() {
        let g = &parse_all(
            b"{Intro} 1. e4 ({avant} 1. d4) e5 $1 2. Nf3 (2. Bc4 {fou} Nf6 (2... Bc5) 3. d3) ({autre} 2. f4) 2... Nc6 {fin} *",
        )
        .unwrap()[0];
        let t = build(Chess::default(), &g.moves, &g.annotations).unwrap();
        let san = |i: u32| t[i as usize].san.as_str();
        assert_eq!(t[0].comments_after, ["Intro"]);
        // Ligne principale : premier enfant à chaque fois.
        let mut main = vec![];
        let mut n = 0usize;
        while let Some(&c) = t[n].children.first() {
            main.push(san(c));
            n = c as usize;
        }
        assert_eq!(main, ["e4", "e5", "Nf3", "Nc6"]);
        assert_eq!(t[n].comments_after, ["fin"]);
        // Variante au premier coup : son commentaire précède 1.d4, pas l'introduction.
        let d4 = t[0].children[1] as usize;
        assert_eq!((t[d4].san.as_str(), t[d4].comments_before.as_slice()), ("d4", &["avant".to_owned()][..]));

        let e5 = t[0].children[0] as usize;
        let e5 = t[e5].children[0] as usize;
        assert_eq!((t[e5].san.as_str(), t[e5].nags.as_slice(), t[e5].number, t[e5].white), ("e5", &[1u8][..], 1, false));
        // Après 1...e5 : Nf3 (principal), Bc4 et f4 (variantes).
        let alts: Vec<_> = t[e5].children.iter().map(|&c| san(c)).collect();
        assert_eq!(alts, ["Nf3", "Bc4", "f4"]);
        let f4 = t[e5].children[2] as usize;
        assert_eq!(t[f4].comments_before, ["autre"]);
        let bc4 = t[e5].children[1] as usize;
        assert_eq!(t[bc4].comments_after, ["fou"]);
        // Sous-variante 2...Bc5, alternative à 2...Nf6 dans la ligne 2.Bc4.
        let alts: Vec<_> = t[bc4].children.iter().map(|&c| san(c)).collect();
        assert_eq!(alts, ["Nf6", "Bc5"]);
        let d3 = t[t[bc4].children[0] as usize].children[0] as usize;
        assert_eq!((t[d3].san.as_str(), t[d3].number, t[d3].white), ("d3", 3, true));
        assert!(t[d3].fen.starts_with("rnbqkb1r/pppp1ppp/5n2/4p3/2B1P3/3P4/"));
    }
}
