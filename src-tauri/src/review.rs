//! Analyse de toute une partie par un moteur UCI (étape 25), à la manière de lichess.
//!
//! Le moteur évalue chaque position de la ligne principale avec une limite fixe (un
//! nombre de nœuds selon le profil d'analyse, sinon un temps par coup). Pour les moteurs
//! à réseau de neurones (Lc0), le nombre de nœuds est plus petit : voir [`is_neural`]. On en tire :
//! - la courbe : chances de gain des Blancs à chaque demi-coup ;
//! - le jugement de chaque coup (imprécision, erreur, gaffe) selon la baisse des chances
//!   de gain du joueur qui l'a joué, avec des règles propres aux mats ;
//! - la précision de chaque coup et de la partie, par joueur et par phase.
//!
//! La méthode est celle de lichess (sources publiques de lila, licence AGPL-3.0), relevée
//! puis réécrite ici : aucun code de lichess n'est repris.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{Bitboard, Chess, Color, EnPassantMode, Position, Rank};

use crate::engine::{self, EngineConfig, EngineScore};
use crate::i18n::Lang;
use crate::parser::annot::{self, AnnotWriter, Token, read_varint, write_varint};
use crate::parser::movecode::{self, NULL_MOVE};
use crate::position::{LegalMove, legal_move};

/// Profil d'analyse : combien de nœuds le moteur cherche par position (voir [`profile_nodes`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    /// Rapide : survol de la partie ; les petites erreurs peuvent échapper.
    Fast,
    /// Équilibrée : comme lichess.
    #[default]
    Balanced,
    /// Profonde : environ 10 fois plus long, pour les parties importantes.
    Deep,
}

/// Nœuds par position pour le profil Équilibrée des moteurs classiques (Stockfish) : le
/// résultat ne dépend pas de la vitesse de l'ordinateur. Les moteurs à réseau de neurones
/// ont leur propre budget, [`STANDARD_NODES_NEURAL`].
pub const STANDARD_NODES: u64 = 1_000_000;
/// Nœuds par position pour le profil Équilibrée des moteurs à réseau de neurones (Lc0,
/// Leela) : un nœud y est une évaluation du réseau, bien plus coûteuse qu'un nœud de
/// Stockfish. 20 000 nœuds valent à peu près la force de 1 000 000 nœuds de Stockfish, soit
/// environ 0,3 s par position sur une carte graphique.
pub const STANDARD_NODES_NEURAL: u64 = 20_000;

/// Nœuds par position pour un profil, selon que le moteur est à réseau de neurones ou non.
pub fn profile_nodes(profile: Profile, neural: bool) -> u64 {
    match (profile, neural) {
        (Profile::Fast, false) => 200_000,
        (Profile::Balanced, false) => STANDARD_NODES,
        (Profile::Deep, false) => 10_000_000,
        (Profile::Fast, true) => 4_000,
        (Profile::Balanced, true) => STANDARD_NODES_NEURAL,
        (Profile::Deep, true) => 200_000,
    }
}
/// Temps par coup au plus, en secondes.
pub const MAX_SECONDS: u32 = 300;
/// Demi-coups au plus dans la ligne du moteur ajoutée en variante.
pub const MAX_LINE: usize = 20;
/// Message d'une analyse arrêtée à la demande (comparé : constante).
pub const CANCELLED: &str = crate::msg!("backend.review.cancelled");

const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// Réglages d'une analyse.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewSettings {
    /// Identifiant du moteur (liste des moteurs).
    pub engine: String,
    /// Temps par coup en secondes ; 0 = nombre fixe de nœuds, celui du profil.
    pub seconds: u32,
    /// Cœurs donnés au moteur (option `Threads`).
    pub threads: u32,
    /// Mémoire du moteur en Mo (option `Hash`).
    pub hash: u32,
    /// Profil d'analyse, utilisé quand `seconds` vaut 0. Absent : Équilibrée.
    pub profile: Profile,
}

/// Moteur à réseau de neurones (Lc0, Leela), d'après son nom ou le nom de son programme.
pub fn is_neural(config: &EngineConfig) -> bool {
    let file = config.path.rsplit(['/', '\\']).next().unwrap_or("");
    [config.name.as_str(), file].iter().any(|s| {
        let s = s.to_lowercase();
        s.contains("lc0") || s.contains("leela")
    })
}

impl ReviewSettings {
    /// Commande `go` : le nombre de nœuds du profil si `seconds` vaut 0, sinon un temps.
    fn go(&self, neural: bool) -> String {
        if self.seconds == 0 {
            format!("go nodes {}", profile_nodes(self.profile, neural))
        } else {
            format!("go movetime {}", self.seconds.min(MAX_SECONDS) as u64 * 1000)
        }
    }

    /// Durée au-delà de laquelle une recherche qui ne finit pas est arrêtée.
    fn deadline(&self) -> Duration {
        if self.seconds == 0 {
            // Le profil Profonde peut durer plusieurs minutes sur un moteur lent.
            Duration::from_secs(if self.profile == Profile::Deep { 600 } else { 120 })
        } else {
            Duration::from_secs(self.seconds.min(MAX_SECONDS) as u64 + 30)
        }
    }
}

/// Évaluation d'une position : centièmes ou mat en N du point de vue des Blancs ;
/// `Mated` : le camp au trait est maté ; `Draw` : pat ou matériel insuffisant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eval {
    Cp(i32),
    Mate(i32),
    Mated,
    Draw,
}

/// Ce que le moteur a dit d'une position : évaluation, profondeur, meilleure ligne (codes
/// de coups de [`movecode`], à partir de cette position).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPosition {
    pub eval: Eval,
    pub depth: u8,
    pub line: Vec<u8>,
}

// --- Ligne principale ---

fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

/// La ligne principale d'une partie, rejouée : positions et coups UCI pour le moteur.
pub struct MainLine {
    pub codes: Vec<u8>,
    start_fen: String,
    positions: Vec<Chess>,
    ucis: Vec<String>,
}

impl MainLine {
    pub fn new(start: Chess, codes: &[u8]) -> Result<Self, String> {
        let mut positions = Vec::with_capacity(codes.len() + 1);
        let mut ucis = Vec::with_capacity(codes.len());
        let start_fen = fen_of(&start);
        let mut pos = start;
        for (i, &code) in codes.iter().enumerate() {
            positions.push(pos.clone());
            let bad = || crate::msg!("backend.review.unreadableMove", ply = i + 1);
            if code == NULL_MOVE {
                pos = movecode::play_null(&pos).ok_or_else(bad)?;
                ucis.push("0000".to_owned());
            } else {
                let mv = movecode::decode_move(&pos, code).ok_or_else(bad)?;
                ucis.push(UciMove::from_move(mv, pos.castles().mode()).to_string());
                pos.play_unchecked(mv);
            }
        }
        positions.push(pos);
        Ok(Self { codes: codes.to_vec(), start_fen, positions, ucis })
    }

