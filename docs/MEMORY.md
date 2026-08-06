# Project Memory

A running, phase-by-phase log of what was built, key decisions, and notable bugs found (and fixed) while building the QR Code encoder/decoder. Appended to once per phase — read top-to-bottom for the project's actual build order and reasoning.

See also: `CLAUDE.md` (module map + conventions), `docs/plans/` (per-phase plan docs), `docs/diagrams/` (architecture, feature map, request flow — updated alongside this log).

---

## Phase 0 — Scaffolding (2026-08-06)

**Built:** `Cargo.toml` (edition 2024, `image` crate behind a default-on `image-io` feature), `.gitignore`, `.github/workflows/ci.yml` (fmt + clippy + build/test for both feature configurations).

**Key decision:** Keep the crate dependency-light by design — `image` is the *only* external dependency, and it's optional. This was chosen upfront (not retrofitted) so every later phase would default to hand-rolling spec logic (GF(256), Reed–Solomon, bitstream, geometry) rather than reaching for a crate, matching the goal of a genuinely from-scratch spec implementation.

**Bugs found:** none (no logic yet).
