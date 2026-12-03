//! Commentaires d'une partie par l'IA (phase 1.3) : ce qu'on envoie au modèle (texte de la
//! partie et de son analyse, consignes, schéma de la réponse) et la lecture de sa réponse.
//! `apply` écrit la réponse validée dans la partie (règle L1 : rien n'est jamais retiré ni remplacé).
//!
//! Conventions, énoncées ici une fois et reprises dans chaque consigne (`prompts/`) :
//! - ply : index dans la ligne principale. 0 = position de départ (jamais une cible de
//!   commentaire : l'introduction a son champ `intro`), 1 = premier coup de la partie (le
//!   premier coup des Blancs depuis la position initiale). Même index que `Review.positions`
//!   (`positions[i]` = position après le ply i).
//! - Le nœud de la ligne principale du ply i s'obtient en suivant i fois `children[0]` depuis le nœud 0.
//! - Évaluation : celle du moteur APRÈS le coup, du point de vue des Blancs (comme `PositionReview`),
//!   en pions avec signe et deux décimales : `+0.35`, `-1.20`, `0.00` ; mat `#3` (les Blancs matent en
//!   3) ou `#-2` (les Noirs matent en 2) ; fin de partie : « mat » / « nulle » dans la langue. Au-delà
//!   de `review.positions`, pas d'évaluation.
//! - SAN de la charge utile : lettres anglaises (K Q R B N), numérotées : `12.Nf3`, `12...Nf6`. Dans
//!   une ligne (variante, ligne du moteur), le numéro précède chaque coup blanc et le premier coup :
//!   `12...Nf6 13.d4 d5`.
//! - Citations dans la prose du modèle : SAN numéroté avec les lettres de la langue de l'interface
//!   (fr : R D T F C, `23.Cf5`, `23...Dxd4` ; en et tr : lettres anglaises, comme
//!   `review::judgment_comment`).
//! - `variation` : SAN anglais sans numéros, à partir de la position AVANT le ply commenté (une
//!   alternative au coup joué, comme une variante PGN ; son premier coup diffère du coup joué).

use std::fmt::Write as _;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode};

use crate::i18n::Lang;
use crate::parser::fields;
use crate::parser::tree::MoveNode;
use crate::print::book::clean_all;
use crate::review::{Judgment, PositionReview, Review};
use crate::storage::openings::{hash, table};
use crate::storage::Game;

/// Nombre maximal de commentaires demandés au modèle (les consignes disent le même nombre).
pub const MAX_COMMENTS: usize = 15;
/// Longueur maximale du texte d'un commentaire, en caractères.
pub const MAX_TEXT_CHARS: usize = 400;
/// Longueur maximale de l'introduction (2 à 5 phrases), en caractères.
pub const MAX_INTRO_CHARS: usize = 600;
/// Longueur maximale d'une variante du modèle, en demi-coups.
pub const MAX_VARIATION_PLIES: usize = 10;
/// Nombre maximal de diagrammes demandés dans une réponse.
pub const MAX_DIAGRAMS: usize = 3;
/// Nombre maximal de moments clés dans la charge utile.
pub const KEY_MOMENTS_MAX: usize = 8;
/// Écart minimal, en demi-coups, entre deux moments clés choisis par leur amplitude.
pub const KEY_MOMENT_GAP: usize = 4;
/// Longueur maximale, en demi-coups, d'une ligne du moteur ou d'une variante existante dans la charge utile.
pub const PV_MAX_PLIES: usize = 8;
/// Variation minimale de chances de gain (valeur absolue) pour qu'un coup soit un moment clé.
pub const SWING_MIN: f64 = 0.1;
/// Caractères par jeton pour `estimate_tokens` : voir cette fonction.
pub const CHARS_PER_TOKEN: f64 = 3.0;

// Consignes : `prompts/comments_<langue>.{system,instructions}.txt`. Le français est la référence ;
// l'anglais et le turc en sont des traductions. Le turc n'a PAS été relu par un locuteur natif.
// Les nombres (limites) y sont écrits en toutes lettres chiffrées, les mêmes que les constantes
// ci-dessus : un test le vérifie. Aucun texte de partie dans la consigne système (C0011).
const SYSTEM_FR: &str = include_str!("prompts/comments_fr.system.txt");
const SYSTEM_EN: &str = include_str!("prompts/comments_en.system.txt");
const SYSTEM_TR: &str = include_str!("prompts/comments_tr.system.txt");
const INSTRUCTIONS_FR: &str = include_str!("prompts/comments_fr.instructions.txt");
const INSTRUCTIONS_EN: &str = include_str!("prompts/comments_en.instructions.txt");
const INSTRUCTIONS_TR: &str = include_str!("prompts/comments_tr.instructions.txt");

/// Consigne système et consigne d'usage dans la langue `lang`. L'appelant envoie en message
/// utilisateur `instructions + "\n\n" + payload(..)`.
pub fn prompts(lang: Lang) -> (&'static str, String) {
    match lang {
        Lang::Fr => (SYSTEM_FR, INSTRUCTIONS_FR.to_owned()),
        Lang::En => (SYSTEM_EN, INSTRUCTIONS_EN.to_owned()),
        Lang::Tr => (SYSTEM_TR, INSTRUCTIONS_TR.to_owned()),
    }
}

/// Jetons estimés (entrée, sortie maximale) d'une requête. L'entrée est le nombre de caractères
/// de la consigne système et du message utilisateur divisé par [`CHARS_PER_TOKEN`], arrondi
/// au-dessus ; la sortie maximale est `max_tokens`. 3,0 caractères par jeton est un rapport
/// prudent et non mesuré (le SAN et les évaluations se découpent en petits jetons) : aucun appel
/// réel dans cette tâche. La tâche d'étalonnage le recalcule d'après les `input_tokens` de vraies
/// réponses ; la sortie attendue par niveau de raisonnement est aussi la sienne.
pub fn estimate_tokens(system: &str, user: &str, max_tokens: u32) -> (u32, u32) {
    let chars = (system.chars().count() + user.chars().count()) as f64;
    ((chars / CHARS_PER_TOKEN).ceil() as u32, max_tokens)
}

// --- Théorie connue ---

fn position_of(fen: &str) -> Option<Chess> {
    Fen::from_ascii(fen.as_bytes()).ok()?.into_position(CastlingMode::Standard).ok()
}

/// Nœuds de la ligne principale : `[0, nœud du ply 1, nœud du ply 2, …]`.
fn main_line(game: &Game) -> Vec<usize> {
    let mut out = vec![0];
    let mut at = 0;
    while let Some(&next) = game.nodes[at].children.first() {
        at = next as usize;
        out.push(at);
    }
    out
}

/// Préfixe de théorie : dernier ply du préfixe contigu dont la position se trouve n'importe où
/// sur une ligne de la table des ouvertures (fin de ligne ou demi-coup intermédiaire), et la
/// ligne de la table la plus profonde (`lookup`) de ce préfixe.
fn theory(game: &Game, main: &[usize]) -> (usize, Option<u16>) {
    if game.fen.is_some() {
        return (0, None);
    }
    let t = table();
    let (mut k, mut id) = (0, None);
    for (ply, &n) in main.iter().enumerate().skip(1) {
        let Some(pos) = position_of(&game.nodes[n].fen) else { break };
        let h = hash(&pos);
        if !t.in_theory(h) {
            break;
        }
        k = ply;
        if let Some(found) = t.lookup(h) {
            id = Some(found);
        }
    }
    (k, id)
}

/// Nombre de demi-coups de théorie connue au début de la partie : le dernier ply du préfixe
/// contigu dont les positions sont toutes sur une ligne de la table des ouvertures, à sa fin ou
/// à un demi-coup intermédiaire (une sortie de la table
/// puis un retour ne comptent pas). 0 pour une partie qui part d'une position FEN. Ce n'est pas
/// `recognize` (dernière position reconnue n'importe où). Les positions sont comparées sans
/// compteurs de coups, comme `openings::hash` : une transposition compte.
pub fn known_theory_plies(game: &Game) -> usize {
    theory(game, &main_line(game)).0
}

// --- Libellés de la charge utile ---

struct Labels {
    game: &'static str,
    moves: &'static str,
    key_moments: &'static str,
    white: &'static str,
    black: &'static str,
    event: &'static str,
    site: &'static str,
    date: &'static str,
    round: &'static str,
    result: &'static str,
    opening: &'static str,
    theory: &'static str,
    accuracy: &'static str,
    intro: &'static str,
    none: &'static str,
    theory_flag: &'static str,
    best: &'static str,
    variation: &'static str,
    engine_line: &'static str,
    checkmate: &'static str,
    draw: &'static str,
}

