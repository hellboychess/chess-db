//! Moteurs UCI : la liste des moteurs de l'utilisateur (`engines.json`), la lecture
//! de leurs options, et l'analyse de la position affichée dans une fenêtre Partie.
//!
//! Chaque fenêtre Partie qui montre sa zone Moteur a son propre processus. Une
//! nouvelle position arrête la recherche en cours (`stop`) ; la suivante part
//! quand le moteur a répondu `bestmove`, si bien que les lignes d'une ancienne
//! position ne se mêlent jamais à la nouvelle. Les lignes sont envoyées à la
//! fenêtre au plus toutes les 100 ms, en notation SAN, avec les positions, prêtes
//! à être insérées comme variante. Le score est donné du point de vue des Blancs.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use shakmaty::uci::UciMove;
use shakmaty::{Chess, Color, Position};

use crate::parser::position_from_fen;
use crate::position::{LegalMove, legal_move};
use crate::review::Profile;

/// Lignes d'analyse au plus (MultiPV).
pub const MAX_LINES: u32 = 8;
/// Coups gardés au plus dans une ligne.
const MAX_PV: usize = 40;
/// Délai pour qu'un programme se présente comme moteur UCI (`uciok`).
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Intervalle entre deux envois de l'analyse à la fenêtre.
const EMIT_EVERY: Duration = Duration::from_millis(100);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Un moteur de la liste de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineConfig {
    /// Identifiant stable ; vide pour un moteur ajouté, attribué à l'enregistrement.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// Chemin du programme.
    pub path: String,
    /// Valeurs choisies par l'utilisateur, par nom d'option ; les autres options
    /// gardent la valeur par défaut du moteur.
    #[serde(default)]
    pub options: BTreeMap<String, String>,
    /// Profil d'analyse par défaut de ce moteur. Absent d'un fichier ancien : Équilibrée.
    #[serde(default)]
    pub profile: Profile,
}

/// Une option déclarée par le moteur (`option name Hash type spin default 16 min 1 max 33554432`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UciOption {
    pub name: String,
    /// `spin`, `check`, `combo`, `string` ou `button`.
    pub kind: String,
    pub default: Option<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// Valeurs possibles d'une option `combo`.
    pub vars: Vec<String>,
}

/// Ce qu'un moteur dit de lui quand on le lance (`uci`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub name: String,
    pub author: String,
    pub options: Vec<UciOption>,
}

/// Évaluation du point de vue des Blancs : en centièmes de pion, ou mat en N coups
/// (négatif : les Noirs matent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineScore {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cp: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mate: Option<i32>,
    /// Borne seulement (recherche pas encore terminée à cette profondeur) : `lower`
    /// (au moins), `upper` (au plus), toujours du point de vue des Blancs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bound: Option<&'static str>,
}

/// Une ligne d'analyse : son rang, sa profondeur, son évaluation et ses coups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisLine {
    pub multipv: u32,
    pub depth: u32,
    pub score: EngineScore,
    pub moves: Vec<LegalMove>,
}

/// L'analyse en cours, envoyée à la fenêtre (évènement `engine-analysis`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisEvent {
    /// Position analysée.
    pub fen: String,
    /// Identifiant du moteur.
    pub engine: String,
    pub depth: u32,
    pub seldepth: u32,
    pub nodes: u64,
    /// Nœuds par seconde.
    pub nps: u64,
    pub time_ms: u64,
    pub lines: Vec<AnalysisLine>,
    /// Le moteur s'est arrêté ou ne répond pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Position sans coup légal (`mat` ou `pat`) : rien à analyser, le moteur n'est pas sollicité.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
}

/// Envoi de l'analyse à la fenêtre.
pub type Emit = Arc<dyn Fn(&AnalysisEvent) + Send + Sync>;

// --- Lecture des messages du moteur ---

/// Lit une ligne `option …`.
pub fn parse_option(line: &str) -> Option<UciOption> {
    let mut fields: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("option") {
        return None;
    }
    for tok in tokens {
        match tok {
            "name" | "type" | "default" | "min" | "max" | "var" => fields.push((tok, Vec::new())),
            _ => {
                if let Some((_, words)) = fields.last_mut() {
                    words.push(tok);
                }
            }
        }
    }
    let field = |key: &str| fields.iter().find(|(k, _)| *k == key).map(|(_, w)| w.join(" "));
    let name = field("name").filter(|n| !n.is_empty())?;
    let kind = field("type")?;
    let number = |key: &str| field(key).and_then(|v| v.parse().ok());
    Some(UciOption {
        name,
        kind,
        default: field("default").map(|d| if d == "<empty>" { String::new() } else { d }),
        min: number("min"),
        max: number("max"),
        vars: fields.iter().filter(|(k, _)| *k == "var").map(|(_, w)| w.join(" ")).collect(),
    })
}

