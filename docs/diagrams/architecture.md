# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Final state: after Phase 8 (polish) — project complete

No source modules changed in Phase 8 (documentation/examples only) — this diagram is unchanged from Phase 7's state below.

```mermaid
graph TD
    error["error.rs\nQrError"]
    version["version.rs\nVersion, EcLevel"]
    gf256["gf256.rs\nGF(2^8) arithmetic"]
    reed_solomon["reed_solomon.rs\nRS encode/correct"]
    tables["tables.rs\nspec constants + BCH"]
    bitstream["bitstream.rs\nBitWriter/BitReader"]
    segment["segment.rs\nMode + segmentation DP"]
    encoder["encoder.rs\nversion select, pack,\npad, RS blocks, interleave"]
    matrix["matrix.rs\nfunction patterns +\nshared zigzag traversal"]
    mask["mask.rs\n8 masks + 4 penalty rules"]
    qrcode["qrcode.rs\npublic QrCode"]
    svg["render/svg.rs"]
    raster["render/raster.rs\n(image-io feature)"]
    decodeMod["decode/mod.rs\ndecode_matrix,\ndecode_image/file/bytes"]
    formatVersion["decode/format_version.rs\nread_format_info,\nread_version_info"]
    segments["decode/segments.rs\nbitstream -> bytes"]
    binarize["decode/binarize.rs\nOtsu threshold"]
    finder["decode/finder.rs\n1:1:3:1:1 scan"]
    perspective["decode/perspective.rs\nprojective transform"]
    alignment["decode/alignment.rs\nalignment refine"]

    reed_solomon --> gf256
    reed_solomon --> error
    tables --> version
    tables --> segment
    encoder --> segment
    encoder --> bitstream
    encoder --> tables
    encoder --> reed_solomon
    encoder --> version
    matrix --> tables
    matrix --> version
    mask --> matrix
    qrcode --> encoder
    qrcode --> matrix
    qrcode --> mask
    qrcode --> tables
    svg --> qrcode
    raster --> qrcode
    raster -.->|external crate| image[("image\n(PNG/JPEG I/O)")]
    decodeMod --> matrix
    decodeMod --> mask
    decodeMod --> reed_solomon
    decodeMod --> encoder
    decodeMod --> formatVersion
    decodeMod --> segments
    formatVersion --> tables
    segments --> segment
    segments --> bitstream
    decodeMod -->|image-io| binarize
    decodeMod -->|image-io| finder
    decodeMod -->|image-io| perspective
    decodeMod -->|image-io| alignment
    binarize -.->|external crate| image
    finder --> binarize
    alignment --> binarize
    alignment --> perspective

    style decodeMod stroke:#4a4,stroke-width:2px
    style binarize fill:#dfd,stroke:#4a4
    style finder fill:#dfd,stroke:#4a4
    style perspective fill:#dfd,stroke:#4a4
    style alignment fill:#dfd,stroke:#4a4
```

*This is the last phase to add source modules — Phase 8 (polish) adds only documentation/examples, no new modules.*

*(Updated after every phase — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