fn labels(lang: Lang) -> Labels {
    match lang {
        Lang::Fr => Labels {
            game: "Partie",
            moves: "Coups",
            key_moments: "Moments clés",
            white: "Blancs",
            black: "Noirs",
            event: "Tournoi",
            site: "Lieu",
            date: "Date",
            round: "Ronde",
            result: "Résultat",
            opening: "Ouverture",
            theory: "Théorie connue",
            accuracy: "Précision du moteur",
            intro: "Introduction existante",
            none: "aucune",
            theory_flag: "théorie",
            best: "meilleur",
            variation: "variante",
            engine_line: "ligne du moteur",
            checkmate: "mat",
            draw: "nulle",
        },
        Lang::En => Labels {
            game: "Game",
            moves: "Moves",
            key_moments: "Key moments",
            white: "White",
            black: "Black",
            event: "Event",
            site: "Site",
            date: "Date",
            round: "Round",
            result: "Result",
            opening: "Opening",
            theory: "Known theory",
            accuracy: "Engine accuracy",
            intro: "Existing introduction",
            none: "none",
            theory_flag: "theory",
            best: "best",
            variation: "variation",
            engine_line: "engine line",
            checkmate: "checkmate",
            draw: "draw",
        },
        Lang::Tr => Labels {
            game: "Oyun",
            moves: "Hamleler",
            key_moments: "Kritik anlar",
            white: "Beyaz",
            black: "Siyah",
            event: "Turnuva",
            site: "Yer",
            date: "Tarih",
            round: "Tur",
            result: "Sonuç",
            opening: "Açılış",
            theory: "Bilinen teori",
            accuracy: "Motor doğruluğu",
            intro: "Mevcut giriş",
            none: "yok",
            theory_flag: "teori",
            best: "en iyi",
            variation: "varyant",
            engine_line: "motor hattı",
            checkmate: "mat",
            draw: "berabere",
        },
    }
}

/// « demi-coups 1 à 6 (jusqu'à 3...f5) ».
fn theory_text(lang: Lang, k: usize, last: &str) -> String {
    match lang {
        Lang::Fr => format!("demi-coups 1 à {k} (jusqu'à {last})"),
        Lang::En => format!("plies 1-{k} (up to {last})"),
        Lang::Tr => format!("yarım hamle 1-{k} ({last} dahil)"),
    }
}

// --- Texte des coups et des évaluations ---

/// Coup du nœud avec son numéro : `12.Nf3`, `12...Nf6`.
fn numbered(node: &MoveNode) -> String {
    numbered_san(node.number, node.white, &node.san)
}

fn numbered_san(number: u32, white: bool, san: &str) -> String {
    if white { format!("{number}.{san}") } else { format!("{number}...{san}") }
}

/// Ligne de coups : le numéro précède chaque coup blanc et le premier coup (`12...Nf6 13.d4 d5`).
fn line_text<'a>(number: u32, white: bool, sans: impl Iterator<Item = &'a str>) -> String {
    let (mut number, mut white, mut first) = (number, white, true);
    let mut out = String::new();
    for san in sans {
        if !out.is_empty() {
            out.push(' ');
        }
        if white || first {
            out.push_str(&numbered_san(number, white, san));
        } else {
            out.push_str(san);
        }
        if !white {
            number += 1;
        }
        white = !white;
        first = false;
    }
    out
}

/// Évaluation après le coup, point de vue des Blancs : `+0.35`, `-1.20`, `0.00`, `#3`, `#-2`, ou le mot de fin de partie.
fn eval_text(p: &PositionReview, l: &Labels) -> String {
    if let Some(m) = p.mate {
        format!("#{m}")
    } else if let Some(cp) = p.cp {
        let (sign, abs) = if cp < 0 { ("-", -cp) } else if cp > 0 { ("+", cp) } else { ("", 0) };
        format!("{sign}{}.{:02}", abs / 100, abs % 100)
    } else if p.end == Some("mat") {
        l.checkmate.to_owned()
    } else {
        l.draw.to_owned()
    }
}

/// Glyphe d'un NAG : ceux de la consigne, sinon `$n`.
fn glyph(nag: u8) -> String {
    match nag {
        1 => "!",
        2 => "?",
        3 => "!!",
        4 => "??",
        5 => "!?",
        6 => "?!",
        10 => "=",
        13 => "∞",
        14 => "+=",
        15 => "=+",
        16 => "+/-",
        17 => "-/+",
        18 => "+-",
        19 => "-+",
        n => return format!("${n}"),
    }
    .to_owned()
}

/// Un champ d'en-tête est connu s'il contient autre chose que `?`, `.`, `-` et des espaces.
fn known(s: &str) -> bool {
    s.chars().any(|c| !matches!(c, '?' | '.' | '-') && !c.is_whitespace())
}

fn player(name: &str, elo: u16) -> String {
    if elo > 0 { format!("{name} ({elo})") } else { name.to_owned() }
}

/// Commentaires du nœud (avant puis après), nettoyés : texte, et `[#]` présent.
fn cleaned(node: &MoveNode) -> (String, bool) {
    let all: Vec<String> = node.comments_before.iter().chain(&node.comments_after).cloned().collect();
    clean_all(&all)
}

// --- Charge utile ---

/// Texte de la partie et de son analyse pour le modèle : en-tête, un ligne par demi-coup (coup
/// numéroté, évaluation, notes), moments clés. Texte brut, sans `[%…]`. Conventions : en tête du module.
pub fn payload(game: &Game, review: &Review, lang: Lang) -> String {
    let l = labels(lang);
    let main = main_line(game);
    let (theory_k, theory_id) = theory(game, &main);
    let h = &game.header;
    let mut out = String::new();

    let _ = writeln!(out, "== {} ==", l.game);
    let _ = writeln!(out, "{} : {}", l.white, player(&h.white, h.white_elo));
    let _ = writeln!(out, "{} : {}", l.black, player(&h.black, h.black_elo));
    for (label, value) in [(l.event, &h.event), (l.site, &h.site), (l.date, &h.date), (l.round, &h.round), (l.result, &h.result)] {
        if known(value) {
            let _ = writeln!(out, "{label} : {value}");
        }
    }
    let line = theory_id.and_then(|id| table().get(id));
    let eco = if known(&h.eco) { h.eco.clone() } else { line.map(|o| fields::format_eco(o.eco)).unwrap_or_default() };
    let english = if h.opening.is_empty() { line.map(|o| o.name.clone()).unwrap_or_default() } else { h.opening.clone() };
    let name = table().names(lang).and_then(|m| m.get(&english)).cloned().unwrap_or(english);
    let opening = format!("{} {}", if known(&eco) { eco.as_str() } else { "" }, name).trim().to_owned();
    if !opening.is_empty() {
        let _ = writeln!(out, "{} : {opening}", l.opening);
    }
    let theory_value = if theory_k == 0 {
        l.none.to_owned()
    } else {
        theory_text(lang, theory_k, &numbered(&game.nodes[main[theory_k]]))
    };
    let _ = writeln!(out, "{} : {theory_value}", l.theory);
    let accuracy: Vec<String> = [(l.white, review.white.accuracy), (l.black, review.black.accuracy)]
        .into_iter()
        .filter_map(|(who, a)| a.map(|a| format!("{who} {a:.0}")))
        .collect();
    if !accuracy.is_empty() {
        let _ = writeln!(out, "{} : {}", l.accuracy, accuracy.join(", "));
    }
    let (intro, _) = cleaned(&game.nodes[0]);
    if !intro.is_empty() {
        let _ = writeln!(out, "{} : \"{intro}\"", l.intro);
    }

    let _ = writeln!(out, "\n== {} ==", l.moves);
    for (ply, &n) in main.iter().enumerate().skip(1) {
        let node = &game.nodes[n];
        let _ = write!(out, "{ply} {}", numbered(node));
        let here = review.positions.get(ply);
        if let Some(p) = here {
            let _ = write!(out, " {}", eval_text(p, &l));
        }
        let mut notes: Vec<String> = Vec::new();
        if ply <= theory_k {
            notes.push(l.theory_flag.to_owned());
        }
        if let Some(j) = here.and_then(|p| p.judgment) {
            notes.push(j.word(lang).to_owned());
        }
        if let Some(best) = review.positions.get(ply - 1).and_then(|p| p.best.as_ref())
            && best.uci != node.uci
        {
            notes.push(format!("{} {}", l.best, numbered_san(node.number, node.white, &best.san)));
        }
        if !node.nags.is_empty() {
            notes.push(node.nags.iter().map(|&g| glyph(g)).collect::<Vec<_>>().join(" "));
        }
        let (comment, diagram) = cleaned(node);
        if diagram {
            notes.push("[#]".to_owned());
        }
        if !comment.is_empty() {
            notes.push(format!("\"{comment}\""));
        }
        for &v in game.nodes[main[ply - 1]].children.iter().skip(1) {
            notes.push(format!("{} {}", l.variation, variation_text(game, v as usize)));
        }
        for note in notes {
            let _ = write!(out, " | {note}");
        }
        out.push('\n');
    }

    let moments = key_moments(&main, review, theory_k);
    if !moments.is_empty() {
        let _ = writeln!(out, "\n== {} ==", l.key_moments);
        for ply in moments {
            let node = &game.nodes[main[ply]];
            let _ = write!(out, "{ply} {}: {} -> {}", numbered(node), eval_text(&review.positions[ply - 1], &l), eval_text(&review.positions[ply], &l));
            let best = &review.positions[ply].line;
            if !best.is_empty() {
                let _ = write!(out, "; {} {}", l.engine_line, line_text(node.number, node.white, best.iter().take(PV_MAX_PLIES).map(|m| m.san.as_str())));
            }
            out.push('\n');
        }
    }
    out
}

