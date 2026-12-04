//! Rendu HTML d'un ou de plusieurs livres, sur le modèle d'un livre imprimé (A4, EB Garamond 11 pt, deux colonnes
//! sans filet, texte justifié sans alinéa, coups de la partie en gras sans empattement, variantes en romain,
//! en-tête de partie : joueurs en gras, lieu, ouverture en italique, numéro de page en bas, diagrammes en SVG en ligne). Tout texte est échappé ; le titre courant l'est en chaîne CSS.

use std::sync::OnceLock;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use super::board_svg::board_svg;
use super::book::{cb_sign, comment_segs, mv_segs, var_items, Book, Item, Seg};
use super::fonts;
use crate::i18n::Lang;

/// Largeur maximale d'un diagramme, en cm (une colonne).
const MAX_DIAGRAM_CM: f32 = 8.05;

/// Séparation des coups : une espace ordinaire (élargie par `word-spacing` dans `.moves` et `.var` ; elle se replie
/// en fin et début de ligne, donc aucune ligne ne commence par une espace).
const SEP: &str = " ";

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

fn fig_char(c: char, cb: bool) -> char {
    match (cb, c) {
        (true, 'K') => '¢',
        (true, 'Q') => '£',
        (true, 'R') => '¦',
        (true, 'B') => '¥',
        (true, 'N') => '¤',
        (false, 'K') => '♔',
        (false, 'Q') => '♕',
        (false, 'R') => '♖',
        (false, 'B') => '♗',
        _ => '♘',
    }
}

fn segs_html(segs: &[Seg], cb: bool) -> String {
    let mut o = String::new();
    for s in segs {
        match s {
            Seg::Text(t) => o.push_str(&esc(t)),
            Seg::Fig(c) => {
                o.push_str("<span class=\"fig\">");
                o.push(fig_char(*c, cb));
                o.push_str("</span>");
            }
            Seg::Sign(u) => match cb.then(|| cb_sign(u)).flatten() {
                Some(c) => {
                    o.push_str("<span class=\"fig\">");
                    o.push_str(&esc(c));
                    o.push_str("</span>");
                }
                None => o.push_str(&esc(u)),
            },
            Seg::Thin => o.push('\u{202f}'),
        }
    }
    o
}

/// Les `@font-face` des polices embarquées (calculés une fois).
fn shipped_faces() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| {
        let b = fonts::shipped_bytes();
        let face = |name: &str, style: &str, weight: &str, data: &[u8]| {
            format!(
                "@font-face{{font-family:\"{name}\";font-style:{style};font-weight:{weight};src:url(data:font/ttf;base64,{}) format(\"truetype\")}}\n",
                STANDARD.encode(data)
            )
        };
        let mut o = String::new();
        o.push_str(&face("EB Garamond", "normal", "400 800", b[0]));
        o.push_str(&face("EB Garamond", "italic", "400 800", b[1]));
        o.push_str(&face("Franklin Print", "normal", "400", fonts::FRANKLIN[0]));
        o.push_str(&face("Franklin Print", "italic", "400", fonts::FRANKLIN[1]));
        o.push_str(&face("Franklin Print", "normal", "700", fonts::FRANKLIN[2]));
        o.push_str(&face("Noto Sans Math", "normal", "400", b[2]));
        o.push_str(&face("DejaVu Sans", "normal", "400", b[3]));
        o
    })
}