    /// Nombre de demi-coups.
    pub fn len(&self) -> usize {
        self.codes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// Coups UCI de la ligne principale.
    pub fn ucis(&self) -> &[String] {
        &self.ucis
    }

    /// Position après `i` demi-coups.
    pub fn position(&self, i: usize) -> &Chess {
        &self.positions[i]
    }

    /// Ligne principale donnée en UCI (fenêtre Partie) depuis `start` : ses codes de coups.
    pub fn from_uci(start: Chess, moves: &[String]) -> Result<Self, String> {
        let mut pos = start.clone();
        let mut codes = Vec::with_capacity(moves.len());
        for (i, uci) in moves.iter().enumerate() {
            if uci == "0000" {
                pos = movecode::play_null(&pos).ok_or_else(|| crate::msg!("backend.review.badNullMove", ply = i + 1))?;
                codes.push(NULL_MOVE);
                continue;
            }
            let mv = UciMove::from_ascii(uci.as_bytes())
                .ok()
                .and_then(|u| u.to_move(&pos).ok())
                .ok_or_else(|| crate::msg!("backend.review.illegalMove", ply = i + 1, uci = uci.as_str()))?;
            codes.push(movecode::encode_move(&pos, &mv));
            pos.play_unchecked(mv);
        }
        Self::new(start, &codes)
    }

    /// Commande `position` pour la position après `i` demi-coups. Les coups sont donnés au
    /// moteur (il voit les répétitions), sauf après un coup nul, qu'il ne connaît pas.
    fn position_command(&self, i: usize) -> String {
        if self.ucis[..i].iter().any(|u| u == "0000") {
            format!("position fen {}", fen_of(&self.positions[i]))
        } else if i == 0 {
            format!("position fen {}", self.start_fen)
        } else {
            format!("position fen {} moves {}", self.start_fen, self.ucis[..i].join(" "))
        }
    }
}

/// Fin de partie dans `pos` : rien à demander au moteur.
fn terminal(pos: &Chess) -> Option<Eval> {
    if pos.legal_moves().is_empty() {
        Some(if pos.is_check() { Eval::Mated } else { Eval::Draw })
    } else if pos.is_insufficient_material() {
        Some(Eval::Draw)
    } else {
        None
    }
}

/// Codes de la ligne `pv` (UCI) jouée depuis `pos` ; s'arrête au premier coup illisible.
pub fn pv_codes(pos: &Chess, pv: &[String]) -> Vec<u8> {
    let mut pos = pos.clone();
    let mut out = Vec::new();
    for uci in pv.iter().take(MAX_LINE) {
        let Ok(mv) = UciMove::from_ascii(uci.as_bytes()).map_err(|_| ()).and_then(|u| u.to_move(&pos).map_err(|_| ())) else {
            break;
        };
        out.push(movecode::encode_move(&pos, &mv));
        pos.play_unchecked(mv);
    }
    out
}

/// Coups d'une ligne encodée, pour l'affichage.
fn line_moves(pos: &Chess, codes: &[u8]) -> Vec<LegalMove> {
    let mut pos = pos.clone();
    let mut out = Vec::with_capacity(codes.len());
    for &c in codes {
        let Some(mv) = movecode::decode_move(&pos, c) else { break };
        out.push(legal_move(&pos, mv));
        pos.play_unchecked(mv);
    }
    out
}

// --- Moteur ---

/// Un moteur lancé pour analyser des parties, une position après l'autre.
pub struct Runner {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<String>,
    name: String,
    /// Moteur à réseau de neurones (voir [`is_neural`]) : il a son propre nombre de nœuds.
    neural: bool,
}

impl Runner {
    /// Lance le moteur avec ses options choisies, `threads` cœurs, `hash` Mo et une ligne.
    pub fn start(config: &EngineConfig, threads: u32, hash: u32) -> Result<Runner, String> {
        let (child, stdin, mut out, _) = engine::spawn(&config.path)?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut buf = Vec::new();
            while let Some(line) = engine::read_line(&mut out, &mut buf) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut r = Runner { child, stdin: Some(stdin), rx, name: config.name.clone(), neural: is_neural(config) };
        r.send("uci");
        let mut known: HashMap<String, String> = HashMap::new();
        r.wait(READY_TIMEOUT, |line| {
            if let Some(o) = engine::parse_option(line) {
                known.insert(o.name.to_lowercase(), o.name);
            }
            line == "uciok"
        })?;
        for (name, value) in &config.options {
            let key = name.to_lowercase();
            if matches!(key.as_str(), "multipv" | "threads" | "hash" | "ponder") {
                continue;
            }
            if let Some(exact) = known.get(&key) {
                r.send(&format!("setoption name {exact} value {value}"));
            }
        }
        let hash = engine::clamp_hash(hash as u64, engine::system_ram_mb());
        for (key, value) in [("threads", threads.max(1) as u64), ("hash", hash), ("multipv", 1)] {
            if let Some(exact) = known.get(key) {
                r.send(&format!("setoption name {exact} value {value}"));
            }
        }
        r.ready()?;
        Ok(r)
    }

    fn send(&mut self, line: &str) {
        if let Some(s) = self.stdin.as_mut() {
            let _ = writeln!(s, "{line}").and_then(|_| s.flush());
        }
    }

    fn wait(&mut self, timeout: Duration, mut done: impl FnMut(&str) -> bool) -> Result<(), String> {
        let end = Instant::now() + timeout;
        loop {
            match self.rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(line) if done(&line) => return Ok(()),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Err(crate::msg!("backend.review.engineTimeout", name = &self.name)),
                Err(RecvTimeoutError::Disconnected) => return Err(crate::msg!("backend.review.engineStopped", name = &self.name)),
            }
        }
    }

    fn ready(&mut self) -> Result<(), String> {
        self.send("isready");
        self.wait(READY_TIMEOUT, |l| l == "readyok")
    }

    /// Nouvelle partie : le moteur oublie ce qu'il sait des précédentes.
    pub fn new_game(&mut self) -> Result<(), String> {
        self.send("ucinewgame");
        self.ready()
    }