/// Variante existante qui commence au nœud `start` : suite du premier enfant, `PV_MAX_PLIES` demi-coups au plus.
fn variation_text(game: &Game, start: usize) -> String {
    let first = &game.nodes[start];
    let mut sans = Vec::new();
    let mut at = Some(start);
    while let Some(i) = at.filter(|_| sans.len() < PV_MAX_PLIES) {
        sans.push(game.nodes[i].san.as_str());
        at = game.nodes[i].children.first().map(|&c| c as usize);
    }
    line_text(first.number, first.white, sans.into_iter())
}

/// Plies des moments clés, en ordre croissant : chaque erreur ou gaffe du moteur (les 8 plus fortes
/// variations de chances s'il y en a plus), puis les plus fortes variations de chances d'au
/// moins `SWING_MIN`, chacune à `KEY_MOMENT_GAP` demi-coups ou plus des choisis, jusqu'à
/// `KEY_MOMENTS_MAX`. À variation égale, le ply le plus bas passe d'abord. Hors théorie.
/// (Même idée que `print/diagrams.rs`, dont `choose` est désactivée : non réactivée ici.)
fn key_moments(main: &[usize], review: &Review, theory_k: usize) -> Vec<usize> {
    let n = review.positions.len().min(main.len());
    let swing = |i: usize| (review.positions[i].chances - review.positions[i - 1].chances).abs();
    let by_swing = |a: &usize, b: &usize| swing(*b).total_cmp(&swing(*a)).then(a.cmp(b));
    let candidates: Vec<usize> = (theory_k + 1..n).collect();
    let mut chosen: Vec<usize> =
        candidates.iter().copied().filter(|&i| matches!(review.positions[i].judgment, Some(Judgment::Mistake | Judgment::Blunder))).collect();
    chosen.sort_by(by_swing);
    chosen.truncate(KEY_MOMENTS_MAX);
    let mut rest: Vec<usize> = candidates.into_iter().filter(|&i| !chosen.contains(&i) && swing(i) >= SWING_MIN).collect();
    rest.sort_by(by_swing);
    for i in rest {
        if chosen.len() >= KEY_MOMENTS_MAX {
            break;
        }
        if chosen.iter().all(|&c| c.abs_diff(i) >= KEY_MOMENT_GAP) {
            chosen.push(i);
        }
    }
    chosen.sort_unstable();
    chosen
}

// --- Schéma de la réponse ---

/// Schéma JSON de la réponse. Portable (R1.3-007) : l'API brute d'Anthropic refuse `maxLength`,
/// `maxItems` et `minimum` (400) ; les plafonds sont donc écrits dans les `description`. Chaque objet a
/// `additionalProperties: false` et toutes ses propriétés dans `required`.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "intro": {
                "type": "string",
                "description": format!("Introduction of the game, 2 to 5 sentences, at most {MAX_INTRO_CHARS} characters. Empty string if none.")
            },
            "comments": {
                "type": "array",
                "description": format!("The comments, at most {MAX_COMMENTS}, in increasing ply order. Empty array if none."),
                "items": {
                    "type": "object",
                    "properties": {
                        "ply": {
                            "type": "integer",
                            "description": "Ply of the commented move: 1 = first move of the game, 2 = Black's first move, 3 = White's second move, and so on."
                        },
                        "text": {
                            "type": "string",
                            "description": format!("The comment, at most {MAX_TEXT_CHARS} characters; cited moves are numbered (e.g. 23.<move>, 23...<move>), with the piece letters the instructions give.")
                        },
                        "nag_move": {
                            "type": ["integer", "null"],
                            "enum": [1, 2, 3, 4, 5, 6, null],
                            "description": "Move symbol: 1 !, 2 ?, 3 !!, 4 ??, 5 !?, 6 ?!. null if none."
                        },
                        "nag_position": {
                            "type": ["integer", "null"],
                            "enum": [10, 13, 14, 15, 16, 17, 18, 19, null],
                            "description": "Position symbol after the move: 10 =, 13 unclear, 14 +=, 15 =+, 16 +/-, 17 -/+, 18 +-, 19 -+. null if none."
                        },
                        "variation": {
                            "type": "array",
                            "items": {"type": "string"},
                            "description": format!("Alternative to the move played, from the position before it: SAN moves in English letters, no move numbers, at most {MAX_VARIATION_PLIES} plies, first move different from the move played. Empty array if none.")
                        },
                        "diagram": {
                            "type": "boolean",
                            "description": format!("true only if the position after the move deserves a diagram (at most {MAX_DIAGRAMS} in the whole reply, never on a ply already marked [#]).")
                        }
                    },
                    "required": ["ply", "text", "nag_move", "nag_position", "variation", "diagram"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["intro", "comments"],
        "additionalProperties": false
    })
}

// --- Lecture de la réponse ---

/// Réponse du modèle, lue avec indulgence : un champ absent ou `null` prend sa valeur par défaut.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AiComments {
    /// Introduction ; vide ou blanche : `None`.
    #[serde(default)]
    pub intro: Option<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub comments: Vec<AiComment>,
}

/// Un commentaire du modèle sur le ply `ply` (voir les conventions en tête du module).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AiComment {
    pub ply: usize,
    pub text: String,
    #[serde(default)]
    pub nag_move: Option<u8>,
    #[serde(default)]
    pub nag_position: Option<u8>,
    #[serde(default, deserialize_with = "or_default")]
    pub variation: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub diagram: bool,
}

/// `null` donne la valeur par défaut (un champ absent est déjà traité par `#[serde(default)]`).
fn or_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Lit la réponse JSON du modèle. Erreur : message `backend.ai.badReply`.
pub fn parse(v: &Value) -> Result<AiComments, String> {
    let mut reply: AiComments = serde_json::from_value(v.clone())
        .map_err(|e| crate::msg!("backend.ai.badReply", text = super::client::first_chars(&e.to_string(), 200)))?;
    reply.intro = reply.intro.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    Ok(reply)
}

// --- Écriture dans la partie ---

/// Ce que `apply` a écrit et ce qu'il a refusé.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// Textes écrits : l'introduction (si elle existe) et chaque commentaire retenu.
    pub written: u32,
    /// Commentaires refusés : ply hors partie, coup cité faux, texte vide, au-delà de `MAX_COMMENTS`.
    pub dropped_comments: u32,
    /// Commentaires refusés parce qu'ils portent sur la théorie connue (sauf coup jugé par le moteur).
    pub dropped_theory: u32,
    pub dropped_nags: u32,
    /// Variantes refusées (le texte du commentaire est gardé).
    pub dropped_variations: u32,
    pub diagrams: u32,
}

/// Coupe `s` à `max` caractères au plus, à une frontière de mot.
fn truncate_words(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max).collect();
    let on_boundary = s.chars().nth(max).is_some_and(char::is_whitespace);
    let kept = if on_boundary { cut.as_str() } else { cut.rfind(char::is_whitespace).map_or(cut.as_str(), |i| &cut[..i]) };
    kept.trim_end().to_owned()
}

/// SAN sans les suffixes `+ # ! ?`.
fn plain(san: &str) -> String {
    san.chars().filter(|c| !"+#!?".contains(*c)).collect()
}

/// Forme d'un coup SAN (lettres anglaises, sans suffixes) : roque, ou pièce facultative, cases, promotion.
fn san_shape(s: &str) -> bool {
    if s == "O-O" || s == "O-O-O" {
        return true;
    }
    let s = s.strip_prefix(['K', 'Q', 'R', 'B', 'N']).unwrap_or(s);
    let s = match s.split_once('=') {
        Some((a, "Q" | "R" | "B" | "N")) => a,
        Some(_) => return false,
        None => s,
    };
    let b = s.as_bytes();
    (2..=5).contains(&b.len())
        && b.iter().all(|c| matches!(c, b'a'..=b'h' | b'1'..=b'8' | b'x'))
        && matches!(b[b.len() - 1], b'1'..=b'8')
        && matches!(b[b.len() - 2], b'a'..=b'h')
}

/// Coups numérotés cités dans une prose : `23.Cf5`, `23...e5`, `23… e5`. Renvoie (numéro, Blancs, coup
/// tel qu'écrit, sans `+ # ! ?`). Un mot qui n'a pas la forme d'un coup (`3.Cela`, `1.5`) n'est pas une citation.
fn cited_moves(text: &str) -> Vec<(u32, bool, String)> {
    let ch: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < ch.len() {
        if !ch[i].is_ascii_digit() || (i > 0 && ch[i - 1].is_alphanumeric()) {
            i += 1;
            continue;
        }
        let start = i;
        while i < ch.len() && ch[i].is_ascii_digit() {
            i += 1;
        }
        let number: u32 = ch[start..i].iter().collect::<String>().parse().unwrap_or(0);
        let white = if ch[i..].starts_with(&['.', '.', '.']) {
            i += 3;
            false
        } else if ch.get(i) == Some(&'…') {
            i += 1;
            false
        } else if ch.get(i) == Some(&'.') {
            i += 1;
            true
        } else {
            continue;
        };
        while ch.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        let tok_start = i;
        while ch.get(i).is_some_and(|c| c.is_alphanumeric() || "=+#!?-".contains(*c)) {
            i += 1;
        }
        let tok: String = ch[tok_start..i].iter().collect();
        let tok = tok.trim_end_matches(['+', '#', '!', '?', '-']);
        let tok = if tok.starts_with('0') { tok.replace('0', "O") } else { tok.to_owned() };
        if !tok.is_empty() {
            out.push((number, white, tok));
        }
    }
    out
}

