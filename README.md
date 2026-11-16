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

await invoke('get_games', { page: 0, pageSize: 100 });   // pageSize ≤ 1000
// → { total, page, pageSize, games: [{ id, white, black, whiteElo, blackElo, event, site,
//                                      date, round, result, eco, plycount, hasError }] }

await invoke('get_game', { id: 42 });
// → { header, fen, startFen,
//     moves: [{ san: 'e4', uci: 'e2e4', fen: '<position après le coup>' }, …] }
```

## Interface

- `/viewer` — visionneuse : échiquier SVG (figurines Alpha), navigation
  ← → (coup par coup), ↑ ↓ ou Origine/Fin (début, fin), F (retourner),
  clic droit pour dessiner cercles et flèches (Maj = rouge, Alt = bleu,
  Maj+Alt = jaune). Hors de Tauri (aperçu Vite), elle affiche une partie de
  démonstration générée par `cargo run --example game_json -- <fichier.pgn>`.
- `/design` — référence du design system.

Licence des figurines : voir `src/lib/chess/pieces/LICENSES.md`
(Alpha : usage personnel non commercial uniquement).

Pendant un import, les autres commandes sont refusées avec le message
« Un import est en cours… » plutôt que de bloquer. Il n'y a pas encore de
détection des doublons : réimporter un fichier ajoute ses parties une seconde fois.
