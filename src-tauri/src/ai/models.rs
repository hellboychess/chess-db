//! Table des prix et des limites des modèles (phase 1.2) : `data/ai/prices.json`,
//! prix publics en USD par million de jetons, chaque ligne avec sa source et sa date.
//! Elle ne sert que quand le fournisseur ne donne pas lui-même le prix.

use std::sync::OnceLock;

use serde::Deserialize;

use super::client::{ModelInfo, PriceSource};

/// Une ligne de la table : un motif d'identifiant et ses prix.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceRow {
    pub pattern: String,
    #[serde(rename = "in")]
    pub price_in: f64,
    #[serde(rename = "out")]
    pub price_out: f64,
    pub context: Option<u32>,
    pub max_output: Option<u32>,
    pub note: Option<String>,
    pub url: String,
    pub date: String,
}

#[derive(Debug, Deserialize)]
struct Table {
    rows: Vec<PriceRow>,
}

const RAW: &str = include_str!("../../data/ai/prices.json");

fn rows() -> &'static [PriceRow] {
    static T: OnceLock<Table> = OnceLock::new();
    &T.get_or_init(|| serde_json::from_str(RAW).expect("data/ai/prices.json")).rows
}

/// `-YYYYMMDD`, `-YYYY-MM-DD` ou `-latest` : un suffixe qui ne change pas le modèle.
fn is_version_suffix(s: &str) -> bool {
    let b = s.as_bytes();
    let digits = |x: &[u8]| x.iter().all(u8::is_ascii_digit);
    s == "latest" || (b.len() == 8 && digits(b)) || (b.len() == 10 && b[4] == b'-' && b[7] == b'-' && digits(&b[..4]) && digits(&b[5..7]) && digits(&b[8..]))
}

/// La ligne du modèle : identifiant pris après le dernier `/` (OpenRouter, `models/…`),
/// motif égal à l'identifiant ou suivi d'une date ou de `latest`; le motif le plus long gagne.
pub fn price_for(model_id: &str) -> Option<&'static PriceRow> {
    let id = model_id.rsplit('/').next().unwrap_or(model_id);
    rows()
        .iter()
        .filter(|r| id.strip_prefix(r.pattern.as_str()).is_some_and(|rest| rest.is_empty() || rest.strip_prefix('-').is_some_and(is_version_suffix)))
        .max_by_key(|r| r.pattern.len())
}

/// Complète un modèle : le prix du fournisseur reste, sinon la table ou `Unknown`;
/// les limites de la table ne remplacent jamais celles de la liste.
pub fn enrich(m: &mut ModelInfo) {
    let Some(r) = price_for(&m.id) else {
        if m.price_source != PriceSource::Provider {
            m.price_source = PriceSource::Unknown;
        }
        return;
    };
    if m.price_source != PriceSource::Provider {
        m.price_in_per_mtok = Some(r.price_in);
        m.price_out_per_mtok = Some(r.price_out);
        m.price_source = PriceSource::Table { date: r.date.clone() };
    }
    m.context_tokens = m.context_tokens.or(r.context);
    m.max_output_tokens = m.max_output_tokens.or(r.max_output);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str) -> ModelInfo {
        ModelInfo { id: id.into(), display_name: None, context_tokens: None, max_output_tokens: None, price_in_per_mtok: None, price_out_per_mtok: None, price_source: PriceSource::Unknown }
    }

    #[test]
    fn la_table_est_lisible_et_saine() {
        assert!(!rows().is_empty());
        let mut seen = std::collections::HashSet::new();
        for r in rows() {
            assert!(r.url.starts_with("https://") && !r.date.is_empty(), "{}", r.pattern);
            assert!(r.price_in >= 0.0 && r.price_out >= 0.0, "{}", r.pattern);
            assert!(seen.insert(r.pattern.as_str()), "motif en double : {}", r.pattern);
        }
    }

    #[test]
    fn suffixe_de_date_et_motif_le_plus_long() {
        assert_eq!(price_for("claude-sonnet-4-6-20260101").unwrap().pattern, "claude-sonnet-4-6");
        assert_eq!(price_for("gpt-5-mini-2025-08-07").unwrap().pattern, "gpt-5-mini");
        assert_eq!(price_for("gpt-5-mini").unwrap().pattern, "gpt-5-mini");
        assert_eq!(price_for("gpt-5").unwrap().pattern, "gpt-5");
        assert_eq!(price_for("claude-opus-5-5").unwrap().pattern, "claude-opus-5-5");
        assert_eq!(price_for("gpt-4o-latest").unwrap().pattern, "gpt-4o");
        assert!(price_for("gpt-5-turbo").is_none());
    }

    #[test]
    fn identifiant_avec_prefixe_de_fournisseur() {
        assert_eq!(price_for("anthropic/claude-opus-4-7").unwrap().pattern, "claude-opus-4-7");
        assert_eq!(price_for("models/gemini-3.6-flash").unwrap().pattern, "gemini-3.6-flash");
    }

    #[test]
    fn modele_inconnu() {
        assert!(price_for("mystery-1").is_none());
        let mut m = info("mystery-1");
        enrich(&mut m);
        assert_eq!((m.price_source, m.price_in_per_mtok), (PriceSource::Unknown, None));
    }

    #[test]
    fn enrich_table_et_provider() {
        let mut m = info("gpt-5-mini-2025-08-07");
        enrich(&mut m);
        assert_eq!(m.price_source, PriceSource::Table { date: "2026-12-03".into() });
        assert_eq!((m.price_in_per_mtok, m.price_out_per_mtok), (Some(0.25), Some(2.0)));
        let mut m = info("anthropic/claude-opus-4-7");
        m.context_tokens = Some(500);
        enrich(&mut m);
        assert_eq!((m.context_tokens, m.max_output_tokens), (Some(500), Some(128000)));
        let mut m = info("anthropic/claude-opus-4-7");
        (m.price_in_per_mtok, m.price_out_per_mtok, m.price_source) = (Some(1.0), Some(2.0), PriceSource::Provider);
        enrich(&mut m);
        assert_eq!((m.price_in_per_mtok, m.price_source), (Some(1.0), PriceSource::Provider));
    }
}
