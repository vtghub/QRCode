# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Current state: after Phase 4 (matrix construction + masking)

First real feature: encoding to a raw matrix. Rendering (SVG/PNG) and decoding still don't exist.

```mermaid
graph LR
    subgraph "Internal primitives"
        gf256["gf256.rs"]
        rs["reed_solomon.rs"]
        tables["tables.rs"]
        bitstream["bitstream.rs"]
        segment["segment.rs"]
        encoderMod["encoder.rs"]
        matrixMod["matrix.rs"]
        maskMod["mask.rs"]
    end

    subgraph "Live features"
        encode["QrCode::encode()\n-> matrix"]
    end

    subgraph "Planned features (not yet implemented)"
        svg["Render to SVG"]
        png["Render to PNG"]
        decodeMatrix["Decode from a known-good grid"]
        decodeImage["Decode from a real photo"]
    end

    encode --> encoderMod
    encode --> matrixMod
    encode --> maskMod
    encoderMod --> tables
    encoderMod --> rs
    encoderMod --> segment
    encoderMod --> bitstream
    matrixMod --> tables
    maskMod --> matrixMod

    style encode fill:#dfd,stroke:#4a4
```

*(Updated after every phase to link each feature to its implementing module(s).)*
