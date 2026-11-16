//! Parser PGN minimal, en streaming, basé sur `pgn-reader`.
//!
//! Pour chaque partie : extraction des tags utiles et rejeu de la ligne
//! principale avec `shakmaty` (validation des coups + encodage 1 octet/coup).
//! Les variantes sont sautées, les commentaires et NAG ignorés à ce stade.
//!
//! Robustesse : un coup illégal ou une FEN invalide n'interrompt pas l'import.
//! La partie est conservée jusqu'au dernier coup valide et marquée en erreur.

pub mod fields;
pub mod movecode;

use std::io::{self, Read};
use std::ops::ControlFlow;

use pgn_reader::{Outcome, RawTag, Reader, SanPlus, Visitor};
use serde::Serialize;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode, KnownOutcome, Position, Color, fen::Fen};

pub use fields::GameResult;
use fields::{decode_text, parse_date, parse_eco, parse_elo, parse_round};

/// Au-delà, `plycount` (u16) déborderait. Aucune partie réelle n'en approche.
pub const MAX_PLIES: usize = u16::MAX as usize;

/// Une partie telle que sortie du parser, prête à être stockée.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedGame {
    pub white: String,
    pub black: String,
    pub event: String,
    pub site: String,
    /// `AAAAMMJJ`, 0 pour les parties inconnues.
    pub date: u32,
    pub round: (u8, u8),
    pub result: GameResult,
    /// 1..=500 pour A00..E99, 0 si absent.
    pub eco: u16,
    pub white_elo: u16,
    pub black_elo: u16,
    /// Position de départ si elle n'est pas standard (tag `FEN`).
    pub fen: Option<String>,
    /// Ligne principale, 1 octet par demi-coup (voir [`movecode`]).
    pub moves: Vec<u8>,
    /// Première anomalie rencontrée (coup illégal, FEN invalide…).
    pub error: Option<String>,
}

/// Construit une position depuis une FEN, en mode standard puis Chess960.
pub fn position_from_fen(fen: &str) -> Result<Chess, String> {
    let parsed = Fen::from_ascii(fen.as_bytes()).map_err(|e| e.to_string())?;
    match parsed.clone().into_position(CastlingMode::Standard) {
        Ok(pos) => Ok(pos),
        Err(_) => parsed.into_position(CastlingMode::Chess960).map_err(|e| e.to_string()),
    }
}

#[derive(Default)]
pub struct TagState {
    game: ParsedGame,
    start: Option<Chess>,
    skip_moves: bool,
}

pub struct MoveState {
    game: ParsedGame,
    pos: Chess,
    stopped: bool,
    movetext_outcome: GameResult,
}

/// Visitor sans état : peut être réutilisé pour toutes les parties d'un fichier.
#[derive(Default)]
pub struct GameVisitor;

impl Visitor for GameVisitor {
    type Tags = TagState;
    type Movetext = MoveState;
    type Output = ParsedGame;

    fn begin_tags(&mut self) -> ControlFlow<ParsedGame, TagState> {
        ControlFlow::Continue(TagState::default())
    }

