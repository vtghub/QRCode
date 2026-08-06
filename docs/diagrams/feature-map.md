# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Current state: after Phase 6 (decode fast path)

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
        formatVersion["decode/format_version.rs"]
        segments["decode/segments.rs"]
    end

    subgraph "Live features"
        encode["QrCode::encode()\n-> matrix"]
        svgFeat["render::svg::to_svg()"]
        pngFeat["render::raster::save_png()\n(image-io feature)"]
        decodeMatrix["decode_matrix()\nfrom a known-good grid"]
    end

    subgraph "Planned features (not yet implemented)"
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
    decodeMatrix --> matrixMod
    decodeMatrix --> maskMod
    decodeMatrix --> rs
    decodeMatrix --> formatVersion
    decodeMatrix --> segments

    style decodeMatrix fill:#dfd,stroke:#4a4
```

*(Updated after every phase to link each feature to its implementing module(s).)*
