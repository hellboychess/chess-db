# PhaseEnd — Phase 1.1: Impression livre (PDF et Word) (implements Gen 1.1)
Approved: 2026-12-03 | Closed: 2026-12-03 | Planner: pa-planner | Tasks: 13 done, 1 superseded

## Milestone
Milestone: From the exe on Windows, "Imprimer…" in the game window and on a base selection writes, as chosen in the save dialog, an A4 two-column book PDF (skill layout, made by WebView2 without a print dialog, then opened) or an editable Word .docx with the same content, both with Merida diagrams on grey squares sized by Settings > Impression (column width by default); Typst is gone and the exe size is measured back near 12 MB; an engine Hash above the machine's memory is capped and an engine failure shows the engine's own message in the panel; `cd src-tauri && cargo test --lib`, `npm run check` and `npm run check:i18n` are green.
Confirmed by the developer at the close.

## Tasks
- T1 — embed Typst and compile a PDF in-process | Done: `print::compile_pdf(&str) -> Result<Vec<u8>,String>` compiles Typst markup to PDF offline; `cargo test --lib print` 2 passed, full lib 159 passed. Summary: The app can now turn Typst markup into a PDF inside the program, with fonts built into the exe and no network access. This is the foundation for book-style printing; nothing in the UI uses it yet. | commit: e6300ee | tasks/T1.md | logs/T1.md
- T2 — print fonts, FigurineCB check and the glyph-coverage test | Done: shipped fonts embedded with licences; FigurineCB used only when installed and embeddable; `notation_signs_have_glyphs` test; `cargo test --lib print` 3 passed, full lib 160. Summary: Printing now uses its own fonts built into the program: EB Garamond for text, Noto Sans Math and DejaVu Sans for the annotation signs and chess pieces. If ChessBase's FigurineCB fonts are installed and their licence bits allow embedding, they are used first. A test checks that every sign and figurine in the app's menus has a glyph. | commit: 3e3034a | tasks/T2.md | logs/T2.md
- T3 — book layout: game to Typst source | Done: game -> `Book` model -> Typst source in the build_livre layout -> PDF; `cargo test --lib print` 9 passed, lib 166. Summary: A game (headers, moves, comments, signs, nested variations, diagram markers, result) now becomes a book-style PDF in the validated layout. Nothing in the UI uses it yet. | commit: 00d1edf | tasks/T3.md | logs/T3.md
- T4 — diagrams: automatic choice and the manual "Diagramme" marker | Done: diagrams chosen automatically (review turning points + final) and by `[#]` marker; marker toggle in sign bar and move menu; italic captions; lib 171 passed. Summary: A printed game now gets board diagrams. If the game has an engine review, the 4-7 critical moments are chosen, errors first and spaced apart, plus the final position. Without a review, only the final position and the moves the user marked. In the game window, a "Diagramme" button and a right-click entry mark a move; the notation shows a small board icon. Captions print in true italics. | commit: 9ec65ec | tasks/T4.md | logs/T4.md
- T5 — print command, dialog and entry points | Done: "Imprimer…" prints the open game (unsaved edits included) or a base selection to PDF, then opens it; lib 174, check 0, check:i18n 0. Summary: Printing can now be started from the app. In the game window, File > Imprimer… asks where to save the PDF and prints what is on screen, unsaved edits included, with the review diagrams when the game has a stored review that still matches its moves. In the base window, the File menu and the right-click menu print the selected games: a dialog asks for a title and an optional subtitle, then a title page is followed by the games back to back without page breaks. | commit: 45b5492 | tasks/T5.md | logs/T5.md
- T6 — user docs, exe rebuild and Pierre's trial | Done: - | commit: 0cbf9c4 | tasks/T6.md | logs/T6.md
- T7 — phase cleanup | Done: no test or tool writes into .run/1.1 by a fixed path; .run/1.1 scratch deleted (325 MB -> ~9 MB locked Edge profile + logs). Summary: The phase's temporary folder was emptied. Four print tests that wrote into it now use throwaway temp folders. Nothing in it was needed by the project. A locked Edge profile from T5 (about 9 MB) stays until the next reboot. | commit: - | tasks/T7.md | logs/T7.md
- T8 — cap the engine Hash to the machine's memory and show the engine's error message | Done: Hash clamped to half physical RAM at setoption; engine stderr piped, last error line shown as "arrêté sur une erreur : <message>" (fr/en/tr); EnginesDialog caps Hash and warns it will be reduced. Commit 72a692a. Summary: Rust clamp (`clamp_hash`, `system_ram_mb` via GlobalMemoryStatusEx) handles the developer's existing Hash=2500000 without editing engines.json (cap 65440 MB here). | commit: - | tasks/T8.md | logs/T8.md
- T9 — diagram SVG from the Merida pieces in Pierre's style | Done: `print::board_svg::board_svg(fen)->Result<String,String>`, one SVG for PDF and DOCX outputs. Summary: The print module can now draw a board diagram as SVG from a FEN, using the app's own Merida piece outlines, in Pierre's script colours (light #EEEEEE, dark #9E9E9E, thin black border, no coordinates, white at the bottom). | commit: - | tasks/T9.md | logs/T9.md
- T10 — remove Typst, print the book as HTML in the skill's layout | Done: Typst gone; `print::html::books_html(&[Book], title:Option<&str>, subtitle:Option<&str>, diagram_width_cm:Option<f32>) -> String`; print_games returns "not available yet" until T11; lib 180 passed. Summary: The book is now one self-contained HTML document in Pierre's validated layout (A4, EB Garamond, two columns, bold move blocks, indented comments and variations, Merida SVG diagrams with italic captions, title with double rule, page number and running head). Typst and its 32 MB are gone. Edge renders it correctly; T11 prints it with WebView2. | commit: c417dd5 | tasks/T10.md | logs/T10.md
- T11 — PDF from the book HTML through WebView2, behind a per-OS seam | Done: print_games writes and opens a real PDF via hidden WebView2 PrintToPdf; lib 180 passed, check 0, check:i18n 0. Summary: Printing works again. The book HTML is written beside the output file, loaded in a hidden webview window, printed to PDF by WebView2 (A4, CSS margins, backgrounds on, no browser header/footer), then the HTML is deleted and the window closed. Other systems get a translated "not available" error. | commit: cef132f | tasks/T11.md | logs/T11.md
- T12 — Word export of the book (DOCX, two columns, PNG diagrams) | Done: print_games writes a .docx when the path ends in .docx; lib 185 passed/3 ignored, check 0, check:i18n 0 (c2). Summary: The book can now be saved as an editable Word file. It has the same layout as the PDF: A4, two columns, a separate title page, running head, page numbers, bold justified move blocks, indented comments and variations, centred diagrams with italic captions, and a ½-½ result. EB Garamond is embedded, so the file looks the same on any machine. | commit: e8435d9 | tasks/T12.md | logs/T12.md
- T13 — format choice and diagram size in Settings > Impression | Done: diagram size setting with fit/percent/cm/px, passed as diagramWidthCm to print_games for PDF and DOCX; lib 185, check 0, check:i18n 0. Summary: Settings has a new "Impression" section where the diagram size can be fit to column (default), a percent of the column, or a fixed width in cm or px. Fixed sizes wider than the column are clamped to 8.05 cm. The save dialog's PDF/Word choice already existed from T12 and is consistent with this setting. | commit: 9af91eb | tasks/T13.md | logs/T13.md
- T14 — user docs, exe rebuild and Pierre's second trial | Done: docs (fr/tr) describe PDF and Word printing, diagram size, marker, Hash cap and engine error; selection title block + separators; printed diagrams = marked moves only; exe rebuilt 19,049,472 B; Pierre's trial: "tout est bon". Summary: The user docs and changelogs describe the new printing (PDF and Word), the diagram size setting, the "Diagramme" marker and the engine fixes. In the trial Pierre asked that only his own diagram marks be printed: the program no longer adds a final-position diagram or diagrams chosen from the engine analysis. The rebuilt exe passed his trial. | commit: 7bb09a5 | tasks/T14.md | logs/T14.md

