//! Fenêtres de l'application : Accueil (`main`), une fenêtre par base ouverte
//! (`base-…`) et une fenêtre par partie ouverte (`game-…`).
//!
//! Chaque fenêtre charge une page de l'interface (`/`, `/base`, `/game`) et lit
//! ses paramètres (quelle base, quelle partie) avec la commande `window_params`.
//! La taille et la position de chaque sorte de fenêtre sont retenues dans
//! `windows.json` et reprises à l'ouverture suivante.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    Window,
};

/// Évènement : une fenêtre s'est ouverte ou fermée (menus « Fenêtre » à rafraîchir).
pub const WINDOWS_CHANGED_EVENT: &str = "windows-changed";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub maximized: bool,
}

/// Sorte de fenêtre, d'après son étiquette.
pub fn kind_of(label: &str) -> &'static str {
    if label.starts_with("base-") {
        "base"
    } else if label.starts_with("game-") {
        "game"
    } else {
        "main"
    }
}

fn default_size(kind: &str) -> (f64, f64) {
    match kind {
        "base" => (1280.0, 800.0),
        "game" => (1280.0, 820.0),
        _ => (1100.0, 700.0),
    }
}

#[derive(Default)]
pub struct Windows {
    file: PathBuf,
    geometry: HashMap<String, Geometry>,
    params: HashMap<String, serde_json::Value>,
    next_game: u64,
}

impl Windows {
    pub fn load(file: PathBuf) -> Windows {
        let geometry = std::fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Windows { file, geometry, ..Default::default() }
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(&self.geometry) {
            let _ = std::fs::write(&self.file, json);
        }
    }

    pub fn params(&self, label: &str) -> serde_json::Value {
        self.params.get(label).cloned().unwrap_or(serde_json::Value::Null)
    }

    pub fn forget(&mut self, label: &str) {
        self.params.remove(label);
    }

    /// Retient la taille et la position d'une fenêtre (pas quand elle est réduite).
    pub fn remember<R: Runtime>(&mut self, window: &Window<R>) {
        if window.is_minimized().unwrap_or(false) {
            return;
        }
        let kind = kind_of(window.label()).to_owned();
        let maximized = window.is_maximized().unwrap_or(false);
        if maximized {
            // On garde la taille d'avant l'agrandissement.
            if let Some(g) = self.geometry.get_mut(&kind) {
                g.maximized = true;
            }
            return;
        }
        let (Ok(scale), Ok(pos), Ok(size)) = (window.scale_factor(), window.outer_position(), window.inner_size()) else {
            return;
        };
        let pos: LogicalPosition<f64> = pos.to_logical(scale);
        let size: LogicalSize<f64> = size.to_logical(scale);
        if size.width < 100.0 || size.height < 100.0 {
            return;
        }
        self.geometry.insert(
            kind,
            Geometry { x: pos.x, y: pos.y, width: size.width, height: size.height, maximized: false },
        );
    }

    /// Géométrie à donner à une nouvelle fenêtre ; `cascade` la décale (fenêtres de partie empilées).
    fn geometry_for<R: Runtime>(&self, app: &AppHandle<R>, kind: &str, cascade: u32) -> Option<Geometry> {
        let mut g = *self.geometry.get(kind)?;
        g.x += 28.0 * cascade as f64;
        g.y += 28.0 * cascade as f64;
        on_screen(app, &g).then_some(g)
    }
}

/// Le coin supérieur gauche de la fenêtre est sur un écran branché.
fn on_screen<R: Runtime>(app: &AppHandle<R>, g: &Geometry) -> bool {
    let Ok(monitors) = app.available_monitors() else { return true };
    monitors.iter().any(|m| {
        let scale = m.scale_factor();
        let p: LogicalPosition<f64> = m.position().to_logical(scale);
        let s: LogicalSize<f64> = m.size().to_logical(scale);
        let (x, y) = (g.x + 60.0, g.y + 20.0);
        x >= p.x && x < p.x + s.width && y >= p.y && y < p.y + s.height
    })
}

/// Reprend la géométrie retenue pour la fenêtre d'accueil.
pub fn restore_main<R: Runtime>(app: &AppHandle<R>, windows: &Windows) {
    let Some(main) = app.get_webview_window("main") else { return };
    if let Some(g) = windows.geometry_for(app, "main", 0) {
        let _ = main.set_size(LogicalSize::new(g.width, g.height));
        let _ = main.set_position(LogicalPosition::new(g.x, g.y));
        if g.maximized {
            let _ = main.maximize();
        }
    }
}

