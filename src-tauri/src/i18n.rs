//! Langues choisies dans l'interface (réglage « Langue » des Paramètres).
//!
//! L'interface les envoie par la commande `set_language` au démarrage de chaque
//! fenêtre et à chaque changement (toutes les fenêtres partagent les mêmes réglages).
//! Deux langues distinctes :
//! - `ui` : langue des messages envoyés à l'interface (étape L3 du plan multilingue) ;
//! - `openings` : langue des noms d'ouvertures (certains joueurs français préfèrent
//!   les noms anglais ; réglage séparé prévu à l'étape L4, il suit `ui` en attendant).
//!
//! Avant le premier appel (outils en ligne de commande, tests), tout est en français,
//! comme avant l'arrivée des langues.
//!
//! ## Messages pour l'interface
//!
//! Le Rust n'écrit pas de phrases : il envoie une clé du catalogue de l'interface
//! (section `backend.` de `src/lib/i18n/fr/backend.ts`) et ses paramètres, encodés
//! dans une chaîne JSON, pour que toutes les fonctions qui renvoient déjà des
//! `Result<_, String>` restent telles quelles :
//!
//! ```text
//! {"$msg":"backend.engine.notFound","path":"C:\moteurs\sf.exe"}
//! ```
//!
//! On l'écrit avec [`msg!`](crate::msg) : `msg!("backend.engine.notFound", path = p)`.
//! L'interface traduit au passage toute chaîne de cette forme (réponses, erreurs,
//! évènements), même placée en paramètre d'une autre ou au milieu d'un texte.
//! Un message encore écrit en français s'affiche tel quel : on convertit petit à petit.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Langue proposée par le programme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Fr,
    En,
}

impl Lang {
    const fn to_u8(self) -> u8 {
        match self {
            Lang::Fr => 0,
            Lang::En => 1,
        }
    }

    const fn from_u8(v: u8) -> Lang {
        match v {
            1 => Lang::En,
            _ => Lang::Fr,
        }
    }
}

static UI: AtomicU8 = AtomicU8::new(Lang::Fr.to_u8());
static OPENINGS: AtomicU8 = AtomicU8::new(Lang::Fr.to_u8());

/// Retient les langues choisies dans l'interface.
pub fn set(ui: Lang, openings: Lang) {
    UI.store(ui.to_u8(), Ordering::Relaxed);
    OPENINGS.store(openings.to_u8(), Ordering::Relaxed);
}

/// Langue des messages envoyés à l'interface.
pub fn ui() -> Lang {
    Lang::from_u8(UI.load(Ordering::Relaxed))
}

/// Langue des noms d'ouvertures.
pub fn openings() -> Lang {
    Lang::from_u8(OPENINGS.load(Ordering::Relaxed))
}

/// Paramètre d'un message : un texte, ou un nombre (écrit par l'interface selon la langue).
pub enum Param {
    Text(String),
    Number(Value),
}

impl From<String> for Param {
    fn from(v: String) -> Self {
        Param::Text(v)
    }
}
impl From<&String> for Param {
    fn from(v: &String) -> Self {
        Param::Text(v.clone())
    }
}
impl From<&str> for Param {
    fn from(v: &str) -> Self {
        Param::Text(v.to_owned())
    }
}
macro_rules! number_param {
    ($($t:ty),*) => {$(
        impl From<$t> for Param {
            fn from(v: $t) -> Self {
                Param::Number(Value::from(v))
            }
        }
    )*};
}
number_param!(u8, u16, u32, u64, usize, i32, i64, f64);

/// Chaîne d'un message : `{"$msg": clé, paramètres…}` (voir [`msg!`](crate::msg)).
pub fn encode(key: &str, params: Vec<(&str, Param)>) -> String {
    let mut map = Map::new();
    map.insert("$msg".into(), Value::from(key));
    for (name, p) in params {
        map.insert(
            name.into(),
            match p {
                Param::Text(t) => Value::from(t),
                Param::Number(n) => n,
            },
        );
    }
    Value::Object(map).to_string()
}

/// Le message est-il de la clé `key` ? (Pour les tests et les comparaisons.)
pub fn is_msg(text: &str, key: &str) -> bool {
    serde_json::from_str::<Map<String, Value>>(text).ok().and_then(|m| m.get("$msg").and_then(|k| k.as_str().map(|k| k == key))).unwrap_or(false)
}

/// Message pour l'interface : clé du catalogue (section `backend.`) et paramètres.
///
/// ```ignore
/// Err(msg!("backend.engine.notFound", path = path))           // String
/// const BUSY: &str = msg!("backend.base.busy");                // sans paramètre : &'static str
/// ```
/// Un nombre reste un nombre (l'interface l'écrit selon la langue) ; un chemin
/// s'écrit `path = p.display().to_string()`. Un paramètre peut être lui-même un
/// message (erreur d'une étape plus profonde) : l'interface le traduit aussi.
#[macro_export]
macro_rules! msg {
    ($key:literal $(,)?) => {
        concat!("{\"$msg\":\"", $key, "\"}")
    };
    ($key:literal $(, $name:ident = $value:expr)+ $(,)?) => {
        $crate::i18n::encode($key, vec![$((stringify!($name), $crate::i18n::Param::from($value))),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_encodes() {
        const BUSY: &str = msg!("backend.base.busy");
        assert_eq!(BUSY, r#"{"$msg":"backend.base.busy"}"#);
        assert!(is_msg(BUSY, "backend.base.busy"));
        let path = String::from(r"C:\moteurs « b ».exe");
        let m = msg!("backend.engine.notFound", path = &path, count = 3usize);
        let v: Value = serde_json::from_str(&m).unwrap();
        assert_eq!(v["$msg"], "backend.engine.notFound");
        assert_eq!(v["path"], path.as_str());
        assert_eq!(v["count"], 3);
        assert!(is_msg(&m, "backend.engine.notFound"));
        assert!(!is_msg("Texte libre", "backend.engine.notFound"));
        // Un message en paramètre d'un autre reste un texte JSON, décodé par l'interface.
        let outer = msg!("backend.engine.launchFailed", error = m.clone());
        let v: Value = serde_json::from_str(&outer).unwrap();
        assert_eq!(v["error"], m.as_str());
    }

    #[test]
    fn noms_des_langues() {
        assert_eq!(serde_json::from_str::<Lang>("\"fr\"").unwrap(), Lang::Fr);
        assert_eq!(serde_json::from_str::<Lang>("\"en\"").unwrap(), Lang::En);
        assert!(serde_json::from_str::<Lang>("\"de\"").is_err());
        for l in [Lang::Fr, Lang::En] {
            assert_eq!(Lang::from_u8(l.to_u8()), l);
        }
    }
}
