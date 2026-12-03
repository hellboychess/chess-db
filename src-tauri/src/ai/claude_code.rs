//! Fournisseur « Claude (abonnement) » (phase 1.2) : on lance la CLI Claude Code de
//! l'utilisateur (`claude -p`), qui utilise sa connexion à son abonnement. Aucune clé :
//! les variables d'environnement d'API sont retirées du processus enfant, et on ne lit
//! jamais le fichier d'identifiants de la CLI (seulement la sortie de `auth status`).
//!
//! La consigne de l'utilisateur passe par l'entrée standard, jamais par la ligne de
//! commande (visible dans la liste des processus).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use super::client::{extract_json, first_chars, AiReply, Level};

/// Délai des sondes `--version` et `auth status`.
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

/// Ce que l'on sait de l'installation de Claude Code.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeStatus {
    /// Chemin du programme trouvé.
    pub found: Option<String>,
    pub version: Option<String>,
    /// `None` : on ne sait pas.
    pub logged_in: Option<bool>,
    pub detail: Option<String>,
}

/// La CLI : `claude.exe` puis `claude.cmd` dans le PATH, puis les dossiers d'installation usuels.
pub fn find_claude() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    for name in ["claude.exe", "claude.cmd"] {
        if let Some(p) = dirs.iter().map(|d| d.join(name)).find(|p| p.is_file()) {
            return Some(p);
        }
    }
    let home = |var: &str, rest: &[&str]| std::env::var_os(var).map(|b| rest.iter().fold(PathBuf::from(b), |p, s| p.join(s)));
    [home("USERPROFILE", &[".local", "bin", "claude.exe"]), home("APPDATA", &["npm", "claude.cmd"])]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
}

pub fn claude_status() -> ClaudeStatus {
    match find_claude() {
        Some(exe) => status_with(&exe),
        None => ClaudeStatus { found: None, version: None, logged_in: None, detail: None },
    }
}

/// Même chose avec un programme donné (les tests passent une fausse CLI).
pub fn status_with(exe: &Path) -> ClaudeStatus {
    let found = Some(exe.display().to_string());
    let version = match exec(exe, &["--version".into()], None, PROBE_TIMEOUT, &[]) {
        Ok(o) => parse_version(&o.stdout),
        Err(e) => return ClaudeStatus { found, version: None, logged_in: None, detail: Some(e) },
    };
    match exec(exe, &["auth".into(), "status".into(), "--text".into()], None, PROBE_TIMEOUT, &[]) {
        Ok(o) => ClaudeStatus { found, version, logged_in: parse_login(&format!("{}\n{}", o.stdout, o.stderr)), detail: None },
        Err(e) => ClaudeStatus { found, version, logged_in: None, detail: Some(e) },
    }
}

/// « 2.1.332 (Claude Code) » -> « 2.1.332 ».
fn parse_version(out: &str) -> Option<String> {
    out.split_whitespace().next().map(str::to_owned)
}

/// Une ligne « Login method: … » : connecté ; « not logged in » ou « log in » : déconnecté ; sinon inconnu.
fn parse_login(out: &str) -> Option<bool> {
    if out.lines().any(|l| l.trim_start().starts_with("Login method:")) {
        return Some(true);
    }
    let low = out.to_lowercase();
    if low.contains("not logged in") || low.contains("log in") {
        return Some(false);
    }
    None
}

struct Out {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn lire<R: Read + Send + 'static>(mut r: R) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = r.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    })
}