fn css(figurinecb: Option<&[u8]>, figurinecb_bold: Option<&[u8]>) -> String {
    let mut o = String::from(shipped_faces());
    if let Some(data) = figurinecb {
        // `local("FigurineCB TimeSP")` n'est pas trouvé par Edge (T10) : fichier incorporé.
        o.push_str(&format!(
            "@font-face{{font-family:\"FigurineCB\";src:url(data:font/ttf;base64,{}) format(\"truetype\")}}\n",
            STANDARD.encode(data)
        ));
        // Face grasse de FigurineCB pour les coups en gras (sinon Edge épaissit le romain) ; pas dans les tests.
        if let Some(bold) = figurinecb_bold {
            o.push_str(&format!(
                "@font-face{{font-family:\"FigurineCB\";font-weight:700;src:url(data:font/ttf;base64,{}) format(\"truetype\")}}\n",
                STANDARD.encode(bold)
            ));
        }
        o.push_str(".fig{font-family:\"FigurineCB\"}\n");
    } else {
        // Sans FigurineCB : les figurines Unicode sont plus petites que les lettres ; on les agrandit sans toucher à l'interligne.
        o.push_str(".fig{font-family:\"DejaVu Sans\";font-weight:400;font-size:1.2em;line-height:0}\n");
    }
    o.push_str(
        "@page{size:A4;margin:2cm 1.9cm 2.4cm 1.9cm;@bottom-center{content:counter(page);font:9pt \"EB Garamond\",serif;vertical-align:top;padding-top:0.6cm}}\n\
         html{font:11pt/14.4pt \"EB Garamond\",\"Noto Sans Math\",\"DejaVu Sans\",serif;font-variant-numeric:lining-nums}\n\
         body{margin:0}\n\
         /* Edge n'a pas de césure française (testé T10) : pas de césure, texte justifié */\n\
         body{hyphens:manual;text-align:justify}\n\
         p{margin:0;text-indent:0}\n\
         .cols{column-count:2;column-gap:6.3mm;column-rule:none}\n\
         .sans{font-family:\"Franklin Print\",Arial,\"DejaVu Sans\",sans-serif;font-synthesis:none}\n\
         .moves,.result,.gh .p{font-family:\"Franklin Print\",Arial,\"DejaVu Sans\",sans-serif;font-weight:700;font-synthesis:none}\n\
         .moves{font-size:10pt;line-height:14.5pt;word-spacing:0.25em;text-align:justify;text-align-last:left;margin:3pt 0}\n\
         .nb{white-space:nowrap}\n\
         .comm{margin:0}\n\
         .var{margin:0;word-spacing:0.25em;text-align:justify;text-align-last:left}\n\
         figure.diag{text-align:center;margin:8pt 0;break-inside:avoid}\n\
         figure.diag svg{display:block;margin:0 auto}\n\
         figure.diag figcaption{margin-top:2pt;font-style:italic;font-size:9pt}\n\
         figure.diag figcaption .fig{font-style:normal}\n\
         .result{font-size:10pt;line-height:14.5pt;margin:3pt 0}\n\
         .title{text-align:center;margin-bottom:10pt}\n\
         .title h1{font-size:20pt;line-height:24pt;font-weight:700;margin:0}\n\
         .title .rule{width:55%;margin:5pt auto 6pt auto;height:1.8pt;border-top:0.8pt solid #000;border-bottom:0.4pt solid #000}\n\
         .title .sub{font-size:12pt;margin:0}\n\
         .sep{width:40%;margin:12pt auto 0 auto;border-top:0.6pt solid #000;height:0;break-after:avoid}\n\
         .gh{margin:14pt 0 10pt 0;break-inside:avoid;break-after:avoid;text-align:left;font-family:\"Franklin Print\",Arial,\"DejaVu Sans\",sans-serif;font-size:11pt;line-height:15.5pt;font-synthesis:none}\n\
         .cols.pg{break-before:page}\n\
         .cols>.gh:first-child{margin-top:0}\n\
         .gh p{margin:0}\n\
         .gh .s,.gh .o{font-size:9pt;line-height:12pt;overflow-wrap:anywhere}\n\
         .gh .o{font-style:italic}\n",
    );
    o
}

fn title_block(title: &str, subtitle: &str, notes: &str) -> String {
    let mut o = format!("<div class=\"title\"><h1>{}</h1><div class=\"rule\"></div><p class=\"sub\">{}</p>", esc(title), esc(subtitle));
    if !notes.is_empty() {
        o.push_str(&format!("<p class=\"notes\">{}</p>", esc(notes)));
    }
    o.push_str("</div>\n");
    o
}

