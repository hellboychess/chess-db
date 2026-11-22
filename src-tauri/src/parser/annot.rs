//! Flux d'annotations d'une partie : variantes, commentaires et NAG.
//!
//! La ligne principale reste dans `games.bin` (1 octet par demi-coup) ; ce flux
//! la parcourt sans la recopier et y accroche le reste du texte des coups, dans
//! l'ordre exact du PGN. Une partie sans annotation a un flux vide.
//!
//! | octet  | jeton       | suite                              | sens                                        |
//! |--------|-------------|------------------------------------|---------------------------------------------|
//! | `0xF4` | `MAIN`      | varint n                           | avance de n coups de la ligne principale    |
//! | `0xF5` | `MOVE`      | 1 octet (code de coup)             | coup d'une variante                         |
//! | `0xF0` | `VAR_START` |                                    | `(` : alternative au dernier coup joué      |
//! | `0xF1` | `VAR_END`   |                                    | `)`                                         |
//! | `0xF2` | `COMMENT`   | varint longueur + texte UTF-8      | `{ … }`, à la place où il figure dans le PGN |
//! | `0xF3` | `NAG`       | 1 octet                            | `$n` (`!`, `?`, `+-`…)                      |
//!
//! `MAIN` n'apparaît qu'au niveau 0 ; les coups principaux restant après le
//! dernier jeton sont implicites. Les codes de coups sont ceux de
//! [`movecode`](super::movecode), 255 désignant le coup nul (`--`).

pub const VAR_START: u8 = 0xF0;
pub const VAR_END: u8 = 0xF1;
pub const COMMENT: u8 = 0xF2;
pub const NAG: u8 = 0xF3;
pub const MAIN: u8 = 0xF4;
pub const MOVE: u8 = 0xF5;

/// Écrit un entier en LEB128 (7 bits par octet).
pub fn write_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Lit un entier LEB128 à partir de `*pos` ; `None` si le tampon est tronqué.
pub fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *buf.get(*pos)?;
        *pos += 1;
        v |= ((b & 0x7F) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token<'a> {
    Main(u64),
    Move(u8),
    VarStart,
    VarEnd,
    Comment(&'a str),
    Nag(u8),
}

/// Parcourt un flux ; une erreur signale un flux tronqué ou invalide.
pub struct Tokens<'a> {
    buf: &'a [u8],
    pos: usize,
}

pub fn tokens(buf: &[u8]) -> Tokens<'_> {
    Tokens { buf, pos: 0 }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Result<Token<'a>, String>;

    fn next(&mut self) -> Option<Self::Item> {
        let tag = *self.buf.get(self.pos)?;
        self.pos += 1;
        let bad = |what: &str| Some(Err(crate::msg!("backend.pgn.annotInvalid", what = what)));
        let tok = match tag {
            VAR_START => Token::VarStart,
            VAR_END => Token::VarEnd,
            MAIN => match read_varint(self.buf, &mut self.pos) {
                Some(n) => Token::Main(n),
                None => return bad(crate::msg!("backend.pgn.annotMainTruncated")),
            },
            MOVE | NAG => {
                let Some(&b) = self.buf.get(self.pos) else { return bad(crate::msg!("backend.pgn.annotByteMissing")) };
                self.pos += 1;
                if tag == MOVE { Token::Move(b) } else { Token::Nag(b) }
            }
            COMMENT => {
                let Some(len) = read_varint(self.buf, &mut self.pos) else { return bad(crate::msg!("backend.pgn.annotLengthTruncated")) };
                let end = self.pos.saturating_add(len as usize);
                let Some(bytes) = self.buf.get(self.pos..end) else { return bad(crate::msg!("backend.pgn.annotCommentTruncated")) };
                self.pos = end;
                match std::str::from_utf8(bytes) {
                    Ok(s) => Token::Comment(s),
                    Err(_) => return bad(crate::msg!("backend.pgn.annotNotUtf8")),
                }
            }
            other => return bad(&crate::msg!("backend.pgn.annotToken", code = format!("0x{other:02X}"))),
        };
        Some(Ok(tok))
    }
}

/// Construit le flux pendant la lecture du PGN.
#[derive(Debug, Default)]
pub struct AnnotWriter {
    buf: Vec<u8>,
    pending_main: u64,
}

impl AnnotWriter {
    /// Un coup de la ligne principale (niveau 0) : regroupé dans le prochain `MAIN`.
    pub fn main_move(&mut self) {
        self.pending_main += 1;
    }

    fn flush(&mut self) {
        if self.pending_main > 0 {
            self.buf.push(MAIN);
            write_varint(&mut self.buf, self.pending_main);
            self.pending_main = 0;
        }
    }