/// Lectures possibles d'un coup cité : lettres anglaises, ou françaises (R D T F C = K Q R B N), à
/// l'initiale et après `=`. Seules celles qui ont la forme d'un coup sont gardées.
fn readings(tok: &str) -> Vec<String> {
    let fr: String = tok
        .chars()
        .enumerate()
        .map(|(k, c)| {
            if k == 0 || tok.chars().nth(k - 1) == Some('=') {
                match c {
                    'R' => 'K',
                    'D' => 'Q',
                    'T' => 'R',
                    'F' => 'B',
                    'C' => 'N',
                    c => c,
                }
            } else {
                c
            }
        })
        .collect();
    [tok.to_owned(), fr].into_iter().filter(|s| san_shape(s)).collect()
}

/// Variante du modèle jouée depuis la position avant `ply` : nœuds prêts à lier (sans parent), au plus
/// `MAX_VARIATION_PLIES`. `None` si un coup est illégal ou si le premier est le coup joué.
fn variation_moves(game: &Game, main: &[usize], ply: usize, sans: &[String]) -> Option<Vec<MoveNode>> {
    let played = &game.nodes[main[ply]];
    let mut pos = position_of(&game.nodes[main[ply - 1]].fen)?;
    let (mut number, mut white) = (played.number, played.white);
    let mut out: Vec<MoveNode> = Vec::new();
    for s in sans.iter().take(MAX_VARIATION_PLIES) {
        let mv = s.trim().trim_end_matches(['!', '?']).parse::<SanPlus>().ok()?.san.to_move(&pos).ok()?;
        let uci = UciMove::from_move(mv, CastlingMode::Standard).to_string();
        if out.is_empty() && uci == played.uci {
            return None;
        }
        let san = SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string();
        let fen = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
        out.push(MoveNode { san, uci, fen, number, white, ..Default::default() });
        if !white {
            number += 1;
        }
        white = !white;
    }
    (!out.is_empty()).then_some(out)
}

/// Pas d'évaluation du point de vue des Blancs, après le coup : mat ±3 ; |cp| <= 35 : 0, <= 100 : ±1,
/// <= 250 : ±2, au-delà ±3. Seuils choisis pour que `=` / `+=` / `+/-` / `+-` correspondent aux
/// ordres de grandeur d'un commentateur (un tiers de pion = égalité, un pion = léger avantage, etc.).
fn eval_step(p: &PositionReview) -> i8 {
    if let Some(m) = p.mate {
        return if m > 0 { 3 } else { -3 };
    }
    if let Some(cp) = p.cp {
        let s = match cp.abs() {
            0..=35 => 0,
            36..=100 => 1,
            101..=250 => 2,
            _ => 3,
        };
        return if cp < 0 { -s } else { s };
    }
    if p.end == Some("mat") {
        return if p.chances > 0.0 { 3 } else { -3 };
    }
    0
}

/// Pas d'un NAG de position : 10, 11, 12, 13 : 0 ; 14/15 : +1/-1 ; 16/17 : ±2 ; 18/19 : ±3.
fn nag_step(nag: u8) -> Option<i8> {
    Some(match nag {
        10..=13 => 0,
        14 => 1,
        15 => -1,
        16 => 2,
        17 => -2,
        18 => 3,
        19 => -3,
        _ => return None,
    })
}

/// NAG de coup à écrire (ou `None` : refusé). Un coup qui a déjà un NAG 1-6 n'en reçoit pas ; `!`, `!!`,
/// `!?` sont refusés sur un coup que le moteur a jugé (il est mauvais), `?`, `??` sur un coup qu'il n'a pas
/// jugé ; `?!` sur une erreur ou une gaffe devient le NAG du moteur.
fn move_nag(node: &MoveNode, judgment: Option<Judgment>, ai: u8) -> Option<u8> {
    if !(1..=6).contains(&ai) || node.nags.iter().any(|n| (1..=6).contains(n)) {
        return None;
    }
    match (ai, judgment) {
        (1 | 3 | 5, Some(_)) | (2 | 4, None) => None,
        (6, Some(j @ (Judgment::Mistake | Judgment::Blunder))) => Some(j.nag()),
        _ => Some(ai),
    }
}