    /// Cherche une position ; renvoie l'évaluation du camp au trait, la profondeur et la ligne.
    fn search(&mut self, position: &str, settings: &ReviewSettings, cancel: &AtomicBool) -> Result<Option<(EngineScore, u32, Vec<String>)>, String> {
        self.send(position);
        self.send(&settings.go(self.neural));
        let deadline = Instant::now() + settings.deadline();
        let mut best: Option<(EngineScore, u32, Vec<String>)> = None;
        let (mut stopped, mut cancelled) = (false, false);
        loop {
            match self.rx.recv_timeout(Duration::from_millis(50)) {
                Ok(line) if line.starts_with("bestmove") => break,
                Ok(line) if line.starts_with("info ") => {
                    let info = engine::parse_info(&line);
                    if info.multipv.unwrap_or(1) == 1
                        && let Some(score) = info.score
                        && !info.pv.is_empty()
                        && (score.bound.is_none() || best.is_none())
                    {
                        best = Some((score, info.depth.unwrap_or(0), info.pv));
                    }
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(crate::msg!("backend.review.engineStopped", name = &self.name)),
            }
            if !stopped && cancel.load(Ordering::Relaxed) {
                self.send("stop");
                (stopped, cancelled) = (true, true);
            } else if !stopped && Instant::now() > deadline {
                self.send("stop");
                stopped = true;
            }
        }
        if cancelled {
            return Err(CANCELLED.into());
        }
        Ok(best)
    }

    /// Analyse toute la ligne principale, de la position de départ à la dernière ;
    /// `each` reçoit les positions déjà évaluées après chacune.
    pub fn analyse(
        &mut self,
        line: &MainLine,
        settings: &ReviewSettings,
        cancel: &AtomicBool,
        mut each: impl FnMut(&[RawPosition]),
    ) -> Result<Vec<RawPosition>, String> {
        self.new_game()?;
        let mut out = Vec::with_capacity(line.len() + 1);
        for (i, pos) in line.positions.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            let raw = match terminal(pos) {
                Some(eval) => RawPosition { eval, depth: 0, line: Vec::new() },
                None => match self.search(&line.position_command(i), settings, cancel)? {
                    Some((score, depth, pv)) => {
                        let w = engine::white_view(score, pos.turn());
                        let eval = match (w.cp, w.mate) {
                            (_, Some(0)) => Eval::Mated,
                            (_, Some(m)) => Eval::Mate(m),
                            (Some(c), None) => Eval::Cp(c),
                            (None, None) => Eval::Cp(0),
                        };
                        RawPosition { eval, depth: depth.min(255) as u8, line: pv_codes(pos, &pv) }
                    }
                    None => RawPosition { eval: Eval::Cp(0), depth: 0, line: Vec::new() },
                },
            };
            out.push(raw);
            each(&out);
        }
        Ok(out)
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.send("stop");
        self.send("quit");
        self.stdin = None;
        engine::finish(&mut self.child);
    }
}

// --- Jugement et précision ---

/// Jugement d'un coup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Judgment {
    Inaccuracy,
    Mistake,
    Blunder,
}

impl Judgment {
    /// Signe d'annotation : `?!`, `?`, `??`.
    pub fn nag(self) -> u8 {
        match self {
            Judgment::Inaccuracy => 6,
            Judgment::Mistake => 2,
            Judgment::Blunder => 4,
        }
    }

    /// Nom du jugement, dans le commentaire écrit dans la partie.
    pub fn word(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Judgment::Inaccuracy, Lang::Fr) => "Imprécision",
            (Judgment::Mistake, Lang::Fr) => "Erreur",
            (Judgment::Blunder, Lang::Fr) => "Gaffe",
            (Judgment::Inaccuracy, Lang::En) => "Inaccuracy",
            (Judgment::Mistake, Lang::En) => "Mistake",
            (Judgment::Blunder, Lang::En) => "Blunder",
            // Termes de chess.com en turc.
            (Judgment::Inaccuracy, Lang::Tr) => "Yanlışlık",
            (Judgment::Mistake, Lang::Tr) => "Hata",
            (Judgment::Blunder, Lang::Tr) => "Büyük hata",
        }
    }

    fn from_drop(drop: f64) -> Option<Judgment> {
        if drop >= 0.3 {
            Some(Judgment::Blunder)
        } else if drop >= 0.2 {
            Some(Judgment::Mistake)
        } else if drop >= 0.1 {
            Some(Judgment::Inaccuracy)
        } else {
            None
        }
    }
}

/// Évaluation en centièmes du point de vue des Blancs, mats compris : un mat en N vaut
/// de 1 100 à 2 000 selon sa distance, un mat sur l'échiquier 2 100.
fn white_cp(eval: Eval, white_to_move: bool) -> i32 {
    match eval {
        Eval::Cp(c) => c.clamp(-1000, 1000),
        Eval::Mate(m) => m.signum() * (21 - m.abs().min(10)) * 100,
        Eval::Mated if white_to_move => -2100,
        Eval::Mated => 2100,
        Eval::Draw => 0,
    }
}

/// Chances de gain pour une évaluation en centièmes, de −1 (perdu) à 1 (gagné).
pub fn chances(cp: i32) -> f64 {
    2.0 / (1.0 + (-0.003_682_08 * cp as f64).exp()) - 1.0
}

/// Camp qui a un mat (en cours ou sur l'échiquier).
fn mate_side(eval: Eval, white_to_move: bool) -> Option<Color> {
    match eval {
        Eval::Mate(m) => Some(if m > 0 { Color::White } else { Color::Black }),
        Eval::Mated => Some(if white_to_move { Color::Black } else { Color::White }),
        _ => None,
    }
}

/// Jugement du coup de `mover` qui va de `before` à `after`.
fn judge(before: Eval, after: Eval, mover: Color) -> Option<Judgment> {
    let wtm = mover == Color::White;
    let pov = |cp: i32| if wtm { cp } else { -cp };
    let (prev_mate, next_mate) = (mate_side(before, wtm), mate_side(after, !wtm));
    let prev_cp = pov(white_cp(before, wtm)).clamp(-1000, 1000);
    let next_cp = pov(white_cp(after, !wtm)).clamp(-1000, 1000);
    let opponent = !mover;
    if next_mate == Some(opponent) && prev_mate != Some(opponent) {
        // Le joueur s'est fait mater (ou se fera mater) sans que ce soit déjà le cas.
        return Some(if prev_mate == Some(mover) {
            Judgment::Blunder
        } else if prev_cp < -999 {
            Judgment::Inaccuracy
        } else if prev_cp < -700 {
            Judgment::Mistake
        } else {
            Judgment::Blunder
        });
    }
    if prev_mate == Some(mover) && next_mate.is_none() {
        // Mat manqué : la partie reste gagnée ou ne l'est plus.
        return Some(if next_cp > 999 {
            Judgment::Inaccuracy
        } else if next_cp > 700 {
            Judgment::Mistake
        } else {
            Judgment::Blunder
        });
    }
    let drop = chances(pov(white_cp(before, wtm))) - chances(pov(white_cp(after, !wtm)));
    Judgment::from_drop(drop)
}