/// En-tête d'une partie : « Partie n » (sélection seulement), Blanc et Noir en gras avec leur Elo, lieu et date,
/// puis l'ouverture en italique avec son code ECO.
fn game_header(b: &Book, number: Option<usize>) -> String {
    let mut o = String::from("<div class=\"gh\">");
    if let Some(n) = number {
        let word = match b.lang {
            Lang::Fr => "Partie",
            Lang::En => "Game",
            Lang::Tr => "Oyun",
        };
        o.push_str(&format!("<p class=\"g\">{word} {n}</p>"));
    }
    if !b.white.is_empty() || !b.black.is_empty() {
        o.push_str(&format!("<p class=\"p\">{}</p><p class=\"p\">{}</p>", esc(&b.white), esc(&b.black)));
    }
    if !b.subtitle.is_empty() {
        o.push_str(&format!("<p class=\"s\">{}</p>", esc(&b.subtitle)));
    }
    if !b.opening.is_empty() {
        o.push_str(&format!("<p class=\"o\">{}</p>", esc(&b.opening)));
    }
    o.push_str("</div>\n");
    o
}

fn items_html(book: &Book, cb: bool, width_cm: f32, o: &mut String) {
    // Introduction de la partie, dans le style des commentaires (partie seule comme sélection).
    if !book.intro.is_empty() {
        o.push_str(&format!("<p class=\"comm\">{}</p>\n", segs_html(&comment_segs(&book.intro, book.lang), cb)));
    }
    for item in &book.items {
        match item {
            Item::Moves(ms) => {
                let v: Vec<String> = ms.iter().map(|m| format!("<span class=\"nb\">{}</span>", segs_html(&mv_segs(m), cb))).collect();
                o.push_str(&format!("<p class=\"moves\">{}</p>\n", v.join(SEP)));
            }
            Item::Comment(c) => o.push_str(&format!("<p class=\"comm\">{}</p>\n", segs_html(&comment_segs(c, book.lang), cb))),
            Item::Variation(toks) => {
                let v: Vec<String> = var_items(toks, book.lang)
                    .iter()
                    .map(|(is_move, s)| if *is_move { format!("<span class=\"nb\">{}</span>", segs_html(s, cb)) } else { segs_html(s, cb) })
                    .collect();
                o.push_str(&format!("<p class=\"var\">{}</p>\n", v.join(SEP)));
            }
            Item::Diagram { fen, caption } => {
                let svg = board_svg(fen).unwrap_or_default().replacen("<svg ", &format!("<svg width=\"{width_cm}cm\" height=\"{width_cm}cm\" "), 1);
                o.push_str(&format!("<figure class=\"diag\">{svg}<figcaption>{}</figcaption></figure>\n", segs_html(&comment_segs(caption, book.lang), cb)));
            }
        }
    }
    o.push_str(&format!("<p class=\"result\">{}</p>\n", esc(&book.result.replace("1/2-1/2", "½-½"))));
}

/// Document HTML des livres : une partie sans titre = la mise en page d'une partie ; sinon bloc de titre
/// (avec `subtitle`) en tête de page 1, puis les parties à la suite sous leur en-tête. `diagram_width_cm` : largeur des diagrammes.
pub fn books_html(books: &[Book], title: Option<&str>, subtitle: Option<&str>, diagram_width_cm: Option<f32>) -> String {
    books_html_with(books, title, subtitle, diagram_width_cm, fonts::figurinecb_bytes())
}

/// Comme `books_html`, avec les choix de l'utilisateur : `page_per_game` commence chaque partie sur une nouvelle
/// page ; `figurine_font` : `"auto"`, `"unicode"` ou une famille FigurineCB (voir `fonts::figurinecb_choice`).
pub fn books_html_layout(
    books: &[Book],
    title: Option<&str>,
    subtitle: Option<&str>,
    diagram_width_cm: Option<f32>,
    page_per_game: bool,
    figurine_font: &str,
) -> String {
    let (regular, bold) = fonts::figurinecb_choice(figurine_font);
    books_html_full(books, title, subtitle, diagram_width_cm, regular, bold, page_per_game)
}