/// Une ligne `info …` lue : seuls les champs présents sont remplis.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Info {
    pub(crate) depth: Option<u32>,
    pub(crate) seldepth: Option<u32>,
    pub(crate) multipv: Option<u32>,
    /// Score du point de vue du camp qui a le trait.
    pub(crate) score: Option<EngineScore>,
    pub(crate) nodes: Option<u64>,
    pub(crate) nps: Option<u64>,
    pub(crate) time: Option<u64>,
    pub(crate) pv: Vec<String>,
}

pub(crate) fn parse_info(line: &str) -> Info {
    let mut info = Info::default();
    let mut t = line.split_whitespace().skip(1).peekable();
    while let Some(tok) = t.next() {
        match tok {
            "depth" => info.depth = t.next().and_then(|v| v.parse().ok()),
            "seldepth" => info.seldepth = t.next().and_then(|v| v.parse().ok()),
            "multipv" => info.multipv = t.next().and_then(|v| v.parse().ok()),
            "nodes" => info.nodes = t.next().and_then(|v| v.parse().ok()),
            "nps" => info.nps = t.next().and_then(|v| v.parse().ok()),
            "time" => info.time = t.next().and_then(|v| v.parse().ok()),
            "score" => {
                let kind = t.next();
                let value: Option<i32> = t.next().and_then(|v| v.parse().ok());
                let bound = match t.peek() {
                    Some(&"lowerbound") => Some("lower"),
                    Some(&"upperbound") => Some("upper"),
                    _ => None,
                };
                if bound.is_some() {
                    t.next();
                }
                info.score = match (kind, value) {
                    (Some("cp"), Some(v)) => Some(EngineScore { cp: Some(v), mate: None, bound }),
                    (Some("mate"), Some(v)) => Some(EngineScore { cp: None, mate: Some(v), bound }),
                    _ => None,
                };
            }
            "pv" => {
                info.pv = t.by_ref().map(str::to_owned).collect();
            }
            // Le reste de la ligne n'est pas une suite de champs.
            "string" | "refutation" | "currline" => break,
            _ => {}
        }
    }
    info
}

/// Score du point de vue des Blancs, à partir de celui du camp qui a le trait.
pub(crate) fn white_view(score: EngineScore, turn: Color) -> EngineScore {
    if turn == Color::White {
        return score;
    }
    EngineScore {
        cp: score.cp.map(|v| -v),
        mate: score.mate.map(|v| -v),
        bound: score.bound.map(|b| if b == "lower" { "upper" } else { "lower" }),
    }
}

/// Les coups d'une ligne, joués depuis `pos` ; on s'arrête au premier coup illisible ou illégal.
fn pv_moves(pos: &Chess, pv: &[String]) -> Vec<LegalMove> {
    let mut pos = pos.clone();
    let mut moves = Vec::new();
    for uci in pv.iter().take(MAX_PV) {
        let Ok(mv) = UciMove::from_ascii(uci.as_bytes()).map_err(|_| ()).and_then(|u| u.to_move(&pos).map_err(|_| ())) else {
            break;
        };
        moves.push(legal_move(&pos, mv));
        pos.play_unchecked(mv);
    }
    moves
}

// --- Processus ---

/// Dernières lignes de diagnostic du moteur : (dernière ligne de stderr, dernière ligne de stdout hors UCI).
pub(crate) type Diag = Arc<Mutex<(String, String)>>;

/// Texte à montrer quand le moteur s'arrête : stderr d'abord, sinon la dernière ligne hors UCI.
pub(crate) fn diag_message(d: &Diag) -> Option<String> {
    let g = lock(d);
    [&g.0, &g.1].into_iter().find(|s| !s.is_empty()).cloned()
}

