pub mod commands;
pub mod parser;
pub mod position;
pub mod storage;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;

use commands::AppState;
use storage::{Database, DbError};

/// Dossier de la base : `CHESS_DB_DIR` s'il est défini, sinon
/// `<données de l'app>/databases/default` (sous Windows : %APPDATA%\com.chessdb.app\…).
fn database_dir(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Some(dir) = std::env::var_os("CHESS_DB_DIR") {
        return Ok(PathBuf::from(dir));
    }
    Ok(app.path().app_data_dir()?.join("databases").join("default"))
}

/// Ouvre la base ; une base d'un ancien format est renommée (jamais supprimée)
/// et remplacée par une base vide, avec un message pour l'utilisateur.
fn open_database(dir: &std::path::Path) -> Result<(Database, Option<String>), Box<dyn std::error::Error>> {
    match Database::open(dir) {
        Ok(db) => Ok((db, None)),
        Err(DbError::OldFormat(version)) => {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut backup = dir.with_file_name(format!("{name}-format-{version}"));
            let mut n = 2;
            while backup.exists() {
                backup = dir.with_file_name(format!("{name}-format-{version}-{n}"));
                n += 1;
            }
            std::fs::rename(dir, &backup)?;
            let notice = format!(
                "Votre base était dans un ancien format (version {version}). Elle a été mise de côté dans « {} » ; \
                 réimportez vos fichiers PGN pour retrouver vos parties avec leurs commentaires et variantes.",
                backup.display()
            );
            Ok((Database::open(dir)?, Some(notice)))
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = database_dir(app)?;
            let (db, notice) = open_database(&dir)?;
            app.manage(AppState { db: Mutex::new(db), dir, query_cache: Mutex::default(), notice });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_database_info,
            commands::import_pgn,
            commands::get_games,
            commands::get_game,
            commands::legal_moves,
            commands::check_position,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_ancien_format_mise_de_cote() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("default");
        {
            let db = Database::open(&dir).unwrap();
            db.set_format_version_for_tests("1");
        }
        let (db, notice) = open_database(&dir).unwrap();
        assert!(db.is_empty());
        assert!(notice.unwrap().contains("default-format-1"));
        assert!(root.path().join("default-format-1").join("meta.sqlite").exists());
        // Deuxième ouverture : la nouvelle base est au bon format, pas de message.
        drop(db);
        assert!(open_database(&dir).unwrap().1.is_none());
    }
}
