//! Polices de l'impression : EB Garamond + Franklin Print (Libre Franklin) + Noto Sans Math + DejaVu Sans, embarquées (licences à côté,
//! dans `src-tauri/fonts/`), plus FigurineCB lorsqu'elle est installée sur la machine ET que son
//! drapeau d'incorporation (OS/2 fsType) l'autorise. FigurineCB n'est jamais copiée dans le dépôt.

use std::path::PathBuf;
use std::sync::OnceLock;

use ttf_parser::{name_id, Face};

const SHIPPED: [&[u8]; 4] = [
    include_bytes!("../../fonts/EBGaramond.ttf"),
    include_bytes!("../../fonts/EBGaramond-Italic.ttf"),
    include_bytes!("../../fonts/NotoSansMath-Regular.ttf"),
    include_bytes!("../../fonts/DejaVuSans.ttf"),
];

/// « Franklin Print » (Regular, Italic, Bold = Demi) : instances statiques de Libre Franklin (OFL), le sans
/// empattement des en-têtes de partie et des coups, proche de la Franklin Gothic du livre modèle.
pub const FRANKLIN: [&[u8]; 3] = [
    include_bytes!("../../fonts/FranklinPrint-Regular.ttf"),
    include_bytes!("../../fonts/FranklinPrint-Italic.ttf"),
    include_bytes!("../../fonts/FranklinPrint-Bold.ttf"),
];

/// Au-delà, ce n'est pas FigurineCB : on ne lit pas le fichier (la recherche parcourt tout le dossier).
const MAX_SCANNED_FILE: u64 = 5_000_000;

/// Une police FigurineCB installée, avec le verdict d'incorporation.
pub struct FigurineCbFound {
    pub path: PathBuf,
    /// `permissions()` d'OS/2 et drapeau « contours incorporables » (bit 0x0200 absent).
    pub fs_type: String,
    pub embeddable: bool,
    /// Noms de famille des faces FigurineCB du fichier (sans doublon), pour `local("…")`.
    pub families: Vec<String>,
    /// Octets du fichier (pour les tests de glyphes).
    pub bytes: Vec<u8>,
}

/// Les 4 fichiers embarqués dans l'exécutable (EB Garamond, son italique, Noto Sans Math, DejaVu Sans).
pub fn shipped_bytes() -> [&'static [u8]; 4] {
    SHIPPED
}

/// Les noms de famille (id 1 et 16) d'une face.
fn face_families(face: &Face) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in face.names() {
        if (n.name_id == name_id::FAMILY || n.name_id == name_id::TYPOGRAPHIC_FAMILY) && n.is_unicode() {
            if let Some(f) = n.to_string() {
                if !out.contains(&f) {
                    out.push(f);
                }
            }
        }
    }
    out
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
                let mut families: Vec<String> = Vec::new();
                let mut verdict: Option<(String, bool)> = None;
                for i in 0..ttf_parser::fonts_in_collection(&data).unwrap_or(1) {
                    let Ok(face) = Face::parse(&data, i) else { continue };
                    let fams: Vec<String> =
                        face_families(&face).into_iter().filter(|f| f.to_ascii_lowercase().starts_with("figurinecb")).collect();
                    if fams.is_empty() {
                        continue;
                    }
                    verdict.get_or_insert_with(|| embedding(&face));
                    for f in fams {
                        if !families.contains(&f) {
                            families.push(f);
                        }
                    }
                }
                let Some((fs_type, embeddable)) = verdict else { continue };
                found.push(FigurineCbFound { path, fs_type, embeddable, families, bytes: data });
            }
        }
        found
    })
}

/// Restreint (bit 0x0002) ou bitmap seul (bit 0x0200) : on n'a pas le droit d'incorporer les contours.
fn embedding(face: &Face) -> (String, bool) {
    let Some(os2) = face.tables().os2 else {
        return ("sans table OS/2".into(), true);
    };
    // On compare le nom du verdict `Permissions`.
    let perm = os2.permissions().map_or("invalide".to_string(), |p| format!("{p:?}"));
    let outlines = os2.is_outline_embedding_allowed();
    let ok = perm != "Restricted" && perm != "invalide" && outlines;
    (format!("{perm}, contours incorporables: {outlines}"), ok)
}

