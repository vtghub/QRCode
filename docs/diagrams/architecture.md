# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Current state: after Phase 0 (scaffolding)

No source modules exist yet — this phase only established the build configuration.

```mermaid
graph TD
    subgraph "qrcode crate"
        default["default build\n(image-io feature ON)"]
        minimal["--no-default-features\n(image-io feature OFF)"]
    end

    default -->|pulls in| image["image crate\n(PNG/JPEG I/O)"]
    minimal -.->|drops| image

    style image fill:#eee,stroke:#999
```

*(Updated after every phase — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
