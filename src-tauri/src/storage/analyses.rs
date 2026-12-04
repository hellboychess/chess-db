//! Analyses de parties par un moteur (étape 25), rangées à part des parties dans la table
//! SQLite `analyses` : une ligne par partie, avec l'empreinte de sa ligne principale au
//! moment de l'analyse. Si les coups changent, l'empreinte ne correspond plus et
//! l'analyse est signalée comme ancienne ; une variante ajoutée ne la périme pas.
//!
//! Aussi : le remplacement des seules annotations de parties (signes, commentaires et
//! variantes de l'analyse ajoutés), en lot, sans toucher aux coups.

use std::collections::HashMap;
use std::io::{BufWriter, Seek, SeekFrom, Write};

use rusqlite::{OptionalExtension, params};

use super::{Database, DbError, FLAG_HAS_FEN, IndexRecord, RECORD_SIZE, Result, extras_entry, open_append, open_rw, set_meta};

/// Une analyse enregistrée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAnalysis {
    /// Empreinte de la ligne principale analysée (voir `review::fingerprint`).
    pub fingerprint: i64,
    /// Nom du moteur.
    pub engine: String,
    /// Réglages (JSON).
    pub settings: String,
    /// Date de l'analyse, en secondes depuis 1970.
    pub date: i64,
    /// Positions évaluées (voir `review::encode`).
    pub data: Vec<u8>,
    /// Bilan des deux joueurs (JSON), pour un usage hors de la fenêtre Partie.
    pub report: String,
}

impl Database {
    /// Ligne principale d'une partie : position de départ (si elle n'est pas standard) et coups.
    pub fn main_line(&self, id: u64) -> Result<(Option<String>, Vec<u8>)> {
        let rec = self.record(id).ok_or(DbError::NotFound(id))?;
        let fen = if rec.flags & FLAG_HAS_FEN != 0 { self.fen(id)? } else { None };
        Ok((fen, self.raw_moves(&rec)?.to_vec()))
    }

    pub fn analysis(&self, id: u64) -> Result<Option<StoredAnalysis>> {
        Ok(self
            .conn
            .query_row(
                "SELECT fingerprint, engine, settings, date, data, report FROM analyses WHERE game_id = ?1",
                [id as i64],
                |r| {
                    Ok(StoredAnalysis {
                        fingerprint: r.get(0)?,
                        engine: r.get(1)?,
                        settings: r.get(2)?,
                        date: r.get(3)?,
                        data: r.get(4)?,
                        report: r.get(5)?,
                    })
                },
            )
            .optional()?)
    }

    /// Supprime l'analyse enregistrée de la partie `id`. Vrai si une ligne existait.
    pub fn delete_analysis(&mut self, id: u64) -> Result<bool> {
        let n = self.conn.execute("DELETE FROM analyses WHERE game_id = ?1", [id as i64])?;
        Ok(n > 0)
    }