/// Écrit la réponse du modèle dans la partie, en ne gardant que ce qui tient (voir les conventions en
/// tête du module). Règle L1 : on n'enlève ni ne remplace jamais rien ; texte et introduction s'ajoutent
/// à `comments_after`, la variante est un nouvel enfant après les existants, le NAG s'ajoute. `theory_plies`
/// vient de `known_theory_plies`. Les commentaires sont traités dans l'ordre des plies.
pub fn apply(game: &mut Game, review: &Review, theory_plies: usize, reply: &AiComments) -> Applied {
    let mut out = Applied::default();
    let main = main_line(game);
    let known: Vec<(u32, bool, String)> =
        main.iter().skip(1).map(|&n| (game.nodes[n].number, game.nodes[n].white, plain(&game.nodes[n].san))).collect();

    if let Some(intro) = reply.intro.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        game.nodes[0].comments_after.push(truncate_words(intro, MAX_INTRO_CHARS));
        out.written += 1;
    }

    let mut order: Vec<&AiComment> = reply.comments.iter().collect();
    order.sort_by_key(|c| c.ply);
    let mut kept = 0usize;
    for c in order {
        let ply = c.ply;
        if ply == 0 || ply >= main.len() || c.text.trim().is_empty() {
            out.dropped_comments += 1;
            continue;
        }
        let judgment = review.positions.get(ply).and_then(|p| p.judgment);
        if ply <= theory_plies && judgment.is_none() {
            out.dropped_theory += 1;
            continue;
        }
        // Variante : `Some(None)` = demandée mais refusée (illégale, coup joué, ou déjà une variante).
        let parent = main[ply - 1];
        let var = (!c.variation.is_empty()).then(|| {
            variation_moves(game, &main, ply, &c.variation)
                .filter(|v| !game.nodes[parent].children.iter().any(|&k| game.nodes[k as usize].uci == v[0].uci))
        });
        let mut cites = known.clone();
        if let Some(Some(v)) = &var {
            cites.extend(v.iter().map(|n| (n.number, n.white, plain(&n.san))));
        }
        let cited_ok = cited_moves(&c.text).into_iter().all(|(n, w, tok)| {
            let r = readings(&tok);
            r.is_empty() || cites.iter().any(|(kn, kw, ks)| *kn == n && *kw == w && r.contains(ks))
        });
        if !cited_ok || kept >= MAX_COMMENTS {
            out.dropped_comments += 1;
            continue;
        }
        kept += 1;
        let node = main[ply];
        game.nodes[node].comments_after.push(truncate_words(&c.text, MAX_TEXT_CHARS));
        out.written += 1;

        if c.diagram && (out.diagrams as usize) < MAX_DIAGRAMS && !clean_all(&game.nodes[node].comments_after).1 {
            game.nodes[node].comments_after.push("[#]".to_owned());
            out.diagrams += 1;
        }
        if let Some(ai) = c.nag_move {
            match move_nag(&game.nodes[node], judgment, ai) {
                Some(n) => game.nodes[node].nags.push(n),
                None => out.dropped_nags += 1,
            }
        }
        if let Some(ai) = c.nag_position {
            let step = nag_step(ai);
            let have = game.nodes[node].nags.iter().any(|n| (10..=19).contains(n));
            let near = step.zip(review.positions.get(ply)).is_some_and(|(s, p)| (s - eval_step(p)).abs() <= 1);
            if !have && near {
                game.nodes[node].nags.push(ai);
            } else {
                out.dropped_nags += 1;
            }
        }
        match var {
            Some(Some(v)) => {
                let mut prev = parent;
                for mut n in v {
                    n.parent = Some(prev as u32);
                    let idx = game.nodes.len();
                    game.nodes.push(n);
                    game.nodes[prev].children.push(idx as u32);
                    prev = idx;
                }
            }
            Some(None) => out.dropped_variations += 1,
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{parse_all, position_from_fen};
    use crate::review::{pv_codes, review, Eval, MainLine, RawPosition};
    use shakmaty::uci::UciMove;
    use shakmaty::Position;

    const PGN: &str = include_str!("testdata/comments_games.pgn");

    fn game_of(pgn: &str) -> Game {
        Game::from_parsed(&parse_all(pgn.as_bytes()).unwrap().pop().unwrap()).unwrap()
    }

    /// `n` coups depuis `pos` (le premier différent de `avoid`, puis le premier coup légal).
    fn pv_from(pos: &Chess, n: usize, avoid: &str) -> Vec<String> {
        let mut p = pos.clone();
        let mut out = Vec::new();
        for i in 0..n {
            let uci = |m: &shakmaty::Move| UciMove::from_move(*m, CastlingMode::Standard).to_string();
            let Some(mv) = p.legal_moves().into_iter().find(|m| i > 0 || uci(m) != avoid) else { break };
            out.push(uci(&mv));
            p.play_unchecked(mv);
        }
        out
    }

    /// Partie `index` du fichier et son analyse synthétique : évaluation de chaque position par
    /// `eval`, et pour chaque `(ply, longueur)` une meilleure ligne du moteur réelle (légale)
    /// de cette longueur, à la place du coup joué.
    fn fixture(index: usize, eval: fn(usize) -> Eval, lines: &[(usize, usize)]) -> (Game, Review) {
        let parsed = parse_all(PGN.as_bytes()).unwrap().remove(index);
        let game = Game::from_parsed(&parsed).unwrap();
        let main = main_line(&game);
        let ml = MainLine::new(Chess::default(), &parsed.moves).unwrap();
        let mut raw: Vec<RawPosition> = (0..main.len()).map(|i| RawPosition { eval: eval(i), depth: 20, line: Vec::new() }).collect();
        for &(ply, len) in lines {
            let before = position_from_fen(&game.nodes[main[ply - 1]].fen).unwrap();
            raw[ply - 1].line = pv_codes(&before, &pv_from(&before, len, &game.nodes[main[ply]].uci));
        }
        let rv = review(&ml, &raw);
        (game, rv)
    }

    fn short_eval(i: usize) -> Eval {
        match i {
            0..=16 => Eval::Cp(20),
            17..=44 => Eval::Cp(-100),
            45..=55 => Eval::Cp(-600),
            _ => Eval::Mated,
        }
    }

    fn long_eval(i: usize) -> Eval {
        Eval::Cp(match i {
            0..=23 => 10,
            24..=40 => -90,
            41..=80 => 60,
            81..=82 => -400,
            83..=120 => -100,
            _ => 80,
        })
    }

    fn short() -> (Game, Review) {
        fixture(0, short_eval, &[(17, 10), (45, 3)])
    }

    fn long() -> (Game, Review) {
        fixture(1, long_eval, &[(81, 12)])
    }

    fn line_of<'a>(text: &'a str, start: &str) -> &'a str {
        text.lines().find(|l| l.starts_with(start)).unwrap_or_else(|| panic!("pas de ligne « {start} » :\n{text}"))
    }

    #[test]
    fn theorie_des_deux_parties() {
        let (short, _) = short();
        let (long, _) = long();
        // Courte : 1.e4 e5 2.Nf3 Nc6 3.Bb5 f5 (Schliemann), puis 4.d3 sort de la table.
        assert_eq!(known_theory_plies(&short), 6);
        // Longue : 1.d4 d5 2.c4 c6 3.Nf3 Nf6 4.Nc3 e6 5.e3 est le début de lignes de la table
        // (5.e3 Nbd7 …), positions intermédiaires comprises. 5...Bd6 6.Bd3 est une transposition
        // de 3.Nf3 e6 4.e3 Nf6 5.Nc3 Bd6 6.Bd3 (table), et 6...Nbd7 de la ligne
        // 3.Nc3 Nf6 4.e3 e6 5.Nf3 Nbd7 6.Bd3 Bd6 ; 7.O-O n'est sur aucune ligne.
        assert_eq!(known_theory_plies(&long), 12);
    }

    #[test]
    fn charge_utile_courte() {
        let (game, rv) = short();
        let k = known_theory_plies(&game);
        let text = payload(&game, &rv, Lang::En);
        eprintln!("charge courte (en) : {} caractères, théorie {k}\n{text}", text.chars().count());
        assert!(!text.contains("[%"), "aucune commande [%…]");
        // En-tête.
        assert!(text.starts_with("== Game ==\nWhite : Flynn,D (1853)\nBlack : Bryant,Marc A (1823)\n"));
        assert!(text.contains("Event : Hastings Masters 2019-20") && text.contains("Round : 9.50") && text.contains("Result : 0-1"));
        assert!(text.contains("Opening : C63 "), "{text}");
        assert!(text.contains(&format!("Known theory : plies 1-{k} (up to ")));
        assert!(text.contains("Engine accuracy : White ") && text.contains(", Black "));
        assert!(text.contains("Existing introduction : \"Partie de la dernière ronde, jouée dans la salle du haut.\""));
        // Coups : théorie, NAG de coup et de position, commentaire nettoyé, [#], variante existante.
        let first = line_of(&text, "1 1.e4 ");
        assert!(first.ends_with("| theory"), "{first}");
        assert_eq!(first, "1 1.e4 +0.20 | theory");
        let f5 = line_of(&text, "6 3...f5 ");
        assert!(f5.contains("!?") && f5.contains("\"La défense Schliemann, un choix agressif.\""), "{f5}");
        assert!(line_of(&text, "15 8.Nxe5 ").contains("| +="));
        assert!(line_of(&text, "12 6...Nxe4 ").contains("\"Le pion e4 tombe.\""));
        let qe2 = line_of(&text, "19 10.Qe2 ");
        assert!(qe2.contains("| [#] | \"La dame blanche vise le cavalier e4.\""), "{qe2}");
        assert!(line_of(&text, "18 9...Qg6 ").contains("| variation 9...Qf5 10.Ne3"));
        // Coup jugé : jugement, évaluation, meilleur coup du moteur.
        let ng4 = line_of(&text, "17 9.Ng4 ");
        assert!(ng4.starts_with("17 9.Ng4 -1.00 | Mistake | best 9."), "{ng4}");
        assert!(ng4.contains("-1.00"));
        // Fin de partie.
        assert!(line_of(&text, "56 28...Rxf1# ").contains("checkmate"));
        // Moments clés : erreur 17 et gaffe 45, ligne du moteur coupée à 8 demi-coups.
        let (_, moments) = text.split_once("== Key moments ==\n").unwrap();
        let rows: Vec<&str> = moments.lines().collect();
        // Le mat (ply 56) est un saut de chances de 0,1 : moment clé sans ligne du moteur.
        assert_eq!(rows.len(), 3, "{moments}");
        assert_eq!(rows[2], "56 28...Rxf1#: -6.00 -> checkmate");
        assert!(rows[0].starts_with("17 9.Ng4: +0.20 -> -1.00; engine line 9."), "{}", rows[0]);
        let pv = rows[0].split_once("engine line ").unwrap().1;
        assert_eq!(pv.split(' ').count(), PV_MAX_PLIES, "10 demi-coups du moteur, 8 dans la charge utile : {pv}");
        let pv2 = rows[1].split_once("engine line ").unwrap().1;
        assert!(rows[1].starts_with("45 23.g3: -1.00 -> -6.00; engine line 23."));
        assert_eq!(pv2.split(' ').count(), 3, "{pv2}");
        assert!(text.chars().count() > 1_500 && text.chars().count() < 2_500, "taille {}", text.chars().count());
    }

    #[test]
    fn charge_utile_longue() {
        let (game, rv) = long();
        let k = known_theory_plies(&game);
        let text = payload(&game, &rv, Lang::Fr);
        eprintln!("charge longue (fr) : {} caractères, théorie {k}", text.chars().count());
        assert!(!text.contains("[%") && !text.contains("[#]"));
        assert!(text.contains("Noirs : Hutchinson,P (2112)") && text.contains("Théorie connue : demi-coups 1 à "));
        assert!(line_of(&text, "1 1.d4 ").ends_with("| théorie"));
        assert!(line_of(&text, "180 90...Kd4 ").starts_with("180 90...Kd4 +0.80"));
        // Gaffe 81 (40.Rxa6 ou voisin) : jugement et meilleur coup en français.
        let blunder = line_of(&text, "81 41.");
        assert!(blunder.contains("Gaffe") && blunder.contains("meilleur 41."), "{blunder}");
        // Moments clés : 81 (gaffe), puis 121, 41, 24 par amplitude ; 83 est trop près de 81.
        let (_, moments) = text.split_once("== Moments clés ==\n").unwrap();
        let plies: Vec<usize> = moments.lines().map(|l| l.split(' ').next().unwrap().parse().unwrap()).collect();
        assert_eq!(plies, vec![24, 41, 81, 121], "{moments}");
        let pv = moments.lines().find(|l| l.starts_with("81 ")).unwrap().split_once("ligne du moteur ").unwrap().1;
        assert_eq!(pv.split(' ').count(), PV_MAX_PLIES, "12 demi-coups du moteur, 8 dans la charge utile : {pv}");
        assert!(text.chars().count() > 3_000 && text.chars().count() < 5_000, "taille {}", text.chars().count());
    }

    #[test]
    fn evaluations_et_notes_selon_la_langue() {
        let (game, rv) = short();
        let fr = payload(&game, &rv, Lang::Fr);
        let tr = payload(&game, &rv, Lang::Tr);
        assert!(fr.starts_with("== Partie ==\nBlancs : ") && fr.contains("| théorie") && fr.contains("| Erreur | meilleur "));
        assert!(fr.contains("Introduction existante : ") && fr.contains("== Coups ==") && fr.contains("== Moments clés =="));
        assert!(tr.starts_with("== Oyun ==\nBeyaz : ") && tr.contains("| teori") && tr.contains("| Hata | en iyi "));
        assert!(tr.contains("berabere") || tr.contains("mat"));
        let p = |cp: Option<i32>, mate: Option<i32>, end: Option<&'static str>| PositionReview {
            cp,
            mate,
            end,
            chances: 0.0,
            depth: 1,
            best: None,
            judgment: None,
            accuracy: None,
            loss: None,
            comment: None,
            line: Vec::new(),
        };
        let l = labels(Lang::En);
        assert_eq!(eval_text(&p(Some(35), None, None), &l), "+0.35");
        assert_eq!(eval_text(&p(Some(-120), None, None), &l), "-1.20");
        assert_eq!(eval_text(&p(Some(0), None, None), &l), "0.00");
        assert_eq!(eval_text(&p(Some(-5), None, None), &l), "-0.05");
        assert_eq!(eval_text(&p(None, Some(3), None), &l), "#3");
        assert_eq!(eval_text(&p(None, Some(-2), None), &l), "#-2");
        assert_eq!(eval_text(&p(None, None, Some("mat")), &l), "checkmate");
        assert_eq!(eval_text(&p(None, None, Some("nulle")), &l), "draw");
    }

    #[test]
    fn analyse_partielle_sans_evaluation_au_dela() {
        let parsed = parse_all(PGN.as_bytes()).unwrap().remove(0);
        let game = Game::from_parsed(&parsed).unwrap();
        let ml = MainLine::new(Chess::default(), &parsed.moves).unwrap();
        let raw: Vec<RawPosition> = (0..10).map(|_| RawPosition { eval: Eval::Cp(10), depth: 10, line: Vec::new() }).collect();
        let text = payload(&game, &review(&ml, &raw), Lang::En);
        assert!(line_of(&text, "9 5.dxe4").ends_with("+0.10") || line_of(&text, "9 5.dxe4").contains("+0.10"));
        assert_eq!(line_of(&text, "30 15...O-O-O"), "30 15...O-O-O");
    }

    #[test]
    fn theorie_ligne_principale_transposition_et_sortie_au_coup_3() {
        let t = table();
        // Ligne principale : 5.O-O Be7 est la fin d'une ligne de la table (espagnole fermée), 10 demi-coups.
        let g = game_of("[Result \"*\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 *");
        assert_eq!(known_theory_plies(&g), 10);
        // Sortie de la table au 3e coup des Blancs : 3.h3 n'est pas dans la table → 4.
        let g = game_of("[Result \"*\"]\n\n1. e4 e5 2. Nf3 Nc6 3. h3 Nf6 *");
        assert_eq!(known_theory_plies(&g), 4);
        // Retour dans la table après une sortie : seul le préfixe compte.
        let g = game_of("[Result \"*\"]\n\n1. e4 e5 2. Nf3 Nc6 3. h3 Nf6 4. Bb5 *");
        assert_eq!(known_theory_plies(&g), 4);
        // Départ FEN : aucune théorie.
        let g = game_of("[Result \"*\"]\n[FEN \"rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2\"]\n\n2. Nf3 Nc6 *");
        assert_eq!(known_theory_plies(&g), 0);
        // Transposition : 1.Nf3 d5 2.g3 Nf6 atteint la position de « King's Indian Attack »
        // (table : 1.Nf3 Nf6 2.g3 d5), avec un autre ordre de coups.
        let g = game_of("[Result \"*\"]

1. Nf3 d5 2. g3 Nf6 *");
        assert_eq!(known_theory_plies(&g), 4, "toute la ligne est de la théorie (transposition)");
        let main = main_line(&g);
        let id = t.lookup(hash(&position_of(&g.nodes[main[4]].fen).unwrap())).unwrap();
        let table_moves: Vec<&str> = t.get(id).unwrap().moves.split(' ').collect();
        let game_moves: Vec<&str> = main.iter().skip(1).map(|&n| g.nodes[n].san.as_str()).collect();
        assert_eq!(table_moves, ["Nf3", "Nf6", "g3", "d5"]);
        assert_ne!(table_moves, game_moves, "l'ordre des coups de la partie diffère de la ligne de la table");
    }

    fn objects(v: &Value, found: &mut u32) {
        match v {
            Value::Object(m) => {
                for banned in ["maxLength", "minLength", "maxItems", "minItems", "minimum", "maximum"] {
                    assert!(!m.contains_key(banned), "{banned} interdit : {v}");
                }
                if m.get("type").and_then(Value::as_str) == Some("object") {
                    *found += 1;
                    assert_eq!(m["additionalProperties"], false, "{v}");
                    let props: Vec<&String> = m["properties"].as_object().unwrap().keys().collect();
                    let mut required: Vec<&str> = m["required"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
                    let mut props: Vec<&str> = props.into_iter().map(String::as_str).collect();
                    required.sort_unstable();
                    props.sort_unstable();
                    assert_eq!(props, required, "toutes les propriétés sont requises");
                }
                m.values().for_each(|x| objects(x, found));
            }
            Value::Array(a) => a.iter().for_each(|x| objects(x, found)),
            _ => {}
        }
    }

    #[test]
    fn schema_strict_et_portable() {
        let s = schema();
        let mut found = 0;
        objects(&s, &mut found);
        assert_eq!(found, 2, "la racine et les commentaires");
        let text = s.to_string();
        assert!(text.contains(&MAX_COMMENTS.to_string()) && text.contains(&MAX_TEXT_CHARS.to_string()) && text.contains(&MAX_INTRO_CHARS.to_string()));
        assert_eq!(s["properties"]["comments"]["items"]["properties"]["nag_move"]["enum"], json!([1, 2, 3, 4, 5, 6, null]));
    }

    #[test]
    fn lecture_de_la_reponse() {
        let full = json!({
            "intro": "  Une Schliemann.  ",
            "comments": [
                {"ply": 6, "text": "Le coup de Schliemann.", "nag_move": 5, "nag_position": null, "variation": ["f5"], "diagram": true},
                {"ply": 17, "text": "Erreur.", "nag_move": null, "nag_position": 19, "variation": [], "diagram": false}
            ]
        });
        let r = parse(&full).unwrap();
        assert_eq!(r.intro.as_deref(), Some("Une Schliemann."));
        assert_eq!(r.comments.len(), 2);
        assert_eq!((r.comments[0].ply, r.comments[0].nag_move, r.comments[0].nag_position, r.comments[0].diagram), (6, Some(5), None, true));
        assert_eq!(r.comments[1].nag_position, Some(19));
        // Champs absents ou nuls : valeurs par défaut ; intro vide ou blanche : None.
        let r = parse(&json!({"intro": "   ", "comments": [{"ply": 3, "text": "x", "variation": null, "diagram": null}]})).unwrap();
        assert_eq!(r.intro, None);
        assert_eq!(r.comments[0], AiComment { ply: 3, text: "x".into(), ..Default::default() });
        assert_eq!(parse(&json!({"intro": null, "comments": null})).unwrap(), AiComments::default());
        assert_eq!(parse(&json!({})).unwrap(), AiComments::default());
        // Réponse inutilisable : message traduisible.
        let e = parse(&json!({"comments": [{"text": "pas de ply"}]})).unwrap_err();
        assert!(e.contains("backend.ai.badReply"), "{e}");
        assert!(parse(&json!("pas un objet")).is_err());
    }

    #[test]
    fn consignes_dans_les_trois_langues() {
        for lang in [Lang::Fr, Lang::En, Lang::Tr] {
            let (system, instructions) = prompts(lang);
            let all = format!("{system}\n{instructions}");
            for n in [MAX_COMMENTS, MAX_TEXT_CHARS, MAX_INTRO_CHARS, MAX_VARIATION_PLIES, MAX_DIAGRAMS] {
                assert!(system.contains(&n.to_string()), "{lang:?} système sans {n}");
                assert!(instructions.contains(&n.to_string()), "{lang:?} consigne d'usage sans {n}");
            }
            for n in [KEY_MOMENTS_MAX, PV_MAX_PLIES] {
                assert!(instructions.contains(&n.to_string()), "{lang:?} consigne d'usage sans {n}");
            }
            assert!(!all.contains('{') && !all.contains('}'), "{lang:?} : un espace réservé ou une accolade");
            // Conventions : [#], numéros 1 à 6 et 10 à 19 des signes, ply 0 et 1.
            for needle in ["[#]", "nag_move", "nag_position", "diagram", "variation", "intro", "JSON", "null", "+/-", "-/+", "∞"] {
                assert!(system.contains(needle), "{lang:?} système sans {needle}");
            }
            // Pas de texte de partie dans le système (C0011) : aucun coup numéroté.
            assert!(system.contains("23.") && system.contains("23..."));
            // Les libellés de la charge utile sont décrits dans la consigne d'usage.
            let l = labels(lang);
            for label in [l.game, l.moves, l.key_moments, l.theory, l.accuracy, l.intro, l.theory_flag, l.best, l.variation, l.engine_line, l.checkmate, l.draw] {
                assert!(instructions.contains(label), "{lang:?} consigne d'usage sans « {label} »");
            }
            for j in [Judgment::Inaccuracy, Judgment::Mistake, Judgment::Blunder] {
                assert!(instructions.contains(j.word(lang)), "{lang:?} sans {}", j.word(lang));
            }
        }
        assert!(prompts(Lang::Fr).0.contains("R roi, D dame, T tour, F fou, C cavalier"));
    }

    #[test]
    fn estimation_des_jetons() {
        // 9 + 6 = 15 caractères : 5 jetons à 3,0 caractères par jeton ; 16 donne 6 (arrondi au-dessus).
        assert_eq!(estimate_tokens("système!!", "usager", 4000), (5, 4000));
        assert_eq!(estimate_tokens("système!!", "usager!", 1), (6, 1));
        assert_eq!(estimate_tokens("", "", 10), (0, 10));
        // Les caractères comptent, pas les octets : « é » vaut 1.
        assert_eq!(estimate_tokens("éééé", "", 1).0, 2);
    }

    // --- apply ---

    fn ai(ply: usize, text: &str) -> AiComment {
        AiComment { ply, text: text.to_owned(), ..Default::default() }
    }

    fn reply(comments: Vec<AiComment>) -> AiComments {
        AiComments { intro: None, comments }
    }

    fn node_of(game: &Game, ply: usize) -> &MoveNode {
        &game.nodes[main_line(game)[ply]]
    }

    #[test]
    fn apply_ply_hors_partie() {
        let (mut game, rv) = short();
        let before = game.nodes.clone();
        let r = apply(&mut game, &rv, 6, &reply(vec![ai(0, "Départ."), ai(57, "Trop loin."), ai(900, "Encore.")]));
        assert_eq!((r.dropped_comments, r.written), (3, 0));
        assert_eq!(game.nodes, before);
    }

    #[test]
    fn apply_theorie_sauf_coup_juge() {
        let (mut game, mut rv) = short();
        let r = apply(&mut game, &rv, 6, &reply(vec![ai(3, "Théorie."), ai(6, "Schliemann."), ai(20, "Hors théorie.")]));
        assert_eq!((r.dropped_theory, r.written, r.dropped_comments), (2, 1, 0));
        // Un coup de la théorie jugé par le moteur reste commentable.
        let (mut game, _) = short();
        rv.positions[4].judgment = Some(Judgment::Blunder);
        let r = apply(&mut game, &rv, 6, &reply(vec![ai(4, "Gaffe en théorie."), ai(5, "Théorie.")]));
        assert_eq!((r.written, r.dropped_theory), (1, 1));
    }

    #[test]
    fn apply_coups_cites() {
        let (mut game, rv) = short();
        let ok = [
            "Après 9.Cg4 la dame est attaquée.",
            "Le coup 9.Ng4 est une erreur.",
            "Mieux vaut éviter 9...Dg6 ; 9… Dg6 aussi. Score 3.5 sur 9, et 3.Cela ne compte pas.",
            "Le roque 6.O-O vient plus tard (6.0-0 aussi).",
        ];
        let r = apply(&mut game, &rv, 6, &reply(ok.iter().map(|t| ai(20, t)).collect()));
        assert_eq!((r.written, r.dropped_comments), (4, 0));
        // Mauvais coup, mauvais numéro, mauvaise couleur.
        let (mut game, _) = short();
        let bad = ["Plutôt 9.Cf5 !", "Plutôt 10.Cg4 !", "Plutôt 9...Cg4 !", "Il fallait 12...e5."];
        let r = apply(&mut game, &rv, 6, &reply(bad.iter().map(|t| ai(20, t)).collect()));
        assert_eq!((r.written, r.dropped_comments), (0, 4));
        // Un coup de la variante gardée est une citation valide, sinon non.
        let (mut game, _) = short();
        let with = AiComment { variation: vec!["Qe6".into(), "Ne3".into()], ..ai(18, "Plutôt 9...Qe6 10.Ne3.") };
        let without = ai(18, "Plutôt 9...Qe6 10.Ne3.");
        let r = apply(&mut game, &rv, 6, &reply(vec![with]));
        assert_eq!((r.written, r.dropped_comments), (1, 0));
        let r = apply(&mut game, &rv, 6, &reply(vec![without]));
        assert_eq!((r.written, r.dropped_comments), (0, 1));
    }

    #[test]
    fn apply_variation() {
        let (mut game, rv) = short();
        let parent = main_line(&game)[17];
        let before = game.nodes[parent].children.len();
        // Légale : nouvel enfant après les existants (9...Qf5 existe déjà).
        let v = |sans: &[&str]| AiComment { variation: sans.iter().map(|s| s.to_string()).collect(), ..ai(18, "Une autre dame.") };
        let r = apply(&mut game, &rv, 6, &reply(vec![v(&["Qe6", "Ne3"])]));
        assert_eq!((r.written, r.dropped_variations), (1, 0));
        let kids = &game.nodes[parent].children;
        assert_eq!(kids.len(), before + 1);
        let first = &game.nodes[*kids.last().unwrap() as usize];
        assert_eq!((first.san.as_str(), first.number, first.white, first.parent), ("Qe6", 9, false, Some(parent as u32)));
        let second = &game.nodes[first.children[0] as usize];
        assert_eq!((second.san.as_str(), second.number, second.white), ("Ne3", 10, true));
        assert_eq!(game.nodes[kids[0] as usize].san, "Qg6", "la ligne principale ne change pas");
        // Refusées, texte gardé : illégale, premier coup = coup joué, déjà une variante.
        for bad in [&["Qe6", "Ka1"][..], &["Qg6", "Ne3"], &["Qf5"], &["n'importe quoi"]] {
            let (mut game, _) = short();
            let r = apply(&mut game, &rv, 6, &reply(vec![v(bad)]));
            assert_eq!((r.written, r.dropped_variations), (1, 1), "{bad:?}");
            assert_eq!(game.nodes[parent].children.len(), before);
        }
        // Tronquée à MAX_VARIATION_PLIES.
        let (mut game, _) = short();
        let pos = position_of(&game.nodes[parent].fen).unwrap();
        let (mut p, mut line) = (pos.clone(), Vec::new());
        for uci in pv_from(&pos, 12, &game.nodes[main_line(&game)[18]].uci) {
            let mv = uci.parse::<UciMove>().unwrap().to_move(&p).unwrap();
            line.push(SanPlus::from_move_and_play_unchecked(&mut p, mv).to_string());
        }
        let long = AiComment { variation: line, ..ai(18, "Longue.") };
        let r = apply(&mut game, &rv, 6, &reply(vec![long]));
        assert_eq!(r.dropped_variations, 0);
        let (mut n, mut len) = (*game.nodes[parent].children.last().unwrap() as usize, 1);
        while let Some(&c) = game.nodes[n].children.first() {
            n = c as usize;
            len += 1;
        }
        assert_eq!(len, MAX_VARIATION_PLIES);
    }

    #[test]
    fn apply_nag_de_coup() {
        let (mut game, rv) = short();
        assert_eq!(rv.positions[17].judgment, Some(Judgment::Mistake));
        assert_eq!(rv.positions[21].judgment, None);
        let nag = |ply: usize, n: u8| AiComment { nag_move: Some(n), ..ai(ply, "Note.") };
        let r = apply(
            &mut game,
            &rv,
            0,
            &reply(vec![
                nag(6, 2),  // déjà un NAG 1-6 ($5)
                nag(17, 1), // ! sur un coup jugé
                nag(17, 5), // !? sur un coup jugé
                nag(21, 2), // ? sur un coup non jugé
                nag(21, 4),
                nag(22, 1), // ! sur un coup non jugé : accepté
            ]),
        );
        assert_eq!(r.dropped_nags, 5);
        assert_eq!(node_of(&game, 22).nags, [1]);
        assert_eq!(node_of(&game, 17).nags, Vec::<u8>::new());
        // ?! sur une erreur : le NAG du moteur ; sur un coup non jugé : ?! tel quel ; ? sur un coup jugé : accepté.
        let r = apply(&mut game, &rv, 6, &reply(vec![nag(17, 6), nag(23, 6)]));
        assert_eq!(r.dropped_nags, 0);
        assert_eq!(node_of(&game, 17).nags, [Judgment::Mistake.nag()]);
        assert_eq!(node_of(&game, 23).nags, [6]);
        let r = apply(&mut game, &rv, 6, &reply(vec![nag(45, 2)]));
        assert_eq!(r.dropped_nags, 0);
        assert_eq!(node_of(&game, 45).nags, [2]);
        // Un second NAG de coup est refusé.
        let r = apply(&mut game, &rv, 6, &reply(vec![nag(17, 4)]));
        assert_eq!((r.dropped_nags, node_of(&game, 17).nags.len()), (1, 1));
    }

    #[test]
    fn apply_nag_de_position() {
        let (mut game, rv) = short();
        let pos = |ply: usize, n: u8| AiComment { nag_position: Some(n), ..ai(ply, "Position.") };
        // Ply 17 : -1,00 (pas -1). Ply 21 : +0,20 (pas 0).
        let r = apply(&mut game, &rv, 6, &reply(vec![pos(17, 15), pos(17, 17), pos(17, 19), pos(21, 10), pos(21, 14), pos(21, 16), pos(21, 13)]));
        // 15 (-1) ok, 17 (-2) ok (écart 1) mais ply a déjà un NAG 10-19 : refusé ; 19 refusé ;
        // 10 ok ; 14, 16, 13 : déjà un NAG de position.
        assert_eq!(r.dropped_nags, 5);
        assert_eq!(node_of(&game, 17).nags, [15]);
        assert_eq!(node_of(&game, 21).nags, [10]);
        // Écart de plus d'un pas : refusé ; mat : ±3.
        let (mut game, _) = short();
        let r = apply(&mut game, &rv, 6, &reply(vec![pos(21, 16), pos(21, 19), pos(30, 18), pos(45, 19), pos(56, 19)]));
        // 21 : 16 (+2 contre 0) refusé, 19 refusé ; 30 : -1,00 contre +3 refusé ; 45 : -6,00 donne -3, 19 ok ; 56 : mat -3, 19 ok.
        assert_eq!(r.dropped_nags, 3);
        assert_eq!(node_of(&game, 45).nags, [19]);
        assert_eq!(node_of(&game, 56).nags, [19]);
        // Un NAG 10-19 déjà présent (ply 15 : $14) refuse le nouveau.
        let r = apply(&mut game, &rv, 6, &reply(vec![pos(15, 10)]));
        assert_eq!((r.dropped_nags, node_of(&game, 15).nags.len()), (1, 1));
    }

    #[test]
    fn apply_seuils_de_position() {
        let at = |cp| PositionReview { cp: Some(cp), mate: None, end: None, chances: 0.0, depth: 1, best: None, judgment: None, accuracy: None, loss: None, comment: None, line: Vec::new() };
        let steps: Vec<i8> = [0, 35, 36, 100, 101, 250, 251, -35, -100, -250, -900].iter().map(|&c| eval_step(&at(c))).collect();
        assert_eq!(steps, [0, 0, 1, 1, 2, 2, 3, 0, -1, -2, -3]);
        assert_eq!([10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20].map(nag_step), [Some(0), Some(0), Some(0), Some(0), Some(1), Some(-1), Some(2), Some(-2), Some(3), Some(-3), None]);
    }

    #[test]
    fn apply_diagrammes_et_plafonds() {
        let (mut game, rv) = short();
        let d = |ply: usize| AiComment { diagram: true, ..ai(ply, "Diagramme.") };
        // Ply 19 est déjà marqué [#] ; au plus MAX_DIAGRAMS.
        let r = apply(&mut game, &rv, 6, &reply(vec![d(19), d(20), d(21), d(22), d(23)]));
        assert_eq!((r.written, r.diagrams), (5, MAX_DIAGRAMS as u32));
        assert_eq!(node_of(&game, 19).comments_after.len(), 2, "pas de second [#]");
        assert_eq!(node_of(&game, 20).comments_after, ["Diagramme.", "[#]"]);
        assert_eq!(node_of(&game, 22).comments_after, ["Diagramme.", "[#]"]);
        assert_eq!(node_of(&game, 23).comments_after, ["Diagramme."]);
        // Plus de MAX_COMMENTS : les derniers (en ordre de ply) sont refusés. Les plies sont donnés en désordre.
        let (mut game, _) = short();
        let many: Vec<AiComment> = (20..20 + MAX_COMMENTS + 2).rev().map(|p| ai(p, "Un.")).collect();
        let r = apply(&mut game, &rv, 6, &reply(many));
        assert_eq!((r.written as usize, r.dropped_comments), (MAX_COMMENTS, 2));
        assert_eq!(node_of(&game, 20 + MAX_COMMENTS - 1).comments_after, ["Un."]);
        assert!(node_of(&game, 20 + MAX_COMMENTS).comments_after.is_empty());
    }

    #[test]
    fn apply_troncature_aux_mots() {
        let (mut game, rv) = short();
        let words = "mot ".repeat(300);
        let r = apply(&mut game, &rv, 6, &AiComments { intro: Some(words.clone()), comments: vec![ai(20, &words)] });
        assert_eq!(r.written, 2);
        let intro = &game.nodes[0].comments_after;
        let text = &node_of(&game, 20).comments_after[0];
        assert_eq!(intro.len(), 2, "l'introduction existante est gardée, la nouvelle ajoutée");
        assert!(intro[1].chars().count() <= MAX_INTRO_CHARS && intro[1].ends_with("mot") && intro[1].chars().count() > MAX_INTRO_CHARS - 5);
        assert!(text.chars().count() <= MAX_TEXT_CHARS && text.ends_with("mot") && text.chars().count() > MAX_TEXT_CHARS - 5);
        assert_eq!(truncate_words("abcdefgh ijk", 10), "abcdefgh");
        assert_eq!(truncate_words("abcdefgh ijk", 8), "abcdefgh");
        assert_eq!(truncate_words("abcdefghijk", 5), "abcde");
    }

    /// Texte du PGN d'une partie : relit l'arbre dans `movetext`.
    fn pgn_of(game: &Game) -> String {
        use crate::parser::annot::AnnotWriter;
        use crate::parser::movecode::encode_move;
        let n = &game.nodes;
        let code = |i: usize| {
            let pos = position_from_fen(&n[n[i].parent.unwrap() as usize].fen).unwrap();
            let mv = n[i].uci.parse::<UciMove>().unwrap().to_move(&pos).unwrap();
            encode_move(&pos, &mv)
        };
        fn run(n: &[MoveNode], mut i: usize, top: bool, w: &mut AnnotWriter, codes: &mut Vec<u8>, code: &dyn Fn(usize) -> u8) {
            loop {
                if top {
                    w.main_move();
                    codes.push(code(i));
                } else {
                    w.var_move(code(i));
                }
                n[i].nags.iter().for_each(|&g| w.nag(g));
                n[i].comments_after.iter().for_each(|c| w.comment(c));
                let p = n[i].parent.unwrap() as usize;
                if n[p].children[0] as usize == i {
                    for &v in &n[p].children[1..] {
                        w.var_start();
                        n[v as usize].comments_before.iter().for_each(|c| w.comment(c));
                        run(n, v as usize, false, w, codes, code);
                        w.var_end();
                    }
                }
                match n[i].children.first() {
                    Some(&c) => i = c as usize,
                    None => break,
                }
            }
        }
        let (mut w, mut codes) = (AnnotWriter::default(), Vec::new());
        n[0].comments_after.iter().for_each(|c| w.comment(c));
        run(n, n[0].children[0] as usize, true, &mut w, &mut codes, &code);
        crate::parser::write::movetext(Chess::default(), &codes, &w.finish(), "*").unwrap()
    }

    fn snapshot(game: &Game) -> Vec<(String, Vec<String>, Vec<u8>, Vec<String>, usize)> {
        let kids = |g: &Game, i: usize| g.nodes[i].children.len();
        (0..game.nodes.len()).map(|i| (game.nodes[i].san.clone(), game.nodes[i].comments_before.clone(), game.nodes[i].nags.clone(), game.nodes[i].comments_after.clone(), kids(game, i))).collect()
    }

    #[test]
    fn apply_l1_rien_ne_disparait_et_aller_retour_pgn() {
        let (mut game, rv) = short();
        let old = snapshot(&game);
        let comments = vec![
            AiComment { nag_move: Some(1), nag_position: Some(14), diagram: true, ..ai(6, "Schliemann.") }, // dans la théorie : refusé
            AiComment { nag_move: Some(1), nag_position: Some(14), diagram: true, ..ai(15, "Prise du pion.") }, // ! sur 8.Nxe5 : NAG de position refusé ($14 déjà là)
            AiComment { diagram: true, variation: vec!["Qe6".into(), "Ne3".into()], ..ai(18, "Autre dame, 9...Qe6 10.Ne3.") },
            AiComment { nag_move: Some(1), diagram: true, ..ai(19, "Déjà marqué.") },
            AiComment { nag_move: Some(6), nag_position: Some(15), ..ai(17, "Attaque la dame.") },
            ai(12, "Le pion e4 est repris."),
        ];
        let r = apply(&mut game, &rv, 6, &AiComments { intro: Some("Une partie vive.".into()), comments });
        assert_eq!((r.dropped_theory, r.written, r.diagrams, r.dropped_variations), (1, 6, 2, 0));
        // L1 : chaque ancienne donnée est toujours là, à sa place, devant les ajouts.
        let new = snapshot(&game);
        assert!(new.len() > old.len());
        for (i, o) in old.iter().enumerate() {
            let n = &new[i];
            assert_eq!(n.0, o.0);
            assert_eq!(n.1, o.1, "commentaires avant du nœud {i}");
            assert!(n.2.starts_with(&o.2), "NAG du nœud {i}");
            assert!(n.3.starts_with(&o.3), "commentaires du nœud {i}");
            assert!(n.4 >= o.4);
        }
        // Les anciens commentaires du nœud 0, du ply 12 et du ply 19 y sont toujours.
        assert_eq!(game.nodes[0].comments_after[0], "Partie de la dernière ronde, jouée dans la salle du haut.");
        assert!(node_of(&game, 12).comments_after[0].contains("Le pion e4 tombe."));
        assert!(node_of(&game, 19).comments_after[0].starts_with("[#] La dame blanche"));
        // Ply 15 : le NAG de position est refusé ($14 déjà là), le `!` d'un coup non jugé est ajouté après.
        assert_eq!(node_of(&game, 15).nags, [14, 1]);
        assert_eq!(node_of(&game, 6).nags, [5]);
        // Aller-retour par `movetext` : tout ce qui a été écrit est relu.
        let text = pgn_of(&game);
        let back = game_of(&text);
        // L'ordre des nœuds change à la relecture (parcours en profondeur) : on compare triés.
        let sorted = |g: &Game| {
            let mut v = snapshot(g);
            v.sort();
            v
        };
        assert_eq!(sorted(&back), sorted(&game));
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains("Une partie vive.") && flat.contains("Attaque la dame.") && flat.contains("(9... Qe6 10. Ne3)"), "{text}");
        assert_eq!(back.nodes[main_line(&back)[17]].nags, [Judgment::Mistake.nag(), 15]);
    }
}
