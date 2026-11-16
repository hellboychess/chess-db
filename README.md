# Chess DB

Base de parties d'échecs — Rust + Tauri 2 + Svelte 5.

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
  encodage 1 octet/demi-coup.
- `storage/` — `index.bin` (40 octets/partie), `games.bin` (coups), `meta.sqlite` (noms, FEN).
- `commands.rs` — commandes Tauri.

```bash
cd src-tauri
cargo test --lib
cargo run --release --example import_bench -- ../testdata/twic_10k.pgn ../testdata/db10k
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
// → { header, fen, startFen,
//     moves: [{ san: 'e4', uci: 'e2e4', fen: '<position après le coup>' }, …] }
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
- `/viewer?id=N` — la même vue, seule : échiquier SVG (figurines Alpha), navigation
  ← → (coup par coup), ↑ ↓ ou Origine/Fin (début, fin), F (retourner),
  clic droit pour dessiner cercles et flèches (Maj = rouge, Alt = bleu,
  Maj+Alt = jaune). Figurines Alpha ou Merida (choix mémorisé).
- `/design` — référence du design system.

Hors de Tauri (aperçu Vite), `src/lib/api.ts` répond avec une base fictive de
300 000 parties (`src/lib/mock/database.ts`) ; les coups sont ceux de la partie de
démonstration générée par `cargo run --example game_json -- <fichier.pgn>`.

Licence des figurines : voir `src/lib/chess/pieces/LICENSES.md`
(Alpha : usage personnel non commercial uniquement).

## Performances (base de 500 000 parties TWIC, version optimisée)

| Mesure | Résultat |
|---|---|
| Import | 10,5 s (2,85 M parties/min), base = 14,7 % du PGN |
| Réouverture de la base | 10 ms |
| Ouverture d'une partie (`get_game`) | 0,12 ms |
| Page de 500 en-têtes | 0,3 ms |
| Liste triée par date / par Blancs | 13,5 ms / 75 ms |
| Filtre joueur (1 225 parties), avec tri Elo | 1,9 ms / 3,3 ms |

`cargo run --release --example import_bench -- <fichier.pgn> <dossier>` reproduit
ces mesures. Les 23 anomalies sur 500 000 parties sont des coups nuls (`--`),
pas encore pris en charge.

Pendant un import, les autres commandes sont refusées avec le message
« Un import est en cours… » plutôt que de bloquer. Il n'y a pas encore de
détection des doublons : réimporter un fichier ajoute ses parties une seconde fois.
