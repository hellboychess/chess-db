//! Livre imprimable d'une partie : un modèle neutre (`Book`) construit depuis l'arbre des coups, et les
//! morceaux de texte imprimables (`Seg`) que les rendus (HTML, puis DOCX) mettent en forme.

use crate::i18n::Lang;
use crate::parser::tree::MoveNode;
use crate::storage::Game;

/// Un coup prêt à imprimer : préfixe de numéro (`12.`, `12...` ou vide), SAN anglais, signes (NAG).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mv {
    pub num: String,
    pub san: String,
    pub nags: String,
}

/// Élément d'une variante : un coup, un commentaire en ligne, ou une parenthèse de sous-variante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarTok {
    Move(Mv),
    Comment(String),
    Open,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Moves(Vec<Mv>),
    Comment(String),
    Variation(Vec<VarTok>),
    Diagram { fen: String, caption: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub title: String,
    pub subtitle: String,
    pub running_head: String,
    pub notes: String,
    /// Blanc puis Noir, prénom en entier et Elo entre parenthèses s'il existe : « Emanuel Lasker (2800) ».
    pub white: String,
    pub black: String,
    /// Nom de l'ouverture (langue de l'interface) suivi du code ECO entre parenthèses ; vide si inconnue.
    pub opening: String,
    /// Texte d'introduction : le commentaire de la position de départ (marques `[#]` et commandes ôtées).
    pub intro: String,
    pub items: Vec<Item>,
    pub result: String,
    /// Langue de l'interface : celle des lettres de pièces écrites dans les commentaires.
    pub lang: Lang,
}

/// NAG 7 et suivants : signes Unicode de `notation.ts` (OTHER_NAGS, champ `u`).
const OTHER_NAGS: &[(u8, &str)] = &[
    (7, "□"), (8, "□"), (10, "="), (11, "="), (12, "="), (13, "∞"), (14, "⩲"), (15, "⩱"), (16, "±"),
    (17, "∓"), (18, "+−"), (19, "−+"), (22, "⨀"), (23, "⨀"), (32, "⟳"), (33, "⟳"), (36, "↑"), (37, "↑"),
    (40, "→"), (41, "→"), (44, "=∞"), (45, "=∞"), (132, "⇆"), (133, "⇆"), (138, "⊕"), (139, "⊕"),
    (140, "∆"), (141, "∇"), (142, "⌓"), (143, "≤"), (144, "="), (145, "RR"), (146, "N"),
];

fn nag_signs(nags: &[u8]) -> String {
    let mut out = String::new();
    for &n in nags {
        match n {
            1 => out.push('!'),
            2 => out.push('?'),
            3 => out.push_str("!!"),
            4 => out.push_str("??"),
            5 => out.push_str("!?"),
            6 => out.push_str("?!"),
            _ => {
                if let Some((_, s)) = OTHER_NAGS.iter().find(|(k, _)| *k == n) {
                    out.push_str(s);
                }
            }
        }
    }
    out
}

