# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Current state: after Phase 3 (encoder pipeline)

No end-user-facing features exist yet — `encoder.rs` produces the raw interleaved data-bit sequence, but there's no public `QrCode` type until Phase 4.

```mermaid
graph LR
    subgraph "Internal primitives"
        gf256["gf256.rs (P1)"]
        rs["reed_solomon.rs (P1)"]
        tables["tables.rs (P1)"]
        bitstream["bitstream.rs (P2)"]
        segment["segment.rs (P2)"]
        encoderMod["encoder.rs (P3)"]
    end

    subgraph "Planned features (not yet implemented)"
        encode["Encode text -> QR symbol"]
        svg["Render to SVG"]
        png["Render to PNG"]
        decodeMatrix["Decode from a known-good grid"]
        decodeImage["Decode from a real photo"]
    end

    encode -.->|will use| encoderMod
    encoderMod --> tables
    encoderMod --> rs
    encoderMod --> segment
    encoderMod --> bitstream
    decodeMatrix -.->|will use| rs
    decodeImage -.->|will use| rs
```

*(Updated after every phase to link each feature to its implementing module(s).)*
