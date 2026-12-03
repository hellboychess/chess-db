//! Livre imprimable d'une partie : un modèle neutre (`Book`) construit depuis l'arbre des coups, puis une
//! source Typst (`to_typst`) qui reprend la mise en page `layout.typ` (coups groupés, commentaires,
//! variantes en une ligne, diagrammes). Tout texte est écrit en chaîne Typst : seuls `\` et `"` sont échappés.

use crate::i18n::Lang;
use crate::parser::tree::MoveNode;
use crate::storage::Game;

const LAYOUT: &str = include_str!("layout.typ");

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
    /// Texte d'introduction (vide pour l'instant).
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
pub(super) fn clean_all(list: &[String]) -> (String, bool) {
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

    let (intro, _) = clean_all(&n[0].comments_after);
    if !intro.is_empty() {
        items.push(Item::Comment(intro));
    }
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
                items.push(Item::Comment(after));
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
    let mut notes = Vec::new();
    if h.white_elo > 0 || h.black_elo > 0 {
        notes.push(format!("{} – {}", h.white_elo, h.black_elo));
    }
    if !h.eco.is_empty() {
        notes.push(h.eco.clone());
    }
    Book {
        running_head: title.clone(),
        title,
        subtitle,
        notes: notes.join(" · "),
        intro: String::new(),
        items,
        result: h.result.clone(),
        lang,
    }
}

// --- Typst ---------------------------------------------------------------------------------------

/// Morceau de texte imprimé : texte brut, figurine (lettre anglaise de pièce) ou espace fine insécable.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    Text(String),
    Fig(char),
    Thin,
}

