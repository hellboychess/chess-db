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