/// Pourcentage de gain (0 à 100) pour une évaluation en centièmes.
fn win_percent(cp: i32) -> f64 {
    50.0 + 50.0 * chances(cp)
}

/// Précision d'un coup (0 à 100) selon la baisse du pourcentage de gain du joueur.
fn move_accuracy(before: f64, after: f64) -> f64 {
    if after >= before {
        return 100.0;
    }
    (103.1668 * (-0.04354 * (before - after)).exp() - 3.1669 + 1.0).clamp(0.0, 100.0)
}

fn std_dev(xs: &[f64]) -> f64 {
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// Précision d'un ensemble de coups : moyenne pondérée par l'agitation de la partie
/// autour de chaque coup, moyennée avec la moyenne harmonique (qui punit les gaffes).
fn accuracy_of(moves: &[(f64, f64)]) -> Option<f64> {
    if moves.is_empty() {
        return None;
    }
    let total: f64 = moves.iter().map(|&(_, w)| w).sum();
    let weighted = moves.iter().map(|&(a, w)| a * w).sum::<f64>() / total;
    let harmonic = moves.len() as f64 / moves.iter().map(|&(a, _)| 1.0 / a.max(1.0)).sum::<f64>();
    Some((weighted + harmonic) / 2.0)
}

// --- Phases ---

/// Début du milieu de partie et de la finale (numéro de la position). Milieu : il reste
/// 10 pièces (hors rois et pions) ou moins, ou l'un des camps a sorti ses pièces (moins de
/// 4 pièces sur sa première rangée). Finale : 6 pièces ou moins.
fn phases(positions: &[Chess]) -> (Option<usize>, Option<usize>) {
    let mut middle = None;
    let mut end = None;
    for (i, pos) in positions.iter().enumerate() {
        let board = pos.board();
        let pieces = (board.occupied() & !board.pawns() & !board.kings()).count();
        let back = |color: Color, rank: Rank| (board.by_color(color) & Bitboard::from_rank(rank)).count();
        let developed = back(Color::White, Rank::First) < 4 || back(Color::Black, Rank::Eighth) < 4;
        if middle.is_none() && (pieces <= 10 || developed) {
            middle = Some(i);
        }
        if pieces <= 6 {
            end = Some(i);
            middle.get_or_insert(i);
            break;
        }
    }
    (middle, end)
}

// --- Résultat ---

/// Une position de la partie analysée, et le coup qui y mène (à partir de la position 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionReview {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cp: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mate: Option<i32>,
    /// Fin de partie : `mat` ou `nulle`.
    #[serde(skip_serializing_if = "Option::is_none", default, deserialize_with = "end_from_str")]
    pub end: End,
    /// Chances de gain des Blancs, de −1 à 1 (courbe).
    pub chances: f64,
    pub depth: u8,
    /// Meilleur coup du moteur dans cette position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best: Option<LegalMove>,
    /// Jugement du coup qui mène à cette position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judgment: Option<Judgment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accuracy: Option<f64>,
    /// Centièmes perdus par ce coup (bornés à 1 000).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loss: Option<i32>,
    /// Commentaire du coup jugé : « Imprécision. Cc3 était meilleur. »
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Meilleure ligne à la place du coup jugé (depuis la position précédente).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub line: Vec<LegalMove>,
}

/// Fin de partie, `mat` ou `nulle` (un alias : serde ne doit pas y voir une référence à emprunter).
pub type End = Option<&'static str>;

/// Relit `end` (« mat » ou « nulle ») : l'analyse revient de l'interface en JSON.
fn end_from_str<'de, D: serde::Deserializer<'de>>(d: D) -> Result<End, D::Error> {
    Ok(match Option::<String>::deserialize(d)?.as_deref() {
        Some("mat") => Some("mat"),
        Some("nulle") => Some("nulle"),
        Some(other) => return Err(serde::de::Error::custom(format!("fin de partie inconnue : {other}"))),
        None => None,
    })
}

/// Bilan d'un joueur.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerReport {
    pub inaccuracies: u32,
    pub mistakes: u32,
    pub blunders: u32,
    /// Perte moyenne en centièmes.
    pub acpl: Option<u32>,
    /// Précision de la partie (0 à 100).
    pub accuracy: Option<f64>,
    /// Précision dans l'ouverture, le milieu de partie et la finale.
    pub phases: [Option<f64>; 3],
}

/// La partie analysée : courbe, jugements et bilans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub positions: Vec<PositionReview>,
    /// Position où commence le milieu de partie, la finale.
    pub middlegame: Option<usize>,
    pub endgame: Option<usize>,
    pub white: PlayerReport,
    pub black: PlayerReport,
}

/// Commentaire écrit dans la partie pour un coup jugé, avec le meilleur coup du
/// moteur, dans la langue de l'interface au moment de l'analyse : c'est le contenu
/// de la partie (comme un commentaire tapé à la main), il ne change plus ensuite.
/// Français : « Imprécision. Cc3 était meilleur. » ; anglais, comme lichess :
/// « Inaccuracy. Nc3 was best. » ; turc : « Hata. En iyi hamle Nc3 idi. »
pub fn judgment_comment(j: Judgment, best_san: Option<&str>, lang: Lang) -> String {
    match (best_san, lang) {
        (Some(san), Lang::Fr) => format!("{}. {} était meilleur.", j.word(lang), french_san(san)),
        (Some(san), Lang::En) => format!("{}. {} was best.", j.word(lang), san),
        // Turc : lettres anglaises des pièces (pas de notation turque, comme lichess en turc).
        (Some(san), Lang::Tr) => format!("{}. En iyi hamle {} idi.", j.word(lang), san),
        (None, _) => format!("{}.", j.word(lang)),
    }
}

/// Coup en notation française (`Cc3`, `Fxe5`, `e8=D+`).
pub fn french_san(san: &str) -> String {
    san.chars()
        .map(|c| match c {
            'N' => 'C',
            'B' => 'F',
            'R' => 'T',
            'Q' => 'D',
            'K' => 'R',
            c => c,
        })
        .collect()
}