/// Le fichier FigurineCB installé et incorporable de la graisse demandée : `family` = la famille voulue
/// (« FigurineCB LetterSP »), sinon TimeSP de préférence ; `bold` faux = le romain (ni gras ni italique),
/// vrai = le gras (non italique).
fn figurinecb_face(family: Option<&str>, bold: bool) -> Option<&'static [u8]> {
    let ok: Vec<&FigurineCbFound> = figurinecb_scan().iter().filter(|f| f.embeddable).collect();
    let style_ok = |f: &&&FigurineCbFound| Face::parse(&f.bytes, 0).is_ok_and(|face| face.is_bold() == bold && !face.is_italic());
    let wants = |f: &&&&FigurineCbFound| match family {
        Some(name) => f.families.iter().any(|n| n == name),
        None => f.families.iter().any(|n| n.contains("TimeSP")),
    };
    let styled: Vec<&&FigurineCbFound> = ok.iter().filter(style_ok).collect();
    let pick = styled.iter().find(wants).or_else(|| if family.is_none() { styled.first() } else { None });
    pick.map(|f| f.bytes.as_slice())
}

/// Les polices FigurineCB à incorporer selon le choix de l'utilisateur : `"unicode"` = aucune (figurines et signes
/// Unicode), `"auto"` = TimeSP si elle est installée, sinon une autre FigurineCB incorporable, sinon aucune ; un nom
/// de famille (« FigurineCB AriesSP ») = celle-là, ou aucune si elle n'est plus installée. Renvoie (romain, gras) :
/// le gras sert aux coups de la partie, et manque parfois (le navigateur épaissit alors le romain).
pub fn figurinecb_choice(choice: &str) -> (Option<&'static [u8]>, Option<&'static [u8]>) {
    let family = match choice {
        "unicode" => return (None, None),
        "auto" | "" => None,
        name => Some(name),
    };
    let regular = figurinecb_face(family, false).or_else(|| {
        if family.is_none() {
            let ok: Vec<&FigurineCbFound> = figurinecb_scan().iter().filter(|f| f.embeddable).collect();
            ok.first().map(|f| f.bytes.as_slice())
        } else {
            None
        }
    });
    (regular, regular.and_then(|_| figurinecb_face(family, true)))
}

/// FigurineCB romain choisi automatiquement (voir `figurinecb_choice`).
pub fn figurinecb_bytes() -> Option<&'static [u8]> {
    figurinecb_choice("auto").0
}

/// Les familles FigurineCB installées et incorporables, sans doublon, triées : le choix des Paramètres.
pub fn figurinecb_families() -> Vec<String> {
    let mut v: Vec<String> = figurinecb_scan().iter().filter(|f| f.embeddable).flat_map(|f| f.families.iter().cloned()).collect();
    v.sort();
    v.dedup();
    v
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

    /// Un des fichiers (toutes leurs faces) a-t-il un glyphe pour `c` ?
    fn has_glyph(files: &[&[u8]], c: char) -> bool {
        files.iter().any(|d| {
            (0..ttf_parser::fonts_in_collection(d).unwrap_or(1))
                .any(|i| Face::parse(d, i).map_or(false, |f| f.glyph_index(c).is_some()))
        })
    }

    #[test]
    fn notation_signs_have_glyphs() {
        let shipped: Vec<&[u8]> = shipped_bytes().to_vec();
        assert!(shipped.iter().all(|d| Face::parse(d, 0).is_ok()), "quatre polices embarquées lisibles attendues");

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
        let cb: Vec<&[u8]> = figurinecb_scan().iter().filter(|f| f.embeddable).map(|f| f.bytes.as_slice()).collect();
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


#[cfg(test)]
mod choice_tests {
    use super::*;

    #[test]
    fn choice_follows_the_setting() {
        assert_eq!(figurinecb_choice("unicode"), (None, None));
        assert_eq!(figurinecb_choice("FigurineCB Absente"), (None, None));
        // Sur une machine avec FigurineCB : « auto » en trouve une, et une famille nommée donne son romain et son gras.
        for fam in figurinecb_families() {
            let (regular, bold) = figurinecb_choice(&fam);
            let regular = regular.expect("romain");
            assert!(Face::parse(regular, 0).is_ok_and(|f| !f.is_bold() && !f.is_italic()), "{fam}");
            if let Some(b) = bold {
                assert!(Face::parse(b, 0).is_ok_and(|f| f.is_bold()), "{fam}");
            }
        }
        if !figurinecb_families().is_empty() {
            assert!(figurinecb_choice("auto").0.is_some());
        }
    }
}