## Decisions that still bind
- T14 — printed diagrams are the game's `[#]` marks only; the engine review adds none (Pierre, 2026-12-03).
- T14 — phase 1.3 AI comments may add diagrams, written into the game as `[#]` (visible in the notation), never on a move already marked.
- T14 — selection print has its title as a full-width block on page 1, no separate title page; a rule separates games (Pierre).
-

## Rules proposed
- (none)

## Cookbook entries added
C0009 | FigurineCB family names in Typst (silent ¤/¥ fallback) | print,typst,fonts,figurinecb | 2026-12-03 | 1.1/T3 | T3 coder render
C0008 | Edge/WebView2: hyphens:auto does not hyphenate French; use ragged right | print,css,webview2,edge,hyphenation | 2026-12-03 | 1.1/T10 | T10 Edge render
C0010 | Embedding fonts in DOCX: static instances, distinct family | docx,fonts,word,libreoffice | 2026-12-03 | 1.1/T12 | T12 c1/c2 renders

## Research
R1.1-001 | spec for book-style PDF printing (Typst) and AI commentary in Chess DB | Book-style annotated game PDF spec and engine-review/printing facts | printing, pdf, layout, annotations, nag, figurine, engine-review, testing | retriever-digest | 2026-12-03 | 49 lines
R1.1-002 | map engine-review pipeline to plan AI commentary insertion (review.rs, commands.rs, api.ts, ReviewDialog, game window, settings) | Engine-review pipeline for AI commentary (C:\chess-db) | research, engine-review, annotate, settings, commentary | retriever-code | 2026-12-03 | 42 lines
R1.1-003 | notation/annotation UI and print entry points; open items (a)-(e) | Notation/annotation UI and print entry points in chess-db | notation, annotations, nag, comments, export, print, typst, pdf | retriever-code | 2026-12-03 | 44 lines
R1.1-004 | AI commentary plan (provider settings, model list, key in keyring, cost estimate, manual diagram marker) | LLM model-list/pricing APIs, keyring v3 Windows, ChessBase diagram marker in PGN | llm-api, anthropic, openai, openrouter, mistral, gemini, ollama, lmstudio, keyring, windows-credential-manager, pgn, chessbase, scid | retriever-web | 2026-12-03 | 61 lines
R1.1-005 | Embed Typst (Rust crate) in Tauri 2 app to compile generated .typ to PDF; choose fonts and chess-figurine approach | Typst embedding in Tauri app and font choices for chess PDF | typst, tauri, rust, pdf, fonts, chess, licence | retriever-web | 2026-12-03 | 55 lines
R1.1-006 | book printing phase replan, add DOCX output (pa-planner) | DOCX output stack for a Tauri 2 chess book (crate choice, SVG vs PNG, fonts) | docx, ooxml, docx-rs, resvg, tiny-skia, svg, fonts, libreoffice | retriever-web | 2026-12-03 | 54 lines
R1.1-007 | pa-planner replan of book-PDF printing phase (replacing Typst): can a hidden Tauri 2 WebView2 print book HTML to PDF with CSS @page, margin boxes, multicol, hyphens, fonts? | WebView2 PrintToPdf + CSS paged print feasibility (Tauri 2, Windows) | webview2, tauri, pdf, css-paged-media, print, hyphenation, windows | retriever-web | 2026-12-03 | 57 lines
R1.1-008 | plan | print module surface, engine Hash and error path (replan, Typst removal) | print,typst,engine,merida | retriever-code | 2026-12-03 | 41 lines

