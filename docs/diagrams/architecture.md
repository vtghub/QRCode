# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Current state: after Phase 2 (bitstream + segmentation)

```mermaid
graph TD
    error["error.rs\nQrError"]
    version["version.rs\nVersion, EcLevel"]
    gf256["gf256.rs\nGF(2^8) arithmetic"]
    reed_solomon["reed_solomon.rs\nRS encode/correct"]
    tables["tables.rs\nspec constants + BCH"]
    bitstream["bitstream.rs\nBitWriter/BitReader"]
    segment["segment.rs\nMode + segmentation DP"]

    reed_solomon --> gf256
    reed_solomon --> error
    tables --> version
    tables --> segment

    style bitstream fill:#dfd,stroke:#4a4
    style segment fill:#dfd,stroke:#4a4
```

*Milestone: the crate builds standalone as of this phase (green nodes = added this phase; `tables.rs`'s dependency on `segment::Mode` is now satisfied).*

*(Updated after every phase — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
