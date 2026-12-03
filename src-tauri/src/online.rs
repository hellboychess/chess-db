//! Téléchargements de l'import en ligne (The Week in Chess, parties d'un joueur
//! Lichess ou Chess.com).
//!
//! Tout ce qui sort du réseau est lu EN MÉMOIRE par petits lots (un numéro de TWIC,
//! un mois de Chess.com, quelques centaines de parties Lichess), puis importé d'un
//! bloc : une coupure du réseau ou un clic sur Annuler ne laisse jamais un lot à
//! moitié importé, et ce qui a été mémorisé dans la base (dernier numéro, dernière
//! partie) correspond exactement à ce qui y est (voir `Database::import_pgn_marked`).

use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use ureq::Agent;
use ureq::http::Response;

pub mod chesscom;
pub mod lichess;
pub mod player;
pub mod twic;

/// Nom envoyé aux sites (en-tête User-Agent) : générique, sans rien sur l'utilisateur.
pub const USER_AGENT: &str = concat!("ChessDB/", env!("CARGO_PKG_VERSION"), " (desktop application)");

/// Attente après un refus « trop de requêtes » (429) : Lichess demande une minute entière.
const WAIT_AFTER_429: Duration = Duration::from_secs(60);
/// Nombre de refus 429 de suite acceptés pour une même adresse avant d'abandonner.
const MAX_429: u32 = 3;
/// Taille maximale d'une réponse lue en mémoire (un numéro de TWIC fait ~3 Mo,
/// un mois de Chess.com quelques Mo).
pub const MAX_BODY: u64 = 256 << 20;

/// Étape en cours d'un import en ligne (barre de progression).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// Recherche de ce qu'il y a à télécharger (numéros parus, mois d'archives…).
    Listing,
    Downloading,
    /// Le site a demandé d'attendre (refus 429).
    Waiting,
    Importing,
    /// Index des positions des nouvelles parties.
    Indexing,
}

/// Ce dont une source (TWIC, Lichess, Chess.com) a besoin pour importer : écrite
/// contre ce trait, elle se teste sans Tauri (base temporaire, serveur local).
pub trait Job {
    fn http(&self) -> &Http;
    /// Change d'étape (barre de progression).
    fn stage(&mut self, stage: Stage, current: u64, total: u64, label: &str);
    /// Télécharge `url` en mémoire (au plus `limit` octets), progression affichée.
    fn download(&mut self, url: &str, accept: Option<&str>, limit: u64) -> Result<Vec<u8>, FetchError>;
    /// Valeur notée dans la base par un import précédent.
    fn source(&self, key: &str) -> Result<Option<String>, String>;
    /// Importe un lot de texte PGN d'un bloc et note `marks` dans la même transaction ;
    /// renvoie le nombre de parties importées.
    fn import_lot(&mut self, pgn: &[u8], marks: &[(&str, &str)]) -> Result<u64, String>;
    /// Parties déjà présentes, laissées de côté.
    fn skipped(&mut self, n: u64);
    /// Parmi `urls`, celles que des parties de la base portent déjà (Site ou autre tag).
    fn known_urls(&self, urls: &[&str]) -> Result<std::collections::HashSet<String>, String>;

    fn is_cancelled(&self) -> bool {
        self.http().cancel().is_cancelled()
    }

    /// Réponse JSON lue dans le type `T`.
    fn json<T: DeserializeOwned>(&mut self, url: &str) -> Result<T, FetchError>
    where
        Self: Sized,
    {
        let bytes = self.download(url, Some("application/json"), MAX_BODY)?;
        serde_json::from_slice(&bytes).map_err(network)
    }
}

