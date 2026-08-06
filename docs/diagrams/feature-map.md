# Feature Map

Maps user-facing features to the modules that implement them, grown incrementally as each phase lands.

## Final state: after Phase 8 (polish) — project complete

Unchanged from Phase 7 (Phase 8 added only `CLAUDE.md`/`README.md`/examples, no new features).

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
        binarize["decode/binarize.rs"]
        finder["decode/finder.rs"]
        perspective["decode/perspective.rs"]
        alignment["decode/alignment.rs"]
    end

    subgraph "Live features"
        encode["QrCode::encode()\n-> matrix"]
        svgFeat["render::svg::to_svg()"]
        pngFeat["render::raster::save_png()\n(image-io feature)"]
        decodeMatrix["decode_matrix()\nfrom a known-good grid"]
        decodeImage["decode_image()/decode_file()/decode_bytes()\nfrom a real photo (image-io feature)"]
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
    decodeImage --> binarize
    decodeImage --> finder
    decodeImage --> perspective
    decodeImage --> alignment
    decodeImage --> decodeMatrix

    style decodeImage fill:#dfd,stroke:#4a4
```

*All 5 planned features are now implemented. Phase 8 adds documentation and examples, not new features.*

*(Updated after every phase to link each feature to its implementing module(s).)*
