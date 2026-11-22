//! Écriture du texte des coups PGN depuis la ligne principale encodée et le flux
//! d'annotations ([`annot`](super::annot)) : numéros de coups, variantes entre
//! parenthèses, commentaires entre accolades, NAG en `$n`, lignes de 80 caractères.

use shakmaty::{Chess, Color, Position};

use super::annot::{Token, tokens};
use super::play_code;

const LINE_WIDTH: usize = 80;

/// Texte accumulé, coupé en lignes aux espaces entre jetons.
#[derive(Default)]
struct Out {
    text: String,
    line_len: usize,
    /// Le prochain jeton se colle au précédent (après `(`).
    glue: bool,
}

impl Out {
    fn push(&mut self, tok: &str) {
        if self.glue {
            self.glue = false;
        } else if self.line_len > 0 {
            if self.line_len + 1 + tok.len() > LINE_WIDTH {
                self.text.push('\n');
                self.line_len = 0;
            } else {
                self.text.push(' ');
                self.line_len += 1;
            }
        }
        self.text.push_str(tok);
        self.line_len = match tok.rfind('\n') {
            Some(i) => tok.len() - i - 1,
            None => self.line_len + tok.len(),
        };
    }

    fn open_paren(&mut self) {
        self.push("(");
        self.glue = true;
    }

    fn close_paren(&mut self) {
        self.glue = false;
        self.text.push(')');
        self.line_len += 1;
    }
}

struct Line {
    pos: Chess,
    prev: Option<Chess>,
}

/// Texte des coups, terminé par `result`. Erreur si le flux ne correspond pas
/// à la ligne principale (base corrompue).
pub fn movetext(start: Chess, main: &[u8], annotations: &[u8], result: &str) -> Result<String, String> {
    let mut out = Out::default();
    let mut lines = vec![Line { pos: start, prev: None }];
    let mut next_main = 0usize;
    // Après un commentaire ou une parenthèse, un coup noir reprend son numéro (`7...`).
    let mut need_number = true;

    let play = |line: &mut Line, code: u8, out: &mut Out, need_number: &mut bool| -> Result<(), String> {
        let (turn, number) = (line.pos.turn(), line.pos.fullmoves());
        let mut next = line.pos.clone();
        let (san, _) = play_code(&mut next, code).ok_or(crate::msg!("backend.pgn.badCode"))?;
        if turn == Color::White {
            out.push(&format!("{number}."));
        } else if *need_number {
            out.push(&format!("{number}..."));
        }
        out.push(&san);
        *need_number = false;
        line.prev = Some(std::mem::replace(&mut line.pos, next));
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
                    play(&mut lines[0], code, &mut out, &mut need_number)?;
                }
            }
            Token::Move(code) => {
                if lines.len() < 2 {
                    return Err(crate::msg!("backend.pgn.moveOutsideVariation").into());
                }
                let line = lines.last_mut().expect("variante");
                play(line, code, &mut out, &mut need_number)?;
            }
            Token::VarStart => {
                let from = lines.last().and_then(|l| l.prev.clone()).ok_or(crate::msg!("backend.pgn.noMoveToReplace"))?;
                lines.push(Line { pos: from, prev: None });
                out.open_paren();
                need_number = true;
            }
            Token::VarEnd => {
                if lines.len() < 2 {
                    return Err(crate::msg!("backend.pgn.endWithoutStart").into());
                }
                lines.pop();
                out.close_paren();
                need_number = true;
            }
            Token::Comment(text) => {
                out.push(&format!("{{{text}}}"));
                need_number = true;
            }
            Token::Nag(n) => out.push(&format!("${n}")),
        }
    }
    if lines.len() != 1 {
        return Err(crate::msg!("backend.pgn.notClosed").into());
    }
    while let Some(&code) = main.get(next_main) {
        next_main += 1;
        play(&mut lines[0], code, &mut out, &mut need_number)?;
    }
    out.push(result);
    Ok(out.text)
}