/// Commentaire nettoyé : commandes `[%…]` et jeton `[#]` retirés, espaces réduits. Renvoie aussi la présence de `[#]`.
fn clean(raw: &str) -> (String, bool) {
    let mut out = String::new();
    let mut diag = false;
    let mut rest = raw;
    while let Some(p) = rest.find('[') {
        out.push_str(&rest[..p]);
        let tail = &rest[p..];
        if let Some(t) = tail.strip_prefix("[#]") {
            diag = true;
            rest = t;
        } else if tail.starts_with("[%") {
            match tail.find(']') {
                Some(e) => rest = &tail[e + 1..],
                None => {
                    out.push_str(tail);
                    rest = "";
                }
            }
        } else {
            out.push('[');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    (out.split_whitespace().collect::<Vec<_>>().join(" "), diag)
}

/// Plusieurs commentaires d'un même nœud, nettoyés puis joints par une espace.
pub(crate) fn clean_all(list: &[String]) -> (String, bool) {
    let mut texts = Vec::new();
    let mut diag = false;
    for c in list {
        let (t, d) = clean(c);
        diag |= d;
        if !t.is_empty() {
            texts.push(t);
        }
    }
    (texts.join(" "), diag)
}

fn mv(node: &MoveNode, first: bool) -> Mv {
    let num = if node.white {
        format!("{}.", node.number)
    } else if first {
        format!("{}...", node.number)
    } else {
        String::new()
    };
    Mv { num, san: node.san.clone(), nags: nag_signs(&node.nags) }
}

/// Une variante (ou sous-variante) qui commence au nœud `first`, mise à plat avec parenthèses pour ses propres variantes.
fn var_line(n: &[MoveNode], first: usize) -> Vec<VarTok> {
    let mut toks = Vec::new();
    let mut parent: Option<usize> = None;
    let mut cur = first;
    // Le premier coup, et celui qui suit un commentaire ou une parenthèse fermée, porte son numéro même s'il est noir.
    let mut need = true;
    loop {
        let node = &n[cur];
        let (before, _) = clean_all(&node.comments_before);
        if !before.is_empty() {
            toks.push(VarTok::Comment(before));
            need = true;
        }
        toks.push(VarTok::Move(mv(node, need)));
        need = false;
        let (after, _) = clean_all(&node.comments_after);
        if !after.is_empty() {
            toks.push(VarTok::Comment(after));
            need = true;
        }
        if let Some(p) = parent {
            for &a in &n[p].children[1..] {
                toks.push(VarTok::Open);
                toks.extend(var_line(n, a as usize));
                toks.push(VarTok::Close);
                need = true;
            }
        }
        let Some(&next) = node.children.first() else { break };
        parent = Some(cur);
        cur = next as usize;
    }
    toks
}

fn flush(items: &mut Vec<Item>, block: &mut Vec<Mv>) {
    if !block.is_empty() {
        items.push(Item::Moves(std::mem::take(block)));
    }
}

/// Légende d'un diagramme : « Après 23.Cf5 » (coup noir : « 23...Cf5 »), lettres de pièces de la langue.
fn caption(node: &MoveNode, lang: Lang) -> String {
    let local: String = node
        .san
        .chars()
        .map(|c| match (lang, c) {
            (Lang::Fr, 'K') => 'R',
            (Lang::Fr, 'Q') => 'D',
            (Lang::Fr, 'R') => 'T',
            (Lang::Fr, 'B') => 'F',
            (Lang::Fr, 'N') => 'C',
            (Lang::Tr, 'K') => 'Ş',
            (Lang::Tr, 'Q') => 'V',
            (Lang::Tr, 'R') => 'K',
            (Lang::Tr, 'B') => 'F',
            (Lang::Tr, 'N') => 'A',
            (_, c) => c,
        })
        .collect();
    let mv = if node.white { format!("{}.{local}", node.number) } else { format!("{}...{local}", node.number) };
    match lang {
        Lang::Fr => format!("Après {mv}"),
        Lang::En => format!("After {mv}"),
        // Turc : non relu par un locuteur natif.
        Lang::Tr => format!("{mv} sonrası"),
    }
}

/// Nom d'un joueur pour l'en-tête : « Nom, Prénom » devient « Prénom Nom », suivi de l'Elo entre parenthèses s'il existe.
pub(crate) fn player_line(raw: &str, elo: u16) -> String {
    let raw = raw.trim();
    let name = match raw.split_once(',') {
        Some((last, first)) if !first.trim().is_empty() => format!("{} {}", first.trim(), last.trim()),
        _ => raw.to_owned(),
    };
    if elo > 0 { format!("{name} ({elo})") } else { name }
}

/// « Nom de l'ouverture (ECO) » : le nom reconnu par position (celui de l'en-tête, sinon calculé sur la ligne
/// principale pour une partie hors base), traduit dans la langue de l'interface s'il existe en traduction.
fn opening_line(g: &Game, lang: Lang) -> String {
    use crate::storage::openings;
    let valid = |e: &str| !e.is_empty() && e != "?";
    let mut name = g.header.opening.clone();
    let mut eco = if valid(&g.header.eco) { g.header.eco.clone() } else { String::new() };
    if name.is_empty() {
        let hashes = std::iter::once(0usize)
            .chain(std::iter::successors(g.nodes[0].children.first().map(|&c| c as usize), |&c| g.nodes[c].children.first().map(|&c| c as usize)))
            .filter_map(|i| crate::parser::position_from_fen(&g.nodes[i].fen).ok())
            .map(|pos| openings::hash(&pos));
        let found = openings::recognize(hashes);
        if let Some(op) = openings::table().get(found.id) {
            name = op.name.clone();
            if eco.is_empty() {
                eco = crate::parser::fields::format_eco(op.eco);
            }
        }
    }
    if !name.is_empty() {
        if let Some(t) = openings::table().names(lang).and_then(|m| m.get(&name)) {
            name = t.clone();
        }
        name = openings::without_repeats(&name);
    }
    match (name.is_empty(), eco.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("({eco})"),
        (false, true) => name,
        (false, false) => format!("{name} ({eco})"),
    }
}

/// Un commentaire qui contient le bilan (« Bilan : • point • point ») en paragraphes : le texte qui précède,
/// le titre, puis chaque point sur sa ligne.
fn split_summary(text: &str, lang: Lang) -> Vec<String> {
    let head = format!("{} : •", crate::ai::comments::summary_label(lang));
    let Some(i) = text.find(&head) else { return vec![text.to_owned()] };
    let mut out = Vec::new();
    let before = text[..i].trim();
    if !before.is_empty() {
        out.push(before.to_owned());
    }
    out.push(format!("{} :", crate::ai::comments::summary_label(lang)));
    let points = &text[i + head.len() - '•'.len_utf8()..];
    out.extend(points.split('•').map(str::trim).filter(|p| !p.is_empty()).map(|p| format!("• {p}")));
    out
}

/// Le livre d'une partie, avec les seuls diagrammes marqués `[#]`.
pub fn from_game(g: &Game, lang: Lang) -> Book {
    from_game_with(g, lang, &super::diagrams::marked(g))
}

/// Le livre d'une partie : ligne principale en blocs de coups, commentaires, variantes, et un diagramme
/// après chaque nœud de la ligne principale présent dans `diagrams` (voir `diagrams::choose`).
pub fn from_game_with(g: &Game, lang: Lang, diagrams: &std::collections::BTreeSet<usize>) -> Book {
    let n = &g.nodes;
    let h = &g.header;
    let mut items = Vec::new();
    let mut block: Vec<Mv> = Vec::new();

    // Commentaire de la position de départ = introduction de la partie (`Book.intro`), pas un premier `Item::Comment`.
    let (intro, _) = clean_all(&n[0].comments_after);
    let mut cur = 0usize;
    while let Some(&c) = n[cur].children.first() {
        let c = c as usize;
        let node = &n[c];
        let (before, _) = clean_all(&node.comments_before);
        if !before.is_empty() {
            flush(&mut items, &mut block);
            items.push(Item::Comment(before));
        }
        block.push(mv(node, block.is_empty()));
        let (after, _) = clean_all(&node.comments_after);
        let diag = diagrams.contains(&c);
        let alts = &n[cur].children[1..];
        if !after.is_empty() || !alts.is_empty() || diag {
            flush(&mut items, &mut block);
            if !after.is_empty() {
                items.extend(split_summary(&after, lang).into_iter().map(Item::Comment));
            }
            for &a in alts {
                items.push(Item::Variation(var_line(n, a as usize)));
            }
            if diag {
                items.push(Item::Diagram { fen: node.fen.clone(), caption: caption(node, lang) });
            }
        }
        cur = c;
    }
    flush(&mut items, &mut block);

    let title = format!("{} – {}", h.white, h.black);
    let subtitle = [h.event.as_str(), h.site.as_str(), h.date.as_str()]
        .iter()
        .filter(|s| !s.is_empty() && **s != "?" && **s != "????.??.??")
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    Book {
        running_head: title.clone(),
        title,
        subtitle,
        notes: String::new(),
        white: player_line(&h.white, h.white_elo),
        black: player_line(&h.black, h.black_elo),
        opening: opening_line(g, lang),
        intro,
        items,
        result: h.result.clone(),
        lang,
    }
}

// --- Morceaux imprimables ---------------------------------------------------------------------------------------

/// Morceau de texte imprimé : texte brut, figurine (lettre anglaise de pièce) ou espace fine insécable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seg {
    Text(String),
    Fig(char),
    /// Signe d'évaluation (NAG) : son écriture Unicode ; `cb_sign` donne son caractère dans FigurineCB.
    Sign(String),
    Thin,
}

pub(crate) fn push_text(segs: &mut Vec<Seg>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(Seg::Text(t)) = segs.last_mut() {
        t.push_str(s);
    } else {
        segs.push(Seg::Text(s.to_owned()));
    }
}

/// SAN anglais : lettres de pièces en figurines, `O-O` en `0-0`.
pub(crate) fn san_segs(san: &str) -> Vec<Seg> {
    let san = san.replace("O-O-O", "0-0-0").replace("O-O", "0-0");
    let mut segs = Vec::new();
    for c in san.chars() {
        if "KQRBN".contains(c) {
            segs.push(Seg::Fig(c));
        } else {
            push_text(&mut segs, c.encode_utf8(&mut [0u8; 4]));
        }
    }
    segs
}

/// Lettre de pièce écrite dans la langue de l'interface -> lettre anglaise (fr R D T F C, en K Q R B N, tr Ş V K F A).
pub(crate) fn piece_letter(lang: Lang, c: char) -> Option<char> {
    let table: [(char, char); 5] = match lang {
        Lang::Fr => [('R', 'K'), ('D', 'Q'), ('T', 'R'), ('F', 'B'), ('C', 'N')],
        Lang::En => [('K', 'K'), ('Q', 'Q'), ('R', 'R'), ('B', 'B'), ('N', 'N')],
        Lang::Tr => [('Ş', 'K'), ('V', 'Q'), ('K', 'R'), ('F', 'B'), ('A', 'N')],
    };
    table.iter().find(|(l, _)| *l == c).map(|(_, e)| *e)
}

/// `x?[a-h][1-8]`
fn square_follows(r: &[char]) -> bool {
    let j = usize::from(r.first() == Some(&'x'));
    matches!(r.get(j), Some('a'..='h')) && matches!(r.get(j + 1), Some('1'..='8'))
}

/// `[a-h1-8]?x?[a-h][1-8]` : ce qui suit la lettre d'une pièce dans un coup.
fn move_follows(r: &[char]) -> bool {
    square_follows(r) || (matches!(r.first(), Some('a'..='h' | '1'..='8')) && square_follows(&r[1..]))
}

/// Typographie française : espaces insécables avant `:`, dans les guillemets, après `env.`, fine avant `; ! ?`.
pub(crate) fn french_punct(text: &str) -> Vec<Seg> {
    let mut segs = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let next = chars.get(j).copied();
            let after_open = buf.ends_with('«') || buf.ends_with("env.");
            if next == Some(':') || next == Some('»') || after_open {
                buf.push('\u{a0}');
            } else if matches!(next, Some(';' | '!' | '?')) && !buf.is_empty() {
                push_text(&mut segs, &std::mem::take(&mut buf));
                segs.push(Seg::Thin);
            } else {
                buf.push(' ');
            }
            i = j;
        } else {
            buf.push(c);
            i += 1;
        }
    }
    push_text(&mut segs, &buf);
    segs
}

