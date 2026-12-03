//! Polices de l'impression : EB Garamond + Noto Sans Math + DejaVu Sans, embarquées (licences à côté,
//! dans `src-tauri/fonts/`), plus FigurineCB lorsqu'elle est installée sur la machine ET que son
//! drapeau d'incorporation (OS/2 fsType) l'autorise. FigurineCB n'est jamais copiée dans le dépôt.

use std::path::PathBuf;
use std::sync::OnceLock;

use typst::foundations::Bytes;
use typst::layout::Abs;
use typst::text::{Font, FontInstance, FontVariations};

const SHIPPED: [&[u8]; 4] = [
    include_bytes!("../../fonts/EBGaramond.ttf"),
    include_bytes!("../../fonts/EBGaramond-Italic.ttf"),
    include_bytes!("../../fonts/NotoSansMath-Regular.ttf"),
    include_bytes!("../../fonts/DejaVuSans.ttf"),
];

/// Au-delà, ce n'est pas FigurineCB : on ne lit pas le fichier (la recherche parcourt tout le dossier).
const MAX_SCANNED_FILE: u64 = 5_000_000;

/// Une police FigurineCB installée, avec le verdict d'incorporation.
pub struct FigurineCbFound {
    pub path: PathBuf,
    /// `permissions()` d'OS/2 et drapeau « contours incorporables » (bit 0x0200 absent).
    pub fs_type: String,
    pub embeddable: bool,
    pub fonts: Vec<Font>,
}

/// Polices embarquées dans l'exécutable.
pub fn shipped() -> Vec<Font> {
    SHIPPED.iter().flat_map(|d| Font::iter(Bytes::new(*d))).collect()
}

#[cfg(windows)]
fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(w) = std::env::var_os("WINDIR") {
        dirs.push(PathBuf::from(w).join("Fonts"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
    }
    dirs
}

#[cfg(not(windows))]
fn font_dirs() -> Vec<PathBuf> {
    Vec::new()
}

/// Toutes les polices installées dont la famille commence par `FigurineCB`, usables ou non.
pub fn figurinecb_scan() -> &'static [FigurineCbFound] {
    static SCAN: OnceLock<Vec<FigurineCbFound>> = OnceLock::new();
    SCAN.get_or_init(|| {
        let mut found = Vec::new();
        for dir in font_dirs() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
            files.sort();
            for path in files {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
                    continue;
                }
                if std::fs::metadata(&path).map_or(true, |m| m.len() > MAX_SCANNED_FILE) {
                    continue;
                }
                let Ok(data) = std::fs::read(&path) else { continue };
                let fonts: Vec<Font> = Font::iter(Bytes::new(data))
                    .filter(|f| f.info().family.to_ascii_lowercase().starts_with("figurinecb"))
                    .collect();
                if fonts.is_empty() {
                    continue;
                }
                let (fs_type, embeddable) = embedding(&fonts[0]);
                found.push(FigurineCbFound { path, fs_type, embeddable, fonts });
            }
        }
        found
    })
}

/// Instance par défaut d'une police : `Font::ttf()` n'existe que sur l'instance (typst 0.15).
fn instance(font: &Font) -> FontInstance {
    font.clone().instantiate(font.info().variant, Abs::pt(12.0), &FontVariations::default())
}

/// Restreint (bit 0x0002) ou bitmap seul (bit 0x0200) : on n'a pas le droit d'incorporer les contours.
fn embedding(font: &Font) -> (String, bool) {
    let inst = instance(font);
    let Some(os2) = inst.ttf().tables().os2 else {
        return ("sans table OS/2".into(), true);
    };
    // Le type `Permissions` de ttf-parser n'est pas réexporté par typst : on compare son nom.
    let perm = os2.permissions().map_or("invalide".to_string(), |p| format!("{p:?}"));
    let outlines = os2.is_outline_embedding_allowed();
    let ok = perm != "Restricted" && perm != "invalide" && outlines;
    (format!("{perm}, contours incorporables: {outlines}"), ok)
}

/// Les polices FigurineCB utilisables (vide si absente ou non incorporable).
pub fn figurinecb_embeddable() -> Vec<Font> {
    figurinecb_scan().iter().filter(|f| f.embeddable).flat_map(|f| f.fonts.clone()).collect()
}