/// Vrai si la ligne de stdout n'est pas du protocole UCI (message libre du moteur).
pub(crate) fn is_free_text(line: &str) -> bool {
    let word = line.split_whitespace().next().unwrap_or("");
    !matches!(word, "" | "uciok" | "readyok" | "id" | "option" | "info" | "bestmove" | "copyprotection" | "registration")
}

/// Mémoire vive de la machine en Mo ; `None` si inconnue (pas de plafond alors).
#[cfg(windows)]
pub fn system_ram_mb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: `MEMORYSTATUSEX` est une structure de nombres ; `dwLength` est renseigné avant l'appel.
    unsafe {
        let mut st: MEMORYSTATUSEX = std::mem::zeroed();
        st.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut st) != 0).then(|| st.ullTotalPhys / (1024 * 1024))
    }
}

#[cfg(not(windows))]
pub fn system_ram_mb() -> Option<u64> {
    None
}

/// Plafonne la mémoire `Hash` (Mo) à la moitié de la RAM, au moins 1 ; sans RAM connue, telle quelle (au moins 1).
pub fn clamp_hash(mb: u64, ram_mb: Option<u64>) -> u64 {
    ram_mb.map_or(mb, |r| mb.min(r / 2)).max(1)
}

/// Même plafond pour une valeur d'option texte ; une valeur illisible reste telle quelle.
fn clamp_hash_value(value: &str) -> String {
    match value.trim().parse::<u64>() {
        Ok(mb) => clamp_hash(mb, system_ram_mb()).to_string(),
        Err(_) => value.to_owned(),
    }
}

pub(crate) fn spawn(path: &str) -> Result<(Child, ChildStdin, BufReader<ChildStdout>, Diag), String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(crate::msg!("backend.engine.notFound", path = path));
    }
    let mut cmd = Command::new(p);
    // Certains moteurs cherchent leurs fichiers (réseau de neurones, livre) à côté d'eux.
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| crate::msg!("backend.engine.launchFailed", error = e.to_string()))?;
    let stdin = child.stdin.take().ok_or(crate::msg!("backend.engine.noStdin"))?;
    let stdout = child.stdout.take().ok_or(crate::msg!("backend.engine.noStdout"))?;
    let diag: Diag = Arc::default();
    if let Some(stderr) = child.stderr.take() {
        let d = Arc::clone(&diag);
        thread::spawn(move || {
            let mut err = BufReader::new(stderr);
            let mut buf = Vec::new();
            // Le flux doit être lu jusqu'au bout, sinon le moteur se bloque sur un tampon plein.
            while matches!(err.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
                let line = String::from_utf8_lossy(&buf).trim().to_owned();
                buf.clear();
                if !line.is_empty() {
                    lock(&d).0 = line;
                }
            }
        });
    }
    Ok((child, stdin, BufReader::new(stdout), diag))
}

/// Lit une ligne du moteur (sans fin de ligne) ; `None` à la fin du flux.
/// Certains moteurs n'écrivent pas en UTF-8 (nom de l'auteur) : les octets invalides sont remplacés.
pub(crate) fn read_line(out: &mut BufReader<ChildStdout>, buf: &mut Vec<u8>) -> Option<String> {
    buf.clear();
    match out.read_until(b'\n', buf) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(String::from_utf8_lossy(buf).trim().to_owned()),
    }
}

/// Laisse au moteur une demi-seconde pour quitter, puis l'arrête.
pub(crate) fn finish(child: &mut Child) {
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Lance le programme, lui demande qui il est et quelles options il a, puis l'arrête.
pub fn probe(path: &str) -> Result<EngineInfo, String> {
    let (mut child, mut stdin, mut out, _) = spawn(path)?;
    let _ = writeln!(stdin, "uci");
    let _ = stdin.flush();
    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        while let Some(line) = read_line(&mut out, &mut buf) {
            let done = line == "uciok";
            if tx.send(line).is_err() || done {
                break;
            }
        }
    });
    let deadline = Instant::now() + PROBE_TIMEOUT;
    let mut info = EngineInfo::default();
    let mut ok = false;
    while let Ok(line) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        if line == "uciok" {
            ok = true;
            break;
        }
        if let Some(name) = line.strip_prefix("id name ") {
            info.name = name.trim().to_owned();
        } else if let Some(author) = line.strip_prefix("id author ") {
            info.author = author.trim().to_owned();
        } else if let Some(option) = parse_option(&line) {
            info.options.push(option);
        }
    }
    let _ = writeln!(stdin, "quit");
    drop(stdin);
    finish(&mut child);
    let _ = reader.join();
    if ok { Ok(info) } else { Err(crate::msg!("backend.engine.notUci").into()) }
}

