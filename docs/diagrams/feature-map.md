# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Current state: after Phase 0 (scaffolding)

No features exist yet — only the build/dependency configuration (see `docs/diagrams/architecture.md`).

```mermaid
graph LR
    subgraph "Planned features (not yet implemented)"
        encode["Encode text -> QR symbol"]
        svg["Render to SVG"]
        png["Render to PNG"]
        decodeMatrix["Decode from a known-good grid"]
        decodeImage["Decode from a real photo"]
    end
```

*(Updated after every phase to link each feature to its implementing module(s).)*