/// Liste finale : FigurineCB d'abord (figurines et signes) quand elle est utilisable, puis les polices embarquées.
pub fn resolved() -> Vec<Font> {
    let mut fonts = figurinecb_embeddable();
    fonts.extend(shipped());
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTATION: &str = include_str!("../../../src/lib/chess/notation.ts");

    /// Le texte du bloc qui commence à `start` jusqu'à la première ligne `};` ou `];`.
    fn block<'a>(start: &str) -> &'a str {
        let from = NOTATION.find(start).unwrap_or_else(|| panic!("`{start}` introuvable dans notation.ts"));
        let rest = &NOTATION[from..];
        let end = [rest.find("\n};"), rest.find("];")].into_iter().flatten().min().expect("fin de bloc");
        &rest[..end]
    }

    /// Décode un littéral TypeScript simple (`\u0081` seulement).
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut it = s.chars();
        while let Some(c) = it.next() {
            if c == '\\' &&it.clone().next() == Some('u') {
                it.next();
                let hex: String = it.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
            } else {
                out.push(c);
            }
        }
        out
    }

    /// Valeur du littéral `key: "..."` dans `line`, s'il y est.
    fn field(line: &str, key: &str) -> Option<String> {
        let tag = format!("{key}: \"");
        let i = line.find(&tag)? + tag.len();
        let j = i + line[i..].find('"')?;
        Some(unescape(&line[i..j]))
    }

    /// Entrées `code: { u: "..", cb: ".." }` d'un bloc : (code ou clé de pièce, u, cb).
    fn sign_entries(start: &str) -> Vec<(String, String, Option<String>)> {
        block(start)
            .lines()
            .filter_map(|l| {
                let u = field(l, "u")?;
                let key = l.trim().split(':').next()?.to_string();
                Some((key, u, field(l, "cb")))
            })
            .collect()
    }

    fn codes(name: &str) -> Vec<String> {
        let b = block(&format!("export const {name} = ["));
        let inner = &b[b.find('[').unwrap() + 1..];
        inner.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()
    }

    fn has_glyph(fonts: &[Font], c: char) -> bool {
        fonts.iter().any(|f| instance(f).ttf().glyph_index(c).is_some())
    }

    #[test]
    fn notation_signs_have_glyphs() {
        let shipped = shipped();
        assert_eq!(shipped.len(), 4, "quatre polices embarquées attendues");

        // (clé, u, cb) : pièces, puis NAG de position / autres NAG retenus par les menus.
        let mut signs = sign_entries("const PIECES");
        assert_eq!(signs.len(), 6, "PIECES");
        let other = sign_entries("const OTHER_NAGS");
        let wanted: Vec<String> = codes("POSITION_NAG_CODES").into_iter().chain(codes("OTHER_NAG_CODES")).collect();
        assert!(!wanted.is_empty());
        for code in &wanted {
            let e = other.iter().find(|e| &e.0 == code).unwrap_or_else(|| panic!("NAG {code} absent de OTHER_NAGS"));
            signs.push(e.clone());
        }
        // Appréciations $1 à $6 : le symbole est du texte ASCII.
        let move_codes = codes("MOVE_NAG_CODES");
        assert_eq!(move_codes.len(), 6);
        let move_syms: Vec<String> =
            block("const MOVE_NAGS").lines().filter_map(|l| field(l, "symbol")).collect();
        assert_eq!(move_syms.len(), 6, "MOVE_NAGS");

        let mut u_chars = 0;
        for (key, u, _) in &signs {
            for c in u.chars() {
                u_chars += 1;
                assert!(has_glyph(&shipped, c), "{key}: U+{:04X} {c} absent des polices embarquées", c as u32);
            }
        }
        for s in &move_syms {
            for c in s.chars() {
                assert!(has_glyph(&shipped, c), "NAG symbole {c} absent des polices embarquées");
            }
        }
        assert!(u_chars > 0, "aucun signe lu dans notation.ts");
        println!("notation: {} signes, {} caractères u, tous couverts par les polices embarquées", signs.len(), u_chars);

        // Moitié FigurineCB : seulement si installée et incorporable.
        for f in figurinecb_scan() {
            println!("FigurineCB trouvée: {} fsType: {} incorporable: {}", f.path.display(), f.fs_type, f.embeddable);
        }
        let cb = figurinecb_embeddable();
        if cb.is_empty() {
            println!("FigurineCB non utilisable sur cette machine (absente ou non incorporable) : moitié `cb` ignorée");
            return;
        }
        let mut cb_chars = 0;
        for (key, _, cbs) in &signs {
            for c in cbs.iter().flat_map(|s| s.chars()) {
                cb_chars += 1;
                assert!(has_glyph(&cb, c), "{key}: cb U+{:04X} absent de FigurineCB", c as u32);
            }
        }
        assert!(cb_chars > 0);
        println!("FigurineCB: {cb_chars} caractères cb couverts");
    }
}