// --- Analyse ---

struct Request {
    fen: String,
    pos: Chess,
    lines: u32,
}

struct Search {
    pos: Chess,
    lines: u32,
    event: AnalysisEvent,
}

/// État partagé entre la commande, la lecture du moteur et l'envoi à la fenêtre.
struct Shared {
    engine_id: String,
    stdin: Option<ChildStdin>,
    /// Options déclarées par le moteur : nom en minuscules → nom exact.
    known: HashMap<String, String>,
    options: BTreeMap<String, String>,
    /// Le moteur a répondu `uciok`.
    ready: bool,
    searching: bool,
    /// `stop` envoyé, `bestmove` attendu : les lignes reçues d'ici là sont ignorées.
    stopping: bool,
    multipv: u32,
    pending: Option<Request>,
    current: Option<Search>,
    /// Analyse changée depuis le dernier envoi.
    dirty: bool,
    /// Analyse terminée (demandée ou non) : plus rien n'est envoyé.
    closed: bool,
}

impl Shared {
    fn send(&mut self, line: &str) {
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
        }
    }

    /// Lance la recherche demandée, si le moteur est prêt et ne cherche pas.
    fn kick(&mut self) {
        if !self.ready || self.searching {
            return;
        }
        let Some(req) = self.pending.take() else { return };
        if req.pos.legal_moves().is_empty() {
            let end = if req.pos.is_check() { "mat" } else { "pat" };
            let event = AnalysisEvent { fen: req.fen, engine: self.engine_id.clone(), end: Some(end.into()), ..Default::default() };
            self.current = Some(Search { pos: req.pos, lines: req.lines, event });
            self.dirty = true;
            return;
        }
        if req.lines != self.multipv && self.known.contains_key("multipv") {
            let name = self.known["multipv"].clone();
            self.send(&format!("setoption name {name} value {}", req.lines));
            self.multipv = req.lines;
        }
        self.send(&format!("position fen {}", req.fen));
        self.send("go infinite");
        self.searching = true;
        let event = AnalysisEvent { fen: req.fen, engine: self.engine_id.clone(), ..Default::default() };
        self.current = Some(Search { pos: req.pos, lines: req.lines, event });
        self.dirty = true;
    }

    fn on_line(&mut self, line: &str) {
        if line == "uciok" {
            self.ready = true;
            let options = std::mem::take(&mut self.options);
            for (name, value) in &options {
                let key = name.to_lowercase();
                if key == "multipv" {
                    continue;
                }
                if let Some(exact) = self.known.get(&key).cloned() {
                    let value = if key == "hash" { clamp_hash_value(value) } else { value.clone() };
                    self.send(&format!("setoption name {exact} value {value}"));
                }
            }
            self.options = options;
            if let Some(exact) = self.known.get("uci_analysemode").cloned() {
                self.send(&format!("setoption name {exact} value true"));
            }
            self.kick();
        } else if line.starts_with("option ") {
            if let Some(o) = parse_option(line) {
                self.known.insert(o.name.to_lowercase(), o.name);
            }
        } else if line.starts_with("bestmove") {
            self.searching = false;
            self.stopping = false;
            self.kick();
        } else if line.starts_with("info ")
            && !self.stopping
            && let Some(search) = self.current.as_mut()
            && apply_info(search, &parse_info(line))
        {
            self.dirty = true;
        }
    }
}

/// Reporte une ligne `info` dans l'analyse ; vrai si quelque chose a changé.
fn apply_info(search: &mut Search, info: &Info) -> bool {
    let ev = &mut search.event;
    let before = (ev.depth, ev.seldepth, ev.nodes, ev.nps, ev.time_ms);
    if let Some(d) = info.depth {
        ev.depth = ev.depth.max(d);
    }
    if let Some(d) = info.seldepth {
        ev.seldepth = ev.seldepth.max(d);
    }
    if let Some(n) = info.nodes {
        ev.nodes = n;
    }
    if let Some(n) = info.nps {
        ev.nps = n;
    }
    if let Some(t) = info.time {
        ev.time_ms = t;
    }
    let mut changed = before != (ev.depth, ev.seldepth, ev.nodes, ev.nps, ev.time_ms);
    let multipv = info.multipv.unwrap_or(1);
    if let Some(score) = info.score
        && !info.pv.is_empty()
        && multipv <= search.lines
    {
        let moves = pv_moves(&search.pos, &info.pv);
        if !moves.is_empty() {
            let line = AnalysisLine { multipv, depth: info.depth.unwrap_or(ev.depth), score: white_view(score, search.pos.turn()), moves };
            match ev.lines.binary_search_by_key(&multipv, |l| l.multipv) {
                Ok(i) => ev.lines[i] = line,
                Err(i) => ev.lines.insert(i, line),
            }
            changed = true;
        }
    }
    changed
}

