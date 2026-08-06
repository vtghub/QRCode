# Architecture Diagram

Component/dependency diagram of the crate's modules, grown incrementally as each phase lands (mirrors `CLAUDE.md`'s module map). Arrows point from a module to the modules it depends on.

## Current state: after Phase 5 (rendering)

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
    svg["render/svg.rs\n(no dependency)"]
    raster["render/raster.rs\n(image-io feature)"]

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

    style svg fill:#dfd,stroke:#4a4
    style raster fill:#dfd,stroke:#4a4
    style image fill:#eee,stroke:#999
```

*(Updated after every phase — see the git history of this file for the progression, or `docs/MEMORY.md` for the narrative.)*
