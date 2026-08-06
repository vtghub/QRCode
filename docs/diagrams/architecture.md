# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Current state: after Phase 1 (core math + tables)

```mermaid
graph TD
    error["error.rs\nQrError"]
    version["version.rs\nVersion, EcLevel"]
    gf256["gf256.rs\nGF(2^8) arithmetic"]
    reed_solomon["reed_solomon.rs\nRS encode/correct"]
    tables["tables.rs\nspec constants + BCH"]
    segmentPlanned["segment.rs (Phase 2)\nMode enum"]

    reed_solomon --> gf256
    reed_solomon --> error
    tables --> version
    tables -.->|needed for char_count_bits,\nnot yet built| segmentPlanned

    style segmentPlanned fill:#eee,stroke:#999,stroke-dasharray: 5 5
```

*Note: `tables.rs` depends on `segment::Mode` (Phase 2) for `char_count_bits` — the crate does not build standalone at this point in its history, by design (see `docs/plans/phase-1-core-math-tables.md`).*

*(Updated after every phase — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