/// Commentaire : `O-O` en `0-0`, références de coups (lettres de la langue) en figurines, ponctuation française.
pub(crate) fn comment_segs(text: &str, lang: Lang) -> Vec<Seg> {
    let text = text.replace("O-O-O", "0-0-0").replace("O-O", "0-0");
    let pieces = if lang == Lang::Fr { french_punct(&text) } else { vec![Seg::Text(text)] };
    let mut out = Vec::new();
    for seg in pieces {
        let Seg::Text(t) = seg else {
            out.push(seg);
            continue;
        };
        let chars: Vec<char> = t.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            let prev_ok = i == 0 || !chars[i - 1].is_alphabetic();
            match piece_letter(lang, c) {
                Some(e) if prev_ok && move_follows(&chars[i + 1..]) => out.push(Seg::Fig(e)),
                _ => push_text(&mut out, c.encode_utf8(&mut [0u8; 4])),
            }
        }
    }
    out
}

/// Signes Unicode des NAG et leur caractère dans la police FigurineCB (table `OTHER_NAGS` de `notation.ts`).
/// « = » et « +− / −+ » n'ont pas de caractère FigurineCB : ils restent du texte.
const CB_SIGNS: &[(&str, &str)] = &[
    ("=∞", "©"), ("□", "™"), ("∞", "÷"), ("⩲", "²"), ("⩱", "³"), ("±", "±"), ("∓", "µ"), ("⨀", "‡"), ("⟳", "‰"),
    ("↑", "ƒ"), ("→", "‚"), ("⇆", "„"), ("⊕", "“"), ("∆", "…"), ("∇", "\u{81}"), ("⌓", "¹"), ("≤", "‹"),
];

