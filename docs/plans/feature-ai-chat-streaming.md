# Feature: Streaming replies + persistent history for the AI Assistant chat

## Context

Follow-up to the "Ask AI Assistant" feature: the user asked for streaming replies (instead of waiting for the full response) and conversation history that survives a re-encode/re-decode, rather than resetting on every keystroke-triggered re-render.

## Approach

Pure `web/app.js`/`web/index.html` change — no Rust/WASM changes.

- **Streaming**: `askOllama` now sends `stream: true` to Ollama's `/api/chat` and reads `res.body` as a stream via `getReader()`, decoding newline-delimited JSON chunks (`{message: {content: "..."}, done: bool}` per line, buffering an incomplete trailing line across reads) and calling an `onChunk(textSoFar)` callback as tokens arrive. `sendAiMessage` creates the assistant bubble upfront and updates its `textContent` live as chunks land, instead of waiting for one final response.
- **Persistent history**: `resetAiChat` (which cleared history on every render) is split into `primeAiContext(tab, context)` — updates just the system-context string, called from `renderEncodeTrace`/`renderDecodeTrace`, leaves history/DOM untouched — and `clearAiChat(tab)` — the old reset behavior, now only triggered explicitly by a new **Clear chat** button per tab (since state no longer resets implicitly, users need an explicit way to start over). `hideEncodeTrace`/`hideDecodeTrace` no longer touch AI state at all (the whole panel including chat is simply hidden, not wiped).

## Files touched

- `web/app.js` — `askOllama` rewritten for streaming; `resetAiChat` replaced with `primeAiContext`/`clearAiChat`; `sendAiMessage` updates the bubble incrementally.
- `web/index.html` — a "Clear chat" button added next to each tab's Ask button.
- `web/README.md` — documents streaming + persistence + Clear chat.
- `web/tests/smoke.mjs` — one new DOM-presence assertion for the Clear chat button.

## Verification

- `cargo fmt`/`clippy`/`test` — unaffected (no Rust changes), confirmed green.
- `web/build.sh` + Playwright smoke test: 11/11 checks pass.
- **Real end-to-end streaming verification** (not just DOM/error-path checks this time): spun up a tiny local Node HTTP server mimicking Ollama's `/api/tags` and `/api/chat` (with proper CORS headers, since this sandbox's earlier tests only exercised the *unreachable*-Ollama error path) that streams a real NDJSON token sequence. Confirmed: "Check connection" succeeds; the assistant bubble's text mid-stream is a strict prefix of the final text (proving genuinely incremental rendering, not a fake typing effect); the final bubble text exactly matches the full streamed reply; and a second question's outgoing request body contains all 4 expected messages (system context + first Q&A + new question), proving conversation history is actually sent back to the model, not just kept in the DOM. Also confirmed via a real encode→re-encode round trip that the chat log/bubble count is unchanged after editing the input text (history persists) and that clicking Clear chat empties it.
