# Feature: Extract the AI Assistant into a standalone `vtghub/local-ai-chat-widget` repo

## Context

The "Ask AI Assistant" chat (settings panel + streaming per-tab chat, built
over the previous two features) was QR-specific code living in
`web/app.js`/`web/index.html`. The user wanted it extracted into a genuinely
reusable, "plug and play" component usable across multiple projects, as its
own GitHub repo. Confirmed via clarifying questions: new separate repo
(`vtghub/local-ai-chat-widget`, public, GitHub-only distribution — no npm
publish), a vanilla JS Web Component integration surface (no framework, no
build step), and backend scope broadened beyond Ollama to any
OpenAI-chat-completions-compatible endpoint (LM Studio, vLLM, llama.cpp's
server, hosted APIs with a key) via a small adapter interface.

## Approach

### New repo: `vtghub/local-ai-chat-widget`

Two custom elements + a small adapter layer, zero runtime dependencies, zero
build step (plain ES modules, directly `<script src>`-able):

- `src/adapters/{ollama,openai-compatible}.js` + `index.js` — both adapters
  implement the same shape (`constructor({endpoint, model, apiKey})`,
  `async listModels()`, `async *streamChat(messages)`); Ollama speaks NDJSON,
  OpenAI-compatible speaks SSE. `createAdapter(backend, opts)` factory.
- `src/settings-store.js` — `group`-namespaced `localStorage` persistence +
  a `window` `CustomEvent` broadcast, letting one `<local-ai-settings>`
  drive multiple `<local-ai-chat>` instances on a page.
- `src/local-ai-settings.js` / `src/local-ai-chat.js` — the two custom
  elements, Shadow DOM, theming via `--local-ai-*` CSS custom properties
  with fallbacks. `<local-ai-chat>` exposes `.getContext = () => string`
  (called fresh before every send — this is what makes conversation history
  survive a host re-render with no explicit reset call needed) and
  `.clearHistory()`.
- `examples/*.html`, `tests/smoke.mjs` (Playwright against two in-process
  fake NDJSON/SSE servers), `README.md`, `CLAUDE.md`, `LICENSE` (MIT),
  `.github/workflows/ci.yml`.
- Initial history: a single clean commit to `main` (no develop/feature
  branching for a brand-new empty repo's first build).

### QRCode integration (`feature/extract-ai-widget`, off `develop`)

- `web/vendor/local-ai-chat-widget/src/` — a vendored copy of the new
  repo's `src/` tree (plain file copy, not a submodule/npm dependency —
  keeps the page fully self-contained/offline-capable), plus
  `VENDORED_FROM.md` recording the exact source commit and refresh steps.
- `web/index.html` — the hand-written `#ai-settings` block replaced with
  `<local-ai-settings group="qr">`; each `.ai-assistant` div replaced with
  `<local-ai-chat group="qr" id="encode-ai-chat"/"decode-ai-chat">`; one new
  `<script type="module" src="vendor/local-ai-chat-widget/src/index.js">`
  tag (loaded before `app.js` so the custom elements are defined —
  and any pre-existing DOM instances upgraded — before `app.js` sets
  `.getContext` on them).
- `web/app.js` — the entire AI-specific block (settings wiring, `aiChats`,
  `appendAiBubble`, `askOllama`, `sendAiMessage`, `primeAiContext`/
  `clearAiChat`, the send/clear wiring loop) deleted. `buildEncodeContext`/
  `buildDecodeContext` kept as-is (still QR-specific); `renderEncodeTrace`/
  `renderDecodeTrace` now just record `lastEncodeText`/`lastEncodeResult`/
  `lastDecodeResult`, and each chat element's `.getContext` is set once at
  load to a closure reading those variables.
- `web/style.css` — the widget-owned rules (`.ai-assistant`, `.ai-log`,
  `.ai-msg*`, `.ai-input-row`, `#ai-settings`-specific, `#ollama-status`)
  removed; replaced with a `local-ai-settings, local-ai-chat { --local-ai-*: var(--*); }`
  block mapping QRCode's existing theme vars onto the widget's contract.
- `web/tests/smoke.mjs` — assertions updated for the new markup: settings
  panel checked via `page.locator("local-ai-settings").locator("#endpoint")`
  etc., and each chat panel scoped via `page.locator("#encode-ai-chat").locator("#input")`
  (needed once there are two `<local-ai-chat>` instances sharing the same
  shadow-internal ids — Playwright's CSS engine pierces shadow roots, but a
  flat unscoped id is only unique when there's a single instance).
- `web/README.md` — the "AI Assistant" section rewritten to describe the
  widget repo, both backends, and note that `app.js`'s only remaining job
  is supplying `.getContext()`.
- `docs/plans/feature-extract-ai-widget.md` (this file), a `docs/MEMORY.md`
  entry, and incremental updates to all 3 diagrams.

## Verification

- New repo: `npm test` (14/14 Playwright assertions against two fake
  NDJSON/SSE servers) green; both `examples/*.html` driven headlessly and
  screenshotted (settings panel, backend-specific fields, disabled-until-
  configured chat controls all render correctly, zero console errors).
- QRCode: `cargo fmt`/`clippy`/`test` (both feature configs) — unaffected
  (pure `web/` change), confirmed green anyway; `web/build.sh` +
  `web/tests/smoke.mjs`'s Playwright suite (11/11); manually screenshotted
  the built page (Encode tab, AI settings panel expanded) to confirm the
  vendored widget inherits QRCode's theme correctly and the trace panel
  above it is unaffected.
- Follows the project's established `feature/* → develop → main` git-flow
  with `--no-ff` merges and re-verification at each stage.

## Bugs found during the widget's own build (not QRCode-side)

`#clear` (the "Clear chat" button) was `disabled` in the widget's template
markup and never re-enabled anywhere — only `#input`/`#send` were wired in
`_applySettings()`. Caught by the widget repo's own Playwright smoke test
(`page.click("#clear")` timed out waiting for the disabled button to become
enabled) before the widget was ever vendored into QRCode.
