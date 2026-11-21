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

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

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

#[cfg(test)]
mod tests {
    use super::*;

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
