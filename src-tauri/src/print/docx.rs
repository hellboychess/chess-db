//! Rendu DOCX d'un ou de plusieurs livres : la même mise en page que `html.rs` (A4, EB Garamond 11 pt,
//! deux colonnes, texte justifié sans alinéa, coups en gras sans empattement, en-tête de partie), en OOXML écrit à la
//! main dans le crate `zip`. Diagrammes : SVG -> PNG 300 dpi (resvg, sans texte). Polices incorporées
//! (.odttf : les 32 premiers octets du fichier XORés avec la clé GUID lue de droite à gauche).

use std::io::{Cursor, Write};
use std::sync::OnceLock;

use ttf_parser::Face;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use super::board_svg::board_svg;
use super::book::{cb_sign, comment_segs, mv_segs, var_items, Book, Item, Seg};
use super::fonts;
use crate::i18n::Lang;

/// Largeur maximale d'un diagramme, en cm (une colonne).
const MAX_DIAGRAM_CM: f32 = 8.05;
/// Résolution des diagrammes.
const DPI: f32 = 300.0;
/// Côté du SVG de `board_svg` (400 + 2 * bordure).
const SVG_SIDE: f32 = 401.76;
const EMU_PER_CM: f32 = 360_000.0;

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

const EBG: &str = "EB Garamond Print";
// Instances statiques (wght 400/700) d'EB Garamond, renommées : Word n'incorpore pas bien une police variable.
const EBG_REGULAR: &[u8] = include_bytes!("../../fonts/EBGaramondPrint-Regular.ttf");
const EBG_ITALIC: &[u8] = include_bytes!("../../fonts/EBGaramondPrint-Italic.ttf");
const EBG_BOLD: &[u8] = include_bytes!("../../fonts/EBGaramondPrint-Bold.ttf");
/// Sans empattement des coups et des en-têtes (Libre Franklin, instances statiques incorporées).
const SANS: &str = "Franklin Print";
const SANS_BOOK: &str = SANS;
const MATH: &str = "Noto Sans Math";
const DEJAVU: &str = "DejaVu Sans";

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\n' | '\r' | '\t' => o.push(' '),
            c if (c as u32) < 0x20 => {}
            _ => o.push(c),
        }
    }
    o
}

/// Les faces EB Garamond, Noto Sans Math (pour la pile de polices du CSS : première qui a le glyphe).
fn faces() -> &'static [Face<'static>; 2] {
    static F: OnceLock<[Face<'static>; 2]> = OnceLock::new();
    F.get_or_init(|| {
        let b = fonts::shipped_bytes();
        [Face::parse(EBG_REGULAR, 0).expect("EB Garamond"), Face::parse(b[2], 0).expect("Noto Sans Math")]
    })
}

fn font_for(c: char) -> &'static str {
    let f = faces();
    if c.is_whitespace() || c == '\u{2011}' || f[0].glyph_index(c).is_some() {
        EBG
    } else if f[1].glyph_index(c).is_some() {
        MATH
    } else {
        DEJAVU
    }
}

fn rfonts(name: &str) -> String {
    format!("<w:rFonts w:ascii=\"{name}\" w:hAnsi=\"{name}\" w:cs=\"{name}\" w:eastAsia=\"{name}\"/>")
}

fn run(text: &str, font: &str) -> String {
    let rpr = if font == EBG { String::new() } else { format!("<w:rPr>{}</w:rPr>", rfonts(font)) };
    // U+2011 -> <w:noBreakHyphen/> : Word ne coupe ni 0-0 ni ½-½.
    let t = esc(text).replace('\u{2011}', "</w:t><w:noBreakHyphen/><w:t xml:space=\"preserve\">");
    format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{t}</w:t></w:r>")
}

