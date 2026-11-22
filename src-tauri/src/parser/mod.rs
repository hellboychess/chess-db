//! Parser PGN en streaming, basé sur `pgn-reader`.
//!
//! Pour chaque partie : tags, rejeu de la ligne principale avec `shakmaty`
//! (validation des coups + encodage 1 octet/coup), et flux d'annotations
//! ([`annot`]) qui conserve variantes, commentaires et NAG dans l'ordre du PGN.
//!
//! Robustesse : un coup illégal ou une FEN invalide n'interrompt pas l'import.
//! Dans la ligne principale, la partie est conservée jusqu'au dernier coup valide
//! et marquée en erreur ; dans une variante, seule la fin de la variante est
//! abandonnée (signalé à part, sans marquer la partie).

pub mod annot;
pub mod fields;
pub mod movecode;
pub mod tree;
pub mod write;

use std::io::{self, Read};
use std::ops::ControlFlow;

use pgn_reader::{Nag, Outcome, RawComment, RawTag, Reader, SanPlus, Skip, Visitor};
use serde::Serialize;
use shakmaty::uci::UciMove;
use shakmaty::san::San;
use shakmaty::{CastlingMode, Chess, EnPassantMode, KnownOutcome, Position, Color, fen::Fen};

use annot::AnnotWriter;
use movecode::NULL_MOVE;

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
    /// Tags autres que ceux stockés dans l'index, dans l'ordre du PGN.
    pub tags: Vec<(String, String)>,
    /// Variantes, commentaires et NAG (voir [`annot`]) ; vide si aucun.
    pub annotations: Vec<u8>,
    /// Première anomalie de la ligne principale (coup illégal, FEN invalide…).
    pub error: Option<String>,
    /// Première variante abandonnée sur un coup illégal (la partie reste valide).
    pub variation_error: Option<String>,
}

/// Tags repris dans l'index ou recalculés : non conservés dans [`ParsedGame::tags`].
const INDEXED_TAGS: &[&[u8]] = &[
    b"Event", b"Site", b"Date", b"Round", b"White", b"Black", b"Result",
    b"ECO", b"WhiteElo", b"BlackElo", b"FEN", b"SetUp", b"PlyCount",
];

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

/// Une ligne en cours de lecture : la ligne principale (niveau 0) ou une variante.
struct Frame {
    pos: Chess,
    /// Position avant le dernier coup : point de départ d'une variante ouverte ici.
    prev: Option<Chess>,
    /// Coups ignorés jusqu'à la fin de la ligne (coup illégal, ligne non rattachable).
    skipping: bool,
    /// `VAR_START` a été écrit : il faudra écrire le `VAR_END` correspondant.
    emitted: bool,
}

pub struct MoveState {
    game: ParsedGame,
    frames: Vec<Frame>,
    /// Ligne principale arrêtée sur une anomalie.
    stopped: bool,
    writer: AnnotWriter,
    /// Morceaux d'un commentaire plus long que le tampon du lecteur.
    comment_buf: Vec<u8>,
    movetext_outcome: GameResult,
}

impl MoveState {
    /// Le texte à cet endroit se rapporte à des coups non conservés.
    fn dropping(&self) -> bool {
        let f = self.frames.last().expect("au moins la ligne principale");
        f.skipping || (self.frames.len() == 1 && self.stopped)
    }
}