/// Lance `exe` (un `.cmd` passe par cmd.exe, que la bibliothèque standard protège), dans le
/// dossier du programme, sans fenêtre, sans variables d'API. `env` s'ajoute avant le retrait (tests).
fn exec(exe: &Path, args: &[String], stdin: Option<&str>, timeout: Duration, env: &[(&str, &str)]) -> Result<Out, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = exe.parent().filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.env_remove("ANTHROPIC_API_KEY").env_remove("ANTHROPIC_AUTH_TOKEN").env_remove("CLAUDE_CODE_EFFORT_LEVEL");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            crate::msg!("backend.ai.claudeNotInstalled").to_owned()
        } else {
            crate::msg!("backend.ai.claudeError", detail = e.to_string())
        }
    })?;
    if let (Some(text), Some(mut si)) = (stdin, child.stdin.take()) {
        let text = text.to_owned();
        std::thread::spawn(move || {
            let _ = si.write_all(text.as_bytes());
        });
    }
    let out = lire(child.stdout.take().expect("stdout"));
    let err = lire(child.stderr.take().expect("stderr"));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                // Les lecteurs ne sont pas attendus : un petit-enfant peut garder les tuyaux ouverts.
                return Err(crate::msg!("backend.ai.timeout").to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(crate::msg!("backend.ai.claudeError", detail = e.to_string())),
        }
    };
    Ok(Out { code: status.code(), stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

/// Une réponse JSON conforme à `schema`, par `claude -p`. `model` : alias (`sonnet`…), `default`/`None` = celui de la CLI.
pub fn run(exe: &Path, model: Option<&str>, system: &str, user: &str, schema: &Value, timeout: Duration, reasoning: Option<Level>) -> Result<AiReply, String> {
    run_with(exe, model, system, user, schema, timeout, reasoning, &[])
}

fn run_with(exe: &Path, model: Option<&str>, system: &str, user: &str, schema: &Value, timeout: Duration, reasoning: Option<Level>, env: &[(&str, &str)]) -> Result<AiReply, String> {
    let started = Instant::now();
    let alias = model.map(str::trim).filter(|m| !m.is_empty()).unwrap_or("default");
    let mut args: Vec<String> = vec!["-p".into(), "--output-format".into(), "json".into(), "--json-schema".into(), schema.to_string()];
    if alias != "default" {
        args.extend(["--model".into(), alias.to_owned()]);
    }
    if let Some(l) = reasoning {
        args.extend(["--effort".into(), l.as_str().to_owned()]);
    }
    // Deux tours : avec un seul, la CLI s'arrête en erreur dès qu'un schéma est demandé.
    args.extend(["--tools", "", "--disallowedTools", "mcp__*", "--max-turns", "2", "--no-session-persistence", "--system-prompt"].map(String::from));
    args.push(system.to_owned());
    let out = exec(exe, &args, Some(user), timeout, env)?;
    let wall = started.elapsed().as_millis() as u64;
    if let Ok(v) = serde_json::from_str::<Value>(out.stdout.trim()) {
        if v.is_object() {
            return parse_envelope(&v, alias, wall);
        }
    }
    let detail = first_chars(if out.stderr.trim().is_empty() { out.stdout.trim() } else { out.stderr.trim() }, 200);
    match out.code {
        Some(0) => Err(crate::msg!("backend.ai.badReply", text = detail)),
        code => Err(crate::msg!("backend.ai.claudeExit", code = code.unwrap_or(-1), detail = detail)),
    }
}

/// L'enveloppe JSON de `--output-format json`. `wall_ms` sert si la CLI ne donne pas `duration_ms`.
pub fn parse_envelope(v: &Value, alias: &str, wall_ms: u64) -> Result<AiReply, String> {
    let result = v["result"].as_str().unwrap_or_default();
    if v["is_error"].as_bool().unwrap_or(false) || v["subtype"].as_str().is_some_and(|s| s != "success") {
        let errors: Vec<&str> = v["errors"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let text = if !result.trim().is_empty() {
            result.trim().to_owned()
        } else if !errors.is_empty() {
            errors.join(" ; ")
        } else {
            v["subtype"].as_str().unwrap_or("erreur inconnue").to_owned()
        };
        return Err(crate::msg!("backend.ai.claudeError", detail = first_chars(&text, 300)));
    }
    let structured = v.get("structured_output").filter(|s| !s.is_null());
    let json = match structured {
        Some(s) => s.clone(),
        None => extract_json(result).ok_or_else(|| crate::msg!("backend.ai.badReply", text = first_chars(result, 200)))?,
    };
    let text = if result.is_empty() { json.to_string() } else { result.to_owned() };
    let tokens = |k: &str| v["usage"].get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
    let model = v["modelUsage"].as_object().and_then(|m| m.keys().next().cloned()).unwrap_or_else(|| alias.to_owned());
    // Avec le cache, `input_tokens` ne compte presque rien : on y ajoute les jetons lus et écrits dans le cache.
    let input = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]
        .iter()
        .map(|k| tokens(k))
        .fold(None, |acc: Option<u32>, t| match (acc, t) {
            (None, t) => t,
            (a, None) => a,
            (Some(a), Some(t)) => Some(a.saturating_add(t)),
        });
    Ok(AiReply {
        json,
        text,
        model,
        input_tokens: input,
        output_tokens: tokens("output_tokens"),
        ms: v["duration_ms"].as_u64().unwrap_or(wall_ms),
        reasoning_ignored: false,
        // Détail de la sortie (`output_tokens_details.thinking_tokens`) quand le CLI le donne.
        thinking_tokens: v["usage"]["output_tokens_details"].get("thinking_tokens").or_else(|| v["usage"].get("thinking_tokens")).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ai/testdata").join(name)).unwrap()
    }

    fn schema() -> Value {
        json!({"type": "object", "properties": {"reponse": {"type": "string"}}, "required": ["reponse"]})
    }

    /// Dossier de la fausse CLI, supprimé à la fin du test (même s'il échoue).
    struct Fake {
        dir: PathBuf,
        exe: PathBuf,
    }

    impl Fake {
        /// `corps` : les lignes du script, après l'enregistrement des arguments, de l'environnement et de l'entrée.
        fn new(test: &str, corps: &str) -> Fake {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("ai-fake").join(test);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("claude.cmd");
            let script = format!("@echo off\r\necho %* > \"%~dp0args.txt\"\r\nset > \"%~dp0env.txt\"\r\nmore > \"%~dp0stdin.txt\"\r\n{corps}\r\n");
            std::fs::write(&exe, script).unwrap();
            Fake { dir, exe }
        }

        fn read(&self, f: &str) -> String {
            std::fs::read_to_string(self.dir.join(f)).unwrap_or_default()
        }

        /// Le script affiche le contenu de `contenu`.
        fn avec_sortie(test: &str, contenu: &str) -> Fake {
            let f = Fake::new(test, "type \"%~dp0sortie.json\"");
            std::fs::write(f.dir.join("sortie.json"), contenu).unwrap();
            f
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn lancer(f: &Fake) -> Result<AiReply, String> {
        run_with(&f.exe, Some("sonnet"), "consigne systeme", "PROMPT-UTILISATEUR-UNIQUE", &schema(), Duration::from_secs(30), None, &[("ANTHROPIC_API_KEY", "sk-secret")])
    }

    #[cfg(windows)]
    #[test]
    fn succes() {
        let f = Fake::avec_sortie("succes", &fixture("claude_envelope_ok.json"));
        let r = lancer(&f).unwrap();
        assert_eq!(r.json, json!({"reponse": "pong"}));
        assert_eq!(r.model, "claude-haiku-5-5");
        assert_eq!((r.input_tokens, r.output_tokens, r.ms), (Some(2 + 3505 + 1508), Some(276), 3711));
        let args = f.read("args.txt");
        for a in ["-p", "--output-format json", "--json-schema", "--model sonnet", "--max-turns 2", "--no-session-persistence", "--disallowedTools mcp__*", "--system-prompt"] {
            assert!(args.contains(a), "{a} absent de {args}");
        }
        assert!(!args.contains("PROMPT-UTILISATEUR-UNIQUE"), "{args}");
        assert!(f.read("stdin.txt").contains("PROMPT-UTILISATEUR-UNIQUE"));
        let env = f.read("env.txt");
        assert!(!env.contains("ANTHROPIC_API_KEY") && !env.contains("sk-secret") && !env.contains("ANTHROPIC_AUTH_TOKEN"), "clé d'API transmise");
    }

    #[cfg(windows)]
    #[test]
    fn alias_default_sans_model() {
        let f = Fake::avec_sortie("alias_default", &fixture("claude_envelope_ok.json"));
        run(&f.exe, Some("default"), "s", "u", &schema(), Duration::from_secs(30), None).unwrap();
        assert!(!f.read("args.txt").contains("--model"));
    }

    #[cfg(windows)]
    #[test]
    fn niveau_de_reflexion_en_argument_et_sans_variable() {
        let f = Fake::avec_sortie("effort", &fixture("claude_envelope_ok.json"));
        run_with(&f.exe, Some("sonnet"), "s", "u", &schema(), Duration::from_secs(30), Some(Level::High), &[("CLAUDE_CODE_EFFORT_LEVEL", "low")]).unwrap();
        assert!(f.read("args.txt").contains("--effort high"), "{}", f.read("args.txt"));
        assert!(!f.read("env.txt").contains("CLAUDE_CODE_EFFORT_LEVEL"));
        let g = Fake::avec_sortie("sans_effort", &fixture("claude_envelope_ok.json"));
        lancer(&g).unwrap();
        assert!(!g.read("args.txt").contains("--effort"));
    }

    #[test]
    fn jetons_d_entree_avec_cache() {
        let v = json!({"is_error": false, "subtype": "success", "result": "{\"a\":1}", "usage": {"input_tokens": 2, "cache_creation_input_tokens": 5500, "output_tokens": 9}});
        assert_eq!(parse_envelope(&v, "haiku", 1).unwrap().input_tokens, Some(5502));
        let v = json!({"is_error": false, "subtype": "success", "result": "{\"a\":1}", "usage": {"cache_read_input_tokens": 7}});
        assert_eq!(parse_envelope(&v, "haiku", 1).unwrap().input_tokens, Some(7));
    }

    #[test]
    fn jetons_de_reflexion_quand_presents() {
        let base = |usage: Value| json!({"is_error": false, "subtype": "success", "result": "{\"a\":1}", "usage": usage});
        assert_eq!(parse_envelope(&base(json!({"output_tokens": 9, "output_tokens_details": {"thinking_tokens": 4}})), "haiku", 1).unwrap().thinking_tokens, Some(4));
        assert_eq!(parse_envelope(&base(json!({"thinking_tokens": 6})), "haiku", 1).unwrap().thinking_tokens, Some(6));
        assert_eq!(parse_envelope(&base(json!({"output_tokens": 9})), "haiku", 1).unwrap().thinking_tokens, None);
    }

    #[cfg(windows)]
    #[test]
    fn jetons_partiels() {
        let mut v: Value = serde_json::from_str(&fixture("claude_envelope_ok.json")).unwrap();
        v["usage"].as_object_mut().unwrap().remove("output_tokens");
        v.as_object_mut().unwrap().remove("duration_ms");
        let f = Fake::avec_sortie("partiel", &v.to_string());
        let r = lancer(&f).unwrap();
        assert_eq!((r.input_tokens, r.output_tokens), (Some(2 + 3505 + 1508), None));
    }

    #[cfg(windows)]
    #[test]
    fn erreur_de_la_cli() {
        let f = Fake::avec_sortie("is_error", &fixture("claude_envelope_max_turns.json"));
        let e = lancer(&f).unwrap_err();
        assert!(e.contains("backend.ai.claudeError") && e.contains("maximum number of turns"), "{e}");
    }

    #[cfg(windows)]
    #[test]
    fn sortie_non_nulle() {
        let f = Fake::new("exit3", "echo boum 1>&2\r\nexit /b 3");
        let e = lancer(&f).unwrap_err();
        assert!(e.contains("backend.ai.claudeExit") && e.contains("\"code\":3") && e.contains("boum"), "{e}");
    }

    #[cfg(windows)]
    #[test]
    fn delai_depasse() {
        let f = Fake::new("timeout", "ping -n 30 127.0.0.1 >nul");
        let t = Instant::now();
        let e = run(&f.exe, None, "s", "u", &schema(), Duration::from_secs(2), None).unwrap_err();
        assert!(e.contains("backend.ai.timeout"), "{e}");
        assert!(t.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn programme_absent() {
        let e = run(Path::new("C:/introuvable/claude.exe"), None, "s", "u", &schema(), Duration::from_secs(2), None).unwrap_err();
        assert!(e.contains("backend.ai.claudeNotInstalled"), "{e}");
    }

    #[test]
    fn enveloppe_sans_structured_output() {
        let v = json!({"is_error": false, "subtype": "success", "result": "```json\n{\"a\":1}\n```"});
        let r = parse_envelope(&v, "haiku", 42).unwrap();
        assert_eq!((r.json, r.model, r.ms, r.input_tokens), (json!({"a": 1}), "haiku".to_owned(), 42, None));
    }

    #[test]
    fn etat_depuis_les_fixtures() {
        assert_eq!(parse_version(&fixture("claude_version.txt")).as_deref(), Some("2.1.332"));
        assert_eq!(parse_login(&fixture("claude_auth_status.txt")), Some(true));
        assert_eq!(parse_login("Not logged in. Run claude then /login"), Some(false));
        assert_eq!(parse_login("quelque chose d'autre"), None);
    }

    #[cfg(windows)]
    #[test]
    fn etat_avec_fausse_cli() {
        let f = Fake::new("etat", "if \"%1\"==\"--version\" (echo 2.1.332 ^(Claude Code^)) else (echo Not logged in)");
        let s = status_with(&f.exe);
        assert_eq!((s.version.as_deref(), s.logged_in), (Some("2.1.332"), Some(false)));
        assert!(s.found.is_some());
    }
}
