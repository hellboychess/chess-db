//! Bibliothèque des bases : le dossier « Mes bases », les bases ajoutées
//! depuis un autre dossier et les bases ouvertes récemment.
//!
//! Une base est un dossier qui contient `meta.sqlite` (voir [`crate::storage`]).
//! La bibliothèque est enregistrée dans `library.json`, dans les données de
//! l'application. Retirer une base de la liste ne supprime jamais ses fichiers.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::storage::maintenance;

/// Nombre de bases gardées dans « Récentes ».
pub const MAX_RECENT: usize = 12;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    /// Dossier où les nouvelles bases sont créées.
    pub my_bases_dir: PathBuf,
    /// Bases situées ailleurs, ajoutées à la main.
    #[serde(default)]
    pub added: Vec<PathBuf>,
    /// Bases ouvertes récemment, la plus récente d'abord.
    #[serde(default)]
    pub recent: Vec<PathBuf>,
}

/// Où se trouve une base, pour l'accueil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Location {
    /// Dans le dossier « Mes bases ».
    Mine,
    /// Ajoutée depuis un autre dossier.
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseSummary {
    pub path: String,
    pub name: String,
    pub games: u64,
    pub location: Location,
    /// Le dossier n'existe plus ou n'est plus une base.
    pub missing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    pub my_bases_dir: String,
    /// « Mes bases » puis les bases ajoutées, par nom.
    pub bases: Vec<BaseSummary>,
    /// Les bases récentes, la plus récente d'abord.
    pub recent: Vec<BaseSummary>,
}

/// Le dossier est une base Chess DB.
pub fn is_base(dir: &Path) -> bool {
    dir.join("meta.sqlite").is_file()
}

/// Nom affiché et nombre de parties, lus sans ouvrir la base (lecture seule).
fn read_meta(dir: &Path) -> Option<(Option<String>, u64)> {
    let conn = Connection::open_with_flags(dir.join("meta.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let get = |key: &str| -> Option<String> {
        conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional().ok().flatten()
    };
    let games = get("game_count").and_then(|v| v.parse().ok()).unwrap_or(0);
    Some((get("name"), games))
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.display().to_string())
}

pub fn summary(dir: &Path, location: Location) -> BaseSummary {
    let meta = if is_base(dir) { read_meta(dir) } else { None };
    let missing = meta.is_none();
    let (name, games) = meta.unwrap_or((None, 0));
    BaseSummary {
        path: dir.display().to_string(),
        name: name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| folder_name(dir)),
        games,
        location,
        missing,
    }
}

/// Vérifie un nom de base (qui sera aussi le nom de son dossier).
pub fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Donnez un nom à la base.".into());
    }
    if name.chars().count() > 100 {
        return Err("Le nom est trop long (100 caractères au plus).".into());
    }
    if let Some(c) = name.chars().find(|c| r#"\/:*?"<>|"#.contains(*c) || c.is_control()) {
        return Err(format!("Le caractère « {c} » n'est pas permis dans un nom de base."));
    }
    if name.ends_with('.') || name == ".." {
        return Err("Le nom ne peut pas finir par un point.".into());
    }
    Ok(name)
}

