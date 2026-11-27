# How we work — chess-db

<!-- The card: standing facts for every agent. Never appended to; the cap is
     card.max_chars in .claude/pa.json (default 10000) on the project's own lines (PA3's lines don't count).
     Each role prints its slice with `tools/card.py slice <role>`.
     Written at install (interview) and edited in the same task as whatever changed it (H7). -->

## Project <!-- roles: claude expert coder planner review auditor curator -->
chess-db — Chess DB : base de parties d'échecs de bureau (Tauri + SvelteKit), interface type ChessBase, multilingue. Constitution `PROJECT_CONTEXT.md`; roadmap `GENERATION_PLAN.md`;
rules `rules/INDEX.md`; techniques `cookbook/INDEX.md`; ops detail `docs/ops/INDEX.md`.

## Developer <!-- roles: claude planner review auditor curator -->
Who: Pierre, French-speaking chess player, ChessBase and lichess user; not a git user. Domain: chess databases.
Vision: "un hybride entre ChessBase et lichess", his ultimate tool to work on the game; shared with friends (one Turkish).
Preferences: recommendations, not questions. Every exchange with him in French; recaps in plain French. A notification
whenever anything waits on him. Explain git terms in plain words; there is no remote: say "commit enregistré", never "poussé".
Say clearly what is a mock-up (the `/design` page) or preview-only vs. tried in the real exe; he tries each batch in the exe.
Rebuild the standalone exe after each batch (`npx tauri build --no-bundle`), he asks every time; remind him that
`target/debug/chess-db.exe` needs his Vite (port 1420) running, and to close the exe before a rebuild.
The developer pushes; agents never do. They ratify rules at the next plan approval.

## Tools <!-- roles: expert coder planner review auditor curator -->
PY = C:/Users/user/AppData/Local/Programs/Python/Python314/python.exe

| Name | Command | Purpose |
|---|---|---|
| launch | `PY tools/launch.py --state-json` | the state detector: the mod's read-only report; never typed by the developer |
| plan_edit | `PY tools/plan_edit.py` | the only writer of `PHASE_PLAN.md` (status, Changes, add/reopen) |
| status | `PY tools/status.py` | `.run/status.json` for the statusline; INBOX consume; waiting flags |
| task_log | `PY tools/task_log.py` | lint and finish a task summary |
| research_add | `PY tools/research_add.py` | allocate a report id, write the index line |
| rules_add | `PY tools/rules_add.py` | add, supersede, promote, retire a rule |
| skill_add | `PY tools/skill_add.py` | turn a `workflow:` gotcha into `.claude/skills/<name>/SKILL.md` |
| cookbook_add | `bash tools/cookbook_add.sh` | add a cookbook entry and its index line |
| phaseend_index | `PY tools/phaseend_index.py` | assemble and archive a PhaseEnd; `history` rebuilds `docs/PHASE_HISTORY.md` |
| genend_index | `PY tools/genend_index.py` | assemble a GenerationEnd |
| commit_task | `bash tools/commit_task.sh` | the only commit path; explicit paths, no trailers, never pushes |
| run | `bash tools/run.sh` | any command that may print >40 lines |
| curate | `PY tools/curate.py` | `memory --route\|--reindex`, `rules --reseed\|--demote`, `cookbook --demote`, `claude-md\|card --refresh`, `living-docs --entry`, `how-we-work --retire`; `--dry-run` first |
| nomenclature | `python -I src-tauri/data/openings/nomenclature.py export\|import <csv>` | the developer's opening-name translations <-> `noms-ouvertures-lichess.csv` (rule L2) |
| check:i18n | `npm run check:i18n [-- <lang> <section>]` | catalogue check: keys, params, plurals, French traces |
| benches | `cd src-tauri && cargo run --release --example <name>` | `examples/*_bench.rs` measures; writing ones on a copy (rule L7) |

## Skills <!-- roles: expert planner -->
<!-- one line per captured workflow; the SKILL.md is the canonical text -->
- (none yet)

## Paths <!-- roles: claude expert coder planner review auditor curator -->
- Oracles: PGN round-trip (`examples/roundtrip.rs`, export CRC identical), the Rust tests, the developer's trial in the exe.
- Data: `testdata/` (twic_10k.pgn, db500k), `src-tauri/data/openings/` (lichess.tsv, lichess_<lang>.tsv); user bases
  `%APPDATA%\com.chessdb.app\databases`, `Documents\Chess DB\Mes bases`; `CHESS_DB_DIR` overrides the data dir.
