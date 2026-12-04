//! Client HTTP des fournisseurs d'IA (phase 1.2) : une réponse JSON conforme à un
//! schéma (`complete_json`) et la liste des modèles (`list_models`), pour l'API
//! d'Anthropic et pour les API compatibles OpenAI (OpenAI, OpenRouter, Ollama…).
//!
//! La clé d'API ne figure jamais dans un message d'erreur : elle est retirée du texte
//! renvoyé par le fournisseur avant qu'il soit affiché.

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};
use ureq::Agent;

use super::{ProviderConfig, ProviderKind};
use crate::i18n::Lang;

/// Délai des appels courts (liste des modèles, bouton Tester).
pub const SHORT_TIMEOUT: Duration = Duration::from_secs(60);

const ANTHROPIC_BASE: &str = "https://api.anthropic.com";
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// D'où vient le prix d'un modèle.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PriceSource {
    /// Donné par le fournisseur lui-même (OpenRouter).
    Provider,
    /// Table du programme, à la date indiquée.
    Table { date: String },
    /// Abonnement : pas de prix par jeton.
    Subscription,
    Unknown,
}

/// Un modèle proposé par un fournisseur.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub display_name: Option<String>,
    pub context_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub price_in_per_mtok: Option<f64>,
    pub price_out_per_mtok: Option<f64>,
    pub price_source: PriceSource,
}

/// Réponse d'un modèle : le JSON lu, le texte brut, le modèle réel, les jetons, la durée.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiReply {
    pub json: Value,
    pub text: String,
    pub model: String,
    pub input_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
    pub ms: u64,
    /// Le fournisseur a refusé le niveau de réflexion : la requête a été rejouée sans lui.
    pub reasoning_ignored: bool,
    /// Jetons de réflexion, quand le fournisseur les donne (OpenAI, OpenRouter).
    pub thinking_tokens: Option<u32>,
}

/// Niveau de réflexion demandé au modèle. Il borne aussi `max_tokens` (réflexion + texte visible) :
/// « Élevé » a mesuré 3162 jetons de sortie sur une partie de 4 coups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Low,
    Medium,
    High,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::Medium => "medium",
            Level::High => "high",
        }
    }

    /// Plafond de jetons de sortie (réflexion + réponse visible) pour ce niveau.
    pub fn max_tokens(self) -> u32 {
        match self {
            Level::Low => 16384,    // was 8192
            Level::Medium => 24576, // was 16384
            Level::High => 32768,
        }
    }

    fn label(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::Fr, Level::Low) => "Faible",
            (Lang::Fr, Level::Medium) => "Moyen",
            (Lang::Fr, Level::High) => "Élevé",
            (Lang::En, Level::Low) => "Low",
            (Lang::En, Level::Medium) => "Medium",
            (Lang::En, Level::High) => "High",
            (Lang::Tr, Level::Low) => "Düşük",
            (Lang::Tr, Level::Medium) => "Orta",
            (Lang::Tr, Level::High) => "Yüksek",
        }
    }
}

/// Le fournisseur sait-il régler la réflexion ? (Ollama et les adresses libres : non.)
pub fn supports_reasoning(p: &ProviderConfig, _model: &str) -> bool {
    match p.kind {
        ProviderKind::Anthropic | ProviderKind::ClaudeCode => true,
        ProviderKind::OpenAiCompatible => {
            let url = p.base_url.to_lowercase();
            ["openai", "gemini", "mistral", "openrouter"].contains(&p.preset.as_str())
                || ["api.openai.com", "generativelanguage.googleapis.com", "api.mistral.ai", "openrouter.ai"].iter().any(|h| url.contains(h))
        }
    }
}

fn is_openrouter(p: &ProviderConfig) -> bool {
    p.preset == "openrouter" || p.base_url.contains("openrouter.ai")
}

/// Le 400 d'un fournisseur qui refuse le champ ou la valeur de réflexion.
fn refuses_reasoning(status: u16, body: &str) -> bool {
    let b = body.to_lowercase();
    status == 400 && ["thinking", "effort", "reasoning"].iter().any(|w| b.contains(w))
}

/// Réponse coupée par la limite de jetons.
fn truncated(level: Option<Level>) -> String {
    match level {
        Some(l) => crate::msg!("backend.ai.truncated", level = l.label(crate::i18n::ui()).to_owned()),
        None => crate::msg!("backend.ai.truncatedPlain").into(),
    }
}

// --- Réseau ---

/// Agent ureq : connexion en 10 s, proxy de l'environnement, délai global `timeout`.
/// Les codes d'erreur HTTP sont traités ici, pas par ureq.
fn agent(timeout: Duration) -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(timeout))
        .proxy(ureq::Proxy::try_from_env())
        .build()
        .into()
}

/// Retire la clé d'un texte.
fn redact(text: &str, key: Option<&str>) -> String {
    match key.map(str::trim) {
        Some(k) if !k.is_empty() => text.replace(k, "***"),
        _ => text.to_owned(),
    }
}

pub(super) fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn net_error(e: ureq::Error, key: Option<&str>) -> String {
    match e {
        ureq::Error::Timeout(_) => crate::msg!("backend.ai.timeout").into(),
        e => crate::msg!("backend.ai.connect", error = redact(&e.to_string(), key)),
    }
}

