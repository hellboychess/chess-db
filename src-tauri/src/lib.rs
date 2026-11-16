pub mod commands;
pub mod parser;
pub mod storage;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;

use commands::AppState;
use storage::Database;

/// Dossier de la base : `CHESS_DB_DIR` s'il est défini, sinon
/// `<données de l'app>/databases/default` (sous Windows : %APPDATA%\com.chessdb.app\…).
fn database_dir(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Some(dir) = std::env::var_os("CHESS_DB_DIR") {
        return Ok(PathBuf::from(dir));
    }
    Ok(app.path().app_data_dir()?.join("databases").join("default"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = database_dir(app)?;
            let db = Database::open(&dir)?;
            app.manage(AppState { db: Mutex::new(db), dir, query_cache: Mutex::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_database_info,
            commands::import_pgn,
            commands::get_games,
            commands::get_game,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