fn push_text(segs: &mut Vec<Seg>, s: &str) {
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
fn san_segs(san: &str) -> Vec<Seg> {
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
fn piece_letter(lang: Lang, c: char) -> Option<char> {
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
fn french_punct(text: &str) -> Vec<Seg> {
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
fn comment_segs(text: &str, lang: Lang) -> Vec<Seg> {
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

/// Chaîne littérale Typst : seuls `\` et `"` sont échappés.
fn lit(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Contenu Typst `[#"…"#fig("K")…]` d'une suite de morceaux.
fn content(segs: &[Seg]) -> String {
    let mut o = String::from("[");
    for s in segs {
        match s {
            Seg::Text(t) => {
                o.push('#');
                o.push_str(&lit(t));
            }
            Seg::Fig(c) => o.push_str(&format!("#fig(\"{c}\")")),
            Seg::Thin => o.push_str("#h(0.17em)"),
        }
    }
    o.push(']');
    o
}

fn mv_segs(m: &Mv) -> Vec<Seg> {
    let mut segs = Vec::new();
    push_text(&mut segs, &m.num);
    segs.extend(san_segs(&m.san));
    push_text(&mut segs, &m.nags);
    segs
}

/// Les éléments d'une variante : un par coup ou commentaire, parenthèses collées au voisin.
fn var_items(toks: &[VarTok], lang: Lang) -> Vec<Vec<Seg>> {
    let mut items: Vec<Vec<Seg>> = Vec::new();
    let mut pending = String::new();
    for t in toks {
        let mut segs = match t {
            VarTok::Move(m) => mv_segs(m),
            VarTok::Comment(c) => comment_segs(c, lang),
            VarTok::Open => {
                pending.push('(');
                continue;
            }
            VarTok::Close => {
                match items.last_mut() {
                    Some(last) => push_text(last, ")"),
                    None => items.push(vec![Seg::Text(")".into())]),
                }
                continue;
            }
        };
        if !pending.is_empty() {
            segs.insert(0, Seg::Text(std::mem::take(&mut pending)));
        }
        items.push(segs);
    }
    items
}

/// Source Typst du livre : `layout.typ` puis les appels `#coups`, `#comm`, `#vari`, `#diag`, `#resultat`.
pub fn to_typst(book: &Book, figurinecb: bool) -> String {
    let lang = match book.lang {
        Lang::Fr => "fr",
        Lang::En => "en",
        Lang::Tr => "tr",
    };
    let mut o = format!("#let figurinecb = {figurinecb}\n");
    o.push_str(LAYOUT);
    o.push_str(&format!(
        "\n#show: livre.with(lang: {}, head: {}, title: {}, subtitle: {}, notes: {}, intro: {})\n",
        lit(lang),
        lit(&book.running_head),
        lit(&book.title),
        lit(&book.subtitle),
        lit(&book.notes),
        lit(&book.intro),
    ));
    items_typst(book, &mut o);
    o
}

/// Les appels `#coups`, `#comm`, `#vari`, `#diag`, `#resultat` d'un livre.
fn items_typst(book: &Book, o: &mut String) {
    for item in &book.items {
        match item {
            Item::Moves(ms) => {
                let args: Vec<String> = ms.iter().map(|m| content(&mv_segs(m))).collect();
                o.push_str(&format!("#coups({})\n", args.join(", ")));
            }
            Item::Comment(c) => o.push_str(&format!("#comm({})\n", content(&comment_segs(c, book.lang)))),
            Item::Variation(toks) => {
                let args: Vec<String> = var_items(toks, book.lang).iter().map(|s| content(s)).collect();
                o.push_str(&format!("#vari({})\n", args.join(", ")));
            }
            Item::Diagram { fen, caption } => {
                o.push_str(&format!("#diag({}, {})\n", lit(fen), lit(caption)));
            }
        }
    }
    o.push_str(&format!("#resultat({})\n", lit(&book.result)));
}

/// Source Typst de plusieurs parties : page de titre (`title`, `subtitle`), puis les parties à la suite,
/// sans saut de page, chacune sous son en-tête.
pub fn books_typst(books: &[Book], title: &str, subtitle: &str, figurinecb: bool) -> String {
    let lang = match books.first().map(|b| b.lang).unwrap_or(Lang::En) {
        Lang::Fr => "fr",
        Lang::En => "en",
        Lang::Tr => "tr",
    };
    let mut o = format!("#let figurinecb = {figurinecb}\n");
    o.push_str(LAYOUT);
    o.push_str(&format!(
        "\n#show: livre.with(lang: {}, head: {}, title: {}, subtitle: {}, notes: \"\", intro: \"\")\n#pagebreak()\n",
        lit(lang),
        lit(title),
        lit(title),
        lit(subtitle),
    ));
    for b in books {
        o.push_str(&format!("#entete({}, {}, {})\n", lit(&b.title), lit(&b.subtitle), lit(&b.notes)));
        items_typst(b, &mut o);
    }
    o
}

/// PDF de plusieurs parties en une seule compilation (voir `books_typst`).
pub fn books_pdf(books: &[Book], title: &str, subtitle: &str) -> Result<Vec<u8>, String> {
    let cb = !super::fonts::figurinecb_embeddable().is_empty();
    super::compile_pdf(&books_typst(books, title, subtitle, cb))
}

/// PDF d'un livre (FigurineCB utilisée seulement si elle est installée et incorporable).
pub fn book_pdf(book: &Book) -> Result<Vec<u8>, String> {
    let cb = !super::fonts::figurinecb_embeddable().is_empty();
    super::compile_pdf(&to_typst(book, cb))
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

    #[test]
    fn escaping_survives_and_compiles() {
        let raw = "q \" b \\ # $ * _ [ ] @ < > `x` / ~ -";
        let book = Book {
            title: "T \"x\" \\ #".into(),
            subtitle: "s".into(),
            running_head: "r".into(),
            notes: "n".into(),
            intro: String::new(),
            items: vec![Item::Moves(vec![Mv { num: "1.".into(), san: "e4".into(), nags: String::new() }]), Item::Comment(raw.into())],
            result: "*".into(),
            lang: Lang::En,
        };
        let src = to_typst(&book, false);
        assert!(src.contains(&format!("#{}", lit(raw))));
        assert!(src.contains("q \\\" b \\\\ # $ * _ [ ] @ < > `x` / ~ -"));
        let pdf = super::super::compile_pdf(&src).expect("compile");
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn fixture_game_makes_a_pdf() {
        let pgn = include_str!("testdata/fixture.pgn");
        let g = game(pgn);
        let b = from_game_with(&g, Lang::Fr, &crate::print::diagrams::choose(&g, None));
        assert!(b.items.iter().any(|i| matches!(i, Item::Diagram { .. })));
        let nested = b.items.iter().any(|i| match i {
            Item::Variation(v) => v.contains(&VarTok::Open),
            _ => false,
        });
        assert!(nested, "variante imbriquée attendue");
        let src = to_typst(&b, false);
        assert!(!src.contains("%clk") && !src.contains("%eval"));
        assert!(src.contains("#fig(\"N\")"));
        let pdf = book_pdf(&b).expect("compile");
        assert!(pdf.starts_with(b"%PDF"));
        if let Ok(out) = std::env::var("T3_PDF_OUT") {
            std::fs::write(out, &pdf).expect("écriture du PDF");
        }
    }
}