/// Change le nom affiché d'une base (sans l'ouvrir).
pub fn write_name(dir: &Path, name: &str) -> Result<(), String> {
    let conn = Connection::open(dir.join("meta.sqlite")).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO meta(key, value) VALUES('name', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [name],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Met le dossier d'une base dans la corbeille de Windows. Si la corbeille ne peut pas
/// le recevoir (trop gros), Windows demande d'abord s'il faut le supprimer pour de bon.
#[cfg(windows)]
pub fn move_to_trash(dir: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
    // Liste de chemins terminée par deux zéros.
    let mut from: Vec<u16> = dir.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    // SAFETY : structure C remplie de zéros puis des champs utiles ; `from` vit jusqu'à la fin de l'appel.
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.wFunc = FO_DELETE;
    op.pFrom = from.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING) as _;
    let code = unsafe { SHFileOperationW(&mut op) };
    if op.fAnyOperationsAborted != 0 {
        return Err("Suppression annulée.".into());
    }
    if code != 0 {
        return Err(format!("Impossible de mettre « {} » dans la corbeille (code {code}).", dir.display()));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn move_to_trash(dir: &Path) -> Result<(), String> {
    Err(format!("La corbeille n'est pas disponible ici : supprimez « {} » à la main.", dir.display()))
}

impl Library {
    pub fn new(my_bases_dir: PathBuf) -> Library {
        Library { my_bases_dir, added: Vec::new(), recent: Vec::new() }
    }

    /// Lit `file` ; un fichier absent ou illisible donne une bibliothèque vide.
    pub fn load(file: &Path, default_dir: PathBuf) -> Library {
        fs::read_to_string(file)
            .ok()
            .and_then(|s| serde_json::from_str::<Library>(&s).ok())
            .unwrap_or_else(|| Library::new(default_dir))
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self).expect("bibliothèque sérialisable"))?;
        fs::rename(tmp, file)
    }

    /// Bases du dossier « Mes bases » (sous-dossiers qui sont des bases ; pas les dossiers
    /// de travail d'un compactage ou d'une restauration).
    fn my_bases(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.my_bases_dir) else { return Vec::new() };
        entries
            .filter_map(|e| e.ok())
            .filter(|e| !maintenance::is_work_dir_name(&e.file_name().to_string_lossy()))
            .map(|e| e.path())
            .filter(|p| is_base(p))
            .collect()
    }

    /// Termine ou annule les remplacements de bases interrompus (coupure pendant un
    /// compactage ou une restauration), au démarrage du programme.
    pub fn recover_interrupted(&self) {
        let mut dirs: Vec<PathBuf> = self.added.iter().chain(&self.recent).cloned().collect();
        if let Ok(entries) = fs::read_dir(&self.my_bases_dir) {
            dirs.extend(entries.filter_map(|e| e.ok()).filter_map(|e| maintenance::base_of_work_dir(&e.path())));
        }
        for dir in dirs {
            let _ = maintenance::recover(&dir);
        }
    }

    /// Dossier proposé pour les copies de sauvegarde : « Sauvegardes », à côté de « Mes bases ».
    pub fn backup_dir(&self) -> PathBuf {
        match self.my_bases_dir.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join("Sauvegardes"),
            _ => self.my_bases_dir.join("Sauvegardes"),
        }
    }

    /// Une base a changé de dossier (renommée) : la liste et les récentes suivent.
    pub fn moved(&mut self, from: &Path, to: &Path) {
        for p in self.added.iter_mut().chain(self.recent.iter_mut()) {
            if p == from {
                *p = to.to_path_buf();
            }
        }
    }

    pub fn location_of(&self, dir: &Path) -> Location {
        if dir.parent() == Some(self.my_bases_dir.as_path()) { Location::Mine } else { Location::Added }
    }

    /// Ce que l'accueil affiche.
    pub fn view(&self) -> LibraryView {
        let mut bases: Vec<BaseSummary> = self.my_bases().iter().map(|p| summary(p, Location::Mine)).collect();
        bases.extend(
            self.added.iter().filter(|p| self.location_of(p) == Location::Added).map(|p| summary(p, Location::Added)),
        );
        let key = |b: &BaseSummary| (b.location == Location::Added, b.name.to_lowercase());
        bases.sort_by_key(key);
        let recent = self.recent.iter().map(|p| summary(p, self.location_of(p))).collect();
        LibraryView { my_bases_dir: self.my_bases_dir.display().to_string(), bases, recent }
    }

    /// Crée une base vide dans « Mes bases » ; renvoie son dossier.
    /// Le dossier est créé ici, la base elle-même par [`crate::storage::Database::open`].
    pub fn new_base_dir(&self, name: &str) -> Result<PathBuf, String> {
        let name = check_name(name)?;
        let dir = self.my_bases_dir.join(name);
        if dir.exists() {
            return Err(format!("Une base ou un dossier « {name} » existe déjà dans Mes bases."));
        }
        fs::create_dir_all(&dir).map_err(|e| format!("Impossible de créer « {} » : {e}", dir.display()))?;
        Ok(dir)
    }

    /// Ajoute à la liste une base située hors de « Mes bases ».
    pub fn add(&mut self, dir: &Path) -> Result<(), String> {
        if !is_base(dir) {
            return Err(format!(
                "« {} » n'est pas une base Chess DB (fichier meta.sqlite introuvable).",
                dir.display()
            ));
        }
        if self.location_of(dir) == Location::Added && !self.added.iter().any(|p| p == dir) {
            self.added.push(dir.to_path_buf());
        }
        Ok(())
    }

    /// Retire une base de la liste et des récentes ; ses fichiers restent sur le disque.
    pub fn remove(&mut self, dir: &Path) {
        self.added.retain(|p| p != dir);
        self.recent.retain(|p| p != dir);
    }

    /// Note une ouverture : la base passe en tête des récentes.
    pub fn touch(&mut self, dir: &Path) {
        self.recent.retain(|p| p != dir);
        self.recent.insert(0, dir.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;

    fn make_base(dir: &Path, name: Option<&str>) {
        let db = Database::open(dir).unwrap();
        if let Some(n) = name {
            db.set_name(n).unwrap();
        }
    }

    #[test]
    fn noms_de_base() {
        assert_eq!(check_name("  Mes parties  "), Ok("Mes parties"));
        assert!(check_name("").is_err());
        assert!(check_name("a/b").unwrap_err().contains('/'));
        assert!(check_name("fin.").is_err());
    }

    #[test]
    fn mes_bases_ajouts_et_recentes() {
        let tmp = tempfile::tempdir().unwrap();
        let mine = tmp.path().join("Mes bases");
        let mut lib = Library::new(mine.clone());

        // Création dans Mes bases.
        let a = lib.new_base_dir("Zeta").unwrap();
        make_base(&a, None);
        let b = lib.new_base_dir("alpha").unwrap();
        make_base(&b, Some("Alpha, avec un nom"));
        assert!(lib.new_base_dir("Zeta").unwrap_err().contains("existe déjà"));
        // Un dossier qui n'est pas une base est ignoré.
        fs::create_dir_all(mine.join("divers")).unwrap();

        // Ajout d'une base située ailleurs ; un dossier quelconque est refusé.
        let ext = tmp.path().join("ailleurs").join("TWIC");
        make_base(&ext, None);
        lib.add(&ext).unwrap();
        lib.add(&ext).unwrap(); // pas de doublon
        assert!(lib.add(&tmp.path().join("ailleurs")).is_err());

        let v = lib.view();
        let names: Vec<_> = v.bases.iter().map(|b| (b.name.as_str(), b.location)).collect();
        assert_eq!(
            names,
            [("Alpha, avec un nom", Location::Mine), ("Zeta", Location::Mine), ("TWIC", Location::Added)]
        );
        assert!(v.bases.iter().all(|b| !b.missing && b.games == 0));

        // Récentes : la dernière ouverte en tête, sans doublon.
        lib.touch(&a);
        lib.touch(&ext);
        lib.touch(&a);
        let recent: Vec<_> = lib.view().recent.iter().map(|b| b.name.clone()).collect();
        assert_eq!(recent, ["Zeta", "TWIC"]);

        // Retrait : la base quitte la liste, ses fichiers restent.
        lib.remove(&ext);
        assert_eq!(lib.view().bases.len(), 2);
        assert!(is_base(&ext));

        // Enregistrement et relecture.
        let file = tmp.path().join("library.json");
        lib.save(&file).unwrap();
        assert_eq!(Library::load(&file, PathBuf::new()), lib);
        // Base disparue : signalée, pas supprimée de la liste.
        lib.touch(&tmp.path().join("disparue"));
        assert!(lib.view().recent[0].missing);
    }
}
