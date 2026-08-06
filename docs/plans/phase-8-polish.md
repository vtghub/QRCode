# Phase 8: Polish

## Context

Every feature is implemented and tested (Phase 7). This phase is documentation and developer-facing polish only — no new source modules, no behavior changes.

## Approach

- `CLAUDE.md`: full module map, documented known limitations (not bugs), the alignment-pattern bug retrospective, and project conventions — the reference future contributors (human or AI) should read first.
- `README.md`: the pitch (what deficiencies this avoids and how), architecture summary, installation (including the `--no-default-features` path), usage examples for both encode and decode, and testing instructions.
- `examples/encode.rs`, `examples/decode.rs`: CLI smoke tests (`cargo run --example encode -- "text" out.png`, `cargo run --example decode -- out.png`) — both gracefully degrade with a clear error message under `--no-default-features` instead of failing to compile.

## Files touched

- `CLAUDE.md`, `README.md`, `examples/encode.rs`, `examples/decode.rs`
- `src/lib.rs` (drops the phase-progress note from the crate doc comment now that all phases are merged)

## Verification (final, full suite — this is the project's release gate)

- `cargo fmt --check`: clean.
- `cargo clippy --all-targets -- -D warnings`: clean, both `--no-default-features` and default.
- `cargo test --all-targets`: 60 tests pass (default features); `--no-default-features`: 47 tests pass.
- Manual end-to-end smoke test: `cargo run --example encode -- "Phase 8 final check" /tmp/phase8.png` followed by `cargo run --example decode -- /tmp/phase8.png` recovers the exact original text.

This is the last phase before `develop` merges into `main` — see the project-level plan (`/root/.claude/plans/improve-qr-code-algorithm-mellow-meerkat.md`, or its snapshot referenced from `docs/MEMORY.md`) for the final merge and push steps.
