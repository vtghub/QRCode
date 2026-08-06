# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Current state: after Phase 1 (core math + tables)

No end-user-facing features exist yet — Phase 1 built internal primitives every later feature depends on.

```mermaid
graph LR
    subgraph "Internal primitives (Phase 1)"
        gf256["gf256.rs"]
        rs["reed_solomon.rs"]
        tables["tables.rs"]
    end

    subgraph "Planned features (not yet implemented)"
        encode["Encode text -> QR symbol"]
        svg["Render to SVG"]
        png["Render to PNG"]
        decodeMatrix["Decode from a known-good grid"]
        decodeImage["Decode from a real photo"]
    end

    encode -.->|will use| tables
    encode -.->|will use| rs
    decodeMatrix -.->|will use| rs
    decodeImage -.->|will use| rs
```

*(Updated after every phase to link each feature to its implementing module(s).)*
