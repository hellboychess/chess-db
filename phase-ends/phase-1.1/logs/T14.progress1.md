# TASK_PROGRESS T14 (attempt 1, handoff on developer's request)
## Done
- T14.c1 docs: FONCTIONNALITES(.tr), CHANGELOG(.tr), README print/ bullet (WebView2 PrintToPdf, OOXML+resvg, Linux PDF future), src/lib/chess/pieces/LICENSES.md fonts section (no crate list in file) — commit 52d7c86, log logs/T14.c1.md. Coder could not verify: save-dialog filter code, Word off Windows, Hash warning component, Settings UI in app, tr review, FigurineCB wording.
- T14.c2 (developer fixes, binding): selection title = full-width block on top of page 1 (no separate title page; DOCX one-column section + continuous break); separator rule between games (40% column, 0.6 pt, keep-with-next; DOCX Sep style keepNext) — commit 6e5be97, log logs/T14.c2.md. Gates green: cargo test --lib 185 (3 ignored), npm check 0, check:i18n 0. Edge PDF pages 1-2 checked; sample .run/1.1/t14/c2/sel.pdf.
## Developer remarks (trial)
- R1 (binding): diagrams only `[#]` + analysis picks; no final position, none without analysis; analysis pick on a marked move not doubled. Fixed T14.c3 467927f (diagrams.rs, docs fr/tr). Exe rebuilt 13:55, 19,064,320 B.
- R2 (binding, supersedes R1): still ~10 diagrams for 4 marked (stored analysis picks). Pierre: no analysis diagrams at all. Print = `marked` only; `choose`/`review_matching` DISABLED (header in diagrams.rs). T14.c4. Exe rebuilt 15:20, 19,049,472 B (same pre-existing lib warning).
- R2 clarified (binding: → summary, for phase 1.3): printed diagrams = Pierre's `[#]` marks + later the AI-comments (1.3) diagrams, written as `[#]` in the game, never on a move already marked. Engine review adds none.
## Not done
- Page 3 of sample PDF not looked at; DOCX title block + separator never rendered (owed in Word trial).
- Exe rebuilt 2026-12-03 13:26: src-tauri/target/release/chess-db.exe 19,064,832 B (19.06 MB; Typst build was 44.77 MB). Build log .run/1.1/logs/t14-build*. 1 lib warning.
- Developer trial (return `review`): (1) one game from game window to PDF; (2) reviewed game, automatic diagrams; (3) selection: title block + separators; (4) "Diagramme"-marked move; (5) same to Word (.docx) in Word: "1.d4" no space, 0-0 never split (owed T12), title block + separators; (6) Settings > Impression 60 % in PDF and Word; (7) Stockfish with current engines.json Hash 2500000 must start (owed T8); (8) ChessBase: exported game with [#] shows diagram? (owed T6; if not, ask for a ChessBase game with a diagram, reopen T4). Layout points: Elo/ECO line, line spacing, diagram look/default size, ragged-right comments.
- Then log logs/T14.md, summary tasks/T14.md with Review block, Linux PDF backend as future work; T7 cleanup incl. .run/1.1/t5/c2/prof.
## Gotchas
- Bash heredoc halved backslashes for c2 (chr(92) workaround). Word COM via PowerShell denied.
## Scratch
- .run/1.1/t14/c2/: sel.pdf, sel.html, ed.py (delete at finish).
