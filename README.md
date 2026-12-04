# Chess DB

*English · [Français](README.fr.md)*

Chess game database for Windows — Rust + Tauri 2 + Svelte 5.

## Download

The Windows installer (64-bit) is in the
[Releases](https://github.com/hellboychess/chess-db/releases/latest). The program is not signed:
if Windows SmartScreen shows "Windows protected your PC", click **More info** and then **Run anyway**.
The interface follows the Windows display language (English, French or Turkish; English for any other
language) and can be changed in Settings.

To update, close Chess DB and run the new installer: your databases and settings are kept.

What's new and the feature list are written in French ([CHANGELOG.md](CHANGELOG.md),
[FONCTIONNALITES.md](FONCTIONNALITES.md)) and Turkish ([CHANGELOG.tr.md](CHANGELOG.tr.md),
[FONCTIONNALITES.tr.md](FONCTIONNALITES.tr.md)).

## Running from source

```bash
npm install
npm run tauri dev                # debug
npm run tauri dev -- --release   # optimised build
```

In development mode, dependencies are compiled with optimisations
(`[profile.dev]` in `Cargo.toml`): importing is as fast as in release.
`target/debug/chess-db.exe` shows the interface served by Vite (`npm run dev`,
port 1420); for a standalone executable and the installer: `npm run tauri build`.

The default database lives in `%APPDATA%\com.chessdb.app\databases\default`.
The `CHESS_DB_DIR` environment variable selects another one (tests).

## Backend (`src-tauri/src`)

- `parser/` — streaming PGN reader (`pgn-reader`), move validation (`shakmaty`),
  1 byte per ply encoding (255 = null move `--`); variations, comments and NAGs
  kept in an annotation stream (`annot.rs`); PGN writer (`write.rs`).
- `storage/` — format 2: `index.bin` (48 bytes per game), `games.bin` (main line),
  `extras.bin` (extra tags + annotations), `meta.sqlite` (names, tag values, FEN).
  A format 1 database is set aside at startup (`…-format-1`): it has to be re-imported.
- `commands.rs` — Tauri commands.
- `ai/` — AI providers (`src-tauri/src/ai/{mod,client,claude_code,models}.rs`): `mod.rs` keeps the provider
  list in `ai.json` (data folder, no key at all) and the keys in the Windows Credential Manager
  (`KeyringStore`, `keyring` crate 3.6, service `chess-db`, user = provider id);
  `client.rs`: Anthropic / OpenAI-compatible HTTP client, model list, Test button; `models.rs`: price table
  (`data/ai/prices.json`); `claude_code.rs`: runs the user's Claude Code CLI (`claude -p`, subscription,
  no API key, prompt through standard input).
- `print/` — book printing (`src-tauri/src/print/`): the neutral book (`book.rs`), diagram selection
  (`diagrams.rs`), SVG diagrams with Merida pieces (`board_svg.rs`), fonts (`fonts.rs`), then two
  renderers: HTML (`html.rs`, EB Garamond, two columns) turned into PDF by WebView2's `PrintToPdf` in a
  hidden window (`pdf.rs`, Windows only), and Word (`docx.rs`, hand-written OOXML, diagrams as PNG through
  `resvg`). The format follows the extension chosen when saving (`.docx` or PDF).
  There is no PDF engine for Linux yet: outside Windows, PDF printing answers "not available";
  Word works everywhere.

```bash
cd src-tauri
cargo test --lib
cargo run --release --example import_bench -- ../testdata/twic_10k.pgn ../testdata/db10k
cargo run --release --example roundtrip -- <file.pgn> <database_folder>   # PGN → database → PGN
```

## Calling commands from the JS console

In the app window: right click → **Inspect** → Console tab.

```js
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

await invoke('get_database_info');
// → { path, games, players, events }

const stop = await listen('import-progress', (e) => console.log(e.payload));
// payload: { games, gamesWithErrors, bytesRead, totalBytes, elapsedMs }
await invoke('import_pgn', { path: 'C:\\path\\to\\file.pgn' });
// → { games, plies, gamesWithErrors, errorSamples, newPlayers, newEvents, newSites, bytesRead, elapsedMs, fatal }
stop();

await invoke('get_games', {
  query: { player: 'carlsen', event: 'tata', sort: 'date', descending: true },
  offset: 0, limit: 200,                                  // limit ≤ 1000
});
// query (optional): player (White or Black), white, black, event — substrings,
//   case and accent insensitive; sort: id | white | black | whiteElo | blackElo | result
//   | event | date | eco | plycount; descending.
// → { total, offset, games: [{ id, white, black, whiteElo, blackElo, event, site,
//                              date, round, result, eco, plycount, hasError }] }
// The filtered and sorted list is cached: further slices only cost reading the headers.

await invoke('get_game', { id: 42 });
// → { header, fen, startFen, tags: [['Annotator', '…'], …],
//     nodes: [{ parent, children, san, uci, fen, number, white,
//               nags?, commentsBefore?, commentsAfter? }, …] }
// nodes[0] = starting position; children[0] = the line's continuation, the others = variations.
```

## Interface

- **Import a PGN** (main screen): file choice, progress (games read, speed, time left),
  then a summary (new players and events, games containing an illegal move). Games are
  added to the current database.
- `/` — game list: virtualised scrolling (only visible rows are in the DOM, loaded in
  blocks of 200), sorting by clicking the headers, White / Black / Event filters and
  player search, ↑ ↓ Page Up Page Down Home End.
  Enter or double click opens the game over the list (board + notation), which keeps
  its filters, sort order and position. In the game: Page Up / Page Down for the
  previous / next game of the list, Esc or Backspace to go back.
- `/viewer?id=N` — the same view on its own: SVG board, full notation (indented
  variations, comments, NAGs as symbols, `[%cal]` `[%csl]` arrows and circles from the
  comments drawn on the board). Navigation: ← → move by move, ↑ / Home start,
  ↓ / End end of the line, Shift+↑ / Shift+↓ previous or next variation at the same move,
  click on a move, mouse wheel over the board, F to flip; right click to draw
  (Shift = red, Alt = blue, Shift+Alt = yellow). Alpha or Merida pieces.
- `/design` — design system reference.

Outside Tauri (Vite preview), `src/lib/api.ts` answers with a fake database of
300,000 games (`src/lib/mock/database.ts`); its moves are those of the demo game
generated by `cargo run --example game_json -- <file.pgn>`.

Piece set licences: see `src/lib/chess/pieces/LICENSES.md`
(Alpha: personal, non-commercial use only).

## Performance (format 2, optimised build)

| Measure | 500,000 TWIC games | 131,216 annotated games (VCS) |
|---|---|---|
| Import | 13.0 s (2.3 M games/min) | 8.3 s (0.95 M games/min) |
| Database size / PGN size | 18.2 % | 55.0 % (comments: 142 MB) |
| Reopening the database | 17 ms | 44 ms |
| Opening a game (`get_game`, move tree) | 0.13 ms | 0.26 ms on average |
| List sorted by date / by White | 14 ms / 79 ms | 4 ms / 63 ms |
| Player filter, with Elo sort | 2.1 ms / 3.7 ms | 1.3 ms / 1.9 ms |
| PGN → database → PGN round trip | no difference | no difference |

`import_bench` and `roundtrip` reproduce these measurements. The 6 anomalies in TWIC
are moves rejected in the file itself (impossible castling).

During an import, other commands are refused with the message
"An import is in progress…" rather than blocking. There is no duplicate detection
on import yet: importing a file again adds its games a second time.
