# TASK_PROGRESS T5 (attempt 1, handoff on developer's request: new session)
## Done
- T5.c1 backend (pa-coder) commit 42beee4. cargo test --lib 258 passed / 4 ignored; check:i18n green. Expert never verified it (stopped for the new session): verify against the commit first.
- Commands (lib.rs; logic in ai/comments.rs): `ai_status() -> {provider: Option<String>, supportsReasoning}`; `ai_estimate_game(pgn, review: Review, level) -> {inputTokens, outputTokensExpected, outputTokensMax, cost, costMax, priceDate, subscription, model}` (cost fields None without table price; subscription true for ClaudeCode); `ai_comment_game(pgn, review, level) -> {game, applied{written, droppedComments, droppedTheory, droppedNags, droppedVariations, diagrams}, usage{model, inputTokens, outputTokens, thinkingTokens, ms, reasoningIgnored}}`. Level serde "low"/"medium"/"high". No active provider -> `backend.ai.noActive` (fr/en/tr). spawn_blocking, lang = i18n::ui(), 180 s timeout, level.max_tokens().
- Seam `comments::comment_game(pgn, review, lang, level, call)`; fake-call tests: success, invalid JSON, timeout, provider error, unreadable PGN.
- Review passed from front (`view.review` of GameReviewEvent), deserialised: `Deserialize` added to Review, PositionReview, PlayerReport, LegalMove; `PositionReview.end` typed `End` alias of Option<&'static str>.
- Annotator: added if absent; if present `, <model>` appended (L1), not duplicated.
- `ai_active` helper in commands.rs (no `active()` in ai/mod.rs).
- Fixture ai/testdata/comments_reply_haiku.json (Low reply game 0; apply expects written 8, diagrams 3, drops 0). Live test `live_etalonnage_claude_code_haiku` (`cargo test --lib live -- --ignored --nocapture`).
- Measured (Claude Code haiku, fr): game0 Low 7703 chars / in 8690 / out 10531 / 50.2 s; game1 Low 9715 / 10324 / 12832 / 61.3 s; game0 Medium 7703 / 8694 / 9663 / 47.6 s. thinking_tokens None. Texts written 8, 7, 6.
- Calibration: CHARS_PER_TOKEN 1.8 (was 3.0; ~5000 tokens Claude Code overhead subtracted, figure from the test envelope); expected output Low 11682, Medium 9663, High 23724 (not measured: Medium x 3162/1288); estimate_tokens(system, user, level) -> (input, expected.min(max), max).
## Open decisions / not done
- max_tokens per level (8192/16384/32768) is below measured output (10-13k incl. hidden thinking): API providers would truncate at Faible (and maybe Moyen). Claude Code ignores max_tokens. Decide new caps (recommend raising, e.g. 16384/24576/32768 or per-provider), update estimate's max.
- claude_code.rs does not parse `output_tokens_details.thinking_tokens` from the CLI envelope: thinkingTokens always None for Claude Code.
- Frontend not started: review dialog checkbox "Ajouter les commentaires de l'IA", level picker (default Moyen; disabled with note when !supportsReasoning), estimate display (money / subscription note), result applied unsaved (Ctrl+S saves), drop counts shown; TS types incl. AiReply reasoning_ignored, thinking_tokens; api.ts wrappers + mocks.
- UI check in vite-1421 preview is done by the main session (agents have no browser); list what to look at.
- Then log logs/T5.md, summary tasks/T5.md.
## Gotchas
- Coder/retriever hand-backs reach the main session, not the expert: spawn them in the foreground.
- Fable model unavailable (needs usage credits): never request it.
## Scratch
- .run/1.3/t5/c1 unused; logs in .run/1.3/logs/.
