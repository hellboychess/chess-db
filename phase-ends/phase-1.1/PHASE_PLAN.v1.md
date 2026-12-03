# Phase 1.1 — Impression livre (PDF)        (implements GENERATION_PLAN.md phase 1.1)
Milestone: From the exe, "Imprimer…" in the game window and on a game-list selection writes an A4 two-column book-style PDF (skill layout, diagrams at engine turning points + final position + manual "Diagramme" markers, title page for a selection), and `cd src-tauri && cargo test --lib` is green including the test that every NAG of the notation menus has a glyph in the print font.
Approved: 2026-12-03   Planner: pa-planner   Plan-hash: 1bdddf5c400605a324d8f8826a7abd0d1f8fb5c6ca12fa0ae3d3d3a8a30c1b37

## Context
- Goal: book-style PDF of one game or a selection, produced in-process by Typst (typst crate), no LaTeX, no network. Reference layout: Pierre's skill `partie-annotee-livre` sections 3-4, digested in R1.1-001 (marked "validées par Pierre, ne pas changer sans demande"). Its Stockfish/LaTeX install steps are not reproduced.
- Layout to reproduce (R1.1-001): A4, 10.5 pt EB Garamond (lining figures), 2 columns, gutter 9 mm, no column rule, no paragraph indent; margins top 2.3 / bottom 2.4 / sides 2 cm; page number left on every page, centred running head, title page without header. Move blocks bold 11.4/14.5 pt, ragged right, 6 pt above/below, "N." for White, "N..." when a block starts with Black. Comment: first line indented 1.2em. Variation: one line, left indent 1.2em, 2 pt space. Diagram: centred, ~23 pt squares, no coordinates, no side-to-move mark, italic small caption ("Après N.coup"), 6 pt space. Title: centred 20/24 bold, double rule (0.55 text width, 0.8 pt over 0.4 pt), subtitle large, notes small italic. Result bold large at the end. No section or figure numbering.
- Move grouping: consecutive moves without comment, variation or diagram form one bold block; a comment, variation or diagram closes the block.
- Signs: NAG tables in `src/lib/chess/notation.ts` (R1.1-003): MOVE_NAGS 1-6 (:145-152), OTHER_NAGS with Unicode `u` and FigurineCB `cb` private-use glyph (:155-189); menu lists MOVE_NAG_CODES [1-6] :194, POSITION_NAG_CODES [18,16,14,10,13,44,15,17,19] :196, OTHER_NAG_CODES [8,142,140,141,146,36,40,132,32,22,138] :198. Figurines PIECES :24-31 (Unicode and FigurineCB letters ¢£¦¥¤§).
- FigurineCB: optional, installed by ChessBase, never shipped; the app setting `figurines: "unicode"|"figurinecb"` (`src/lib/settings.svelte.ts:44-45`, `figurineCbInstalled` :265, `figurineStyle` :281). Licence text not found on the web (R1.1-005): the deciding check is the installed font file's OS/2 `fsType` embedding bits (installable/editable/preview-print allow PDF embedding; restricted 0x0002 forbids it). Not embeddable or not installed -> the shipped free font.
- Fonts: none shipped today (no .ttf in static/ or src-tauri; tauri.conf.json has no `resources`). EB Garamond is OFL 1.1; its coverage of the informant signs (± ∓ ⩲ ⩱ ∞ ⇆ ⨀ ⌓ Δ …) is NOT verified (R1.1-005); Noto Sans Symbols 2 (OFL) covers the chess block U+2654-265F; no single verified free font covers all signs: the coverage test decides the fallback list. Typst falls back per glyph along the `font` list but never warns on a missing glyph (tofu): coverage is checked on the Rust side from the font cmap, before compiling.
- Pieces in diagrams: board-n-pieces' code is MIT but its piece images are GPL-2.0 (cburnett) (R1.1-005): not used. Draw the board in Typst (grid, light/dark squares) with Unicode chess glyphs from the shipped font (or FigurineCB pieces when embeddable); the look is judged by Pierre (T6).
- Engine review data: a reviewed game has a stored review (`get_game_review` commands.rs:2258; `stored_evals` review.rs:1032; PositionReview review.rs:602 with `cp, mate, chances, judgment`) (R1.1-002). Automatic diagrams: 4-7 at the largest `chances` swings / judged errors (Mistake/Blunder first), spaced apart, plus the final position. A game with no stored review and no annotations prints as plain notation (decision 6); manual markers are always printed.
- Diagram marker encoding: no confirmed ChessBase spec (R1.1-004 item 3). The only evidence: Scid's note that ChessBase shows a diagram for `[#]` inside a comment. Encode the marker as the token `[#]` in the move's after-comment (`comments_after`, parser/tree.rs:37); comments are stored raw (COMMENT 0xF2 + varint + UTF-8, annot.rs:141-146) and written verbatim (write.rs:115-117), so it round-trips today; no test covers it yet. The notation panel shows a diagram icon instead of the raw `[#]`. Pierre confirms with ChessBase (T6).
- Game data for printing: `write::movetext(start, main, annotations, result)` write.rs:60 and `annot::tokens` annot.rs:66 + `play_code` write.rs:70 walk a game's tokens; `Database::export_pgn(id)` storage/mod.rs:1314. The open game window prints its in-memory session (unsaved edits included): pass its PGN (`gamePgn(game)`, as `annotateGame` does, api.ts:919) and parse it in Rust (`parse_all` parser/mod.rs:325).
- Entry points: game window menu entries `{label, shortcut, run, disabled}` at `src/routes/game/+page.svelte:897`; base window selection `activeSelection()` base/+page.svelte:508, export flow :565-579 -> `exportGames` api.ts:333 -> `export_games` commands.rs:987-1013 (progress event) is the template for printing a selection; game-list row menu GameList.svelte:536; base menu `gameMenuEntries` :787. Save dialog: `pickSaveFile(title, defaultName)` api.ts:355 (plugin-dialog); open the PDF after writing with the opener plugin as `save_report` does (commands.rs:1163-1171).
- i18n: every string in `src/lib/i18n/{fr,en,tr}/<section>.ts` (a new `print` section or `dialogs`), Rust strings via `crate::msg!` (i18n.rs:138); captions ("Après 23.Cf5") in the UI language and French piece letters per language (`french_san` review.rs:675 shows the pattern). Turkish not native-reviewed: say so.
- New crates (skill §3, three lines each in T1's summary): typst + typst-pdf 0.15.x (PDF from markup in-process; today nothing in the toolset makes PDF; delta: the book layout without LaTeX on Pierre's machine). Check typst-as-lib (MIT) only if it saves the World boilerplate; pin one.
- Gate: `cd src-tauri && cargo test --lib`, `npm run check`, `npm run check:i18n`. Tests and trials on copies of bases only (L7). Pierre tries in the exe: rebuild `npx tauri build --no-bundle` (close the exe first).

