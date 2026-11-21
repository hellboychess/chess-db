//! String interning : chaque nom unique (joueur, tournoi, lieu) reçoit un ID 32 bits.
//! L'ID 0 est réservé aux valeurs inconnues (`""`, `"?"`).
//! La table complète vit en mémoire ; seuls les noms nouveaux sont écrits dans SQLite.

use std::collections::HashMap;

#[derive(Default)]
pub struct Interner {
    ids: HashMap<Box<str>, u32>,
    /// `names[id - 1]`
    names: Vec<Box<str>>,
    /// Nombre de noms déjà présents dans SQLite.
    persisted: usize,
}

pub fn is_unknown(name: &str) -> bool {
    name.is_empty() || name == "?" || name == "-"
}

impl Interner {
    /// Charge des noms déjà persistés. Les IDs doivent être 1..=n dans l'ordre.
    pub fn load(rows: impl IntoIterator<Item = (u32, String)>) -> Result<Interner, String> {
        let mut it = Interner::default();
        for (id, name) in rows {
            if id as usize != it.names.len() + 1 {
                return Err(format!("ID de nom non contigu : {id}"));
            }
            let name: Box<str> = name.into();
            it.ids.insert(name.clone(), id);
            it.names.push(name);
        }
        it.persisted = it.names.len();
        Ok(it)
    }

    pub fn intern(&mut self, name: &str) -> u32 {
        if is_unknown(name) {
            return 0;
        }
        if let Some(&id) = self.ids.get(name) {
            return id;
        }
        let name: Box<str> = name.into();
        self.names.push(name.clone());
        let id = self.names.len() as u32;
        self.ids.insert(name, id);
        id
    }

    /// Id de `name` s'il est connu (les valeurs inconnues n'ont pas d'id).
    pub fn id(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    pub fn name(&self, id: u32) -> &str {
        if id == 0 {
            return "?";
        }
        self.names.get(id as usize - 1).map_or("?", |s| s)
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Noms ajoutés depuis la dernière persistance : `(id, nom)`.
    pub fn pending(&self) -> impl Iterator<Item = (u32, &str)> {
        self.names[self.persisted..]
            .iter()
            .enumerate()
            .map(move |(i, n)| ((self.persisted + i + 1) as u32, &**n))
    }

    pub fn mark_persisted(&mut self) {
        self.persisted = self.names.len();
    }
}

/// Valeurs des tags supplémentaires (`tag_values`), laissées dans SQLite : ChessBase écrit
/// un tag `GameId` unique par partie, ce qui fait une valeur par partie (11,8 millions dans
/// la Mega). Seules les valeurs nouvelles, pas encore écrites, sont en mémoire, et pendant
/// une écriture en lot (import, collage) un cache des valeurs déjà vues, vidé à la fin.
#[derive(Default)]
pub struct TagValues {
    /// Plus grand id présent dans SQLite (ids contigus 1..=persisted).
    persisted: u32,
    /// Valeurs nouvelles : `pending[id - persisted - 1]`.
    pending: Vec<Box<str>>,
    pending_ids: HashMap<Box<str>, u32>,
    /// Valeurs déjà dans SQLite rencontrées pendant l'écriture en cours.
    cache: HashMap<Box<str>, u32>,
}

impl TagValues {
    /// `persisted` : plus grand id de la table `tag_values` (0 si elle est vide).
    pub fn new(persisted: u32) -> TagValues {
        TagValues { persisted, ..Default::default() }
    }

    /// Id de la valeur `name` (0 si inconnue), créé s'il n'existe pas. `lookup` cherche une
    /// valeur dans SQLite ; il n'est appelé que si la table n'est pas vide.
    pub fn intern<E>(&mut self, name: &str, lookup: impl FnOnce(&str) -> Result<Option<u32>, E>) -> Result<u32, E> {
        if is_unknown(name) {
            return Ok(0);
        }
        if let Some(&id) = self.pending_ids.get(name).or_else(|| self.cache.get(name)) {
            return Ok(id);
        }
        if self.persisted > 0
            && let Some(id) = lookup(name)?
        {
            self.cache.insert(name.into(), id);
            return Ok(id);
        }
        let name: Box<str> = name.into();
        self.pending.push(name.clone());
        let id = self.persisted + self.pending.len() as u32;
        self.pending_ids.insert(name, id);
        Ok(id)
    }

    /// Valeur nouvelle (pas encore dans SQLite) d'id `id`.
    pub fn pending_name(&self, id: u32) -> Option<&str> {
        let i = id.checked_sub(self.persisted + 1)? as usize;
        self.pending.get(i).map(|s| &**s)
    }

    /// Valeurs ajoutées depuis la dernière persistance : `(id, valeur)`.
    pub fn pending(&self) -> impl Iterator<Item = (u32, &str)> {
        self.pending.iter().enumerate().map(move |(i, n)| (self.persisted + i as u32 + 1, &**n))
    }

    /// Les valeurs nouvelles sont écrites : libère la mémoire (cache compris).
    pub fn mark_persisted(&mut self) {
        self.persisted += self.pending.len() as u32;
        self.pending = Vec::new();
        self.pending_ids = HashMap::new();
        self.cache = HashMap::new();
    }

    /// Nombre de valeurs, écrites ou non.
    pub fn len(&self) -> usize {
        self.persisted as usize + self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning() {
        let mut it = Interner::load([(1, "Carlsen".to_string())]).unwrap();
        assert_eq!(it.intern("Carlsen"), 1);
        assert_eq!(it.intern("Giri"), 2);
        assert_eq!(it.intern("Giri"), 2);
        assert_eq!(it.intern("?"), 0);
        assert_eq!(it.intern(""), 0);
        assert_eq!(it.name(2), "Giri");
        assert_eq!(it.name(0), "?");
        assert_eq!(it.pending().collect::<Vec<_>>(), [(2, "Giri")]);
        it.mark_persisted();
        assert_eq!(it.pending().count(), 0);
        assert!(Interner::load([(2, "x".to_string())]).is_err());
    }
}