/// Texte d'erreur du fournisseur : `error.message` si le corps est du JSON, sinon le début du corps.
fn error_detail(body: &str, key: Option<&str>) -> String {
    let from_json = serde_json::from_str::<Value>(body).ok().and_then(|v| {
        let e = v.get("error").unwrap_or(&v);
        e.get("message").or(Some(e)).and_then(Value::as_str).map(str::to_owned).or_else(|| v.get("message").and_then(Value::as_str).map(str::to_owned))
    });
    redact(&first_chars(from_json.as_deref().unwrap_or(body).trim(), 300), key)
}

/// Message traduisible d'une réponse en erreur (`list` : le 404 n'est pas un modèle inconnu).
fn status_error(status: u16, body: &str, key: Option<&str>, list: bool) -> String {
    let detail = error_detail(body, key);
    match status {
        401 | 403 => crate::msg!("backend.ai.auth", status = status, detail = detail),
        404 if !list => crate::msg!("backend.ai.noModel", detail = detail),
        429 => crate::msg!("backend.ai.rateLimit", detail = detail),
        _ => crate::msg!("backend.ai.httpError", status = status, detail = detail),
    }
}

fn read_body(resp: ureq::http::Response<ureq::Body>, key: Option<&str>) -> Result<(u16, String), String> {
    let status = resp.status().as_u16();
    let text = resp.into_body().read_to_string().map_err(|e| net_error(e, key))?;
    Ok((status, text))
}

fn post(agent: &Agent, url: &str, headers: &[(&str, String)], body: &Value, key: Option<&str>) -> Result<(u16, String), String> {
    let mut req = agent.post(url).header("content-type", "application/json");
    for (k, v) in headers {
        req = req.header(*k, v.as_str());
    }
    read_body(req.send(body.to_string()).map_err(|e| net_error(e, key))?, key)
}

fn get(agent: &Agent, url: &str, headers: &[(&str, String)], key: Option<&str>) -> Result<(u16, String), String> {
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.header(*k, v.as_str());
    }
    read_body(req.call().map_err(|e| net_error(e, key))?, key)
}

/// Adresse de base sans barre finale ; vide : celle d'Anthropic, ou une erreur pour les autres.
fn base(p: &ProviderConfig) -> Result<String, String> {
    let b = p.base_url.trim().trim_end_matches('/');
    if !b.is_empty() {
        Ok(b.to_owned())
    } else if p.kind == ProviderKind::Anthropic {
        Ok(ANTHROPIC_BASE.to_owned())
    } else {
        Err(crate::msg!("backend.ai.noBaseUrl").into())
    }
}

/// En-têtes d'authentification : `x-api-key` (Anthropic) ou `Authorization: Bearer` (absent sans clé).
fn auth_headers(kind: ProviderKind, key: Option<&str>) -> Vec<(&'static str, String)> {
    let key = key.map(str::trim).filter(|k| !k.is_empty());
    match kind {
        ProviderKind::Anthropic => {
            let mut h = vec![("anthropic-version", ANTHROPIC_VERSION.to_owned())];
            if let Some(k) = key {
                h.push(("x-api-key", k.to_owned()));
            }
            h
        }
        _ => key.map(|k| vec![("authorization", format!("Bearer {k}"))]).unwrap_or_default(),
    }
}

// --- Lecture de la réponse du modèle ---

/// Ajoute `additionalProperties: false` à chaque objet du schéma (exigé par les sorties structurées).
fn strict_schema(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut out: serde_json::Map<String, Value> = m.iter().map(|(k, x)| (k.clone(), strict_schema(x))).collect();
            if m.get("type").and_then(Value::as_str) == Some("object") && !m.contains_key("additionalProperties") {
                out.insert("additionalProperties".into(), Value::Bool(false));
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(strict_schema).collect()),
        other => other.clone(),
    }
}