/// Un moteur en marche pour une fenêtre.
pub struct Analysis {
    config: EngineConfig,
    shared: Arc<Mutex<Shared>>,
    child: Child,
}

impl Analysis {
    /// Lance le moteur ; ses lignes seront envoyées par `emit`.
    pub fn start(config: EngineConfig, emit: Emit) -> Result<Self, String> {
        let (child, mut stdin, mut out, diag) = spawn(&config.path)?;
        writeln!(stdin, "uci").and_then(|_| stdin.flush()).map_err(|e| crate::msg!("backend.engine.noAnswer", error = e.to_string()))?;
        let shared = Arc::new(Mutex::new(Shared {
            engine_id: config.id.clone(),
            stdin: Some(stdin),
            known: HashMap::new(),
            options: config.options.clone(),
            ready: false,
            searching: false,
            stopping: false,
            multipv: 1,
            pending: None,
            current: None,
            dirty: false,
            closed: false,
        }));

        let reader_shared = Arc::clone(&shared);
        let reader_emit = Arc::clone(&emit);
        thread::spawn(move || {
            let mut buf = Vec::new();
            while let Some(line) = read_line(&mut out, &mut buf) {
                if is_free_text(&line) {
                    lock(&diag).1 = line.clone();
                }
                lock(&reader_shared).on_line(&line);
            }
            // Le fil de stderr peut finir un peu après stdout.
            thread::sleep(Duration::from_millis(50));
            // Fin du flux : le moteur s'est arrêté. Si ce n'était pas demandé, on le dit.
            let mut s = lock(&reader_shared);
            if !s.closed {
                s.closed = true;
                let mut ev = s.current.as_ref().map(|c| c.event.clone()).unwrap_or_default();
                ev.engine = s.engine_id.clone();
                ev.error = Some(diag_message(&diag).unwrap_or_else(|| crate::msg!("backend.engine.stopped").into()));
                drop(s);
                reader_emit(&ev);
            }
        });

        let emitter_shared = Arc::clone(&shared);
        thread::spawn(move || {
            loop {
                thread::sleep(EMIT_EVERY);
                let mut s = lock(&emitter_shared);
                if s.closed {
                    break;
                }
                if !s.dirty {
                    continue;
                }
                s.dirty = false;
                let Some(ev) = s.current.as_ref().map(|c| c.event.clone()) else { continue };
                drop(s);
                emit(&ev);
            }
        });

        Ok(Self { config, shared, child })
    }

    /// Analyse `fen` avec `lines` lignes, à la place de la position précédente.
    pub fn request(&self, fen: &str, lines: u32) -> Result<(), String> {
        let pos = position_from_fen(fen).map_err(|e| crate::msg!("backend.engine.badPosition", error = e.to_string()))?;
        let mut s = lock(&self.shared);
        s.pending = Some(Request { fen: fen.to_owned(), pos, lines: lines.clamp(1, MAX_LINES) });
        if s.searching {
            if !s.stopping {
                s.send("stop");
                s.stopping = true;
            }
        } else {
            s.kick();
        }
        Ok(())
    }

    fn alive(&self) -> bool {
        !lock(&self.shared).closed
    }
}

impl Drop for Analysis {
    fn drop(&mut self) {
        {
            let mut s = lock(&self.shared);
            s.closed = true;
            s.send("stop");
            s.send("quit");
            s.stdin = None;
        }
        finish(&mut self.child);
    }
}

// --- Liste des moteurs et analyses en cours ---

/// Les moteurs de l'utilisateur et les analyses en cours, par fenêtre.
pub struct Engines {
    file: PathBuf,
    list: Mutex<Vec<EngineConfig>>,
    running: Mutex<HashMap<String, Analysis>>,
}

