# Chess DB

Base de parties d'échecs — Rust + Tauri 2 + Svelte 5.

## Lancer

```bash
npm install
npm run tauri dev            # debug
npm run tauri dev -- --release   # timings représentatifs
```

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

- `/` — liste des parties : défilement virtualisé (seules les lignes visibles sont
  dans le DOM, chargement par blocs de 200), tri au clic sur les en-têtes, filtres
  Blancs / Noirs / Tournoi et recherche de joueur, ↑ ↓ Page↑ Page↓ Origine Fin.
  Entrée ou double-clic ouvre la partie par-dessus la liste (échiquier + notation),
  qui garde ses filtres, son tri et sa position. Dans la partie : Page↑ Page↓ pour
  la partie précédente / suivante de la liste, Échap ou retour arrière pour revenir.
- `/viewer?id=N` — la même vue, seule : échiquier SVG (figurines Alpha), navigation
  ← → (coup par coup), ↑ ↓ ou Origine/Fin (début, fin), F (retourner),
  clic droit pour dessiner cercles et flèches (Maj = rouge, Alt = bleu,
  Maj+Alt = jaune).
- `/design` — référence du design system.

Hors de Tauri (aperçu Vite), `src/lib/api.ts` répond avec une base fictive de
300 000 parties (`src/lib/mock/database.ts`) ; les coups sont ceux de la partie de
démonstration générée par `cargo run --example game_json -- <fichier.pgn>`.

Licence des figurines : voir `src/lib/chess/pieces/LICENSES.md`
(Alpha : usage personnel non commercial uniquement).

Pendant un import, les autres commandes sont refusées avec le message
« Un import est en cours… » plutôt que de bloquer. Il n'y a pas encore de
détection des doublons : réimporter un fichier ajoute ses parties une seconde fois.
