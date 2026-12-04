//! Fournisseurs d'IA (phase 1.2) : la liste des fournisseurs de l'utilisateur
//! (`ai.json`, sans aucun secret) et leurs clés d'API, gardées dans le gestionnaire
//! d'identifiants de Windows. Une clé ne ressort jamais : l'interface sait seulement
//! si un fournisseur en a une (`has_key`).
//!
//! Les modules du client HTTP, de Claude Code et de la liste des modèles viendront
//! s'ajouter à côté de celui-ci.

pub mod claude_code;
pub mod client;
pub mod comments;
pub mod errors;
pub mod models;

pub use client::{AiReply, ModelInfo, PriceSource};

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Famille de fournisseur : API d'Anthropic, API compatible OpenAI, ou Claude Code (abonnement).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    Anthropic,
    OpenAiCompatible,
    ClaudeCode,
}

/// Un fournisseur de la liste (ce qui est écrit dans `ai.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub kind: ProviderKind,
    #[serde(default)]
    pub preset: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub active: bool,
}

/// Un fournisseur tel que l'interface le voit : sa configuration et s'il a une clé.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub config: ProviderConfig,
    pub has_key: bool,
}

/// Où sont gardées les clés, une par fournisseur.
pub trait SecretStore: Send + Sync {
    fn has(&self, id: &str) -> Result<bool, String>;
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, key: &str) -> Result<(), String>;
    /// Supprimer une clé absente n'est pas une erreur.
    fn delete(&self, id: &str) -> Result<(), String>;
}

/// Gestionnaire d'identifiants de Windows : service « chess-db », utilisateur = identifiant du fournisseur.
pub struct KeyringStore;

const SERVICE: &str = "chess-db";

impl KeyringStore {
    fn entry(id: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, id).map_err(|e| crate::msg!("backend.ai.keyStore", error = e.to_string()))
    }
}

impl SecretStore for KeyringStore {
    fn has(&self, id: &str) -> Result<bool, String> {
        Ok(self.get(id)?.is_some())
    }

    fn get(&self, id: &str) -> Result<Option<String>, String> {
        match Self::entry(id)?.get_password() {
            Ok(k) => Ok(Some(k)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(crate::msg!("backend.ai.keyStore", error = e.to_string())),
        }
    }

    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        Self::entry(id)?.set_password(key).map_err(|e| crate::msg!("backend.ai.keyStore", error = e.to_string()))
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        match Self::entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(crate::msg!("backend.ai.keyStore", error = e.to_string())),
        }
    }
}

/// Magasin en mémoire (tests : jamais le vrai gestionnaire d'identifiants).
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn has(&self, id: &str) -> Result<bool, String> {
        Ok(lock(&self.0).contains_key(id))
    }

    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(lock(&self.0).get(id).cloned())
    }

    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        lock(&self.0).insert(id.to_owned(), key.to_owned());
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        lock(&self.0).remove(id);
        Ok(())
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Les fournisseurs de l'utilisateur et le magasin de leurs clés.
pub struct Providers {
    file: PathBuf,
    list: Mutex<Vec<ProviderConfig>>,
    store: Box<dyn SecretStore>,
}