/// Premier objet `{...}` équilibré du texte qui est du JSON valide (guillemets pris en compte).
fn first_balanced(text: &str) -> Option<Value> {
    let bytes = text.as_bytes();
    for (start, _) in text.match_indices('{') {
        let (mut depth, mut in_str, mut esc) = (0usize, false, false);
        for (i, &b) in bytes.iter().enumerate().skip(start) {
            if in_str {
                if esc {
                    esc = false;
                } else if b == b'\\' {
                    esc = true;
                } else if b == b'"' {
                    in_str = false;
                }
                continue;
            }
            match b {
                b'"' => in_str = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Ok(v) = serde_json::from_str::<Value>(&text[start..=i]) {
                            return Some(v);
                        }
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// JSON pur, sinon bloc ```json, sinon premier objet équilibré.
pub(super) fn extract_json(text: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(text.trim()) {
        return Some(v);
    }
    let mut rest = text;
    while let Some(open) = rest.find("```") {
        let after = &rest[open + 3..];
        // La première ligne du bloc est la langue (`json`), pas du contenu.
        let body_start = after.find('\n').map(|i| i + 1).unwrap_or(0);
        let Some(close) = after[body_start..].find("```") else { break };
        if let Ok(v) = serde_json::from_str::<Value>(after[body_start..body_start + close].trim()) {
            return Some(v);
        }
        rest = &after[body_start + close + 3..];
    }
    first_balanced(text)
}

fn tokens(v: Option<&Value>) -> Option<u32> {
    v.and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok())
}

#[allow(clippy::too_many_arguments)]
fn reply(text: String, model: String, input: Option<u32>, output: Option<u32>, thinking: Option<u32>, ignored: bool, started: Instant) -> Result<AiReply, String> {
    let json = extract_json(&text).ok_or_else(|| crate::msg!("backend.ai.badReply", text = first_chars(&text, 200)))?;
    Ok(AiReply { json, text, model, input_tokens: input, output_tokens: output, ms: started.elapsed().as_millis() as u64, reasoning_ignored: ignored, thinking_tokens: thinking })
}

// --- Réponse JSON conforme à un schéma ---

/// Demande au fournisseur une réponse JSON conforme à `schema`. `key` est `None` sans clé
/// (Ollama local) ; Claude Code n'a pas de clé et passe par son propre exécuteur.
pub fn complete_json(
    p: &ProviderConfig,
    key: Option<&str>,
    system: &str,
    user: &str,
    schema: &Value,
    max_tokens: u32,
    timeout: Duration,
    reasoning: Option<Level>,
) -> Result<AiReply, String> {
    let model = p.model.as_deref().map(str::trim).filter(|m| !m.is_empty()).map(str::to_owned);
    match p.kind {
        // Claude Code : la CLI de l'utilisateur, sans clé (abonnement).
        ProviderKind::ClaudeCode => {
            let exe = super::claude_code::find_claude().ok_or_else(|| String::from(crate::msg!("backend.ai.claudeNotInstalled")))?;
            super::claude_code::run(&exe, model.as_deref(), system, user, schema, timeout, reasoning)
        }
        ProviderKind::Anthropic => {
            let model = model.ok_or_else(|| String::from(crate::msg!("backend.ai.noModelChosen")))?;
            anthropic(p, key, &model, system, user, schema, max_tokens, timeout, reasoning)
        }
        ProviderKind::OpenAiCompatible => {
            let model = model.ok_or_else(|| String::from(crate::msg!("backend.ai.noModelChosen")))?;
            openai(p, key, &model, system, user, schema, max_tokens, timeout, reasoning)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn anthropic(p: &ProviderConfig, key: Option<&str>, model: &str, system: &str, user: &str, schema: &Value, max_tokens: u32, timeout: Duration, reasoning: Option<Level>) -> Result<AiReply, String> {
    let started = Instant::now();
    let url = format!("{}/v1/messages", base(p)?);
    let mut body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "system": system,
        "messages": [{"role": "user", "content": user}],
        "output_config": {"format": {"type": "json_schema", "schema": strict_schema(schema)}},
    });
    if let Some(l) = reasoning {
        body["thinking"] = json!({"type": "adaptive"});
        body["output_config"]["effort"] = json!(l.as_str());
    }
    let agent = agent(timeout);
    let headers = auth_headers(p.kind, key);
    let (mut status, mut text) = post(&agent, &url, &headers, &body, key)?;
    let (mut level, mut ignored) = (reasoning, false);
    if level.is_some() && refuses_reasoning(status, &text) {
        body.as_object_mut().map(|o| o.remove("thinking"));
        body["output_config"].as_object_mut().map(|o| o.remove("effort"));
        (level, ignored) = (None, true);
        (status, text) = post(&agent, &url, &headers, &body, key)?;
    }
    // Schéma refusé (modèle sans sortie structurée, schéma non pris en charge) : il passe dans la consigne.
    if refuses_output_format(status, &text) {
        body["output_config"].as_object_mut().map(|o| o.remove("format"));
        if body["output_config"].as_object().is_some_and(|o| o.is_empty()) {
            body.as_object_mut().map(|o| o.remove("output_config"));
        }
        body["system"] = json!(format!("{system}\n\n{}", schema_instruction(crate::i18n::ui(), &strict_schema(schema))));
        (status, text) = post(&agent, &url, &headers, &body, key)?;
    }
    if !(200..300).contains(&status) {
        return Err(status_error(status, &text, key, false));
    }
    let v: Value = serde_json::from_str(&text).map_err(|_| crate::msg!("backend.ai.badReply", text = first_chars(&redact(&text, key), 200)))?;
    let out: String = v["content"]
        .as_array()
        .map(|a| a.iter().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect())
        .unwrap_or_default();
    if v["stop_reason"] == "max_tokens" {
        return Err(truncated(level));
    }
    let used = v["model"].as_str().unwrap_or(model).to_owned();
    reply(out, used, tokens(v["usage"].get("input_tokens")), tokens(v["usage"].get("output_tokens")), None, ignored, started)
}

/// Façons de demander du JSON, de la plus stricte à l'absence de contrainte.
#[derive(Clone, Copy, PartialEq)]
enum Format {
    Schema,
    JsonObject,
    Free,
}

/// Le 400 d'un fournisseur qui ne connaît pas `response_format` / `json_schema`.
fn refuses_format(status: u16, body: &str) -> bool {
    let b = body.to_lowercase();
    status == 400 && (b.contains("response_format") || b.contains("json_schema"))
}

/// Le 400 d'Anthropic qui refuse la sortie structurée (`output_config.format`).
fn refuses_output_format(status: u16, body: &str) -> bool {
    status == 400 && body.to_lowercase().contains("output_config.format")
}

/// Consigne donnée quand le schéma n'est pas transmis au fournisseur, dans la langue `lang`
/// (le mot « JSON » y figure, ce que certains fournisseurs exigent).
fn schema_instruction(lang: Lang, schema: &Value) -> String {
    match lang {
        Lang::Fr => format!("Réponds uniquement par un objet JSON conforme à ce schéma JSON : {schema}"),
        Lang::En => format!("Answer only with a JSON object matching this JSON schema: {schema}"),
        Lang::Tr => format!("Yalnızca bu JSON şemasına uyan bir JSON nesnesiyle yanıt ver: {schema}"),
    }
}

#[allow(clippy::too_many_arguments)]
fn openai(p: &ProviderConfig, key: Option<&str>, model: &str, system: &str, user: &str, schema: &Value, max_tokens: u32, timeout: Duration, reasoning: Option<Level>) -> Result<AiReply, String> {
    let started = Instant::now();
    let url = format!("{}/chat/completions", base(p)?);
    let schema = strict_schema(schema);
    let agent = agent(timeout);
    let headers = auth_headers(p.kind, key);
    let (mut level, mut ignored) = (reasoning, false);
    for format in [Format::Schema, Format::JsonObject, Format::Free] {
        // Sans schéma transmis, on le donne dans la consigne (et le mot « JSON » y figure).
        let system = if format == Format::Schema {
            system.to_owned()
        } else {
            format!("{system}\n\n{}", schema_instruction(crate::i18n::ui(), &schema))
        };
        let mut body = json!({
            "model": model,
            "max_tokens": max_tokens,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        });
        match format {
            Format::Schema => body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "reponse", "schema": schema, "strict": true}}),
            Format::JsonObject => body["response_format"] = json!({"type": "json_object"}),
            Format::Free => {}
        }
        let (mut status, mut text) = (0, String::new());
        // Le refus de la réflexion se traite avant le repli de format : on rejoue la même requête sans elle.
        for _ in 0..2 {
            match level {
                Some(l) if is_openrouter(p) => body["reasoning"] = json!({"effort": l.as_str()}),
                Some(l) => body["reasoning_effort"] = json!(l.as_str()),
                None => {}
            }
            (status, text) = post(&agent, &url, &headers, &body, key)?;
            if level.is_some() && refuses_reasoning(status, &text) {
                level = None;
                ignored = true;
                body.as_object_mut().map(|o| (o.remove("reasoning"), o.remove("reasoning_effort")));
                continue;
            }
            break;
        }
        if refuses_format(status, &text) && format != Format::Free {
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(status_error(status, &text, key, false));
        }
        let v: Value = serde_json::from_str(&text).map_err(|_| crate::msg!("backend.ai.badReply", text = first_chars(&redact(&text, key), 200)))?;
        let content = &v["choices"][0]["message"]["content"];
        let out = match content {
            Value::String(s) => s.clone(),
            Value::Array(parts) => parts.iter().filter_map(|c| c["text"].as_str()).collect(),
            _ => String::new(),
        };
        if v["choices"][0]["finish_reason"] == "length" {
            return Err(truncated(level));
        }
        let used = v["model"].as_str().unwrap_or(model).to_owned();
        let thinking = tokens(v["usage"]["completion_tokens_details"].get("reasoning_tokens"));
        return reply(out, used, tokens(v["usage"].get("prompt_tokens")), tokens(v["usage"].get("completion_tokens")), thinking, ignored, started);
    }
    unreachable!("le dernier format ne se repli pas")
}

// --- Liste des modèles ---

/// Prix en dollars par jeton (texte ou nombre) -> dollars par million de jetons.
fn per_mtok(v: Option<&Value>) -> Option<f64> {
    let n = match v? {
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        other => other.as_f64()?,
    };
    Some(n * 1e6)
}

/// Les modèles du fournisseur, triés par identifiant.
pub fn list_models(p: &ProviderConfig, key: Option<&str>) -> Result<Vec<ModelInfo>, String> {
    let anthropic = match p.kind {
        ProviderKind::Anthropic => true,
        ProviderKind::OpenAiCompatible => false,
        // Alias fixes de la CLI (pas de liste en ligne) ; le contexte vient de la table si une ligne correspond.
        ProviderKind::ClaudeCode => {
            return Ok(["default", "sonnet", "opus", "haiku"]
                .iter()
                .map(|id| ModelInfo {
                    id: (*id).to_owned(),
                    display_name: None,
                    context_tokens: super::models::price_for(id).and_then(|r| r.context),
                    max_output_tokens: None,
                    price_in_per_mtok: None,
                    price_out_per_mtok: None,
                    price_source: PriceSource::Subscription,
                })
                .collect())
        }
    };
    let b = base(p)?;
    let url = if anthropic { format!("{b}/v1/models?limit=1000") } else { format!("{b}/models") };
    let (status, text) = get(&agent(SHORT_TIMEOUT), &url, &auth_headers(p.kind, key), key)?;
    if !(200..300).contains(&status) {
        return Err(status_error(status, &text, key, true));
    }
    let v: Value = serde_json::from_str(&text).map_err(|_| crate::msg!("backend.ai.badReply", text = first_chars(&redact(&text, key), 200)))?;
    let mut out: Vec<ModelInfo> = v["data"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|m| {
            let id = m["id"].as_str()?.to_owned();
            let (price_in, price_out) = (per_mtok(m["pricing"].get("prompt")), per_mtok(m["pricing"].get("completion")));
            let mut info = ModelInfo {
                id,
                display_name: m["display_name"].as_str().or_else(|| m["name"].as_str()).map(str::to_owned),
                context_tokens: tokens(m.get("max_input_tokens").or_else(|| m.get("context_length")).or_else(|| m.get("max_context_length"))),
                max_output_tokens: tokens(m.get("max_tokens").or_else(|| m["top_provider"].get("max_completion_tokens"))),
                price_in_per_mtok: price_in,
                price_out_per_mtok: price_out,
                price_source: if price_in.is_some() || price_out.is_some() { PriceSource::Provider } else { PriceSource::Unknown },
            };
            super::models::enrich(&mut info);
            Some(info)
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Le bouton Tester : une question courte, réponse `{"reponse": "..."}` dans la langue `lang` de l'interface (code : fr, en, tr).
pub fn test(p: &ProviderConfig, key: Option<&str>, lang: &str) -> Result<AiReply, String> {
    let schema = json!({"type": "object", "properties": {"reponse": {"type": "string"}}, "required": ["reponse"]});
    let language = match lang {
        "fr" => "French",
        "tr" => "Turkish",
        _ => "English",
    };
    let question = format!("who won the 1972 world chess championship? one short sentence, answer in {language}");
    complete_json(p, key, "You are a concise assistant.", &question, &schema, 60, SHORT_TIMEOUT, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::tests::serve;

    fn cfg(kind: ProviderKind, base_url: &str) -> ProviderConfig {
        ProviderConfig {
            id: "p1".into(),
            name: "Test".into(),
            kind,
            preset: String::new(),
            base_url: base_url.to_owned(),
            model: Some("m-1".into()),
            active: true,
        }
    }

    fn ok(body: &str) -> (u16, Vec<(String, String)>, Vec<u8>) {
        (200, vec![], body.as_bytes().to_vec())
    }

    fn status(code: u16, body: &str) -> (u16, Vec<(String, String)>, Vec<u8>) {
        (code, vec![], body.as_bytes().to_vec())
    }

    fn schema() -> Value {
        json!({"type": "object", "properties": {"reponse": {"type": "string"}}, "required": ["reponse"]})
    }

    fn run(p: &ProviderConfig, key: Option<&str>) -> Result<AiReply, String> {
        complete_json(p, key, "sys", "usr", &schema(), 100, Duration::from_secs(5), None)
    }

    /// Corps (après la ligne vide) de la requête `i`.
    fn body_of(seen: &std::sync::Arc<std::sync::Mutex<Vec<String>>>, i: usize) -> Value {
        let r = seen.lock().unwrap()[i].clone();
        serde_json::from_str(r.split("\r\n\r\n").nth(1).or_else(|| r.split("\r\n").last()).unwrap()).unwrap()
    }

    fn head_of(seen: &std::sync::Arc<std::sync::Mutex<Vec<String>>>, i: usize) -> String {
        seen.lock().unwrap()[i].to_lowercase()
    }

    const ANTH_OK: &str = r#"{"model":"m-1-real","content":[{"type":"text","text":"{\"reponse\":\"Spassky? non, Fischer\"}"}],"usage":{"input_tokens":12,"output_tokens":7}}"#;

    #[test]
    fn anthropic_requete_et_reponse() {
        let (addr, seen) = serve(vec![ok(ANTH_OK)]);
        let r = run(&cfg(ProviderKind::Anthropic, &addr), Some("sk-secret")).unwrap();
        assert_eq!(r.json["reponse"], "Spassky? non, Fischer");
        assert_eq!((r.model.as_str(), r.input_tokens, r.output_tokens), ("m-1-real", Some(12), Some(7)));
        let head = head_of(&seen, 0);
        assert!(head.starts_with("post /v1/messages "), "{head}");
        assert!(head.contains("x-api-key: sk-secret") && head.contains("anthropic-version: 2023-06-01"));
        assert!(head.contains("content-type: application/json"));
        let b = body_of(&seen, 0);
        assert_eq!((b["model"].as_str(), b["max_tokens"].as_u64(), b["system"].as_str()), (Some("m-1"), Some(100), Some("sys")));
        assert_eq!(b["messages"][0]["content"], "usr");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(b["output_config"]["format"]["schema"]["additionalProperties"], false);
    }

    const OAI_OK: &str = r#"{"model":"gpt-x","choices":[{"message":{"content":"{\"reponse\":\"Fischer\"}"}}],"usage":{"prompt_tokens":5,"completion_tokens":3}}"#;

    #[test]
    fn openai_requete_et_reponse() {
        let (addr, seen) = serve(vec![ok(OAI_OK)]);
        let r = run(&cfg(ProviderKind::OpenAiCompatible, &format!("{addr}/v1/")), Some("sk-abc")).unwrap();
        assert_eq!((r.json["reponse"].as_str(), r.input_tokens, r.output_tokens), (Some("Fischer"), Some(5), Some(3)));
        let head = head_of(&seen, 0);
        assert!(head.starts_with("post /v1/chat/completions "), "{head}");
        assert!(head.contains("authorization: bearer sk-abc"));
        let b = body_of(&seen, 0);
        assert_eq!(b["response_format"]["type"], "json_schema");
        assert_eq!(b["response_format"]["json_schema"]["name"], "reponse");
        assert_eq!(b["response_format"]["json_schema"]["strict"], true);
        assert_eq!(b["response_format"]["json_schema"]["schema"]["additionalProperties"], false);
        assert_eq!(b["messages"][0]["role"], "system");
    }

    #[test]
    fn openai_sans_cle_pas_d_autorisation() {
        let (addr, seen) = serve(vec![ok(OAI_OK)]);
        run(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap();
        assert!(!head_of(&seen, 0).contains("authorization"));
    }

    #[test]
    fn openai_repli_json_object_puis_libre() {
        let refus = status(400, r#"{"error":{"message":"Unsupported parameter: response_format.json_schema"}}"#);
        let (addr, seen) = serve(vec![refus.clone(), refus.clone(), ok(OAI_OK)]);
        let r = run(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap();
        assert_eq!(r.json["reponse"], "Fischer");
        assert_eq!(seen.lock().unwrap().len(), 3);
        assert_eq!(body_of(&seen, 0)["response_format"]["type"], "json_schema");
        assert_eq!(body_of(&seen, 1)["response_format"]["type"], "json_object");
        assert!(body_of(&seen, 1)["messages"][0]["content"].as_str().unwrap().contains("JSON"));
        assert!(body_of(&seen, 2).get("response_format").is_none());
    }

    fn cfg_preset(kind: ProviderKind, base_url: &str, preset: &str) -> ProviderConfig {
        ProviderConfig { preset: preset.into(), ..cfg(kind, base_url) }
    }

    fn run_level(p: &ProviderConfig, l: Option<Level>) -> Result<AiReply, String> {
        complete_json(p, Some("k"), "sys", "usr", &schema(), 100, Duration::from_secs(5), l)
    }

    #[test]
    fn niveau_dans_la_requete_selon_le_fournisseur() {
        let (addr, seen) = serve(vec![ok(ANTH_OK)]);
        run_level(&cfg(ProviderKind::Anthropic, &addr), Some(Level::Medium)).unwrap();
        let b = body_of(&seen, 0);
        assert_eq!(b["thinking"], json!({"type": "adaptive"}));
        assert_eq!((b["output_config"]["effort"].as_str(), b["output_config"]["format"]["type"].as_str()), (Some("medium"), Some("json_schema")));
        for preset in ["openai", "gemini", "mistral"] {
            let (addr, seen) = serve(vec![ok(OAI_OK)]);
            run_level(&cfg_preset(ProviderKind::OpenAiCompatible, &addr, preset), Some(Level::Medium)).unwrap();
            let b = body_of(&seen, 0);
            assert_eq!(b["reasoning_effort"], "medium", "{preset}");
            assert!(b.get("reasoning").is_none());
        }
        let (addr, seen) = serve(vec![ok(OAI_OK)]);
        run_level(&cfg_preset(ProviderKind::OpenAiCompatible, &addr, "openrouter"), Some(Level::Medium)).unwrap();
        let b = body_of(&seen, 0);
        assert_eq!(b["reasoning"], json!({"effort": "medium"}));
        assert!(b.get("reasoning_effort").is_none());
        // Sans niveau : aucun champ de réflexion.
        let (addr, seen) = serve(vec![ok(OAI_OK), ok(ANTH_OK)]);
        run_level(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap();
        let b = body_of(&seen, 0);
        assert!(b.get("reasoning_effort").is_none() && b.get("reasoning").is_none());
        let (addr, seen) = serve(vec![ok(ANTH_OK)]);
        run_level(&cfg(ProviderKind::Anthropic, &addr), None).unwrap();
        let b = body_of(&seen, 0);
        assert!(b.get("thinking").is_none() && b["output_config"].get("effort").is_none());
    }

    #[test]
    fn refus_de_la_reflexion_rejoue_sans_elle() {
        let refus = status(400, r#"{"error":{"message":"Unsupported value: reasoning_effort"}}"#);
        let (addr, seen) = serve(vec![refus, ok(OAI_OK)]);
        let r = run_level(&cfg(ProviderKind::OpenAiCompatible, &addr), Some(Level::High)).unwrap();
        assert!(r.reasoning_ignored);
        assert_eq!(body_of(&seen, 0)["reasoning_effort"], "high");
        let b = body_of(&seen, 1);
        assert!(b.get("reasoning_effort").is_none() && b.get("reasoning").is_none());
        assert_eq!(b["response_format"]["type"], "json_schema");
        let refus = status(400, r#"{"error":{"message":"thinking: adaptive is not supported"}}"#);
        let (addr, seen) = serve(vec![refus, ok(ANTH_OK)]);
        let r = run_level(&cfg(ProviderKind::Anthropic, &addr), Some(Level::Low)).unwrap();
        assert!(r.reasoning_ignored);
        let b = body_of(&seen, 1);
        assert!(b.get("thinking").is_none() && b["output_config"].get("effort").is_none() && b["output_config"].get("format").is_some());
        let (addr, _) = serve(vec![ok(OAI_OK)]);
        assert!(!run_level(&cfg(ProviderKind::OpenAiCompatible, &addr), Some(Level::Low)).unwrap().reasoning_ignored);
    }

    #[test]
    fn reponse_coupee_par_la_limite_de_jetons() {
        let (addr, _) = serve(vec![ok(r#"{"stop_reason":"max_tokens","content":[{"type":"text","text":"{\"rep"}]}"#)]);
        let e = run_level(&cfg(ProviderKind::Anthropic, &addr), Some(Level::High)).unwrap_err();
        assert!(e.contains("backend.ai.truncated") && e.contains("Élevé"), "{e}");
        let (addr, _) = serve(vec![ok(r#"{"choices":[{"finish_reason":"length","message":{"content":"{\"rep"}}]}"#)]);
        let e = run_level(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap_err();
        assert!(e.contains("backend.ai.truncatedPlain"), "{e}");
    }

    #[test]
    fn jetons_de_reflexion_lus() {
        let body = r#"{"model":"o","choices":[{"finish_reason":"stop","message":{"content":"{\"reponse\":\"x\"}"}}],"usage":{"prompt_tokens":5,"completion_tokens":30,"completion_tokens_details":{"reasoning_tokens":21}}}"#;
        let (addr, _) = serve(vec![ok(body)]);
        let r = run_level(&cfg(ProviderKind::OpenAiCompatible, &addr), Some(Level::Low)).unwrap();
        assert_eq!(r.thinking_tokens, Some(21));
        let (addr, _) = serve(vec![ok(OAI_OK)]);
        assert_eq!(run_level(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap().thinking_tokens, None);
    }

    #[test]
    fn reflexion_prise_en_charge() {
        let sr = |k, preset: &str, url: &str| supports_reasoning(&cfg_preset(k, url, preset), "m");
        assert!(sr(ProviderKind::Anthropic, "", "") && sr(ProviderKind::ClaudeCode, "claude-code", ""));
        for preset in ["openai", "gemini", "mistral", "openrouter"] {
            assert!(sr(ProviderKind::OpenAiCompatible, preset, ""), "{preset}");
        }
        assert!(sr(ProviderKind::OpenAiCompatible, "other", "https://openrouter.ai/api/v1"));
        assert!(!sr(ProviderKind::OpenAiCompatible, "other", "http://localhost:11434/v1"));
        assert!(!sr(ProviderKind::OpenAiCompatible, "", ""));
        assert_eq!((Level::Low.max_tokens(), Level::Medium.max_tokens(), Level::High.max_tokens()), (16384, 24576, 32768)); // was (8192, 16384, 32768)
    }

    #[test]
    fn consigne_du_schema_dans_la_langue() {
        let s = json!({"type": "object"});
        for lang in [Lang::Fr, Lang::En, Lang::Tr] {
            let t = schema_instruction(lang, &s);
            assert!(t.contains("JSON") && t.contains(&s.to_string()), "{t}");
        }
        assert!(schema_instruction(Lang::Fr, &s).starts_with("Réponds"));
        assert!(schema_instruction(Lang::En, &s).starts_with("Answer only"));
        assert!(schema_instruction(Lang::Tr, &s).starts_with("Yalnızca"));
    }

    #[test]
    fn openai_400_sans_rapport_au_format_n_est_pas_rejoue() {
        let (addr, seen) = serve(vec![status(400, r#"{"error":{"message":"bad model"}}"#)]);
        let e = run(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap_err();
        assert!(e.contains("backend.ai.httpError") && e.contains("bad model"), "{e}");
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn lecture_json_pur_bloc_et_accolades() {
        assert_eq!(extract_json(" {\"a\":1} \n").unwrap()["a"], 1);
        assert_eq!(extract_json("Voici :\n```json\n{\"a\":2}\n```\nfin").unwrap()["a"], 2);
        assert_eq!(extract_json("Réponse {\"a\":\"x}y\",\"b\":{\"c\":3}} merci {").unwrap()["b"]["c"], 3);
        assert!(extract_json("pas de json ici").is_none());
    }

    #[test]
    fn reponse_non_json_donne_une_erreur_avec_le_debut() {
        let body = serde_json::to_string(&json!({"choices": [{"message": {"content": "x".repeat(500)}}]})).unwrap();
        let (addr, _) = serve(vec![ok(&body)]);
        let e = run(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap_err();
        assert!(e.contains("backend.ai.badReply"), "{e}");
        assert!(e.contains(&"x".repeat(200)) && !e.contains(&"x".repeat(201)), "{e}");
    }

    #[test]
    fn liste_anthropic() {
        let body = r#"{"data":[{"id":"claude-b","display_name":"Claude B","max_input_tokens":200000,"max_tokens":64000},{"id":"claude-a"},{"id":"claude-sonnet-4-6-20260101","max_input_tokens":200000}]}"#;
        let (addr, seen) = serve(vec![ok(body)]);
        let l = list_models(&cfg(ProviderKind::Anthropic, &addr), Some("k1")).unwrap();
        assert_eq!(l.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["claude-a", "claude-b", "claude-sonnet-4-6-20260101"]);
        assert_eq!((l[1].display_name.as_deref(), l[1].context_tokens, l[1].max_output_tokens), (Some("Claude B"), Some(200000), Some(64000)));
        assert_eq!(l[1].price_source, PriceSource::Unknown);
        assert_eq!((l[2].context_tokens, l[2].max_output_tokens, l[2].price_in_per_mtok), (Some(200000), Some(128000), Some(3.0)));
        assert_eq!(l[2].price_source, PriceSource::Table { date: "2026-12-03".into() });
        let head = head_of(&seen, 0);
        assert!(head.starts_with("get /v1/models") && head.contains("x-api-key: k1") && head.contains("anthropic-version"));
    }

    #[test]
    fn liste_mistral_sans_prix() {
        let (addr, _) = serve(vec![ok(r#"{"data":[{"id":"mistral-large-latest","max_context_length":131072}]}"#)]);
        let l = list_models(&cfg(ProviderKind::OpenAiCompatible, &addr), Some("k")).unwrap();
        assert_eq!((l[0].context_tokens, l[0].price_source.clone(), l[0].price_in_per_mtok), (Some(131072), PriceSource::Unknown, None));
    }

    #[test]
    fn liste_compatible_openai_avec_prix_openrouter() {
        let body = r#"{"data":[{"id":"z/model","context_length":128000,"pricing":{"prompt":"0.000003","completion":"0.000015"}},{"id":"a/model","max_context_length":8192}]}"#;
        let (addr, seen) = serve(vec![ok(body)]);
        let l = list_models(&cfg(ProviderKind::OpenAiCompatible, &format!("{addr}/api/v1")), None).unwrap();
        assert_eq!(l[0].id, "a/model");
        assert_eq!((l[0].context_tokens, l[0].price_source.clone()), (Some(8192), PriceSource::Unknown));
        assert_eq!(l[1].context_tokens, Some(128000));
        assert!((l[1].price_in_per_mtok.unwrap() - 3.0).abs() < 1e-9 && (l[1].price_out_per_mtok.unwrap() - 15.0).abs() < 1e-9);
        assert_eq!(l[1].price_source, PriceSource::Provider);
        assert!(head_of(&seen, 0).starts_with("get /api/v1/models "));
    }

    #[test]
    fn erreur_401_sans_la_cle() {
        let (addr, _) = serve(vec![status(401, r#"{"error":{"message":"Invalid key sk-secret-123 rejected"}}"#)]);
        let e = run(&cfg(ProviderKind::Anthropic, &addr), Some("sk-secret-123")).unwrap_err();
        assert!(e.contains("backend.ai.auth") && e.contains("Invalid key"), "{e}");
        assert!(!e.contains("sk-secret-123"), "{e}");
        let (addr, _) = serve(vec![status(403, "interdit sk-secret-123")]);
        let e = list_models(&cfg(ProviderKind::OpenAiCompatible, &addr), Some("sk-secret-123")).unwrap_err();
        assert!(e.contains("backend.ai.auth") && !e.contains("sk-secret-123"), "{e}");
    }

    #[test]
    fn erreurs_404_429_autre() {
        let (addr, _) = serve(vec![status(404, r#"{"error":{"message":"model not found"}}"#)]);
        let e = run(&cfg(ProviderKind::Anthropic, &addr), Some("k")).unwrap_err();
        assert!(e.contains("backend.ai.noModel") && e.contains("model not found"), "{e}");
        let (addr, _) = serve(vec![status(429, r#"{"error":{"message":"slow down"}}"#)]);
        let e = run(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap_err();
        assert!(e.contains("backend.ai.rateLimit") && e.contains("slow down"), "{e}");
        let (addr, _) = serve(vec![status(500, "boum")]);
        let e = run(&cfg(ProviderKind::OpenAiCompatible, &addr), None).unwrap_err();
        assert!(e.contains("backend.ai.httpError") && e.contains("500") && e.contains("boum"), "{e}");
    }

    #[test]
    fn delai_depasse() {
        // Un serveur qui accepte et ne répond jamais.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let held: Vec<_> = l.incoming().take(1).flatten().collect();
            std::thread::sleep(Duration::from_secs(3));
            drop(held);
        });
        let e = complete_json(&cfg(ProviderKind::OpenAiCompatible, &addr), None, "s", "u", &schema(), 10, Duration::from_millis(300), None).unwrap_err();
        assert!(e.contains("backend.ai.timeout"), "{e}");
    }

    #[test]
    fn connexion_refusee() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", l.local_addr().unwrap());
        drop(l);
        let e = run(&cfg(ProviderKind::OpenAiCompatible, &addr), Some("sk-k")).unwrap_err();
        assert!(e.contains("backend.ai.connect") && !e.contains("sk-k"), "{e}");
    }

    #[test]
    fn claude_code_alias_fixes() {
        let m = list_models(&cfg(ProviderKind::ClaudeCode, ""), None).unwrap();
        let ids: Vec<&str> = m.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["default", "sonnet", "opus", "haiku"]);
        assert!(m.iter().all(|x| x.price_source == PriceSource::Subscription));
    }

    #[test]
    fn schema_refused_by_anthropic_is_recognised() {
        let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"output_config.format.schema: Invalid schema: Enum value 1 does not match declared type '['integer', 'null']'"}}"#;
        assert!(refuses_output_format(400, body));
        assert!(!refuses_output_format(401, body) && !refuses_output_format(400, "max_tokens: too large"));
    }
}
