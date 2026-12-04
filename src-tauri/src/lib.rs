pub mod ai;
pub mod commands;
pub mod engine;
pub mod heumas;
pub mod i18n;
pub mod library;
pub mod online;
pub mod links;
pub mod parser;
pub mod pgn_open;
pub mod position;
pub mod print;
pub mod review;
pub mod storage;
pub mod windows;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{Emitter, Manager, WindowEvent};

use commands::AppState;
use library::Library;
use storage::Database;

/// Évènement envoyé à l'accueil quand fermer le programme laisserait des parties non
/// enregistrées : la liste des fenêtres concernées.
const QUIT_BLOCKED_EVENT: &str = "quit-blocked";

/// Première ouverture de la bibliothèque : la base utilisée jusqu'ici
/// (`<données de l'app>/databases/default`, ou `CHESS_DB_DIR`) y est ajoutée
/// sous le nom « Base principale ».
fn first_library(data_dir: &std::path::Path, my_bases: PathBuf) -> Library {
    let mut lib = Library::new(my_bases);
    let mut previous = vec![data_dir.join("databases").join("default")];
    if let Some(dir) = std::env::var_os("CHESS_DB_DIR") {
        previous.push(PathBuf::from(dir));
    }
    for (i, dir) in previous.iter().enumerate().filter(|(_, d)| library::is_base(d)) {
        // Le dossier « default » de l'app n'a pas de nom parlant.
        if i == 0 {
            if let Ok(db) = Database::open(dir) {
                let _ = db.set_name("Base principale");
            }
        }
        let _ = lib.add(dir);
        lib.touch(dir);
    }
    lib
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Une seule instance : relancer le programme ramène l'accueil devant, et un lien
        // chessdb:// cliqué dans un rapport arrive à l'instance ouverte (greffon deep-link).
        // Le greffon doit être le premier enregistré.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let link = args.iter().skip(1).any(|a| a.starts_with(&format!("{}:", links::SCHEME)));
            if let Some(pgn) = pgn_open::pgn_arg(&args) {
                pgn_open::forward(app, pgn);
            }
            if !link {
                windows::show_home(app);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let my_bases = app.path().document_dir().unwrap_or_else(|_| data_dir.clone()).join("Chess DB").join("Mes bases");
            let library_file = data_dir.join("library.json");
            let library = if library_file.exists() {
                Library::load(&library_file, my_bases)
            } else {
                let lib = first_library(&data_dir, my_bases);
                let _ = lib.save(&library_file);
                lib
            };
            // Compactage ou restauration interrompus par une coupure : terminés ou annulés.
            library.recover_interrupted();
            let windows = windows::Windows::load(data_dir.join("windows.json"));
            windows::restore_main(app.handle(), &windows);
            app.manage(AppState {
                library_file,
                library: Mutex::new(library),
                bases: Mutex::new(HashMap::new()),
                windows: Mutex::new(windows),
                engines: Arc::new(engine::Engines::load(data_dir.join("engines.json"))),
                ai: Arc::new(ai::Providers::load(data_dir.join("ai.json"), Box::new(ai::KeyringStore))),
                unsaved: Mutex::default(),
                clipboard: Mutex::default(),
                reviews: Mutex::default(),
                review_pending: Mutex::default(),
                online: Mutex::default(),
                pending_pgn: Mutex::new(pgn_open::pgn_arg(&std::env::args().collect::<Vec<_>>())),
            });
            // Liens chessdb:// : le protocole désigne l'exécutable lancé (installé ou de
            // développement), le lien qui a lancé le programme, puis ceux reçus ensuite.
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let _ = app.deep_link().register_all();
                let open_links = |handle: tauri::AppHandle, urls: Vec<tauri::Url>| {
                    // Hors du fil principal : créer une fenêtre depuis lui peut bloquer sous Windows.
                    tauri::async_runtime::spawn(async move {
                        for url in &urls {
                            links::open(&handle, url);
                        }
                    });
                };
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| open_links(handle.clone(), event.urls()));
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    open_links(app.handle().clone(), urls);
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let state = window.state::<AppState>();
            match event {
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    state.windows.lock().unwrap_or_else(|p| p.into_inner()).remember(window);
                }
                WindowEvent::CloseRequested { api, .. } => {
                    let mut w = state.windows.lock().unwrap_or_else(|p| p.into_inner());
                    w.remember(window);
                    w.save();
                    // Fermer l'accueil ferme le programme, comme dans les logiciels de bases de parties,
                    // sauf si des parties modifiées ne sont pas enregistrées : l'accueil le demande.
                    if window.label() == "main" {
                        drop(w);
                        let unsaved: Vec<String> =
                            state.unsaved.lock().unwrap_or_else(|p| p.into_inner()).iter().cloned().collect();
                        if unsaved.is_empty() {
                            state.engines.stop_all();
                            window.app_handle().exit(0);
                        } else {
                            api.prevent_close();
                            let _ = window.app_handle().emit_to("main", QUIT_BLOCKED_EVENT, unsaved);
                        }
                    }
                }
                WindowEvent::Destroyed => {
                    state.engines.stop(window.label());
                    if let Some(cancel) = state.reviews.lock().unwrap_or_else(|p| p.into_inner()).remove(window.label()) {
                        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    state.review_pending.lock().unwrap_or_else(|p| p.into_inner()).remove(window.label());
                    state.unsaved.lock().unwrap_or_else(|p| p.into_inner()).remove(window.label());
                    state.windows.lock().unwrap_or_else(|p| p.into_inner()).forget(window.label());
                    let _ = window.app_handle().emit(windows::WINDOWS_CHANGED_EVENT, ());
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            pgn_open::take_pending_pgn,
            pgn_open::associate_pgn,
            commands::print_figurine_fonts,
            commands::get_library,
            commands::online::cancel_online_import,
            commands::online::get_import_sources,
            commands::online::online_import_running,
            commands::online::twic_info,
            commands::online::import_twic,
            commands::online::player_profile,
            commands::online::import_player,
            commands::set_my_bases_dir,
            commands::create_base,
            commands::add_base,
            commands::remove_base,
            commands::window_params,
            commands::open_base_window,
            commands::open_game_window,
            commands::show_home,
            commands::list_windows,
            commands::focus_window,
            commands::get_database_info,
            commands::import_pgn,
            commands::get_games,
            commands::suggest_names,
            commands::get_game,
            commands::set_unsaved,
            commands::set_language,
            commands::get_opening_names,
            commands::quit_app,
            commands::save_game,
            commands::set_games_deleted,
            commands::set_selection_deleted,
            commands::copy_games,
            commands::copy_text,
            commands::paste_games,
            commands::copy_games_to,
            commands::clipboard_game,
            commands::export_games,
            commands::print_games,
            commands::write_pgn_file,
            commands::read_sound_file,
            commands::get_players,
            commands::get_player,
            commands::get_player_report,
            commands::save_report,
            commands::get_tournaments,
            commands::clipboard_base_path,
            commands::fill_clipboard_base,
            commands::legal_moves,
            commands::heumas_rank,
            commands::check_position,
            commands::build_position_index,
            commands::search_position,
            commands::get_position_tree,
            commands::list_engines,
            commands::save_engines,
            commands::ai_list_providers,
            commands::ai_save_providers,
            commands::ai_set_key,
            commands::ai_delete_key,
            commands::ai_list_models,
            commands::ai_test,
            commands::ai_claude_status,
            commands::probe_engine,
            commands::system_ram_mb,
            commands::engine_analyse,
            commands::engine_stop,
            commands::get_index_status,
            commands::rebuild_position_index,
            commands::delete_position_index,
            commands::verify_base,
            commands::find_duplicates,
            commands::compact_estimate,
            commands::compact_base,
            commands::backup_dir,
            commands::backup_base,
            commands::backup_info,
            commands::restore_backup,
            commands::rename_base,
            commands::delete_base,
            commands::unsaved_windows,
            commands::request_saves,
            commands::start_game_review,
            commands::stop_review,
            commands::get_game_review,
            commands::attach_review,
            commands::delete_game_review,
            commands::annotate_game,
            commands::ai_status,
            commands::ai_estimate_game,
            commands::ai_comment_game,
            commands::base_ai::ai_estimate_base,
            commands::base_ai::start_base_ai,
            commands::base_review_estimate,
            commands::start_base_review,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use commands::open_database;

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

    #[test]
    fn premiere_bibliotheque_reprend_la_base_existante() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("databases").join("default");
        Database::open(&old).unwrap();
        let lib = first_library(root.path(), root.path().join("Mes bases"));
        let v = lib.view();
        assert_eq!(v.bases.len(), 1);
        assert_eq!(v.bases[0].name, "Base principale");
        assert_eq!(v.recent.len(), 1);
    }
}