/// Calcule courbe, jugements et bilans à partir des positions évaluées (toutes, ou les
/// premières pendant l'analyse).
pub fn review(line: &MainLine, raw: &[RawPosition]) -> Review {
    let n = raw.len().min(line.positions.len());
    let positions = &line.positions[..n];
    let wtm = |i: usize| positions[i].turn() == Color::White;
    let wins: Vec<f64> = (0..n).map(|i| win_percent(white_cp(raw[i].eval, wtm(i)))).collect();
    let window = (n / 10).clamp(2, 8);
    let (middle, end) = phases(&line.positions);
    let phase_of = |i: usize| match (middle, end) {
        (_, Some(e)) if i >= e => 2,
        (Some(m), _) if i >= m => 1,
        _ => 0,
    };

    let mut out = Vec::with_capacity(n);
    let mut white = PlayerReport::default();
    let mut black = PlayerReport::default();
    // (précision, poids) par joueur, pour toute la partie et par phase.
    let mut acc: [[Vec<(f64, f64)>; 4]; 2] = Default::default();
    let mut losses: [Vec<i32>; 2] = Default::default();
    for i in 0..n {
        let r = &raw[i];
        let pos = &positions[i];
        let (cp, mate, end) = match r.eval {
            Eval::Cp(c) => (Some(c), None, None),
            Eval::Mate(m) => (None, Some(m), None),
            Eval::Mated => (None, None, Some("mat")),
            Eval::Draw => (None, None, Some("nulle")),
        };
        let best = r.line.first().and_then(|&c| movecode::decode_move(pos, c)).map(|mv| legal_move(pos, mv));
        let mut p = PositionReview {
            cp,
            mate,
            end,
            chances: chances(white_cp(r.eval, wtm(i))),
            depth: r.depth,
            best,
            judgment: None,
            accuracy: None,
            loss: None,
            comment: None,
            line: Vec::new(),
        };
        if i > 0 {
            let before = &positions[i - 1];
            let mover = before.turn();
            let side = if mover == Color::White { 0 } else { 1 };
            let pov = |w: f64| if mover == Color::White { w } else { 100.0 - w };
            let a = move_accuracy(pov(wins[i - 1]), pov(wins[i]));
            let lo = (i + 1).saturating_sub(window).min(n.saturating_sub(window));
            let weight = std_dev(&wins[lo..(lo + window).min(n)]).clamp(0.5, 12.0);
            acc[side][0].push((a, weight));
            acc[side][1 + phase_of(i - 1)].push((a, weight));
            let sign = if mover == Color::White { 1 } else { -1 };
            let cp_before = (sign * white_cp(raw[i - 1].eval, wtm(i - 1))).clamp(-1000, 1000);
            let cp_after = (sign * white_cp(r.eval, wtm(i))).clamp(-1000, 1000);
            let loss = (cp_before - cp_after).max(0);
            losses[side].push(loss);
            p.accuracy = Some(a);
            p.loss = Some(loss);
            let played = line.codes[i - 1];
            let best_code = raw[i - 1].line.first().copied();
            if best_code != Some(played)
                && let Some(j) = judge(raw[i - 1].eval, r.eval, mover)
            {
                p.judgment = Some(j);
                p.line = line_moves(before, &raw[i - 1].line);
                p.comment = Some(judgment_comment(j, p.line.first().map(|m| m.san.as_str()), crate::i18n::ui()));
                let report = if side == 0 { &mut white } else { &mut black };
                match j {
                    Judgment::Inaccuracy => report.inaccuracies += 1,
                    Judgment::Mistake => report.mistakes += 1,
                    Judgment::Blunder => report.blunders += 1,
                }
            }
        }
        out.push(p);
    }
    for (side, report) in [&mut white, &mut black].into_iter().enumerate() {
        report.accuracy = accuracy_of(&acc[side][0]);
        report.phases = [accuracy_of(&acc[side][1]), accuracy_of(&acc[side][2]), accuracy_of(&acc[side][3])];
        let l = &losses[side];
        report.acpl = (!l.is_empty()).then(|| (l.iter().map(|&x| x as f64).sum::<f64>() / l.len() as f64).round() as u32);
    }
    Review { positions: out, middlegame: middle, endgame: end, white, black }
}

// --- Enregistrement ---

const BLOB_VERSION: u8 = 1;

fn zigzag(v: i32) -> u64 {
    ((v << 1) ^ (v >> 31)) as u32 as u64
}

fn unzigzag(v: u64) -> i32 {
    let v = v as u32;
    ((v >> 1) as i32) ^ -((v & 1) as i32)
}

/// Analyse à enregistrer : position de départ (vide si standard), coups analysés et
/// positions. Seule la meilleure ligne des coups jugés est gardée en entier ; ailleurs,
/// le meilleur coup seulement.
pub fn encode(fen: Option<&str>, codes: &[u8], raw: &[RawPosition], review: &Review) -> Vec<u8> {
    let mut out = vec![BLOB_VERSION];
    let fen = fen.unwrap_or("");
    write_varint(&mut out, fen.len() as u64);
    out.extend_from_slice(fen.as_bytes());
    write_varint(&mut out, codes.len() as u64);
    out.extend_from_slice(codes);
    write_varint(&mut out, raw.len() as u64);
    for (i, r) in raw.iter().enumerate() {
        let (tag, value) = match r.eval {
            Eval::Cp(c) => (0u8, Some(c)),
            Eval::Mate(m) => (1, Some(m)),
            Eval::Mated => (2, None),
            Eval::Draw => (3, None),
        };
        out.push(tag);
        if let Some(v) = value {
            write_varint(&mut out, zigzag(v));
        }
        out.push(r.depth);
        let judged = review.positions.get(i + 1).is_some_and(|p| p.judgment.is_some());
        let keep = if judged { r.line.len().min(MAX_LINE) } else { r.line.len().min(1) };
        out.push(keep as u8);
        out.extend_from_slice(&r.line[..keep]);
    }
    out
}

/// Relit une analyse enregistrée : position de départ, coups analysés et positions.
pub fn decode(blob: &[u8]) -> Option<(Option<String>, Vec<u8>, Vec<RawPosition>)> {
    if blob.first() != Some(&BLOB_VERSION) {
        return None;
    }
    let mut at = 1;
    let f = read_varint(blob, &mut at)? as usize;
    let fen = std::str::from_utf8(blob.get(at..at + f)?).ok()?.to_owned();
    at += f;
    let fen = (!fen.is_empty()).then_some(fen);
    let n = read_varint(blob, &mut at)? as usize;
    let codes = blob.get(at..at + n)?.to_vec();
    at += n;
    let m = read_varint(blob, &mut at)? as usize;
    let mut raw = Vec::with_capacity(m.min(4096));
    for _ in 0..m {
        let tag = *blob.get(at)?;
        at += 1;
        let eval = match tag {
            0 => Eval::Cp(unzigzag(read_varint(blob, &mut at)?)),
            1 => Eval::Mate(unzigzag(read_varint(blob, &mut at)?)),
            2 => Eval::Mated,
            3 => Eval::Draw,
            _ => return None,
        };
        let depth = *blob.get(at)?;
        let len = *blob.get(at + 1)? as usize;
        at += 2;
        let line = blob.get(at..at + len)?.to_vec();
        at += len;
        raw.push(RawPosition { eval, depth, line });
    }
    Some((fen, codes, raw))
}

