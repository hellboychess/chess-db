# PhaseEnd — Phase 1.2: Fournisseurs d'IA (implements Gen 1.2)
Approved: 2026-12-03 | Closed: 2026-12-03 | Planner: pa-planner | Tasks: 7 done, 0 superseded

## Milestone
Milestone: From the exe on Windows, in Settings > Intelligence artificielle, Pierre adds an Anthropic provider, an OpenAI-compatible one (OpenAI, Mistral, OpenRouter, Gemini, or any base URL) or "Claude (abonnement)" (his installed Claude Code, no key), the model list is fetched from the provider (the CLI's model aliases for the subscription), the API key is stored in Windows Credential Manager (never in a file or localStorage), and "Tester" shows a short answer from the chosen model for each kind, with a translated message when Claude Code is missing or logged out; `cd src-tauri && cargo test --lib`, `npm run check` and `npm run check:i18n` are green.
Confirmed by the developer at the close.

## Tasks
- T1 — provider store and API keys in Windows Credential Manager | Done: `ai.json` provider store + `SecretStore` (keyring Credential Manager) + 4 `ai_*` commands, tested with a mock store. Summary: The app can now remember AI providers (name, kind, URL, model, which one is active) in a settings file, and keeps each API key only in the Windows Credential Manager. The interface can only learn whether a key exists, never read it back. Deleting a provider deletes its key. | commit: 2eb2a51 | tasks/T1.md | logs/T1.md
- T2 — AI client: Anthropic and OpenAI-compatible protocols, model list, JSON replies, Tester | Done: `ai/client.rs` with complete_json, list_models, Tester; ai_list_models/ai_test commands; tests on online::tests::serve. Summary: The app can now send a prompt to an Anthropic or OpenAI-compatible provider and get parsed JSON back, along with token usage and the time taken. It can list a provider's models and run a "Tester" request. Provider errors come back as translated messages that carry the provider's own text and never the key. | commit: 53c9e6e | tasks/T2.md | logs/T2.md
- T3 — model metadata: price table and context sizes | Done: dated `src-tauri/data/ai/prices.json` (R1.2-006, 2026-12-03) + `ai/models.rs` price_for/enrich; list_models fills prices and context. Summary: Each model in the model list now shows a price per million tokens and a context size when either is known. OpenRouter's own prices win. Other providers take theirs from a dated table built from the official pricing pages. Anything unmatched is marked unknown. | commit: d5dfc7e | tasks/T3.md | logs/T3.md
- T4 — "Claude (abonnement)": the user's Claude Code CLI as a provider | Done: `ai/claude_code.rs` runs the user's Claude Code CLI headless. The ClaudeCode kind goes to it; `ai_claude_status` is registered; real fixtures are kept. Summary: The app can now use the Claude Code program that Pierre installed and logged into himself, so requests draw on his Claude subscription without an API key. It finds the program and reports whether it is installed and logged in. It sends the prompt on standard input, with no tools and no saved session, and reads back the JSON answer with token counts and time. | commit: eb2d211 | tasks/T4.md | logs/T4.md
- T5 — "Intelligence artificielle" section in Settings | Done: Settings has an "Intelligence artificielle" fieldset (AiSettings.svelte) driving every ai_* command; the Tester question follows the UI language. Summary: The settings dialog now has a section to add, edit, delete and choose the active AI provider. For API providers it has a key field whose key goes straight to the Windows store. For "Claude (abonnement)" it shows a status line with a "Vérifier" button, an alias picker and a one-line notice about Anthropic's terms. The model list shows context and price when they are known, and "Tester" shows the answer, the model and the time, or the error. It works in the mock preview. It has not been tried in the real app. | commit: 00df79a | tasks/T5.md | logs/T5.md
- T6 — user docs, exe rebuild and Pierre's trial of the AI providers | Done: docs describe the AI section, keys in Windows Credential Manager, Claude (abonnement); exe rebuilt 19,292,160 B; Pierre tried Claude (abonnement) Tester from the exe. Summary: The user docs and changelog now explain the AI settings, where keys are kept and how the Claude subscription mode works, each claim checked in the code. The exe was rebuilt. Pierre tested the Claude subscription from the exe: the test answered and no console window appeared. He did not try an API provider yet, so the key flow, model lists and Credential Manager checks rest on automated tests only. | commit: c646325 | tasks/T6.md | logs/T6.md
- T7 — phase cleanup | Done: .run/1.2 scratch deleted (logs kept); planner draft removed from .run root; no tracked file reads .run/1.2. Summary: The phase's temporary folder was emptied; nothing in it was needed by the project. | commit: - | tasks/T7.md | logs/T7.md

## Decisions that still bind
- T1 — API keys live only in Credential Manager (service `chess-db`, user = provider id); `Providers::key()` is Rust-internal, and no command returns a key.
- Pierre 2026-12-03 — no local AI (Ollama, LM Studio); supersedes GENERATION_PLAN 1.2 wording.
- Pierre 2026-12-03 — "Claude (abonnement)" runs the user's own Claude Code; the app never reads its credentials.
- T4 — 1.3 must not put user text in the Claude Code system prompt (`%VAR%` under npm .cmd shim).

## Rules proposed
- (none)

## Cookbook entries added
C0011 | Claude Code CLI -p with --json-schema needs --max-turns 2 | claude-code,cli,ai | 2026-12-03 | 1.2/T4 | real capture 2026-12-03

## Research
R1.2-001 | pa-planner phase 1.2 (AI provider client over ureq 3, keyring, provider settings UI) | Tauri settings, HTTP, i18n and command layout (phase 1.2 prep) | tauri, ureq, settings, i18n, invoke, tests | retriever-code | 2026-12-03 | 69 lines
R1.2-002 | extract binding decisions, deferred items, rules, provider API facts, keyring facts, settings/commentary plug-in points, and the developer-trial task shape for the pa-planner 1.2 plan | Phase 1.2 Fournisseurs d'IA: planning inputs from phase 1.1 and R1.1-002/004 | phase-1.2, ai-provider, keyring, model-list, pricing, trial-task, i18n | retriever-digest | 2026-12-03 | 72 lines
R1.2-003 | phase 1.2 AI provider settings, Tester button, JSON output for 1.3, price/context metadata | ureq 3.x, keyring, LLM JSON output and model metadata (as of 2026-12-03) | ureq, keyring, anthropic, openrouter, ollama, lmstudio, structured-outputs, model-list | retriever-web | 2026-12-03 | 73 lines
R1.2-004 | phase 1.2 "Claude (abonnement)" provider shelling out to the user's own Claude Code (personal use) | Claude Code headless from a Windows desktop app: flags, auth, install, policy | claude-code, cli, headless, windows, auth, licensing, phase-1.2 | retriever-web | 2026-12-03 | 72 lines
R1.2-005 | chess-db T2, Rust AI client request shapes | AI provider API shapes (base URLs, anthropic-version, response_format, models list) | research, ai-providers, anthropic, openai, mistral, openrouter, gemini | retriever-web | 2026-12-03 | 57 lines
R1.2-006 | static dated price table for prices.json (USD per 1M tokens, standard tier, no batch/cache) | LLM API list prices and context windows (Anthropic, OpenAI, Mistral, Gemini), as of 2026-12-03 | pricing, llm-api, anthropic, openai, mistral, gemini, prices-json | retriever-web | 2026-12-03 | 102 lines

## Audit
- seed: no expert runs for phase 1.2
- CLAUDE.md: 1301 bytes
- .claude/skills/pa-external-agents/SKILL.md: 11683 bytes
- .claude/skills/pa-planning/SKILL.md: 9059 bytes
- .claude/skills/project-architect/SKILL.md: 14624 bytes
- .claude-state/memory/MEMORY.md: 53 bytes
- HOW_WE_WORK.md: 8180 bytes
- cookbook/INDEX.md: 1993 bytes
- rules/INDEX.md: 1233 bytes
### Carry audit — phase 1.2 (2026-12-03T17:32:52Z → open UTC, 0 sessions, 0 requests)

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
- (no runs recorded for phase 1.2)

## Discussions
- (none)

## Deferred
- to 1.3 trial: API provider tried by Pierre with a real key (key save, model list, Tester, bad/missing key error, Credential Manager entry, no key in %APPDATA% files); Vérifier output; nested scroll of the provider form.
- to 1.3: prompt language for complete_json fallbacks (schema text appended in French).

## Changes
- 2026-12-03 claude: T1 next -> done — done-when holds; 2eb2a51
- 2026-12-03 claude: T2 next -> done — done-when holds; 53c9e6e
- 2026-12-03 claude: T2 deviation accepted: Tester question fixed English (client.rs:403) and json fallback prompts append schema text in French; T5 passes the UI language to ai_test, 1.3 owns prompt language for complete_json fallbacks
- 2026-12-03 claude: T3 next -> done — done-when holds; d5dfc7e
- 2026-12-03 claude: T4 next -> done — done-when holds except console-window eye check, carried to T6 trial
- 2026-12-03 claude: T4: no-console-window eye check owed in T6 trial (CREATE_NO_WINDOW set, claude_code.rs:116); cwd = CLI's own folder accepted; 1.3 must not put user text in the Claude Code system prompt (%VAR% under npm .cmd shim)
- 2026-12-03 claude: T5 next -> done — built and preview-checked; tauri dev trial moved to T6
- 2026-12-03 claude: T5: tauri dev trial (Tester on Claude (abonnement), API provider with bad/missing key error) moved to T6's exe trial; also unseen in preview: key save flow, model list display; nested scroll of the edit form left for Pierre's remarks
- 2026-12-03 claude: T6 queued -> done — Pierre's trial: Claude (abonnement) ok, no console; API side tests only
- 2026-12-03 claude: T7 next -> done — scratch cleared

## Plain-English Recap
Chess DB can now connect to an AI service. In Settings > Intelligence artificielle you add a provider: Anthropic, OpenAI, Mistral, OpenRouter, Gemini or any OpenAI-compatible address (each with your own API key), or "Claude (abonnement)", which uses the Claude Code program installed and logged in on your PC, so requests count against your Claude subscription instead of being paid per use. API keys are kept only in the Windows Credential Manager, never in a file. The model list shows each model's context size (how much text it accepts at once) and its price per million tokens (pieces of text) when known, from a dated price table. A "Tester" button sends one short question. Local AI programs were dropped at Pierre's request. Pierre tried "Claude (abonnement)": the test answered and no console window appeared. The API providers were checked only by automated tests (222 passing); Pierre will try one in phase 1.3. Phase 1.3 adds the actual AI comments on games.
