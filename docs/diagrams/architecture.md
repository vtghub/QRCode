# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Current state: after Phase 6 (decode fast path)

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
    decodeMod["decode/mod.rs\ndecode_matrix"]
    formatVersion["decode/format_version.rs\nread_format_info"]
    segments["decode/segments.rs\nbitstream -> bytes"]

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

    style decodeMod fill:#dfd,stroke:#4a4
    style formatVersion fill:#dfd,stroke:#4a4
    style segments fill:#dfd,stroke:#4a4
```

*(Updated after every phase — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
