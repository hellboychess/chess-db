# Chess DB

*[English](README.md) · Français*

Base de parties d'échecs pour Windows — Rust + Tauri 2 + Svelte 5.

## Télécharger

Le programme d'installation Windows (64 bits) est dans les
[Releases](https://github.com/hellboychess/chess-db/releases/latest). Le programme n'est pas signé :
si Windows SmartScreen affiche « Windows a protégé votre ordinateur », cliquez sur
**Informations complémentaires** puis **Exécuter quand même**. L'interface s'affiche dans la langue de
Windows (français, anglais ou turc ; anglais pour les autres langues) et se change dans les Paramètres.

Nouveautés : [CHANGELOG.md](CHANGELOG.md) · Fonctionnalités : [FONCTIONNALITES.md](FONCTIONNALITES.md)
(aussi en anglais et en turc).

## Lancer

```bash
npm install
npm run tauri dev            # debug
npm run tauri dev -- --release   # version optimisée
```

En mode développement, les dépendances sont compilées optimisées
(`[profile.dev]` dans `Cargo.toml`) : l'import y est aussi rapide qu'en release.
`target/debug/chess-db.exe` affiche l'interface servie par Vite (`npm run dev`,
port 1420) ; pour un exécutable autonome : `npm run tauri build`.

La base par défaut est dans `%APPDATA%\com.chessdb.app\databases\default`.
La variable d'environnement `CHESS_DB_DIR` permet d'en utiliser une autre (tests).

## Backend (`src-tauri/src`)

- `parser/` — lecture PGN en streaming (`pgn-reader`), validation des coups (`shakmaty`),
  encodage 1 octet/demi-coup (255 = coup nul `--`) ; variantes, commentaires et NAG
  conservés dans un flux d'annotations (`annot.rs`) ; réécriture PGN (`write.rs`).
- `storage/` — format 2 : `index.bin` (48 octets/partie), `games.bin` (ligne principale),
  `extras.bin` (tags supplémentaires + annotations), `meta.sqlite` (noms, valeurs de tags, FEN).
  Une base au format 1 est mise de côté au démarrage (`…-format-1`) : il faut réimporter.
- `commands.rs` — commandes Tauri.
- `ai/` — fournisseurs d'IA (`src-tauri/src/ai/{mod,client,claude_code,models}.rs`) : `mod.rs` garde la liste des
  fournisseurs dans `ai.json` (dossier de données, sans aucune clé) et les clés dans le gestionnaire d'identifiants de
  Windows (`KeyringStore`, crate `keyring` 3.6, service `chess-db`, utilisateur = identifiant du fournisseur) ;
  `client.rs` : client HTTP Anthropic / compatible OpenAI, liste des modèles, bouton Tester ; `models.rs` : table des
  prix (`data/ai/prices.json`) ; `claude_code.rs` : lance la CLI Claude Code de l'utilisateur (`claude -p`, abonnement,
  sans clé d'API, consigne par l'entrée standard).
- `print/` — impression en livre (`src-tauri/src/print/`) : le livre neutre (`book.rs`), le choix des
  diagrammes (`diagrams.rs`), les diagrammes SVG des pièces Merida (`board_svg.rs`), les polices
  (`fonts.rs`), puis deux rendus : HTML (`html.rs`, EB Garamond, deux colonnes) converti en PDF par
  `PrintToPdf` de WebView2 dans une fenêtre cachée (`pdf.rs`, Windows seulement), et Word (`docx.rs`, OOXML écrit à la main,
  diagrammes en PNG via `resvg`). Le format suit l'extension choisie à l'enregistrement (`.docx` ou PDF).
  Le moteur PDF pour Linux reste à faire : ailleurs que sous Windows, l'impression PDF répond
  « pas disponible » ; Word fonctionne partout.

```bash
cd src-tauri
cargo test --lib
cargo run --release --example import_bench -- ../testdata/twic_10k.pgn ../testdata/db10k
cargo run --release --example roundtrip -- <fichier.pgn> <dossier_base>   # PGN → base → PGN
```

## Tester les commandes depuis la console JS

Dans la fenêtre de l'app : clic droit → **Inspecter** → onglet Console.

