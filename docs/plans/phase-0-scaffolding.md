# Phase 0: Scaffolding

## Context

Starting point for a from-scratch ISO/IEC 18004 QR Code encoder/decoder in Rust (see the project-level plan and `CLAUDE.md` for the full rationale). Before any spec logic can be written, the crate needs a buildable skeleton: package manifest, dependency policy, and CI.

## Approach

- `Cargo.toml`: `edition = "2024"`, single standalone crate (no workspace). The `image` crate (PNG/JPEG I/O + decode) is the only external dependency, gated behind a default-on `image-io` feature so a caller who only needs the zero-dependency matrix/SVG encode path and `decode_matrix` can build with `--no-default-features` and drop it entirely. `fastrand` is a dev-only dependency for injecting synthetic randomness in later test phases.
- `.gitignore`: ignore `/target` and `Cargo.lock` (library crate convention — lockfiles aren't committed for libraries) plus stray local render outputs.
- `.github/workflows/ci.yml`: `fmt --check` + `clippy --all-targets -- -D warnings` + `build`/`test` for both the default and `--no-default-features` configurations, so CI enforces the dual-build contract from day one.

## Files touched

- `Cargo.toml`
- `.gitignore`
- `.github/workflows/ci.yml`

## Verification

- `cargo build` succeeds once a minimal `src/lib.rs` exists (added in Phase 1).
- CI workflow YAML is syntactically valid (GitHub Actions lint on push).
