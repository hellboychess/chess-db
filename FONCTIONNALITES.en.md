# Chess DB: features

*English · [Français](FONCTIONNALITES.md) · [Türkçe](FONCTIONNALITES.tr.md)*

Chess DB is a chess game database program for Windows. It stores millions of games,
finds them in an instant and helps you study them with an engine. It takes after
ChessBase for managing databases and after lichess for showing and analysing games.

The program has three kinds of windows: **Home** (the list of your databases), one
**Database** window per open database (the list of its games), and one **Game** window
per open game. Each window has its menus, a toolbar and a status bar; the **Window**
menu (or Ctrl+Tab) switches between them. **F1** shows the window's keyboard shortcuts.

## Installation and languages

- Windows installer, in French, English and Turkish.
- Interface in **French, English or Turkish**, chosen in Settings; by default, the
  Windows language. The change is immediate.
- **Opening names** in a separately chosen language (for example a French interface
  with English openings).
- **Dark** or **light** theme.

## Home: your databases

- **My databases**: the folder where the program keeps your databases (can be changed),
  plus databases **added** from other folders and **recent** databases.
- Create a database, add an existing one, rename it, remove it from the list or delete it
  (Windows Recycle Bin).
- **Reference database**: a database (for example a large master database) used for the
  opening tree and the reference games of each position. It is marked with a star.
- **Backup copy** of a database and **restore**.
- Filter of the database list (Ctrl+F).
- **Open a PGN file…** directly: a database named after the file is created and opened.
  In Settings, **Associate .pgn files with Chess DB** to open them with a double-click.
- **New game** button to play from the starting position.

## Bringing games in

- **PGN file import**, even very large ones (several million games), with comments,
  variations and annotation signs. Unreadable games are reported.
- **Import from the Internet**, into an existing database or a new one:
  - **The Week in Chess**: every issue since 2012, only the latest, from an issue number
    or a date, or the new issues since the last import;
  - **games of a Lichess or Chess.com player**: player card (title, games and rating per
    time control), then all their games, those since a date or the new ones since the
    last import; choice of time controls, rated games only, clock times kept or not;
    games already present are left out.
- **Paste** into a database games copied from another database, or PGN text copied from
  elsewhere (a website, ChessBase…).

## Database window: the game list

- Fast list even with millions of games: number, White, Elo, Black, Elo, result,
  tournament, date, opening and ECO code, number of moves, VCS column (game with
  variations, comments, symbols).
- Sorting on every column; filters under the headers; compact or airy display.
- **Time control** of each game (blitz, rapid, classical): rapid and blitz rows are
  coloured, with a legend at the bottom of the list.
- **Preview** on the right: small board and moves of the selected game (mouse wheel or
  arrows to step through).
- **Players** tab: each player with their number of games, highest Elo and years of
  activity; their card gives their score tournament by tournament; Enter shows their
  games.
- **Tournaments** tab: each tournament by edition, with its site and number of games
  (tournaments spanning two years, such as the Rilton Cup, are recognised).
- **Player report**: a web page with their score, time controls, favourite openings,
  most frequent opponents and strongest opposition, with each colour; its links open
  the games in Chess DB.

## Searching

- **Quick player search** in the toolbar (Ctrl+F), with both colours.
- **Multi-criteria search** (F3): players (either colour or not), tournament, site,
  result, dates, Elo (of both players, of one, or average), ECO codes, number of moves,
  time controls, position; **inverted** search (the games that do not match); recent
  searches kept.
- **Position search**: the games that go through the preview's position, transpositions
  included, or through a position set up by hand (Ctrl+E), with the score of the games
  found.
- **Find duplicates**: duplicate games are marked for deletion, the annotated version is
  kept.

## Working on several games

- **Multiple selection** (Shift, Ctrl, Ctrl+A).
- **Copy / paste** between databases; copying also puts the games as PGN on the Windows
  clipboard.
- **Copy to a database**: a selection, or all the games with a position, to an existing
  or new database.
- **Export as PGN** a game, a selection, the filtered list or the whole database.
- **Delete** games: they are struck through and can be restored until the database is
  compacted; option to hide them.
- **Clipboard database**: with a right-click, all the games of a tournament or a player
  gathered in a temporary database, which can then be saved as a database.