```js
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

await invoke('get_database_info');
// → { path, games, players, events }

const stop = await listen('import-progress', (e) => console.log(e.payload));
// payload : { games, gamesWithErrors, bytesRead, totalBytes, elapsedMs }
await invoke('import_pgn', { path: 'C:\\chemin\\vers\\fichier.pgn' });
// → { games, plies, gamesWithErrors, errorSamples, newPlayers, newEvents, newSites, bytesRead, elapsedMs, fatal }
stop();

await invoke('get_games', {
  query: { player: 'carlsen', event: 'tata', sort: 'date', descending: true },
  offset: 0, limit: 200,                                  // limit ≤ 1000
});
// query (facultatif) : player (Blancs ou Noirs), white, black, event — sous-chaînes
//   sans casse ni accents ; sort : id | white | black | whiteElo | blackElo | result
//   | event | date | eco | plycount ; descending.
// → { total, offset, games: [{ id, white, black, whiteElo, blackElo, event, site,
//                              date, round, result, eco, plycount, hasError }] }
// La liste filtrée et triée est gardée en cache : les tranches suivantes ne coûtent
// que la lecture des en-têtes.

await invoke('get_game', { id: 42 });
// → { header, fen, startFen, tags: [['Annotator', '…'], …],
//     nodes: [{ parent, children, san, uci, fen, number, white,
//               nags?, commentsBefore?, commentsAfter? }, …] }
// nodes[0] = position de départ ; children[0] = suite de la ligne, les autres = variantes.
```

## Interface

- **Importer un PGN** (écran principal) : choix du fichier, progression (parties
  lues, vitesse, temps restant), puis bilan (nouveaux joueurs et tournois,
  parties contenant un coup illégal). Les parties s'ajoutent à la base courante.
- `/` — liste des parties : défilement virtualisé (seules les lignes visibles sont
  dans le DOM, chargement par blocs de 200), tri au clic sur les en-têtes, filtres
  Blancs / Noirs / Tournoi et recherche de joueur, ↑ ↓ Page↑ Page↓ Origine Fin.
  Entrée ou double-clic ouvre la partie par-dessus la liste (échiquier + notation),
  qui garde ses filtres, son tri et sa position. Dans la partie : Page↑ Page↓ pour
  la partie précédente / suivante de la liste, Échap ou retour arrière pour revenir.
- `/viewer?id=N` — la même vue, seule : échiquier SVG, notation complète
  (variantes en retrait, commentaires, NAG en symboles, flèches et cercles `[%cal]`
  `[%csl]` des commentaires sur l'échiquier). Navigation : ← → coup par coup,
  ↑ / Origine début, ↓ / Fin fin de la ligne, Maj+↑ / Maj+↓ variante précédente ou
  suivante au même coup, clic sur un coup, molette sur l'échiquier, F retourner ;
  clic droit pour dessiner
  (Maj = rouge, Alt = bleu, Maj+Alt = jaune). Figurines Alpha ou Merida.
- `/design` — référence du design system.

Hors de Tauri (aperçu Vite), `src/lib/api.ts` répond avec une base fictive de
300 000 parties (`src/lib/mock/database.ts`) ; les coups sont ceux de la partie de
démonstration générée par `cargo run --example game_json -- <fichier.pgn>`.

Licence des figurines : voir `src/lib/chess/pieces/LICENSES.md`
(Alpha : usage personnel non commercial uniquement).

## Performances (format 2, version optimisée)

| Mesure | 500 000 parties TWIC | 131 216 parties annotées (VCS) |
|---|---|---|
| Import | 13,0 s (2,3 M parties/min) | 8,3 s (0,95 M parties/min) |
| Taille de la base / taille du PGN | 18,2 % | 55,0 % (commentaires : 142 Mo) |
| Réouverture de la base | 17 ms | 44 ms |
| Ouverture d'une partie (`get_game`, arbre des coups) | 0,13 ms | 0,26 ms en moyenne |
| Liste triée par date / par Blancs | 14 ms / 79 ms | 4 ms / 63 ms |
| Filtre joueur, avec tri Elo | 2,1 ms / 3,7 ms | 1,3 ms / 1,9 ms |
| Aller-retour PGN → base → PGN | aucun écart | aucun écart |

`import_bench` et `roundtrip` reproduisent ces mesures. Les 6 anomalies du TWIC
sont des coups refusés dans le fichier lui-même (roques impossibles).

Pendant un import, les autres commandes sont refusées avec le message
« Un import est en cours… » plutôt que de bloquer. Il n'y a pas encore de
détection des doublons : réimporter un fichier ajoute ses parties une seconde fois.
