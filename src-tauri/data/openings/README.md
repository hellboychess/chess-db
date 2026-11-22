# Données d'ouvertures

- `lichess.tsv` : noms d'ouvertures (code ECO, nom anglais, coups), fichiers `a.tsv` à `e.tsv`
  du dépôt [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings),
  domaine public (CC0 1.0), téléchargés le 17 novembre 2026 et mis bout à bout.
  C'est la seule classification utilisée : l'ouverture d'une partie est la dernière
  position de sa ligne principale qui figure dans ce fichier.
- `lichess_<langue>.tsv` : traductions des noms lichess (« nom anglais », tabulation,
  « nom traduit », une ligne d'en-tête). Un nom absent ou une traduction vide reste en
  anglais. Aujourd'hui : `lichess_fr.tsv`. Chaque fichier est déclaré dans la constante
  `TRANSLATIONS` de `src/storage/openings.rs`.
- `nomenclature.py` : `export` écrit un fichier CSV (ouvrable dans Excel) des 3 177 noms
  lichess distincts, avec une colonne « Traduction » ; `import` reporte les traductions
  dans `lichess_fr.tsv`. Nécessite python-chess.

L'anglais n'a pas de fichier : ce sont les noms lichess d'origine. Le Rust envoie toujours
le nom anglais ; l'interface reçoit la table d'une langue par la commande
`get_opening_names` et traduit à l'affichage.

Les fichiers TSV sont intégrés au programme à la compilation (`src/storage/openings.rs`).
Les numéros d'ouvertures enregistrés dans les bases (`openings.bin`) ne dépendent que des
coups de `lichess.tsv` : changer un nom ou une traduction ne demande pas de reconstruire
l'index des positions.