- **Database maintenance**: position index, check, compacting (removes deleted games for
  good).

## Game window

**Board**
- Play with the mouse: click then click, drag, or click the target square when only one
  piece can go there; a piece that has only one legal move plays it with a click.
- **Heumas**, ChessBase's assisted move entry: a click on a piece plays its best move, a
  click on a square plays the best move to that square; right-click then click the same
  place again: the next move in the ranking. Adjustable search depth.
- **Assisted analysis**: while holding a piece, its target squares turn from green (best
  move) to red (bad).
- A move that is not in the game creates a **variation**.
- **Arrows and circles** (right-click), kept in the game.
- Move sign (!!, !, !?, ?!, ?, ??) shown on the board, in colour as on lichess.
- Players and Elo above and below the board; result in colour.
- Board can be flipped; choice of piece sets and square colours; adjustable piece speed;
  move and capture sounds (or your own sounds).
- **Position setup** (placing the pieces).

**Notation**
- In **columns** or **inline**; main line in bold, variations in brackets,
  sub-variations in italics.
- Variations, comments before and after the move, move and evaluation signs (including
  ChessBase signs).
- ChessBase-style context menu: signs, comment, promote or delete a variation, delete the
  rest of the line, clear everything.
- Collapsible variations (triangle at the start of each variation).
- Moves quoted in comments (`Nc5+`, `5...Be7`) are shown with figurines.
- **Annotation sign bar** to annotate with one click.
- Keyboard navigation: arrows, Home, End, neighbouring variation (Shift+↑ / Shift+↓);
  variation menu when moving forward.

**Saving**
- **Save** (Ctrl+S) to its database, **Save as** to another or a new database, game
  **header** (Ctrl+H), **new game**.
- Prompt before closing a modified game.
- Copy the game as PGN (Ctrl+C); open a game copied from a website or ChessBase (Ctrl+V).

**Zones around the board**
- **Engine**, **Opening tree**, **Reference** (games with the same position in the
  reference database, best or most recent) and **Notation**: each zone can be moved to
  the left, the right or the bottom, grouped in tabs, resized or closed.
- **Opening tree**: moves played in the position, number of games, score, average Elo,
  notable players.
- **Reference** zone: **Copy the game as a variation in the current game**; the variation
  ends with the cited game's header.
- Name of the **opening** (lichess classification) at the top of the notation.

## Print to PDF or Word

- **Game window**: **File › Print…** creates a document of the game as it is on screen
  (unsaved changes included), saves it where you choose and opens it.
- **Database window**: select games, then **File › Print the N games…** or **right-click on
  a row › Print the N games…**. A dialog asks for the **title** (required, the database
  name by default) and an optional **subtitle**; the title is centred at the top of the
  first page, then the games follow in two columns, separated by a rule.
- **PDF or Word**: the format is chosen in the save dialog, by file type (**PDF documents**
  or **Word documents**, .docx). The Word file is editable; the EB Garamond font is
  embedded in it, so it looks the same on any computer. The PDF is produced by the Windows
  display engine (WebView2), without a print dialog.
- **Book layout**: A4, text in two columns, comments in EB Garamond, moves and headers in
  Franklin Print, figurines in the notation and the comments, same layout in PDF and Word.
  Header of each game: players' full names with their Elo, then tournament, site and date,
  and the opening name in italics.
- **Layout of the games** (Settings › Printing): one after another, or one game per page.
- The AI summary is printed as a bulleted list, each point on its own line.
- **Diagrams**: only after the moves you have marked (see below). The program adds none of
  its own, even for a game analysed by the engine.
- **"Diagram" marker**: to force a diagram after a main-line move, the **Diagram** button
  of the annotation sign bar, or **right-click on the move › Diagram**. A small board icon
  appears in the notation; the marker is kept in the game (`[#]` in the comment after the
  move).
- **Diagram size**: **Settings › Printing › Diagram size**: fit to the column (default), a
  percentage of the column, or a fixed width in cm or px. A fixed width larger than the
  column is brought back to the column width (8.05 cm).
- **Figurines**: **Settings › Printing › Font of figurines and signs**: automatic (the
  **FigurineCB** font if it is installed and its licence allows embedding, otherwise the
  font supplied with the program), Unicode, or an installed FigurineCB font of your choice.

