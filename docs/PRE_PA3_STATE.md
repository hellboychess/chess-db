# Pre-PA3 state

Chess DB: Windows desktop chess-game database, Rust + Tauri 2 + Svelte 5, French-first UI (fr/en/tr). Developer: Pierre
(card `## Developer`). Single branch `main`, 120 commits, no remote (only copy). Built under PA2 from an external plan
(Claude Doc, phases 1-5, steps 1-25 + side plans); PA3 installed 2026-11-27 (`4598c7c`), Phase 0.PA3 = migration only
(`phase-ends/PhaseEnd_Phase0.PA3.md`). `GENERATION_PLAN.md` is still the empty template: no PA3 generation planned yet.
Full PA2 history: `.claude-state/memory/gen3.2.md#chess-db-roadmap` (archived roadmap memory, dated per batch).

## Where it stands (all on main, tried by Pierre in the exe unless noted)
- Storage format 2 (`README.md`): `index.bin` 48 B/game, `games.bin`, `extras.bin` (tags + annotations), `meta.sqlite`;
  position index `positions.bin` (6.7 B/position), `openings.bin`; validated on Mega 11.7 M games (open 151-169 ms).
- Import PGN keeping comments/variations/NAGs; save in place (Ctrl+S, new version appended), delete = flag, compaction,
  backup/restore (`.cdbak`), rename/delete base; copy/paste/export, copy to another base; duplicates finder.
- Windows Accueil / Base / Partie (ChessBase model); tabs Games / Players / Tournaments; multi-criteria search (F3),
  position search, opening tree + Reference zone; cadence colouring (blitz/rapid/long, computed at read time).
- Game window lichess-style: player bars, eval gauge right, UCI engines (Stockfish, Lc0), whole-game review (lichess
  method rewritten, saved in base, `[%eval]` export optional), best-move arrow, board glyphs, annotation bar, quick toolbars.
- Multilingual L1-L6 (fr, en-GB, tr), NSIS installer en/fr/tr; Turkish not reviewed by a native speaker yet.
- Online import I1-I4 (TWIC, Lichess and Chess.com player games) + base choice in the dialog: tried, "très bien".
- Heumas assisted entry (H1-H3, `src-tauri/src/heumas.rs`) and Menace (M1): committed 2026-11-22, installer + 4 docs
  sent to Drive (`a424432`); not reported tried by Pierre in the exe.
- Player report (HTML), `chessdb://` deep links, single-instance app: links not tried in the installed exe.
- Promo video FR/TR (`promo/`, `6f587b5`; `docs/ops/chess-db-promo-video.md`). Screenshots in `captures/` (untracked).
- Gate at the last merge: 149 Rust tests, `npm run check`, `npm run check:i18n` green (card `## Build / run / test`).

## In flight
- Working tree (2026-11-28, uncommitted, not from this curation): new app icon (`src-tauri/icons/*`) and its
  `CHANGELOG.md` / `CHANGELOG.tr.md` entry dated 28 Nov.
- Not yet tried by Pierre in the exe: Heumas / analyse assistée / Menace; English UI and installer; Turkish review by his friend.

## Next (announced, nothing decided)
- PRINTING of a game, a selection or a whole base, to PDF or the printer. Pierre has another Claude Code app draft whose
  print layout (possibly the `traduction-echecs-pdf` skill: A5 PDF, diagrams, Chess Alpha figurines, unconfirmed) is
  the starting point: ask him for its folder, then propose a stepped plan (ChessBase-like layout) with his questions.
- Open requests, unplanned: Ctrl+Z / Ctrl+Y; classify games without ECO; clearer Elo min/max boxes in Search (he read
  them as White/Black); tournament crosstable; context menu in the Players tab; possibly "ignore colour" filter (Ctrl+F
  already searches both colours; ask whether still wanted).
- Every installer rebuild: user docs fr+tr + Drive upload (`docs/ops/chess-db-installer-drive.md`).

## Decided, must not be undone (rules `rules/INDEX.md`)
- L1 annotations never dropped; copy/paste/save without `[%eval]`; drawings stored as `[%cal]`/`[%csl]` in the move.
- L2 opening names from lichess classification only, English from Rust, translated at display; Pierre translates them
  (`noms-ouvertures-lichess.csv`, committed); "Nom (B90)"; Wikipedia names rejected.
- L3 every game write bumps `content_version` or is tracked in `edits`/`deletions`.
- L4 no lila (AGPL) code copied; methods rewritten.
- L5 every UI string through `t()` / `msg!`; analysis comments in the UI language at analysis time, then frozen.
- L6 gauge right of the board; only NAG 1-6 glyphs on board; no auto-played forced moves; Menace lines not red; online
  import scope (player games; archives = TWIC); step 18 (pawn structures) archived, not proposed.
- L7 never write to his real bases to test/bench/capture: copies only.
- Rejected with evidence: LMDB for the position index (23.8 B/position); `PRAGMA mmap_size` (gain too small).
- 2026-11-17: saving came before everything else (done). Target scale ~12 M games: format holds; watch the position
  index (~6 GB), full sort ~1 s, query-cache memory.
- Git: 6 old merged branches deleted 2026-11-27 (`2d073ae`); "branche conservée" mentions in old notes are stale.

## Superseded by PA3
- PA2 `CLAUDE.md` model split (Opus + `exec-low`/`exec-medium` Haiku sub-agents) -> PA3 roles; text kept in
  `docs/retired/CLAUDE.pa2.md`. Commit style kept: French `type: description`, one per task, tests green.
- "Commit à sa demande" and "Étape N" titles (before 2026-11-19) -> one commit per task (newer rule, matches git log).
- Numbered "étapes" of the Claude Doc plan -> PA3 generations/phases in `GENERATION_PLAN.md`.
