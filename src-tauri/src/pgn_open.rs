//! Fichiers PGN ouverts depuis l'extérieur (double-clic dans l'Explorateur, « Ouvrir avec ») : le chemin reçu
//! au lancement ou par l'instance déjà ouverte est transmis à l'accueil, qui en fait une base et l'ouvre ;
//! et l'association des fichiers `.pgn` à ce programme (registre de l'utilisateur, sans droits d'administrateur).

use tauri::Emitter;

use crate::commands::AppState;

/// Évènement envoyé à l'accueil quand un PGN est ouvert alors que le programme tourne déjà.
pub const OPEN_PGN_EVENT: &str = "open-pgn";

/// Le premier argument de la ligne de commande (après le nom du programme) qui désigne un fichier `.pgn` existant.
pub fn pgn_arg(args: &[String]) -> Option<String> {
    args.iter()
        .skip(1)
        .find(|a| a.to_lowercase().ends_with(".pgn") && std::path::Path::new(a).is_file())
        .cloned()
}

/// Instance déjà ouverte : le PGN reçu part à l'accueil.
pub fn forward(app: &tauri::AppHandle, path: String) {
    let _ = app.emit_to("main", OPEN_PGN_EVENT, path);
}

/// Le PGN qui a lancé le programme, une seule fois : l'accueil le demande dès qu'il est prêt.
#[tauri::command]
pub fn take_pending_pgn(state: tauri::State<'_, AppState>) -> Option<String> {
    state.pending_pgn.lock().unwrap_or_else(|p| p.into_inner()).take()
}

/// Associe les fichiers `.pgn` à ce programme pour l'utilisateur courant (double-clic = ouvrir dans Chess DB).
#[tauri::command]
pub fn associate_pgn() -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        win::associate(&exe.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        Err(crate::msg!("backend.cmd.printNotAvailable").to_owned())
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn set(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
        let sub = wide(subkey);
        let nm = name.map(wide);
        let data = wide(value);
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                nm.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if status == 0 { Ok(()) } else { Err(format!("registre Windows : code {status}")) }
    }

    pub fn associate(exe: &str) -> Result<(), String> {
        const PROG: &str = "ChessDB.pgn";
        let class = format!(r"Software\Classes\{PROG}");
        set(r"Software\Classes\.pgn", None, PROG)?;
        set(&class, None, "Fichier PGN (Chess DB)")?;
        set(&format!(r"{class}\DefaultIcon"), None, &format!("\"{exe}\",0"))?;
        set(&format!(r"{class}\shell\open\command"), None, &format!("\"{exe}\" \"%1\""))?;
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_existing_pgn_file_argument_counts() {
        let dir = tempfile::tempdir().unwrap();
        let pgn = dir.path().join("Parties.PGN");
        std::fs::write(&pgn, "1. e4 *").unwrap();
        let p = pgn.to_string_lossy().into_owned();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pgn_arg(&args(&["chess-db.exe", &p])), Some(p.clone()));
        assert_eq!(pgn_arg(&args(&[&p])), None, "le premier argument est le programme");
        assert_eq!(pgn_arg(&args(&["chess-db.exe", "absent.pgn", "chessdb://x"])), None);
        assert_eq!(pgn_arg(&args(&["chess-db.exe"])), None);
    }
}