## Rationale
- Printing before AI: no dependency on the AI phases, data already exists, Pierre sees a PDF after one batch; the intro and caption slots that phase 1.3 fills are designed here (optional fields on the print input).
- One Rust print module (`src-tauri/src/print/`): Game -> neutral book model (blocks, comments, variations, diagrams, captions) -> Typst source -> PDF. The neutral model makes layout tests plain Rust asserts on text, without rendering; the PDF step is tested by compiling a fixture and checking the bytes start with `%PDF` and the page count.
- Fonts embedded with `include_bytes!` (a few MB), not Tauri resources: the World needs bytes, and the exe stays one file (Pierre runs the standalone exe).
- Glyph test in Rust reads `notation.ts` (include_str!) to collect the menu NAG codes and their Unicode glyphs, so a sign added to a menu later fails the test until the font covers it (decision 4: fail, never a blank box).
- `[#]` comment token for the marker: the only encoding with any ChessBase evidence, and it needs no storage change (comments already round-trip). A numeric NAG ($220) was rejected: nothing links it to ChessBase.
- T3 is `effort: high`: matching the validated LaTeX layout in Typst is a judgment of typography no test arbitrates; Pierre's eye at T6 is the final judge.
- Selection: games back to back without page breaks (decision 6); a game starts with its own header line (players, event, result) in the column flow. Revisited in 1.4 after Pierre's trial.