## Audit
- seed: no expert runs for phase 1.1
- CLAUDE.md: 1301 bytes
- .claude/skills/pa-external-agents/SKILL.md: 11683 bytes
- .claude/skills/pa-planning/SKILL.md: 9059 bytes
- .claude/skills/project-architect/SKILL.md: 14624 bytes
- .claude-state/memory/MEMORY.md: 53 bytes
- HOW_WE_WORK.md: 8180 bytes
- cookbook/INDEX.md: 1858 bytes
- rules/INDEX.md: 1233 bytes
### Carry audit — phase 1.1 (2026-12-03T07:51:26Z → open UTC, 0 sessions, 0 requests)

| file (read) | chars | n |
|---|---|---|
| file (write) | chars | n |
|---|---|---|
| result kind | chars | n |
|---|---|---|
- whole reads over 20.0k: 0
- seed floor: (no retriever runs)
- outline credit: 0 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 0 pings over 0 runs, 0 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.0000 + relay $0.0000 + re-arm $0.0000 = $0.0000 vs rewrites replaced $0.0000, cheaper than one rewrite: n/a, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 0, relay 0, re-arm 0, other 0, relay cost $0.0000
- retriever re-asks: 0 of 0 retriever briefs repeat a lookup of the same run
- price: read $0.00/Mtok · 1h write $0.00/Mtok · output $0.00/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 0 chars, 0 requests