- Generated (never hand-edited, H1): `build/`, `src-tauri/target/`, `src-tauri/gen/`, `lichess_<lang>.tsv` (nomenclature.py).
- Hand-edited by the developer: `noms-ouvertures-lichess.csv` (his translations). User docs: `CHANGELOG*.md`, `FONCTIONNALITES*.md`.
- Scratch: all of a phase's work in `.run/` goes under `.run/<phase>/` (gitignored; never the system temp), nowhere
  else in `.run/`. It is a temp folder only, never a home for long-term content: what the project needs lives in its
  proper place in the repo, and nothing tracked points into `.run/`. A tool or coder deletes the copies it made
  (tree copies, build output) when done with them; an expert, at its task's end, moves what later tasks, docs or
  tools need to its proper place and deletes leftover copies; the phase's cleanup task checks the rest and the
  close deletes it.
- Tool data: no tool reads a phase's scratch by a fixed path. A tool whose data is missing rebuilds it or stops with
  a message naming the command that rebuilds it; it never skips a check quietly.

## Build / run / test <!-- roles: claude expert coder planner review auditor curator -->
- Build: `npm run build` (front); exe `npx tauri build --no-bundle` -> `src-tauri/target/release/chess-db.exe`;
  installer `npx tauri build` -> `bundle/nsis/Chess DB_0.1.0_x64-setup.exe` (then `docs/ops/chess-db-installer-drive.md`).
- Run: `npm run tauri dev`; agents preview with `.claude/launch.json` `vite-1421` (mock backend) or `vite-prod` (port 4173).
- Test / the gate: `cd src-tauri && cargo test --lib`, `npm run check`, `npm run check:i18n` — green means all three pass
  (149 Rust tests at the 2026-11-22 merge). The preview runs no Rust: say what was not tried in the exe.
Long gates go through `tools/run.sh` with a raised timeout, never a poll loop.

## Conventions & house style <!-- roles: claude expert coder planner review auditor curator -->
- Commit messages in French, `type: description` (feat, fix, docs, style, chore), one commit per task, tests green.
- Code comments, docs and the reference UI text in French; i18n catalogues per rule L5.
- A shipped feature updates `FONCTIONNALITES.md` + `CHANGELOG.md` and their `.tr.md`, each promise checked in the code.
<!-- project-specific only; the general house style is in the project-architect skill -->

## Environment <!-- roles: claude expert coder planner review auditor curator -->
- OS / shells: Windows / bash, powershell
- Python: C:/Users/user/AppData/Local/Programs/Python/Python314/python.exe (3.14.7)
- Pins: Node 24 (runs `scripts/*.ts` directly), cargo 1.100, Tauri 2, Svelte 5 — detail in `docs/ops/INDEX.md`
- Engines: the developer's Stockfish and Lc0 under `Documents\ChessBase\`. No Google Drive client: Drive via the connector.
- Harness gotchas that bite here: cookbook C0003 (Git Bash `$` in paths), C0004 (WebView2, single instance, ports).

## Docs map <!-- roles: expert coder planner review auditor curator -->
- `docs/ops/INDEX.md` — setup, env, pins, per-topic ops notes
- `cookbook/INDEX.md` — techniques, grep by tag
- `rules/INDEX.md` — full rule texts
- `phase-ends/TASK_INDEX.md`, `phase-ends/RESEARCH_INDEX.md` — what was done and what was learned
- `docs/research-archive/` — migrated legacy reports
- `docs/retired/` — everything moved out of the load order

## Living docs <!-- roles: claude expert planner curator -->
- `README.md`: setup, run commands, backend layout and storage format 2; update when a command, module or file format changes
- `FONCTIONNALITES.md` (+ `.tr.md`): what the program does, for users; update in the same change as a shipped feature
- `CHANGELOG.md` (+ `.tr.md`): dated user-facing news, newest first; update at each installer rebuild
- `src/lib/i18n/README.md`: i18n conventions and fr/en/tr glossaries; update when a convention or term changes
- `promo/SPEC.md`: validated choices of the promo video; update when the video is redone