/// Caractère FigurineCB d'un signe Unicode de NAG, s'il en a un.
pub(crate) fn cb_sign(u: &str) -> Option<&'static str> {
    CB_SIGNS.iter().find(|(k, _)| *k == u).map(|(_, v)| *v)
}

/// Les NAG imprimés d'un coup (« !?⩲ ») en morceaux : texte pour « !? », signe pour chaque signe de `CB_SIGNS`.
fn nag_segs(nags: &str, segs: &mut Vec<Seg>) {
    let mut rest = nags;
    while let Some(c) = rest.chars().next() {
        let hit = CB_SIGNS.iter().find(|(k, _)| rest.starts_with(k));
        match hit {
            Some((k, _)) => {
                segs.push(Seg::Sign((*k).to_owned()));
                rest = &rest[k.len()..];
            }
            None => {
                push_text(segs, c.encode_utf8(&mut [0u8; 4]));
                rest = &rest[c.len_utf8()..];
            }
        }
    }
}

pub(crate) fn mv_segs(m: &Mv) -> Vec<Seg> {
    let mut segs = Vec::new();
    push_text(&mut segs, &m.num);
    segs.extend(san_segs(&m.san));
    nag_segs(&m.nags, &mut segs);
    segs
}

/// Les éléments d'une variante : un par coup ou commentaire, parenthèses collées au voisin. Le booléen vaut
/// vrai pour un coup : numéro et coup y restent insécables.
pub(crate) fn var_items(toks: &[VarTok], lang: Lang) -> Vec<(bool, Vec<Seg>)> {
    let mut items: Vec<(bool, Vec<Seg>)> = Vec::new();
    let mut pending = String::new();
    for t in toks {
        let is_move = matches!(t, VarTok::Move(_));
        let mut segs = match t {
            VarTok::Move(m) => mv_segs(m),
            VarTok::Comment(c) => comment_segs(c, lang),
            VarTok::Open => {
                pending.push('(');
                continue;
            }
            VarTok::Close => {
                match items.last_mut() {
                    Some((_, last)) => push_text(last, ")"),
                    None => items.push((false, vec![Seg::Text(")".into())])),
                }
                continue;
            }
        };
        if !pending.is_empty() {
            segs.insert(0, Seg::Text(std::mem::take(&mut pending)));
        }
        items.push((is_move, segs));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_all;

    fn game(pgn: &str) -> Game {
        let parsed = parse_all(pgn.as_bytes()).expect("lecture");
        Game::from_parsed(&parsed[0]).expect("partie")
    }

    fn moves(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .map(|i| match i {
                Item::Moves(ms) => format!("M:{}", ms.iter().map(|m| format!("{}{}{}", m.num, m.san, m.nags)).collect::<Vec<_>>().join(" ")),
                Item::Comment(c) => format!("C:{c}"),
                Item::Variation(_) => "V".into(),
                Item::Diagram { .. } => "D".into(),
            })
            .collect()
    }

    #[test]
    fn grouping_and_black_restart() {
        let g = game("1. e4 e5 2. Nf3 {bon} Nc6 3. Bb5 (3. Bc4 Bc5) a6 4. Ba4 Nf6 *");
        let b = from_game(&g, Lang::Fr);
        assert_eq!(
            moves(&b.items),
            ["M:1.e4 e5 2.Nf3", "C:bon", "M:2...Nc6 3.Bb5", "V", "M:3...a6 4.Ba4 Nf6"]
        );
        let Item::Variation(v) = &b.items[3] else { panic!() };
        assert_eq!(v[0], VarTok::Move(Mv { num: "3.".into(), san: "Bc4".into(), nags: String::new() }));
    }

    #[test]
    fn player_header_has_full_first_name_and_elo() {
        assert_eq!(player_line("Lasker, Emanuel", 0), "Emanuel Lasker");
        assert_eq!(player_line("Debailleul, P", 1970), "P Debailleul (1970)");
        assert_eq!(player_line("Stockfish", 3500), "Stockfish (3500)");
    }

    #[test]
    fn opening_line_has_name_then_eco() {
        let g = game("[White \"A, B\"]
[Black \"C\"]

1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 *");
        let o = opening_line(&g, Lang::En);
        assert!(o.starts_with("Sicilian Defense") && o.ends_with(')'), "{o}");
        let b = from_game(&g, Lang::En);
        assert_eq!((b.white.as_str(), b.black.as_str()), ("B A", "C"));
    }

    #[test]
    fn nag_signs_are_segments_with_a_figurinecb_twin() {
        let m = Mv { num: "5.".into(), san: "Nxe4".into(), nags: "!?⩲".into() };
        let segs = mv_segs(&m);
        assert_eq!(segs[segs.len() - 2..], [Seg::Text("xe4!?".into()), Seg::Sign("⩲".into())]);
        let c = Mv { num: String::new(), san: "e5".into(), nags: "=∞".into() };
        assert_eq!(mv_segs(&c).last(), Some(&Seg::Sign("=∞".into())));
        assert_eq!((cb_sign("±"), cb_sign("⩲"), cb_sign("=∞"), cb_sign("+−")), (Some("±"), Some("²"), Some("©"), None));
    }

    #[test]
    fn nags_and_nested_variation() {
        let g = game("1. e4 $1 e5 $6 (1... c5 $14 2. Nf3 (2. c3 d5) 2... d6) 2. Nf3 $3 *");
        let b = from_game(&g, Lang::Fr);
        assert_eq!(moves(&b.items), ["M:1.e4! e5?!", "V", "M:2.Nf3!!"]);
        let Item::Variation(v) = &b.items[1] else { panic!() };
        let txt: Vec<String> = v
            .iter()
            .map(|t| match t {
                VarTok::Move(m) => format!("{}{}{}", m.num, m.san, m.nags),
                VarTok::Open => "(".into(),
                VarTok::Close => ")".into(),
                VarTok::Comment(c) => c.clone(),
            })
            .collect();
        assert_eq!(txt, ["1...c5⩲", "2.Nf3", "(", "2.c3", "d5", ")", "2...d6"]);
    }

    #[test]
    fn commands_and_diagram_marker_are_stripped() {
        let g = game("1. e4 {[%clk 1:00:00] Bon [#] coup [%eval 0.3]} e5 *");
        let b = from_game(&g, Lang::En);
        assert_eq!(moves(&b.items), ["M:1.e4", "C:Bon coup", "D", "M:1...e5"]);
        let Item::Diagram { fen, caption } = &b.items[2] else { panic!() };
        assert!(fen.starts_with("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b"));
        assert_eq!(caption, "After 1.e4");
        let (t, d) = clean("[#]");
        assert!(t.is_empty() && d);
    }

    #[test]
    fn start_comment_is_the_intro_and_captions_stay_the_move() {
        let g = game("{Partie [%clk 1:00:00] décisive} 1. e4 {[#] Le pion central} e5 *");
        let b = from_game(&g, Lang::Fr);
        assert_eq!(b.intro, "Partie décisive");
        // pas répétée en premier commentaire ; le texte après `[#]` reste un commentaire, la légende reste le coup
        assert_eq!(moves(&b.items), ["M:1.e4", "C:Le pion central", "D", "M:1...e5"]);
        let Item::Diagram { caption, .. } = &b.items[2] else { panic!() };
        assert_eq!(caption, "Après 1.e4");
    }

    #[test]
    fn summary_is_split_into_title_and_bullets() {
        let v = split_summary("Fin. Bilan : • Un • Deux", Lang::Fr);
        assert_eq!(v, vec!["Fin.", "Bilan :", "• Un", "• Deux"]);
        assert_eq!(split_summary("Rien", Lang::Fr), vec!["Rien"]);
    }

    #[test]
    fn figurines_in_comments_per_language() {
        let fig = |c: char| Seg::Fig(c);
        let t = |s: &str| Seg::Text(s.into());
        assert_eq!(comment_segs("Après Cf3 et Dxd5, O-O", Lang::Fr), [t("Après "), fig('N'), t("f3 et "), fig('Q'), t("xd5, 0-0")]);
        assert_eq!(comment_segs("Dame et Ca", Lang::Fr), [t("Dame et Ca")]);
        assert_eq!(comment_segs("After Nf3 then Qxd5", Lang::En), [t("After "), fig('N'), t("f3 then "), fig('Q'), t("xd5")]);
        assert_eq!(comment_segs("Şe2 ve Af3", Lang::Tr), [fig('K'), t("e2 ve "), fig('N'), t("f3")]);
        assert_eq!(comment_segs("env. 5 : oui !", Lang::Fr), [t("env.\u{a0}5\u{a0}: oui"), Seg::Thin, t("!")]);
        assert_eq!(san_segs("Nbxd7+"), [fig('N'), t("bxd7+")]);
    }
}