## Interfaces
- `src-tauri/src/parser/tree.rs:17-38` `MoveNode` (serde camelCase): `parent: Option<u32>`, `children: Vec<u32>`, `san`, `uci`, `fen`, `number: u32`, `white: bool`, `nags: Vec<u8>`, `comments_before: Vec<String>`, `comments_after: Vec<String>`; variations = extra children.
- `src-tauri/src/storage/mod.rs:178` `Game {header, fen, start_fen, nodes: Vec<MoveNode>, tags}`; `Game::from_parsed` :194; `parse_all(pgn: &[u8]) -> io::Result<Vec<ParsedGame>>` parser/mod.rs:325.
- `src-tauri/src/parser/write.rs:60` `movetext(start: Chess, main: &[u8], annotations: &[u8], result: &str) -> Result<String,String>`; `annot::tokens` annot.rs:66; COMMENT writer annot.rs:141-146; NAG 0xF3 + u8 annot.rs:23, :148-151.
- `src-tauri/src/storage/mod.rs:1314` `export_pgn(&self, id) -> Result<String>`; :1330 `export_pgns_with`.
- `src-tauri/src/commands.rs:987-995` `export_games(app, state, base: String, selection: Option<GameSelection>, path: String, evals: Option<bool>) -> CmdResult<ExportReport>` (progress `EXPORT_PROGRESS_EVENT`); `save_report` :1163-1171; `get_game_review` :2258; `ReviewView` :2093.
- `src-tauri/src/review.rs:602` `PositionReview {cp, mate, end, chances, depth, best, judgment, accuracy, loss, comment, line}`; `Judgment` :436, `nag()` :444; `stored_evals` :1032; `french_san` :675.
- `src-tauri/src/i18n.rs:38` `enum Lang {Fr, En, Tr}`; :71 `ui() -> Lang`; `msg!` :138.
- `src/lib/api.ts:333` `exportGames(base, selection: GameSelection|null, path, onProgress)`; :355 `pickSaveFile(title, defaultName)`; :396 `saveReport`; :919 `annotateGame(game, notes)`.
- `src/lib/game/session.svelte.ts`: `toggleNag` :337, `clearNags` :353, `commentAfter` :361, `setCommentAfter(n, text)` :366 (keeps `[%…]` commands via `commentCommands`, import :10), `strip(what)` :479.
- `src/lib/components/game/AnnotationBar.svelte` props `session, style, oncomment` :13-19, buttons :62-73, other-signs menu :38-50. `src/lib/components/game/NotationPanel.svelte` context menu :115-170 (NAG palettes :128-130).
- `src/lib/chess/notation.ts`: `Sign {u, cb?, title}` :22; `PIECES` :24-31; `MOVE_NAGS` :145; `OTHER_NAGS` :155; code lists :194-198; `nagSign` :217.
- `src/routes/game/+page.svelte:897` menu entry shape; `src/routes/base/+page.svelte` `activeSelection()` :508, `exportPgn` :565, `gameMenuEntries` :787; `GameList.svelte:536` row menu.
- Typst (R1.1-005): `typst_pdf::pdf(document: &PagedDocument, options: &PdfOptions) -> SourceResult<Vec<u8>>`; `World` trait (library, book, main, source, file, font(index), today); `typst::compile` not re-verified: T1 confirms against the pinned version's docs.rs.

## Cookbook
- C0001 (ContextMenu closes before the entry runs: pass the row; test menus in vite-prod) for T5 and T4's context-menu entry.
- C0004 (WebView2, single instance, ports) and C0007 (icon/exe build) for T6's exe rebuild.
- C0005 (Svelte 5 and i18n traps) for T4, T5.

## Research
- R1.1-001: skill layout and annotation spec (T3, T4).
- R1.1-002: engine review pipeline, stored review, session and settings (T4 automatic diagrams).
- R1.1-003: notation tables, sign bar, NAG/comment storage, export flow and entry points (T2, T4, T5).
- R1.1-004: ChessBase diagram encoding, item 3, unconfirmed (T4).
- R1.1-005: typst crate API, fonts, licences, glyph fallback (T1, T2, T3).

## Developer decides
- (none)

## Triage
- (none)

## Tasks

- T1 | done | title: embed Typst and compile a PDF in-process | files: src-tauri/Cargo.toml, src-tauri/src/print/mod.rs, src-tauri/src/print/world.rs | verify: cd src-tauri && cargo test --lib print | done-when: typst + typst-pdf pinned (0.15.x), a minimal offline World (fonts from embedded bytes, no package download) compiles a fixture .typ to bytes starting with `%PDF`, in a Rust test; exe size and release build time before/after recorded in the summary with the three-line crate justification
  Research: R1.1-005. Note: confirm the compile API on docs.rs for the pinned version; reject typst-as-lib unless it removes the World boilerplate with no extra network features.
