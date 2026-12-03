# Generation 1 — Livre et commentaires IA

Goal: Chess DB prints one game or a selection as a book-style PDF (book HTML printed by WebView2, no engine in the exe) or an editable Word document and adds optional AI commentary on top of the local engine review.
Done-criteria: from the exe, Pierre prints a reviewed game and a selection to an A4 two-column PDF in the skill's layout, or to a Word .docx with the same content, (diagrams, signs, figurines, title page); he configures an AI provider (key in Windows Credential Manager), ticks "Ajouter les commentaires de l'IA" in the review dialog for a game or a selection, sees the cost estimate, reviews the validated comments in the game and saves them with Ctrl+S; the gate is green and the user docs (fr + tr) describe both features.

## Phases

<!-- Line grammar (parsed by launch.py, genend_index.py, plan_edit.py gen-close):
     - <G>.<n> <name> | milestone: … | scope: … | depends: — | status: open|closed | phase-end: phase-ends/PhaseEnd_Phase<N>.md
     Order = build order. `depends:` names phase ids or `—`. Only plan_edit.py gen-close|gen-open flips `status:`. -->

- 1.1 Impression livre (PDF et Word) | milestone: from the exe on Windows, "Imprimer…" in the game window and on a game-list selection writes, as chosen in the save dialog, an A4 two-column PDF (book HTML printed by WebView2, no print dialog) or an editable Word .docx with the same content, in the skill's layout (EB Garamond, bold move blocks, indented comments and variations, centred Merida diagrams on grey squares with italic captions, sized by Settings > Impression, title with double rule; selection: title page then games back to back), with automatic diagrams at the engine turning points of a reviewed game plus the final position, a manual "Diagramme" marker (sign bar + context menu) that survives PGN export, and a test that fails if any NAG of the notation menus has no glyph in the print font; the exe stays near its 12 MB pre-print size; an engine Hash above the machine's memory is capped and an engine failure shows the engine's message; `cd src-tauri && cargo test --lib` green | scope: fonts (EB Garamond, free sign/figurine font, FigurineCB when installed and embeddable), Rust print module (Game -> book model -> HTML -> PDF via WebView2 behind a per-OS seam, Linux later; book model -> DOCX), SVG diagrams from the shipped Merida pieces, diagram choice and marker, diagram size setting, print dialog and entry points, engine Hash cap and error message (trial finding), i18n, docs | depends: — | status: closed | phase-end: phase-ends/PhaseEnd_Phase1.1.md
- 1.2 Fournisseurs d'IA | milestone: in Settings, Pierre adds an Anthropic or OpenAI-compatible provider (OpenAI, Mistral, OpenRouter, Gemini, Ollama, LM Studio via base URL), the model list is fetched from the provider, the key is stored in Windows Credential Manager (never in a file or localStorage), a "Tester" button gets a short answer, and choosing a small local model shows a warning | scope: Rust AI client over ureq 3 (two protocols, JSON output), keyring, provider settings UI, models list, price/context metadata for the cost estimate, i18n | depends: — | status: closed | phase-end: phase-ends/PhaseEnd_Phase1.2.md
- 1.3 Commentaires IA | milestone: in the review dialog (game and selection), the checkbox "Ajouter les commentaires de l'IA" runs after the engine review; the AI's comments, move NAGs, intro and diagram captions are validated (cited moves legal, engine wins every NAG conflict) and written into the game unsaved, Ctrl+S saves them, a selection run shows a cost estimate and asks for confirmation first, and the intro and captions appear in the printed book (PDF and Word) | scope: compact game payload (headers, moves, per-ply eval, key-moment PVs), prompt in the UI language, JSON schema, validator and NAG guard, writing into the game, selection batch with estimate, printed-book use of intro/captions (engine-neutral book model) | depends: 1.1, 1.2 | status: open | phase-end: phase-ends/PhaseEnd_Phase1.3.md
- 1.4 Essai et livraison | milestone: Pierre's trial of print and AI commentary on a copy of his bases is done and his adjustments are applied; FONCTIONNALITES and CHANGELOG (fr + tr) are up to date and the installer is rebuilt | scope: end-to-end trial on copies (L7), fixes from his feedback (layout, page breaks between games, comment style, model warning), docs, installer + Drive upload per docs/ops | depends: 1.3 | status: open | phase-end: phase-ends/PhaseEnd_Phase1.4.md

