//! Liens `chessdb://` (rapports sur les joueurs) : ils ouvrent une fenêtre du programme.
//!
//! - `chessdb://game?base=<dossier>&id=<n>` : la partie `n` de la base, dans une fenêtre Partie ;
//! - `chessdb://games?base=<dossier>&white=<nom>&black=<nom>&eco=<B90>` : la fenêtre de la
//!   base, onglet Parties, filtrée sur ces critères (tous facultatifs ; noms exacts).
//!
//! L'installateur Windows enregistre le protocole (`plugins.deep-link` de `tauri.conf.json`),
//! et le programme le reprend à chaque démarrage (`register_all`) : le lien va à l'exécutable
//! lancé en dernier. Windows lance le programme avec le lien en argument ; s'il est déjà
//! ouvert, le greffon « single-instance » transmet le lien à l'instance ouverte et le
//! nouveau processus s'arrête.

use std::path::PathBuf;

use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager, Url};

use crate::commands::{self, AppState};
use crate::parser::fields;
use crate::storage::query::exact_name;

pub const SCHEME: &str = "chessdb";

/// Évènement envoyé à l'accueil quand un lien ne peut pas s'ouvrir (message `msg!`).
pub const LINK_FAILED_EVENT: &str = "link-failed";

#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    Game { base: PathBuf, id: u64 },
    /// `search` : critères de la recherche (champs de `GameQuery`, en camelCase).
    Games { base: PathBuf, search: Value },
}

/// Lien compris, ou `None` (autre schéma, sorte inconnue, base absente, critère illisible).
pub fn parse(url: &Url) -> Option<Link> {
    if url.scheme() != SCHEME {
        return None;
    }
    let param = |key: &str| url.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.into_owned()).filter(|v| !v.is_empty());
    let base = PathBuf::from(param("base")?);
    match url.host_str()? {
        "game" => Some(Link::Game { base, id: param("id")?.parse().ok()? }),
        "games" => {
            let mut search = Map::new();
            for key in ["white", "black"] {
                if let Some(name) = param(key) {
                    search.insert(key.into(), Value::String(exact_name(&name)));
                }
            }
            if let Some(code) = param("eco") {
                let eco = fields::parse_eco(&code.to_uppercase());
                if eco == 0 {
                    return None;
                }
                search.insert("ecoMin".into(), json!(eco));
                search.insert("ecoMax".into(), json!(eco));
            }
            Some(Link::Games { base, search: Value::Object(search) })
        }
        _ => None,
    }
}

/// Ouvre la fenêtre que désigne le lien. Un lien illisible ou une base introuvable
/// ramènent l'accueil devant, avec un message.
pub fn open(app: &AppHandle, url: &Url) {
    let state = app.state::<AppState>();
    let done = match parse(url) {
        Some(Link::Game { base, id }) => commands::open_game_link(app, &state, &base, id),
        Some(Link::Games { base, search }) => commands::open_base_dir(app, &state, &base, Some(search)),
        None => Err(crate::msg!("backend.cmd.linkInvalid", url = url.as_str())),
    };
    if let Err(e) = done {
        crate::windows::show_home(app);
        let _ = app.emit_to("main", LINK_FAILED_EVENT, e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(s: &str) -> Option<Link> {
        parse(&s.parse().unwrap())
    }

    #[test]
    fn liens_compris() {
        assert_eq!(
            link("chessdb://game?base=C%3A%5CBases%5CMega&id=42"),
            Some(Link::Game { base: PathBuf::from(r"C:\Bases\Mega"), id: 42 })
        );
        assert_eq!(
            link("chessdb://games?base=C%3A%5CBases%5CMega&white=Carlsen%2C%20Magnus&eco=c65"),
            Some(Link::Games {
                base: PathBuf::from(r"C:\Bases\Mega"),
                search: json!({ "white": "\"Carlsen, Magnus\"", "ecoMin": 266, "ecoMax": 266 }),
            })
        );
        assert_eq!(
            link("chessdb://games?base=X&black=Giri%2C%20Anish&white=Carlsen%2C%20Magnus"),
            Some(Link::Games {
                base: PathBuf::from("X"),
                search: json!({ "white": "\"Carlsen, Magnus\"", "black": "\"Giri, Anish\"" }),
            })
        );
    }

    #[test]
    fn liens_refuses() {
        assert_eq!(link("chessdb://game?base=X"), None); // pas de numéro
        assert_eq!(link("chessdb://game?base=X&id=abc"), None);
        assert_eq!(link("chessdb://game?id=3"), None); // pas de base
        assert_eq!(link("chessdb://games?base=X&eco=Z99"), None);
        assert_eq!(link("chessdb://other?base=X"), None);
        assert_eq!(link("https://games?base=X"), None);
    }
}
