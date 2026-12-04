//! Classe l'erreur d'un appel au fournisseur pour un lot de parties : certaines erreurs touchent
//! toutes les parties suivantes (clé refusée, limite atteinte, Claude Code absent ou déconnecté) et
//! arrêtent le lot ; les autres (réponse illisible, délai dépassé) ne font sauter que la partie.

use crate::i18n::is_msg;

/// Pourquoi un lot s'arrête.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fatal {
    /// Clé refusée (401, 403) ou Claude Code déconnecté.
    Auth,
    /// Limite de requêtes ou d'usage (429, abonnement).
    RateLimit,
    /// Claude Code introuvable.
    NotInstalled,
}

impl Fatal {
    /// Code court envoyé à l'interface (`stoppedBy`).
    pub fn code(self) -> &'static str {
        match self {
            Fatal::Auth => "auth",
            Fatal::RateLimit => "rateLimit",
            Fatal::NotInstalled => "notInstalled",
        }
    }
}

/// `Some` si l'erreur doit arrêter le lot. `err` est un message `msg!` de `client` ou `claude_code`.
pub fn fatal(err: &str) -> Option<Fatal> {
    if is_msg(err, "backend.ai.auth") {
        return Some(Fatal::Auth);
    }
    if is_msg(err, "backend.ai.rateLimit") {
        return Some(Fatal::RateLimit);
    }
    if is_msg(err, "backend.ai.claudeNotInstalled") {
        return Some(Fatal::NotInstalled);
    }
    // Claude Code dit son état dans le texte de l'erreur (enveloppe ou sortie standard).
    if is_msg(err, "backend.ai.claudeError") || is_msg(err, "backend.ai.claudeExit") {
        let t = err.to_lowercase();
        if ["not logged in", "/login", "please run", "invalid api key", "authentication", "oauth"].iter().any(|w| t.contains(w)) {
            return Some(Fatal::Auth);
        }
        if ["usage limit", "limit reached", "rate limit", "rate_limit", "too many requests", "quota", "credit balance"].iter().any(|w| t.contains(w)) {
            return Some(Fatal::RateLimit);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erreurs_fatales_et_autres() {
        assert_eq!(fatal(&crate::msg!("backend.ai.auth", status = 401, detail = "x")), Some(Fatal::Auth));
        assert_eq!(fatal(&crate::msg!("backend.ai.rateLimit", detail = "x")), Some(Fatal::RateLimit));
        assert_eq!(fatal(crate::msg!("backend.ai.claudeNotInstalled")), Some(Fatal::NotInstalled));
        assert_eq!(fatal(&crate::msg!("backend.ai.claudeError", detail = "Not logged in · Please run /login")), Some(Fatal::Auth));
        assert_eq!(fatal(&crate::msg!("backend.ai.claudeError", detail = "Claude usage limit reached.")), Some(Fatal::RateLimit));
        assert_eq!(fatal(&crate::msg!("backend.ai.badReply", text = "{")), None);
        assert_eq!(fatal(crate::msg!("backend.ai.timeout")), None);
        assert_eq!(fatal(&crate::msg!("backend.ai.claudeError", detail = "max turns")), None);
    }
}
