# Vendored from `vtghub/local-ai-chat-widget`

- Source: https://github.com/vtghub/local-ai-chat-widget
- Commit: `48a82d928ad492771cabc65ffb4f2dbc6426cb37` (2026-08-07, "Initial build: local-ai-chat-widget")
- Vendored path: `src/` copied verbatim into `web/vendor/local-ai-chat-widget/src/`.

This is a plain copy, not a git submodule or npm dependency — consistent with
QRCode's "no server, no build step" static-site approach. It has zero
runtime dependencies of its own, so vendoring is just a file copy.

## Refreshing

To pick up changes from the upstream widget repo:

```bash
rm -rf web/vendor/local-ai-chat-widget/src
cp -r <path-to-local-ai-chat-widget-checkout>/src web/vendor/local-ai-chat-widget/src
```

Then update the commit hash above, re-run `web/tests/smoke.mjs`, and
manually re-verify both tabs' "Ask AI Assistant" panel in a browser
(settings persistence, streaming, Clear chat).

Do not edit files under `src/` in this vendored copy directly — fix the
upstream repo and re-vendor instead, so QRCode never drifts from a
component other projects also consume.