## Engines and analysis

- **UCI engines** (Stockfish, Lc0…): several engines, options adjustable and explained for
  beginners.
- **Live analysis**: 1 to 8 lines, depth and speed, **evaluation bar**, best-move arrow; an
  engine line is added as a variation with a double-click.
- **Threat** (x key): the opponent's best move if they could move again.
- **Whole-game analysis**, lichess style: evaluation chart under the board, inaccuracies,
  mistakes and blunders of each player, accuracy; the best move is added as a variation
  with a comment. The analysis is saved in the database and shown again without running
  the engine.
- The engine's signs, comments and lines are **added automatically** to the game when the
  analysis finishes (then save with Ctrl+S).
- Analysis of a **selection** or a **whole database**, with the estimated duration before
  starting; each game is annotated and saved in the database, including games that had
  already been analysed.
- An engine's **memory (Hash)** is capped at half of the computer's memory: a value that is
  too large is brought down to that cap at start-up (the engines window says so), instead
  of preventing the engine from starting.
- If an engine stops on an error, its message is shown in the engine panel ("stopped on an
  error: …").
- **Fast**, **Balanced** and **Deep** analysis profiles, or a fixed time per move.
- PGN export with evaluations ([%eval], read by lichess).

## Artificial intelligence

**Settings › Artificial intelligence**: the list of AI providers and the active one.

- **Available providers**: Anthropic, OpenAI, Mistral, OpenRouter, Gemini, "Other
  (OpenAI-compatible)" (address to enter) and "Claude (subscription)". Each provider's
  address is pre-filled and can be changed; you can add several, only one is active.
- **API key**: paste it, then **Save key**. Once saved, it is no longer shown ("key saved"
  / "no key"). **Delete key** erases it; deleting a provider also erases its key.
- **Where the key is**: in the Windows Credential Manager, never in a file. The providers'
  settings (name, address, model, active) are in `ai.json`, under
  `%APPDATA%\com.chessdb.app`, and contain no key. To see or remove it by hand: Control
  Panel › Credential Manager › Windows Credentials › Generic Credentials; the entry is
  called `<provider id>.chess-db` (for example `p-18f3a…-0.chess-db`); the user name is the
  provider id, the service is `chess-db`.
- **Model**: the list is requested from the provider (**Refresh the list**). Each model
  shows its context size in tokens and its price per million tokens (input / output),
  taken from the provider when it gives it, otherwise from a table of public prices
  supplied with the program. If the price is not known, it says "price unknown".
- **Test**: asks the chosen model a short question and shows its answer, the actual model
  and the duration, or the cause of the failure (key refused, address unreachable, 60 s
  timeout exceeded).

**AI comments**
- In the analysis window, the **Add the AI's comments** box: after the engine analysis, the
  active AI comments the game: introduction, move comments, and a summary in a few points
  at the end.
- **AI reasoning**: Low, Medium or High (no effect if the model does not support it).
- The number of tokens and the cost are estimated before starting (no per-token cost with
  the Claude Code subscription).
- For a **selection** or a database: estimated number of requests and cost, confirmation,
  then the games are commented one by one (status bar). Games already commented by an AI
  are skipped, unless you tick **Also comment games already commented by an AI**.
- The AI's comments are added to the ones already there: nothing is removed from the game.

**Claude (subscription)**
- Uses the Claude Code you have installed and signed in to: you must install it and sign
  in first. **Check** tells whether it is found, its version and whether you are signed in.
- Your subscription's limits apply; no API key is used (any API variables in your
  environment are not passed to it). The model is chosen among four aliases: Claude Code's
  own, sonnet, opus, haiku.
- Chess DB never sees your sign-in: it only runs the `claude` program, gives it the
  question and reads its answer. It does not read Claude Code's credentials file.

## Settings

Language and opening names, theme, piece sets, square colours, coordinates, piece speed,
signs on the board, best-move arrow, right-click (take back the move or draw), Heumas
(depth, assisted analysis), automatic promotion to a queen, notation in columns or inline
and its font, sounds and volume, compact or airy list, reference database, automatic
position index, .pgn file association, evaluations in the PGN export; for printing:
diagram size, layout of the games, font of figurines and signs; artificial intelligence
providers.
