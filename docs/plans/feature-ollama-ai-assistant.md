# Feature: "Ask AI Assistant" chat (local Ollama) in the trace panels

## Context

The step-by-step trace panels show real data with static explanations, but the user wanted to go further: a conversational assistant they can ask follow-up questions to, scoped to the current encode/decode result. Clarified via a clarifying question: not a hosted-API-key chatbot (unsafe to ship a client-side key, real per-question cost) — the user runs Ollama locally and wanted that instead, which fits the project's "static, no backend" ethos well: Ollama is a local HTTP server the user already runs, so the browser calls it directly with no new server to host and no API key.

## Approach

Pure `web/` change — no Rust/WASM changes, since every value the assistant needs as context (segments, mask scores, EC blocks, finder patterns) is already returned by the existing `EncodeResult`/`DecodeResult`.

- **Settings (`#ai-settings`, one shared instance, after `<header>`):** endpoint input (default `http://localhost:11434`), model-name input backed by a `<datalist>`, and a "Check connection" button that hits `{endpoint}/api/tags` — populates the datalist with installed models on success, shows a clear CORS/connectivity hint on failure. Persists to `localStorage`.
- **Per-tab chat (`.ai-assistant`, inside each `<details>` trace panel):** added as a *sibling* of `#encode-trace-body`/`#decode-trace-body`, not inside it — those divs get wholesale `innerHTML =` replaced on every re-encode/re-decode, so the chat DOM needs to live outside that blast radius. Input/Ask button start disabled until a model name is set.
- **Context + conversation:** `buildEncodeContext`/`buildDecodeContext` assemble a plain-text summary of the current result (mirrors the explanatory panels). `resetAiChat(tab, context)` runs at the end of every `renderEncodeTrace`/`renderDecodeTrace`/`hideEncodeTrace`/`hideDecodeTrace` — a new result means the old conversation's context is stale, so the chat clears. Each send POSTs `{model, messages: [system, ...history, user], stream: false}` to `{endpoint}/api/chat` (Ollama's chat API) and appends the reply; failures render inline with an actionable hint.

## Files touched

- `web/index.html` — `#ai-settings` block; `.ai-assistant` blocks inside both trace `<details>`.
- `web/app.js` — settings state/persistence, `checkOllama`-equivalent handler, `buildEncodeContext`/`buildDecodeContext`, `resetAiChat`/`sendAiMessage`/`askOllama`, wired into the existing render/hide functions.
- `web/style.css` — chat bubble/log styling, settings-panel input extension.
- `web/README.md` — new "AI Assistant (optional, via Ollama)" section, including a Windows `setx OLLAMA_ORIGINS` CORS note.
- `web/tests/smoke.mjs` — 3 new DOM-presence assertions (not a live-Ollama test).

## Verification

- `cargo fmt`/`clippy`/`test` (both feature configs) — unaffected (no Rust changes), confirmed green anyway.
- `web/build.sh` + Playwright smoke test: 10/10 checks pass (7 existing + 3 new).
- Manual, in this sandbox (no Ollama available here): confirmed via a headless-Chromium session that the input starts disabled and enables once a model name is set, "Check connection" fails gracefully with a clear message against the (absent) local Ollama, sending a question shows the same graceful inline error (not an unhandled exception) with the pending "Thinking…" bubble cleaned up and the input re-enabled afterward, and both tabs' settings/chat state persist correctly across a real encode→decode round trip. Screenshotted both tabs.
- **Explicitly not verified here:** an actual model reply (needs a real running Ollama, which this sandbox doesn't have) — the user will do the first live round-trip check on their own machine.