## Ordering rationale

- Printing first (1.1): it needs no AI, uses data that already exist (annotations, stored engine reviews), and is the request announced before PA3 (docs/PRE_PA3_STATE.md "Next"). Pierre can try a real PDF after the first batch, and the layout he validates is the place where the AI's intro and captions later land.
- Provider settings (1.2) before the pipeline (1.3): safety before action. The key storage, the model list and a connection test are testable on their own, and 1.3 then only builds the pipeline on a client that is known to work.
- 1.3 depends on 1.1 because the AI's intro and diagram captions are printed, and AI diagram choice feeds the same diagram selection.
- Validation is its own phase (1.4): Pierre said he will test and adjust afterwards; his feedback (for example page breaks between games, decision 6) is applied there and not guessed earlier.

## Research

- 1.1: R1.1-001 (skill layout and annotation spec), R1.1-003 (notation, sign bar, NAG/comment storage, export flow), R1.1-005 (fonts, licences; its typst part is obsolete), R1.1-004 item 3 (ChessBase diagram encoding, unconfirmed), R1.1-006 (DOCX, PNG diagrams, resvg), R1.1-007 (WebView2 PrintToPdf, @page, hyphenation), R1.1-008 (print module surface, engine Hash and error path).
- 1.2: R1.1-004 items 1-2 (provider APIs, models lists, pricing, keyring). R1.1-002 (settings store is localStorage: not for keys).
- 1.3: R1.1-002 (review pipeline, annotate, review dialog, session), R1.1-001 (annotation style), R1.1-004 (structured output, token counting).
- 1.4: no report; Pierre's feedback is the input.

## Standing constraints

- Stack: Tauri 2, Svelte 5, Rust edition 2024 (cargo 1.100); new crates only with the three-line justification (skill §3): webview2-com (PDF), resvg (Word diagrams), keyring; typst was tried in 1.1 and dropped (exe 12.16 -> 44.77 MB). No tokio: long work via `tauri::async_runtime::spawn_blocking`, as review.rs does.
- Gate per task: `cd src-tauri && cargo test --lib`, `npm run check`, `npm run check:i18n`. The exe is rebuilt after each batch (`npx tauri build --no-bundle`); say what was tried only in preview.
- Rules in force: L1 (annotations never dropped), L3 (game writes tracked), L4 (no lila code), L5 (every string through `t()`/`msg!`; analysis and AI comments in the UI language at analysis time, then frozen), L6, L7 (tests, captures and trials on copies of bases only).
- AI never writes variations or evaluations; the engine does. Local evaluation wins every NAG conflict. The API key is never written in plaintext (no file, no localStorage, no log).
- Printing works offline: the book HTML loads nothing from the network, fonts embedded or read from the machine; every shipped font has a free licence (OFL or similar) recorded beside it; FigurineCB is never shipped.
- Out of scope this generation: printing a whole base, direct printer output (PDF and Word files only), a Linux PDF backend (no Linux build yet), AI-written variations, translation of existing comments, LaTeX or Stockfish install steps from the reference skill.

## Changes
- 2026-12-03 replan of 1.1 after Pierre's trial: Typst dropped (exe 12.16 -> 44.77 MB); PDF from book HTML via WebView2 plus a Word export; Merida SVG diagrams and a size setting; engine Hash cap and error message added to 1.1; 1.3's printed intro and captions stay engine-neutral.
- 2026-12-03 claude: phase 1.1 status -> closed
- 2026-12-03 claude: phase 1.2 status -> closed
