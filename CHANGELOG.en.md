# Chess DB: what's new

*English · [Français](CHANGELOG.md) · [Türkçe](CHANGELOG.tr.md)*

Chess game database program for Windows, between ChessBase and lichess.
The most recent changes are at the top. To update, close Chess DB and run the new
installer: your databases and settings are kept.

## 4 December 2026

**AI comments**
- In the analysis window, the **Add the AI's comments** box: after the engine analysis, the active AI
  comments the game (introduction, move comments, a short summary in a few points), with the chosen
  **AI reasoning** level (Low, Medium, High) and the estimated cost shown before starting.
- Also for a **selection of games** or a database: estimated number of requests and cost, confirmation,
  then the games are commented one by one. The AI's comments are added to the ones already there.
- Fix: with an Anthropic API key, comments failed ("Invalid schema … code 400").

**Engine analysis**
- The engine's signs, comments and variations are added to the game **automatically**: when the analysis
  finishes in the Game window (the "Add annotations" button is gone), and for every game of a selection,
  including games that had already been analysed.
- Analysing a selection: the **Cores** setting is now taken into account. The chosen cores are shared
  between the **engines in parallel** (never more engines than games); a batch of a few games is as
  fast as analysing from the Game window.

**Printing**
- New layout: moves and headers in Franklin Print, players' full names with their Elo, opening line in
  italics; site and opening in 9 pt.
- **Settings › Printing**: **Layout of the games** (one after another, or one game per page) and **Font of
  figurines and signs** (automatic, Unicode, or an installed FigurineCB font).
- The AI summary is printed as a bulleted list, each point on its own line.

**Game and notation**
- Moves quoted in comments (`Nc5+`, `5...Be7`) are shown with figurines.
- **Reference** zone: **Copy the game as a variation in the current game**, ending with the cited game's
  header.

**Home**
- **Open a PGN file…**: a database named after the file is created and opened. In Settings, **Associate
  .pgn files with Chess DB** to open them with a double-click.
- **New game** button to play from the starting position.

## 3 December 2026

**Artificial intelligence**
- New **Settings › Artificial intelligence** section: Anthropic, OpenAI, Mistral, OpenRouter, Gemini, any
  OpenAI-compatible service, and **Claude (subscription)**.
- API keys are kept in the Windows Credential Manager, never in a file.
- Model list with context size and price per million tokens ("price unknown" otherwise), **Test** button.
- **Claude (subscription)** uses your installed and signed-in Claude Code, within your subscription's limits.

**Print to PDF or Word**
- **File › Print…** in the Game window (unsaved changes included); in the Database window, **File** or
  **right-click** on the selection: title and subtitle, a title block at the top of the first page, then
  the games one after another, separated by a rule.
- The format is chosen in the save dialog: **PDF documents** or **Word documents** (.docx, editable,
  EB Garamond font embedded).
- Two-column book layout (EB Garamond), with diagrams only at marked moves.
- New **Diagram** marker (annotation sign bar, right-click on a move) to force a diagram.
- **Settings › Printing › Diagram size**: fit to the column, a percentage, or a fixed width in cm or px.
- FigurineCB figurines if the font is installed and can be embedded.

**Engines**
- An engine's **Hash** memory is capped at half of the computer's memory: a value that is too large no
  longer prevents the engine from starting.
- When an engine stops on an error, its message is shown in the engine panel.

## 28 November 2026

**An icon of its own**
- Chess DB now has its own icon (window, taskbar, shortcut, installer).

## 22 November 2026 (continued)

**Heumas: assisted move entry, as in ChessBase**
- A **click on a piece** that has several moves plays its best move; a **click on a square** that several
  pieces can reach plays the best move to that square. A small built-in engine makes the choice, nothing
  to install.
- Not the right move? **Right-click** to take it back, then **click the same place again**: Heumas offers
  the 2nd best, then the 3rd… before coming back to the first.
- **Assisted analysis**: hold a piece down for a moment and its target squares turn from green (best
  move) to red (bad move). Release without moving to play nothing, or drag the piece to the chosen square.
- Dragging a piece is still manual entry.
- Button in the Game window toolbar, checkbox in the Game menu; in Settings › Board: Heumas, its search
  depth (1 to 8) and assisted analysis.

