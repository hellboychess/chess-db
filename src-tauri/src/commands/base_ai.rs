//! Commentaires de l'IA sur les parties choisies d'une base (phase 1.3, T6) : estimation d'avance
//! (`ai_estimate_base`), puis lot (`start_base_ai`, évènement `base-ai`). Le cœur
//! ([`estimate_selection`], [`comment_selection`]) prend la base et la fonction d'appel au
//! fournisseur (une fausse dans les tests) ; les commandes Tauri n'en sont que l'enveloppe.
//!
//! Chaque partie : analyse enregistrée (ou analyse vide), commentaire par `comment_game`, puis
//! partie réécrite avec ses seules annotations et l'étiquette `Annotator` ; rien de ce qui y était
//! n'est retiré (règle L1, c'est `comment_game` qui l'assure).

use serde_json::Value;

use super::*;
use crate::ai::client::{AiReply, Level};
use crate::ai::comments::{self, Commented};
use crate::ai::errors;

/// Lot de commentaires de l'IA dans une fenêtre Base (voir [`BaseAiEvent`]).
pub const BASE_AI_EVENT: &str = "base-ai";

/// Estimation pour toutes les parties choisies : le total des jetons et de l'argent.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseAiEstimate {
    /// Parties choisies (sans les supprimées).
    pub games: u64,
    /// Parties qui seront commentées, une requête chacune (les déjà commentées par l'IA sont sautées sauf `redo`).
    pub requests: u64,
    #[serde(flatten)]
    pub estimate: AiEstimate,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseAiEvent {
    /// Parties traitées (commentées, sautées ou en échec), sur `total`.
    pub done: u64,
    pub total: u64,
    /// Parties sautées : déjà commentées par l'IA.
    pub skipped: u64,
    /// Parties non commentées : réponse illisible, délai dépassé, partie modifiée entre-temps.
    pub failed: u64,
    /// Textes écrits dans les parties (introductions et commentaires).
    pub written: u64,
    /// Éléments refusés (commentaires, signes, variantes).
    pub dropped: u64,
    pub elapsed_ms: u64,
    pub finished: bool,
    pub cancelled: bool,
    /// Erreur qui a arrêté le lot : `auth`, `rateLimit` ou `notInstalled` (voir [`errors::Fatal`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_by: Option<String>,
    /// Message de l'erreur qui a arrêté le lot, ou de la première partie en échec.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// L'étiquette `Annotator` est-elle celle d'une IA ? Le modèle du fournisseur actif, ou un nom de modèle connu.
fn is_ai_annotator(value: &str, model: Option<&str>) -> bool {
    let v = value.to_lowercase();
    model.map(str::trim).filter(|m| !m.is_empty()).is_some_and(|m| v.contains(&m.to_lowercase()))
        || ["claude", "gpt-", "gemini", "llama", "mistral", "deepseek", "qwen"].iter().any(|k| v.contains(k))
}

/// Ce qu'il faut pour commenter une partie.
enum Prepared {
    /// Déjà commentée par l'IA.
    Skip,
    Ready { pgn: String, review: Review, fen: Option<String>, codes: Vec<u8> },
}

/// Lit la partie `id` : son PGN, son analyse enregistrée (vide si elle manque ou si les coups ont changé depuis).
fn prepare(open: &OpenBase, id: u64, redo: bool, model: Option<&str>) -> CmdResult<Prepared> {
    let db = lock_db(open)?;
    if !redo {
        let parsed = db.parsed_game(id).map_err(|e| e.to_string())?;
        if parsed.tags.iter().any(|(k, v)| k == "Annotator" && is_ai_annotator(v, model)) {
            return Ok(Prepared::Skip);
        }
    }
    let pgn = db.export_pgn(id).map_err(|e| e.to_string())?;
    let (fen, codes) = db.main_line(id).map_err(|e| e.to_string())?;
    let stored = db.analysis(id).map_err(|e| e.to_string())?;
    drop(db);
    let review = stored
        .filter(|a| a.fingerprint == review::fingerprint(fen.as_deref(), &codes))
        .and_then(|a| review::decode(&a.data))
        .and_then(|(afen, acodes, raw)| Some(review::review(&MainLine::new(start_position(afen.as_deref()).ok()?, &acodes).ok()?, &raw)))
        .unwrap_or_else(|| comments::empty_review(codes.len()));
    Ok(Prepared::Ready { pgn, review, fen, codes })
}

/// Jetons de toutes les requêtes du lot : (parties choisies, requêtes, entrée, sortie attendue, sortie maximale).
pub fn estimate_selection(open: &OpenBase, ids: &[u64], level: Level, redo: bool, model: Option<&str>, lang: crate::i18n::Lang) -> CmdResult<(u64, (u32, u32, u32))> {
    let mut requests = 0;
    let mut sum = (0u32, 0u32, 0u32);
    for &id in ids {
        if let Prepared::Ready { pgn, review, .. } = prepare(open, id, redo, model)? {
            let (i, e, m) = comments::estimate_game(&pgn, &review, lang, level)?;
            requests += 1;
            sum = (sum.0.saturating_add(i), sum.1.saturating_add(e), sum.2.saturating_add(m));
        }
    }
    Ok((requests, sum))
}

/// Écrit la partie commentée : annotations et étiquette `Annotator`, si ses coups sont toujours ceux lus.
fn write_game(open: &OpenBase, id: u64, fen: &Option<String>, codes: &[u8], c: &Commented) -> CmdResult<()> {
    let (new_codes, annotations) = comments::game_streams(&c.game)?;
    if new_codes != codes {
        return Err(crate::msg!("backend.cmd.gameChanged").into());
    }
    let annotator = c.game.tags.iter().find(|(k, _)| k == "Annotator").map(|(_, v)| v.clone());
    let _indexing = lock(&open.indexing);
    let mut db = lock_db(open)?;
    let current = db.main_line(id).map_err(|e| e.to_string())?;
    if current.0 != *fen || current.1 != codes {
        return Err(crate::msg!("backend.cmd.gameChanged").into());
    }
    db.replace_annotations_tagged(&[(id, annotations, annotator)]).map_err(|e| crate::msg!("backend.cmd.saveFailed", error = e.to_string()))?;
    drop(db);
    forget_caches(open);
    Ok(())
}

/// Commente les parties `ids` une à une. `call` interroge le fournisseur ; `progress(évènement, partie écrite)`
/// est appelé après chaque partie. S'arrête (`cancelled`) entre deux parties si `cancel` est levé, ou
/// (`stopped_by`) sur une erreur qui touche toutes les suivantes ; une autre erreur ne saute que la partie.
#[allow(clippy::too_many_arguments)]
pub fn comment_selection(
    open: &OpenBase,
    ids: &[u64],
    level: Level,
    redo: bool,
    model: Option<&str>,
    lang: crate::i18n::Lang,
    cancel: &AtomicBool,
    call: impl Fn(&str, &str, &Value, u32, Duration, Option<Level>) -> Result<AiReply, String>,
    mut progress: impl FnMut(&BaseAiEvent, bool),
) -> BaseAiEvent {
    let t0 = Instant::now();
    let mut ev = BaseAiEvent { total: ids.len() as u64, ..Default::default() };
    for &id in ids {
        if cancel.load(Ordering::Relaxed) {
            ev.cancelled = true;
            break;
        }
        let mut wrote = false;
        let result = prepare(open, id, redo, model).and_then(|p| match p {
            Prepared::Skip => Ok(None),
            Prepared::Ready { pgn, review, fen, codes } => {
                let c = comments::comment_game(&pgn, &review, lang, level, &call)?;
                write_game(open, id, &fen, &codes, &c)?;
                Ok(Some(c.applied))
            }
        });
        match result {
            Ok(None) => ev.skipped += 1,
            Ok(Some(a)) => {
                wrote = true;
                ev.written += a.written as u64;
                ev.dropped += (a.dropped_comments + a.dropped_theory + a.dropped_nags + a.dropped_variations) as u64;
            }
            Err(e) => {
                if let Some(f) = errors::fatal(&e) {
                    ev.stopped_by = Some(f.code().to_owned());
                    ev.error = Some(e);
                    break;
                }
                ev.failed += 1;
                ev.error.get_or_insert(e);
            }
        }
        ev.done += 1;
        ev.elapsed_ms = t0.elapsed().as_millis() as u64;
        progress(&ev, wrote);
    }
    ev.elapsed_ms = t0.elapsed().as_millis() as u64;
    ev.finished = true;
    ev
}

/// Parties choisies, hors supprimées (lecture de la base hors du fil de l'interface).
async fn selected_ids(open: &Arc<OpenBase>, selection: Option<GameSelection>) -> CmdResult<Vec<u64>> {
    let open = Arc::clone(open);
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<Vec<u64>> {
        let db = lock_db(&open)?;
        review_ids(&open, &db, selection.as_ref())
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.prepInterrupted", error = e.to_string()))?
}

/// Estime d'avance le commentaire par l'IA des parties choisies (toute la base si `selection` est absent).
#[tauri::command]
pub async fn ai_estimate_base(state: State<'_, AppState>, base: String, selection: Option<GameSelection>, level: Level, redo: bool) -> CmdResult<BaseAiEstimate> {
    let (p, _) = ai_active(&state)?;
    let open = self::base(&state, &base)?;
    let ids = selected_ids(&open, selection).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let (requests, tokens) = estimate_selection(&open, &ids, level, redo, p.model.as_deref(), i18n::ui())?;
        Ok(BaseAiEstimate { games: ids.len() as u64, requests, estimate: ai_estimate(&p, tokens) })
    })
    .await
    .map_err(|e| crate::msg!("backend.cmd.estimateInterrupted", error = e.to_string()))?
}

