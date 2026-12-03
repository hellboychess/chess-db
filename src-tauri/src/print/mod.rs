//! Impression PDF (livres) : compile une source Typst en PDF, entièrement hors ligne.

pub mod board_svg;
pub mod book;
pub mod diagrams;
mod fonts;
mod world;

use typst_pdf::PdfOptions;

use world::OfflineWorld;

/// Compile `source` (Typst) et renvoie les octets du PDF. Les erreurs de compilation
/// sont renvoyées en texte, une par ligne.
pub fn compile_pdf(source: &str) -> Result<Vec<u8>, String> {
    let world = OfflineWorld::new(source);
    let doc = typst::compile(&world)
        .output
        .map_err(|errs| join_errors(&errs))?;
    typst_pdf::pdf(&doc, &PdfOptions::default()).map_err(|errs| join_errors(&errs))
}

fn join_errors(errs: &[typst::diag::SourceDiagnostic]) -> String {
    errs.iter().map(|e| e.message.to_string()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_heading_and_paragraph() {
        let pdf = compile_pdf("= Titre\n\nUn paragraphe de texte.\n").expect("compile");
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn file_lookup_is_an_error() {
        assert!(compile_pdf("#image(\"x.png\")").is_err());
    }
}