    /// Empreintes des analyses enregistrées, par partie.
    pub fn analysis_fingerprints(&self) -> Result<HashMap<u64, i64>> {
        let mut stmt = self.conn.prepare("SELECT game_id, fingerprint FROM analyses")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Enregistre des analyses (en remplaçant les précédentes), en une transaction.
    pub fn save_analyses(&mut self, rows: &[(u64, StoredAnalysis)]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO analyses(game_id, fingerprint, engine, settings, date, data, report)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (id, a) in rows {
                if *id >= self.count {
                    return Err(DbError::NotFound(*id));
                }
                stmt.execute(params![*id as i64, a.fingerprint, a.engine, a.settings, a.date, a.data, a.report])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Remplace les annotations (variantes, commentaires, signes) de parties, sans toucher
    /// à leurs coups ni à leurs tags : une nouvelle entrée `extras.bin` par partie, puis les
    /// enregistrements d'index réécrits sur place. Une seule version du contenu pour tout
    /// le lot, notée comme une suppression : l'index des positions reste à jour (les coups
    /// ne changent pas).
    pub fn replace_annotations(&mut self, games: &[(u64, Vec<u8>)]) -> Result<usize> {
        let games: Vec<(u64, Vec<u8>, Option<String>)> = games.iter().map(|(id, a)| (*id, a.clone(), None)).collect();
        self.replace_annotations_tagged(&games)
    }

    /// Comme [`Self::replace_annotations`], avec en plus la valeur du tag `Annotator` à écrire
    /// (la valeur entière, déjà fusionnée avec l'ancienne par l'appelant) ; `None` : tags inchangés.
    pub fn replace_annotations_tagged(&mut self, games: &[(u64, Vec<u8>, Option<String>)]) -> Result<usize> {
        if games.is_empty() {
            return Ok(0);
        }
        let mut changed: Vec<(u64, IndexRecord, Vec<u8>)> = Vec::with_capacity(games.len());
        let mut entry = Vec::new();
        for (id, annotations, annotator) in games {
            let rec = self.record(*id).ok_or(DbError::NotFound(*id))?;
            let (mut tags, _) = self.extras(&rec)?;
            if let Some(value) = annotator {
                let name = self.tag_names.intern("Annotator");
                let conn = &self.conn;
                let value = self.tag_values.intern(value, |v| {
                    conn.prepare_cached("SELECT id FROM tag_values WHERE name = ?1")?.query_row([v], |r| r.get(0)).optional()
                })?;
                if name != 0 && value != 0 {
                    match tags.iter_mut().find(|(k, _)| *k == name) {
                        Some(t) => t.1 = value,
                        None => tags.push((name, value)),
                    }
                }
            }
            extras_entry(&tags, annotations, &mut entry);
            changed.push((*id, rec, entry.clone()));
        }
        changed.sort_unstable_by_key(|(id, ..)| *id);
        changed.dedup_by_key(|(id, ..)| *id);
        let result = self.replace_annotations_inner(&changed);
        if result.is_err() {
            let _ = self.reload();
        }
        result.map(|_| changed.len())
    }

    fn replace_annotations_inner(&mut self, changed: &[(u64, IndexRecord, Vec<u8>)]) -> Result<()> {
        // Libère les projections mémoire avant d'écrire (requis sous Windows).
        self.index_map = None;
        self.games_map = None;
        self.extras_map = None;
        self.positions = None;
        self.openings = None;

        // 1. Nouvelles entrées à la fin de extras.bin, synchronisées.
        let mut records = Vec::with_capacity(changed.len());
        let mut extras_len = self.extras_len;
        {
            let mut w = BufWriter::with_capacity(1 << 20, open_append(&self.extras_path())?);
            for (id, rec, entry) in changed {
                w.write_all(entry)?;
                records.push((*id, IndexRecord { extras: extras_len, ..*rec }));
                extras_len += entry.len() as u64;
            }
            w.flush()?;
            w.get_ref().sync_data()?;
        }

        // 2. Longueur et version dans SQLite : jusque-là, les anciennes entrées restent en place.
        let version = self.content_version + 1;
        let tx = self.conn.transaction()?;
        super::persist_names(&tx, [&self.players, &self.events, &self.sites, &self.tag_names], &self.tag_values)?;
        tx.execute("INSERT INTO deletions(version, games) VALUES (?1, ?2)", params![version as i64, changed.len() as i64])?;
        set_meta(&tx, "content_version", version)?;
        set_meta(&tx, "extras_len", extras_len)?;
        tx.commit()?;
        self.mark_names_persisted();
        self.content_version = version;
        self.extras_len = extras_len;

        // 3. Enregistrements d'index réécrits ; une coupure avant laisse les anciennes annotations.
        let written = (|| -> Result<()> {
            let mut file = open_rw(&self.index_path())?;
            let mut buf = Vec::new();
            let mut i = 0;
            while i < records.len() {
                let start = records[i].0;
                buf.clear();
                while i < records.len() && records[i].0 == start + (buf.len() / RECORD_SIZE) as u64 {
                    buf.extend_from_slice(&records[i].1.to_bytes());
                    i += 1;
                }
                file.seek(SeekFrom::Start(start * RECORD_SIZE as u64))?;
                file.write_all(&buf)?;
            }
            file.sync_data()?;
            Ok(())
        })();
        if changed.len() > 1 {
            super::checkpoint(&self.conn);
        }
        self.remap()?;
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(pgn: &str) -> (std::path::PathBuf, Database) {
        let dir = std::env::temp_dir().join(format!("chess-db-analyses-{}-{}", std::process::id(), rand_suffix()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut db = Database::open(&dir).unwrap();
        db.import_pgn(pgn.as_bytes(), |_| {}).unwrap();
        (dir, db)
    }

    fn rand_suffix() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    }

    #[test]
    fn analyse_supprimee() {
        let (dir, mut db) = temp_db("[White \"A\"]
[Black \"B\"]

1. e4 e5 *
");
        let a = StoredAnalysis { fingerprint: 7, engine: "SF".into(), settings: "{}".into(), date: 1, data: vec![1], report: "{}".into() };
        db.save_analyses(&[(0, a.clone())]).unwrap();
        assert!(db.delete_analysis(0).unwrap());
        assert_eq!(db.analysis(0).unwrap(), None);
        assert!(!db.delete_analysis(0).unwrap());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyse_enregistree_et_annotations_remplacees() {
        let pgn = "[White \"A\"]\n[Black \"B\"]\n[Annotator \"X\"]\n\n1. e4 e5 2. Nf3 {bien} Nc6 *\n\n[White \"C\"]\n[Black \"D\"]\n\n1. d4 d5 *\n";
        let (dir, mut db) = temp_db(pgn);
        db.build_position_index(super::super::positions::DEFAULT_DEPTH, 2, &|_, _| {}).unwrap();
        assert!(db.position_index_ready());

        let a = StoredAnalysis { fingerprint: 42, engine: "SF".into(), settings: "{}".into(), date: 1, data: vec![1, 2], report: "{}".into() };
        db.save_analyses(&[(1, a.clone())]).unwrap();
        assert_eq!(db.analysis(1).unwrap(), Some(a.clone()));
        assert_eq!(db.analysis(0).unwrap(), None);
        assert_eq!(db.analysis_fingerprints().unwrap(), HashMap::from([(1, 42)]));
        // Export avec les évaluations : seulement la partie analysée, si ses coups n'ont pas changé.
        let (_, codes) = db.main_line(1).unwrap();
        let review = crate::review::Review { positions: vec![], middlegame: None, endgame: None, white: Default::default(), black: Default::default() };
        let raw = vec![crate::review::RawPosition { eval: crate::review::Eval::Cp(20), depth: 1, line: vec![] }; 3];
        db.save_analyses(&[(1, StoredAnalysis { data: crate::review::encode(None, &codes, &raw, &review), ..a.clone() })]).unwrap();
        let mut text = String::new();
        db.export_pgns_with(&[0, 1], &mut text, true).unwrap();
        assert!(text.contains("1. d4 {[%eval 0.20]} 1... d5 {[%eval 0.20]} *"), "{text}");
        assert!(!text.split("[White \"C\"]").next().unwrap().contains("%eval"));
        let mut plain = String::new();
        db.export_pgns(&[0, 1], &mut plain).unwrap();
        assert!(!plain.contains("%eval"));
        let wrong = crate::review::encode(None, &codes[..1], &raw[..2], &review);
        db.save_analyses(&[(1, StoredAnalysis { data: wrong, ..a.clone() })]).unwrap();
        text.clear();
        db.export_pgns_with(&[1], &mut text, true).unwrap();
        assert!(!text.contains("%eval"));
        db.save_analyses(&[(1, a.clone())]).unwrap();
        assert!(db.save_analyses(&[(9,StoredAnalysis { fingerprint: 0, engine: String::new(), settings: String::new(), date: 0, data: vec![], report: String::new() })]).is_err());

        // Nouvelles annotations de la partie 0 : coups et tags inchangés, index toujours prêt.
        let before = db.parsed_game(0).unwrap();
        let (_, moves) = db.main_line(0).unwrap();
        let notes = vec![crate::review::Note { ply: 4, nag: 6, comment: "Imprécision.".into(), line: vec![] }];
        let ann = crate::review::annotate(moves.len(), &before.annotations, &notes).unwrap();
        assert_eq!(db.replace_annotations(&[(0, ann.clone())]).unwrap(), 1);
        let after = db.parsed_game(0).unwrap();
        assert_eq!(after.moves, before.moves);
        assert_eq!(after.tags, before.tags);
        assert_eq!(after.annotations, ann);
        assert!(db.export_pgn(0).unwrap().contains("Nc6 $6 {Imprécision.}"));
        assert!(db.position_index_ready());
        // Avec l'étiquette Annotator (nouveau nom et nouvelle valeur), relue plus bas depuis le disque.
        assert_eq!(db.replace_annotations_tagged(&[(0, ann.clone(), Some("modele-x".into()))]).unwrap(), 1);
        let tagged = db.parsed_game(0).unwrap();
        assert_eq!(tagged.annotations, ann);
        assert_eq!(tagged.tags.iter().filter(|(k, v)| k == "Annotator" && v == "modele-x").count(), 1);
        assert_eq!(tagged.tags.len(), before.tags.len() + usize::from(!before.tags.iter().any(|(k, _)| k == "Annotator")));
        drop(db);
        // Relue depuis le disque.
        let db = Database::open(&dir).unwrap();
        assert!(db.position_index_ready());
        assert_eq!(db.parsed_game(0).unwrap().annotations, ann);
        assert_eq!(db.parsed_game(0).unwrap().tags, tagged.tags);
        assert_eq!(db.analysis(1).unwrap().unwrap().fingerprint, 42);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