/// Interrupteur d'annulation partagé entre la commande « Annuler » et le travail.
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// Attend `d`, ou moins si l'annulation arrive entre-temps.
    fn sleep(&self, d: Duration) -> Result<(), FetchError> {
        let end = Instant::now() + d;
        loop {
            if self.is_cancelled() {
                return Err(FetchError::Cancelled);
            }
            let now = Instant::now();
            if now >= end {
                return Ok(());
            }
            std::thread::sleep((end - now).min(Duration::from_millis(100)));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// L'utilisateur a annulé.
    Cancelled,
    /// 404 ou 410 : la ressource n'existe pas (numéro de TWIC pas encore paru, joueur inconnu…).
    NotFound,
    /// Le site refuse encore après plusieurs attentes d'une minute.
    TooManyRequests,
    /// Autre réponse HTTP inattendue.
    Status(u16),
    /// Réponse plus grande que la limite donnée.
    TooLarge,
    /// Réseau, TLS, délai dépassé, réponse illisible…
    Network(String),
}

impl FetchError {
    /// Message pour l'utilisateur (clé de traduction, voir `crate::msg!`).
    pub fn message(&self, url: &str) -> String {
        match self {
            FetchError::Cancelled => crate::msg!("backend.cmd.onlineCancelled").to_owned(),
            FetchError::NotFound => crate::msg!("backend.cmd.onlineNotFound", url = url),
            FetchError::TooManyRequests => crate::msg!("backend.cmd.onlineTooManyRequests", url = url),
            FetchError::Status(code) => crate::msg!("backend.cmd.onlineStatus", url = url, status = *code as u64),
            FetchError::TooLarge => crate::msg!("backend.cmd.onlineTooLarge", url = url),
            FetchError::Network(e) => crate::msg!("backend.cmd.onlineNetwork", url = url, error = e.as_str()),
        }
    }
}

fn network(e: impl std::fmt::Display) -> FetchError {
    FetchError::Network(e.to_string())
}

/// Client HTTP d'un travail d'import : en-tête User-Agent, délais, attente après un
/// refus 429, annulation vérifiée pendant les attentes et pendant la lecture.
pub struct Http {
    agent: Agent,
    cancel: Cancel,
    wait_after_429: Duration,
}

impl Http {
    pub fn new(cancel: Cancel) -> Self {
        let agent: Agent = Agent::config_builder()
            .user_agent(USER_AGENT)
            // Les codes d'erreur sont traités ici (404, 429…), pas comme des erreurs d'ureq.
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            // Une réponse lue en mémoire ne dure jamais aussi longtemps ; au-delà, le
            // site ne répond plus et il vaut mieux abandonner que bloquer Annuler.
            .timeout_recv_body(Some(Duration::from_secs(15 * 60)))
            .proxy(ureq::Proxy::try_from_env())
            .build()
            .into();
        Self { agent, cancel, wait_after_429: WAIT_AFTER_429 }
    }

    pub fn cancel(&self) -> &Cancel {
        &self.cancel
    }

    /// Change l'attente après un refus 429 (tests).
    #[doc(hidden)]
    pub fn with_wait_after_429(mut self, d: Duration) -> Self {
        self.wait_after_429 = d;
        self
    }

    /// Requête GET ; après un refus 429, attend puis recommence (au plus [`MAX_429`]
    /// fois). `on_wait` reçoit la durée d'attente, pour l'afficher.
    fn send(
        &self,
        url: &str,
        accept: Option<&str>,
        head: bool,
        on_wait: &mut dyn FnMut(Duration),
    ) -> Result<Response<ureq::Body>, FetchError> {
        let mut refused = 0;
        loop {
            if self.cancel.is_cancelled() {
                return Err(FetchError::Cancelled);
            }
            let result = if head {
                self.agent.head(url).call()
            } else {
                let mut req = self.agent.get(url);
                if let Some(a) = accept {
                    req = req.header("Accept", a);
                }
                req.call()
            };
            let resp = result.map_err(network)?;
            match resp.status().as_u16() {
                200..=299 => return Ok(resp),
                404 | 410 => return Err(FetchError::NotFound),
                429 => {
                    refused += 1;
                    if refused > MAX_429 {
                        return Err(FetchError::TooManyRequests);
                    }
                    // Lichess demande une minute ; un Retry-After plus long est respecté.
                    let asked = resp
                        .headers()
                        .get("Retry-After")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.trim().parse::<u64>().ok())
                        .map(Duration::from_secs)
                        .unwrap_or_default();
                    let wait = self.wait_after_429.max(asked.min(Duration::from_secs(600)));
                    on_wait(wait);
                    self.cancel.sleep(wait)?;
                }
                code => return Err(FetchError::Status(code)),
            }
        }
    }

    /// La ressource existe-t-elle ? (requête HEAD ; 404 / 410 = non).
    pub fn exists(&self, url: &str) -> Result<bool, FetchError> {
        match self.send(url, None, true, &mut |_| {}) {
            Ok(_) => Ok(true),
            Err(FetchError::NotFound) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Lit toute la réponse en mémoire (au plus `limit` octets). `on_bytes(lus, total)`
    /// est appelé au fil de la lecture ; `on_wait` pendant une attente après un 429.
    pub fn get_bytes(
        &self,
        url: &str,
        accept: Option<&str>,
        limit: u64,
        on_bytes: &mut dyn FnMut(u64, Option<u64>),
        on_wait: &mut dyn FnMut(Duration),
    ) -> Result<Vec<u8>, FetchError> {
        let resp = self.send(url, accept, false, on_wait)?;
        let total = resp
            .headers()
            .get("Content-Length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if total.is_some_and(|t| t > limit) {
            return Err(FetchError::TooLarge);
        }
        // La limite d'ureq est mise juste au-dessus de la nôtre : c'est nous qui la signalons.
        let mut reader = resp.into_body().into_with_config().limit(limit.saturating_add(1)).reader();
        let mut out = Vec::with_capacity(total.unwrap_or(64 << 10).min(limit) as usize);
        let mut buf = vec![0u8; 64 << 10];
        loop {
            if self.cancel.is_cancelled() {
                return Err(FetchError::Cancelled);
            }
            let n = reader.read(&mut buf).map_err(network)?;
            if n == 0 {
                break;
            }
            if out.len() as u64 + n as u64 > limit {
                return Err(FetchError::TooLarge);
            }
            out.extend_from_slice(&buf[..n]);
            on_bytes(out.len() as u64, total);
        }
        Ok(out)
    }

    /// Texte de la réponse (UTF-8, caractères invalides remplacés).
    pub fn get_text(&self, url: &str, on_wait: &mut dyn FnMut(Duration)) -> Result<String, FetchError> {
        let bytes = self.get_bytes(url, None, MAX_BODY, &mut |_, _| {}, on_wait)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Réponse JSON lue dans le type `T`.
    pub fn get_json<T: DeserializeOwned>(&self, url: &str, on_wait: &mut dyn FnMut(Duration)) -> Result<T, FetchError> {
        let bytes = self.get_bytes(url, Some("application/json"), MAX_BODY, &mut |_, _| {}, on_wait)?;
        serde_json::from_slice(&bytes).map_err(network)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    /// Réponse du serveur de test : code, en-têtes, corps.
    pub(crate) type Reply = (u16, Vec<(String, String)>, Vec<u8>);

    /// Petit serveur HTTP local : répond, dans l'ordre, les réponses données (une par
    /// connexion), puis 404. Renvoie l'adresse de base et les requêtes reçues.
    pub(crate) fn serve(responses: Vec<Reply>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            let mut responses = responses.into_iter();
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            content_length = v.trim().parse().unwrap_or(0);
                        }
                    }
                    request.push_str(&line);
                }
                // Le corps (requêtes POST) est ajouté à la requête retenue, après une ligne vide.
                if content_length > 0 {
                    let mut body = vec![0u8; content_length];
                    if std::io::Read::read_exact(&mut reader, &mut body).is_ok() {
                        request.push_str("\r\n");
                        request.push_str(&String::from_utf8_lossy(&body));
                    }
                }
                seen2.lock().unwrap().push(request);
                let (status, headers, body) = responses.next().unwrap_or((404, vec![], b"not found".to_vec()));
                let mut out = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
                for (k, v) in headers {
                    out.push_str(&format!("{k}: {v}\r\n"));
                }
                out.push_str("\r\n");
                let _ = stream.write_all(out.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (addr, seen)
    }

    /// [`Job`] des tests : base temporaire, étapes et parties sautées retenues.
    pub(crate) struct TestJob {
        pub http: Http,
        pub db: crate::storage::Database,
        pub stages: Vec<(Stage, u64, u64, String)>,
        pub skipped: u64,
        pub lots: u64,
    }

    impl TestJob {
        pub fn new(dir: &std::path::Path) -> Self {
            Self {
                http: Http::new(Cancel::new()).with_wait_after_429(Duration::from_millis(5)),
                db: crate::storage::Database::open(dir).unwrap(),
                stages: Vec::new(),
                skipped: 0,
                lots: 0,
            }
        }
    }

    impl Job for TestJob {
        fn http(&self) -> &Http {
            &self.http
        }
        fn stage(&mut self, stage: Stage, current: u64, total: u64, label: &str) {
            self.stages.push((stage, current, total, label.to_owned()));
        }
        fn download(&mut self, url: &str, accept: Option<&str>, limit: u64) -> Result<Vec<u8>, FetchError> {
            self.http.get_bytes(url, accept, limit, &mut |_, _| {}, &mut |_| {})
        }
        fn source(&self, key: &str) -> Result<Option<String>, String> {
            self.db.import_source(key).map_err(|e| e.to_string())
        }
        fn import_lot(&mut self, pgn: &[u8], marks: &[(&str, &str)]) -> Result<u64, String> {
            self.lots += 1;
            let r = self.db.import_pgn_marked(pgn, |_| {}, marks).map_err(|e| e.to_string())?;
            Ok(r.games)
        }
        fn skipped(&mut self, n: u64) {
            self.skipped += n;
        }
        fn known_urls(&self, urls: &[&str]) -> Result<std::collections::HashSet<String>, String> {
            self.db.known_urls(urls.iter().copied()).map_err(|e| e.to_string())
        }
    }

    #[test]
    fn retries_after_429_then_reads_the_body() {
        let (base, seen) = serve(vec![(429, vec![], vec![]), (200, vec![], b"[Event \"x\"]".to_vec())]);
        let http = Http::new(Cancel::new()).with_wait_after_429(Duration::from_millis(20));
        let mut waits = 0;
        let text = http.get_text(&format!("{base}/a"), &mut |_| waits += 1).unwrap();
        assert_eq!(text, "[Event \"x\"]");
        assert_eq!(waits, 1);
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].to_ascii_lowercase().contains(&format!("user-agent: {}", USER_AGENT.to_ascii_lowercase())));
    }

    #[test]
    fn gives_up_after_repeated_429() {
        let (base, _) = serve(vec![(429, vec![], vec![]); 5]);
        let http = Http::new(Cancel::new()).with_wait_after_429(Duration::from_millis(5));
        assert_eq!(http.get_text(&format!("{base}/a"), &mut |_| {}), Err(FetchError::TooManyRequests));
    }

    #[test]
    fn not_found_and_status() {
        let (base, _) = serve(vec![(404, vec![], vec![]), (503, vec![], vec![]), (200, vec![], vec![]), (410, vec![], vec![])]);
        let http = Http::new(Cancel::new());
        assert_eq!(http.get_text(&format!("{base}/a"), &mut |_| {}), Err(FetchError::NotFound));
        assert_eq!(http.get_text(&format!("{base}/b"), &mut |_| {}), Err(FetchError::Status(503)));
        assert_eq!(http.exists(&format!("{base}/c")), Ok(true));
        assert_eq!(http.exists(&format!("{base}/d")), Ok(false));
    }

    #[test]
    fn limit_and_json() {
        let (base, _) = serve(vec![(200, vec![], vec![b'x'; 100]), (200, vec![], br#"{"archives":["u"]}"#.to_vec())]);
        let http = Http::new(Cancel::new());
        let r = http.get_bytes(&format!("{base}/a"), None, 50, &mut |_, _| {}, &mut |_| {});
        assert_eq!(r, Err(FetchError::TooLarge));
        #[derive(serde::Deserialize)]
        struct Archives {
            archives: Vec<String>,
        }
        let a: Archives = http.get_json(&format!("{base}/b"), &mut |_| {}).unwrap();
        assert_eq!(a.archives, ["u"]);
    }

    #[test]
    fn cancel_stops_the_wait() {
        let (base, _) = serve(vec![(429, vec![], vec![])]);
        let cancel = Cancel::new();
        let http = Http::new(cancel.clone()).with_wait_after_429(Duration::from_secs(30));
        let start = Instant::now();
        let r = http.get_text(&format!("{base}/a"), &mut |_| cancel.cancel());
        assert_eq!(r, Err(FetchError::Cancelled));
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