/// Étiquette de la fenêtre d'une base (une seule fenêtre par base).
pub fn label_for_base(path: &Path) -> String {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    format!("base-{:016x}", h.finish())
}

fn bring_to_front<R: Runtime>(w: &WebviewWindow<R>) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

fn build<R: Runtime>(
    app: &AppHandle<R>,
    windows: &Windows,
    label: &str,
    route: &str,
    title: &str,
    cascade: u32,
) -> tauri::Result<WebviewWindow<R>> {
    let kind = kind_of(label);
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(route.into()))
        .title(title)
        .min_inner_size(900.0, 560.0);
    match windows.geometry_for(app, kind, cascade) {
        Some(g) => builder = builder.inner_size(g.width, g.height).position(g.x, g.y),
        None => {
            let (w, h) = default_size(kind);
            builder = builder.inner_size(w, h).center();
        }
    }
    let window = builder.build()?;
    if windows.geometry.get(kind).is_some_and(|g| g.maximized) {
        let _ = window.maximize();
    }
    let _ = app.emit(WINDOWS_CHANGED_EVENT, ());
    Ok(window)
}

/// Une fenêtre ouverte, pour le menu « Fenêtre ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub label: String,
    pub title: String,
    /// `main` (accueil), `base` ou `game`.
    pub kind: &'static str,
    /// C'est la fenêtre qui demande la liste.
    pub current: bool,
}

/// Fenêtres ouvertes : l'accueil, puis les bases par nom, puis les parties dans
/// l'ordre d'ouverture.
pub fn list<R: Runtime>(app: &AppHandle<R>, current: &str) -> Vec<WindowInfo> {
    let mut list: Vec<WindowInfo> = app
        .webview_windows()
        .into_iter()
        .map(|(label, w)| WindowInfo {
            title: w.title().unwrap_or_default(),
            kind: kind_of(&label),
            current: label == current,
            label,
        })
        .collect();
    let rank = |k: &str| match k {
        "main" => 0,
        "base" => 1,
        _ => 2,
    };
    let game_no = |l: &str| l.strip_prefix("game-").and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    list.sort_by(|a, b| {
        rank(a.kind).cmp(&rank(b.kind)).then_with(|| match a.kind {
            "base" => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            _ => game_no(&a.label).cmp(&game_no(&b.label)),
        })
    });
    list
}

/// Ramène une fenêtre devant ; `false` si elle n'existe plus.
pub fn focus<R: Runtime>(app: &AppHandle<R>, label: &str) -> bool {
    match app.get_webview_window(label) {
        Some(w) => {
            bring_to_front(&w);
            true
        }
        None => false,
    }
}

/// Évènement envoyé à la fenêtre d'une base déjà ouverte : une recherche à appliquer
/// (critères de `GameQuery`, lien `chessdb://games`).
pub const BASE_SEARCH_EVENT: &str = "base-search";

/// Ouvre la fenêtre d'une base, ou la ramène devant si elle est déjà ouverte ;
/// `search` : recherche à appliquer à son onglet Parties.
pub fn open_base<R: Runtime>(
    app: &AppHandle<R>,
    windows: &mut Windows,
    path: &Path,
    title: &str,
    search: Option<serde_json::Value>,
) -> tauri::Result<()> {
    let label = label_for_base(path);
    if let Some(w) = app.get_webview_window(&label) {
        bring_to_front(&w);
        if let Some(search) = search {
            let _ = app.emit_to(label.as_str(), BASE_SEARCH_EVENT, search);
        }
        return Ok(());
    }
    windows.params.insert(label.clone(), serde_json::json!({ "base": path.display().to_string(), "search": search }));
    build(app, windows, &label, "base", title, 0)?;
    Ok(())
}

/// Ouvre une nouvelle fenêtre de partie : une partie d'une base, ou une
/// position à jouer (`fen`, absente pour la position initiale).
pub fn open_game<R: Runtime>(
    app: &AppHandle<R>,
    windows: &mut Windows,
    base: Option<&str>,
    id: Option<u64>,
    fen: Option<&str>,
) -> tauri::Result<()> {
    windows.next_game += 1;
    let label = format!("game-{}", windows.next_game);
    let open_games = app.webview_windows().keys().filter(|l| l.starts_with("game-")).count() as u32;
    windows.params.insert(label.clone(), serde_json::json!({ "base": base, "id": id, "fen": fen }));
    build(app, windows, &label, "game", "Partie", open_games % 8)?;
    Ok(())
}

/// Ramène l'accueil devant.
pub fn show_home<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        bring_to_front(&w);
    }
}