impl Engines {
    /// Lit la liste ; un fichier absent ou illisible donne une liste vide.
    pub fn load(file: PathBuf) -> Self {
        let list = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, list: Mutex::new(list), running: Mutex::new(HashMap::new()) }
    }

    pub fn list(&self) -> Vec<EngineConfig> {
        lock(&self.list).clone()
    }

    /// Le moteur `id` de la liste.
    pub fn get(&self, id: &str) -> Option<EngineConfig> {
        lock(&self.list).iter().find(|e| e.id == id).cloned()
    }

    /// Remplace la liste ; un moteur sans identifiant en reçoit un.
    pub fn save(&self, mut engines: Vec<EngineConfig>) -> Result<Vec<EngineConfig>, String> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros())
            .unwrap_or_default();
        for (i, e) in engines.iter_mut().enumerate() {
            e.name = e.name.trim().to_owned();
            e.path = e.path.trim().to_owned();
            if e.path.is_empty() {
                return Err(crate::msg!("backend.engine.noProgram").into());
            }
            if e.name.is_empty() {
                e.name = Path::new(&e.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            }
            if e.id.is_empty() {
                e.id = format!("e{stamp:x}{i}");
            }
        }
        let json = serde_json::to_vec_pretty(&engines).map_err(|e| e.to_string())?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&self.file, json).map_err(|e| format!("Impossible d'enregistrer la liste des moteurs : {e}"))?;
        *lock(&self.list) = engines.clone();
        Ok(engines)
    }

    /// Analyse `fen` pour la fenêtre `key` avec le moteur `engine_id`. Le moteur de la
    /// fenêtre est relancé s'il a changé (autre moteur, options modifiées) ou s'est arrêté.
    pub fn analyse(&self, key: &str, engine_id: &str, fen: &str, lines: u32, emit: Emit) -> Result<(), String> {
        let config = lock(&self.list)
            .iter()
            .find(|e| e.id == engine_id)
            .cloned()
            .ok_or(crate::msg!("backend.engine.unknown"))?;
        let old = {
            let mut running = lock(&self.running);
            if running.get(key).is_some_and(|a| a.config == config && a.alive()) {
                return running[key].request(fen, lines);
            }
            running.remove(key)
        };
        drop(old); // arrêté hors du verrou : cela peut prendre une demi-seconde
        let analysis = Analysis::start(config, emit)?;
        analysis.request(fen, lines)?;
        if let Some(previous) = lock(&self.running).insert(key.to_owned(), analysis) {
            drop(previous);
        }
        Ok(())
    }

    /// Arrête le moteur de la fenêtre `key`.
    pub fn stop(&self, key: &str) {
        let analysis = lock(&self.running).remove(key);
        drop(analysis);
    }

    pub fn stop_all(&self) {
        let all: Vec<Analysis> = lock(&self.running).drain().map(|(_, a)| a).collect();
        drop(all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn plafond_du_hash() {
        assert_eq!(clamp_hash(2_500_000, Some(16384)), 8192);
        assert_eq!(clamp_hash(256, Some(16384)), 256);
        assert_eq!(clamp_hash(0, Some(1)), 1);
        assert_eq!(clamp_hash(2_500_000, None), 2_500_000);
        assert!(is_free_text("Failed to allocate 8MB") && !is_free_text("info string x") && !is_free_text("uciok"));
    }

    #[test]
    fn lecture_des_options() {
        let o = parse_option("option name Hash type spin default 16 min 1 max 33554432").unwrap();
        assert_eq!((o.name.as_str(), o.kind.as_str()), ("Hash", "spin"));
        assert_eq!((o.default.as_deref(), o.min, o.max), (Some("16"), Some(1), Some(33554432)));

        let o = parse_option("option name Analysis Contempt type combo default Both var Off var White var Black var Both").unwrap();
        assert_eq!(o.name, "Analysis Contempt");
        assert_eq!(o.vars, ["Off", "White", "Black", "Both"]);

        let o = parse_option("option name SyzygyPath type string default <empty>").unwrap();
        assert_eq!(o.default.as_deref(), Some(""));
        let o = parse_option("option name Clear Hash type button").unwrap();
        assert_eq!((o.kind.as_str(), o.default), ("button", None));
        assert!(parse_option("id name Stockfish").is_none());
    }

    #[test]
    fn lecture_des_lignes_info() {
        let i = parse_info(
            "info depth 20 seldepth 28 multipv 2 score cp -35 upperbound nodes 1234567 nps 900000 hashfull 120 tbhits 0 time 1371 pv e7e5 g1f3 b8c6",
        );
        assert_eq!((i.depth, i.seldepth, i.multipv), (Some(20), Some(28), Some(2)));
        assert_eq!(i.score, Some(EngineScore { cp: Some(-35), mate: None, bound: Some("upper") }));
        assert_eq!((i.nodes, i.nps, i.time), (Some(1234567), Some(900000), Some(1371)));
        assert_eq!(i.pv, ["e7e5", "g1f3", "b8c6"]);

        let i = parse_info("info depth 5 currmove e2e4 currmovenumber 1");
        assert_eq!((i.depth, i.score, i.pv.len()), (Some(5), None, 0));
        let i = parse_info("info string NNUE evaluation using nn-1111.nnue depth 3");
        assert_eq!(i.depth, None);
        let i = parse_info("info depth 12 score mate -3 pv h7h8");
        assert_eq!(i.score.unwrap().mate, Some(-3));
    }

    #[test]
    fn score_du_point_de_vue_des_blancs() {
        let s = EngineScore { cp: Some(40), mate: None, bound: Some("lower") };
        assert_eq!(white_view(s, Color::White), s);
        assert_eq!(white_view(s, Color::Black), EngineScore { cp: Some(-40), mate: None, bound: Some("upper") });
        let m = EngineScore { cp: None, mate: Some(2), bound: None };
        assert_eq!(white_view(m, Color::Black).mate, Some(-2));
    }

    #[test]
    fn ligne_en_notation_et_coup_illegal() {
        let pos = position_from_fen(START).unwrap();
        let pv: Vec<String> = ["e2e4", "e7e5", "e1g1", "g1f3"].iter().map(|s| s.to_string()).collect();
        let moves = pv_moves(&pos, &pv);
        // Le roque est illégal ici : la ligne s'arrête avant.
        assert_eq!(moves.iter().map(|m| m.san.as_str()).collect::<Vec<_>>(), ["e4", "e5"]);
        assert!(moves[1].fen.starts_with("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w"));
    }

    #[test]
    fn lignes_rangees_et_limitees() {
        let pos = position_from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1").unwrap();
        let mut search = Search { pos, lines: 2, event: AnalysisEvent::default() };
        assert!(apply_info(&mut search, &parse_info("info depth 10 multipv 2 score cp 30 pv e7e5")));
        assert!(apply_info(&mut search, &parse_info("info depth 10 multipv 1 score cp -20 pv c7c5 g1f3")));
        // Troisième ligne au-delà du nombre demandé : ignorée.
        apply_info(&mut search, &parse_info("info depth 10 multipv 3 score cp 50 pv e7e6"));
        let ev = &search.event;
        assert_eq!(ev.lines.len(), 2);
        assert_eq!(ev.lines[0].moves[0].san, "c5");
        // Trait aux Noirs : -20 pour eux = +20 pour les Blancs.
        assert_eq!(ev.lines[0].score.cp, Some(20));
        assert_eq!(ev.lines[1].score.cp, Some(-30));
        assert_eq!(ev.depth, 10);
    }

    #[test]
    fn liste_des_moteurs_enregistree() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("engines.json");
        let engines = Engines::load(file.clone());
        assert!(engines.list().is_empty());
        let saved = engines
            .save(vec![EngineConfig {
                id: String::new(),
                name: " ".into(),
                path: r"C:\moteurs\stockfish.exe".into(),
                options: BTreeMap::from([("Hash".into(), "256".into())]),
                profile: Profile::default(),
            }])
            .unwrap();
        assert!(!saved[0].id.is_empty());
        assert_eq!(saved[0].name, "stockfish");
        assert_eq!(Engines::load(file).list(), saved);
        assert!(engines.save(vec![EngineConfig { id: "x".into(), name: "x".into(), path: "".into(), options: BTreeMap::new(), profile: Profile::default() }]).is_err());
    }

    #[test]
    fn programme_absent() {
        assert!(crate::i18n::is_msg(&probe(r"C:\nulle-part\moteur.exe").unwrap_err(), "backend.engine.notFound"));
    }
}
