# REPLAN phase 1.1 — 2026-12-03
- Trigger: developer's T6 trial of the Typst output.
- Findings: diagrams judged ugly; exe 12.16 -> 44.77 MB with Typst; developer doubts an engine is needed for two columns; Stockfish stopped (engines.json Hash=2500000 MB, error hidden).
- Decisions (developer, 2026-12-03): drop Typst; SVG diagrams from the app's Merida paths in the style of his fen_clipboard_linux.py; caption as italic text under the image; outputs PDF (WebView2 PrintToPdf, Windows; Linux later) and Word (.docx, fonts embedded); diagram size in Settings ("Ajuster à la colonne" default or fixed cm); cap engine Hash to RAM and show the engine's error.
- Kept: T1-T5 work that is engine-neutral (book model, diagrams choice, [#] marker, print command, dialog, menus). T6 superseded. New tasks T8-T14, T7 cleanup last.