    pub fn var_move(&mut self, code: u8) {
        self.flush();
        self.buf.extend_from_slice(&[MOVE, code]);
    }

    pub fn var_start(&mut self) {
        self.flush();
        self.buf.push(VAR_START);
    }

    pub fn var_end(&mut self) {
        self.flush();
        self.buf.push(VAR_END);
    }

    pub fn comment(&mut self, text: &str) {
        self.flush();
        self.buf.push(COMMENT);
        write_varint(&mut self.buf, text.len() as u64);
        self.buf.extend_from_slice(text.as_bytes());
    }

    pub fn nag(&mut self, nag: u8) {
        self.flush();
        self.buf.extend_from_slice(&[NAG, nag]);
    }

    /// Flux final : les coups principaux en fin de partie restent implicites.
    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

// --- Résumé pour la colonne VCS de la liste des parties ---

/// Symboles (NAG : `!`, `±`, `N`…).
pub const HAS_SYMBOLS: u8 = 1;
/// Variantes.
pub const HAS_VARIATIONS: u8 = 2;
/// Commentaires avec du texte (pas seulement `[%clk]`, `[%evp]`, flèches…).
pub const HAS_COMMENTS: u8 = 4;

/// Ce que contient un flux d'annotations. Les valeurs sont choisies pour qu'un tri
/// décroissant mette d'abord les parties commentées, puis celles à variantes.
pub fn summary(buf: &[u8]) -> u8 {
    let mut flags = 0;
    for tok in tokens(buf) {
        match tok {
            Ok(Token::VarStart) => flags |= HAS_VARIATIONS,
            Ok(Token::Nag(_)) => flags |= HAS_SYMBOLS,
            Ok(Token::Comment(c)) if visible_text(c) => flags |= HAS_COMMENTS,
            Err(_) => break,
            _ => {}
        }
        if flags == HAS_SYMBOLS | HAS_VARIATIONS | HAS_COMMENTS {
            break;
        }
    }
    flags
}

/// Le commentaire contient du texte en dehors des commandes `[%…]`.
pub fn visible_text(comment: &str) -> bool {
    let mut rest = comment;
    loop {
        let Some(i) = rest.find("[%") else {
            return rest.chars().any(|c| !c.is_whitespace());
        };
        if rest[..i].chars().any(|c| !c.is_whitespace()) {
            return true;
        }
        match rest[i..].find(']') {
            Some(j) => rest = &rest[i + j + 1..],
            None => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_vcs() {
        assert!(!visible_text(" [%clk 0:01:02] [%evp 0,12] "));
        assert!(visible_text("[%csl Gd5] Bien joué"));
        assert!(visible_text("Fort [%clk 0:01:02]"));
        let mut w = AnnotWriter::default();
        w.comment("[%clk 1:00:00]");
        assert_eq!(summary(&w.finish()), 0);
        let mut w = AnnotWriter::default();
        w.nag(1);
        assert_eq!(summary(&w.finish()), HAS_SYMBOLS);
        let mut w = AnnotWriter::default();
        w.comment("Idée");
        w.var_start();
        w.var_end();
        assert_eq!(summary(&w.finish()), HAS_COMMENTS | HAS_VARIATIONS);
    }

    #[test]
    fn varint_aller_retour() {
        for v in [0, 1, 127, 128, 300, 16_383, 16_384, u32::MAX as u64, u64::MAX] {
            let mut buf = Vec::new();
            write_varint(&mut buf, v);
            let mut pos = 0;
            assert_eq!(read_varint(&buf, &mut pos), Some(v));
            assert_eq!(pos, buf.len());
        }
        assert_eq!(read_varint(&[0x80], &mut 0), None);
    }

    #[test]
    fn ecriture_puis_lecture() {
        let mut w = AnnotWriter::default();
        w.comment("Avant le premier coup");
        w.main_move();
        w.main_move();
        w.nag(1);
        w.var_start();
        w.var_move(7);
        w.comment("é");
        w.var_end();
        w.main_move();
        w.main_move(); // implicites : pas de MAIN final
        let buf = w.finish();
        let toks: Vec<_> = tokens(&buf).collect::<Result<_, _>>().unwrap();
        assert_eq!(
            toks,
            [
                Token::Comment("Avant le premier coup"),
                Token::Main(2),
                Token::Nag(1),
                Token::VarStart,
                Token::Move(7),
                Token::Comment("é"),
                Token::VarEnd,
            ]
        );
        assert!(AnnotWriter::default().finish().is_empty());
        assert!(tokens(&[COMMENT, 5, b'a']).next().unwrap().is_err());
    }
}