/// Fait commenter par l'IA active les parties choisies et les réécrit dans la base (annotations et
/// étiquette `Annotator`). Les parties déjà commentées par une IA sont sautées, sauf avec `redo`.
/// Progression par `base-ai` ; `stop_review` l'arrête après la partie en cours.
#[tauri::command]
pub async fn start_base_ai(
    app: AppHandle,
    window: Window,
    state: State<'_, AppState>,
    base: String,
    selection: Option<GameSelection>,
    level: Level,
    redo: bool,
) -> CmdResult<()> {
    let (p, key) = ai_active(&state)?;
    let open = self::base(&state, &base)?;
    let ids = selected_ids(&open, selection).await?;
    let label = window.label().to_owned();
    let cancel = start_job(&state, &label);
    std::thread::spawn(move || {
        let emit = |ev: &BaseAiEvent| {
            let _ = app.emit_to(label.as_str(), BASE_AI_EVENT, ev);
        };
        emit(&BaseAiEvent { total: ids.len() as u64, ..Default::default() });
        let ev = comment_selection(
            &open,
            &ids,
            level,
            redo,
            p.model.as_deref(),
            i18n::ui(),
            &cancel,
            |system, user, schema, max_tokens, timeout, reasoning| crate::ai::client::complete_json(&p, key.as_deref(), system, user, schema, max_tokens, timeout, reasoning),
            |ev, wrote| {
                if wrote {
                    let _ = app.emit(BASE_CHANGED_EVENT, base.clone());
                }
                emit(ev);
            },
        );
        emit(&ev);
        end_job(&app, &label, &cancel);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const FIXTURE: &str = include_str!("../print/testdata/fixture.pgn");
    const SHORT: &str = "[Event \"E\"]
[White \"A\"]
[Black \"B\"]
[Result \"1-0\"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 1-0

";

    /// Copie d'essai dans un dossier temporaire : la partie du fichier d'essai puis deux courtes.
    fn test_base(dir: &Path) -> Arc<OpenBase> {
        let open = Arc::new(OpenBase {
            db: Mutex::new(Database::open(&dir.join("base")).unwrap()),
            query_cache: Mutex::default(),
            player_cache: Mutex::default(),
            tournament_cache: Mutex::default(),
            tree_cache: Mutex::default(),
            importing: AtomicBool::new(false),
            indexing: Mutex::default(),
            notice: None,
        });
        lock(&open.db).import_pgn(format!("{FIXTURE}\n\n{SHORT}{SHORT}").as_bytes(), |_| {}).unwrap();
        open
    }

    fn reply(json: Value, model: &str) -> Result<AiReply, String> {
        Ok(AiReply { json, text: String::new(), model: model.into(), input_tokens: Some(1), output_tokens: Some(1), ms: 1, reasoning_ignored: false, thinking_tokens: None })
    }

    fn intro() -> Result<AiReply, String> {
        reply(serde_json::json!({"intro": "Une partie d'essai.", "comments": []}), "claude-fake")
    }

    fn run(open: &OpenBase, redo: bool, cancel: &AtomicBool, call: impl Fn(&str, &str, &Value, u32, Duration, Option<Level>) -> Result<AiReply, String>) -> BaseAiEvent {
        comment_selection(open, &[0, 1, 2], Level::Low, redo, None, crate::i18n::Lang::Fr, cancel, call, |_, _| {})
    }

    fn pgn(open: &OpenBase, id: u64) -> String {
        lock_db(open).unwrap().export_pgn(id).unwrap()
    }

    #[test]
    fn ecrit_les_commentaires_et_l_annotator() {
        let tmp = tempfile::tempdir().unwrap();
        let open = test_base(tmp.path());
        let before = pgn(&open, 0);
        let calls = Cell::new(0);
        let ev = run(&open, false, &AtomicBool::new(false), |_, _, _, _, _, _| {
            calls.set(calls.get() + 1);
            intro()
        });
        assert_eq!((calls.get(), ev.done, ev.total, ev.written, ev.failed, ev.skipped, ev.finished), (3, 3, 3, 3, 0, 0, true));
        let after = pgn(&open, 0);
        assert!(after.contains("Une partie d'essai.") && after.contains("[Annotator \"claude-fake\"]"), "{after}");
        assert!(pgn(&open, 1).contains("[Annotator \"claude-fake\"]"));
        // L1 : le commentaire, le signe et la variante d'avant sont toujours là.
        for keep in ["Première partie du match", "Début classique", "$1", "(7. Qa4", "Idée : Td1", "Test : \"guillemets\""] {
            let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat(&after).contains(keep) || flat(&after).contains(&keep.replace("$1", "!")), "perdu : {keep}\n{after}");
        }
        assert_eq!(lock_db(&open).unwrap().len(), 3);
    }

    #[test]
    fn saute_les_parties_deja_commentees_sauf_redo() {
        let tmp = tempfile::tempdir().unwrap();
        let open = test_base(tmp.path());
        let first = run(&open, false, &AtomicBool::new(false), |_, _, _, _, _, _| intro());
        assert_eq!(first.written, 3);
        let calls = Cell::new(0);
        let again = run(&open, false, &AtomicBool::new(false), |_, _, _, _, _, _| {
            calls.set(calls.get() + 1);
            intro()
        });
        assert_eq!((calls.get(), again.skipped, again.written, again.done), (0, 3, 0, 3));
        let redo = run(&open, true, &AtomicBool::new(false), |_, _, _, _, _, _| {
            calls.set(calls.get() + 1);
            reply(serde_json::json!({"intro": "Seconde passe.", "comments": []}), "claude-fake")
        });
        assert_eq!((calls.get(), redo.skipped, redo.written), (3, 0, 3));
        let text = pgn(&open, 1);
        assert!(text.contains("Une partie d'essai.") && text.contains("Seconde passe."), "L1 : l'ancien reste\n{text}");
        assert_eq!(text.matches("claude-fake").count(), 1, "pas de doublon dans Annotator\n{text}");
    }

    #[test]
    fn s_arrete_apres_la_partie_en_cours() {
        let tmp = tempfile::tempdir().unwrap();
        let open = test_base(tmp.path());
        let cancel = AtomicBool::new(false);
        let ev = run(&open, false, &cancel, |_, _, _, _, _, _| {
            cancel.store(true, Ordering::Relaxed); // « stop » pendant la première partie
            intro()
        });
        assert_eq!((ev.done, ev.written, ev.cancelled, ev.finished), (1, 1, true, true));
        assert!(pgn(&open, 0).contains("[Annotator"));
        assert!(!pgn(&open, 1).contains("[Annotator"));
    }

    #[test]
    fn une_erreur_d_auth_arrete_le_lot_avec_le_compte() {
        let tmp = tempfile::tempdir().unwrap();
        let open = test_base(tmp.path());
        let n = Cell::new(0);
        let ev = run(&open, false, &AtomicBool::new(false), |_, _, _, _, _, _| {
            n.set(n.get() + 1);
            if n.get() == 2 { Err(crate::msg!("backend.ai.auth", status = 401, detail = "refusée")) } else { intro() }
        });
        assert_eq!((ev.done, ev.written, ev.failed, ev.stopped_by.as_deref(), ev.finished, n.get()), (1, 1, 0, Some("auth"), true, 2));
        assert!(ev.error.is_some());
    }

    #[test]
    fn une_autre_erreur_saute_la_partie() {
        let tmp = tempfile::tempdir().unwrap();
        let open = test_base(tmp.path());
        let n = Cell::new(0);
        let ev = run(&open, false, &AtomicBool::new(false), |_, _, _, _, _, _| {
            n.set(n.get() + 1);
            if n.get() == 2 { Err(crate::msg!("backend.ai.timeout").to_owned()) } else { intro() }
        });
        assert_eq!((ev.done, ev.written, ev.failed, ev.stopped_by), (3, 2, 1, None));
        assert!(!pgn(&open, 1).contains("[Annotator") && pgn(&open, 2).contains("[Annotator"));
        // Réponse illisible : de même.
        let bad = run(&open, true, &AtomicBool::new(false), |_, _, _, _, _, _| reply(serde_json::json!({"comments": 5}), "m"));
        assert_eq!((bad.failed, bad.stopped_by), (3, None));
    }

    #[test]
    fn estimation_des_requetes_et_progression() {
        let tmp = tempfile::tempdir().unwrap();
        let open = test_base(tmp.path());
        let (requests, (i, e, m)) = estimate_selection(&open, &[0, 1, 2], Level::Low, false, None, crate::i18n::Lang::Fr).unwrap();
        assert!(requests == 3 && i > 0 && e == 3 * 11682 && m == 3 * 16384);
        run(&open, false, &AtomicBool::new(false), |_, _, _, _, _, _| intro());
        assert_eq!(estimate_selection(&open, &[0, 1, 2], Level::Low, false, None, crate::i18n::Lang::Fr).unwrap().0, 0);
        assert_eq!(estimate_selection(&open, &[0, 1, 2], Level::Low, true, None, crate::i18n::Lang::Fr).unwrap().0, 3);
        let seen = RefCell::new(Vec::new());
        comment_selection(&open, &[0, 1], Level::Low, true, None, crate::i18n::Lang::Fr, &AtomicBool::new(false), |_, _, _, _, _, _| intro(), |ev, wrote| seen.borrow_mut().push((ev.done, wrote)));
        assert_eq!(*seen.borrow(), [(1, true), (2, true)]);
    }
}