## Agent runs
- (no runs recorded for phase 1.1)

## Discussions
- (none)

## Deferred
- T6 | superseded — user docs, exe rebuild and Pierre's trial
- to 1.4: exe 19.05 MB vs milestone "near 12 MB" (accepted by Pierre at the close; size breakdown not investigated)
- to 1.4: print/diagrams.rs `choose`/`review_matching` DISABLED; delete with print_games `game` arg if not re-enabled
- future: Linux PDF backend (print/pdf.rs returns an error off Windows)
- after reboot: delete .run/1.1/t5/c2/prof (locked Edge profile)

## Changes
- 2026-12-03 router: T1 next -> done
- 2026-12-03 router: T2 next -> done
- 2026-12-03 router: T3 next -> done
- 2026-12-03 router: T4 next -> done
- 2026-12-03 router: T5 next -> done
- 2026-12-03 replan: after Pierre's trial of T6, Typst dropped (exe 12.16 -> 44.77 MB); new Merida SVG diagrams; PDF via WebView2 from book HTML plus a Word export; diagram size setting; engine Hash cap and error message; T6 superseded; T8-T14 added; T7 cleanup moved last
- 2026-12-03 router: T8 next -> done
- 2026-12-03 claude: T8's in-app check (exe with the oversized Hash engines.json) is owed in T14's developer trial; review-runner error line left as follow-up
- 2026-12-03 router: T9 next -> done
- 2026-12-03 router: T10 next -> done
- 2026-12-03 claude: developer 2026-12-03: T13 diagram size gets three modes: fit column (default), percent of column width, fixed size in cm or px (px = 1/96 in); both outputs honour it; also move blocks justified (done in T11)
- 2026-12-03 router: T11 next -> done
- 2026-12-03 router: T12 next -> done
- 2026-12-03 claude: T12's last fix (no space after move number, non-breaking hyphens) checked in LibreOffice only; Word check owed in T14 developer trial
- 2026-12-03 router: T13 next -> done
- 2026-12-03 claude: T13 Settings > Impression checked by Claude in vite-1421: percent 60 -> 'soit 4,83 cm'; cm 12 -> 'limitée à la colonne, 8,05 cm'
- 2026-12-03 claude: T14 next -> done — Pierre's trial passed
- 2026-12-03 claude: 2026-12-03 claude: T14 done; trial remarks: printed diagrams = [#] marks only (engine-review picks DISABLED); AI-comment diagrams (1.3) as [#], never doubling a mark
- 2026-12-03 claude: T7 next -> done — scratch cleared; prof locked until reboot

## Plain-English Recap
Chess DB can now print a game, or a selection of games, as a book: either a PDF or a Word document, chosen in the save dialog. The page is A4, in two columns, with figurines in the moves and chessboard diagrams. The PDF is made by Windows' own web engine (WebView2), so the large Typst typesetting library was removed and the program file shrank from 44.8 MB to 19.05 MB; the goal had been about 12 MB, and the difference is left for a later look. Diagrams appear only after the moves Pierre marks "Diagramme"; the engine analysis adds none, and the coming AI comments (phase 1.3) may add marks of their own but never twice on the same move. The diagram size is set in Settings > Impression. A selection is printed with its title at the top of the first page and a thin rule between games. An engine whose memory setting (Hash) is larger than the computer allows is now capped instead of failing, and an engine error shows the engine's own message. Final checks at the close: Rust tests 186 passed, the interface check and the translation check both clean. Pierre tried the program and confirmed the result.