**Engine threat**
- Key **x**, or the target to the right of the engine's name: the engine shows what the opponent would
  play if they could move again right away (the side to move passes). The target and the arrow turn red;
  x again to go back to normal analysis. Not available when the king is in check.

**Game lists**
- **Rapid** and **blitz** games are coloured across the whole row (blue-green and orange), with a small
  legend at the bottom of the list.
- The analysis summary is better separated from the notation.

## 22 November 2026 (afternoon)

**Import from the Internet**
- New "Import from the Internet" window: on Home, the **Internet** button or the File menu; in a Database
  window, the File menu or the **Internet** button.
- You choose the target database: an existing one, or a **new database** created for the occasion, with a
  suggested name ("The Week in Chess", "Lichess username", "Chess.com username").
- **The Week in Chess**: every issue since 2012 (no. 920), only the latest, from an issue number or a
  date, or the new issues since the last import. Each database remembers the last issue it received.
- **Games of a Lichess or Chess.com player**: search for the username, a player card appears (title,
  games and rating per time control), then import all their games, those since a date, or the new ones
  since the last import. Choice of time controls (bullet, blitz, rapid, classical, correspondence), rated
  games only, clock times kept or not. Games already in the database are left out; variants (Chess960…)
  are not imported.
- During the import, the window can be hidden: the status bar follows the progress, a click reopens it.
  "Stop" keeps what has already been imported.

## 22 November 2026 (morning)

**Languages**
- Interface in **French, English and Turkish**, chosen in Settings (immediate change, no restart). By
  default, the Windows language.
- Language of **opening names** set separately (for example a French interface with English openings).
- Comments written by the analysis ("Blunder. Nc3 was best.") follow the interface language.
- Installer in French, English and Turkish.

**Players**
- Context menu (right-click) on a player.
- **Player report**: a web page with their score, time controls, favourite openings, most frequent
  opponents and strongest opposition, with each colour. The page's links open the games in Chess DB.
- Move and capture sounds taken from lichess.

## 21 November 2026

- First **installer** for Windows.

## 19 November 2026

**Analysis**
- **Whole-game analysis**, lichess style: evaluation chart under the board, inaccuracies, mistakes and
  blunders of each player, accuracy, best move added as a variation. The analysis is saved in the
  database.
- Analysis of a **selection of games or a whole database**, with the estimated duration before starting.
- Three analysis profiles per engine (Fast, Balanced, Deep) and engine options explained.
- Best-move arrow; PGN export with evaluations.

**Board and move entry**
- Drawn arrows and circles are kept in the game.
- Move sign (!!, !, ?…) shown on the board, as on lichess.
- A click on a piece that has only one legal move plays it; automatic promotion to a queen (option).
- Quick action bar in every window and annotation sign bar.
- "Comment before move" (Ctrl+Shift+A).

**Databases**
- **Time control** of each game (blitz, rapid, classical): coloured list and search by time control;
  inverted search.
- **Find duplicates** in a database.
- **Tournaments** tab; temporary "Clipboard" database (all the games of a tournament or a player with a
  right-click).

## 18 November 2026

- **Lichess-style Game window**: players and Elo around the board, evaluation bar, Engine zone,
  Reference zone (games with the position).
- **Database maintenance**: compacting, backup copy and restore, rename, delete.
- **Copy to a database** (a selection of games, or all the games with a position).
- Fast opening of very large databases (tested on 11.7 million games).

## 17 November 2026

- **Save** a game (Ctrl+S), game header, new game, undoable deletion.
- **Copy, paste, export** as PGN (a game, a selection, a database).
- **Multi-criteria search** (players, tournament, dates, Elo, ECO, result…).
- **Opening tree** and statistics of the position.
- **Position search** and opening names (lichess classification, translated).
- **UCI engines** (Stockfish, Lc0…): several lines, insertion as a variation.
- **Players** tab, several databases and separate windows (Home, Database, Game).
- Interactive board, full notation (variations, comments, signs), ChessBase-style notation menu.

## 16 November 2026

- First versions: import of PGN files (comments, variations and signs included), game list, board and
  notation.