/// Joue un coup SAN (ou le coup nul) : code à stocker et nouvelle position.
fn play_san(pos: &Chess, san_plus: &SanPlus) -> Result<(u8, Chess), String> {
    if san_plus.san == San::Null {
        return movecode::play_null(pos)
            .map(|p| (NULL_MOVE, p))
            .ok_or_else(|| crate::msg!("backend.pgn.nullInCheck").to_owned());
    }
    let mv = san_plus.san.to_move(pos).map_err(|e| e.to_string())?;
    let code = movecode::encode_move(pos, &mv);
    let mut next = pos.clone();
    next.play_unchecked(mv);
    Ok((code, next))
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
                        g.error.get_or_insert(crate::msg!("backend.pgn.badFen", fen = &fen, error = e));
                        t.skip_moves = true;
                    }
                }
            }
            _ if INDEXED_TAGS.contains(&name) => {}
            _ => {
                let value = decode_text(&value.decode());
                if !matches!(value.as_str(), "" | "?" | "-") {
                    g.tags.push((String::from_utf8_lossy(name).into_owned(), value));
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, t: TagState) -> ControlFlow<ParsedGame, MoveState> {
        ControlFlow::Continue(MoveState {
            frames: vec![Frame { pos: t.start.unwrap_or_default(), prev: None, skipping: false, emitted: false }],
            game: t.game,
            stopped: t.skip_moves,
            writer: AnnotWriter::default(),
            comment_buf: Vec::new(),
            movetext_outcome: GameResult::Unknown,
        })
    }

    fn san(&mut self, m: &mut MoveState, san_plus: SanPlus) -> ControlFlow<ParsedGame> {
        if m.frames.len() == 1 {
            if m.stopped {
                return ControlFlow::Continue(());
            }
            if m.game.moves.len() >= MAX_PLIES {
                m.game.error.get_or_insert(crate::msg!("backend.pgn.gameTruncated").into());
                m.stopped = true;
                return ControlFlow::Continue(());
            }
            let f = &mut m.frames[0];
            match play_san(&f.pos, &san_plus) {
                Ok((code, next)) => {
                    m.game.moves.push(code);
                    f.prev = Some(std::mem::replace(&mut f.pos, next));
                    m.writer.main_move();
                }
                Err(e) => {
                    let ply = m.game.moves.len() + 1;
                    m.game.error.get_or_insert(crate::msg!("backend.pgn.moveRefused", san = san_plus.to_string(), ply = ply, error = e));
                    m.stopped = true;
                }
            }
        } else {
            let f = m.frames.last_mut().expect("variante ouverte");
            if f.skipping {
                return ControlFlow::Continue(());
            }
            match play_san(&f.pos, &san_plus) {
                Ok((code, next)) => {
                    f.prev = Some(std::mem::replace(&mut f.pos, next));
                    m.writer.var_move(code);
                }
                Err(e) => {
                    f.skipping = true;
                    m.game.variation_error.get_or_insert(crate::msg!("backend.pgn.variationAborted", san = san_plus.to_string(), error = e));
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn nag(&mut self, m: &mut MoveState, nag: Nag) -> ControlFlow<ParsedGame> {
        if !m.dropping() {
            m.writer.nag(nag.0);
        }
        ControlFlow::Continue(())
    }

    fn partial_comment(&mut self, m: &mut MoveState, comment: RawComment<'_>) -> ControlFlow<ParsedGame> {
        m.comment_buf.extend_from_slice(comment.as_bytes());
        ControlFlow::Continue(())
    }

    fn comment(&mut self, m: &mut MoveState, comment: RawComment<'_>) -> ControlFlow<ParsedGame> {
        m.comment_buf.extend_from_slice(comment.as_bytes());
        let bytes = std::mem::take(&mut m.comment_buf);
        if !m.dropping() {
            let text = decode_text(&bytes);
            if !text.is_empty() {
                m.writer.comment(&text);
            }
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, m: &mut MoveState) -> ControlFlow<ParsedGame, Skip> {
        let dropping = m.dropping();
        let parent = m.frames.last().expect("au moins la ligne principale");
        // Une variante remplace le dernier coup joué : elle part de la position d'avant.
        let frame = match (&parent.prev, dropping) {
            (Some(prev), false) => {
                m.writer.var_start();
                Frame { pos: prev.clone(), prev: None, skipping: false, emitted: true }
            }
            _ => Frame { pos: parent.pos.clone(), prev: None, skipping: true, emitted: false },
        };
        m.frames.push(frame);
        ControlFlow::Continue(Skip(false))
    }

    fn end_variation(&mut self, m: &mut MoveState) -> ControlFlow<ParsedGame> {
        // Une `)` sans `(` correspondante est ignorée.
        if m.frames.len() > 1 && m.frames.pop().is_some_and(|f| f.emitted) {
            m.writer.var_end();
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

    fn end_game(&mut self, mut m: MoveState) -> ParsedGame {
        // Variantes non refermées en fin de partie : le flux reste équilibré.
        while m.frames.len() > 1 {
            if m.frames.pop().is_some_and(|f| f.emitted) {
                m.writer.var_end();
            }
        }
        let mut game = m.game;
        game.annotations = m.writer.finish();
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

/// Joue un coup encodé sur `pos` : SAN (`--` pour le coup nul) et UCI (`0000`).
/// `None` si le code ne correspond à aucun coup légal.
pub fn play_code(pos: &mut Chess, code: u8) -> Option<(String, String)> {
    if code == NULL_MOVE {
        *pos = movecode::play_null(pos)?;
        return Some(("--".to_owned(), "0000".to_owned()));
    }
    let mv = movecode::decode_move(pos, code)?;
    let uci = UciMove::from_move(mv, CastlingMode::Standard).to_string();
    let san = SanPlus::from_move_and_play_unchecked(pos, mv).to_string();
    Some((san, uci))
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
        let (san, uci) = play_code(&mut pos, code)
            .ok_or_else(|| crate::msg!("backend.pgn.badCodeAt", ply = i + 1))?;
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
        let (san, _) = play_code(&mut pos, code)
            .ok_or_else(|| crate::msg!("backend.pgn.badCodeAt", ply = i + 1))?;
        out.push(san);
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

    /// Réécrit une partie lue (texte des coups seul) puis la relit.
    fn rewrite(g: &ParsedGame) -> String {
        let start = g.fen.as_deref().map(|f| position_from_fen(f).unwrap()).unwrap_or_default();
        write::movetext(start, &g.moves, &g.annotations, g.result.as_str()).unwrap()
    }

    #[test]
    fn variantes_commentaires_nag_conserves_et_reecrits() {
        let pgn = br#"[White "Carlsen, Magnus"]
[Black "Giri, Anish"]
[Result "1/2-1/2"]
[Annotator "Giri, Anish"]
[PlyCount "7"]
[WhiteTitle "?"]

1. e4 {<b>HTML</b> dans un commentaire} e5 $1 2. Nf3 (2. Bc4 Nf6 (2... Bc5) 3. d3) 2... Nc6!? 3. Bb5 Nf6 4. O-O 1/2-1/2
"#;
        let g = &parse_all(pgn).unwrap()[0];
        assert_eq!(g.error, None);
        assert_eq!(g.variation_error, None);
        // PlyCount est recalculé, « ? » est une valeur absente.
        assert_eq!(g.tags, [("Annotator".to_owned(), "Giri, Anish".to_owned())]);
        let toks: Vec<_> = annot::tokens(&g.annotations).collect::<Result<_, _>>().unwrap();
        use annot::Token::*;
        assert!(matches!(
            toks[..],
            [Main(1), Comment("<b>HTML</b> dans un commentaire"), Main(1), Nag(1), Main(1), VarStart, Move(_), Move(_),
             VarStart, Move(_), VarEnd, Move(_), VarEnd, Main(1), Nag(5)]
        ));
        let text = rewrite(g);
        assert_eq!(
            text.replace('\n', " "),
            "1. e4 {<b>HTML</b> dans un commentaire} 1... e5 $1 2. Nf3 (2. Bc4 Nf6 (2... Bc5) 3. d3) \
             2... Nc6 $5 3. Bb5 Nf6 4. O-O 1/2-1/2"
        );
        assert!(text.lines().all(|l| l.len() <= 80));
        // Relecture : même partie.
        let again = format!(
            "[White \"Carlsen, Magnus\"]\n[Black \"Giri, Anish\"]\n[Result \"1/2-1/2\"]\n\
             [Annotator \"Giri, Anish\"]\n\n{text}\n"
        );
        assert_eq!(&parse_all(again.as_bytes()).unwrap()[0], g);
    }

    #[test]
    fn variante_illegale_abandonnee_sans_marquer_la_partie() {
        let g = &parse_all(b"1. e4 e5 (1... d5 2. Ke3 {perdu} 2... dxe4) 2. Nf3 {suite} *").unwrap()[0];
        assert_eq!(g.error, None);
        assert!(g.variation_error.as_deref().unwrap().contains("Ke3"));
        assert_eq!(sans(g), ["e4", "e5", "Nf3"]);
        assert_eq!(rewrite(g), "1. e4 e5 (1... d5) 2. Nf3 {suite} *");
    }

    #[test]
    fn coup_nul_dans_la_ligne_et_les_variantes() {
        let g = &parse_all(b"1. e4 -- 2. d4 (2. Nf3 -- 3. d4) 2... Z0 3. c4 *").unwrap()[0];
        assert_eq!(g.error, None);
        assert_eq!(sans(g), ["e4", "--", "d4", "--", "c4"]);
        assert_eq!(g.moves[1], NULL_MOVE);
        assert_eq!(rewrite(g), "1. e4 -- 2. d4 (2. Nf3 -- 3. d4) 2... -- 3. c4 *");
        // Coup nul en échec : refusé.
        let g = &parse_all(b"1. e4 f5 2. Qh5+ -- *").unwrap()[0];
        assert!(g.error.as_deref().unwrap().contains("backend.pgn.nullInCheck"));
    }

    #[test]
    fn commentaire_long_en_plusieurs_morceaux() {
        let long = "x".repeat(20_000);
        let g = &parse_all(format!("1. e4 {{{long}}} e5 *").as_bytes()).unwrap()[0];
        let toks: Vec<_> = annot::tokens(&g.annotations).collect::<Result<_, _>>().unwrap();
        assert_eq!(toks, [annot::Token::Main(1), annot::Token::Comment(&long)]);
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
        assert!(crate::i18n::is_msg(games[0].error.as_deref().unwrap(), "backend.pgn.badFen"));
        assert_eq!(games[0].fen, None);
        assert_eq!(sans(&games[1]), ["c4"]);
    }
}
