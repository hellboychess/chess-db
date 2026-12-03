# Phase history

Built by `tools/phaseend_index.py history` from the PhaseEnds and rebuilt at each close; never edited by hand. Each phase's PhaseEnd holds the rest.

## Phases

- 0.PA3 | 2026-11-27 | PA3 migration | Automated migration from PA2 to PA3.
- 1.1 | 2026-12-03 | Impression livre (PDF et Word) | Chess DB can now print a game, or a selection of games, as a book: either a PDF or a Word document, chosen in the save dialog.
- 1.2 | 2026-12-03 | Fournisseurs d'IA | Chess DB can now connect to an AI service.

## This generation's recaps (1, newest first)

### 1.2: Fournisseurs d'IA (2026-12-03)

Chess DB can now connect to an AI service. In Settings > Intelligence artificielle you add a provider: Anthropic, OpenAI, Mistral, OpenRouter, Gemini or any OpenAI-compatible address (each with your own API key), or "Claude (abonnement)", which uses the Claude Code program installed and logged in on your PC, so requests count against your Claude subscription instead of being paid per use. API keys are kept only in the Windows Credential Manager, never in a file. The model list shows each model's context size (how much text it accepts at once) and its price per million tokens (pieces of text) when known, from a dated price table. A "Tester" button sends one short question. Local AI programs were dropped at Pierre's request. Pierre tried "Claude (abonnement)": the test answered and no console window appeared. The API providers were checked only by automated tests (222 passing); Pierre will try one in phase 1.3. Phase 1.3 adds the actual AI comments on games.

### 1.1: Impression livre (PDF et Word) (2026-12-03)

Chess DB can now print a game, or a selection of games, as a book: either a PDF or a Word document, chosen in the save dialog. The page is A4, in two columns, with figurines in the moves and chessboard diagrams. The PDF is made by Windows' own web engine (WebView2), so the large Typst typesetting library was removed and the program file shrank from 44.8 MB to 19.05 MB; the goal had been about 12 MB, and the difference is left for a later look. Diagrams appear only after the moves Pierre marks "Diagramme"; the engine analysis adds none, and the coming AI comments (phase 1.3) may add marks of their own but never twice on the same move. The diagram size is set in Settings > Impression. A selection is printed with its title at the top of the first page and a thin rule between games. An engine whose memory setting (Hash) is larger than the computer allows is now capped instead of failing, and an engine error shows the engine's own message. Final checks at the close: Rust tests 186 passed, the interface check and the translation check both clean. Pierre tried the program and confirmed the result.