- T2 | done | title: print fonts, FigurineCB check and the glyph-coverage test | deps: T1 | files: src-tauri/fonts/, src-tauri/src/print/fonts.rs | verify: cd src-tauri && cargo test --lib print | done-when: EB Garamond and the chosen free sign/figurine font are embedded with their OFL licence files beside them; FigurineCB is used only when installed and its OS/2 fsType allows embedding (result written in the summary for Pierre's installed copy); a test fails if any NAG in notation.ts menu lists (MOVE, POSITION, OTHER codes) or any figurine lacks a glyph in the resolved font list, and passes for both the shipped fonts and the FigurineCB path when available
  Research: R1.1-005, R1.1-003. Note: candidates for the sign font: Noto Sans Symbols 2, Noto Sans Math, DejaVu Sans, FreeSerif (GPL with font exception, acceptable); measure coverage from the cmap, pick the smallest set that covers all; parse notation.ts with include_str!, not a hand copy.
- T3 | done | title: book layout: game to Typst source | effort: high | deps: T2 | files: src-tauri/src/print/book.rs, src-tauri/src/print/layout.typ | verify: cd src-tauri && cargo test --lib print | done-when: a game (headers, moves, comments, NAGs, nested variations, result) becomes a neutral book model and then Typst source in the R1.1-001 layout (A4, two columns, bold grouped move blocks with N./N..., indented comments, one-line indented variations, NAG glyphs, figurines in moves and in move references inside comments, title with double rule, page numbers left); unit tests assert the grouping rules and escaping (Typst special chars in comments); a fixture game from testdata (a copy) renders to a PDF that the expert inspects as images and describes in the summary
  Research: R1.1-001, R1.1-003. Note: optional intro text and per-diagram caption fields exist in the model (empty for now; phase 1.3 fills them). Comments stripped of `[%…]` commands and of the `[#]` marker. Figurine letters per UI language (fr R D T F C, en K Q R B N, tr per catalogue).
- T4 | done | title: diagrams: automatic choice and the manual "Diagramme" marker | deps: T3 | files: src-tauri/src/print/diagrams.rs, src/lib/components/game/AnnotationBar.svelte, src/lib/components/game/NotationPanel.svelte, src/lib/game/session.svelte.ts, src/lib/i18n/ | verify: cd src-tauri && cargo test --lib && npm run check && npm run check:i18n | done-when: the board diagram (no coordinates, no side-to-move, italic caption "Après N.coup" in the UI language) renders in Typst; a reviewed game gets 4-7 automatic diagrams at engine turning points (judged errors first, spaced) plus the final position; a game without a stored review gets the final position and its marked moves only; a "Diagramme" toggle in the annotation sign bar and the move context menu adds/removes the `[#]` token in the move's after-comment, the notation panel shows an icon instead of `[#]`, and Rust tests prove `[#]` survives import, storage and PGN export and that marked moves always get a diagram
  Research: R1.1-002 (stored review, PositionReview), R1.1-003 (comment storage, session setters, menus), R1.1-004 (encoding evidence). Note: unannotated unreviewed games print as plain notation with manual markers only.
- T5 | done | title: print command, dialog and entry points | deps: T4 | files: src-tauri/src/commands.rs, src-tauri/src/lib.rs, src/lib/api.ts, src/routes/game/+page.svelte, src/routes/base/+page.svelte, src/lib/components/games/GameList.svelte, src/lib/i18n/ | verify: cd src-tauri && cargo test --lib && npm run check && npm run check:i18n | done-when: a Tauri command prints one game from PGN (the open game window's session, unsaved edits included) or a base selection (title + subtitle page, then games back to back) to a path from the save dialog on a background thread with progress, then opens the PDF; "Imprimer…" is in the game window menu and in the base window's selection context menu and menu; all strings fr/en/tr; tried in vite-prod for the menus and by a Rust test that prints 3 games of a copied base
  Research: R1.1-003 (export flow template, pickSaveFile, save_report open). Cookbook C0001.
- T6 | next | title: user docs, exe rebuild and Pierre's trial | review: yes | deps: T5 | files: FONCTIONNALITES.md, FONCTIONNALITES.tr.md, CHANGELOG.md, CHANGELOG.tr.md, README.md | done-when: docs describe printing and the diagram marker (each promise checked in the code), README names the print module, `npx tauri build --no-bundle` rebuilt; Pierre has printed a game and a selection from the exe on a copy of a base, judged the layout and the diagram pieces, and checked in ChessBase that a game exported with a marker shows the diagram; his remarks are listed in the summary (fixes for small ones here, the rest go to phase 1.4)
  Research: none (Pierre's trial is the input). Note: the ChessBase check: export a marked game to PGN, open it in ChessBase; if no diagram shows, also ask him to export from ChessBase a game with a diagram so the real encoding can be read and T4 reopened.
- T7 | title: phase cleanup | deps: T6 | done-when: what the project still needs from .run/1.1/ is in its proper place in the repo

## Risks
- typst crate weight: build time or exe size grows too much, or MSRV/edition conflicts. Detection: T1 records before/after; a blocker returns `blocked` with numbers and a fallback (typst-as-lib or a lighter feature set).
- No free font covers every sign: detection T2's test. Fallback: a per-sign font list (Typst falls back per glyph); never a blank box.
- FigurineCB fsType forbids embedding: then the shipped font is used even when it is installed; the summary says so for Pierre.
- ChessBase does not read `[#]`: detection T6's check; reopen T4 with the encoding read from a ChessBase export.
- Typst layout cannot match a LaTeX detail (multicols balancing, block spacing): T3 names the gap; Pierre judges at T6.
## Changes
- 2026-12-03 router: T1 next -> done
- 2026-12-03 router: T2 next -> done
- 2026-12-03 router: T3 next -> done
- 2026-12-03 router: T4 next -> done
- 2026-12-03 router: T5 next -> done