// --- Annotations ---

/// Annotation d'un coup de la ligne principale (numéro de demi-coup à partir de 1).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub ply: usize,
    pub nag: u8,
    pub comment: String,
    /// Meilleure ligne (codes de coups depuis la position avant ce coup).
    #[serde(default)]
    pub line: Vec<u8>,
}

/// Notes tirées d'une analyse : une par coup jugé.
pub fn notes(review: &Review, raw: &[RawPosition]) -> Vec<Note> {
    review
        .positions
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let j = p.judgment?;
            let line = raw.get(i - 1).map(|r| r.line[..r.line.len().min(MAX_LINE)].to_vec()).unwrap_or_default();
            Some(Note { ply: i, nag: j.nag(), comment: p.comment.clone().unwrap_or_default(), line })
        })
        .collect()
}

/// Ajoute les notes au flux d'annotations d'une partie : sur chaque coup jugé, le signe,
/// le commentaire et la ligne du moteur en variante, avant les variantes déjà là. Un
/// coup qui a déjà un signe d'appréciation (`!`, `?`, `!?`…) est laissé tel quel.
pub fn annotate(main_len: usize, annotations: &[u8], notes: &[Note]) -> Result<Vec<u8>, String> {
    let by_ply: HashMap<usize, &Note> = notes.iter().map(|n| (n.ply, n)).collect();
    let mut w = AnnotWriter::default();
    let mut depth = 0usize;
    let mut done = 0usize;
    // Dernier coup principal écrit et s'il a déjà un signe d'appréciation.
    let mut pending: Option<(usize, bool)> = None;
    let flush = |w: &mut AnnotWriter, pending: &mut Option<(usize, bool)>| {
        if let Some((ply, marked)) = pending.take()
            && !marked
            && let Some(n) = by_ply.get(&ply)
        {
            w.nag(n.nag);
            w.comment(&n.comment);
            if !n.line.is_empty() {
                w.var_start();
                for &c in &n.line {
                    w.var_move(c);
                }
                w.var_end();
            }
        }
    };
    for tok in annot::tokens(annotations) {
        match tok? {
            Token::Main(n) => {
                for _ in 0..n {
                    flush(&mut w, &mut pending);
                    w.main_move();
                    done += 1;
                    pending = Some((done, false));
                }
            }
            Token::Nag(x) if depth == 0 && pending.is_some() => {
                if (1..=6).contains(&x)
                    && let Some(p) = pending.as_mut()
                {
                    p.1 = true;
                }
                w.nag(x);
            }
            Token::Comment(c) if depth == 0 && pending.is_some() => w.comment(c),
            Token::VarStart => {
                if depth == 0 {
                    flush(&mut w, &mut pending);
                }
                depth += 1;
                w.var_start();
            }
            Token::VarEnd => {
                depth = depth.checked_sub(1).ok_or(crate::msg!("backend.pgn.endWithoutStart"))?;
                w.var_end();
            }
            Token::Move(c) => w.var_move(c),
            Token::Nag(x) => w.nag(x),
            Token::Comment(c) => {
                if depth == 0 {
                    flush(&mut w, &mut pending);
                }
                w.comment(c)
            }
        }
    }
    while done < main_len {
        flush(&mut w, &mut pending);
        w.main_move();
        done += 1;
        pending = Some((done, false));
    }
    flush(&mut w, &mut pending);
    Ok(w.finish())
}

// --- Évaluations dans le PGN exporté ---

/// Évaluation écrite comme dans `[%eval …]` (lichess, ChessBase) : du point de vue des
/// Blancs, « 0.17 », « -1.30 », « #3 », « #-2 ». Rien pour une partie finie sur l'échiquier.
pub fn eval_text(eval: Eval) -> Option<String> {
    match eval {
        Eval::Cp(c) => Some(format!("{:.2}", c as f64 / 100.0)),
        Eval::Mate(m) => Some(format!("#{m}")),
        Eval::Mated | Eval::Draw => None,
    }
}

/// Ajoute `[%eval …]` après chaque coup de la ligne principale : `evals[k]` est
/// l'évaluation de la position après le demi-coup `k + 1`. Le texte va au début du
/// premier commentaire qui suit le coup (`{[%eval 0.17] Imprécision.}`), ou dans un
/// commentaire à lui. Un commentaire qui a déjà son `[%eval` est laissé tel quel.
pub fn with_evals(main_len: usize, annotations: &[u8], evals: &[Option<String>]) -> Result<Vec<u8>, String> {
    let mut w = AnnotWriter::default();
    let mut depth = 0usize;
    let mut done = 0usize;
    // Demi-coup principal dont l'évaluation n'est pas encore écrite.
    let mut pending: Option<usize> = None;
    let text_of = |ply: usize| evals.get(ply - 1).and_then(|e| e.as_deref());
    let emit = |w: &mut AnnotWriter, pending: &mut Option<usize>| {
        if let Some(t) = pending.take().and_then(text_of) {
            w.comment(&format!("[%eval {t}]"));
        }
    };
    for tok in annot::tokens(annotations) {
        match tok? {
            Token::Main(n) => {
                for _ in 0..n {
                    emit(&mut w, &mut pending);
                    w.main_move();
                    done += 1;
                    pending = Some(done);
                }
            }
            Token::Comment(c) if depth == 0 && pending.is_some() => {
                let ply = pending.take().expect("coup en attente");
                match text_of(ply) {
                    Some(t) if !c.contains("[%eval") => w.comment(&format!("[%eval {t}] {c}")),
                    _ => w.comment(c),
                }
            }
            Token::VarStart => {
                if depth == 0 {
                    emit(&mut w, &mut pending);
                }
                depth += 1;
                w.var_start();
            }
            Token::VarEnd => {
                depth = depth.checked_sub(1).ok_or(crate::msg!("backend.pgn.endWithoutStart"))?;
                w.var_end();
            }
            Token::Move(c) => w.var_move(c),
            Token::Nag(x) => w.nag(x),
            Token::Comment(c) => w.comment(c),
        }
    }
    while done < main_len {
        emit(&mut w, &mut pending);
        w.main_move();
        done += 1;
        pending = Some(done);
    }
    emit(&mut w, &mut pending);
    Ok(w.finish())
}

