//! Diagramme d'échiquier en SVG (rects + paths, sans texte) à partir des tracés Merida.

use std::collections::HashMap;
use std::sync::OnceLock;

const MERIDA: &str = include_str!("../../../src/lib/chess/pieces/merida.ts");
const BORDER: f64 = 0.88;

type Parts = Vec<(String, String)>;

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<(&'a str, &'a str)> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)? + i;
    Some((&s[i..j], &s[j + end.len()..]))
}

fn pieces() -> &'static HashMap<String, Parts> {
    static P: OnceLock<HashMap<String, Parts>> = OnceLock::new();
    P.get_or_init(|| {
        let mut map: HashMap<String, Parts> = HashMap::new();
        let mut cur: Option<String> = None;
        for line in MERIDA.lines() {
            let t = line.trim();
            if t.len() >= 5 && t.ends_with(": [") && t.starts_with(['w', 'b']) && t.len() == 5 {
                cur = Some(t[..2].to_string());
                map.entry(t[..2].to_string()).or_default();
            } else if t.starts_with("],") {
                cur = None;
            } else if let (Some(k), Some((fill, rest))) = (&cur, between(t, "fill: \"", "\"")) {
                if let Some((d, _)) = between(rest, "d: \"", "\"") {
                    let fill = if fill == "gradient" { "#ffffff" } else { fill };
                    map.get_mut(k).unwrap().push((fill.to_string(), d.to_string()));
                }
            }
        }
        map
    })
}

/// SVG du plateau pour le champ « placement » d'un FEN (blancs en bas).
pub fn board_svg(fen: &str) -> Result<String, String> {
    let board = fen.split_whitespace().next().unwrap_or("");
    let bad = || crate::msg!("backend.position.badFen", error = fen.to_string());
    let ranks: Vec<&str> = board.split('/').collect();
    if ranks.len() != 8 {
        return Err(bad());
    }
    let w = 400.0 + 2.0 * BORDER;
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {w}\"><rect width=\"{w}\" height=\"{w}\" fill=\"#000000\"/>"
    );
    for r in 0..8 {
        for f in 0..8 {
            let c = if (r + f) % 2 == 0 { "#EEEEEE" } else { "#9E9E9E" };
            s += &format!(
                "<rect x=\"{}\" y=\"{}\" width=\"50\" height=\"50\" fill=\"{c}\"/>",
                BORDER + 50.0 * f as f64,
                BORDER + 50.0 * r as f64
            );
        }
    }
    let p = pieces();
    for (r, row) in ranks.iter().enumerate() {
        let mut f = 0usize;
        for ch in row.chars() {
            if let Some(n) = ch.to_digit(10) {
                f += n as usize;
                continue;
            }
            let key = format!("{}{}", if ch.is_ascii_uppercase() { 'w' } else { 'b' }, ch.to_ascii_uppercase());
            let parts = p.get(&key).ok_or_else(bad)?;
            if f >= 8 {
                return Err(bad());
            }
            s += &format!(
                "<g transform=\"translate({},{})\">",
                BORDER + 50.0 * f as f64,
                BORDER + 50.0 * r as f64
            );
            for (fill, d) in parts {
                s += &format!("<path fill=\"{fill}\" fill-rule=\"evenodd\" d=\"{d}\"/>");
            }
            s += "</g>";
            f += 1;
        }
        if f != 8 {
            return Err(bad());
        }
    }
    s += "</svg>";
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn twelve_pieces_parse() {
        for k in ["wK", "wQ", "wR", "wB", "wN", "wP", "bK", "bQ", "bR", "bB", "bN", "bP"] {
            let parts = pieces().get(k).unwrap_or_else(|| panic!("missing {k}"));
            assert!(!parts.is_empty() && parts.iter().all(|(_, d)| !d.is_empty()), "{k}");
        }
    }

    #[test]
    fn start_position() {
        let s = board_svg(START).unwrap();
        assert_eq!(s.matches("<g ").count(), 32);
        assert!(s.contains("viewBox=\"0 0 401.76 401.76\""));
        // wK sur e1 : x = B + 200, y = B + 350 ; bQ sur d8 : x = B + 150, y = B
        assert!(s.contains("translate(200.88,350.88)"));
        assert!(s.contains("translate(150.88,0.88)"));
        assert!(s.contains("#EEEEEE") && s.contains("#9E9E9E"));
        // a8 (premier carré après le fond) est clair
        assert!(s.contains("<rect x=\"0.88\" y=\"0.88\" width=\"50\" height=\"50\" fill=\"#EEEEEE\"/>"));
    }

    #[test]
    fn bad_fen_errs() {
        assert!(board_svg("").is_err());
        assert!(board_svg("8/8/8 w").is_err());
        assert!(board_svg("9/8/8/8/8/8/8/8").is_err());
        assert!(board_svg("xnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR").is_err());
    }

    #[test]
    #[ignore]
    fn write_samples() {
        let Ok(dir) = std::env::var("T9_OUT") else { return };
        let fens = [
            ("start", START),
            ("middle", "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP1B1PPP/R2QKB1R w KQ - 0 8"),
            ("endgame", "8/2k5/3q1n2/1b2r3/4B3/2N1R3/3Q1P2/4K3 w - - 0 1"),
        ];
        std::fs::create_dir_all(&dir).unwrap();
        for (n, f) in fens {
            std::fs::write(format!("{dir}/{n}.svg"), board_svg(f).unwrap()).unwrap();
        }
    }
}