fn books_html_with(books: &[Book], title: Option<&str>, subtitle: Option<&str>, diagram_width_cm: Option<f32>, figurinecb: Option<&[u8]>) -> String {
    books_html_full(books, title, subtitle, diagram_width_cm, figurinecb, None, false)
}

fn books_html_full(
    books: &[Book],
    title: Option<&str>,
    subtitle: Option<&str>,
    diagram_width_cm: Option<f32>,
    figurinecb: Option<&[u8]>,
    figurinecb_bold: Option<&[u8]>,
    page_per_game: bool,
) -> String {
    let cb = figurinecb.is_some();
    let width = diagram_width_cm.unwrap_or(MAX_DIAGRAM_CM).clamp(1.0, MAX_DIAGRAM_CM);
    let lang = match books.first().map(|b| b.lang).unwrap_or(Lang::En) {
        Lang::Fr => "fr",
        Lang::En => "en",
        Lang::Tr => "tr",
    };
    let single = books.len() == 1 && title.is_none();
    let head = if single { books[0].running_head.as_str() } else { title.unwrap_or("") };
    let mut o = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{}</title>\n<style>\n{}</style></head><body>\n",
        esc(head),
        css(figurinecb, figurinecb_bold)
    );
    if single {
        let b = &books[0];
        o.push_str("<div class=\"cols\">\n");
        o.push_str(&game_header(b, None));
        items_html(b, cb, width, &mut o);
    } else {
        // Bloc de titre pleine largeur en tête de la page 1 (hors des colonnes), parties à la suite en 2 colonnes.
        o.push_str(&title_block(title.unwrap_or(""), subtitle.unwrap_or(""), ""));
        if !page_per_game {
            o.push_str("<div class=\"cols\">\n");
        }
        for (i, b) in books.iter().enumerate() {
            if page_per_game {
                // Un conteneur à deux colonnes par partie ; chacun, sauf le premier, commence une page.
                o.push_str(if i == 0 { "<div class=\"cols\">\n" } else { "</div>\n<div class=\"cols pg\">\n" });
            } else if i > 0 {
                o.push_str("<div class=\"sep\"></div>\n"); // filet entre deux parties, jamais après la dernière
            }
            o.push_str(&game_header(b, Some(i + 1)));
            items_html(b, cb, width, &mut o);
        }
    }
    o.push_str("</div>\n</body></html>\n");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_all;
    use crate::print::book::{from_game_with, Mv};
    use crate::print::diagrams::choose;
    use crate::storage::Game;

    fn mv(num: &str, san: &str) -> Mv {
        Mv { num: num.into(), san: san.into(), nags: String::new() }
    }

    fn book(title: &str, items: Vec<Item>) -> Book {
        Book {
            title: title.into(),
            subtitle: "sub".into(),
            running_head: "head".into(),
            notes: String::new(),
            white: "Emanuel Lasker (2800)".into(),
            black: "William Napier".into(),
            opening: "Sicilian Defense: Dragon Variation (B70)".into(),
            intro: String::new(),
            items,
            result: "*".into(),
            lang: Lang::Fr,
        }
    }

    #[test]
    fn escapes_title_comment_and_caption() {
        let raw = "a & b < c > d \"q\"";
        let b = book(raw, vec![Item::Comment(raw.into()), Item::Diagram { fen: "8/8/8/8/8/8/8/8 w - - 0 1".into(), caption: raw.into() }]);
        let h = books_html_with(&[b], None, None, None, None);
        let e = "a &amp; b &lt; c &gt; d &quot;q&quot;";
        assert!(h.contains("<p class=\"p\">Emanuel Lasker (2800)</p><p class=\"p\">William Napier</p>"));
        assert!(h.contains("<p class=\"o\">Sicilian Defense: Dragon Variation (B70)</p>"));
        assert!(h.contains(&format!("<p class=\"comm\">{e}</p>")));
        assert!(h.contains(&format!("<figcaption>{e}</figcaption>")));
        assert!(!h.contains("a & b"));
        let t = books_html_with(&[book("x", vec![])], Some("t</style>"), None, None, None);
        assert!(t.contains("<h1>t&lt;/style&gt;</h1>") && !t.contains("t</style>"));
    }

    #[test]
    fn moves_are_one_bold_block_in_order() {
        let b = book("t", vec![Item::Moves(vec![mv("1.", "e4"), mv("", "e5"), mv("2...", "c5")])]);
        let h = books_html_with(&[b], None, None, None, None);
        assert!(h.contains(&format!("<p class=\"moves\"><span class=\"nb\">1.e4</span>{SEP}<span class=\"nb\">e5</span>{SEP}<span class=\"nb\">2...c5</span></p>")));
        assert_eq!(h.matches("class=\"moves\"").count(), 1);
    }

    #[test]
    fn nag_signs_follow_the_figurine_font() {
        let b = book("t", vec![Item::Moves(vec![Mv { num: "5.".into(), san: "e4".into(), nags: "!?⩲".into() }])]);
        let plain = books_html_with(&[b.clone()], None, None, None, None);
        assert!(plain.contains("5.e4!?⩲"));
        let cb = books_html_with(&[b], None, None, None, Some(b"abc".as_slice()));
        assert!(cb.contains("5.e4!?<span class=\"fig\">²</span>"));
    }

    #[test]
    fn variation_moves_are_unbreakable_and_start_flush() {
        use crate::print::book::VarTok;
        let b = book("t", vec![Item::Variation(vec![VarTok::Move(mv("22.", "Nxd6")), VarTok::Move(mv("", "Rf4")), VarTok::Comment("bon coup".into())])]);
        let h = books_html_with(&[b], None, None, None, None);
        assert!(h.contains("<p class=\"var\"><span class=\"nb\">22.<span class=\"fig\">♘</span>xd6</span> <span class=\"nb\"><span class=\"fig\">♖</span>f4</span> bon coup</p>"));
        assert!(!h.contains("\"sp\""));
    }

    #[test]
    fn thin_space_is_u202f() {
        let b = book("t", vec![Item::Comment("Quoi ? Oui !".into())]);
        let h = books_html_with(&[b], None, None, None, None);
        assert!(h.contains("Quoi\u{202f}? Oui\u{202f}!"));
    }

    #[test]
    fn figurines_differ_with_figurinecb() {
        let b = book("t", vec![Item::Moves(vec![mv("1.", "Nf3")])]);
        let with = books_html_with(&[b.clone()], None, None, None, Some(b"abc".as_slice()));
        let without = books_html_with(&[b], None, None, None, None);
        assert!(with.contains("<span class=\"fig\">¤</span>f3") && with.contains("font-family:\"FigurineCB\";src:url(data:font/ttf;base64,YWJj)"));
        assert!(without.contains("<span class=\"fig\">♘</span>f3") && !without.contains("\"FigurineCB\""));
    }

    #[test]
    fn selection_has_title_block_and_headings() {
        let bs = [book("Partie A", vec![]), book("Partie B", vec![])];
        let h = books_html_with(&bs, Some("Mon titre"), Some("Mon sous-titre"), None, None);
        assert!(h.contains("<h1>Mon titre</h1>") && h.contains("Mon sous-titre") && !h.contains("titlepage") && !h.contains("break-after:page"));
        assert!(h.find("<h1>").unwrap() < h.find("<div class=\"cols\">").unwrap(), "title block above the columns");
        assert_eq!(h.matches("<div class=\"sep\">").count(), 1);
        let three = [book("A", vec![]), book("B", vec![]), book("C", vec![])];
        assert_eq!(books_html_with(&three, Some("T"), None, None, None).matches("<div class=\"sep\">").count(), 2);
        assert!(h.contains("<p class=\"g\">Partie 1</p>") && h.contains("<p class=\"g\">Partie 2</p>"));
        let one = books_html_with(&bs[..1], None, None, None, None);
        assert!(!one.contains("class=\"sep\"") && !one.contains("class=\"g\"") && !one.contains("<h1>"));
    }

    #[test]
    fn page_per_game_starts_each_game_but_the_first_on_a_new_page() {
        let three = [book("A", vec![]), book("B", vec![]), book("C", vec![])];
        let h = books_html_full(&three, Some("T"), None, None, None, None, true);
        assert_eq!(h.matches("<div class=\"cols pg\">").count(), 2);
        assert_eq!(h.matches("<div class=\"cols\">").count(), 1);
        assert_eq!(h.matches("<div class=\"cols").count(), h.matches("</div>
</body>").count() + h.matches("</div>
<div class=\"cols pg\">").count());
        assert!(!h.contains("class=\"sep\"") && h.contains(".cols.pg{break-before:page}"));
        let flow = books_html_full(&three, Some("T"), None, None, None, None, false);
        assert!(!flow.contains("<div class=\"cols pg\">") && flow.matches("<div class=\"sep\">").count() == 2);
    }

    #[test]
    fn diagram_width_is_given_and_clamped() {
        let items = || vec![Item::Diagram { fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(), caption: "c".into() }];
        let w = |x: Option<f32>| books_html_with(&[book("t", items())], None, None, x, None);
        assert!(w(Some(5.0)).contains("<svg width=\"5cm\" height=\"5cm\" "));
        assert!(w(Some(20.0)).contains("<svg width=\"8.05cm\""));
        assert!(w(None).contains("<svg width=\"8.05cm\""));
    }

    fn games(pgn: &[u8]) -> Vec<Book> {
        parse_all(pgn)
            .expect("lecture")
            .iter()
            .map(|p| {
                let g = Game::from_parsed(p).expect("partie");
                from_game_with(&g, Lang::Fr, &choose(&g, None))
            })
            .collect()
    }

    #[test]
    fn fixture_intro_prints_once_before_the_moves() {
        let b = games(include_bytes!("testdata/fixture.pgn"));
        assert!(b[0].intro.starts_with("Première partie du match"));
        for h in [books_html(&b[..1], None, None, None), books_html(&[b[0].clone(), b[0].clone()], Some("S"), None, None)] {
            let i = h.find("Première partie du match").expect("intro");
            assert!(h[..i].ends_with("<p class=\"comm\">") && i < h.find("<p class=\"moves\">").unwrap());
            assert!(h[i..].contains("Cf6") || h[i..].contains("f6"));
        }
        let one = books_html(&b[..1], None, None, None);
        assert_eq!(one.matches("Première partie du match").count(), 1);
    }

    /// Écrit `one.html` (fixture) et `sel.html` (fixture + 2 parties de twic_10k) dans `$T10_OUT`.
    #[test]
    #[ignore]
    fn write_samples() {
        let out = std::path::PathBuf::from(std::env::var("T10_OUT").expect("T10_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let fixture = games(include_bytes!("testdata/fixture.pgn"));
        std::fs::write(out.join("one.html"), books_html(&fixture[..1], None, None, std::env::var("T10_WIDTH").ok().and_then(|w| w.parse().ok()))).unwrap();
        let twic = std::fs::read("../testdata/twic_10k.pgn").expect("twic_10k.pgn");
        let head = &twic[..twic.len().min(200_000)];
        let cut = String::from_utf8_lossy(head).rfind("\n[Event ").unwrap_or(head.len());
        let mut sel = fixture;
        sel.extend(games(&head[..cut]).into_iter().take(2));
        assert_eq!(sel.len(), 3);
        std::fs::write(out.join("sel.html"), books_html(&sel, Some("Sélection"), Some("Trois parties"), None)).unwrap();
    }
}