/// Évaluations à écrire dans le PGN d'une partie, d'après son analyse enregistrée :
/// `None` si l'analyse ne porte pas sur ces coups-là (partie modifiée depuis).
pub fn stored_evals(blob: &[u8], fen: Option<&str>, codes: &[u8]) -> Option<Vec<Option<String>>> {
    let (afen, acodes, raw) = decode(blob)?;
    if afen.as_deref() != fen || acodes != codes || raw.is_empty() {
        return None;
    }
    Some(raw[1..].iter().take(codes.len()).map(|r| eval_text(r.eval)).collect())
}

/// Empreinte de la ligne principale d'une partie (position de départ et coups) : une
/// analyse dont l'empreinte diffère de celle de la partie est ancienne.
pub fn fingerprint(fen: Option<&str>, codes: &[u8]) -> i64 {
    // FNV-1a sur 64 bits.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    };
    for &b in fen.unwrap_or("").as_bytes() {
        eat(b);
    }
    eat(0xFF);
    for &b in codes {
        eat(b);
    }
    h as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_all;

    fn line_of(pgn: &str) -> (MainLine, Vec<u8>) {
        let g = parse_all(pgn.as_bytes()).unwrap().pop().unwrap();
        (MainLine::new(Chess::default(), &g.moves).unwrap(), g.annotations)
    }

    fn raw(evals: &[Eval]) -> Vec<RawPosition> {
        evals.iter().map(|&eval| RawPosition { eval, depth: 20, line: Vec::new() }).collect()
    }

    #[test]
    fn chances_de_gain() {
        assert_eq!(chances(0), 0.0);
        assert!((chances(100) - 0.1820).abs() < 1e-3);
        assert!((chances(-300) + 0.5022).abs() < 1e-3);
        assert!(chances(2100) > 0.999);
    }

    #[test]
    fn jugement_par_baisse_des_chances() {
        let w = Color::White;
        assert_eq!(judge(Eval::Cp(30), Eval::Cp(0), w), None);
        // 0,0 → −0,6 : baisse de chances d'environ 0,2.
        assert_eq!(judge(Eval::Cp(0), Eval::Cp(-60), w), Some(Judgment::Inaccuracy));
        assert_eq!(judge(Eval::Cp(0), Eval::Cp(-120), w), Some(Judgment::Mistake));
        assert_eq!(judge(Eval::Cp(0), Eval::Cp(-300), w), Some(Judgment::Blunder));
        // Les Noirs : une évaluation qui monte est une perte pour eux.
        assert_eq!(judge(Eval::Cp(0), Eval::Cp(300), Color::Black), Some(Judgment::Blunder));
        // Déjà perdu : la baisse de chances est petite.
        assert_eq!(judge(Eval::Cp(-900), Eval::Cp(-1200), w), None);
    }

    #[test]
    fn jugement_des_mats() {
        let w = Color::White;
        // Mat subi alors que la position était jouable : gaffe.
        assert_eq!(judge(Eval::Cp(0), Eval::Mate(-3), w), Some(Judgment::Blunder));
        // Déjà perdu : simple imprécision.
        assert_eq!(judge(Eval::Cp(-1000), Eval::Mate(-3), w), Some(Judgment::Inaccuracy));
        // Mat manqué mais toujours gagnant.
        assert_eq!(judge(Eval::Mate(3), Eval::Cp(1000), w), Some(Judgment::Inaccuracy));
        assert_eq!(judge(Eval::Mate(3), Eval::Cp(200), w), Some(Judgment::Blunder));
        // Mat donné sur l'échiquier, mat retardé : rien.
        assert_eq!(judge(Eval::Mate(1), Eval::Mated, w), None);
        assert_eq!(judge(Eval::Mate(2), Eval::Mate(3), w), None);
    }

    #[test]
    fn precision_des_coups() {
        assert_eq!(move_accuracy(50.0, 60.0), 100.0);
        assert!((move_accuracy(50.0, 50.0) - 100.0).abs() < 1e-9);
        let a = move_accuracy(60.0, 40.0);
        assert!((40.0..50.0).contains(&a), "{a}");
        assert_eq!(accuracy_of(&[]), None);
        let mixed = accuracy_of(&[(100.0, 1.0), (10.0, 1.0)]).unwrap();
        // La moyenne harmonique tire vers le bas.
        assert!(mixed < 55.0, "{mixed}");
    }

    #[test]
    fn bilan_d_une_partie() {
        // 1.e4 e5 2.Qh5 Nc6 3.Bc4 Nf6?? 4.Qxf7#
        let (line, _) = line_of("1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0");
        let mut r = raw(&[
            Eval::Cp(30),
            Eval::Cp(30),
            Eval::Cp(30),
            Eval::Cp(0),
            Eval::Cp(-20),
            Eval::Cp(-20),
            Eval::Mate(1),
            Eval::Mated,
        ]);
        // Meilleure ligne après 3.Fc4 : 3…g6.
        let pos = &line.positions[5];
        r[5].line = pv_codes(pos, &["g7g6".into(), "h5f3".into()]);
        let rv = review(&line, &r);
        assert_eq!(rv.positions.len(), 8);
        assert_eq!(rv.positions[6].judgment, Some(Judgment::Blunder));
        assert_eq!(rv.positions[6].comment.as_deref(), Some("Gaffe. g6 était meilleur."));
        assert_eq!(rv.positions[6].line.len(), 2);
        assert_eq!(rv.positions[7].end, Some("mat"));
        assert_eq!((rv.black.blunders, rv.black.mistakes, rv.black.inaccuracies), (1, 0, 0));
        assert_eq!(rv.white.blunders, 0);
        assert!(rv.white.accuracy.unwrap() > rv.black.accuracy.unwrap());
        assert_eq!(rv.black.acpl, Some(340)); // (0 + 0 + 1020) / 3
        // Enregistrement : relu à l'identique (la ligne du coup jugé est gardée).
        let blob = encode(None, &line.codes, &r, &rv);
        let (fen, codes, back) = decode(&blob).unwrap();
        assert_eq!((fen, codes), (None, line.codes.clone()));
        assert_eq!(back, r);
        // Analyse partielle : seulement les coups dont les deux positions sont connues.
        let part = review(&line, &r[..3]);
        assert_eq!(part.positions.len(), 3);
    }

    #[test]
    fn notation_francaise() {
        assert_eq!(french_san("Nc3"), "Cc3");
        assert_eq!(french_san("Bxe5+"), "Fxe5+");
        assert_eq!(french_san("e8=Q#"), "e8=D#");
        assert_eq!(french_san("O-O-O"), "O-O-O");
        assert_eq!(french_san("Kxf2"), "Rxf2");
        assert_eq!(judgment_comment(Judgment::Mistake, Some("Nc3"), Lang::Fr), "Erreur. Cc3 était meilleur.");
        assert_eq!(judgment_comment(Judgment::Blunder, Some("Nc3"), Lang::En), "Blunder. Nc3 was best.");
        assert_eq!(judgment_comment(Judgment::Inaccuracy, None, Lang::En), "Inaccuracy.");
        assert_eq!(judgment_comment(Judgment::Mistake, Some("Nc3"), Lang::Tr), "Hata. En iyi hamle Nc3 idi.");
    }

    #[test]
    fn annotations_ajoutees() {
        let (line, annotations) = line_of("1. e4 e5 2. Nf3 $1 Nc6 (2... d6 3. d4) 3. Bc4 *");
        let pos = &line.positions[3];
        let var = pv_codes(pos, &["g8f6".into()]);
        let notes = vec![
            Note { ply: 4, nag: 6, comment: "Imprécision. Cf6 était meilleur.".into(), line: var },
            // Coup déjà marqué « ! » : laissé tel quel.
            Note { ply: 3, nag: 4, comment: "Gaffe.".into(), line: Vec::new() },
            Note { ply: 5, nag: 2, comment: "Erreur.".into(), line: Vec::new() },
        ];
        let out = annotate(line.len(), &annotations, &notes).unwrap();
        let text = crate::parser::write::movetext(Chess::default(), &line.codes, &out, "*").unwrap();
        assert_eq!(
            text.replace(['\r', '\n'], " "),
            "1. e4 e5 2. Nf3 $1 Nc6 $6 {Imprécision. Cf6 était meilleur.} (2... Nf6) (2... d6 3. d4) 3. Bc4 $2 {Erreur.} *"
        );
    }

    #[test]
    fn evaluations_dans_le_pgn() {
        assert_eq!(eval_text(Eval::Cp(17)).as_deref(), Some("0.17"));
        assert_eq!(eval_text(Eval::Cp(-130)).as_deref(), Some("-1.30"));
        assert_eq!(eval_text(Eval::Cp(-5)).as_deref(), Some("-0.05"));
        assert_eq!(eval_text(Eval::Mate(-2)).as_deref(), Some("#-2"));
        assert_eq!(eval_text(Eval::Mated), None);

        let (line, annotations) = line_of("{Début} 1. e4 e5 $2 {faible} (1... c5 {sicilienne}) 2. Nf3 {[%eval 0.40] déjà là} Nc6 *");
        let evals = vec![Some("0.20".to_owned()), Some("0.35".to_owned()), Some("0.30".to_owned()), None];
        let out = with_evals(line.len(), &annotations, &evals).unwrap();
        let text = crate::parser::write::movetext(Chess::default(), &line.codes, &out, "*").unwrap();
        assert_eq!(
            text.replace(['\r', '\n'], " "),
            "{Début} 1. e4 {[%eval 0.20]} 1... e5 $2 {[%eval 0.35] faible} (1... c5 {sicilienne}) 2. Nf3 {[%eval 0.40] déjà là} 2... Nc6 *"
        );

        // Blob d'analyse : relu seulement s'il porte sur les mêmes coups.
        let review = Review { positions: vec![], middlegame: None, endgame: None, white: Default::default(), black: Default::default() };
        let r = raw(&[Eval::Cp(20), Eval::Cp(20), Eval::Cp(-15), Eval::Mate(3), Eval::Mated]);
        let blob = encode(None, &line.codes, &r, &review);
        assert_eq!(
            stored_evals(&blob, None, &line.codes),
            Some(vec![Some("0.20".into()), Some("-0.15".into()), Some("#3".into()), None])
        );
        assert_eq!(stored_evals(&blob, None, &line.codes[..3]), None);
    }

    #[test]
    fn moteurs_neuronaux() {
        let moteur = |name: &str, path: &str| EngineConfig {
            id: String::new(),
            name: name.into(),
            path: path.into(),
            options: Default::default(),
            profile: Profile::default(),
        };
        assert!(is_neural(&moteur("Lc0 v0.32.1", "C:\\lc0\\lc0.exe")));
        assert!(is_neural(&moteur("Mon moteur", "C:\\x\\lc0.exe")));
        assert!(is_neural(&moteur("Moteur", "/opt/leela/leela-chess")));
        assert!(!is_neural(&moteur("Stockfish 19", "C:\\sf\\stockfish.exe")));
    }

    #[test]
    fn nombre_de_noeuds_par_profil() {
        assert_eq!(profile_nodes(Profile::Fast, false), 200_000);
        assert_eq!(profile_nodes(Profile::Balanced, false), 1_000_000);
        assert_eq!(profile_nodes(Profile::Deep, false), 10_000_000);
        assert_eq!(profile_nodes(Profile::Fast, true), 4_000);
        assert_eq!(profile_nodes(Profile::Balanced, true), 20_000);
        assert_eq!(profile_nodes(Profile::Deep, true), 200_000);
    }

    #[test]
    fn reglages_sans_profil_sont_equilibres() {
        let r: ReviewSettings = serde_json::from_str(r#"{"engine":"sf","seconds":0,"threads":2,"hash":64}"#).unwrap();
        assert_eq!(r.profile, Profile::Balanced);
        let r: ReviewSettings = serde_json::from_str(r#"{"engine":"sf","seconds":0,"threads":2,"hash":64,"profile":"deep"}"#).unwrap();
        assert_eq!(r.profile, Profile::Deep);
    }

    #[test]
    fn commande_go_selon_le_profil() {
        let rapide = ReviewSettings { seconds: 0, profile: Profile::Fast, ..Default::default() };
        assert_eq!(rapide.go(false), "go nodes 200000");
        assert_eq!(rapide.go(true), "go nodes 4000");
        assert_eq!(rapide.deadline(), Duration::from_secs(120));
        let profonde = ReviewSettings { profile: Profile::Deep, ..rapide.clone() };
        assert_eq!(profonde.go(false), "go nodes 10000000");
        assert_eq!(profonde.deadline(), Duration::from_secs(600));
        let temps = ReviewSettings { seconds: 3, ..rapide };
        assert_eq!(temps.go(false), "go movetime 3000");
    }

    #[test]
    fn empreinte() {
        let a = fingerprint(None, &[1, 2, 3]);
        assert_eq!(a, fingerprint(None, &[1, 2, 3]));
        assert_ne!(a, fingerprint(None, &[1, 2, 4]));
        assert_ne!(a, fingerprint(Some("8/8/8/8/8/8/8/K1k5 w - - 0 1"), &[1, 2, 3]));
    }
}