/// Texte en runs : un run par suite de caractères de même police.
fn text_runs(t: &str, nb: bool) -> String {
    let mut o = String::new();
    let mut buf = String::new();
    let mut cur = EBG;
    for c in t.chars() {
        let c = match c {
            ' ' if nb => '\u{a0}',
            '-' if nb => '\u{2011}',
            c => c,
        };
        let f = font_for(c);
        if f != cur && !buf.is_empty() {
            o.push_str(&run(&buf, cur));
            buf.clear();
        }
        cur = f;
        buf.push(c);
    }
    if !buf.is_empty() {
        o.push_str(&run(&buf, cur));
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

/// `cb` : famille de la police FigurineCB incorporée (celle du fichier : Word et LibreOffice la retrouvent par ce nom).
fn segs_runs(segs: &[Seg], cb: Option<&str>, nb: bool) -> String {
    let mut o = String::new();
    for s in segs {
        match s {
            Seg::Text(t) => o.push_str(&text_runs(t, nb)),
            Seg::Fig(c) => o.push_str(&run(&fig_char(*c, cb.is_some()).to_string(), cb.unwrap_or(DEJAVU))),
            Seg::Sign(u) => match cb.and_then(|f| cb_sign(u).map(|c| (f, c))) {
                Some((font, c)) => o.push_str(&run(c, font)),
                None => o.push_str(&text_runs(u, nb)),
            },
            Seg::Thin => o.push_str(&run("\u{202f}", EBG)),
        }
    }
    o
}

/// Un paragraphe : style, `spacing` éventuel (surcharge), `sect` (fin de section), contenu.
fn para(style: &str, spacing: &str, sect: &str, content: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{spacing}{sect}</w:pPr>{content}</w:p>")
}

/// Propriétés de section : A4, marges 2 / 2,4 / 1,9 cm (twips = cm * 567), `cols` colonnes.
fn sect_pr(kind: &str, cols: u8, hf: bool) -> String {
    let refs = if hf { "<w:headerReference w:type=\"default\" r:id=\"rIdHdr\"/><w:footerReference w:type=\"default\" r:id=\"rIdFtr\"/>" } else { "" };
    let c = if cols == 2 { "<w:cols w:num=\"2\" w:space=\"357\"/>".to_owned() } else { "<w:cols w:space=\"708\"/>".to_owned() };
    format!(
        "<w:sectPr>{refs}<w:type w:val=\"{kind}\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
         <w:pgMar w:top=\"1134\" w:right=\"1077\" w:bottom=\"1361\" w:left=\"1077\" w:header=\"737\" w:footer=\"737\" w:gutter=\"0\"/>{c}</w:sectPr>"
    )
}

struct Ctx {
    cb: Option<String>,
    width_cm: f32,
    /// PNG des diagrammes, dans l'ordre (`word/media/imageN.png`).
    media: Vec<Vec<u8>>,
}

fn png_of(fen: &str, width_cm: f32) -> Option<(Vec<u8>, u32)> {
    let svg = board_svg(fen).ok()?;
    let px = ((width_cm / 2.54 * DPI).round() as u32).max(1);
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    let s = px as f32 / SVG_SIDE;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    Some((pm.encode_png().ok()?, px))
}

fn drawing(n: usize, cm: f32) -> String {
    let e = (cm * EMU_PER_CM).round() as u64;
    format!(
        "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{e}\" cy=\"{e}\"/>\
         <wp:docPr id=\"{n}\" name=\"Diagramme {n}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
         <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic>\
         <pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"image{n}.png\"/><pic:cNvPicPr/></pic:nvPicPr>\
         <pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
         <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{e}\" cy=\"{e}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
         </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
    )
}

fn sep() -> String {
    run(" ", EBG)
}

fn items_xml(book: &Book, ctx: &mut Ctx, o: &mut String) {
    // Introduction de la partie, dans le style des commentaires (partie seule comme sélection).
    if !book.intro.is_empty() {
        o.push_str(&para("Comm", "", "", &segs_runs(&comment_segs(&book.intro, book.lang), ctx.cb.as_deref(), false)));
    }
    for item in &book.items {
        match item {
            Item::Moves(ms) => {
                let v: Vec<String> = ms
                    .iter()
                    .map(|m| {
                        // "1.d4" sans espace (comme le PDF) ; tirets insécables (0-0) dans text_runs.
                        segs_runs(&mv_segs(m), ctx.cb.as_deref(), true)
                    })
                    .collect();
                o.push_str(&para("Moves", "", "", &v.join(&sep())));
            }
            Item::Comment(c) => o.push_str(&para("Comm", "", "", &segs_runs(&comment_segs(c, book.lang), ctx.cb.as_deref(), false))),
            Item::Variation(toks) => {
                // coup = numéro, coup et signes insécables (0-0 compris) ; commentaire = texte ordinaire
                let v: Vec<String> = var_items(toks, book.lang).iter().map(|(is_move, s)| segs_runs(s, ctx.cb.as_deref(), *is_move)).collect();
                o.push_str(&para("Var", "", "", &v.join(&sep())));
            }
            Item::Diagram { fen, caption } => {
                if let Some((png, _)) = png_of(fen, ctx.width_cm) {
                    ctx.media.push(png);
                    o.push_str(&para("Diag", "", "", &drawing(ctx.media.len(), ctx.width_cm)));
                }
                o.push_str(&para("Cap", "", "", &segs_runs(&comment_segs(caption, book.lang), ctx.cb.as_deref(), false)));
            }
        }
    }
    o.push_str(&para("Res", "", "", &text_runs(&book.result.replace("1/2-1/2", "½-½"), true)));
}

/// En-tête d'une partie : « Partie n » (sélection), Blanc et Noir en gras avec leur Elo, lieu et date, ouverture en italique.
fn game_header(b: &Book, number: Option<usize>, page_break: bool, o: &mut String) {
    // Saut de page avant le premier paragraphe de l'en-tête (une partie par page).
    let mut pb = if page_break { "<w:pageBreakBefore/>" } else { "" };
    if let Some(n) = number {
        let word = match b.lang {
            Lang::Fr => "Partie",
            Lang::En => "Game",
            Lang::Tr => "Oyun",
        };
        o.push_str(&para("GhG", std::mem::take(&mut pb), "", &text_runs(&format!("{word} {n}"), false)));
    }
    if !b.white.is_empty() || !b.black.is_empty() {
        o.push_str(&para("GhP", std::mem::take(&mut pb), "", &text_runs(&b.white, false)));
        o.push_str(&para("GhP", "", "", &text_runs(&b.black, false)));
    }
    if !b.subtitle.is_empty() {
        o.push_str(&para("GhS", std::mem::take(&mut pb), "", &text_runs(&b.subtitle, false)));
    }
    if !b.opening.is_empty() {
        o.push_str(&para("GhO", std::mem::take(&mut pb), "", &text_runs(&b.opening, false)));
    }
}

/// Titre, filet double, sous-titre, notes ; `sect` ferme la section du bloc de titre.
fn title_block(title: &str, subtitle: &str, notes: &str, top_twips: u32, sect: &str, o: &mut String) {
    let sp = if top_twips > 0 { format!("<w:spacing w:before=\"{top_twips}\" w:after=\"0\" w:line=\"480\" w:lineRule=\"exact\"/>") } else { String::new() };
    o.push_str(&para("Ttl", &sp, "", &text_runs(title, false)));
    o.push_str(&para("Rule", "", "", ""));
    let last_after = "<w:spacing w:before=\"0\" w:after=\"200\" w:line=\"262\" w:lineRule=\"exact\"/>";
    if notes.is_empty() {
        o.push_str(&para("Sub", last_after, sect, &text_runs(subtitle, false)));
    } else {
        o.push_str(&para("Sub", "", "", &text_runs(subtitle, false)));
        o.push_str(&para("Notes", last_after, sect, &text_runs(notes, false)));
    }
}

fn style(id: &str, name: &str, ppr: &str, rpr: &str) -> String {
    let p = if ppr.is_empty() { String::new() } else { format!("<w:pPr>{ppr}</w:pPr>") };
    let r = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
    format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/>{p}{r}</w:style>")
}

fn spacing(before: u32, after: u32, line: u32) -> String {
    format!("<w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"{line}\" w:lineRule=\"exact\"/>")
}

fn styles_xml(lang: &str) -> String {
    let mut o = format!(
        "{DECL}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr>{}<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"{lang}\" w:eastAsia=\"{lang}\" w:bidi=\"ar-SA\"/></w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"0\" w:line=\"288\" w:lineRule=\"exact\"/></w:pPr></w:pPrDefault></w:docDefaults>\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/><w:pPr><w:jc w:val=\"both\"/></w:pPr></w:style>",
        rfonts(EBG)
    );
    let bold = "<w:b/><w:bCs/>";
    let sans = |f: &str| rfonts(f);
    o.push_str(&style("Moves", "Moves", &format!("{}<w:jc w:val=\"both\"/>", spacing(60, 60, 290)), &format!("{}{bold}<w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>", sans(SANS))));
    o.push_str(&style("Comm", "Comment", "<w:jc w:val=\"both\"/>", ""));
    o.push_str(&style("Var", "Variation", "<w:jc w:val=\"both\"/>", ""));
    o.push_str(&style("Diag", "Diagram", &format!("<w:keepNext/>{}<w:jc w:val=\"center\"/>", "<w:spacing w:before=\"120\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>"), ""));
    o.push_str(&style("Cap", "Caption", &format!("{}<w:jc w:val=\"center\"/>", spacing(40, 160, 240)), "<w:i/><w:iCs/><w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>"));
    o.push_str(&style("Ttl", "Book title", &format!("{}<w:jc w:val=\"center\"/>", spacing(0, 0, 480)), &format!("{bold}<w:sz w:val=\"40\"/><w:szCs w:val=\"40\"/>")));
    o.push_str(&style(
        "Rule",
        "Title rule",
        &format!("<w:pBdr><w:bottom w:val=\"double\" w:sz=\"6\" w:space=\"1\" w:color=\"000000\"/></w:pBdr>{}<w:ind w:left=\"2168\" w:right=\"2168\"/>", spacing(100, 120, 40)),
        "<w:sz w:val=\"4\"/><w:szCs w:val=\"4\"/>",
    ));
    o.push_str(&style("Sub", "Book subtitle", &format!("{}<w:jc w:val=\"center\"/>", spacing(0, 0, 290)), "<w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/>"));
    o.push_str(&style("Notes", "Book notes", &format!("{}<w:jc w:val=\"center\"/>", spacing(60, 0, 220)), "<w:i/><w:iCs/><w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>"));
    // Filet entre deux parties : ~40 % de la colonne (4564 tw), 0,6 pt, collé à l'en-tête suivant.
    o.push_str(&style("Sep", "Game separator", &format!("<w:keepNext/><w:pBdr><w:bottom w:val=\"single\" w:sz=\"5\" w:space=\"1\" w:color=\"000000\"/></w:pBdr>{}<w:ind w:left=\"1369\" w:right=\"1369\"/>", spacing(240, 0, 40)), "<w:sz w:val=\"4\"/><w:szCs w:val=\"4\"/>"));
    o.push_str(&style("Res", "Result", &spacing(60, 0, 290), &format!("{}{bold}<w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>", sans(SANS))));
    // En-tête de partie : sans empattement, à gauche ; « Partie n » et lieu en normal, joueurs en gras, ouverture en italique.
    let gh = |before: u32, after: u32| format!("<w:keepNext/>{}<w:jc w:val=\"left\"/>", spacing(before, after, 310));
    o.push_str(&style("GhG", "Game number", &gh(280, 0), &sans(SANS_BOOK)));
    o.push_str(&style("GhP", "Game player", &gh(0, 0), &format!("{}{bold}", sans(SANS))));
    o.push_str(&style("GhS", "Game subtitle", &gh(0, 0), &format!("{}<w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>", sans(SANS_BOOK))));
    o.push_str(&style("GhO", "Game opening", &gh(0, 200), &format!("{}<w:i/><w:iCs/><w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>", sans(SANS_BOOK))));
    o.push_str(&style("Header", "header", "<w:jc w:val=\"center\"/>", ""));
    o.push_str(&style("Footer", "footer", "<w:jc w:val=\"center\"/>", "<w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>"));
    o.push_str("</w:styles>");
    o
}

/// Clé d'obfuscation : les 32 chiffres hexadécimaux du GUID, lus de droite à gauche par octet.
fn guid_key(guid: &str) -> [u8; 16] {
    let hex: Vec<u8> = guid.bytes().filter(|b| b.is_ascii_hexdigit()).collect();
    let mut key = [0u8; 16];
    for (i, k) in key.iter_mut().enumerate() {
        let pair = std::str::from_utf8(&hex[30 - 2 * i..32 - 2 * i]).unwrap_or("00");
        *k = u8::from_str_radix(pair, 16).unwrap_or(0);
    }
    key
}

/// Les 32 premiers octets de la police XORés avec la clé (deux fois les 16 octets) ; involutif.
fn obfuscate(font: &[u8], guid: &str) -> Vec<u8> {
    let key = guid_key(guid);
    let mut o = font.to_vec();
    for (i, b) in o.iter_mut().take(32).enumerate() {
        *b ^= key[i % 16];
    }
    o
}

/// GUID stable (même police -> même clé) : CRC32 du nom et du rang, répété.
fn guid_for(name: &str, n: usize) -> String {
    let mut h = Vec::new();
    for k in 0..4u8 {
        let mut c = crc32fast::Hasher::new();
        c.update(name.as_bytes());
        c.update(&[n as u8, k]);
        h.extend_from_slice(&c.finalize().to_be_bytes());
    }
    let x: String = h.iter().map(|b| format!("{b:02X}")).collect();
    format!("{{{}-{}-{}-{}-{}}}", &x[0..8], &x[8..12], &x[12..16], &x[16..20], &x[20..32])
}

/// Nom de famille (id 1) d'un fichier de police.
fn family_of(data: &[u8]) -> String {
    Face::parse(data, 0)
        .ok()
        .and_then(|f| f.names().into_iter().find(|n| n.name_id == ttf_parser::name_id::FAMILY && n.is_unicode()).and_then(|n| n.to_string()))
        .unwrap_or_else(|| "FigurineCB".to_owned())
}

/// Les polices incorporées : (famille, balise fontTable, octets).
fn embedded_fonts(cb: Option<&'static [u8]>) -> Vec<(String, &'static str, &'static [u8])> {
    let b = fonts::shipped_bytes();
    let mut v = vec![
        (EBG.to_owned(), "embedRegular", EBG_REGULAR),
        (EBG.to_owned(), "embedItalic", EBG_ITALIC),
        (EBG.to_owned(), "embedBold", EBG_BOLD),
        (SANS.to_owned(), "embedRegular", fonts::FRANKLIN[0]),
        (SANS.to_owned(), "embedItalic", fonts::FRANKLIN[1]),
        (SANS.to_owned(), "embedBold", fonts::FRANKLIN[2]),
        (MATH.to_owned(), "embedRegular", b[2]),
        (DEJAVU.to_owned(), "embedRegular", b[3]),
    ];
    if let Some(d) = cb {
        v.push((family_of(d), "embedRegular", d));
    }
    v
}

fn put(z: &mut ZipWriter<Cursor<Vec<u8>>>, name: &str, data: &[u8]) -> Result<(), String> {
    z.start_file(name, SimpleFileOptions::default()).map_err(|e| e.to_string())?;
    z.write_all(data).map_err(|e| e.to_string())
}

/// Document DOCX des livres : même logique que `books_html` (une partie sans titre = la mise en page d'une
/// partie ; sinon bloc de titre en tête de page 1, puis les parties à la suite sous leur en-tête). `diagram_width_cm` : 1 à 8,05.
pub fn books_docx(books: &[Book], title: Option<&str>, subtitle: Option<&str>, diagram_width_cm: Option<f32>) -> Result<Vec<u8>, String> {
    books_docx_with(books, title, subtitle, diagram_width_cm, fonts::figurinecb_bytes())
}

/// Comme `books_docx`, avec les choix de l'utilisateur : `page_per_game` commence chaque partie sur une nouvelle
/// page ; `figurine_font` : `"auto"`, `"unicode"` ou une famille FigurineCB (voir `fonts::figurinecb_choice`).
pub fn books_docx_layout(
    books: &[Book],
    title: Option<&str>,
    subtitle: Option<&str>,
    diagram_width_cm: Option<f32>,
    page_per_game: bool,
    figurine_font: &str,
) -> Result<Vec<u8>, String> {
    books_docx_full(books, title, subtitle, diagram_width_cm, fonts::figurinecb_choice(figurine_font).0, page_per_game)
}

fn books_docx_with(books: &[Book], title: Option<&str>, subtitle: Option<&str>, diagram_width_cm: Option<f32>, figurinecb: Option<&'static [u8]>) -> Result<Vec<u8>, String> {
    books_docx_full(books, title, subtitle, diagram_width_cm, figurinecb, false)
}

fn books_docx_full(
    books: &[Book],
    title: Option<&str>,
    subtitle: Option<&str>,
    diagram_width_cm: Option<f32>,
    figurinecb: Option<&'static [u8]>,
    page_per_game: bool,
) -> Result<Vec<u8>, String> {
    let mut ctx = Ctx { cb: figurinecb.map(family_of), width_cm: diagram_width_cm.unwrap_or(MAX_DIAGRAM_CM).clamp(1.0, MAX_DIAGRAM_CM), media: Vec::new() };
    let lang = match books.first().map(|b| b.lang).unwrap_or(Lang::En) {
        Lang::Fr => "fr-FR",
        Lang::En => "en-US",
        Lang::Tr => "tr-TR",
    };
    let single = books.len() == 1 && title.is_none();
    let mut body = String::new();
    if single {
        let b = &books[0];
        game_header(b, None, false, &mut body);
        items_xml(b, &mut ctx, &mut body);
    } else {
        // Bloc de titre : section à une colonne, sans en-tête ni pied, close par un saut de section continu.
        title_block(title.unwrap_or(""), subtitle.unwrap_or(""), "", 0, &sect_pr("nextPage", 1, false), &mut body);
        for (i, b) in books.iter().enumerate() {
            if i > 0 && !page_per_game {
                body.push_str(&para("Sep", "", "", ""));
            }
            game_header(b, Some(i + 1), page_per_game && i > 0, &mut body);
            items_xml(b, &mut ctx, &mut body);
        }
    }
    let kind = "continuous"; // selection : le bloc de titre et les colonnes partagent la page 1
    let document = format!("{DECL}<w:document {NS}><w:body>{body}{}</w:body></w:document>", sect_pr(kind, 2, true));

    // Pas de titre courant : le livre modèle n'a que le numéro de page, en bas.
    let header = format!("{DECL}<w:hdr {NS}>{}</w:hdr>", para("Header", "", "", ""));
    let field = |s: &str| format!("<w:r><w:fldChar w:fldCharType=\"{s}\"/></w:r>");
    let footer = format!(
        "{DECL}<w:ftr {NS}>{}</w:ftr>",
        para("Footer", "", "", &format!("{}<w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>{}<w:r><w:t>1</w:t></w:r>{}", field("begin"), field("separate"), field("end")))
    );

    let fonts_list = embedded_fonts(figurinecb);
    // fontTable : une entrée par famille, ses faces incorporées (embedRegular / embedItalic).
    let mut table = format!("{DECL}<w:fonts {NS}>");
    let mut table_rels = String::new();
    let mut odttf: Vec<(String, Vec<u8>)> = Vec::new();
    let mut families: Vec<&String> = Vec::new();
    for (name, _, _) in &fonts_list {
        if !families.contains(&name) {
            families.push(name);
        }
    }
    for fam in &families {
        table.push_str(&format!("<w:font w:name=\"{fam}\"><w:charset w:val=\"00\"/><w:family w:val=\"auto\"/>"));
        for (name, tag, data) in fonts_list.iter().filter(|(n, _, _)| n == *fam) {
            let n = odttf.len() + 1;
            let guid = guid_for(name, n);
            table.push_str(&format!("<w:{tag} r:id=\"rIdFont{n}\" w:fontKey=\"{guid}\"/>"));
            table_rels.push_str(&format!("<Relationship Id=\"rIdFont{n}\" Type=\"{REL}/font\" Target=\"fonts/font{n}.odttf\"/>"));
            odttf.push((format!("word/fonts/font{n}.odttf"), obfuscate(data, &guid)));
        }
        table.push_str("</w:font>");
    }
    table.push_str("</w:fonts>");

    let settings = format!(
        "{DECL}<w:settings {NS}><w:embedTrueTypeFonts/><w:defaultTabStop w:val=\"708\"/>\
         <w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>"
    );
    let content_types = format!(
        "{DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/>\
         <Default Extension=\"odttf\" ContentType=\"application/vnd.openxmlformats-officedocument.obfuscatedFont\"/>\
         <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
         <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
         <Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>\
         <Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/>\
         <Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>\
         <Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/></Types>"
    );
    let root_rels = format!("{DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"word/document.xml\"/></Relationships>");
    let mut doc_rels = format!(
        "{DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rIdSty\" Type=\"{REL}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rIdSet\" Type=\"{REL}/settings\" Target=\"settings.xml\"/>\
         <Relationship Id=\"rIdFnt\" Type=\"{REL}/fontTable\" Target=\"fontTable.xml\"/><Relationship Id=\"rIdHdr\" Type=\"{REL}/header\" Target=\"header1.xml\"/>\
         <Relationship Id=\"rIdFtr\" Type=\"{REL}/footer\" Target=\"footer1.xml\"/>"
    );
    for n in 1..=ctx.media.len() {
        doc_rels.push_str(&format!("<Relationship Id=\"rIdImg{n}\" Type=\"{REL}/image\" Target=\"media/image{n}.png\"/>"));
    }
    doc_rels.push_str("</Relationships>");
    let font_rels = format!("{DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{table_rels}</Relationships>");

    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    put(&mut z, "[Content_Types].xml", content_types.as_bytes())?;
    put(&mut z, "_rels/.rels", root_rels.as_bytes())?;
    put(&mut z, "word/document.xml", document.as_bytes())?;
    put(&mut z, "word/_rels/document.xml.rels", doc_rels.as_bytes())?;
    put(&mut z, "word/styles.xml", styles_xml(lang).as_bytes())?;
    put(&mut z, "word/settings.xml", settings.as_bytes())?;
    put(&mut z, "word/fontTable.xml", table.as_bytes())?;
    put(&mut z, "word/_rels/fontTable.xml.rels", font_rels.as_bytes())?;
    put(&mut z, "word/header1.xml", header.as_bytes())?;
    put(&mut z, "word/footer1.xml", footer.as_bytes())?;
    for (n, png) in ctx.media.iter().enumerate() {
        put(&mut z, &format!("word/media/image{}.png", n + 1), png)?;
    }
    for (name, data) in &odttf {
        put(&mut z, name, data)?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_all;
    use crate::print::book::{from_game_with, Mv};
    use crate::print::diagrams::choose;
    use crate::storage::Game;
    use std::io::Read;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn book(title: &str, items: Vec<Item>) -> Book {
        Book {
            title: title.into(),
            subtitle: "sub".into(),
            running_head: "head".into(),
            notes: String::new(),
            white: "Emanuel Lasker (2800)".into(),
            black: "William Napier".into(),
            opening: "Sicilian Defense (B20)".into(),
            intro: String::new(),
            items,
            result: "1/2-1/2".into(),
            lang: Lang::Fr,
        }
    }

    fn sample() -> Book {
        let mut b = book(
            "t",
            vec![
                Item::Moves(vec![Mv { num: "1.".into(), san: "e4".into(), nags: String::new() }, Mv { num: String::new(), san: "Nf6".into(), nags: "!".into() }]),
                Item::Comment("Un « test » ; ok".into()),
                Item::Diagram { fen: START.into(), caption: "Diagramme".into() },
            ],
        );
        b.white = "Titre & <co>".into();
        b
    }

    fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut a = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
        (0..a.len())
            .map(|i| {
                let mut f = a.by_index(i).unwrap();
                let mut d = Vec::new();
                f.read_to_end(&mut d).unwrap();
                (f.name().unwrap().to_string(), d)
            })
            .collect()
    }

    fn part<'a>(parts: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
        &parts.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("missing {name}")).1
    }

    #[test]
    fn package_has_the_layout_parts() {
        let bytes = books_docx_with(&[sample(), sample()], Some("T"), Some("S"), None, None).unwrap();
        let parts = unzip(&bytes);
        let ct = String::from_utf8_lossy(part(&parts, "[Content_Types].xml")).into_owned();
        assert!(ct.contains("wordprocessingml.document.main+xml") && ct.contains("obfuscatedFont"));
        let doc = String::from_utf8_lossy(part(&parts, "word/document.xml")).into_owned();
        assert!(doc.contains("w:cols w:num=\"2\""));
        // titre en une colonne, puis saut de section continu (pas de saut de page) vers les 2 colonnes
        let one_col = doc.find("<w:cols w:space=\"708\"/>").unwrap();
        assert!(doc.rfind("<w:type w:val=\"continuous\"/>").unwrap() > one_col && !doc[one_col..].contains("w:val=\"nextPage\""));
        assert_eq!(doc.matches("<w:pStyle w:val=\"Sep\"/>").count(), 1, "games-1 separators");
        assert!(doc.contains("w:w=\"11906\" w:h=\"16838\""));
        assert!(doc.contains("Titre &amp; &lt;co&gt;"));
        assert!(doc.contains("½</w:t><w:noBreakHyphen/>"));
        assert!(!doc.contains("1.\u{a0}"), "pas d'espace après le numéro");
        let png = part(&parts, "word/media/image1.png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(String::from_utf8_lossy(part(&parts, "word/footer1.xml")).contains("PAGE"));
        assert!(doc.contains("Partie 1") && doc.contains("Partie 2") && doc.contains("<w:pStyle w:val=\"GhO\"/>") && doc.contains("William Napier"));
        let ft = String::from_utf8_lossy(part(&parts, "word/fontTable.xml")).into_owned();
        assert!(ft.contains("embedRegular") && ft.contains("embedItalic") && ft.contains("embedBold") && ft.contains("w:fontKey"));
        assert!(String::from_utf8_lossy(part(&parts, "word/settings.xml")).contains("embedTrueTypeFonts"));
        assert_eq!(parts.iter().filter(|(n, _)| n.ends_with(".odttf")).count(), 8);
    }

    #[test]
    fn page_per_game_breaks_before_every_game_but_the_first() {
        let doc = |per_page: bool| {
            let p = unzip(&books_docx_full(&[sample(), sample(), sample()], Some("T"), None, None, None, per_page).unwrap());
            String::from_utf8_lossy(part(&p, "word/document.xml")).into_owned()
        };
        let d = doc(true);
        assert_eq!(d.matches("<w:pageBreakBefore/>").count(), 2);
        assert!(!d.contains("w:val=\"Sep\"/>"));
        assert_eq!(doc(false).matches("<w:pageBreakBefore/>").count(), 0);
    }

    #[test]
    fn single_book_has_a_continuous_two_column_body() {
        let parts = unzip(&books_docx_with(&[sample()], None, None, None, None).unwrap());
        let doc = String::from_utf8_lossy(part(&parts, "word/document.xml")).into_owned();
        assert!(doc.contains("w:type w:val=\"continuous\""));
        assert!(doc.contains("William Napier") && !doc.contains("Partie 1"));
    }

    #[test]
    fn odttf_is_the_font_xored_with_the_guid_key() {
        let guid = "{00112233-4455-6677-8899-AABBCCDDEEFF}";
        assert_eq!(guid_key(guid)[0], 0xFF);
        assert_eq!(guid_key(guid)[15], 0x00);
        let f = EBG_REGULAR;
        let o = obfuscate(f, guid);
        assert_ne!(&o[..32], &f[..32]);
        assert_eq!(&o[32..], &f[32..]);
        assert_eq!(obfuscate(&o, guid), f);
    }

    #[test]
    fn diagram_width_is_in_emu_and_clamped() {
        let items = || vec![Item::Diagram { fen: START.into(), caption: "c".into() }];
        let doc = |w: Option<f32>| {
            let p = unzip(&books_docx_with(&[book("t", items())], None, None, w, None).unwrap());
            String::from_utf8_lossy(part(&p, "word/document.xml")).into_owned()
        };
        assert!(doc(Some(5.0)).contains("cx=\"1800000\""));
        assert!(doc(Some(20.0)).contains("cx=\"2898000\""));
        assert!(doc(None).contains("cx=\"2898000\""));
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
        for (bytes, n) in [(books_docx(&b[..1], None, None, None).unwrap(), 1), (books_docx(&[b[0].clone(), b[0].clone()], Some("S"), None, None).unwrap(), 2)] {
            let doc = String::from_utf8_lossy(part(&unzip(&bytes), "word/document.xml")).into_owned();
            assert_eq!(doc.matches("Première partie du match").count(), n);
            let i = doc.find("Première partie du match").unwrap();
            let p = doc[..i].rfind("<w:p>").or_else(|| doc[..i].rfind("<w:p ")).unwrap();
            assert!(doc[p..i].contains("w:val=\"Comm\""));
            assert!(i < doc.find("w:val=\"Moves\"").unwrap());
        }
    }

    /// Écrit `one.docx` (fixture) et `sel.docx` (fixture + 2 parties de twic_10k) dans `$T12_OUT`.
    #[test]
    #[ignore]
    fn write_samples() {
        let out = std::path::PathBuf::from(std::env::var("T12_OUT").expect("T12_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let fixture = games(include_bytes!("testdata/fixture.pgn"));
        std::fs::write(out.join("one.docx"), books_docx(&fixture[..1], None, None, None).unwrap()).unwrap();
        let twic = std::fs::read("../testdata/twic_10k.pgn").expect("twic_10k.pgn");
        let head = &twic[..twic.len().min(200_000)];
        let cut = String::from_utf8_lossy(head).rfind("\n[Event ").unwrap_or(head.len());
        let mut sel = fixture;
        sel.extend(games(&head[..cut]).into_iter().take(2));
        assert_eq!(sel.len(), 3);
        std::fs::write(out.join("sel.docx"), books_docx(&sel, Some("Sélection"), Some("Trois parties"), None).unwrap()).unwrap();
    }
}