impl Providers {
    /// Lit la liste ; un fichier absent ou illisible donne une liste vide.
    pub fn load(file: PathBuf, store: Box<dyn SecretStore>) -> Self {
        let list = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, list: Mutex::new(list), store }
    }

    fn view(&self, config: ProviderConfig) -> ProviderView {
        // Un magasin illisible se traduit par « pas de clé » : la liste reste affichable.
        let has_key = self.store.has(&config.id).unwrap_or(false);
        ProviderView { config, has_key }
    }

    pub fn list(&self) -> Vec<ProviderView> {
        let list = lock(&self.list).clone();
        list.into_iter().map(|c| self.view(c)).collect()
    }

    /// Le fournisseur `id` de la liste.
    pub fn get(&self, id: &str) -> Option<ProviderConfig> {
        lock(&self.list).iter().find(|p| p.id == id).cloned()
    }

    /// Remplace la liste : identifiants attribués aux nouveaux, un seul fournisseur actif
    /// (le dernier marqué), clés des fournisseurs retirés supprimées.
    pub fn save(&self, mut providers: Vec<ProviderConfig>) -> Result<Vec<ProviderView>, String> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros())
            .unwrap_or_default();
        let mut taken: std::collections::HashSet<String> =
            providers.iter().filter(|p| !p.id.is_empty()).map(|p| p.id.clone()).collect();
        for p in providers.iter_mut() {
            p.name = p.name.trim().to_owned();
            if p.id.is_empty() {
                loop {
                    let id = format!("p-{stamp:x}-{}", NEXT_ID.fetch_add(1, Ordering::Relaxed));
                    if taken.insert(id.clone()) {
                        p.id = id;
                        break;
                    }
                }
            }
        }
        if let Some(last) = providers.iter().rposition(|p| p.active) {
            for (i, p) in providers.iter_mut().enumerate() {
                p.active = i == last;
            }
        }
        let json = serde_json::to_vec_pretty(&providers).map_err(|e| crate::msg!("backend.ai.saveFailed", error = e.to_string()))?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| crate::msg!("backend.ai.saveFailed", error = e.to_string()))?;
        }
        std::fs::write(&self.file, json).map_err(|e| crate::msg!("backend.ai.saveFailed", error = e.to_string()))?;
        let old = std::mem::replace(&mut *lock(&self.list), providers.clone());
        for gone in old.iter().filter(|o| !providers.iter().any(|p| p.id == o.id)) {
            self.store.delete(&gone.id)?;
        }
        Ok(providers.into_iter().map(|c| self.view(c)).collect())
    }

    /// Enregistre la clé du fournisseur `id`.
    pub fn set_key(&self, id: &str, key: &str) -> Result<(), String> {
        if self.get(id).is_none() {
            return Err(crate::msg!("backend.ai.unknown").into());
        }
        let key = key.trim();
        if key.is_empty() {
            return Err(crate::msg!("backend.ai.emptyKey").into());
        }
        self.store.set(id, key)
    }

    pub fn delete_key(&self, id: &str) -> Result<(), String> {
        self.store.delete(id)
    }

    /// La clé du fournisseur `id`, pour le client HTTP seulement (jamais renvoyée à l'interface).
    pub fn key(&self, id: &str) -> Result<Option<String>, String> {
        self.store.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(id: &str, active: bool) -> ProviderConfig {
        ProviderConfig {
            id: id.to_owned(),
            name: format!("Fournisseur {id}"),
            kind: ProviderKind::OpenAiCompatible,
            preset: String::new(),
            base_url: "https://exemple.test/v1".to_owned(),
            model: Some("m".to_owned()),
            active,
        }
    }

    fn providers(dir: &tempfile::TempDir) -> Providers {
        Providers::load(dir.path().join("ai.json"), Box::new(MemoryStore::default()))
    }

    #[test]
    fn aller_retour_du_fichier() {
        let dir = tempfile::tempdir().unwrap();
        let p = providers(&dir);
        let saved = p.save(vec![cfg("a", true), cfg("b", false)]).unwrap();
        assert_eq!(saved.len(), 2);
        let again = Providers::load(dir.path().join("ai.json"), Box::new(MemoryStore::default()));
        let list = again.list();
        assert_eq!(list.iter().map(|v| v.config.clone()).collect::<Vec<_>>(), saved.iter().map(|v| v.config.clone()).collect::<Vec<_>>());
        assert_eq!(list[0].config.model.as_deref(), Some("m"));
    }

    #[test]
    fn identifiants_attribues_et_uniques() {
        let dir = tempfile::tempdir().unwrap();
        let p = providers(&dir);
        let saved = p.save(vec![cfg("", false), cfg("", false), cfg("x", false)]).unwrap();
        let ids: std::collections::HashSet<_> = saved.iter().map(|v| v.config.id.clone()).collect();
        assert_eq!(ids.len(), 3);
        assert!(saved.iter().all(|v| !v.config.id.is_empty()));
        assert!(ids.contains("x"));
    }

    #[test]
    fn un_seul_actif_le_dernier() {
        let dir = tempfile::tempdir().unwrap();
        let p = providers(&dir);
        let saved = p.save(vec![cfg("a", true), cfg("b", true), cfg("c", false)]).unwrap();
        let actifs: Vec<_> = saved.iter().filter(|v| v.config.active).map(|v| v.config.id.as_str()).collect();
        assert_eq!(actifs, ["b"]);
    }

    #[test]
    fn fichier_absent_ou_corrompu_donne_liste_vide() {
        let dir = tempfile::tempdir().unwrap();
        assert!(providers(&dir).list().is_empty());
        std::fs::write(dir.path().join("ai.json"), b"{ pas du json").unwrap();
        assert!(providers(&dir).list().is_empty());
    }

    #[test]
    fn cle_enregistree_testee_supprimee() {
        let dir = tempfile::tempdir().unwrap();
        let p = providers(&dir);
        p.save(vec![cfg("a", false)]).unwrap();
        assert!(!p.list()[0].has_key);
        p.set_key("a", "sk-secret").unwrap();
        assert!(p.list()[0].has_key);
        assert_eq!(p.key("a").unwrap().as_deref(), Some("sk-secret"));
        p.delete_key("a").unwrap();
        assert!(!p.list()[0].has_key);
        p.delete_key("a").unwrap();
        assert!(crate::i18n::is_msg(&p.set_key("zz", "k").unwrap_err(), "backend.ai.unknown"));
        assert!(crate::i18n::is_msg(&p.set_key("a", "  ").unwrap_err(), "backend.ai.emptyKey"));
    }

    #[test]
    fn retirer_un_fournisseur_retire_sa_cle() {
        let dir = tempfile::tempdir().unwrap();
        let p = providers(&dir);
        p.save(vec![cfg("a", false), cfg("b", false)]).unwrap();
        p.set_key("a", "ka").unwrap();
        p.set_key("b", "kb").unwrap();
        p.save(vec![cfg("b", false)]).unwrap();
        assert_eq!(p.key("a").unwrap(), None);
        assert_eq!(p.key("b").unwrap().as_deref(), Some("kb"));
    }
}
