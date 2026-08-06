# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Current state: after Phase 5 (rendering)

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
        svgFeat["render::svg::to_svg()"]
        pngFeat["render::raster::save_png()\n(image-io feature)"]
    end

    subgraph "Planned features (not yet implemented)"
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
    svgFeat --> encode
    pngFeat --> encode

    style svgFeat fill:#dfd,stroke:#4a4
    style pngFeat fill:#dfd,stroke:#4a4
```

*(Updated after every phase to link each feature to its implementing module(s).)*