    fn tag(&mut self, t: &mut TagState, name: &[u8], value: RawTag<'_>) -> ControlFlow<ParsedGame> {
        let g = &mut t.game;
        match name {
            b"White" => g.white = decode_text(&value.decode()),
            b"Black" => g.black = decode_text(&value.decode()),
            b"Event" => g.event = decode_text(&value.decode()),
            b"Site" => g.site = decode_text(&value.decode()),
            b"Date" => g.date = parse_date(&decode_text(&value.decode())),
            b"Round" => g.round = parse_round(&decode_text(&value.decode())),
            b"Result" => g.result = GameResult::parse(&decode_text(&value.decode())),
            b"ECO" => g.eco = parse_eco(&decode_text(&value.decode())),
            b"WhiteElo" => g.white_elo = parse_elo(&decode_text(&value.decode())),
            b"BlackElo" => g.black_elo = parse_elo(&decode_text(&value.decode())),
            b"FEN" => {
                let fen = decode_text(&value.decode());
                match position_from_fen(&fen) {
                    Ok(pos) => {
                        // Une FEN égale à la position initiale n'a pas besoin d'être stockée.
                        if pos != Chess::default() {
                            t.start = Some(pos);
                            g.fen = Some(fen);
                        }
                    }
                    Err(e) => {
                        g.error.get_or_insert(format!("FEN invalide « {fen} » : {e}"));
                        t.skip_moves = true;
                    }
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, t: TagState) -> ControlFlow<ParsedGame, MoveState> {
        ControlFlow::Continue(MoveState {
            pos: t.start.unwrap_or_default(),
            game: t.game,
            stopped: t.skip_moves,
            movetext_outcome: GameResult::Unknown,
        })
    }

    fn san(&mut self, m: &mut MoveState, san_plus: SanPlus) -> ControlFlow<ParsedGame> {
        if m.stopped {
            return ControlFlow::Continue(());
        }
        if m.game.moves.len() >= MAX_PLIES {
            m.game.error.get_or_insert("partie tronquée : trop de demi-coups".into());
            m.stopped = true;
            return ControlFlow::Continue(());
        }
        match san_plus.san.to_move(&m.pos) {
            Ok(mv) => {
                m.game.moves.push(movecode::encode_move(&m.pos, &mv));
                m.pos.play_unchecked(mv);
            }
            Err(e) => {
                let ply = m.game.moves.len() + 1;
                m.game
                    .error
                    .get_or_insert(format!("coup « {san_plus} » refusé au demi-coup {ply} : {e}"));
                m.stopped = true;
            }
        }
        ControlFlow::Continue(())
    }

    fn outcome(&mut self, m: &mut MoveState, outcome: Outcome) -> ControlFlow<ParsedGame> {
        m.movetext_outcome = match outcome {
            Outcome::Known(KnownOutcome::Decisive { winner: Color::White }) => GameResult::WhiteWins,
            Outcome::Known(KnownOutcome::Decisive { winner: Color::Black }) => GameResult::BlackWins,
            Outcome::Known(KnownOutcome::Draw) => GameResult::Draw,
            Outcome::Unknown => GameResult::Unknown,
        };
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, m: MoveState) -> ParsedGame {
        let mut game = m.game;
        // Le tag Result fait foi ; à défaut, on prend la terminaison du texte des coups.
        if game.result == GameResult::Unknown {
            game.result = m.movetext_outcome;
        }
        game
    }
}

/// Lit toutes les parties d'une source PGN et les passe à `on_game`.
/// Renvoie le nombre de parties lues.
pub fn for_each_game<R: Read>(src: R, mut on_game: impl FnMut(ParsedGame)) -> io::Result<u64> {
    let mut reader = Reader::new(src);
    let mut visitor = GameVisitor;
    let mut n = 0;
    while let Some(game) = reader.read_game(&mut visitor)? {
        on_game(game);
        n += 1;
    }
    Ok(n)
}

/// Pratique pour les tests : parse une chaîne PGN entière.
pub fn parse_all(pgn: &[u8]) -> io::Result<Vec<ParsedGame>> {
    let mut out = Vec::new();
    for_each_game(pgn, |g| out.push(g))?;
    Ok(out)
}

/// Un demi-coup prêt pour l'affichage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DecodedMove {
    /// Notation algébrique : `Nf3`, `exd5`, `O-O+`, `e8=Q#`.
    pub san: String,
    /// Cases de départ et d'arrivée (`e2e4`, `e7e8q`). Le roque est noté
    /// roi → case finale (`e1g1`), ce qui sert directement à surligner le coup.
    pub uci: String,
    /// Position après le coup.
    pub fen: String,
}

/// Rejoue une ligne encodée : position de départ (FEN) et, pour chaque
/// demi-coup, SAN + UCI + FEN de la position atteinte.
pub fn decode_line(fen: Option<&str>, moves: &[u8]) -> Result<(String, Vec<DecodedMove>), String> {
    let mut pos = match fen {
        Some(f) => position_from_fen(f)?,
        None => Chess::default(),
    };
    let start = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
    let mut out = Vec::with_capacity(moves.len());
    for (i, &code) in moves.iter().enumerate() {
        let mv = movecode::decode_move(&pos, code)
            .ok_or_else(|| format!("code de coup invalide au demi-coup {}", i + 1))?;
        let uci = UciMove::from_move(mv, CastlingMode::Standard).to_string();
        let san = SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string();
        let fen = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
        out.push(DecodedMove { san, uci, fen });
    }
    Ok((start, out))
}

/// Rejoue une ligne encodée et renvoie les coups SAN (`Nf3`, `O-O+`…).
pub fn decode_san(fen: Option<&str>, moves: &[u8]) -> Result<Vec<String>, String> {
    let mut pos = match fen {
        Some(f) => position_from_fen(f)?,
        None => Chess::default(),
    };
    let mut out = Vec::with_capacity(moves.len());
    for (i, &code) in moves.iter().enumerate() {
        let mv = movecode::decode_move(&pos, code)
            .ok_or_else(|| format!("code de coup invalide au demi-coup {}", i + 1))?;
        out.push(SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sans(g: &ParsedGame) -> Vec<String> {
        decode_san(g.fen.as_deref(), &g.moves).unwrap()
    }

    #[test]
    fn decode_line_donne_uci_et_fen_par_demi_coup() {
        // Prise en passant, petit roque, puis promotion avec échec.
        let pgn = b"1. e4 Nf6 2. e5 d5 3. exd6 Nc6 4. Nf3 Bg4 5. Be2 e6 6. O-O Qd7 7. dxc7 Bd6 8. c8=Q+ *";
        let games = parse_all(pgn).unwrap();
        assert_eq!(games[0].error, None);
        let (start, line) = decode_line(None, &games[0].moves).unwrap();
        assert_eq!(start, "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        assert_eq!(line.len(), 15);
        assert_eq!(line[0], DecodedMove {
            san: "e4".into(),
            uci: "e2e4".into(),
            fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
        });
        assert_eq!(line[4].uci, "e5d6"); // exd6 e.p.
        assert_eq!(line[10].san, "O-O");
        assert_eq!(line[10].uci, "e1g1");
        assert_eq!(line[14].san, "c8=Q+");
        assert_eq!(line[14].uci, "c7c8q");
        assert!(line[14].fen.starts_with("r1Q1k2r/"));
        // Partie depuis une FEN : la position de départ est renvoyée telle quelle.
        let (start, line) = decode_line(Some("8/8/8/8/8/5k2/4p3/4K3 w - - 0 1"), &[]).unwrap();
        assert_eq!(start, "8/8/8/8/8/5k2/4p3/4K3 w - - 0 1");
        assert!(line.is_empty());
    }

    #[test]
    fn partie_complete_avec_tags_commentaires_nag_variantes() {
        let pgn = br#"[Event "Tata Steel Masters"]
[Site "Wijk aan Zee NED"]
[Date "2024.01.20"]
[Round "7.3"]
[White "Carlsen, Magnus"]
[Black "Giri, Anish"]
[Result "1/2-1/2"]
[WhiteElo "2830"]
[BlackElo "2749"]
[ECO "C65"]

1. e4 {<b>HTML</b> dans un commentaire} e5 $1 2. Nf3 (2. Bc4 Nf6 (2... Bc5) 3. d3) 2... Nc6!? 3. Bb5 Nf6 4. O-O 1/2-1/2
"#;
        let games = parse_all(pgn).unwrap();
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.white, "Carlsen, Magnus");
        assert_eq!(g.black, "Giri, Anish");
        assert_eq!(g.event, "Tata Steel Masters");
        assert_eq!(g.site, "Wijk aan Zee NED");
        assert_eq!(g.date, 20240120);
        assert_eq!(g.round, (7, 3));
        assert_eq!(g.result, GameResult::Draw);
        assert_eq!((g.white_elo, g.black_elo), (2830, 2749));
        assert_eq!(fields::format_eco(g.eco), "C65");
        assert_eq!(g.error, None);
        assert_eq!(sans(g), ["e4", "e5", "Nf3", "Nc6", "Bb5", "Nf6", "O-O"]);
    }

    #[test]
    fn resultat_absent_pris_dans_le_texte_des_coups() {
        let games = parse_all(b"[White \"A\"]\n\n1. f3 e5 2. g4 Qh4# 0-1\n").unwrap();
        assert_eq!(games[0].result, GameResult::BlackWins);
        assert_eq!(sans(&games[0]).last().unwrap(), "Qh4#");
    }

    #[test]
    fn coup_illegal_partie_tronquee_et_suite_du_fichier_lue() {
        let pgn = b"[White \"X\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Ke3 Nc6 3. Nf3 1-0\n\n\
                    [White \"Y\"]\n[Result \"0-1\"]\n\n1. d4 d5 0-1\n";
        let games = parse_all(pgn).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(sans(&games[0]), ["e4", "e5"]);
        assert!(games[0].error.as_deref().unwrap().contains("Ke3"));
        assert_eq!(games[0].result, GameResult::WhiteWins);
        assert_eq!(games[1].white, "Y");
        assert_eq!(sans(&games[1]), ["d4", "d5"]);
        assert_eq!(games[1].error, None);
    }

    #[test]
    fn partie_vide_et_partie_sans_tags() {
        let pgn = b"[Event \"Vide\"]\n[Result \"*\"]\n\n*\n\n1. e4 c5 *\n";
        let games = parse_all(pgn).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].event, "Vide");
        assert!(games[0].moves.is_empty());
        assert_eq!(games[0].result, GameResult::Unknown);
        assert_eq!(games[1].white, "");
        assert_eq!(sans(&games[1]), ["e4", "c5"]);
    }

    #[test]
    fn noms_en_latin1_et_bom_utf8() {
        let pgn = b"\xef\xbb\xbf[White \"M\xfcller, J\xfcrgen\"]\n[Black \"Ren\xe9\"]\n\n1. e4 *\n";
        let games = parse_all(pgn).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].white, "Müller, Jürgen");
        assert_eq!(games[0].black, "René");
    }

    #[test]
    fn position_de_depart_fen() {
        let pgn = br#"[White "Etude"]
[SetUp "1"]
[FEN "8/8/8/8/8/5k2/4p3/4K3 w - - 0 1"]

1. Kd2 Kf2 2. Kc2 e1=Q 0-1
"#;
        let g = &parse_all(pgn).unwrap()[0];
        assert!(g.fen.is_some());
        assert_eq!(sans(g), ["Kd2", "Kf2", "Kc2", "e1=Q"]);
        assert_eq!(g.error, None);
    }

    #[test]
    fn fen_invalide_ne_bloque_pas() {
        let pgn = b"[FEN \"n'importe quoi\"]\n[Result \"1-0\"]\n\n1. e4 1-0\n\n[White \"Z\"]\n\n1. c4 *\n";
        let games = parse_all(pgn).unwrap();
        assert_eq!(games.len(), 2);
        assert!(games[0].moves.is_empty());
        assert!(games[0].error.as_deref().unwrap().starts_with("FEN invalide"));
        assert_eq!(games[0].fen, None);
        assert_eq!(sans(&games[1]), ["c4"]);
    }
}
